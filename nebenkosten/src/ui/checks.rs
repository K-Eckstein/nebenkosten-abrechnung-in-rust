use super::app::App;
use crate::checks::Summary;
use crate::ui::theme;
use eframe::egui;

#[derive(Clone)]
pub struct PrepaymentRow {
    pub unit_id: i64,
    pub unit_label: String,
    pub tenant_name: String,
    /// Mieterperiode im Abrechnungsjahr (0 = Leerstand) – noetig, wenn in
    /// einer Einheit zwei Mieter wohnen.
    pub period_id: i64,
    pub old_monthly_cents: i64,
    pub new_monthly_cents: i64,
}

#[derive(Clone)]
pub struct PrepaymentDraft {
    pub year: i32,
    pub effective_display: String,
    pub rows: Vec<PrepaymentRow>,
    pub save_for_next_year: bool,
    pub error: Option<String>,
}

impl App {
    /// Karte „Abschluss-Checkliste" im Abrechnung-Tab.
    pub fn ui_checklist(&mut self, ui: &mut egui::Ui, pid: i64, year: i32) {
        let (items, sum) = crate::checks::run(&self.db, pid, year);
        let offen = Summary::open_required(&items);
        let erfuellt = Summary::ok_count(&items);
        let fertig = Summary::all_required_ok(&items);

        let mut protocol_clicked = false;
        let mut prepayment_clicked = false;

        theme::card_frame(self.dark_mode).show(ui, |ui| {
            ui.set_min_width(ui.available_width() - 2.0_f32);
            theme::section_title(ui, "✅", &format!("Abschluss-Checkliste {}", year), self.dark_mode);

            ui.horizontal(|ui| {
                if fertig {
                    ui.label(
                        egui::RichText::new("Alle Pflichtpunkte erfüllt")
                            .color(theme::SUCCESS)
                            .strong(),
                    );
                } else {
                    ui.label(
                        egui::RichText::new(format!("{} Pflichtpunkt(e) offen", offen))
                            .color(theme::WARNING)
                            .strong(),
                    );
                }
                ui.label(theme::muted(
                    format!("· {} von {} Punkten erfüllt", erfuellt, items.len()),
                    self.dark_mode,
                ));
            });
            ui.add_space(4.0);

            egui::Grid::new(format!("checks_grid_{}", year))
                .num_columns(2)
                .striped(true)
                .spacing([12.0, 5.0])
                .show(ui, |ui| {
                    for it in &items {
                        let (icon, col) = if it.ok {
                            ("✅", theme::SUCCESS)
                        } else if it.required {
                            ("⚠", theme::DANGER)
                        } else {
                            ("•", theme::MUTED)
                        };
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(icon).color(col));
                            ui.label(egui::RichText::new(&it.label).color(theme::TEXT));
                        });
                        ui.label(theme::muted(&it.detail, self.dark_mode));
                        ui.end_row();
                    }
                });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(theme::ghost_button("Prüfprotokoll als PDF…", self.dark_mode))
                    .clicked()
                {
                    protocol_clicked = true;
                }
                if ui
                    .add(theme::ghost_button("Vorauszahlungs-Schreiben…", self.dark_mode))
                    .on_hover_text("Schreiben an die Mieter mit dem neuen monatlichen Betrag")
                    .clicked()
                {
                    prepayment_clicked = true;
                }
                ui.label(theme::muted(
                    "Das Prüfprotokoll liegt automatisch im Jahres-ZIP.",
                    self.dark_mode,
                ));
            });
        });

        if protocol_clicked {
            if let Some(prop) = self.current_property().cloned() {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name(format!(
                        "Pruefprotokoll_{}_{}.pdf",
                        crate::receipts::slug(&prop.name),
                        year
                    ))
                    .add_filter("PDF", &["pdf"])
                    .save_file()
                {
                    match crate::pdf::generate_protocol_pdf(
                        &path.to_string_lossy(),
                        &prop,
                        year,
                        &items,
                        &sum,
                    ) {
                        Ok(_) => self.set_status(format!(
                            "Prüfprotokoll gespeichert: {}",
                            path.display()
                        )),
                        Err(e) => self.set_error(format!("PDF-Fehler: {}", e)),
                    }
                }
            }
        }

        if prepayment_clicked {
            self.open_prepayment_dialog();
        }
    }

    /// Dialog für die Vorauszahlungs-Schreiben vorbereiten.
    pub fn open_prepayment_dialog(&mut self) {
        let Some(pid) = self.selected_property else { return; };
        let year = self.year;
        let stmts = crate::calc::calculate(&self.db, pid, year);
        if stmts.is_empty() {
            self.set_warning("Keine Mieter im Jahr – kein Schreiben möglich.");
            return;
        }
        let rows: Vec<PrepaymentRow> = stmts
            .iter()
            .filter(|s| !s.vacant)
            .map(|s| {
                // Bei Mieterwechsel im Jahr gibt es je Mieter eine eigene
                // Abrechnung – der Monatsbetrag bezieht sich auf dessen Monate.
                let months = if s.months_occupied > 0 { s.months_occupied as f64 } else { 12.0 };
                let old_monthly = (s.prepayment_cents as f64 / months).round() as i64;
                let suggestion = (((s.total_share_cents as f64 / months / 100.0).ceil()) * 100.0) as i64;
                PrepaymentRow {
                    unit_id: s.unit.id,
                    unit_label: s.unit.label.clone(),
                    tenant_name: s
                        .tenant
                        .as_ref()
                        .map(|t| t.tenant_name.clone())
                        .unwrap_or_default(),
                    period_id: s.period_id,
                    old_monthly_cents: old_monthly,
                    new_monthly_cents: if suggestion > 0 { suggestion } else { old_monthly },
                }
            })
            .collect();
        if rows.is_empty() {
            self.set_warning("Alle Einheiten sind im Jahr leerstehend.");
            return;
        }
        self.prepayment_draft = Some(PrepaymentDraft {
            year,
            effective_display: format!("01.01.{}", year + 1),
            rows,
            save_for_next_year: true,
            error: None,
        });
    }

    /// Der Dialog selbst (wird zentral in update() gerendert).
    pub fn render_prepayment_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.prepayment_draft.clone() else { return; };
        let mut apply = false;
        let mut cancel = false;

        let (fill, stroke) = if self.dark_mode {
            (theme::SURFACE, theme::BORDER)
        } else {
            (theme::L_SURFACE, theme::L_BORDER)
        };

        egui::Window::new("💶  Vorauszahlungs-Schreiben")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .frame(
                egui::Frame::none()
                    .fill(fill)
                    .stroke(egui::Stroke::new(1.0_f32, stroke))
                    .rounding(egui::Rounding::same(10.0_f32))
                    .inner_margin(egui::Margin::same(16.0_f32))
                    .shadow(egui::epaint::Shadow {
                        offset: egui::vec2(0.0, 6.0),
                        blur: 18.0,
                        spread: 0.0,
                        color: egui::Color32::from_black_alpha(140),
                    }),
            )
            .show(ctx, |ui| {
                ui.set_min_width(660.0_f32);
                ui.label(theme::muted(
                    format!(
                        "Abrechnung {} – Vorschlag je Monat = Kostenanteil ÷ 12, auf volle Euro gerundet. \
                         Der Betrag lässt sich pro Mieter ändern.",
                        draft.year
                    ),
                    self.dark_mode,
                ));
                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    ui.label("Gültig ab:");
                    ui.add(
                        egui::TextEdit::singleline(&mut draft.effective_display)
                            .desired_width(110.0_f32)
                            .hint_text("TT.MM.JJJJ"),
                    );
                    ui.add_space(10.0);
                    ui.checkbox(
                        &mut draft.save_for_next_year,
                        format!("Beträge auch als Vorauszahlung {} speichern", draft.year + 1),
                    );
                });
                ui.add_space(6.0);

                egui::Grid::new("prepay_grid")
                    .num_columns(4)
                    .striped(true)
                    .spacing([14.0, 5.0])
                    .show(ui, |ui| {
                        ui.strong("Einheit");
                        ui.strong("Mieter");
                        ui.strong("bisher / Monat");
                        ui.strong("neu / Monat");
                        ui.end_row();

                        for row in draft.rows.iter_mut() {
                            ui.label(egui::RichText::new(&row.unit_label).color(theme::TEXT));
                            ui.label(egui::RichText::new(&row.tenant_name).color(theme::TEXT));
                            ui.label(theme::muted(
                                crate::models::euro(row.old_monthly_cents),
                                self.dark_mode,
                            ));
                            let mut euros = row.new_monthly_cents as f64 / 100.0;
                            if ui
                                .add(
                                    theme::drag_float_prec(&mut euros, 2)
                                        .speed(0.5_f32)
                                        .suffix(" €"),
                                )
                                .changed()
                            {
                                row.new_monthly_cents = (euros * 100.0).round() as i64;
                            }
                            ui.end_row();
                        }
                    });

                if let Some(err) = &draft.error {
                    ui.add_space(6.0_f32);
                    egui::Frame::none()
                        .fill(egui::Color32::from_rgb(60, 20, 20))
                        .stroke(egui::Stroke::new(1.0_f32, theme::DANGER))
                        .rounding(egui::Rounding::same(6.0_f32))
                        .inner_margin(egui::Margin::same(10.0_f32))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(format!("⚠  {}", err))
                                    .color(egui::Color32::from_rgb(255, 200, 200)),
                            );
                        });
                }

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(theme::primary_button("PDFs erzeugen…")).clicked() {
                        apply = true;
                    }
                    if ui.add(theme::ghost_button("Abbrechen", self.dark_mode)).clicked() {
                        cancel = true;
                    }
                });
            });

        if cancel {
            self.prepayment_draft = None;
            return;
        }
        self.prepayment_draft = Some(draft);
        if apply {
            self.commit_prepayments();
        }
    }

    fn commit_prepayments(&mut self) {
        let Some(draft) = self.prepayment_draft.clone() else { return; };
        let Some(pid) = self.selected_property else {
            self.prepayment_draft = None;
            return;
        };
        let Some(prop) = self.current_property().cloned() else { return; };

        let effective_iso = match crate::models::german_to_iso(&draft.effective_display) {
            Ok(iso) if !iso.is_empty() => iso,
            Ok(_) => {
                let mut d = draft;
                d.error = Some("Bitte ein Datum für 'gültig ab' angeben.".into());
                self.prepayment_draft = Some(d);
                return;
            }
            Err(e) => {
                let mut d = draft;
                d.error = Some(e);
                self.prepayment_draft = Some(d);
                return;
            }
        };
        let effective_display = crate::models::iso_to_german(&effective_iso);

        let Some(dir) = rfd::FileDialog::new().pick_folder() else { return; };
        let stmts = crate::calc::calculate(&self.db, pid, draft.year);

        let mut ok = 0usize;
        let mut err = 0usize;
        let mut saved_units: std::collections::HashSet<i64> = std::collections::HashSet::new();
        let mut dup_units: std::collections::HashSet<i64> = std::collections::HashSet::new();
        {
            let mut seen: std::collections::HashSet<i64> = std::collections::HashSet::new();
            for row in &draft.rows { if !seen.insert(row.unit_id) { dup_units.insert(row.unit_id); } }
        }
        for row in &draft.rows {
            let Some(stmt) = stmts.iter().find(|s| s.unit.id == row.unit_id && s.period_id == row.period_id) else { continue; };
            let extra = if dup_units.contains(&row.unit_id) {
                format!("_{}", crate::receipts::slug(&row.tenant_name))
            } else { String::new() };
            let name = format!(
                "Vorauszahlung_{}_{}{}.pdf",
                crate::receipts::slug(&row.unit_label),
                draft.year + 1,
                extra
            );
            let path = dir.join(&name);
            match crate::pdf::generate_prepayment_pdf(
                &path.to_string_lossy(),
                &prop,
                stmt,
                draft.year,
                row.old_monthly_cents,
                row.new_monthly_cents,
                &effective_display,
            ) {
                Ok(_) => ok += 1,
                Err(_) => err += 1,
            }
            if draft.save_for_next_year && saved_units.insert(row.unit_id) {
                // Eine Einheit kann zwei Zeilen haben (Mieterwechsel) – fuer das
                // Folgejahr wird der Jahresbetrag der Einheit nur einmal gesetzt.
                let _ = self.db.set_prepayment(
                    row.unit_id,
                    draft.year + 1,
                    row.new_monthly_cents * 12,
                );
            }
        }

        self.prepayment_draft = None;
        let _ = crate::pdf::open_with_viewer(&dir.to_string_lossy());

        let mut msg = format!("{} Vorauszahlungs-Schreiben erzeugt in {}", ok, dir.display());
        if draft.save_for_next_year {
            msg.push_str(&format!(", Beträge für {} gespeichert", draft.year + 1));
        }
        if err > 0 {
            msg.push_str(&format!(", {} Fehler", err));
            self.set_warning(msg);
        } else {
            self.set_status(msg);
        }
    }
}
