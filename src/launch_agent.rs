use std::fs;
use std::path::PathBuf;
use std::process::Command;

use crate::format::home_dir;

pub const LABEL: &str = "com.jacobpwills.headroom";

fn plist_path() -> PathBuf {
    home_dir()
        .join("Library")
        .join("LaunchAgents")
        .join(format!("{LABEL}.plist"))
}

pub fn is_enabled() -> bool {
    plist_path().is_file()
}

pub fn set_enabled(enable: bool) -> Result<bool, String> {
    let path = plist_path();
    let uid = unsafe { libc_getuid() };
    let domain = format!("gui/{uid}");

    if enable {
        let exe = resolve_app_binary();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let plist = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{exe}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>ProcessType</key>
    <string>Interactive</string>
</dict>
</plist>
"#,
            exe = exe.display()
        );
        fs::write(&path, plist).map_err(|e| e.to_string())?;
        let _ = Command::new("launchctl")
            .args(["bootout", &format!("{domain}/{LABEL}")])
            .output();
        let _ = Command::new("launchctl")
            .args(["bootstrap", &domain, &path.to_string_lossy()])
            .output();
        Ok(true)
    } else {
        let _ = Command::new("launchctl")
            .args(["bootout", &format!("{domain}/{LABEL}")])
            .output();
        if path.exists() {
            fs::remove_file(&path).map_err(|e| e.to_string())?;
        }
        Ok(false)
    }
}

fn resolve_app_binary() -> PathBuf {
    let installed = PathBuf::from("/Applications/Headroom.app/Contents/MacOS/headroom");
    if installed.is_file() {
        return installed;
    }
    std::env::current_exe().unwrap_or(installed)
}

unsafe fn libc_getuid() -> u32 {
    extern "C" {
        fn getuid() -> u32;
    }
    getuid()
}
