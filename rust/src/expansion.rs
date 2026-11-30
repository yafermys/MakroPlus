//! Text expansion: typing an abbreviation such as `;adres` replaces it with saved text.
use crate::model::{ActionStep, Binding, Expansion};

/// Characters remembered from recent typing; longer abbreviations are not allowed.
pub const MAX_ABBREVIATION: usize = 32;

/// Keys that move the caret or submit text: what was typed before them no longer counts.
pub fn breaks_typing(vk: i32) -> bool {
    matches!(vk, 9 | 13 | 27 | 33..=40 | 45 | 46) || crate::keys::is_pointer(vk)
}

/// Recent typing, newest character last.
#[derive(Default)]
pub struct Typed {
    chars: Vec<char>,
}

impl Typed {
    pub fn clear(&mut self) {
        self.chars.clear();
    }
    pub fn backspace(&mut self) {
        self.chars.pop();
    }
    pub fn push(&mut self, c: char) {
        self.chars.push(c);
        if self.chars.len() > MAX_ABBREVIATION {
            self.chars.remove(0);
        }
    }
    /// Cheap check before the foreground app is looked up.
    pub fn ends_with_any(&self, list: &[Expansion]) -> bool {
        let typed: String = self.chars.iter().collect();
        list.iter().any(|e| e.enabled && !e.abbreviation.is_empty() && typed.ends_with(&e.abbreviation))
    }
    /// The expansion whose abbreviation was just completed. Longer abbreviations win.
    pub fn completed<'a>(&self, list: &'a [Expansion], app: &str) -> Option<&'a Expansion> {
        let typed: String = self.chars.iter().collect();
        list.iter()
            .filter(|e| e.enabled && !e.abbreviation.is_empty() && typed.ends_with(&e.abbreviation))
            .filter(|e| e.app_path.is_empty() || crate::win::same_path(&e.app_path, app))
            .max_by_key(|e| e.abbreviation.chars().count())
    }
}

/// Whether an abbreviation can be typed and recognised.
pub fn validate(e: &Expansion, all: &[Expansion]) -> Option<String> {
    use crate::i18n::{t, ts};
    let n = e.abbreviation.chars().count();
    if n < 2 || n > MAX_ABBREVIATION {
        return Some(ts(format!("The abbreviation needs 2–{MAX_ABBREVIATION} characters."), format!("Kısaltma 2–{MAX_ABBREVIATION} karakter olmalı.")));
    }
    if e.abbreviation.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Some(t("The abbreviation cannot contain spaces.", "Kısaltma boşluk içeremez.").into());
    }
    if e.text.is_empty() {
        return Some(t("Enter the text to insert.", "Eklenecek metni girin.").into());
    }
    if all.iter().any(|o| o.id != e.id && o.enabled && o.abbreviation == e.abbreviation && o.app_path == e.app_path) {
        return Some(t("Another expansion already uses this abbreviation.", "Bu kısaltmayı başka bir genişletme kullanıyor.").into());
    }
    None
}

/// The workflow that erases the abbreviation and types the text.
pub fn binding(e: &Expansion) -> Binding {
    let mut steps: Vec<ActionStep> = (0..e.abbreviation.chars().count()).map(|_| ActionStep { key: 8, ..ActionStep::new("Key") }).collect();
    // Long or multi-line text is pasted (and the clipboard restored); short text is typed.
    let kind = if e.text.chars().count() > 200 || e.text.contains('\n') { "Paste text" } else { "Text" };
    steps.push(ActionStep { text: e.text.clone(), ..ActionStep::new(kind) });
    Binding { name: format!("{} {}", crate::i18n::t("Text expansion", "Metin genişletme"), e.abbreviation), id: format!("expansion-{}", e.id), kind: "Workflow".into(), steps: Some(steps), ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exp(abbr: &str, app: &str) -> Expansion {
        Expansion { abbreviation: abbr.into(), text: "x".into(), app_path: app.into(), ..Default::default() }
    }

    #[test]
    fn finds_completed_abbreviation() {
        let list = vec![exp(";ad", ""), exp(";adres", ""), exp(";imza", "C:\\Apps\\mail.exe")];
        let mut typed = Typed::default();
        for c in "yaz ;adre".chars() {
            typed.push(c);
        }
        assert!(typed.completed(&list, "").is_none());
        typed.push('s');
        assert_eq!(typed.completed(&list, "").unwrap().abbreviation, ";adres");
        typed.clear();
        for c in ";imza".chars() {
            typed.push(c);
        }
        assert!(typed.completed(&list, "C:\\Apps\\other.exe").is_none());
        assert!(typed.completed(&list, "c:\\apps\\MAIL.exe").is_some());
        typed.backspace();
        assert!(typed.completed(&list, "c:\\apps\\mail.exe").is_none());
    }

    #[test]
    fn builds_the_replacement_workflow() {
        let b = binding(&Expansion { abbreviation: ";ad".into(), text: "Ankara".into(), ..Default::default() });
        let steps = b.steps();
        assert_eq!(steps.len(), 4);
        assert!(steps[..3].iter().all(|s| s.kind == "Key" && s.key == 8));
        assert_eq!(steps[3].kind, "Text");
        let long = binding(&Expansion { abbreviation: ";ad".into(), text: "a\nb".into(), ..Default::default() });
        assert_eq!(long.steps()[3].kind, "Paste text");
    }

    #[test]
    fn validates_abbreviations() {
        assert!(validate(&exp(";", ""), &[]).is_some());
        assert!(validate(&exp("; a", ""), &[]).is_some());
        let a = exp(";ad", "");
        assert!(validate(&a, &[]).is_none());
        assert!(validate(&exp(";ad", ""), &[a]).is_some());
    }
}
