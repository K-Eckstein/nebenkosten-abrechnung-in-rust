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
                                    if ui.selectable_value(
                                        &mut self.editing_cost_type.allocation_key, k, k.label(),
                                    ).on_hover_text(k.hint()).changed()
                                    {
                                        if k == AllocationKey::CustomSplit && self.editing_cost_type.share_pct == 0 {
                                            self.editing_cost_type.share_pct = 30;
                                            self.editing_cost_type.is_heating = true;
                                        }
                                    }
                                }
                            });
                        ui.end_row();
                    });

                    ui.add_space(4.0);
                    ui.checkbox(&mut self.editing_cost_type.is_heating,
                        "Brennstoffkosten – CO₂-Anteil berechnen (Heizung/Warmwasser aus Öl, Gas, Fernwärme)");
                    ui.checkbox(&mut self.editing_cost_type.direct_invoice,
                        "Betrag laut Rechnung je Einheit (z. B. Müll – eine Rechnung pro Wohnung)");

                    if self.editing_cost_type.allocation_key == AllocationKey::CustomSplit {
                        ui.add_space(4.0);
                        egui::Grid::new("new_split").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                            ui.label("Anteil Schlüssel A (%):");
                            ui.add(egui::DragValue::new(&mut self.editing_cost_type.share_pct).range(0..=100)); ui.end_row();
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
                            if self.editing_cost_type.allocation_key != AllocationKey::CustomSplit {
                                self.editing_cost_type.share_pct = 0;
                            }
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
                        "Eine Wärmepumpe hat meist einen Stromzähler. Versorgt sie das ganze Haus mit Wärme \
                         und Warmwasser, müssen beide getrennt abgerechnet werden (HeizkostenV). Eine \
                         Brauchwasser-Wärmepumpe (oder eine Anlage mit Solarthermie) erwärmt dagegen nur das \
                         Warmwasser – dann bitte NICHT teilen, sondern alles auf eine Kostenart buchen.",
                        self.dark_mode));
                    ui.add_space(4.0);
                    ui.label(theme::muted(
                        "Erster Fall: Vorlage mit/ohne Zähler und danach 'Strom aufteilen…'. \
                         Zweiter Fall: Vorlage 'nur Warmwasser' (rechts).", self.dark_mode));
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
                        if ui.add(theme::ghost_button(
                            "nur Warmwasser: 100 % über Warmwasserzähler",
                            self.dark_mode)).on_hover_text(
                            "Brauchwasser-Wärmepumpe oder Solarthermie: der Strom ist vollständig Warmwasser, \
                             Verteilung nach den m³-Zählern der Wohnungen. Kein CO₂-Anteil (Strom ist kein Brennstoff).")
                            .clicked()
                        {
                            match crate::waermepumpe::create_hotwater_template(&self.db, true, with_water) {
                                Ok(r) => {
                                    self.reload_cost_types();
                                    self.set_status(format!(
                                        "Vorlage 'nur Warmwasser': {} angelegt, {} schon vorhanden.\n\
                                         Betrag im Block 'Beträge' eintragen, Zählerstände im Tab 'Verbrauch'.",
                                        r.created.len(), r.skipped.len()));
                                }
                                Err(e) => self.set_error(e),
                            }
                        }
                        if ui.add(theme::ghost_button(
                            "nur Warmwasser: 30 % Fläche / 70 % Zähler",
                            self.dark_mode)).on_hover_text(
                            "Wie oben, aber nach HeizkostenV § 9 aufgeteilt: 30 % nach Wohnfläche, \
                             70 % nach Warmwasserzähler. Ebenfalls ohne CO₂-Anteil.")
                            .clicked()
                        {
                            match crate::waermepumpe::create_hotwater_template(&self.db, false, with_water) {
                                Ok(r) => {
                                    self.reload_cost_types();
                                    self.set_status(format!(
                                        "Vorlage 'nur Warmwasser (30/70)': {} angelegt, {} schon vorhanden.",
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
                        "Die Wasserkosten (Frischwasser, Abwasser) sind eigene Rechnungen mit eigenem \
                         m³-Zähler – sie haben mit der Stromaufteilung nichts zu tun.",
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
                                        ct.is_heating = true;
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

                    // 2.1: Kennzeichen stehen hinter „⋯“ – zwei Häkchen an jeder
                    // Zeile sahen aus, als bekäme jede Kostenart CO₂ und eine
                    // Rechnung pro Wohnung.
                    let mut flags = (ct.is_heating, ct.direct_invoice);
                    ui.menu_button("⋯", |ui| {
                        ui.set_min_width(330.0);
                        ui.label(egui::RichText::new("Kennzeichen dieser Kostenart").strong());
                        ui.label(theme::muted(
                            "Nur setzen, wenn es zutrifft – die Änderung wird sofort gespeichert.",
                            self.dark_mode));
                        ui.add_space(4.0);
                        ui.checkbox(&mut flags.0, "Heizkosten (CO₂)")
                            .on_hover_text("Bekommt den CO₂-Anteil aus dem Reiter 'CO₂-Aufteilung'. \
                                           Nur für Brennstoffe (Öl, Gas, Fernwärme …) – nicht für Strom, Wasser, Müll.");
                        ui.checkbox(&mut flags.1, "laut Rechnung je Einheit")
                            .on_hover_text("Betrag steht für jede Wohnung einzeln in der Rechnung (z. B. Müll). \
                                           Die Beträge werden unten im Block 'Laut Rechnung' eingetragen.");
                    })
                    .response
                    .on_hover_text("Kennzeichen: CO₂-Anteil / laut Rechnung je Einheit");
                    if flags != (ct.is_heating, ct.direct_invoice) {
                        ct.is_heating = flags.0;
                        ct.direct_invoice = flags.1;
                        changed = true;
                    }
                });

                if ct.allocation_key == AllocationKey::CustomSplit {
                    ui.horizontal(|ui| {
                        ui.add_space(30.0);
                        ui.label("Anteil A:");
                        if ui.add(egui::DragValue::new(&mut ct.share_pct)
                            .range(0..=100)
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

                // 2.1: Gesetzte Kennzeichen kompakt anzeigen (gesetzt wird im „⋯“-Menü).
                if ct.is_heating || ct.direct_invoice {
                    ui.horizontal(|ui| {
                        ui.add_space(30.0);
                        if ct.is_heating {
                            ui.label(egui::RichText::new("CO₂-Anteil").size(11.0)
                                .color(theme::WARNING))
                                .on_hover_text("Bekommt den CO₂-Anteil aus dem Reiter 'CO₂-Aufteilung'.");
                        }
                        if ct.direct_invoice {
                            ui.label(egui::RichText::new("laut Rechnung je Einheit").size(11.0)
                                .color(theme::SUCCESS))
                                .on_hover_text("Der Betrag steht für jede Wohnung einzeln \
                                               in der Rechnung (Block 'Laut Rechnung').");
                        }
                    });
                }

                if changed { pending_save = Some(ct); }
                ui.separator();
            }

            ui.separator();
            ui.label(theme::muted(
                "„CO₂-Anteil“ gilt nur für Brennstoffe (Öl, Gas, Fernwärme …), nicht für Strom, \
                 Wasser oder Müll. „laut Rechnung je Einheit“ nur, wenn die Rechnung den Betrag \
                 für jede Wohnung einzeln ausweist (z. B. Müll). Einstellen über „⋯“ je Zeile.",
                self.dark_mode));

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
            let types: Vec<(i64, String, String, bool)> = self.cost_types.iter()
                .map(|c| (c.id, c.name.clone(), c.split_description(), c.direct_invoice)).collect();
            let db = &self.db;
            let mut saves: Vec<(i64, i64)> = Vec::new();
            egui::Grid::new("cost_amounts").striped(true).num_columns(3).spacing([12.0, 6.0]).show(ui, |ui| {
                ui.strong("Kostenart"); ui.strong("Betrag (EUR)"); ui.strong("Verteilung");
                ui.end_row();
                for (ct_id, name, desc, direct) in &types {
                    ui.label(name);
                    if *direct {
                        // Betrag ergibt sich aus den Einzelbeträgen der Einheiten.
                        let sum = db.unit_cost_sum(pid, *ct_id, year);
                        ui.label(theme::muted(format!("{} (aus Einzelbeträgen)", crate::models::euro(sum)), self.dark_mode));
                    } else {
                        let mut v = db.cost_entry(pid, *ct_id, year) as f64 / 100.0;
                        let resp = ui.add(theme::drag_float(&mut v).speed(0.5).range(0.0..=10_000_000.0));
                        if resp.changed() || resp.lost_focus() {
                            saves.push((*ct_id, (v * 100.0).round() as i64));
                        }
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

        // ============ LAUT RECHNUNG (JE EINHEIT) ============
        let direct_types: Vec<(i64, String)> = self.cost_types.iter()
            .filter(|c| c.direct_invoice)
            .map(|c| (c.id, c.name.clone()))
            .collect();
        if !direct_types.is_empty() {
            theme::card_frame(self.dark_mode).show(ui, |ui| {
                theme::section_title(ui, "🧾", &format!("Laut Rechnung – Betrag je Einheit {}", year), self.dark_mode);
                ui.label(theme::muted(
                    "Für Kostenarten mit einer eigenen Rechnung pro Wohnung (z. B. Müll). \
                     Der Gesamtbetrag ergibt sich automatisch aus diesen Beträgen.", self.dark_mode));
                ui.separator();
                let units: Vec<(i64, String)> = self.units.iter()
                    .map(|u| (u.id, u.label.clone())).collect();
                if units.is_empty() {
                    ui.label("Keine Einheiten vorhanden.");
                } else {
                    let db = &self.db;
                    let mut saves: Vec<(i64, i64, i64)> = Vec::new();   // (ct_id, unit_id, cents)
                    let mut grid = egui::Grid::new("direct_grid").striped(true).spacing([12.0, 6.0]);
                    grid = grid.num_columns(1 + direct_types.len());
                    grid.show(ui, |ui| {
                        ui.strong("Einheit");
                        for (_, name) in &direct_types {
                            ui.strong(name);
                        }
                        ui.end_row();
                        for (uid, label) in &units {
                            ui.label(label);
                            for (ct_id, _) in &direct_types {
                                let db = &*db;
                                let mut v = db.unit_cost_entry(pid, *ct_id, year, *uid) as f64 / 100.0;
                                let resp = ui.add(theme::drag_float(&mut v).speed(0.5).range(0.0..=1_000_000.0));
                                if resp.changed() || resp.lost_focus() {
                                    saves.push((*ct_id, *uid, (v * 100.0).round() as i64));
                                }
                            }
                            ui.end_row();
                        }
                        ui.strong("Summe");
                        for (ct_id, _) in &direct_types {
                            ui.strong(crate::models::euro(db.unit_cost_sum(pid, *ct_id, year)));
                        }
                        ui.end_row();
                    });
                    for (ct_id, uid, cents) in saves {
                        let _ = self.db.set_unit_cost_entry(pid, ct_id, year, uid, cents);
                    }
                }
            });

            ui.add_space(12.0);
        }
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
