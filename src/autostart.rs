//! Cross-platform "Launch silently at login" helper:
//! - Windows: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
//! - macOS: `~/Library/LaunchAgents/io.dazi.keytracker.plist`
//! - Linux: `~/.config/autostart/dazi.desktop`

#[cfg(windows)]
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
#[cfg(windows)]
const VALUE_NAME: &str = "DaziKeyTracker";

#[cfg(windows)]
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(target_os = "macos")]
fn plist_path() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(|h| {
        std::path::PathBuf::from(h)
            .join("Library")
            .join("LaunchAgents")
            .join("io.dazi.keytracker.plist")
    })
}

#[cfg(all(unix, not(target_os = "macos")))]
fn desktop_path() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))?;
    Some(base.join("autostart").join("dazi.desktop"))
}

pub fn is_enabled() -> bool {
    #[cfg(windows)]
    {
        use std::ptr;
        use windows_sys::Win32::System::Registry::{
            HKEY, HKEY_CURRENT_USER, KEY_READ, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
        };

        let subkey = to_wide(RUN_KEY);
        let value = to_wide(VALUE_NAME);
        let mut hkey: HKEY = ptr::null_mut();
        unsafe {
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
                return false;
            }
            let mut kind = 0u32;
            let mut size = 0u32;
            let status = RegQueryValueExW(
                hkey,
                value.as_ptr(),
                ptr::null_mut(),
                &mut kind,
                ptr::null_mut(),
                &mut size,
            );
            RegCloseKey(hkey);
            status == 0 && size > 0
        }
    }

    #[cfg(target_os = "macos")]
    {
        plist_path().is_some_and(|p| p.exists())
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        desktop_path().is_some_and(|p| p.exists())
    }
}

pub fn set_enabled(enable: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::ptr;
        use windows_sys::Win32::System::Registry::{
            HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW,
            RegOpenKeyExW, RegSetValueExW,
        };

        let subkey = to_wide(RUN_KEY);
        let value = to_wide(VALUE_NAME);
        let mut hkey: HKEY = ptr::null_mut();
        unsafe {
            let status = RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut hkey,
            );
            if status != 0 {
                return Err(format!("Failed to open Run registry key (code {status})"));
            }

            let result = if enable {
                let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                let cmd = format!("\"{}\" --silent", exe.display());
                let wide = to_wide(&cmd);
                let byte_len = (wide.len() * 2) as u32;
                let st = RegSetValueExW(
                    hkey,
                    value.as_ptr(),
                    0,
                    REG_SZ,
                    wide.as_ptr() as *const u8,
                    byte_len,
                );
                if st == 0 {
                    Ok(())
                } else {
                    Err(format!("Failed to write startup key (code {st})"))
                }
            } else {
                let st = RegDeleteValueW(hkey, value.as_ptr());
                if st == 0 || st == 2 {
                    Ok(())
                } else {
                    Err(format!("Failed to delete startup key (code {st})"))
                }
            };

            RegCloseKey(hkey);
            result
        }
    }

    #[cfg(target_os = "macos")]
    {
        let path = plist_path().ok_or_else(|| "HOME not set".to_owned())?;
        if enable {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let plist = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>io.dazi.keytracker</string>
    <key>ProgramArguments</key>
    <array>
        <string>{}</string>
        <string>--silent</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
</dict>
</plist>
"#,
                exe.display()
            );
            std::fs::write(&path, plist).map_err(|e| e.to_string())
        } else {
            if path.exists() {
                std::fs::remove_file(&path).map_err(|e| e.to_string())?;
            }
            Ok(())
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let path = desktop_path().ok_or_else(|| "HOME not set".to_owned())?;
        if enable {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let desktop = format!(
                "[Desktop Entry]\nType=Application\nName=Dazi\nExec=\"{}\" --silent\nX-GNOME-Autostart-enabled=true\n",
                exe.display()
            );
            std::fs::write(&path, desktop).map_err(|e| e.to_string())
        } else {
            if path.exists() {
                std::fs::remove_file(&path).map_err(|e| e.to_string())?;
            }
            Ok(())
        }
    }
}
