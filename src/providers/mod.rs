pub mod antigravity;
pub mod claude;
pub mod codex;

use std::thread;
use std::time::Duration;

use chrono::Utc;

use crate::config::AppConfig;
use crate::format::local_time_label;
use crate::launch_agent;
use crate::model::{ProviderReport, ProviderStatus, Snapshot};

pub fn http_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        .build()
        .into()
}

pub fn fetch_all(config: &AppConfig) -> Snapshot {
    let agy_handle = config
        .show_antigravity
        .then(|| thread::spawn(antigravity::fetch));
    let claude_handle = config.show_claude.then(|| thread::spawn(claude::fetch));
    let codex_handle = config.show_codex.then(|| thread::spawn(codex::fetch));

    let mut providers = Vec::new();

    if let Some(h) = agy_handle {
        providers.push(h.join().unwrap_or_else(|_| panic_report("antigravity", "Antigravity")));
    }
    if let Some(h) = claude_handle {
        providers.push(h.join().unwrap_or_else(|_| panic_report("claude", "Claude")));
    }
    if let Some(h) = codex_handle {
        providers.push(h.join().unwrap_or_else(|_| panic_report("codex", "Codex")));
    }

    Snapshot {
        updated_at: Utc::now().to_rfc3339(),
        updated_label: local_time_label(),
        launch_at_login: launch_agent::is_enabled(),
        config: config.clone(),
        providers,
    }
}

fn panic_report(id: &str, name: &str) -> ProviderReport {
    ProviderReport {
        id: id.into(),
        name: name.into(),
        plan: None,
        status: ProviderStatus::Error,
        status_message: Some("Worker thread panicked".into()),
        login_command: None,
        groups: vec![],
        footer_note: None,
    }
}
