use super::app::App;
use crate::models::{AllocationKey, MeterReading, MeterSegment};
use crate::ui::theme;
use eframe::egui;

fn uses_consumption(key: AllocationKey, a: AllocationKey, b: AllocationKey) -> bool {
    match key {
        AllocationKey::Consumption => true,
        AllocationKey::CustomSplit => a == AllocationKey::Consumption || b == AllocationKey::Consumption,
        _ => false,
    }
}

impl App {
    pub fn ui_readings(&mut self, ui: &mut egui::Ui) {
        if self.selected_property.is_none() {
            ui.label(egui::RichText::new("Bitte oben ein Objekt auswählen.").color(theme::TEXT));
            return;
        }
        let pid = self.selected_property.unwrap();
        let year = self.year;
        let units = self.units.clone();

        let consum_types: Vec<(i64, String, String)> = self.cost_types.iter()
            .filter(|c| uses_consumption(c.allocation_key, c.split_key_a, c.split_key_b))
            .map(|c| (c.id, c.name.clone(), c.split_description()))
            .collect();

        theme::section_title(ui, "📊", &format!("Verbrauchsablesung {}", year), self.dark_mode);
        ui.add_space(8.0);

        // Transparenz: welche Kostenarten tauchen hier (nicht) auf und warum
        let ohne_verbrauch: Vec<String> = self.cost_types.iter()
            .filter(|c| !uses_consumption(c.allocation_key, c.split_key_a, c.split_key_b))
            .map(|c| c.name.clone())
            .collect();
        if !ohne_verbrauch.is_empty() {
            let mut liste: Vec<String> = ohne_verbrauch.iter().take(6).cloned().collect();
            if ohne_verbrauch.len() > 6 { liste.push("…".to_string()); }
            ui.label(theme::muted(
                format!(
                    "Zählerstände gibt es nur bei Kostenarten mit Verbrauchsschlüssel – hier {} von {} Kostenarten. Ohne Zähler (Fläche, Personen, Einheiten …): {}. Umlageschlüssel ändern oder weitere Kostenart anlegen: Tab »Kostenarten«.",
                    consum_types.len(),
                    self.cost_types.len(),
                    liste.join(", ")
                ),
                self.dark_mode,
            ));
            ui.add_space(8.0);
        }

        if consum_types.is_empty() || units.is_empty() {
            ui.label(egui::RichText::new("Es werden Kostenarten mit Verbrauch (einzeln oder im Mix) und mindestens eine Einheit benötigt.").color(theme::TEXT));
            return;
        }

        theme::card_frame(self.dark_mode).show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.add(theme::ghost_button(format!("↩ Anfangsstände aus Endständen {} übernehmen", year - 1), self.dark_mode)).clicked() {
                    match self.db.rollover_meter_readings(pid, year - 1, year) {
                        Ok(n) => self.set_status(format!("{} Zähler übernommen.", n)),
                        Err(e) => self.set_error(format!("Fehler: {}", e)),
                    }
                }
            });
            ui.add_space(4.0);
            ui.label(theme::muted(
                "Zählerwechsel im Laufe des Jahres: Bei der Einheit auf '+ Zählerwechsel' klicken, \
                 dann für den neuen Zähler Anfangs- und Endstand eintragen. Die Verbräuche aller \
                 Zähler einer Einheit werden automatisch summiert.",
                self.dark_mode,
            ));
        });

        ui.add_space(12.0);

        let db = &self.db;
        let mut all_saves: Vec<MeterReading> = Vec::new();

        for (ct_id, ct_name, desc) in &consum_types {
            let ct_id = *ct_id;
            theme::card_frame(self.dark_mode).show(ui, |ui| {
                egui::CollapsingHeader::new(
                    egui::RichText::new(format!("{} – {}", ct_name, desc)).strong()
                )
                .id_salt(format!("rd_card_{}", ct_id))
                .default_open(true)
                .show(ui, |ui| {
                    egui::Grid::new(format!("rd_{}", ct_id)).striped(true)
                        .num_columns(6).spacing([12.0, 6.0]).show(ui, |ui| {
                        let head = |ui: &mut egui::Ui, t: &str| {
                            ui.label(egui::RichText::new(t).strong().color(theme::TEXT));
                        };
                        head(ui, "Einheit");
                        head(ui, "Zählernr.");
                        head(ui, "Anfang");
                        head(ui, "Ende");
                        head(ui, "Verbrauch");
                        head(ui, "");
                        ui.end_row();

                        for u in &units {
                            // ---- Hauptzähler ----
                            let existing = db.meter_reading(u.id, ct_id, year).unwrap_or_default();
                            let mut m = if existing.id == 0 {
                                MeterReading { unit_id: u.id, cost_type_id: ct_id, year, ..Default::default() }
                            } else { existing };

                            let segs = db.meter_segments(u.id, ct_id, year);
                            let extra: f64 = segs.iter().map(|s| s.consumption()).sum();

                            ui.label(egui::RichText::new(&u.label).color(theme::TEXT));
                            let tn = ui.add(egui::TextEdit::singleline(&mut m.meter_number).desired_width(90.0));
                            let r1 = ui.add(theme::drag_float(&mut m.start_value).speed(0.1));
                            let r2 = ui.add(theme::drag_float(&mut m.end_value).speed(0.1));
                            ui.label(egui::RichText::new(format!("{:.2}", m.consumption() + extra))
                                .color(theme::PRIMARY).strong());

                            let add = ui.add(theme::ghost_button("+ Zählerwechsel", self.dark_mode)).clicked();

                            if tn.changed() || tn.lost_focus()
                                || r1.changed() || r1.lost_focus()
                                || r2.changed() || r2.lost_focus()
                            {
                                all_saves.push(m);
                            }
                            ui.end_row();

                            if add {
                                let next_seq = segs.iter().map(|s| s.seq).max().unwrap_or(0) + 1;
                                let neu = MeterSegment {
                                    id: 0, unit_id: u.id, cost_type_id: ct_id, year,
                                    seq: next_seq, meter_number: String::new(),
                                    start_value: 0.0, end_value: 0.0,
                                };
                                match db.set_meter_segment(&neu) {
                                    Ok(_) => {}
                                    Err(e) => eprintln!("Zählerwechsel speichern fehlgeschlagen: {}", e),
                                }
                            }

                            // ---- Zusatz-Zähler (Zählerwechsel) ----
                            for s in &segs {
                                let mut sv = s.clone();
                                let mut remove = false;

                                ui.label(egui::RichText::new(format!("   → Zähler {}", sv.seq + 1))
                                    .color(theme::MUTED));
                                let tn = ui.add(egui::TextEdit::singleline(&mut sv.meter_number).desired_width(90.0));
                                let r1 = ui.add(theme::drag_float(&mut sv.start_value).speed(0.1));
                                let r2 = ui.add(theme::drag_float(&mut sv.end_value).speed(0.1));
                                ui.label(egui::RichText::new(format!("{:.2}", sv.consumption()))
                                    .color(theme::MUTED));
                                if ui.add(theme::ghost_button("🗑 entfernen", self.dark_mode)).clicked() {
                                    remove = true;
                                }
                                ui.end_row();

                                if tn.changed() || tn.lost_focus()
                                    || r1.changed() || r1.lost_focus()
                                    || r2.changed() || r2.lost_focus()
                                {
                                    let _ = db.set_meter_segment(&sv);
                                }
                                if remove {
                                    let _ = db.delete_meter_segment(sv.id);
                                }
                            }
                        }
                    });
                });
            });
            ui.add_space(8.0);
        }

        for m in all_saves {
            let _ = self.db.set_meter_reading(&m);
        }
    }
}
