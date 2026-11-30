//! Starter packs: ready-made shortcuts added with one click.
use crate::i18n::{t, ts};
use crate::keys::{MOD_ALT, MOD_CTRL};
use crate::model::{ActionStep, Binding, Expansion, State};

pub struct Pack {
    pub id: &'static str,
    pub name: (&'static str, &'static str),
    pub description: (&'static str, &'static str),
}

pub const PACKS: &[Pack] = &[
    Pack { id: "fix", name: ("Text fixes", "Metin düzeltme"), description: ("Ctrl+Alt+F fixes spelling in the selected text with AI.", "Ctrl+Alt+F seçili metnin yazımını yapay zekâ ile düzeltir.") },
    Pack { id: "translate", name: ("Translation", "Çeviri"), description: ("Ctrl+Alt+E translates the selection to English, Ctrl+Alt+R to Turkish.", "Ctrl+Alt+E seçimi İngilizceye, Ctrl+Alt+R Türkçeye çevirir.") },
    Pack { id: "windows", name: ("Window layout", "Pencere düzeni"), description: ("Ctrl+Alt+← / → puts a window on a screen half, Ctrl+Alt+↑ maximises, Ctrl+Alt+M moves it to the next monitor.", "Ctrl+Alt+← / → pencereyi ekranın yarısına koyar, Ctrl+Alt+↑ büyütür, Ctrl+Alt+M sonraki monitöre taşır.") },
    Pack { id: "screenshot", name: ("Screenshot", "Ekran görüntüsü"), description: ("Ctrl+Alt+S captures a screen region to the clipboard.", "Ctrl+Alt+S bir ekran bölgesini panoya yakalar.") },
    Pack { id: "expansions", name: ("Text expansions", "Metin genişletmeleri"), description: ("Type ;date, ;time or ;now to insert the current date and time.", "Güncel tarih ve saat için ;tarih, ;saat veya ;simdi yazın.") },
];

fn workflow(name: &str, mods: i32, key: i32, steps: Vec<ActionStep>) -> Binding {
    Binding { name: name.into(), mods, key, kind: "Workflow".into(), steps: Some(steps), ..Default::default() }
}

fn ai_on_selection(instruction: &str) -> Vec<ActionStep> {
    vec![
        ActionStep { var: Some("selection".into()), ..ActionStep::new("Copy selection") },
        ActionStep { instruction: Some(instruction.into()), text: "{selection}".into(), output: Some("paste".into()), ..ActionStep::new("AI") },
    ]
}

fn window(text: &str) -> Vec<ActionStep> {
    vec![ActionStep { text: text.into(), ..ActionStep::new("Window action") }]
}

/// The shortcuts and expansions a pack adds.
pub fn contents(id: &str) -> (Vec<Binding>, Vec<Expansion>) {
    let ca = MOD_CTRL | MOD_ALT;
    match id {
        "fix" => (vec![workflow(t("Fix selected text", "Seçili metni düzelt"), ca, 70, ai_on_selection("Fix spelling and grammar. Keep the meaning, tone and language. Return only the corrected text."))], vec![]),
        "translate" => (
            vec![
                workflow(t("Translate selection to English", "Seçimi İngilizceye çevir"), ca, 69, ai_on_selection("Translate to English. Return only the translation.")),
                workflow(t("Translate selection to Turkish", "Seçimi Türkçeye çevir"), ca, 82, ai_on_selection("Translate to Turkish. Return only the translation.")),
            ],
            vec![],
        ),
        "windows" => (
            vec![
                workflow(t("Window to left half", "Pencereyi sol yarıya al"), ca, 37, window("snap-left")),
                workflow(t("Window to right half", "Pencereyi sağ yarıya al"), ca, 39, window("snap-right")),
                workflow(t("Maximise window", "Pencereyi büyüt"), ca, 38, window("maximize")),
                workflow(t("Window to next monitor", "Pencereyi sonraki monitöre taşı"), ca, 77, window("next-monitor")),
            ],
            vec![],
        ),
        "screenshot" => (vec![Binding { name: t("Capture a screen region", "Ekran bölgesi yakala").into(), mods: ca, key: 83, kind: "System".into(), target: "screenshot".into(), ..Default::default() }], vec![]),
        "expansions" => (
            vec![],
            vec![
                Expansion { abbreviation: t(";date", ";tarih").into(), text: "{date}".into(), ..Default::default() },
                Expansion { abbreviation: t(";time", ";saat").into(), text: "{time}".into(), ..Default::default() },
                Expansion { abbreviation: t(";now", ";simdi").into(), text: "{datetime}".into(), ..Default::default() },
            ],
        ),
        _ => (vec![], vec![]),
    }
}

/// Add a pack. Shortcuts that clash with existing ones are added switched off.
pub fn add(st: &mut State, id: &str) -> String {
    let (bindings, expansions) = contents(id);
    let mut added = 0;
    let mut off = 0;
    for mut b in bindings {
        if st.bindings.iter().any(|x| x.name == b.name && x.kind == b.kind) {
            continue;
        }
        if crate::rules::validate(&b, &st.bindings).is_some() {
            b.enabled = false;
            off += 1;
        }
        st.bindings.push(b);
        added += 1;
    }
    for e in expansions {
        if st.expansions.iter().any(|x| x.abbreviation == e.abbreviation) {
            continue;
        }
        st.expansions.push(e);
        added += 1;
    }
    if off > 0 {
        ts(format!("{added} added; {off} were switched off because their keys are taken."), format!("{added} eklendi; tuşları dolu olan {off} tanesi kapalı eklendi."))
    } else {
        ts(format!("{added} added."), format!("{added} eklendi."))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn packs_are_valid() {
        let _events = crate::test_events();
        for p in super::PACKS {
            let (bindings, expansions) = super::contents(p.id);
            assert!(!bindings.is_empty() || !expansions.is_empty(), "{}", p.id);
            for b in &bindings {
                assert_eq!(crate::rules::validate(b, &[]), None, "{}", b.name);
            }
            for e in &expansions {
                assert_eq!(crate::expansion::validate(e, &[]), None, "{}", e.abbreviation);
            }
        }
    }
}
