pub mod antigravity;
pub mod claude;
pub mod codex;

use std::thread;
use std::time::Duration;

use chrono::Utc;

use crate::format::local_time_label;
use crate::launch_agent;
use crate::model::{ProviderReport, Snapshot};

pub fn http_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        .build()
        .into()
}

pub fn fetch_all() -> Snapshot {
    let agy_handle = thread::spawn(antigravity::fetch);
    let claude_handle = thread::spawn(claude::fetch);
    let codex_handle = thread::spawn(codex::fetch);

    let agy = agy_handle.join().unwrap_or_else(|_| {
        ProviderReport {
            id: "antigravity".into(),
            name: "Antigravity".into(),
            plan: None,
            status: crate::model::ProviderStatus::Error,
            status_message: Some("Worker thread panicked".into()),
            login_command: None,
            groups: vec![],
            footer_note: None,
        }
    });
    let claude = claude_handle.join().unwrap_or_else(|_| {
        ProviderReport {
            id: "claude".into(),
            name: "Claude".into(),
            plan: None,
            status: crate::model::ProviderStatus::Error,
            status_message: Some("Worker thread panicked".into()),
            login_command: None,
            groups: vec![],
            footer_note: None,
        }
    });
    let codex = codex_handle.join().unwrap_or_else(|_| {
        ProviderReport {
            id: "codex".into(),
            name: "Codex".into(),
            plan: None,
            status: crate::model::ProviderStatus::Error,
            status_message: Some("Worker thread panicked".into()),
            login_command: None,
            groups: vec![],
            footer_note: None,
        }
    });

    Snapshot {
        updated_at: Utc::now().to_rfc3339(),
        updated_label: local_time_label(),
        launch_at_login: launch_agent::is_enabled(),
        providers: vec![agy, claude, codex],
    }
}
