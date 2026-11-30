//! MakroPlus-Setup.exe: the same program started under a "Setup" name. The user chooses
//! an installation (Start menu and Settings › Apps › Installed apps, uninstallable there)
//! or a portable copy in a folder of their choice that registers nothing.
use crate::i18n::{t, ts};
use eframe::egui::{self, RichText};
use std::path::{Path, PathBuf};

const LICENSE: &str = include_str!("../../LICENSE");
const NOTICES: &str = include_str!("../../THIRD_PARTY_NOTICES.md");
const GUIDE: &str = include_str!("../../packaging/USER_GUIDE.html");

/// Started as the setup program: renamed to *Setup*.exe, or with `--setup`.
pub fn requested(args: &[String]) -> bool {
    args.iter().any(|a| a == "--setup") || std::env::current_exe().ok().and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase())).map(|s| s.contains("setup")).unwrap_or(false)
}

/// License, third-party notices and the user guide travel with every copy.
pub fn write_documents(dir: &Path) {
    let _ = std::fs::write(dir.join("LICENSE"), LICENSE);
    let _ = std::fs::write(dir.join("THIRD_PARTY_NOTICES.md"), NOTICES);
    let _ = std::fs::write(dir.join("USER_GUIDE.html"), GUIDE);
}

/// Copy `src_exe` into `dir` as MakroPlus.exe. `own_data` adds portable.txt, so settings
/// live in `dir\data` instead of %LOCALAPPDATA%\MakroPlus.
pub fn make_portable(dir: &Path, src_exe: &Path, own_data: bool) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let exe = dir.join("MakroPlus.exe");
    std::fs::copy(src_exe, &exe).map_err(|e| format!("{}: {e}", t("Could not copy MakroPlus.exe (close Makro+ if it runs from this folder)", "MakroPlus.exe kopyalanamadı (Makro+ bu klasörden çalışıyorsa kapatın)")))?;
    write_documents(dir);
    std::fs::create_dir_all(dir.join("models")).map_err(|e| e.to_string())?;
    let marker = dir.join("portable.txt");
    if own_data {
        std::fs::write(&marker, "Makro+ keeps its settings in the data folder next to MakroPlus.exe while this file exists.\r\n").map_err(|e| e.to_string())?;
    } else {
        let _ = std::fs::remove_file(&marker);
    }
    Ok(exe)
}

fn default_portable_dir() -> PathBuf {
    crate::installer::desktop().parent().map(|d| d.join("Makro+")).unwrap_or_else(|| PathBuf::from("Makro+"))
}

#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Install,
    Portable,
}

struct SetupApp {
    mode: Mode,
    folder: String,
    own_data: bool,
    desktop: bool,
    autostart: bool,
    launch: bool,
    status: Option<Result<String, String>>,
    done_exe: Option<PathBuf>,
}

impl SetupApp {
    fn run(&mut self) {
        let src = match std::env::current_exe() {
            Ok(p) => p,
            Err(e) => {
                self.status = Some(Err(e.to_string()));
                return;
            }
        };
        let r = match self.mode {
            Mode::Install => crate::installer::install_with(self.desktop, false).map(|msg| (crate::installer::installed_exe(), msg)),
            Mode::Portable => {
                let dir = PathBuf::from(self.folder.trim());
                if !dir.is_absolute() {
                    Err(t("Choose a full folder path.", "Tam bir klasör yolu seçin.").to_string())
                } else {
                    make_portable(&dir, &src, self.own_data).and_then(|exe| {
                        if self.desktop {
                            let lnk = crate::installer::desktop().with_file_name("Makro+ Portable.lnk");
                            let _ = crate::installer::create_shortcut(&lnk, &exe);
                        }
                        Ok((exe.clone(), ts(format!("Makro+ was copied to {}. Nothing was registered; delete the folder to remove it.", dir.display()), format!("Makro+ {} klasörüne kopyalandı. Hiçbir şey kaydedilmedi; kaldırmak için klasörü silin.", dir.display()))))
                    })
                }
            }
        };
        match r {
            Ok((exe, msg)) => {
                if self.autostart {
                    let _ = crate::installer::set_autostart(true, &exe);
                }
                self.done_exe = Some(exe);
                self.status = Some(Ok(msg));
            }
            Err(e) => self.status = Some(Err(e)),
        }
    }
}

impl eframe::App for SetupApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let accent = egui::Color32::from_rgb(0xB6, 0x3F, 0x43);
        egui::CentralPanel::default().frame(egui::Frame::central_panel(&ctx.style()).inner_margin(22.0)).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Makro+ {} — {}", env!("CARGO_PKG_VERSION"), t("Setup", "Kurulum"))).size(22.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.selectable_label(!crate::i18n::is_tr(), "English").clicked() {
                        crate::i18n::set_language("en");
                    }
                    if ui.selectable_label(crate::i18n::is_tr(), "Türkçe").clicked() {
                        crate::i18n::set_language("tr");
                    }
                });
            });
            ui.add_space(4.0);
            ui.label(t("Choose how to use Makro+ on this computer. Administrator rights are not needed.", "Makro+'ı bu bilgisayarda nasıl kullanacağınızı seçin. Yönetici izni gerekmez."));
            ui.add_space(12.0);
            let busy = self.done_exe.is_some();
            ui.add_enabled_ui(!busy, |ui| {
                for (mode, title, note) in [
                    (Mode::Install, t("Install (recommended)", "Kur (önerilen)"), ts(format!("Appears in Start and in Settings › Apps › Installed apps, where it can be uninstalled. Location: {}", crate::installer::install_dir().display()), format!("Başlat menüsünde ve Ayarlar › Uygulamalar › Yüklü uygulamalar listesinde görünür, oradan kaldırılabilir. Konum: {}", crate::installer::install_dir().display()))),
                    (Mode::Portable, t("Portable (no installation)", "Taşınabilir (kurulum yok)"), t("Copies Makro+ into a folder you choose, for example a USB stick. Nothing is registered in Windows; delete the folder to remove it.", "Makro+'ı seçtiğiniz bir klasöre kopyalar, örneğin bir USB belleğe. Windows'a hiçbir şey kaydedilmez; kaldırmak için klasörü silin.").to_string()),
                ] {
                    let selected = self.mode == mode;
                    let resp = egui::Frame::group(ui.style()).stroke(egui::Stroke::new(if selected { 2.0f32 } else { 1.0 }, if selected { accent } else { ui.visuals().widgets.noninteractive.bg_stroke.color })).inner_margin(12.0).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.radio_value(&mut self.mode, mode, RichText::new(title).strong().size(15.0));
                        ui.label(RichText::new(note).size(12.5));
                        if mode == Mode::Portable && self.mode == Mode::Portable {
                            ui.horizontal(|ui| {
                                ui.add(egui::TextEdit::singleline(&mut self.folder).desired_width(ui.available_width() - 90.0));
                                if ui.button(t("Browse…", "Gözat…")).clicked() {
                                    if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                        self.folder = p.join("Makro+").display().to_string();
                                    }
                                }
                            });
                            ui.checkbox(&mut self.own_data, t("Keep settings in this folder (otherwise they stay in your user profile)", "Ayarları bu klasörde tut (aksi hâlde kullanıcı profilinizde kalır)"));
                        }
                    });
                    if resp.response.interact(egui::Sense::click()).clicked() {
                        self.mode = mode;
                    }
                    ui.add_space(8.0);
                }
                ui.checkbox(&mut self.desktop, t("Create a desktop shortcut", "Masaüstü kısayolu oluştur"));
                ui.checkbox(&mut self.autostart, t("Start Makro+ with Windows (in the tray)", "Makro+'ı Windows ile başlat (tepside)"));
                ui.checkbox(&mut self.launch, t("Open Makro+ when finished", "Bitince Makro+'ı aç"));
            });
            ui.add_space(12.0);
            match &self.status {
                Some(Ok(m)) => {
                    ui.label(RichText::new(format!("✔ {m}")).color(egui::Color32::from_rgb(40, 140, 80)));
                }
                Some(Err(e)) => {
                    ui.label(RichText::new(format!("✖ {e}")).color(ui.visuals().error_fg_color));
                }
                None => {}
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if let Some(exe) = self.done_exe.clone() {
                    if ui.add(egui::Button::new(RichText::new(t("Finish", "Bitir")).color(egui::Color32::WHITE)).fill(accent).min_size(egui::vec2(120.0, 32.0))).clicked() {
                        if self.launch {
                            let _ = std::process::Command::new(&exe).spawn();
                        }
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                } else {
                    let label = if self.mode == Mode::Install { t("Install", "Kur") } else { t("Copy", "Kopyala") };
                    if ui.add(egui::Button::new(RichText::new(label).color(egui::Color32::WHITE)).fill(accent).min_size(egui::vec2(120.0, 32.0))).clicked() {
                        self.run();
                    }
                    if ui.button(t("Cancel", "İptal")).clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            });
        });
    }
}

/// Turkish when Windows' display language is Turkish, otherwise English.
fn system_language() -> &'static str {
    let lang = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
    if lang & 0x3ff == 0x1f {
        "tr"
    } else {
        "en"
    }
}

pub fn run(icon: Option<egui::IconData>) {
    crate::i18n::set_language(system_language());
    let mut viewport = egui::ViewportBuilder::default().with_title("Makro+ Setup").with_inner_size([620.0, 560.0]).with_resizable(false);
    if let Some(i) = icon {
        viewport = viewport.with_icon(std::sync::Arc::new(i));
    }
    let app = SetupApp { mode: Mode::Install, folder: default_portable_dir().display().to_string(), own_data: true, desktop: true, autostart: false, launch: true, status: None, done_exe: None };
    let _ = eframe::run_native("Makro+ Setup", eframe::NativeOptions { viewport, centered: true, ..Default::default() }, Box::new(|_| Ok(Box::new(app))));
}

#[cfg(test)]
mod tests {
    #[test]
    fn portable_copy_registers_nothing() {
        let root = std::env::temp_dir().join(format!("makroplus-portable-test-{}", crate::win::uuid_v4()));
        let src = root.join("MakroPlus-Setup.exe");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(&src, b"exe").unwrap();
        let dir = root.join("Makro+");
        let exe = super::make_portable(&dir, &src, true).unwrap();
        assert_eq!(exe, dir.join("MakroPlus.exe"));
        assert_eq!(std::fs::read(&exe).unwrap(), b"exe");
        for f in ["portable.txt", "LICENSE", "THIRD_PARTY_NOTICES.md", "USER_GUIDE.html"] {
            assert!(dir.join(f).exists(), "{f}");
        }
        // Choosing shared settings later removes the marker.
        super::make_portable(&dir, &src, false).unwrap();
        assert!(!dir.join("portable.txt").exists());
        assert!(super::requested(&["x".into(), "--setup".into()]));
        let _ = std::fs::remove_dir_all(&root);
    }
}
