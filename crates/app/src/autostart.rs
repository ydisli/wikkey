//! Opening Wikkey when the user logs in. On macOS this is a launch agent file in the
//! user's own Library folder; on Windows a value under the user's Run key.

#[cfg(all(target_os = "macos", not(wikkey_check_windows)))]
fn agent_path() -> Option<std::path::PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(std::path::PathBuf::from(home).join("Library/LaunchAgents/com.slipperysign.wikkey.plist"))
}

#[cfg(all(target_os = "macos", not(wikkey_check_windows)))]
pub fn enabled() -> bool {
    agent_path().is_some_and(|p| p.exists())
}

#[cfg(all(target_os = "macos", not(wikkey_check_windows)))]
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

/// The user's own Run key, read and written directly: no helper program is started, so no
/// console window flashes up.
#[cfg(any(windows, wikkey_check_windows))]
mod run_key {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    type Handle = *mut c_void;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegCreateKeyExW(
            key: Handle,
            subkey: *const u16,
            reserved: u32,
            class: *const u16,
            options: u32,
            access: u32,
            security: *const c_void,
            out: *mut Handle,
            disposition: *mut u32,
        ) -> i32;
        fn RegQueryValueExW(key: Handle, value: *const u16, reserved: *mut u32, kind: *mut u32, data: *mut u8, size: *mut u32) -> i32;
        fn RegSetValueExW(key: Handle, value: *const u16, reserved: u32, kind: u32, data: *const u8, size: u32) -> i32;
        fn RegDeleteValueW(key: Handle, value: *const u16) -> i32;
        fn RegCloseKey(key: Handle) -> i32;
    }

    const CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
    const KEY_QUERY_VALUE: u32 = 0x0001;
    const KEY_SET_VALUE: u32 = 0x0002;
    const REG_SZ: u32 = 1;
    const NOT_FOUND: i32 = 2;
    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const NAME: &str = "Wikkey";

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Opens the Run key, does the work and closes it again.
    fn with_key<T>(access: u32, work: impl FnOnce(Handle) -> T) -> Result<T, i32> {
        let mut key: Handle = null_mut();
        let status =
            unsafe { RegCreateKeyExW(CURRENT_USER as Handle, wide(RUN).as_ptr(), 0, null(), 0, access, null(), &mut key, null_mut()) };
        if status != 0 {
            return Err(status);
        }
        let out = work(key);
        unsafe { RegCloseKey(key) };
        Ok(out)
    }

    pub fn present() -> bool {
        with_key(KEY_QUERY_VALUE, |key| unsafe { RegQueryValueExW(key, wide(NAME).as_ptr(), null_mut(), null_mut(), null_mut(), null_mut()) })
            == Ok(0)
    }

    pub fn write(command: &str) -> Result<(), i32> {
        let text = wide(command);
        let status =
            with_key(KEY_SET_VALUE, |key| unsafe { RegSetValueExW(key, wide(NAME).as_ptr(), 0, REG_SZ, text.as_ptr() as *const u8, (text.len() * 2) as u32) })?;
        if status == 0 { Ok(()) } else { Err(status) }
    }

    pub fn remove() -> Result<(), i32> {
        match with_key(KEY_SET_VALUE, |key| unsafe { RegDeleteValueW(key, wide(NAME).as_ptr()) })? {
            0 | NOT_FOUND => Ok(()),
            status => Err(status),
        }
    }
}

#[cfg(any(windows, wikkey_check_windows))]
pub fn enabled() -> bool {
    run_key::present()
}

#[cfg(any(windows, wikkey_check_windows))]
pub fn set(on: bool) -> Result<(), String> {
    let done = if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        run_key::write(&format!("\"{}\" --hidden", exe.to_string_lossy()))
    } else {
        run_key::remove()
    };
    done.map_err(|code| format!("Windows would not change the list of programs opened at sign-in (error {code})."))
}

#[cfg(not(any(target_os = "macos", windows, wikkey_check_windows)))]
pub fn enabled() -> bool {
    false
}
#[cfg(not(any(target_os = "macos", windows, wikkey_check_windows)))]
pub fn set(_on: bool) -> Result<(), String> {
    Err("Opening at login is not available on this system.".into())
}
