use std::fs;
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::format::{capitalize_plan, find_binary, format_reset_from_iso, home_dir};
use crate::model::{ProviderReport, ProviderStatus, QuotaGroup, QuotaWindow};
use crate::providers::http_agent;

const USAGE_URL: &str = "https://api.anthropic.com/api/oauth/usage";
const TOKEN_REFRESH_URL: &str = "https://console.anthropic.com/v1/oauth/token";
const CLAUDE_CLIENT_ID: &str = "9d1c250a-e61b-44d9-88ed-5944d1962f5e";

struct CachedClaude {
    report: ProviderReport,
    fetched_at: Instant,
}

static CACHE: OnceLock<Mutex<Option<CachedClaude>>> = OnceLock::new();

#[derive(Debug, Deserialize)]
struct CredentialsWrapper {
    #[serde(rename = "claudeAiOauth")]
    claude_ai_oauth: Option<ClaudeOAuth>,
}

#[derive(Debug, Deserialize)]
struct ClaudeOAuth {
    #[serde(rename = "accessToken")]
    access_token: Option<String>,
    #[serde(rename = "refreshToken")]
    refresh_token: Option<String>,
    #[serde(rename = "expiresAt")]
    expires_at: Option<i64>,
    #[serde(rename = "subscriptionType")]
    subscription_type: Option<String>,
    #[serde(rename = "loginEnded")]
    login_ended: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct RefreshTokenResponse {
    access_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ClaudeUsageResponse {
    five_hour: Option<ClaudeWindow>,
    seven_day: Option<ClaudeWindow>,
    seven_day_sonnet: Option<ClaudeWindow>,
    seven_day_opus: Option<ClaudeWindow>,
    extra_usage: Option<ExtraUsage>,
}

#[derive(Debug, Deserialize)]
struct ClaudeWindow {
    utilization: Option<f64>,
    resets_at: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ExtraUsage {
    is_enabled: Option<bool>,
    monthly_limit: Option<f64>,
    used_credits: Option<f64>,
}

pub fn fetch() -> ProviderReport {
    let creds = match load_credentials() {
        Some(c) => c,
        None => {
            return ProviderReport {
                id: "claude".into(),
                name: "Claude".into(),
                plan: None,
                status: ProviderStatus::AuthRequired,
                status_message: Some("Sign in to Claude Code to sync".into()),
                login_command: Some("claude auth login".into()),
                groups: vec![],
                footer_note: None,
            };
        }
    };

    let plan = creds
        .subscription_type
        .as_deref()
        .map(capitalize_plan)
        .filter(|s| !s.is_empty());

    let mut access_token = creds.access_token.unwrap_or_default();
    let refresh_token = creds.refresh_token.unwrap_or_default();
    let now_ms = chrono::Utc::now().timestamp_millis();
    let is_expired = creds
        .expires_at
        .map(|exp| exp > 0 && exp <= now_ms + 30_000)
        .unwrap_or(false);

    let agent = http_agent();

    if (access_token.is_empty() || is_expired) && !refresh_token.is_empty() {
        if let Some(new_token) = try_refresh(&agent, &refresh_token) {
            access_token = new_token;
        }
    }

    if access_token.is_empty() {
        let msg = if creds.login_ended.is_some() {
            "Session expired — sign in to sync".to_string()
        } else {
            "Sign in to Claude Code to sync".to_string()
        };
        return ProviderReport {
            id: "claude".into(),
            name: "Claude".into(),
            plan,
            status: ProviderStatus::AuthRequired,
            status_message: Some(msg),
            login_command: Some("claude auth login".into()),
            groups: vec![],
            footer_note: None,
        };
    }

    let user_agent = detect_claude_user_agent();
    let mut attempt = request_usage(&agent, &access_token, &user_agent);

    if let Ok((401, _)) = attempt {
        if !refresh_token.is_empty() {
            if let Some(new_token) = try_refresh(&agent, &refresh_token) {
                access_token = new_token;
                attempt = request_usage(&agent, &access_token, &user_agent);
            }
        }
    }

    let (status_code, body) = match attempt {
        Ok(res) => res,
        Err(e) => {
            if let Some(cached) = get_cached(Duration::from_secs(600)) {
                return cached;
            }
            return ProviderReport {
                id: "claude".into(),
                name: "Claude".into(),
                plan,
                status: ProviderStatus::Error,
                status_message: Some(format!("Network error: {e}")),
                login_command: None,
                groups: vec![],
                footer_note: None,
            };
        }
    };

    if status_code == 401 || status_code == 403 {
        return ProviderReport {
            id: "claude".into(),
            name: "Claude".into(),
            plan,
            status: ProviderStatus::AuthRequired,
            status_message: Some("Session expired — sign in to sync".into()),
            login_command: Some("claude auth login".into()),
            groups: vec![],
            footer_note: None,
        };
    }

    if status_code == 429 {
        if let Some(mut cached) = get_cached(Duration::from_secs(900)) {
            cached.footer_note = Some("Rate-limited · showing recent reading".into());
            return cached;
        }
        return ProviderReport {
            id: "claude".into(),
            name: "Claude".into(),
            plan,
            status: ProviderStatus::Error,
            status_message: Some("Temporarily rate-limited (HTTP 429)".into()),
            login_command: None,
            groups: vec![],
            footer_note: None,
        };
    }

    if status_code != 200 {
        return ProviderReport {
            id: "claude".into(),
            name: "Claude".into(),
            plan,
            status: ProviderStatus::Error,
            status_message: Some(format!("Usage endpoint returned HTTP {status_code}")),
            login_command: None,
            groups: vec![],
            footer_note: None,
        };
    }

    let usage: ClaudeUsageResponse = match serde_json::from_str(&body) {
        Ok(u) => u,
        Err(e) => {
            return ProviderReport {
                id: "claude".into(),
                name: "Claude".into(),
                plan,
                status: ProviderStatus::Error,
                status_message: Some(format!("Failed to parse Claude usage: {e}")),
                login_command: None,
                groups: vec![],
                footer_note: None,
            };
        }
    };

    let mut windows = Vec::new();
    if let Some(w) = usage.five_hour.and_then(|w| parse_window("5-hour", w)) {
        windows.push(w);
    }
    if let Some(w) = usage.seven_day.and_then(|w| parse_window("Weekly", w)) {
        windows.push(w);
    }
    if let Some(w) = usage
        .seven_day_sonnet
        .and_then(|w| parse_window("Weekly · Sonnet", w))
    {
        windows.push(w);
    }
    if let Some(w) = usage
        .seven_day_opus
        .and_then(|w| parse_window("Weekly · Opus", w))
    {
        windows.push(w);
    }

    let footer_note = usage.extra_usage.and_then(|ex| {
        if ex.is_enabled.unwrap_or(false) {
            match (ex.used_credits, ex.monthly_limit) {
                (Some(used), Some(limit)) if limit > 0.0 => {
                    Some(format!("Extra usage: ${:.2} / ${:.2}", used / 100.0, limit / 100.0))
                }
                (Some(used), _) => Some(format!("Extra usage: ${:.2}", used / 100.0)),
                _ => Some("Extra usage enabled".into()),
            }
        } else {
            None
        }
    });

    let groups = if windows.is_empty() {
        vec![]
    } else {
        vec![QuotaGroup {
            title: None,
            windows,
        }]
    };

    let report = ProviderReport {
        id: "claude".into(),
        name: "Claude".into(),
        plan,
        status: ProviderStatus::Ok,
        status_message: None,
        login_command: None,
        groups,
        footer_note,
    };

    set_cached(report.clone());
    report
}

fn parse_window(label: &str, w: ClaudeWindow) -> Option<QuotaWindow> {
    let used = w.utilization?.clamp(0.0, 100.0);
    let remaining = (100.0 - used).clamp(0.0, 100.0);
    let reset_label = w
        .resets_at
        .as_deref()
        .and_then(|iso| format_reset_from_iso(iso, remaining));

    Some(QuotaWindow {
        label: label.to_string(),
        remaining_percent: (remaining * 10.0).round() / 10.0,
        used_percent: (used * 10.0).round() / 10.0,
        reset_label,
        reset_at_iso: w.resets_at,
    })
}

fn load_credentials() -> Option<ClaudeOAuth> {
    // 1. macOS Keychain ("Claude Code-credentials")
    if let Ok(output) = Command::new("/usr/bin/security")
        .args([
            "find-generic-password",
            "-s",
            "Claude Code-credentials",
            "-w",
        ])
        .output()
    {
        if output.status.success() {
            let raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if let Ok(wrapper) = serde_json::from_str::<CredentialsWrapper>(&raw) {
                if let Some(oauth) = wrapper.claude_ai_oauth {
                    return Some(oauth);
                }
            }
        }
    }

    // 2. Fallback to ~/.claude/.credentials.json
    let cred_path = home_dir().join(".claude").join(".credentials.json");
    if let Ok(raw) = fs::read_to_string(cred_path) {
        if let Ok(wrapper) = serde_json::from_str::<CredentialsWrapper>(&raw) {
            if let Some(oauth) = wrapper.claude_ai_oauth {
                return Some(oauth);
            }
        }
    }

    None
}

fn request_usage(
    agent: &ureq::Agent,
    access_token: &str,
    user_agent: &str,
) -> Result<(u16, String), String> {
    let mut resp = agent
        .get(USAGE_URL)
        .header("Authorization", &format!("Bearer {access_token}"))
        .header("anthropic-beta", "oauth-2025-04-20")
        .header("User-Agent", user_agent)
        .header("Accept", "application/json")
        .call()
        .map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    let body = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    Ok((status, body))
}

fn try_refresh(agent: &ureq::Agent, refresh_token: &str) -> Option<String> {
    let payload = serde_json::json!({
        "client_id": CLAUDE_CLIENT_ID,
        "grant_type": "refresh_token",
        "refresh_token": refresh_token
    });
    let mut resp = agent
        .post(TOKEN_REFRESH_URL)
        .header("Content-Type", "application/json")
        .send(payload.to_string())
        .ok()?;
    if resp.status().as_u16() != 200 {
        return None;
    }
    let body = resp.body_mut().read_to_string().ok()?;
    let parsed: RefreshTokenResponse = serde_json::from_str(&body).ok()?;
    parsed.access_token.filter(|t| !t.is_empty())
}

fn detect_claude_user_agent() -> String {
    static UA: OnceLock<String> = OnceLock::new();
    UA.get_or_init(|| {
        if let Some(bin) = find_binary("claude", None) {
            if let Ok(out) = Command::new(bin).arg("--version").output() {
                if out.status.success() {
                    let s = String::from_utf8_lossy(&out.stdout);
                    if let Some(ver) = s.split_whitespace().next() {
                        if ver.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                            return format!("claude-code/{ver}");
                        }
                    }
                }
            }
        }
        "claude-code/2.1.337".to_string()
    })
    .clone()
}

fn get_cached(max_age: Duration) -> Option<ProviderReport> {
    let lock = CACHE.get_or_init(|| Mutex::new(None));
    let guard = lock.lock().ok()?;
    let cached = guard.as_ref()?;
    if cached.fetched_at.elapsed() <= max_age {
        Some(cached.report.clone())
    } else {
        None
    }
}

fn set_cached(report: ProviderReport) {
    let lock = CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = lock.lock() {
        *guard = Some(CachedClaude {
            report,
            fetched_at: Instant::now(),
        });
    }
}
