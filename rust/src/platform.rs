//! Small cross-platform facade used by shared code.

/// Whether the main window is currently shown (not hidden in the tray or minimised).
#[cfg(windows)]
pub fn main_window_visible() -> bool {
    let w = crate::shell::MAIN_WINDOW.load(std::sync::atomic::Ordering::Relaxed);
    if w == 0 {
        return true;
    }
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible(w as _) != 0 && windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(w as _) == 0 }
}

#[cfg(not(windows))]
pub fn main_window_visible() -> bool {
    crate::shell::MAIN_VISIBLE.load(std::sync::atomic::Ordering::Relaxed)
}

pub const OS: &str = if cfg!(windows) { "windows" } else { "linux" };

/// A path that can be registered as an application on this OS.
pub fn is_app_path(p: &str) -> bool {
    if p.trim().is_empty() {
        return false;
    }
    if cfg!(windows) {
        p.to_lowercase().ends_with(".exe") && std::path::Path::new(p).is_absolute()
    } else {
        std::path::Path::new(p).is_absolute()
    }
}

pub fn is_windows() -> bool {
    cfg!(windows)
}

/// The OS light/dark app setting, read once at startup. `None` when it cannot be told.
pub fn system_prefers_dark() -> Option<bool> {
    static DARK: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    *DARK.get_or_init(read_system_dark)
}

#[cfg(windows)]
fn read_system_dark() -> Option<bool> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").ok()?;
    let light: u32 = key.get_value("AppsUseLightTheme").ok()?;
    Some(light == 0)
}

#[cfg(not(windows))]
fn read_system_dark() -> Option<bool> {
    if let Some(dark) = std::env::var("GTK_THEME").ok().and_then(|t| gtk_theme_dark(&t)) {
        return Some(dark);
    }
    let run = |cmd: &str, args: &[&str]| -> Option<String> {
        let out = std::process::Command::new(cmd).args(args).stderr(std::process::Stdio::null()).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    };
    // freedesktop appearance portal (GNOME, KDE and others).
    let portal = run(
        "dbus-send",
        &["--session", "--print-reply", "--reply-timeout=1000", "--dest=org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop", "org.freedesktop.portal.Settings.Read", "string:org.freedesktop.appearance", "string:color-scheme"],
    );
    if let Some(dark) = portal.as_deref().and_then(portal_dark) {
        return Some(dark);
    }
    if let Some(scheme) = run("gsettings", &["get", "org.gnome.desktop.interface", "color-scheme"]) {
        match scheme.trim().trim_matches('\'') {
            "prefer-dark" => return Some(true),
            "prefer-light" => return Some(false),
            _ => {}
        }
    }
    run("gsettings", &["get", "org.gnome.desktop.interface", "gtk-theme"]).and_then(|t| gtk_theme_dark(&t))
}

/// Portal `color-scheme` reply: 1 = prefer dark, 2 = prefer light, 0 = no preference.
#[cfg_attr(windows, allow(dead_code))]
fn portal_dark(reply: &str) -> Option<bool> {
    let value = reply.rsplit("uint32").next()?.split_whitespace().next()?;
    match value.parse::<u32>().ok()? {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

/// A GTK theme name such as `Adwaita:dark` or `'Yaru-dark'`.
#[cfg_attr(windows, allow(dead_code))]
fn gtk_theme_dark(name: &str) -> Option<bool> {
    let name = name.trim().trim_matches('\'').to_lowercase();
    if name.is_empty() {
        return None;
    }
    Some(name.contains("dark"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_system_theme_replies() {
        let reply = "method return time=1 sender=:1.4 -> destination=:1.9 serial=7 reply_serial=2\n   variant       variant          uint32 1\n";
        assert_eq!(super::portal_dark(reply), Some(true));
        assert_eq!(super::portal_dark("   variant       variant          uint32 2\n"), Some(false));
        assert_eq!(super::portal_dark("   variant       variant          uint32 0\n"), None);
        assert_eq!(super::portal_dark("Error org.freedesktop.DBus.Error.ServiceUnknown"), None);
        assert_eq!(super::gtk_theme_dark("'Yaru-dark'\n"), Some(true));
        assert_eq!(super::gtk_theme_dark("Adwaita:dark"), Some(true));
        assert_eq!(super::gtk_theme_dark("'Adwaita'"), Some(false));
        assert_eq!(super::gtk_theme_dark(""), None);
    }
}
