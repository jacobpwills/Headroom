use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::format::home_dir;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_true")]
    pub show_antigravity: bool,
    #[serde(default = "default_true")]
    pub show_claude: bool,
    #[serde(default = "default_true")]
    pub show_codex: bool,
    #[serde(default = "default_display_mode")]
    pub display_mode: String,
}

fn default_true() -> bool {
    true
}

fn default_display_mode() -> String {
    "left".to_string()
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            show_antigravity: true,
            show_claude: true,
            show_codex: true,
            display_mode: default_display_mode(),
        }
    }
}

impl AppConfig {
    pub fn path() -> PathBuf {
        home_dir()
            .join(".config")
            .join("headroom")
            .join("config.json")
    }

    pub fn load() -> Self {
        let p = Self::path();
        fs::read_to_string(p)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let p = Self::path();
        if let Some(parent) = p.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(p, json + "\n");
        }
    }

    pub fn is_visible(&self, id: &str) -> bool {
        match id {
            "antigravity" => self.show_antigravity,
            "claude" => self.show_claude,
            "codex" => self.show_codex,
            _ => true,
        }
    }

    pub fn set_visible(&mut self, id: &str, visible: bool) {
        match id {
            "antigravity" => self.show_antigravity = visible,
            "claude" => self.show_claude = visible,
            "codex" => self.show_codex = visible,
            _ => {}
        }
    }
}
