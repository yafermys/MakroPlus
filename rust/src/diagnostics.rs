//! Local error log and a problem report that leaves personal data out.
use std::io::Write;
use std::path::PathBuf;

/// The log is cut back to its newest half when it grows past this size.
const MAX_LOG: u64 = 512 * 1024;
pub const ISSUES: &str = "https://github.com/yafermys/MakroPlus/issues/new";

pub fn log_path() -> PathBuf {
    crate::storage::data_dir().join("errors.log")
}

/// Append one error line. Never fails: a broken log must not break a shortcut.
pub fn record(source: &str, message: &str) {
    let path = log_path();
    let _ = std::fs::create_dir_all(crate::storage::data_dir());
    if std::fs::metadata(&path).map(|m| m.len() > MAX_LOG).unwrap_or(false) {
        if let Ok(text) = std::fs::read_to_string(&path) {
            let keep: Vec<&str> = text.lines().collect();
            let half = keep[keep.len() / 2..].join("\n");
            let _ = std::fs::write(&path, half + "\n");
        }
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let line = format!("{} [{}] {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), one_line(source), one_line(message));
        let _ = writeln!(f, "{line}");
    }
}

/// Write panics to the log before the default handler runs.
pub fn install_panic_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let place = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let msg = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        record("panic", &format!("{msg} at {place}"));
        default(info);
    }));
}

fn one_line(s: &str) -> String {
    s.replace(['\r', '\n'], " ")
}

/// Replace the user's home folder and account name so a report names no person.
pub fn redact(text: &str, home: &str, user: &str) -> String {
    let email = regex::Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}").unwrap();
    let mut out = email.replace_all(text, "<email>").into_owned();
    for h in [home.to_string(), home.replace('\\', "/")] {
        if h.len() > 3 {
            out = replace_ignore_case(&out, &h, "~");
        }
    }
    if user.len() > 2 {
        out = replace_ignore_case(&out, user, "<user>");
    }
    out
}

fn replace_ignore_case(text: &str, needle: &str, with: &str) -> String {
    let re = regex::Regex::new(&format!("(?i){}", regex::escape(needle))).unwrap();
    re.replace_all(text, regex::NoExpand(with)).into_owned()
}

/// Version, platform, counts and the last errors. No shortcut contents, history, clipboard or keys.
pub fn report(st: &crate::model::State) -> String {
    let home = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default();
    let user = std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" }).unwrap_or_default();
    let errors = std::fs::read_to_string(log_path()).unwrap_or_default();
    let last: Vec<&str> = errors.lines().rev().take(40).collect::<Vec<_>>().into_iter().rev().collect();
    let enabled = st.bindings.iter().filter(|b| b.enabled).count();
    let mut kinds: Vec<String> = st.bindings.iter().map(|b| b.kind.clone()).collect();
    kinds.sort();
    kinds.dedup();
    let text = format!(
        "Makro+ {version}\nOS: {os} {arch}{portable}\nShortcuts: {total} ({enabled} enabled), kinds: {kinds}\nPaused: {paused}\n\nLast errors:\n{errors}\n",
        version = env!("CARGO_PKG_VERSION"),
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        portable = if crate::storage::is_portable() { ", portable" } else { "" },
        total = st.bindings.len(),
        kinds = kinds.join(", "),
        paused = st.paused,
        errors = if last.is_empty() { "(none)".to_string() } else { last.join("\n") },
    );
    redact(&text, &home, &user)
}

#[cfg(test)]
mod tests {
    #[test]
    fn redacts_personal_data() {
        let text = r"C:\Users\Example\Desktop\a.txt failed; c:/users/example/x; mail me.example@mail.test; user Example";
        let out = super::redact(text, r"C:\Users\Example", "Example");
        assert!(!out.to_lowercase().contains("example"), "{out}");
        assert!(out.contains(r"~\Desktop\a.txt"));
        assert!(out.contains("<email>"));
    }
}
