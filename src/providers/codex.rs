use std::fs;
use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::Deserialize;

use crate::format::{
    capitalize_plan, format_reset_from_epoch, format_reset_from_seconds, home_dir,
    label_for_window_seconds,
};
use crate::model::{ProviderReport, ProviderStatus, QuotaGroup, QuotaWindow};
use crate::providers::http_agent;

const USAGE_URL: &str = "https://chatgpt.com/backend-api/wham/usage";
const TOKEN_REFRESH_URL: &str = "https://auth.openai.com/oauth/token";
const CODEX_CLIENT_ID: &str = "app_EMoamEEZ73f0CkXaXp7hrann";

#[derive(Debug, Deserialize)]
struct AuthFile {
    tokens: Option<AuthTokens>,
}

#[derive(Debug, Deserialize)]
struct AuthTokens {
    access_token: Option<String>,
    refresh_token: Option<String>,
    account_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RefreshResponse {
    access_token: Option<String>,
    refresh_token: Option<String>,
    id_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct WhamUsage {
    plan_type: Option<String>,
    rate_limit: Option<RateLimitBlock>,
    code_review_rate_limit: Option<RateLimitBlock>,
    additional_rate_limits: Option<Vec<AdditionalRateLimit>>,
    credits: Option<CreditsBlock>,
}

#[derive(Debug, Deserialize)]
struct RateLimitBlock {
    primary_window: Option<WhamWindow>,
    secondary_window: Option<WhamWindow>,
}

#[derive(Debug, Deserialize)]
struct AdditionalRateLimit {
    title: Option<String>,
    id: Option<String>,
    primary_window: Option<WhamWindow>,
    secondary_window: Option<WhamWindow>,
}

#[derive(Debug, Deserialize)]
struct WhamWindow {
    used_percent: Option<f64>,
    limit_window_seconds: Option<i64>,
    reset_after_seconds: Option<i64>,
    reset_at: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct CreditsBlock {
    has_credits: Option<bool>,
    unlimited: Option<bool>,
    balance: Option<serde_json::Value>,
}

fn auth_path() -> PathBuf {
    if let Ok(codex_home) = std::env::var("CODEX_HOME") {
        let p = PathBuf::from(codex_home).join("auth.json");
        if p.is_file() {
            return p;
        }
    }
    home_dir().join(".codex").join("auth.json")
}

pub fn fetch() -> ProviderReport {
    let path = auth_path();
    let raw = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(_) => {
            return ProviderReport {
                id: "codex".into(),
                name: "Codex".into(),
                plan: None,
                status: ProviderStatus::AuthRequired,
                status_message: Some("Sign in to Codex to sync".into()),
                login_command: Some("codex login".into()),
                groups: vec![],
                footer_note: None,
            };
        }
    };

    let auth: AuthFile = match serde_json::from_str(&raw) {
        Ok(a) => a,
        Err(e) => {
            return ProviderReport {
                id: "codex".into(),
                name: "Codex".into(),
                plan: None,
                status: ProviderStatus::Error,
                status_message: Some(format!("Invalid ~/.codex/auth.json: {e}")),
                login_command: Some("codex login".into()),
                groups: vec![],
                footer_note: None,
            };
        }
    };

    let Some(tokens) = auth.tokens else {
        return ProviderReport {
            id: "codex".into(),
            name: "Codex".into(),
            plan: None,
            status: ProviderStatus::AuthRequired,
            status_message: Some("Sign in to Codex with ChatGPT".into()),
            login_command: Some("codex login".into()),
            groups: vec![],
            footer_note: None,
        };
    };

    let mut access_token = tokens.access_token.unwrap_or_default();
    let refresh_token = tokens.refresh_token.unwrap_or_default();
    let account_id = tokens.account_id.filter(|s| !s.is_empty());

    if access_token.is_empty() {
        return ProviderReport {
            id: "codex".into(),
            name: "Codex".into(),
            plan: None,
            status: ProviderStatus::AuthRequired,
            status_message: Some("Sign in to Codex to sync".into()),
            login_command: Some("codex login".into()),
            groups: vec![],
            footer_note: None,
        };
    }

    let agent = http_agent();
    let mut attempt = request_usage(&agent, &access_token, account_id.as_deref());

    // If token expired (401) and we have a refresh token, refresh once and retry
    if let Ok((401, _)) = attempt {
        if !refresh_token.is_empty() {
            if let Some(new_token) = try_refresh(&agent, &path, &refresh_token) {
                access_token = new_token;
                attempt = request_usage(&agent, &access_token, account_id.as_deref());
            }
        }
    }

    let (status_code, body) = match attempt {
        Ok(res) => res,
        Err(e) => {
            return ProviderReport {
                id: "codex".into(),
                name: "Codex".into(),
                plan: None,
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
            id: "codex".into(),
            name: "Codex".into(),
            plan: None,
            status: ProviderStatus::AuthRequired,
            status_message: Some("Session expired — sign in to sync".into()),
            login_command: Some("codex login".into()),
            groups: vec![],
            footer_note: None,
        };
    }

    if status_code != 200 {
        return ProviderReport {
            id: "codex".into(),
            name: "Codex".into(),
            plan: None,
            status: ProviderStatus::Error,
            status_message: Some(format!("Usage endpoint returned HTTP {status_code}")),
            login_command: None,
            groups: vec![],
            footer_note: None,
        };
    }

    let usage: WhamUsage = match serde_json::from_str(&body) {
        Ok(u) => u,
        Err(e) => {
            return ProviderReport {
                id: "codex".into(),
                name: "Codex".into(),
                plan: None,
                status: ProviderStatus::Error,
                status_message: Some(format!("Failed to parse Codex usage: {e}")),
                login_command: None,
                groups: vec![],
                footer_note: None,
            };
        }
    };

    let plan = usage
        .plan_type
        .as_deref()
        .map(capitalize_plan)
        .filter(|s| !s.is_empty());

    let mut windows = Vec::new();
    if let Some(rl) = usage.rate_limit {
        if let Some(w) = rl.primary_window.and_then(|w| parse_window(w, None)) {
            windows.push(w);
        }
        if let Some(w) = rl.secondary_window.and_then(|w| parse_window(w, None)) {
            windows.push(w);
        }
    }

    if let Some(cr) = usage.code_review_rate_limit {
        if let Some(w) = cr
            .primary_window
            .and_then(|w| parse_window(w, Some("Code review")))
        {
            windows.push(w);
        }
    }

    if let Some(extras) = usage.additional_rate_limits {
        for extra in extras {
            let prefix = extra.title.or(extra.id);
            if let Some(w) = extra
                .primary_window
                .and_then(|w| parse_window(w, prefix.as_deref()))
            {
                windows.push(w);
            }
            if let Some(w) = extra
                .secondary_window
                .and_then(|w| parse_window(w, prefix.as_deref()))
            {
                windows.push(w);
            }
        }
    }

    let footer_note = usage.credits.and_then(|c| {
        if c.unlimited.unwrap_or(false) {
            Some("Credits: Unlimited".to_string())
        } else if c.has_credits.unwrap_or(false) {
            let bal = match c.balance {
                Some(serde_json::Value::String(s)) => s,
                Some(serde_json::Value::Number(n)) => n.to_string(),
                _ => "0".to_string(),
            };
            Some(format!("Credits balance: {bal}"))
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

    ProviderReport {
        id: "codex".into(),
        name: "Codex".into(),
        plan,
        status: ProviderStatus::Ok,
        status_message: None,
        login_command: None,
        groups,
        footer_note,
    }
}

fn request_usage(
    agent: &ureq::Agent,
    access_token: &str,
    account_id: Option<&str>,
) -> Result<(u16, String), String> {
    let mut req = agent
        .get(USAGE_URL)
        .header("Authorization", &format!("Bearer {access_token}"))
        .header("Accept", "application/json")
        .header("User-Agent", "codex-cli/0.174.0");
    if let Some(id) = account_id {
        req = req.header("ChatGPT-Account-Id", id);
    }

    let mut resp = req.call().map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    let body = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    Ok((status, body))
}

fn try_refresh(agent: &ureq::Agent, path: &PathBuf, refresh_token: &str) -> Option<String> {
    let payload = serde_json::json!({
        "client_id": CODEX_CLIENT_ID,
        "grant_type": "refresh_token",
        "refresh_token": refresh_token,
        "scope": "openid profile email"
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
    let refreshed: RefreshResponse = serde_json::from_str(&body).ok()?;
    let new_access = refreshed.access_token?;

    // Persist refreshed tokens back into ~/.codex/auth.json so CLI stays in sync
    if let Ok(existing_str) = fs::read_to_string(path) {
        if let Ok(mut existing) = serde_json::from_str::<serde_json::Value>(&existing_str) {
            if let Some(tokens_obj) = existing.get_mut("tokens").and_then(|v| v.as_object_mut()) {
                tokens_obj.insert("access_token".into(), serde_json::Value::String(new_access.clone()));
                if let Some(rt) = refreshed.refresh_token {
                    tokens_obj.insert("refresh_token".into(), serde_json::Value::String(rt));
                }
                if let Some(idt) = refreshed.id_token {
                    tokens_obj.insert("id_token".into(), serde_json::Value::String(idt));
                }
            }
            if let Some(root) = existing.as_object_mut() {
                root.insert("last_refresh".into(), serde_json::Value::String(Utc::now().to_rfc3339()));
            }
            if let Ok(serialized) = serde_json::to_string_pretty(&existing) {
                let _ = fs::write(path, serialized);
            }
        }
    }

    Some(new_access)
}

fn parse_window(w: WhamWindow, custom_label: Option<&str>) -> Option<QuotaWindow> {
    let used = w.used_percent?.clamp(0.0, 100.0);
    let remaining = (100.0 - used).clamp(0.0, 100.0);

    let base_label = w
        .limit_window_seconds
        .map(label_for_window_seconds)
        .unwrap_or_else(|| "Limit".to_string());

    let label = match custom_label {
        Some(prefix) if !prefix.is_empty() => prefix.to_string(),
        _ => base_label,
    };

    let (reset_label, reset_at_iso) = if let Some(epoch) = w.reset_at {
        let iso = DateTime::<Utc>::from_timestamp(epoch, 0).map(|dt| dt.to_rfc3339());
        (format_reset_from_epoch(epoch, remaining), iso)
    } else if let Some(after) = w.reset_after_seconds {
        (format_reset_from_seconds(after), None)
    } else {
        (None, None)
    };

    Some(QuotaWindow {
        label,
        remaining_percent: (remaining * 10.0).round() / 10.0,
        used_percent: (used * 10.0).round() / 10.0,
        reset_label,
        reset_at_iso,
    })
}
