use super::app::App;
use crate::models::{DeleteRequest, HouseholdMember, TenantPeriod, Unit};
use crate::ui::theme;
use eframe::egui;

impl App {
    pub fn ui_units(&mut self, ui: &mut egui::Ui) {
        if self.selected_property.is_none() {
            ui.label(egui::RichText::new("Bitte oben ein Objekt auswaehlen.").color(theme::TEXT));
            return;
        }
        theme::section_title(ui, "🚪", "Wohneinheiten & Mieter", self.dark_mode);
        ui.add_space(8.0);

        theme::card_frame(self.dark_mode).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let units: Vec<(i64, String, f64, f64)> = self.units.iter()
                    .map(|u| (u.id, u.label.clone(), u.area, u.rooms)).collect();
                for (id, label, area, rooms) in units {
                    let txt = format!("{} ({:.1} m2 · {} Zi.)", label, area, rooms);
                    if ui.selectable_label(self.selected_unit == Some(id), txt).clicked() {
                        self.selected_unit = Some(id);
                        self.reload_tenant_periods();
                        if let Some(u) = self.units.iter().find(|u| u.id == id) {
                            self.editing_unit = u.clone();
                        }
                        self.editing_tenant = TenantPeriod::default();
                        self.editing_household = HouseholdMember::default();
                    }
                }
                if ui.add(theme::primary_button("+ Neue Einheit")).clicked() {
                    self.editing_unit = Unit { id: 0, property_id: self.selected_property.unwrap_or(0), label: String::new(), area: 0.0, rooms: 0.0 };
                    self.selected_unit = None;
                    self.tenant_periods.clear();
                    self.household.clear();
                }
            });
        });

        ui.add_space(12.0);

        theme::card_frame(self.dark_mode).show(ui, |ui| {
            theme::section_title(ui, "🔧", "Einheit bearbeiten", self.dark_mode);
            ui.separator();
            egui::Grid::new("unit_edit").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label(egui::RichText::new("Bezeichnung:").color(theme::TEXT));
                ui.add(egui::TextEdit::singleline(&mut self.editing_unit.label).desired_width(260.0)); ui.end_row();
                ui.label(egui::RichText::new("Flaeche (m2):").color(theme::TEXT));
                ui.add(theme::drag_float(&mut self.editing_unit.area).speed(0.1)); ui.end_row();
                ui.label(egui::RichText::new("Zimmer:").color(theme::TEXT));
                ui.add(theme::drag_float(&mut self.editing_unit.rooms).speed(0.5)); ui.end_row();
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.add(theme::primary_button("💾 Einheit speichern")).clicked() {
                    if self.editing_unit.label.trim().is_empty() {
                        self.set_error("Bitte eine Bezeichnung für die Einheit eingeben (z. B. 'EG links').");
                    } else if self.editing_unit.area < 0.0 || self.editing_unit.rooms < 0.0 {
                        self.set_error("Fläche und Zimmerzahl dürfen nicht negativ sein.");
                    } else {
                    self.editing_unit.property_id = self.selected_property.unwrap();
                    match self.db.save_unit(&self.editing_unit) {
                        Ok(id) => {
                            self.selected_unit = Some(id);
                            self.reload_units();
                            self.set_status("Einheit gespeichert.");
                        }
                        Err(e) => self.set_error(format!("Fehler: {}", e)),
                    }
                    }
                }
                if self.editing_unit.id != 0 && ui.add(theme::danger_button("🗑 Einheit löschen")).clicked() {
                    self.delete_confirmation = Some(DeleteRequest::Unit {
                        id: self.editing_unit.id,
                        label: self.editing_unit.label.clone(),
                        tenant_count: self.tenant_periods.len(),
                    });
                }
            });
        });

        let Some(uid) = self.selected_unit else { return; };
        ui.add_space(12.0);

        theme::card_frame(self.dark_mode).show(ui, |ui| {
            ui.horizontal(|ui| {
                theme::section_title(ui, "👥", "Mieter (Namenshistorie)", self.dark_mode);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(theme::primary_button("+ Neue Mieterperiode")).clicked() {
                        self.clear_tenant_editor();
                        self.editing_tenant.unit_id = uid;
                        self.selected_tenant_period = None;
                        self.lease_start_display = format!("01.01.{}", self.year);
                        self.lease_end_display.clear();
                        if let Some(pid) = self.selected_property {
                            self.editing_tenant.tenant_number = self.db.next_tenant_number(pid);
                        }
                    }
                });
            });

            let current_unit_label = self.units.iter()
                .find(|u| u.id == uid)
                .map(|u| u.label.clone())
                .unwrap_or_else(|| "?".into());
            ui.label(egui::RichText::new(format!(
                "Aktive Einheit: {} (ID {})  -  {} Mieterperiode(n) geladen",
                current_unit_label, uid, self.tenant_periods.len()
            )).color(theme::MUTED).size(11.0));

            ui.separator();

            let periods: Vec<(i64, i64, String, String, String, String)> = self.tenant_periods.iter()
                .map(|t| (
                    t.id,
                    t.unit_id,
                    t.tenant_number.clone(),
                    t.tenant_name.clone(),
                    crate::models::iso_to_german(&t.lease_start),
                    t.lease_end.as_ref()
                        .map(|e| crate::models::iso_to_german(e))
                        .unwrap_or_else(|| "aktuell".into()),
                ))
                .collect();

            let currently_editing = self.selected_tenant_period;
            let overlapping = self.find_overlapping_tenant_ids();

            if !overlapping.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("⚠")
                        .color(egui::Color32::from_rgb(200, 100, 0))
                        .size(16.0_f32)
                        .strong());
                    ui.label(egui::RichText::new(format!(
                        "{} Mieterperiode(n) ueberschneiden sich (siehe Markierung)",
                        overlapping.len()
                    )).color(egui::Color32::from_rgb(200, 100, 0)));
                });
                ui.add_space(2.0);
            }

            egui::Grid::new("tp_grid")
                .striped(true)
                .num_columns(6)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Nr.").strong().color(theme::TEXT));
                    ui.label(egui::RichText::new("Mieter").strong().color(theme::TEXT));
                    ui.label(egui::RichText::new("Einheit").strong().color(theme::TEXT));
                    ui.label(egui::RichText::new("Mietbeginn").strong().color(theme::TEXT));
                    ui.label(egui::RichText::new("Mietende").strong().color(theme::TEXT));
                    ui.label(egui::RichText::new("").strong().color(theme::TEXT));
                    ui.end_row();
                    for (id, row_unit_id, number, name, start, end) in &periods {
                        let is_active = currently_editing == Some(*id);
                        let has_overlap = overlapping.contains(id);

                        let row_unit_label = self.units.iter()
                            .find(|u| u.id == *row_unit_id)
                            .map(|u| u.label.clone())
                            .unwrap_or_else(|| format!("ID {}", row_unit_id));

                        let wrong_unit = *row_unit_id != uid;
                        let unit_cell_text = if wrong_unit {
                            format!("{} (FALSCH!)", row_unit_label)
                        } else {
                            row_unit_label
                        };

                        ui.label(egui::RichText::new(number).strong().color(
                            if is_active {
                                egui::Color32::WHITE
                            } else if number.is_empty() {
                                theme::MUTED
                            } else {
                                theme::TEXT
                            }
                        ));

                        let prefix = if has_overlap { "⚠ " } else { "" };
                        let marker = if is_active { "● " } else { "" };
                        let label = if is_active {
                            egui::RichText::new(format!("{}{}{}", prefix, marker, name))
                                .strong()
                                .color(egui::Color32::WHITE)
                        } else if has_overlap {
                            egui::RichText::new(format!("{}{}", prefix, name))
                                .color(egui::Color32::from_rgb(200, 100, 0))
                        } else {
                            egui::RichText::new(name.clone())
                        };

                        if ui.selectable_label(is_active, label).clicked() {
                            self.selected_tenant_period = Some(*id);
                            let t_clone = self.tenant_periods.iter().find(|t| t.id == *id).cloned();
                            if let Some(t) = t_clone.as_ref() {
                                self.load_tenant_into_editor(t);
                            }
                            self.reload_household();
                        }

                        if wrong_unit {
                            ui.label(egui::RichText::new(unit_cell_text).color(theme::DANGER).strong());
                        } else {
                            ui.label(egui::RichText::new(unit_cell_text).color(theme::TEXT));
                        }

                        ui.label(egui::RichText::new(start).color(theme::TEXT));
                        ui.label(egui::RichText::new(end).color(theme::TEXT));

                        if ui.small_button("🗑").clicked() {
                            self.delete_confirmation = Some(DeleteRequest::Tenant {
                                id: *id,
                                name: name.clone(),
                            });
                        }
                        ui.end_row();
                    }
                });

            if periods.is_empty() {
                ui.add_space(4.0);
                ui.label(theme::muted("Noch keine Mieterperiode in dieser Einheit erfasst.", self.dark_mode));
            }
        });

        ui.add_space(12.0);

        theme::card_frame(self.dark_mode).show(ui, |ui| {
            let is_editing = self.editing_tenant.id != 0;
            let title = if is_editing {
                format!("✏  Bearbeiten: {}", 
                    if self.editing_tenant.tenant_name.trim().is_empty() { "(ohne Namen)".to_string() }
                    else { self.editing_tenant.tenant_name.clone() })
            } else {
                "➕  Neue Mieterperiode anlegen".to_string()
            };
            ui.horizontal(|ui| {
                theme::section_title(ui, if is_editing { "✏" } else { "➕" }, &title, self.dark_mode);
            });
            if is_editing {
                ui.label(theme::muted("Dieser Datensatz existiert bereits. Aenderungen werden uebernommen - Haushaltsmitglieder bleiben erhalten.", self.dark_mode));
            } else {
                ui.label(theme::muted("Neue Periode. Nach dem Speichern erscheint sie oben in der Liste.", self.dark_mode));
            }
            ui.separator();

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Mieter-Nr.:").strong());
                ui.add(egui::TextEdit::singleline(&mut self.editing_tenant.tenant_number)
                    .desired_width(80.0)
                    .hint_text("001"));
                if self.editing_tenant.id == 0 {
                    if ui.add(theme::ghost_button("Vorschlag", self.dark_mode)).clicked() {
                        if let Some(pid) = self.selected_property {
                            self.editing_tenant.tenant_number = self.db.next_tenant_number(pid);
                        }
                    }
                }
                ui.label(theme::muted("(Leer = keine Nummer in PDF)", self.dark_mode));
            });

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Name:").color(theme::TEXT));
                ui.add(egui::TextEdit::singleline(&mut self.editing_tenant.tenant_name).desired_width(280.0));
            });

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Mietbeginn (TT.MM.JJJJ):").color(theme::TEXT));
                ui.add(egui::TextEdit::singleline(&mut self.lease_start_display).desired_width(140.0).hint_text("TT.MM.JJJJ"));
                ui.label(egui::RichText::new("Mietende (leer = aktuell):").color(theme::TEXT));
                ui.add(egui::TextEdit::singleline(&mut self.lease_end_display).desired_width(140.0).hint_text("TT.MM.JJJJ"));
            });

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Personenzahl:").color(theme::TEXT));
                ui.add(egui::DragValue::new(&mut self.editing_tenant.persons).range(1..=20));
            });

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Mieter-Adresse (optional):").color(theme::TEXT));
                ui.vertical(|ui| {
                    ui.add(egui::TextEdit::multiline(&mut self.editing_tenant.tenant_address)
                        .desired_width(320.0)
                        .desired_rows(4)
                        .font(egui::TextStyle::Monospace)
                        .hint_text("Zeile 1: Name\nZeile 2: Strasse + Hausnr.\nZeile 3: PLZ + Ort"));
                    ui.label(theme::muted("Mehrere Zeilen moeglich - Enter fuer neue Zeile.", self.dark_mode));
                });
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let save_label = if is_editing { "💾 Aenderungen speichern" } else { "💾 Neue Periode speichern" };
                if ui.add(theme::primary_button(save_label)).clicked() {
                    if self.editing_tenant.tenant_name.trim().is_empty() {
                        self.set_error("Bitte den Namen des Mieters eingeben.");
                    } else {
                    match self.commit_tenant_dates() {
                        Ok(_) => {
                            self.editing_tenant.unit_id = uid;
                            let overlap = self.check_tenant_overlap(
                                self.editing_tenant.id, uid,
                                &self.editing_tenant.lease_start,
                                self.editing_tenant.lease_end.as_deref(),
                            );
                            match self.db.save_tenant_period(&self.editing_tenant) {
                                Ok(id) => {
                                    self.selected_tenant_period = Some(id);
                                    self.reload_tenant_periods();
                                    if let Some((other_name, other_range, new_range)) = overlap {
                                        self.set_warning(format!("Ueberschneidung: '{}' ({} und {}).", other_name, other_range, new_range));
                                    } else {
                                        let msg = if is_editing { "Aenderungen gespeichert." } else { "Neue Mieterperiode angelegt." };
                                        self.set_status(msg);
                                    }
                                }
                                Err(e) => self.set_error(format!("Fehler: {}", e)),
                            }
                        }
                        Err(e) => self.set_error(format!("Datumsfehler: {}", e)),
                    }
                    }
                }
                if is_editing {
                    if ui.add(theme::ghost_button("Abbrechen (Neu anlegen)", self.dark_mode)).clicked() {
                        self.clear_tenant_editor();
                        self.selected_tenant_period = None;
                        self.editing_tenant.unit_id = uid;
                        self.lease_start_display = format!("01.01.{}", self.year);
                    }
                } else if ui.add(theme::ghost_button("Felder leeren", self.dark_mode)).clicked() {
                    self.clear_tenant_editor();
                    self.editing_tenant.unit_id = uid;
                }
            });
        });

        let Some(tid) = self.selected_tenant_period else { return; };
        ui.add_space(12.0);

        theme::card_frame(self.dark_mode).show(ui, |ui| {
            theme::section_title(ui, "👨‍👩‍👧", "Haushaltsmitglieder", self.dark_mode);
            ui.separator();
            let hh: Vec<(i64, String, String)> = self.household.iter()
                .map(|m| (m.id, m.name.clone(), m.birth_date.clone().unwrap_or_default()))
                .collect();
            egui::Grid::new("hh_grid").striped(true).num_columns(3).spacing([12.0, 6.0]).show(ui, |ui| {
                ui.label(egui::RichText::new("Name").strong().color(theme::TEXT)); ui.label(egui::RichText::new("Geburtsdatum").strong().color(theme::TEXT)); ui.label(egui::RichText::new("").strong().color(theme::TEXT));
                ui.end_row();
                for (id, name, bd) in &hh {
                    ui.label(egui::RichText::new(name).color(theme::TEXT));
                    ui.label(egui::RichText::new(bd).color(theme::TEXT));
                    if ui.small_button("🗑").clicked() {
                        self.delete_confirmation = Some(DeleteRequest::Household { id: *id, name: name.clone() });
                    }
                    ui.end_row();
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Name:").color(theme::TEXT));
                ui.add(egui::TextEdit::singleline(&mut self.editing_household.name).desired_width(200.0));
                ui.label(egui::RichText::new("Geburtsdatum:").color(theme::TEXT));
                let mut bd = self.editing_household.birth_date.clone().unwrap_or_default();
                if ui.add(egui::TextEdit::singleline(&mut bd).desired_width(120.0)).changed() {
                    self.editing_household.birth_date = if bd.trim().is_empty() { None } else { Some(bd) };
                }
                if ui.add(theme::success_button("+ Hinzufügen")).clicked() {
                    self.editing_household.tenant_period_id = tid;
                    if let Err(e) = self.db.save_household(&self.editing_household) {
                        self.set_error(format!("Fehler: {}", e));
                    } else {
                        self.editing_household = HouseholdMember::default();
                        self.reload_household();
                    }
                }
            });
        });
    }
}
