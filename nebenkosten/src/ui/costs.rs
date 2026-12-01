use super::app::App;
use crate::models::{AllocationKey, CostType, DeleteRequest};
use crate::ui::theme;
use eframe::egui;

impl App {
    pub fn ui_costs(&mut self, ui: &mut egui::Ui) {
        if self.selected_property.is_none() {
            ui.label("Bitte oben ein Objekt auswählen.");
            return;
        }
        let pid = self.selected_property.unwrap();
        let year = self.year;

        theme::section_title(ui, "💰", &format!("Kostenarten und Beträge {}", year), self.dark_mode);
        ui.add_space(8.0);

        ui.add_space(12.0);

        // ============ NEUE KOSTENART ============
        theme::card_frame(self.dark_mode).show(ui, |ui| {
            egui::CollapsingHeader::new(egui::RichText::new("➕  Neue Kostenart anlegen").strong())
                .default_open(false)
                .show(ui, |ui| {
                    egui::Grid::new("ct_new").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                        ui.label("Bezeichnung:");
                        ui.add(egui::TextEdit::singleline(&mut self.editing_cost_type.name).desired_width(300.0)); ui.end_row();
                        ui.label("BetrKV-Nr (0 = individuell):");
                        ui.add(egui::DragValue::new(&mut self.editing_cost_type.betrkv_number).range(0..=999)); ui.end_row();
                        ui.label("Verteilung nach:");
                        egui::ComboBox::from_id_salt("new_key")
                            .width(320.0)
                            .selected_text(self.editing_cost_type.allocation_key.label())
                            .show_ui(ui, |ui| {
                                for k in AllocationKey::all() {
                                    ui.selectable_value(
                                        &mut self.editing_cost_type.allocation_key, k, k.label(),
                                    ).on_hover_text(k.hint());
                                }
                            });
                        ui.end_row();
                    });

                    if self.editing_cost_type.allocation_key == AllocationKey::CustomSplit {
                        ui.add_space(4.0);
                        egui::Grid::new("new_split").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                            ui.label("Anteil Schlüssel A (%):");
                            ui.add(egui::DragValue::new(&mut self.editing_cost_type.share_pct).range(1..=100)); ui.end_row();
                            ui.label("Schlüssel A:");
                            egui::ComboBox::from_id_salt("new_a").width(280.0)
                                .selected_text(self.editing_cost_type.split_key_a.label())
                                .show_ui(ui, |ui| {
                                    for k in AllocationKey::single_keys() {
                                        ui.selectable_value(&mut self.editing_cost_type.split_key_a, k, k.label());
                                    }
                                });
                            ui.end_row();
                            ui.label("Schlüssel B (Rest):");
                            egui::ComboBox::from_id_salt("new_b").width(280.0)
                                .selected_text(self.editing_cost_type.split_key_b.label())
                                .show_ui(ui, |ui| {
                                    for k in AllocationKey::single_keys() {
                                        ui.selectable_value(&mut self.editing_cost_type.split_key_b, k, k.label());
                                    }
                                });
                            ui.end_row();
                        });
                    }

                    if self.editing_cost_type.allocation_key == AllocationKey::AreaShare {
                        ui.add_space(4.0);
                        egui::Grid::new("new_areashare").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                            ui.label("Bezugsfläche (m²):");
                            ui.add(theme::drag_float(&mut self.editing_cost_type.reference_area).speed(1.0).range(0.0..=100_000.0).suffix(" m²"));
                            ui.end_row();
                            ui.label(theme::muted("0 = Objekt-Gesamtfläche", self.dark_mode));
                            ui.end_row();
                        });
                    }

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.add(theme::primary_button("💾 Kostenart speichern")).clicked() {
                            if self.editing_cost_type.share_pct == 0 { self.editing_cost_type.share_pct = 30; }
                            match self.db.save_cost_type(&self.editing_cost_type) {
                                Ok(_) => {
                                    self.reload_cost_types();
                                    self.editing_cost_type = CostType::default();
                                    self.set_status("Kostenart angelegt.");
                                }
                                Err(e) => self.set_error(format!("Fehler: {}", e)),
                            }
                        }
                        if ui.add(theme::ghost_button("Felder leeren", self.dark_mode)).clicked() {
                            self.editing_cost_type = CostType::default();
                        }
                    });
                });
        });

        ui.add_space(12.0);

        // ============ WÄRMEPUMPE ============
        theme::card_frame(self.dark_mode).show(ui, |ui| {
            egui::CollapsingHeader::new(egui::RichText::new(
                "🔧  Wärmepumpe: Heizstrom und Brauchwasser trennen").strong())
                .default_open(false)
                .id_salt("wp_card")
                .show(ui, |ui| {
                    ui.label(theme::muted(
                        "Eine Wärmepumpe hat meist einen Stromzähler, erzeugt aber Heizwärme und                          Warmwasser. Beides muss getrennt abgerechnet werden (HeizkostenV). Die                          Vorlage legt die zwei Strom-Kostenarten an, der Helfer teilt den einen                          Strombetrag danach auf.", self.dark_mode));
                    ui.add_space(6.0);

                    let id = egui::Id::new("wp_with_water");
                    let mut with_water = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
                    ui.checkbox(&mut with_water,
                        egui::RichText::new("Wasserkosten (Frischwasser + Abwasser) mit anlegen")
                            .color(theme::TEXT));
                    ui.data_mut(|d| d.insert_temp(id, with_water));
                    ui.add_space(4.0);

                    ui.horizontal_wrapped(|ui| {
                        if ui.add(theme::ghost_button(
                            "Vorlage mit Wärmemengenzählern (30 % Fläche / 70 % Verbrauch)",
                            self.dark_mode)).clicked()
                        {
                            match crate::waermepumpe::create_template(&self.db, true, with_water) {
                                Ok(r) => {
                                    self.reload_cost_types();
                                    self.set_status(format!(
                                        "Wärmepumpen-Vorlage: {} angelegt, {} schon vorhanden.",
                                        r.created.len(), r.skipped.len()));
                                }
                                Err(e) => self.set_error(e),
                            }
                        }
                        if ui.add(theme::ghost_button(
                            "Vorlage ohne Zähler (nach Wohnfläche, § 12 HeizkostenV)",
                            self.dark_mode)).clicked()
                        {
                            match crate::waermepumpe::create_template(&self.db, false, with_water) {
                                Ok(r) => {
                                    self.reload_cost_types();
                                    self.set_status(format!(
                                        "Wärmepumpen-Vorlage: {} angelegt, {} schon vorhanden.",
                                        r.created.len(), r.skipped.len()));
                                }
                                Err(e) => self.set_error(e),
                            }
                        }
                        if ui.add(theme::success_button("Strom aufteilen…")).clicked() {
                            self.reload_cost_types();
                            let (h, w) = crate::waermepumpe::find_strom_cost_types(&self.cost_types);
                            self.wp_split = Some(super::overview::WpSplitDraft::new(year, h, w));
                        }
                    });
                    ui.add_space(4.0);
                    ui.label(theme::muted(
                        "Die Wasserkosten (Frischwasser, Abwasser) sind eigene Rechnungen mit                          eigenem m³-Zähler – sie haben mit der Stromaufteilung nichts zu tun.",
                        self.dark_mode));
                });
        });

        ui.add_space(12.0);

        // ============ KOSTENARTEN-VERWALTUNG ============
        theme::card_frame(self.dark_mode).show(ui, |ui| {
            theme::section_title(ui, "📋", "Kostenarten – Verteilung pro Zeile wählen", self.dark_mode);
            ui.separator();

            let types_snapshot: Vec<CostType> = self.cost_types.clone();
            let mut pending_save: Option<CostType> = None;
            let mut pending_delete: Option<(i64, String)> = None;

            egui::Grid::new("ct_header").num_columns(4).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.strong("Nr");
                ui.strong("Bezeichnung");
                ui.strong("Verteilung");
                ui.strong("");
                ui.end_row();
            });

            for original in &types_snapshot {
                let mut ct = original.clone();
                let mut changed = false;

                ui.horizontal(|ui| {
                    ui.label(format!("{:>3}", ct.betrkv_number));
                    ui.add_space(2.0);

                    let resp_name = ui.add(
                        egui::TextEdit::singleline(&mut ct.name).desired_width(200.0)
                    );
                    if resp_name.changed() { changed = true; }

                    ui.add_space(4.0);

                    let combo_resp = egui::ComboBox::from_id_salt(format!("key_{}", ct.id))
                        .width(260.0)
                        .selected_text(ct.allocation_key.label())
                        .show_ui(ui, |ui| {
                            let mut local_change = false;
                            for k in AllocationKey::all() {
                                if ui.selectable_value(&mut ct.allocation_key, k, k.label())
                                    .on_hover_text(k.hint())
                                    .changed()
                                {
                                    local_change = true;
                                    if k == AllocationKey::CustomSplit && ct.share_pct == 0 {
                                        ct.share_pct = 30;
                                    }
                                }
                            }
                            local_change
                        });
                    if combo_resp.inner == Some(true) { changed = true; }

                    ui.add_space(4.0);

                    if ui.small_button("🗑").clicked() {
                        pending_delete = Some((ct.id, ct.name.clone()));
                    }
                });

                if ct.allocation_key == AllocationKey::CustomSplit {
                    ui.horizontal(|ui| {
                        ui.add_space(30.0);
                        ui.label("Anteil A:");
                        if ui.add(egui::DragValue::new(&mut ct.share_pct)
                            .range(1..=100)
                            .suffix(" %")
                            .speed(1.0)
                        ).changed() { changed = true; }

                        ui.label("Schlüssel A:");
                        let ca = egui::ComboBox::from_id_salt(format!("a_{}", ct.id))
                            .width(180.0)
                            .selected_text(ct.split_key_a.label())
                            .show_ui(ui, |ui| {
                                let mut local = false;
                                for k in AllocationKey::single_keys() {
                                    if ui.selectable_value(&mut ct.split_key_a, k, k.label())
                                        .on_hover_text(k.hint()).changed() { local = true; }
                                }
                                local
                            });
                        if ca.inner == Some(true) { changed = true; }

                        ui.label(format!("| Rest {}%:", 100 - ct.share_pct));
                        let cb = egui::ComboBox::from_id_salt(format!("b_{}", ct.id))
                            .width(180.0)
                            .selected_text(ct.split_key_b.label())
                            .show_ui(ui, |ui| {
                                let mut local = false;
                                for k in AllocationKey::single_keys() {
                                    if ui.selectable_value(&mut ct.split_key_b, k, k.label())
                                        .on_hover_text(k.hint()).changed() { local = true; }
                                }
                                local
                            });
                        if cb.inner == Some(true) { changed = true; }
                    });
                    ui.horizontal(|ui| {
                        ui.add_space(30.0);
                        ui.label(theme::muted(format!(
                            "→ {}% {} / {}% {}",
                            ct.share_pct, ct.split_key_a.label(),
                            100 - ct.share_pct, ct.split_key_b.label()), self.dark_mode));
                    });
                }

                if ct.allocation_key == AllocationKey::AreaShare {
                    ui.horizontal(|ui| {
                        ui.add_space(30.0);
                        ui.label("Bezugsfläche (m²):");
                        if ui.add(
                            theme::drag_float(&mut ct.reference_area)
                                .speed(1.0)
                                .range(0.0..=100_000.0)
                                .suffix(" m²")
                        ).changed() { changed = true; }
                        ui.label(theme::muted("(0 = Objekt-Gesamtfläche verwenden)", self.dark_mode));
                    });
                }

                if changed { pending_save = Some(ct); }
                ui.separator();
            }

            if let Some(ct) = pending_save {
                let _ = self.db.save_cost_type(&ct);
                self.reload_cost_types();
            }
            if let Some((id, name)) = pending_delete {
                self.delete_confirmation = Some(DeleteRequest::CostType { id, name });
            }
        });

        // ============ BETRÄGE ============
        theme::card_frame(self.dark_mode).show(ui, |ui| {
            theme::section_title(ui, "💵", &format!("Beträge {} (ganzjährig)", year), self.dark_mode);
            ui.label(theme::muted("Teiljahre werden bei der Abrechnung monatsgenau verteilt.", self.dark_mode));
            ui.separator();
            let types: Vec<(i64, String, String)> = self.cost_types.iter()
                .map(|c| (c.id, c.name.clone(), c.split_description())).collect();
            let db = &self.db;
            let mut saves: Vec<(i64, i64)> = Vec::new();
            egui::Grid::new("cost_amounts").striped(true).num_columns(3).spacing([12.0, 6.0]).show(ui, |ui| {
                ui.strong("Kostenart"); ui.strong("Betrag (EUR)"); ui.strong("Verteilung");
                ui.end_row();
                for (ct_id, name, desc) in &types {
                    ui.label(name);
                    let mut v = db.cost_entry(pid, *ct_id, year) as f64 / 100.0;
                    let resp = ui.add(theme::drag_float(&mut v).speed(0.5).range(0.0..=10_000_000.0));
                    if resp.changed() || resp.lost_focus() {
                        saves.push((*ct_id, (v * 100.0).round() as i64));
                    }
                    ui.label(theme::muted(desc, self.dark_mode));
                    ui.end_row();
                }
            });
            for (ct_id, cents) in saves {
                let _ = self.db.set_cost_entry(pid, ct_id, year, cents);
            }
        });

        ui.add_space(12.0);

        // ============ JAHRESWECHSEL ============
        theme::card_frame(self.dark_mode).show(ui, |ui| {
            egui::CollapsingHeader::new(egui::RichText::new("🔄  Jahreswechsel: Daten aus Vorjahr kopieren").strong())
                .default_open(false)
                .show(ui, |ui| {
                    ui.label(theme::muted(format!("Kopiert Kosten und Vorauszahlungen aus {} nach {}.", year - 1, year), self.dark_mode));
                    ui.horizontal(|ui| {
                        if ui.add(theme::ghost_button("Geführter Assistent (Übersicht → Jahr vorbereiten…)", self.dark_mode)).clicked() {
                            self.jahreswechsel = Some(super::overview::JahreswechselDraft::new(year + 1));
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.add(theme::ghost_button(format!("Kosten {} → {} kopieren", year - 1, year), self.dark_mode)).clicked() {
                            match self.db.copy_year_costs(pid, year - 1, year) {
                                Ok(n) => self.set_status(format!("{} Kostenpositionen kopiert.", n)),
                                Err(e) => self.set_error(format!("Fehler: {}", e)),
                            }
                        }
                        if ui.add(theme::ghost_button(format!("Vorauszahlungen {} → {} kopieren", year - 1, year), self.dark_mode)).clicked() {
                            match self.db.copy_prepayments(pid, year - 1, year) {
                                Ok(n) => self.set_status(format!("{} Vorauszahlungen kopiert.", n)),
                                Err(e) => self.set_error(format!("Fehler: {}", e)),
                            }
                        }
                        if ui.add(theme::success_button(format!("Vorauszahlungen {} → {} mit Vorschlag", year - 1, year))).clicked() {
                            match self.db.copy_prepayments_with_suggestion(pid, year - 1, year) {
                                Ok(n) => self.set_status(format!("{} Vorauszahlungen uebernommen (mit Vorschlag).", n)),
                                Err(e) => self.set_error(format!("Fehler: {}", e)),
                            }
                        }
                    });
                });
        });

        ui.add_space(12.0);

        // ============ VORAUSZAHLUNGEN ============
        theme::card_frame(self.dark_mode).show(ui, |ui| {
            theme::section_title(ui, "💳", &format!("Vorauszahlungen (Jahressumme) {}", year), self.dark_mode);
            ui.separator();
            let units: Vec<(i64, String)> = self.units.iter().map(|u| (u.id, u.label.clone())).collect();
            if units.is_empty() { ui.label("Keine Einheiten vorhanden."); return; }

            let db = &self.db;
            let mut saves: Vec<(i64, i64)> = Vec::new();          // (unit_id, cents)
            let mut period_saves: Vec<(i64, i64)> = Vec::new();    // (period_id, cents)
            let mut has_period_rows = false;

            egui::Grid::new("pre_grid").striped(true).num_columns(3).spacing([12.0, 6.0]).show(ui, |ui| {
                ui.strong("Einheit / Mieter"); ui.strong("Zeitraum"); ui.strong("Jahresvorauszahlung (EUR)");
                ui.end_row();
                for (uid, label) in &units {
                    let db = &*db;
                    let periods = db.tenant_periods_in_year(*uid, year);
                    if periods.len() <= 1 {
                        ui.label(label);
                        ui.label(theme::muted("", self.dark_mode));
                        let mut v = db.prepayment(*uid, year) as f64 / 100.0;
                        let resp = ui.add(theme::drag_float(&mut v).speed(1.0).range(0.0..=1_000_000.0));
                        if resp.changed() || resp.lost_focus() {
                            saves.push((*uid, (v * 100.0).round() as i64));
                        }
                        ui.end_row();
                        continue;
                    }
                    // Mieterwechsel im Jahr: je Mieter eine Zeile, damit die
                    // Teilabrechnungen eigene Vorauszahlungen bekommen.
                    has_period_rows = true;
                    let effective = db.effective_period_prepayments(*uid, year);
                    for (p, cents, own) in effective {
                        ui.label(format!("{} · {}", label, p.tenant_name));
                        ui.label(theme::muted(&crate::models::period_range_label(&p, year), self.dark_mode));
                        let mut v = cents as f64 / 100.0;
                        let resp = ui.add(theme::drag_float(&mut v).speed(1.0).range(0.0..=1_000_000.0));
                        if resp.changed() || resp.lost_focus() {
                            let new_cents = (v * 100.0).round() as i64;
                            if new_cents != cents || own {
                                period_saves.push((p.id, new_cents));
                            }
                        }
                        ui.end_row();
                    }
                }
            });
            for (uid, cents) in saves {
                let _ = self.db.set_prepayment(uid, year, cents);
            }
            for (pid, cents) in period_saves {
                let _ = self.db.set_period_prepayment(pid, year, cents);
            }
            if has_period_rows {
                ui.add_space(4.0);
                ui.label(theme::muted(
                    "Bei Mieterwechsel im Jahr steht hier jeder Mieter einzeln. Bleibt ein Feld unverändert, \
                     wird die Jahresvorauszahlung nach Belegungstagen aufgeteilt; 0 leert den Eintrag wieder.",
                    self.dark_mode));
            }
        });
    }
}
