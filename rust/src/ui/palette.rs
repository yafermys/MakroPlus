//! Command palette: find a shortcut by name and run it.
use super::App;
use crate::i18n::t;
use crate::model::{Binding, State};
use eframe::egui::{self, RichText};

#[derive(Default)]
pub struct PaletteState {
    pub open: bool,
    pub query: String,
    pub selected: usize,
    pub focus: bool,
    /// The window was hidden before the palette opened, so hide it again afterwards.
    pub hide_after: bool,
}

impl PaletteState {
    pub fn show(&mut self, hide_after: bool) {
        self.hide_after = hide_after;
        self.open = true;
        self.query.clear();
        self.selected = 0;
        self.focus = true;
    }
}

/// Every word of the query must appear in the name, keys, action or app.
pub fn matches(b: &Binding, query: &str) -> bool {
    let hay = format!("{} {} {} {}", b.name, b.combo(), b.summary(), b.scope_name()).to_lowercase();
    query.to_lowercase().split_whitespace().all(|w| hay.contains(w))
}

pub fn show(app: &mut App, ctx: &egui::Context, st: &State) {
    if !app.palette.open {
        return;
    }
    let c = app.c;
    let list: Vec<&Binding> = st.bindings.iter().filter(|b| b.enabled && b.kind != "Disable key" && matches(b, &app.palette.query)).take(12).collect();
    let (up, down, enter, esc) = ctx.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
    if down {
        app.palette.selected = (app.palette.selected + 1).min(list.len().saturating_sub(1));
    }
    if up {
        app.palette.selected = app.palette.selected.saturating_sub(1);
    }
    app.palette.selected = app.palette.selected.min(list.len().saturating_sub(1));
    let mut run: Option<Binding> = None;
    egui::Window::new("palette").title_bar(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 90.0]).fixed_size([560.0, 0.0]).frame(egui::Frame::window(&ctx.style()).fill(c.panel).inner_margin(14.0).rounding(12.0)).show(ctx, |ui| {
        let edit = ui.add(egui::TextEdit::singleline(&mut app.palette.query).hint_text(t("Type to find a shortcut… (Enter runs, Esc closes)", "Kısayol bulmak için yazın… (Enter çalıştırır, Esc kapatır)")).desired_width(f32::INFINITY));
        if app.palette.focus {
            edit.request_focus();
            app.palette.focus = false;
        }
        if edit.changed() {
            app.palette.selected = 0;
        }
        ui.add_space(6.0);
        if list.is_empty() {
            ui.label(RichText::new(t("No matching shortcut.", "Eşleşen kısayol yok.")).color(c.muted));
        }
        for (i, b) in list.iter().enumerate() {
            let selected = i == app.palette.selected;
            let resp = egui::Frame::none().fill(if selected { c.selection } else { c.panel }).rounding(8.0).inner_margin(egui::Margin::symmetric(10.0, 6.0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&b.name).family(super::bold()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(b.combo()).color(c.accent).size(12.5));
                    });
                });
            });
            if resp.response.interact(egui::Sense::click()).clicked() {
                run = Some((*b).clone());
            }
        }
    });
    if enter {
        run = list.get(app.palette.selected).map(|b| (*b).clone());
    }
    if esc {
        app.palette.open = false;
        if app.palette.hide_after {
            app.win_hide();
        }
    }
    if let Some(b) = run {
        app.palette.open = false;
        // Hide first so the shortcut acts on the window that was in front before.
        if app.palette.hide_after {
            app.win_hide();
        }
        crate::actions::run_now(b);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn matches_every_word() {
        let b = crate::model::Binding { name: "Translate selection to English".into(), kind: "Workflow".into(), ..Default::default() };
        assert!(super::matches(&b, "trans eng"));
        assert!(super::matches(&b, ""));
        assert!(!super::matches(&b, "turkish"));
    }
}
