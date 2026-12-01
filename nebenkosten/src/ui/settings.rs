use super::app::App;
use crate::ui::theme;
use eframe::egui;

impl App {
    pub fn ui_settings(&mut self, ui: &mut egui::Ui) {
        theme::section_title(ui, "⚙", "Einstellungen & Backup", self.dark_mode);
        ui.add_space(8.0);

        theme::card_frame(self.dark_mode).show(ui, |ui| {
            ui.label(egui::RichText::new(format!("Datenbank: {}", self.db.path)).color(theme::TEXT));
            ui.separator();

            ui.heading(egui::RichText::new("Backup").color(theme::TEXT));
            ui.label(match &self.cfg.last_backup {
                Some(d) => format!("Letztes Backup: {}", d),
                None => "Noch kein Backup erstellt.".to_string(),
            });
            
            let backup_display = std::path::Path::new(&self.db.path)
                .parent()
                .map(|p| p.join("backups").display().to_string())
                .unwrap_or_else(|| "backups/".to_string());
            ui.label(theme::muted(format!(
                "Auto-Backup: Beim Beenden wird automatisch eine Sicherung in {} abgelegt \
                 (die letzten 10 werden behalten). Die Belege liegen im Ordner belege/ daneben.",
                backup_display
            ), self.dark_mode));

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Erinnerung nach (Tage):").color(theme::TEXT));
                ui.add(egui::DragValue::new(&mut self.cfg.backup_reminder_days).range(0..=365));
                if ui.button("Speichern").clicked() {
                    let _ = self.db.set_config(&self.cfg);
                    self.set_status("Einstellungen gespeichert.");
                }
            });
            ui.horizontal(|ui| {
                if ui.add(theme::ghost_button("Backup jetzt erstellen...", self.dark_mode)).clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(format!("nebenkosten_backup_{}.db",
                            chrono::Local::now().format("%Y%m%d_%H%M")))
                        .add_filter("SQLite", &["db"])
                        .save_file()
                    {
                        match crate::backup::backup_database(&self.db.path, &path.to_string_lossy()) {
                            Ok(_) => {
                                self.mark_backup_done();
                                self.set_status(format!("Backup: {}", path.display()));
                            }
                            Err(e) => self.set_status(format!("Backup-Fehler: {}", e)),
                        }
                    }
                }
                if ui.add(theme::ghost_button("Backup wiederherstellen...", self.dark_mode)).clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Backup (DB oder ZIP)", &["db", "zip"])
                        .pick_file()
                    {
                        // Vor dem Neustart pruefen: eine falsch gewaehlte Datei
                        // (PDF, Foto) wuerde sonst die Datenbank ersetzen.
                        match crate::backup::validate_backup_file(&path.to_string_lossy()) {
                            Ok(()) => match crate::backup::set_pending_restore(
                                &self.db.path, &path.to_string_lossy())
                            {
                                Ok(_) => {
                                    self.set_status("Backup geprüft und vorgemerkt – Programm wird neu gestartet.");
                                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                                Err(e) => self.set_error(format!("Restore-Fehler: {}", e)),
                            },
                            Err(msg) => self.set_error(format!(
                                "Diese Datei ist kein gültiges Backup: {}", msg)),
                        }
                    }
                }
            });

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui
                    .add(theme::success_button("Backup mit Belegen (ZIP)..."))
                    .on_hover_text("Sichert Datenbank + kompletten Belege-Ordner in eine ZIP-Datei")
                    .clicked()
                {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(format!(
                            "nebenkosten_backup_{}.zip",
                            chrono::Local::now().format("%Y%m%d_%H%M")
                        ))
                        .add_filter("ZIP", &["zip"])
                        .save_file()
                    {
                        match crate::backup::backup_with_receipts(&self.db.path, &path.to_string_lossy()) {
                            Ok((n, bytes)) => {
                                self.mark_backup_done();
                                self.set_status(format!(
                                    "Backup mit {} Belegdatei(en) ({:.1} MB): {}",
                                    n,
                                    bytes as f64 / 1_048_576.0,
                                    path.display()
                                ));
                            }
                            Err(e) => self.set_error(format!("Backup-Fehler: {}", e)),
                        }
                    }
                }
                let belege_dir = std::path::Path::new(&self.db.path)
                    .parent()
                    .map(|p| p.join("belege"))
                    .unwrap_or_else(|| std::path::PathBuf::from("belege"));
                if ui.add(theme::ghost_button("Belege-Ordner öffnen", self.dark_mode)).clicked() {
                    let _ = crate::receipts::ensure_dirs(&self.db.path);
                    let _ = crate::pdf::open_with_viewer(&belege_dir.to_string_lossy());
                }
            });

            ui.add_space(10.0);
            ui.separator();
            ui.heading(egui::RichText::new("Über").color(theme::TEXT));
            ui.label(egui::RichText::new(format!("{} v{}", crate::APP_NAME, crate::APP_VERSION)).color(theme::TEXT));
            ui.label(egui::RichText::new("Plattformübergreifendes Desktop-Programm (Linux + Windows)").color(theme::TEXT));
            ui.label(egui::RichText::new("Erstellt mit Rust, egui, SQLite und printpdf.").color(theme::TEXT));
            ui.label(egui::RichText::new(format!("Lizenz: {}", super::about::LICENSE_SHORT)).color(theme::TEXT));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui.add(theme::ghost_button("Über das Programm, Lizenz & Quellcode", self.dark_mode)).clicked() {
                    self.show_about = true;
                }
                if ui.add(theme::ghost_button("Unterstützungshinweis wieder anzeigen", self.dark_mode))
                    .on_hover_text("Der Hinweis erscheint nach der nächsten Abrechnung wieder")
                    .clicked()
                {
                    self.reset_support_hint();
                }
            });
        });
    }
}
