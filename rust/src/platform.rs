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

/// Window step actions: (id, English, Turkish).
pub const WINDOW_ACTIONS: &[(&str, &str, &str)] = &[
    ("minimize", "Minimize", "Simge durumuna küçült"),
    ("maximize", "Maximize", "Ekranı kapla"),
    ("restore", "Restore", "Geri getir"),
    ("close", "Close", "Kapat"),
    ("topmost", "Always on top", "Her zaman üstte"),
    ("untopmost", "Not on top", "Üstte değil"),
    ("snap-left", "Left half of the screen", "Ekranın sol yarısı"),
    ("snap-right", "Right half of the screen", "Ekranın sağ yarısı"),
    ("snap-top", "Top half of the screen", "Ekranın üst yarısı"),
    ("snap-bottom", "Bottom half of the screen", "Ekranın alt yarısı"),
    ("center", "Center on the screen", "Ekranda ortala"),
    ("next-monitor", "Move to the next monitor", "Sonraki monitöre taşı"),
];

/// Rectangles are (left, top, right, bottom). Returns where the window goes.
pub fn place_rect(how: &str, window: (i32, i32, i32, i32), work: (i32, i32, i32, i32), next_work: Option<(i32, i32, i32, i32)>) -> Option<(i32, i32, i32, i32)> {
    let (l, t, r, b) = work;
    let (w, h) = (r - l, b - t);
    let (ww, wh) = ((window.2 - window.0).min(w), (window.3 - window.1).min(h));
    Some(match how {
        "snap-left" => (l, t, l + w / 2, b),
        "snap-right" => (l + w / 2, t, r, b),
        "snap-top" => (l, t, r, t + h / 2),
        "snap-bottom" => (l, t + h / 2, r, b),
        "center" => {
            let x = l + (w - ww) / 2;
            let y = t + (h - wh) / 2;
            (x, y, x + ww, y + wh)
        }
        "next-monitor" => {
            let (nl, nt, nr, nb) = next_work?;
            // Keep the window's relative position and size on the new monitor.
            let (nw, nh) = (nr - nl, nb - nt);
            let fx = (window.0 - l) as f64 / w.max(1) as f64;
            let fy = (window.1 - t) as f64 / h.max(1) as f64;
            let sw = ((ww as f64 / w.max(1) as f64) * nw as f64).round() as i32;
            let sh = ((wh as f64 / h.max(1) as f64) * nh as f64).round() as i32;
            let x = (nl + (fx * nw as f64).round() as i32).clamp(nl, (nr - sw).max(nl));
            let y = (nt + (fy * nh as f64).round() as i32).clamp(nt, (nb - sh).max(nt));
            (x, y, x + sw, y + sh)
        }
        _ => return None,
    })
}

/// Move or resize a window for one of the placement actions.
#[cfg(windows)]
pub fn place_window(w: crate::win::Hwnd, how: &str) -> Result<(), String> {
    let rect = crate::win::window_rect(w).ok_or("window")?;
    let work = crate::win::monitor_work_area(w).ok_or("monitor")?;
    let areas = crate::win::monitor_work_areas();
    let next = areas.iter().position(|a| *a == work).map(|i| areas[(i + 1) % areas.len()]).filter(|a| *a != work);
    if how == "next-monitor" && next.is_none() {
        return Err(crate::i18n::t("There is only one monitor.", "Yalnızca bir monitör var.").into());
    }
    let (l, t, r, b) = place_rect(how, rect, work, next).ok_or("placement")?;
    crate::win::set_window_rect(w, l, t, r - l, b - t);
    Ok(())
}

#[cfg(not(windows))]
pub fn place_window(_w: crate::win::Hwnd, _how: &str) -> Result<(), String> {
    Err(crate::i18n::t("Placing windows is available on Windows only for now.", "Pencere yerleştirme şimdilik yalnızca Windows'ta kullanılabilir.").into())
}

#[cfg(test)]
mod place_tests {
    use super::place_rect;
    #[test]
    fn places_windows() {
        let work = (0, 0, 1920, 1040);
        assert_eq!(place_rect("snap-left", (100, 100, 900, 700), work, None), Some((0, 0, 960, 1040)));
        assert_eq!(place_rect("snap-bottom", (100, 100, 900, 700), work, None), Some((0, 520, 1920, 1040)));
        assert_eq!(place_rect("center", (0, 0, 800, 600), work, None), Some((560, 220, 1360, 820)));
        // Same relative spot and size on a monitor to the right with a different size.
        assert_eq!(place_rect("next-monitor", (0, 0, 960, 520), work, Some((1920, 0, 3200, 720))), Some((1920, 0, 2560, 360)));
        assert_eq!(place_rect("next-monitor", (0, 0, 960, 520), work, None), None);
        assert_eq!(place_rect("unknown", (0, 0, 1, 1), work, None), None);
    }
}
