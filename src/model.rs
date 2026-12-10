use serde::Serialize;

use crate::config::AppConfig;

#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub updated_at: String,
    pub updated_label: String,
    pub launch_at_login: bool,
    pub config: AppConfig,
    pub providers: Vec<ProviderReport>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProviderReport {
    pub id: String,
    pub name: String,
    pub plan: Option<String>,
    pub status: ProviderStatus,
    pub status_message: Option<String>,
    pub login_command: Option<String>,
    pub groups: Vec<QuotaGroup>,
    pub footer_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProviderStatus {
    Ok,
    AuthRequired,
    Error,
}

#[derive(Debug, Clone, Serialize)]
pub struct QuotaGroup {
    pub title: Option<String>,
    pub windows: Vec<QuotaWindow>,
}

#[derive(Debug, Clone, Serialize)]
pub struct QuotaWindow {
    pub label: String,
    pub remaining_percent: f64,
    pub used_percent: f64,
    pub reset_label: Option<String>,
    pub reset_at_iso: Option<String>,
}
