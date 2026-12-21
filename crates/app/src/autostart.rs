//! Opening Wikkey when the user logs in. On macOS this is a launch agent file in the
//! user's own Library folder; on Windows a value under the user's Run key.

use std::path::PathBuf;

#[cfg(target_os = "macos")]
fn agent_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join("Library/LaunchAgents/com.slipperysign.wikkey.plist"))
}

#[cfg(target_os = "macos")]
pub fn enabled() -> bool {
    agent_path().is_some_and(|p| p.exists())
}

#[cfg(target_os = "macos")]
pub fn set(on: bool) -> Result<(), String> {
    let path = agent_path().ok_or("The home folder is not known.")?;
    if !on {
        return match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        };
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let escape = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let text = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n\t<key>Label</key>\n\t<string>com.slipperysign.wikkey</string>\n\t<key>ProgramArguments</key>\n\t<array>\n\t\t<string>{}</string>\n\t\t<string>--hidden</string>\n\t</array>\n\t<key>RunAtLoad</key>\n\t<true/>\n\t<key>ProcessType</key>\n\t<string>Interactive</string>\n</dict>\n</plist>\n",
        escape(&exe.to_string_lossy())
    );
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, text).map_err(|e| e.to_string())
}

#[cfg(windows)]
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

#[cfg(windows)]
pub fn enabled() -> bool {
    std::process::Command::new("reg").args(["query", RUN_KEY, "/v", "Wikkey"]).output().map(|o| o.status.success()).unwrap_or(false)
}

#[cfg(windows)]
pub fn set(on: bool) -> Result<(), String> {
    let mut command = std::process::Command::new("reg");
    if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let value = format!("\"{}\" --hidden", exe.to_string_lossy());
        command.args(["add", RUN_KEY, "/v", "Wikkey", "/t", "REG_SZ", "/d", &value, "/f"]);
    } else {
        command.args(["delete", RUN_KEY, "/v", "Wikkey", "/f"]);
    }
    match command.output() {
        Ok(o) if o.status.success() || !on => Ok(()),
        Ok(o) => Err(String::from_utf8_lossy(&o.stderr).trim().to_string()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn enabled() -> bool {
    false
}
#[cfg(not(any(target_os = "macos", windows)))]
pub fn set(_on: bool) -> Result<(), String> {
    let _: Option<PathBuf> = None;
    Err("Opening at login is not available on this system.".into())
}
