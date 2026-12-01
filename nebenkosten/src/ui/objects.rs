use super::app::App;
use crate::models::{DeleteRequest, Property};
use crate::ui::theme;
use eframe::egui;

impl App {
    pub fn ui_objects(&mut self, ui: &mut egui::Ui) {
        theme::section_title(ui, "🏠", "Objekte & Vermieter", self.dark_mode);
        ui.add_space(8.0);

        theme::card_frame(self.dark_mode).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Objekte:").color(theme::MUTED));
                let mut new_clicked = false;
                let names: Vec<(i64, String)> = self.properties.iter().map(|p| (p.id, p.name.clone())).collect();
                for (id, name) in &names {
                    if ui.selectable_label(self.selected_property == Some(*id), name).clicked() {
                        self.selected_property = Some(*id);
                        if let Some(p) = self.properties.iter().find(|p| p.id == *id) {
                            self.editing_property = p.clone();
                        }
                    }
                }
                if ui.add(theme::primary_button("+ Neu")).clicked() { new_clicked = true; }
                if new_clicked { self.editing_property = Property::default(); }
                // Löschen direkt neben der Auswahl – der Knopf unten am Formular ist leicht zu übersehen
                if let Some(sel) = self.selected_property {
                    let name = names.iter().find(|(id, _)| *id == sel).map(|(_, n)| n.clone()).unwrap_or_default();
                    if ui.add(theme::danger_button("🗑 Objekt löschen")).clicked() {
                        self.delete_confirmation = Some(DeleteRequest::Property { id: sel, name });
                    }
                }
            });
        });

        ui.add_space(12.0);

        if let Some(sel) = self.selected_property {
            if self.editing_property.id != sel && self.editing_property.id != 0 {
                if let Some(p) = self.properties.iter().find(|p| p.id == sel) {
                    self.editing_property = p.clone();
                }
            }
        }

        theme::card_frame(self.dark_mode).show(ui, |ui| {
            theme::section_title(ui, "📝", "Stammdaten", self.dark_mode);
            ui.separator();

            let p = &mut self.editing_property;
            egui::Grid::new("prop_edit").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label(egui::RichText::new("Name des Objekts:").color(theme::TEXT));
                ui.add(egui::TextEdit::singleline(&mut p.name).desired_width(360.0)); ui.end_row();
                ui.label(egui::RichText::new("Adresse:").color(theme::TEXT));
                ui.add(egui::TextEdit::singleline(&mut p.address).desired_width(360.0)); ui.end_row();
                ui.label(egui::RichText::new("Gesamtflaeche (m2):").color(theme::TEXT));
                ui.add(theme::drag_float(&mut p.total_area).speed(0.1)); ui.end_row();
            });

            ui.add_space(10.0);
            theme::section_title(ui, "👤", "Vermieter (Briefkopf)", self.dark_mode);
            ui.separator();
            egui::Grid::new("landlord_edit").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label(egui::RichText::new("Name:").color(theme::TEXT));
                ui.add(egui::TextEdit::singleline(&mut p.landlord_name).desired_width(360.0)); ui.end_row();
                ui.label(egui::RichText::new("Adresse:").color(theme::TEXT));
                ui.add(egui::TextEdit::multiline(&mut p.landlord_address).desired_width(360.0).desired_rows(2)); ui.end_row();
                ui.label(egui::RichText::new("Telefon:").color(theme::TEXT));
                ui.add(egui::TextEdit::singleline(&mut p.landlord_phone).desired_width(360.0)); ui.end_row();
                ui.label(egui::RichText::new("E-Mail:").color(theme::TEXT));
                ui.add(egui::TextEdit::singleline(&mut p.landlord_email).desired_width(360.0)); ui.end_row();
            });

            ui.add_space(10.0);
            theme::section_title(ui, "🖼", "Logo (optional)", self.dark_mode);
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Datei:").color(theme::TEXT));
                let mut logo_str = p.logo_path.clone().unwrap_or_default();
                if ui.add(egui::TextEdit::singleline(&mut logo_str)
                    .desired_width(340.0)
                    .hint_text("Pfad zur Bilddatei (PNG/JPG)")
                ).changed() {
                    p.logo_path = if logo_str.trim().is_empty() { None } else { Some(logo_str.clone()) };
                }
                if ui.add(theme::ghost_button("📁 Wählen", self.dark_mode)).clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Bilder", &["png", "jpg", "jpeg"])
                        .pick_file()
                    {
                        p.logo_path = Some(path.to_string_lossy().to_string());
                    }
                }
                if p.logo_path.is_some() && ui.add(theme::ghost_button("✖", self.dark_mode)).clicked() {
                    p.logo_path = None;
                }
            });
            ui.label(theme::muted("Das Logo wird oben rechts auf jeder Mieter-PDF eingeblendet (ca. 40 mm breit).", self.dark_mode));

            ui.add_space(10.0);
            theme::section_title(ui, "🏦", "Bankverbindung", self.dark_mode);
            ui.separator();
            egui::Grid::new("bank_edit").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label(egui::RichText::new("Bank:").color(theme::TEXT));
                ui.add(egui::TextEdit::singleline(&mut p.landlord_bank).desired_width(360.0)); ui.end_row();
                ui.label(egui::RichText::new("IBAN:").color(theme::TEXT));
                ui.add(egui::TextEdit::singleline(&mut p.landlord_iban).desired_width(360.0)); ui.end_row();
                ui.label(egui::RichText::new("BIC:").color(theme::TEXT));
                ui.add(egui::TextEdit::singleline(&mut p.landlord_bic).desired_width(360.0)); ui.end_row();
            });
        });

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.add(theme::primary_button("💾 Speichern")).clicked() {
                if self.editing_property.name.trim().is_empty() {
                    self.set_error("Bitte einen Namen für das Objekt eingeben (z. B. 'Mehrfamilienhaus Lindenweg').");
                } else if self.editing_property.total_area < 0.0 {
                    self.set_error("Die Gesamtfläche darf nicht negativ sein.");
                } else {
                match self.db.save_property(&self.editing_property) {
                    Ok(id) => {
                        self.selected_property = Some(id);
                        self.reload_properties();
                        self.set_status("Objekt gespeichert.");
                    }
                    Err(e) => self.set_error(format!("Fehler: {}", e)),
                }
                }
            }
            if self.editing_property.id != 0 && ui.add(theme::danger_button("🗑 Löschen")).clicked() {
                self.delete_confirmation = Some(DeleteRequest::Property {
                    id: self.editing_property.id,
                    name: self.editing_property.name.clone(),
                });
            }
        });
    }
}
