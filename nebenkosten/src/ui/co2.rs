use super::app::App;
use crate::co2;
use crate::models::Co2Data;
use crate::ui::theme;
use eframe::egui;

impl App {
    pub fn ui_co2(&mut self, ui: &mut egui::Ui) {
        let Some(pid) = self.selected_property else {
            ui.label(egui::RichText::new("Bitte oben ein Objekt auswählen.").color(theme::TEXT));
            return;
        };
        let year = self.year;

        theme::section_title(ui, "🌱", &format!("CO₂-Kostenaufteilung {}", year), self.dark_mode);
        ui.label(theme::muted(
            "Gemaess CO2KostAufG (§§ 5–7). Der Vermieteranteil an den CO₂-Kosten \
             wird von den Heizkosten abgezogen, bevor diese auf die Mieter verteilt werden.",
            self.dark_mode
        ));
        ui.add_space(8.0);

        // 1) Daten laden oder neu anlegen
        let mut data = self.db.get_co2_data(pid, year).unwrap_or_else(|| Co2Data {
            property_id: pid,
            year,
            conversion_factor: 0.903,
            emission_factor: 0.20088,
            co2_price_eur_per_t: 45.0,
            building_area_m2: self.current_property().map(|p| p.total_area).unwrap_or(0.0),
            ..Default::default()
        });

        // Falls die Flaeche in der DB noch 0 ist, ziehen wir sie live aus dem Objekt
        if data.building_area_m2 <= 0.0 {
            if let Some(p) = self.current_property() {
                if p.total_area > 0.0 {
                    data.building_area_m2 = p.total_area;
                    let _ = self.db.save_co2_data(&data);
                }
            }
        }

        // 2) Eingabeformular
        theme::card_frame(self.dark_mode).show(ui, |ui| {
            theme::section_title(ui, "📝", "Eingabewerte", self.dark_mode);
            ui.separator();

            let mut changed = false;
            egui::Grid::new("co2_form").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label(egui::RichText::new("Brennstoffverbrauch (kWh, brennwertbezogen):").color(theme::TEXT));
                if ui.add(egui::DragValue::new(&mut data.energy_kwh).speed(100.0).range(0.0..=100_000_000.0)).changed() { changed = true; }
                ui.end_row();

                ui.label(egui::RichText::new("Umrechnungsfaktor Heizwert/Brennwert:").color(theme::TEXT));
                if ui.add(egui::DragValue::new(&mut data.conversion_factor).speed(0.001).range(0.1..=1.0).fixed_decimals(3)).changed() { changed = true; }
                ui.end_row();

                ui.label(egui::RichText::new("Emissionsfaktor (kg CO₂/kWh):").color(theme::TEXT));
                if ui.add(theme::drag_float_prec(&mut data.emission_factor, 4).speed(0.0001).range(0.0..=1.0)).changed() { changed = true; }
                ui.end_row();

                ui.label(egui::RichText::new("CO₂-Preis (EUR/t):").color(theme::TEXT));
                if ui.add(theme::drag_float_prec(&mut data.co2_price_eur_per_t, 2).speed(1.0).range(0.0..=500.0)).changed() { changed = true; }
                ui.end_row();

                ui.label(egui::RichText::new("Gebäudefläche (m²):").color(theme::TEXT));
                if ui.add(theme::drag_float_prec(&mut data.building_area_m2, 2).speed(1.0).range(0.0..=100_000.0)).changed() { changed = true; }
                ui.end_row();

                ui.label(egui::RichText::new("Nichtwohngebäude (50/50):").color(theme::TEXT));
                if ui.checkbox(&mut data.is_nonresidential, "").changed() { changed = true; }
                ui.end_row();

                ui.label(egui::RichText::new("Denkmal (Vermieter max. 25 %):").color(theme::TEXT));
                if ui.checkbox(&mut data.is_monument, "").changed() { changed = true; }
                ui.end_row();
            });
            
            if changed {
                let _ = self.db.save_co2_data(&data);
            }

            ui.add_space(4.0);
            ui.label(theme::muted(
                "Typische Emissionsfaktoren: Erdgas 0,20088 · Heizöl 0,26640 (oder 0,2968 für Brutto-Liter-Berechnung) · Fernwärme (abhängig vom Anbieter). \
                 Umrechnungsfaktor für Erdgas: 0,903.",
                self.dark_mode
            ));

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.add(theme::primary_button("💾 Speichern")).clicked() {
                    match self.db.save_co2_data(&data) {
                        Ok(_) => self.set_status("CO₂-Daten gespeichert."),
                        Err(e) => self.set_error(format!("Fehler: {}", e)),
                    }
                }
                if ui.add(theme::ghost_button("Aktualisieren", self.dark_mode)).clicked() {
                    if let Some(fresh) = self.db.get_co2_data(pid, year) {
                        data = fresh;
                    }
                }
            });
        });

        ui.add_space(10.0);

        // 3) Berechnung anzeigen
        // Die Einstufung rechnet mit der Gebaeudeflaeche (§ 5 CO2KostAufG).
        // Fehlt sie, wird die Summe aller Einheiten als Rueckfall genutzt – nicht
        // die Flaeche einer einzelnen Wohnung.
        let units_area: f64 = self.db.list_units(pid).unwrap_or_default()
            .iter().map(|u| u.area).sum();
        let res = co2::calculate(&data, units_area);
        // Flaeche, mit der wirklich gerechnet wurde (Feld oder Summe der Einheiten).
        let flaeche_eff = if data.building_area_m2 > 0.0 { data.building_area_m2 } else { units_area };
        // Ohne Verbrauch/Flaeche zeigt die Tabelle keine Stufe – sonst stuende dort
        // faelschlich „Stufe 1“ mit 100 % Mieteranteil, obwohl nichts gerechnet wurde.
        let ohne_werte = res.specific_co2 <= 0.0 && !data.is_nonresidential;

        theme::card_frame(self.dark_mode).show(ui, |ui| {
            theme::section_title(ui, "📊", "Berechnung", self.dark_mode);
            ui.separator();

            if res.specific_co2 <= 0.0 {
                let text = if flaeche_eff <= 0.0 {
                    "Ohne Gebäudefläche lässt sich keine Einstufung berechnen – bitte oben die Gebäudefläche eintragen."
                } else if data.energy_kwh <= 0.0 {
                    "Ohne Brennstoffverbrauch (kWh) entsteht keine CO₂-Menge – bitte oben den Verbrauch eintragen."
                } else {
                    "Mit diesen Eingaben ergibt sich kein CO₂-Ausstoß."
                };
                ui.label(theme::muted(text, self.dark_mode));
                ui.add_space(4.0);
            }

            egui::Grid::new("co2_result").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                ui.label(egui::RichText::new("CO₂-Ausstoß gesamt:").color(theme::TEXT));
                ui.label(format!("{:.1} kg", res.total_co2_kg));
                ui.end_row();

                ui.label(egui::RichText::new("Spezifischer Ausstoß:").color(theme::TEXT));
                ui.label(format!("{} kg CO₂/m²·a", crate::models::dec2(res.specific_co2)));
                ui.end_row();

                ui.label(egui::RichText::new("Einstufung:").color(theme::TEXT));
                if ohne_werte {
                    ui.label(theme::muted("–", self.dark_mode));
                } else {
                    ui.label(egui::RichText::new(co2::stufe_label(res.stufe)).strong());
                }
                ui.end_row();

                ui.label(egui::RichText::new("Mieteranteil:").color(theme::TEXT));
                if ohne_werte {
                    ui.label(theme::muted("–", self.dark_mode));
                } else {
                    ui.label(format!("{:.0} %", res.tenant_pct));
                }
                ui.end_row();

                ui.label(egui::RichText::new("Vermieteranteil:").color(theme::TEXT));
                if ohne_werte {
                    ui.label(theme::muted("–", self.dark_mode));
                } else {
                    ui.label(egui::RichText::new(format!("{:.0} %", res.landlord_pct)).strong());
                }
                ui.end_row();

                ui.label(egui::RichText::new("CO₂-Kosten gesamt:").color(theme::TEXT));
                ui.label(crate::models::euro_f(res.total_cost_eur));
                ui.end_row();

                ui.label(egui::RichText::new("Davon Mieter:").color(theme::TEXT));
                ui.label(crate::models::euro_f(res.tenant_share_eur));
                ui.end_row();

                ui.label(egui::RichText::new("Davon Vermieter (Abzug von Heizkosten):").color(theme::TEXT));
                ui.label(egui::RichText::new(crate::models::euro_f(res.landlord_share_eur))
                    .color(theme::WARNING).strong());
                ui.end_row();
            });

            ui.add_space(6.0);
            ui.label(theme::muted(
                "Der Vermieteranteil wird bei der Abrechnung von den Heizkosten abgezogen. \
                 Die Mieter tragen nur den verbleibenden Betrag.",
                self.dark_mode
            ));

            // 2.1: transparent machen, auf welche Kostenarten der CO2-Anteil geht.
            let heating: Vec<String> = self.db.list_cost_types().unwrap_or_default()
                .into_iter()
                .filter(|c| c.is_heating && self.db.cost_entry(pid, c.id, year) != 0)
                .map(|c| c.name).collect();
            ui.add_space(6.0);
            if heating.is_empty() {
                ui.label(egui::RichText::new(format!(
                    "⚠  Keine als 'Heizkosten (CO₂)' markierte Kostenart hat {} einen Betrag – \
                     der CO₂-Anteil wird nicht berechnet. Kennzeichen ('⋯') und Betrag im Tab \
                     'Kostenarten' prüfen.",
                    year))
                    .color(theme::WARNING));
            } else {
                ui.label(theme::muted(format!(
                    "Verteilt auf: {}  (Kennzeichen 'Heizkosten (CO₂)' im Tab 'Kostenarten', '⋯')",
                    heating.join(", ")), self.dark_mode));
            }
        });
    }
}
