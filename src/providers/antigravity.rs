use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::format::{find_binary, format_reset_from_iso};
use crate::model::{ProviderReport, ProviderStatus, QuotaGroup, QuotaWindow};

#[derive(Debug, Deserialize)]
struct AgyOutput {
    status: Option<String>,
    response: Option<String>,
    command: Option<AgyCommand>,
}

#[derive(Debug, Deserialize)]
struct AgyCommand {
    data: Option<AgyUsageData>,
}

#[derive(Debug, Deserialize)]
struct AgyUsageData {
    #[serde(default)]
    groups: Vec<AgyGroup>,
}

#[derive(Debug, Deserialize)]
struct AgyGroup {
    name: String,
    #[serde(default)]
    buckets: Vec<AgyBucket>,
}

#[derive(Debug, Deserialize)]
struct AgyBucket {
    #[serde(default)]
    name: String,
    #[serde(default)]
    window: String,
    remaining_fraction: Option<f64>,
    reset_time: Option<String>,
}

pub fn fetch() -> ProviderReport {
    let Some(bin) = find_binary("agy", Some("ANTIGRAVITY_CLI_PATH")) else {
        return ProviderReport {
            id: "antigravity".into(),
            name: "Antigravity".into(),
            plan: None,
            status: ProviderStatus::Error,
            status_message: Some("Antigravity CLI (agy) not found".into()),
            login_command: None,
            groups: vec![],
            footer_note: None,
        };
    };

    let output = match run_with_timeout(&bin, &["-p", "/usage", "--output-format", "json"], Duration::from_secs(15)) {
        Ok(out) => out,
        Err(msg) => {
            return ProviderReport {
                id: "antigravity".into(),
                name: "Antigravity".into(),
                plan: None,
                status: ProviderStatus::Error,
                status_message: Some(msg),
                login_command: Some(bin.display().to_string()),
                groups: vec![],
                footer_note: None,
            };
        }
    };

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if !output.status.success() {
        let combined = format!("{stdout}\n{stderr}").to_lowercase();
        let auth_needed = combined.contains("sign in")
            || combined.contains("login")
            || combined.contains("unauthenticated")
            || combined.contains("authenticate");

        return ProviderReport {
            id: "antigravity".into(),
            name: "Antigravity".into(),
            plan: None,
            status: if auth_needed {
                ProviderStatus::AuthRequired
            } else {
                ProviderStatus::Error
            },
            status_message: Some(if auth_needed {
                "Sign in to Antigravity to sync".into()
            } else if !stderr.is_empty() {
                first_line(&stderr)
            } else if !stdout.is_empty() {
                first_line(&stdout)
            } else {
                format!("agy exited with status {}", output.status)
            }),
            login_command: Some(bin.display().to_string()),
            groups: vec![],
            footer_note: None,
        };
    }

    let json_slice = extract_json_object(&stdout).unwrap_or(&stdout);
    let parsed: AgyOutput = match serde_json::from_str(json_slice) {
        Ok(p) => p,
        Err(e) => {
            return ProviderReport {
                id: "antigravity".into(),
                name: "Antigravity".into(),
                plan: None,
                status: ProviderStatus::Error,
                status_message: Some(format!("Failed to parse usage JSON: {e}")),
                login_command: None,
                groups: vec![],
                footer_note: None,
            };
        }
    };

    if parsed.status.as_deref().unwrap_or("") != "SUCCESS" {
        let msg = parsed
            .response
            .unwrap_or_else(|| "Unexpected Antigravity response".into());
        let auth_needed = msg.to_lowercase().contains("sign in");
        return ProviderReport {
            id: "antigravity".into(),
            name: "Antigravity".into(),
            plan: None,
            status: if auth_needed {
                ProviderStatus::AuthRequired
            } else {
                ProviderStatus::Error
            },
            status_message: Some(first_line(&msg)),
            login_command: if auth_needed {
                Some(bin.display().to_string())
            } else {
                None
            },
            groups: vec![],
            footer_note: None,
        };
    }

    let raw_groups = parsed
        .command
        .and_then(|c| c.data)
        .map(|d| d.groups)
        .unwrap_or_default();

    let mut groups = Vec::new();
    for g in raw_groups {
        let mut buckets = g.buckets;
        // Order shorter windows (5h) before weekly
        buckets.sort_by_key(|b| match b.window.as_str() {
            "5h" => 0,
            "daily" => 1,
            "weekly" => 2,
            _ => 3,
        });

        let windows: Vec<QuotaWindow> = buckets
            .into_iter()
            .filter_map(|b| {
                let frac = b.remaining_fraction?;
                let remaining = (frac * 100.0).clamp(0.0, 100.0);
                let used = (100.0 - remaining).clamp(0.0, 100.0);
                let label = match b.window.as_str() {
                    "5h" => "5-hour".to_string(),
                    "weekly" => "Weekly".to_string(),
                    "daily" => "Daily".to_string(),
                    _ => b
                        .name
                        .replace(" Limit Remaining", "")
                        .replace(" Remaining", ""),
                };
                let reset_label = b
                    .reset_time
                    .as_deref()
                    .and_then(|iso| format_reset_from_iso(iso, remaining));
                Some(QuotaWindow {
                    label,
                    remaining_percent: (remaining * 10.0).round() / 10.0,
                    used_percent: (used * 10.0).round() / 10.0,
                    reset_label,
                    reset_at_iso: b.reset_time,
                })
            })
            .collect();

        if !windows.is_empty() {
            let short_title = g
                .name
                .replace("Claude and GPT models", "Claude & GPT")
                .replace(" Models", "");
            groups.push(QuotaGroup {
                title: Some(short_title),
                windows,
            });
        }
    }

    ProviderReport {
        id: "antigravity".into(),
        name: "Antigravity".into(),
        plan: None,
        status: ProviderStatus::Ok,
        status_message: None,
        login_command: None,
        groups,
        footer_note: None,
    }
}

fn run_with_timeout(
    bin: &std::path::Path,
    args: &[&str],
    timeout: Duration,
) -> Result<std::process::Output, String> {
    let mut child = Command::new(bin)
        .args(args)
        .current_dir("/tmp")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to start agy: {e}"))?;

    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                return child
                    .wait_with_output()
                    .map_err(|e| format!("Failed reading agy output: {e}"));
            }
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("Timed out waiting for agy /usage".into());
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => {
                let _ = child.kill();
                return Err(format!("Failed waiting for agy: {e}"));
            }
        }
    }
}

fn extract_json_object(raw: &str) -> Option<&str> {
    let start = raw.find('{')?;
    let end = raw.rfind('}')?;
    (end >= start).then_some(&raw[start..=end])
}

fn first_line(s: &str) -> String {
    s.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("Unknown error")
        .chars()
        .take(120)
        .collect()
}
