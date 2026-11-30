//! Text expansion page: abbreviations that turn into saved text while typing.
use super::{accent_button, app_combo, card, header, muted, section, App};
use crate::i18n::{t, ts};
use crate::model::{Expansion, State};
use eframe::egui::{self, RichText};

#[derive(Default)]
pub struct ExpansionsState {
    pub draft: Option<Expansion>,
    pub error: String,
}

pub fn show(app: &mut App, ui: &mut egui::Ui, st: &mut State) {
    let c = app.c;
    header(
        ui,
        &c,
        t("Text expansion", "Metin genişletme"),
        t(
            "Type an abbreviation such as ;address anywhere and Makro+ replaces it with the full text. Variables like {date} and {clipboard} work in the text.",
            "Herhangi bir yerde ;adres gibi bir kısaltma yazın, Makro+ onu tam metinle değiştirir. Metinde {date} ve {clipboard} gibi değişkenler çalışır.",
        ),
    );
    let mut dirty = false;
    let mut remove = None;
    ui.horizontal(|ui| {
        if accent_button(ui, &c, t("+ New expansion", "+ Yeni genişletme")).clicked() {
            app.expansions.draft = Some(Expansion { abbreviation: ";".into(), ..Default::default() });
            app.expansions.error.clear();
        }
        if crate::platform::OS == "linux" {
            muted(ui, &c, t("Linux: abbreviations are read with a US keyboard layout.", "Linux: kısaltmalar ABD klavye düzeniyle okunur."));
        }
    });
    ui.add_space(8.0);
    if let Some(mut d) = app.expansions.draft.take() {
        let mut keep = true;
        card(ui, &c, |ui| {
            ui.set_width(ui.available_width());
            section(ui, &c, t("Expansion", "Genişletme"));
            ui.horizontal(|ui| {
                ui.label(t("Abbreviation", "Kısaltma"));
                ui.add(egui::TextEdit::singleline(&mut d.abbreviation).hint_text(";adres").desired_width(180.0));
                ui.label(t("Only in", "Yalnızca"));
                app_combo(ui, "exp-app", &mut d.app_path, &mut st.application_paths, true, t("All applications", "Tüm uygulamalar"), 260.0);
            });
            ui.label(t("Text", "Metin"));
            ui.add(egui::TextEdit::multiline(&mut d.text).desired_rows(4).desired_width(f32::INFINITY));
            if !app.expansions.error.is_empty() {
                ui.label(RichText::new(&app.expansions.error).color(ui.visuals().error_fg_color));
            }
            ui.horizontal(|ui| {
                if accent_button(ui, &c, t("Save", "Kaydet")).clicked() {
                    match crate::expansion::validate(&d, &st.expansions) {
                        Some(e) => app.expansions.error = e,
                        None => {
                            match st.expansions.iter_mut().find(|e| e.id == d.id) {
                                Some(e) => *e = d.clone(),
                                None => st.expansions.push(d.clone()),
                            }
                            dirty = true;
                            keep = false;
                        }
                    }
                }
                if ui.button(t("Cancel", "İptal")).clicked() {
                    keep = false;
                }
            });
        });
        if keep {
            app.expansions.draft = Some(d);
        }
        ui.add_space(8.0);
    }
    if st.expansions.is_empty() {
        muted(ui, &c, t("No expansions yet.", "Henüz genişletme yok."));
    }
    egui::ScrollArea::vertical().id_salt("expansions").show(ui, |ui| {
        for e in st.expansions.iter_mut() {
            card(ui, &c, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    dirty |= ui.checkbox(&mut e.enabled, "").changed();
                    ui.label(RichText::new(&e.abbreviation).family(super::bold()).color(c.accent));
                    ui.label("→");
                    ui.label(crate::model::short(&e.text, 70));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(t("Delete", "Sil")).clicked() {
                            remove = Some(e.id.clone());
                        }
                        if ui.button(t("Edit", "Düzenle")).clicked() {
                            app.expansions.draft = Some(e.clone());
                            app.expansions.error.clear();
                        }
                        let scope = if e.app_path.is_empty() { t("everywhere", "her yerde").to_string() } else { crate::apps::display_name(&e.app_path) };
                        muted(ui, &c, &ts(format!("{scope} • used {}×", e.uses), format!("{scope} • {} kez kullanıldı", e.uses)));
                    });
                });
            });
            ui.add_space(4.0);
        }
    });
    if let Some(id) = remove {
        st.expansions.retain(|e| e.id != id);
        dirty = true;
    }
    if dirty {
        app.commit(st);
    }
}
