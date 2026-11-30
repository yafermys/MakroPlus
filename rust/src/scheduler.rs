//! Time-of-day and application-start triggers.
use crate::i18n::t;
use crate::model::{Binding, Trigger};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

/// "HH:MM" → minutes after midnight.
pub fn parse_time(s: &str) -> Option<u32> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

pub fn validate(tr: &Trigger) -> Option<String> {
    match tr.kind.as_str() {
        "time" => {
            if parse_time(&tr.time).is_none() {
                Some(t("Enter the time as HH:MM, e.g. 09:30.", "Saati SS:DD olarak girin, örn. 09:30.").into())
            } else if tr.days.iter().any(|d| !(1..=7).contains(d)) {
                Some(t("Invalid weekday.", "Geçersiz gün.").into())
            } else {
                None
            }
        }
        "app" => (tr.app_path.trim().is_empty()).then(|| t("Choose the application.", "Uygulamayı seçin.").into()),
        _ => Some(t("Choose a trigger.", "Bir tetikleyici seçin.").into()),
    }
}

/// Whether a time trigger is due at `minute` of `weekday` (1 = Monday) and did not run today.
pub fn time_due(tr: &Trigger, weekday: u8, minute: u32, last_run_day: Option<&str>, today: &str) -> bool {
    tr.kind == "time"
        && parse_time(&tr.time) == Some(minute)
        && (tr.days.is_empty() || tr.days.contains(&weekday))
        && last_run_day != Some(today)
}

/// Applications that newly appeared since the last look.
pub fn started<'a>(before: &HashSet<String>, now: &'a HashSet<String>) -> Vec<&'a String> {
    now.iter().filter(|p| !before.contains(*p)).collect()
}

/// Checks triggers every few seconds on its own thread.
pub fn start() {
    std::thread::Builder::new()
        .name("makro-scheduler".into())
        .spawn(|| {
            let mut ran: HashMap<String, String> = HashMap::new();
            let mut running: Option<HashSet<String>> = None;
            loop {
                std::thread::sleep(Duration::from_secs(3));
                let (bindings, paused): (Vec<Binding>, bool) = {
                    let st = crate::app_state().lock();
                    let profile = st.active_profile().cloned();
                    (st.bindings.iter().filter(|b| b.enabled && b.trigger.is_some() && crate::model::State::profile_active(b, profile.as_ref())).cloned().collect(), st.paused)
                };
                if bindings.is_empty() {
                    running = None;
                    continue;
                }
                let now = chrono::Local::now();
                let today = now.format("%Y-%m-%d").to_string();
                let minute = now.format("%H").to_string().parse::<u32>().unwrap_or(0) * 60 + now.format("%M").to_string().parse::<u32>().unwrap_or(0);
                let weekday = now.format("%u").to_string().parse::<u8>().unwrap_or(1);
                // Process paths of visible windows, lower-cased for comparison.
                let apps_needed = bindings.iter().any(|b| b.trigger.as_ref().map(|t| t.kind == "app").unwrap_or(false));
                let current: HashSet<String> = if apps_needed { crate::win::top_windows().into_iter().map(|w| crate::win::window_process_path(w).to_lowercase()).filter(|p| !p.is_empty()).collect() } else { HashSet::new() };
                for b in &bindings {
                    let Some(tr) = &b.trigger else { continue };
                    let fire = match tr.kind.as_str() {
                        "time" => time_due(tr, weekday, minute, ran.get(&b.id).map(|s| s.as_str()), &today),
                        // The first look only learns what is already open.
                        "app" => running.as_ref().map(|before| started(before, &current).iter().any(|p| crate::win::same_path(p, &tr.app_path))).unwrap_or(false),
                        _ => false,
                    };
                    if fire && !paused {
                        ran.insert(b.id.clone(), today.clone());
                        crate::actions::submit(b.clone(), crate::win::foreground());
                    }
                }
                if apps_needed {
                    running = Some(current);
                }
            }
        })
        .expect("scheduler thread");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_triggers() {
        assert_eq!(parse_time("09:30"), Some(570));
        assert_eq!(parse_time("24:00"), None);
        assert_eq!(parse_time("9:5"), Some(545));
        let tr = Trigger { kind: "time".into(), time: "09:30".into(), days: vec![1, 2, 3, 4, 5], ..Default::default() };
        assert!(time_due(&tr, 1, 570, None, "2026-11-30"));
        assert!(!time_due(&tr, 6, 570, None, "2026-11-30"));
        assert!(!time_due(&tr, 1, 571, None, "2026-11-30"));
        assert!(!time_due(&tr, 1, 570, Some("2026-11-30"), "2026-11-30"));
        assert!(validate(&tr).is_none());
        assert!(validate(&Trigger { kind: "time".into(), time: "x".into(), ..Default::default() }).is_some());
    }

    #[test]
    fn app_start_detection() {
        let before: HashSet<String> = ["a.exe".to_string()].into();
        let now: HashSet<String> = ["a.exe".to_string(), "b.exe".to_string()].into();
        assert_eq!(started(&before, &now), vec![&"b.exe".to_string()]);
    }
}
