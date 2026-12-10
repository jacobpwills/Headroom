use chrono::{DateTime, Local, Utc};

/// Format a reset countdown from an ISO 8601 timestamp.
pub fn format_reset_from_iso(iso: &str, remaining_percent: f64) -> Option<String> {
    let dt = DateTime::parse_from_rfc3339(iso).ok()?.with_timezone(&Utc);
    format_reset_from_utc(dt, remaining_percent)
}

/// Format a reset countdown from a Unix epoch timestamp in seconds.
pub fn format_reset_from_epoch(epoch_secs: i64, remaining_percent: f64) -> Option<String> {
    if epoch_secs <= 0 {
        return if remaining_percent >= 99.95 {
            Some("Unused".to_string())
        } else {
            None
        };
    }
    let dt = DateTime::<Utc>::from_timestamp(epoch_secs, 0)?;
    format_reset_from_utc(dt, remaining_percent)
}

pub fn format_reset_from_utc(dt: DateTime<Utc>, remaining_percent: f64) -> Option<String> {
    if dt.timestamp() <= 0 {
        return if remaining_percent >= 99.95 {
            Some("Unused".to_string())
        } else {
            None
        };
    }

    let now = Utc::now();
    let secs = (dt - now).num_seconds();
    if secs <= 0 {
        return if remaining_percent >= 99.95 {
            Some("Ready".to_string())
        } else {
            Some("Resetting".to_string())
        };
    }

    Some(format!("Resets in {}", format_duration(secs)))
}

pub fn format_reset_from_seconds(secs: i64) -> Option<String> {
    if secs <= 0 {
        return Some("Resetting".to_string());
    }
    Some(format!("Resets in {}", format_duration(secs)))
}

pub fn format_duration(total_secs: i64) -> String {
    if total_secs < 60 {
        return "<1m".to_string();
    }
    let days = total_secs / 86_400;
    let hours = (total_secs % 86_400) / 3_600;
    let mins = (total_secs % 3_600) / 60;

    if days > 0 {
        if hours > 0 {
            format!("{days}d {hours}h")
        } else {
            format!("{days}d")
        }
    } else if hours > 0 {
        if mins > 0 {
            format!("{hours}h {mins}m")
        } else {
            format!("{hours}h")
        }
    } else {
        format!("{mins}m")
    }
}

pub fn label_for_window_seconds(secs: i64) -> String {
    match secs {
        17_000..=19_000 => "5-hour".to_string(),
        82_000..=90_000 => "Daily".to_string(),
        590_000..=620_000 => "Weekly".to_string(),
        s if s >= 86_400 && s % 86_400 == 0 => format!("{}-day", s / 86_400),
        s if s >= 3_600 && s % 3_600 == 0 => format!("{}-hour", s / 3_600),
        s if s >= 60 => format!("{}m", s / 60),
        _ => "Window".to_string(),
    }
}

pub fn capitalize_plan(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let lower = trimmed.to_lowercase();
    match lower.as_str() {
        "pro" => "Pro".to_string(),
        "plus" => "Plus".to_string(),
        "max" => "Max".to_string(),
        "team" => "Team".to_string(),
        "enterprise" => "Enterprise".to_string(),
        "ultra" => "Ultra".to_string(),
        "free" => "Free".to_string(),
        _ => {
            let mut chars = trimmed.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        }
    }
}

pub fn local_time_label() -> String {
    Local::now().format("%H:%M").to_string()
}

pub fn home_dir() -> std::path::PathBuf {
    std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("/"))
}

pub fn find_binary(name: &str, env_override: Option<&str>) -> Option<std::path::PathBuf> {
    if let Some(var) = env_override {
        if let Ok(path) = std::env::var(var) {
            let p = std::path::PathBuf::from(path);
            if p.is_file() {
                return Some(p);
            }
        }
    }

    let home = home_dir();
    let candidates = [
        home.join(".local/bin").join(name),
        home.join(".cargo/bin").join(name),
        std::path::PathBuf::from("/opt/homebrew/bin").join(name),
        std::path::PathBuf::from("/usr/local/bin").join(name),
        std::path::PathBuf::from("/usr/bin").join(name),
    ];

    for c in candidates {
        if c.is_file() {
            return Some(c);
        }
    }

    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_durations() {
        assert_eq!(format_duration(30), "<1m");
        assert_eq!(format_duration(300), "5m");
        assert_eq!(format_duration(3_600), "1h");
        assert_eq!(format_duration(16_500), "4h 35m");
        assert_eq!(format_duration(147_493), "1d 16h");
        assert_eq!(format_duration(172_800), "2d");
    }

    #[test]
    fn labels_windows_from_seconds() {
        assert_eq!(label_for_window_seconds(18_000), "5-hour");
        assert_eq!(label_for_window_seconds(86_400), "Daily");
        assert_eq!(label_for_window_seconds(604_800), "Weekly");
        assert_eq!(label_for_window_seconds(10_800), "3-hour");
    }

    #[test]
    fn capitalizes_plans() {
        assert_eq!(capitalize_plan("plus"), "Plus");
        assert_eq!(capitalize_plan("PRO"), "Pro");
        assert_eq!(capitalize_plan("max"), "Max");
    }
}
