use super::app::App;
use crate::calc;
use crate::ui::theme;
use eframe::egui;

/// Abrechnung zur Auswahl in der Liste finden. Eine Einheit kann bei
/// Mieterwechsel im Jahr mehrere Abrechnungen haben – dann zaehlt die
/// Mieterperiode (0 = Leerstand).
fn find_stmt<'a>(
    stmts: &'a [calc::Statement],
    unit: Option<i64>,
    period: Option<i64>,
) -> Option<&'a calc::Statement> {
    let uid = unit?;
    let pid = period.unwrap_or(0);
    stmts.iter().find(|s| s.unit.id == uid && s.period_id == pid)
        .or_else(|| stmts.iter().find(|s| s.unit.id == uid))
}

impl App {
    /// Karte „Erstellte Abrechnungen": jede erzeugte Abrechnung mit Datum,
    /// Art, Prüfsumme und der Moeglichkeit, sie aus dem Nachweis erneut zu
    /// drucken (rendert aus dem Snapshot, nicht aus den Live-Daten).
    pub fn ui_snapshots(&mut self, ui: &mut egui::Ui, pid: i64, year: i32) {
        let snaps = self.db.list_billing_snapshots(pid, Some(year));
        let dark = self.dark_mode;
        theme::card_frame(dark).show(ui, |ui| {
            egui::CollapsingHeader::new(
                egui::RichText::new(format!("📄  Erstellte Abrechnungen {} ({})", year, snaps.len()))
                    .size(16.0).strong().color(theme::TEXT))
                .default_open(false)
                .id_salt("snapshot_list")
                .show(ui, |ui| {
                    ui.label(theme::muted(
                        "Jeder Export wird mit Datum, Zeitpunkt und Prüfsumme festgehalten.                          Später lässt sich genau das damals erzeugte Ergebnis wieder ansehen und                          erneut als PDF drucken – auch wenn sich Belege oder Zählerstände                          inzwischen geändert haben.", dark));
                    ui.add_space(6.0);

                    if snaps.is_empty() {
                        ui.label(theme::muted(
                            "Noch keine Abrechnung erzeugt. Nach dem ersten PDF- oder ZIP-Export                              erscheint hier der Nachweis.", dark));
                        return;
                    }

                    let mut open: Option<i64> = None;
                    egui::Grid::new("snapshot_grid").num_columns(5).striped(true)
                        .spacing([12.0, 6.0]).show(ui, |ui| {
                            ui.label(egui::RichText::new("Datum").strong().color(theme::TEXT));
                            ui.label(egui::RichText::new("Art").strong().color(theme::TEXT));
                            ui.label(egui::RichText::new("Einheit").strong().color(theme::TEXT));
                            ui.label(egui::RichText::new("Prüfsumme").strong().color(theme::TEXT));
                            ui.label(""); ui.end_row();

                            for sn in &snaps {
                                ui.label(egui::RichText::new(&sn.created_at).color(theme::TEXT));
                                ui.label(egui::RichText::new(sn.kind_label()).color(theme::PRIMARY));
                                let unit = sn.unit_id
                                    .and_then(|id| self.units.iter().find(|u| u.id == id)
                                        .map(|u| u.label.clone()))
                                    .unwrap_or_else(|| "—".to_string());
                                ui.label(egui::RichText::new(unit).color(theme::TEXT));
                                ui.label(theme::muted(sn.short_hash(), dark));
                                if ui.small_button("Ansehen").clicked() {
                                    open = Some(sn.id);
                                }
                                ui.end_row();
                            }
                        });

                    if let Some(id) = open {
                        if let Some(sn) = self.db.billing_snapshot(id) {
                            let verified = crate::snapshot::verify(&sn);
                            let (payload, error) = match crate::snapshot::parse_payload(&sn) {
                                Ok(p) => (Some(p), None),
                                Err(e) => (None, Some(e)),
                            };
                            self.snapshot_view = Some(super::overview::SnapshotView {
                                snapshot: sn, payload, error, verified,
                            });
                        }
                    }
                });
        });
    }

    pub fn ui_billing(&mut self, ui: &mut egui::Ui) {
        if self.selected_property.is_none() {
            ui.label(egui::RichText::new("Bitte oben ein Objekt auswaehlen.").color(theme::TEXT));
            return;
        }
        let pid = self.selected_property.unwrap();
        let year = self.year;
        let Some(prop) = self.current_property().cloned() else { return; };

        ui.heading(egui::RichText::new(format!("Abrechnung {} - {}", year, prop.name)).color(theme::TEXT));
        ui.separator();

        // Warnungen
        let warnings = crate::calc::collect_warnings(&self.db, pid, year);
        if !warnings.is_empty() {
            egui::Frame::none()
                .fill(egui::Color32::from_rgb(80, 60, 20))
                .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(200, 150, 40)))
                .rounding(egui::Rounding::same(8.0_f32))
                .inner_margin(egui::Margin::same(12.0_f32))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("⚠").size(18.0_f32).color(egui::Color32::from_rgb(240, 180, 50)));
                        ui.label(egui::RichText::new(format!("{} Warnung(en) vor der Berechnung:", warnings.len()))
                            .strong().color(egui::Color32::from_rgb(240, 180, 50)));
                    });
                    for w in &warnings {
                        ui.horizontal(|ui| {
                            ui.add_space(24.0);
                            ui.label(egui::RichText::new(format!("• {}", w))
                                .color(egui::Color32::from_rgb(230, 210, 170)));
                        });
                    }
                });
            ui.add_space(8.0);
        }

        // Abschluss-Checkliste (Prüfpunkte + Prüfprotokoll + Vorauszahlungs-Schreiben)
        self.ui_checklist(ui, pid, year);
        ui.add_space(8.0);

        // 2.0: erstellte Abrechnungen (Nachweis aus der Datenbank)
        self.ui_snapshots(ui, pid, year);
        ui.add_space(8.0);

        theme::card_frame(self.dark_mode).show(ui, |ui| {
            theme::section_title(ui, "🚀", "Schnellabrechnung: Alle Mieter auf einmal", self.dark_mode);
            ui.label(theme::muted(
                "Berechnet alle Mieter, erzeugt für jeden eine PDF-Abrechnung \
                 und legt die Uebersicht mit dazu. Zielordner wird nach dem Klick gewaehlt.",
                self.dark_mode
            ));
            ui.add_space(6.0);
            if ui.add(theme::primary_button("Alle Mieter jetzt abrechnen & PDFs erzeugen")).clicked() {
                self.statements = calc::calculate(&self.db, pid, year);
                if self.statements.is_empty() {
                    self.set_error("Keine Mieter vorhanden.");
                    return;
                }
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    let mut count_ok = 0;
                    let mut count_err = 0;
                    let stmts = self.statements.clone();
                    // Bei Mieterwechsel im Jahr hat eine Einheit mehrere
                    // Abrechnungen – dann gehoert der Mieter in den Dateinamen.
                    let mut seen: std::collections::HashSet<i64> = std::collections::HashSet::new();
                    let mut dup: std::collections::HashSet<i64> = std::collections::HashSet::new();
                    for s in stmts.iter().filter(|s| !s.vacant) {
                        if !seen.insert(s.unit.id) { dup.insert(s.unit.id); }
                    }
                    for s in &stmts {
                        if s.vacant { continue; }
                        let extra = if dup.contains(&s.unit.id) {
                            s.tenant.as_ref().map(|t| format!("_{}", crate::receipts::slug(&t.tenant_name)))
                                .unwrap_or_default()
                        } else { String::new() };
                        let file = dir.join(format!(
                            "Abrechnung_{}_{}{}.pdf",
                            s.unit.label.replace([' ', '/', '\\'], "_"),
                            year, extra
                        ));
                        match crate::pdf::generate_tenant_pdf(&file.to_string_lossy(), &prop, s, year) {
                            Ok(_) => count_ok += 1,
                            Err(_) => count_err += 1,
                        }
                    }
                    let overview_file = dir.join(format!("Uebersicht_{}.pdf", year));
                    let _ = crate::pdf::generate_overview_pdf(
                        &overview_file.to_string_lossy(), &prop, &stmts, year
                    );
                    let _ = crate::pdf::open_with_viewer(&dir.to_string_lossy());
                    // Erinnerung erledigt sich: Jahr als abgeschlossen vermerken
                    if count_ok > 0 {
                        let _ = self.db.set_year_closed(pid, year, "automatisch nach PDF-Erzeugung");
                        self.refresh_deadlines();
                    }
                    // 2.0: Nachweis speichern (unabhaengig vom PDF-Erfolg gemeldet)
                    if count_ok > 0 {
                        match crate::snapshot::store(&self.db, &prop, &stmts, year, "all", None,
                                                     "Schnellabrechnung: alle Mieter") {
                            Ok(_) => {}
                            Err(e) => self.set_warning(format!("Hinweis: {}", e)),
                        }
                        self.refresh_overview();
                    }
                    let mut msg = if count_err == 0 {
                        format!("{} Abrechnungen + Uebersicht erzeugt in {}", count_ok, dir.display())
                    } else {
                        format!("{} Abrechnungen erzeugt, {} fehlgeschlagen. Ordner: {}", count_ok, count_err, dir.display())
                    };
                    if count_ok > 0 {
                        msg.push_str(" – Frist erledigt, Erinnerung entfernt");
                    }
                    self.set_status(msg);
                    if count_ok > 0 {
                        // 2.0: dezenter Hinweis nach erfolgreicher Abrechnung
                        self.maybe_show_support_hint(pid, year);
                    }
                }
            }
        });

        ui.add_space(10.0);
        ui.separator();

        let mut pending_csv = false;

        ui.horizontal_wrapped(|ui| {
            if ui.button("Berechnen").clicked() {
                self.statements = calc::calculate(&self.db, pid, year);
                self.set_status("Berechnung abgeschlossen.");
                if !self.statements.is_empty() {
                    self.maybe_show_support_hint(pid, year);
                }
            }
            if ui.button("Einzel-PDF (ausgewaehlter Mieter)").clicked() {
                self.statements = calc::calculate(&self.db, pid, year);
                if self.selected_unit.is_none() {
                    self.set_status("Bitte Einheit in Liste waehlen.");
                    return;
                }
                let stmts = self.statements.clone();
                if let Some(stmt) = find_stmt(&stmts, self.selected_unit, self.selected_tenant_period) {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(format!("Abrechnung_{}_{}_{}.pdf",
                            crate::receipts::slug(&prop.name),
                            crate::receipts::slug(&stmt.unit.label), year))
                        .save_file()
                    {
                        match crate::pdf::generate_tenant_pdf(&path.to_string_lossy(), &prop, stmt, year) {
                            Ok(_) => {
                                let one = vec![stmt.clone()];
                                match crate::snapshot::store(&self.db, &prop, &one, year, "single",
                                                             Some(stmt.unit.id), "Einzel-PDF") {
                                    Ok(_) => self.set_status(format!(
                                        "PDF gespeichert und als Nachweis abgelegt: {}", path.display())),
                                    Err(e) => self.set_status(format!(
                                        "PDF gespeichert: {} – Hinweis: {}", path.display(), e)),
                                }
                                self.refresh_overview();
                            }
                            Err(e) => self.set_status(format!("PDF-Fehler: {}", e)),
                        }
                    }
                } else {
                    self.set_status("Bitte zuerst berechnen.");
                }
            }
            if ui.button("Alle Mieter-PDFs erzeugen").clicked() {
                self.statements = calc::calculate(&self.db, pid, year);
                if self.statements.is_empty() {
                    self.set_status("Bitte zuerst berechnen.");
                    return;
                }
                let stmts = self.statements.clone();
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    let mut count = 0;
                    let mut err: Option<String> = None;
                    let mut seen: std::collections::HashSet<i64> = std::collections::HashSet::new();
                    let mut dup: std::collections::HashSet<i64> = std::collections::HashSet::new();
                    for s in stmts.iter().filter(|s| !s.vacant) {
                        if !seen.insert(s.unit.id) { dup.insert(s.unit.id); }
                    }
                    for s in &stmts {
                        if s.vacant { continue; }
                        let extra = if dup.contains(&s.unit.id) {
                            s.tenant.as_ref().map(|t| format!("_{}", crate::receipts::slug(&t.tenant_name)))
                                .unwrap_or_default()
                        } else { String::new() };
                        let file = dir.join(format!(
                            "Abrechnung_{}_{}_{}{}.pdf",
                            crate::receipts::slug(&prop.name),
                            crate::receipts::slug(&s.unit.label), year, extra));
                        match crate::pdf::generate_tenant_pdf(&file.to_string_lossy(), &prop, s, year) {
                            Ok(_) => count += 1,
                            Err(e) => { err = Some(format!("Fehler bei {}: {}", s.unit.label, e)); break; }
                        }
                    }
                    if let Some(e) = err { self.set_status(e); }
                    else {
                        if count > 0 {
                            let _ = crate::snapshot::store(&self.db, &prop, &self.statements.clone(),
                                                           year, "all", None, "Alle Mieter-PDFs");
                            self.refresh_overview();
                        }
                        self.set_status(format!("{} PDFs geschrieben nach {}", count, dir.display()));
                    }
                }
            }
            if ui.button("Archiv-PDF (alle Einheiten)").clicked() {
                self.statements = calc::calculate(&self.db, pid, year);
                if self.statements.is_empty() {
                    self.set_status("Bitte zuerst berechnen.");
                    return;
                }
                let stmts = self.statements.clone();
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name(format!("Archiv_{}_{}.pdf", crate::receipts::slug(&prop.name), year))
                    .save_file()
                {
                    match crate::pdf::generate_archive_pdf(&path.to_string_lossy(), &prop, &stmts, year) {
                        Ok(_) => self.set_status(format!("Archiv gespeichert: {}", path.display())),
                        Err(e) => self.set_status(format!("PDF-Fehler: {}", e)),
                    }
                }
            }
            if ui.button("Vermieter-Uebersicht (PDF)").clicked() {
                self.statements = calc::calculate(&self.db, pid, year);
                if self.statements.is_empty() {
                    self.set_status("Bitte zuerst berechnen.");
                    return;
                }
                let stmts = self.statements.clone();
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name(format!("Uebersicht_{}_{}.pdf", crate::receipts::slug(&prop.name), year))
                    .save_file()
                {
                    match crate::pdf::generate_overview_pdf(&path.to_string_lossy(), &prop, &stmts, year) {
                        Ok(_) => self.set_status(format!("Uebersicht gespeichert: {}", path.display())),
                        Err(e) => self.set_status(format!("PDF-Fehler: {}", e)),
                    }
                }
            }
            if ui.button("Jahresarchiv (ZIP)").clicked() {
                self.statements = calc::calculate(&self.db, pid, year);
                if self.statements.is_empty() {
                    self.set_status("Bitte zuerst berechnen.");
                    return;
                }
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name(format!("Archiv_{}_{}.zip", crate::receipts::slug(&prop.name), year))
                    .add_filter("ZIP-Archiv", &["zip"])
                    .save_file()
                {
                    if let Some(data) = self.db.collect_year_data(pid, year) {
                        let stmts = self.statements.clone();
                        let belege = data.receipts.len();
                        match crate::archive::create_year_zip(&path.to_string_lossy(), &self.db, &data, &stmts) {
                            Ok(_) => {
                                let _ = crate::snapshot::store(&self.db, &prop, &stmts, year, "zip",
                                                               None, "Jahresarchiv (ZIP)");
                                let _ = self.db.set_year_closed(pid, year, "automatisch nach Jahres-ZIP");
                                self.refresh_deadlines();
                                self.refresh_overview();
                                self.set_status(format!(
                                    "Jahresarchiv gespeichert: {} ({} Belege in Rechnungen/)",
                                    path.display(), belege
                                ))
                            }
                            Err(e) => self.set_status(format!("Archiv-Fehler: {}", e)),
                        }
                    }
                }
            }
            if ui.button("Excel-Export (.xlsx)").clicked() {
                self.statements = calc::calculate(&self.db, pid, year);
                if self.statements.is_empty() {
                    self.set_status("Bitte zuerst berechnen.");
                } else {
                    let stmts = self.statements.clone();
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(crate::xlsx_export::suggest_file_name(&prop.name, year))
                        .add_filter("Excel-Arbeitsmappe", &["xlsx"])
                        .save_file()
                    {
                        match crate::xlsx_export::export_year(&self.db, &prop, &stmts, year,
                                                             &path.to_string_lossy()) {
                            Ok(_) => self.set_status(format!("Excel-Datei gespeichert: {}", path.display())),
                            Err(e) => self.set_error(e),
                        }
                    }
                }
            }
            if ui.button("CSV Export...").clicked() {
                self.statements = calc::calculate(&self.db, pid, year);
                if self.statements.is_empty() {
                    self.set_status("Bitte zuerst berechnen.");
                } else {
                    pending_csv = true;
                }
            }
        });

        if pending_csv {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Variante:").color(theme::TEXT));
                let stmts = self.statements.clone();
                if ui.button("Kosten je Kostenart").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .set_file_name(format!("kosten_{}.csv", year)).save_file() {
                        match crate::csv_export::export_costs(&self.db, &p.to_string_lossy(), pid, year) {
                            Ok(_) => self.set_status(format!("CSV: {}", p.display())),
                            Err(e) => self.set_status(format!("Fehler: {}", e)),
                        }
                    }
                }
                if ui.button("Positionen je Mieter").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .set_file_name(format!("positionen_{}.csv", year)).save_file() {
                        match crate::csv_export::export_statements(&self.db, &p.to_string_lossy(), &stmts, year) {
                            Ok(_) => self.set_status(format!("CSV: {}", p.display())),
                            Err(e) => self.set_status(format!("Fehler: {}", e)),
                        }
                    }
                }
                if ui.button("Zusammenfassung").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .set_file_name(format!("zusammenfassung_{}.csv", year)).save_file() {
                        match crate::csv_export::export_summary(&self.db, &p.to_string_lossy(), &stmts, year) {
                            Ok(_) => self.set_status(format!("CSV: {}", p.display())),
                            Err(e) => self.set_status(format!("Fehler: {}", e)),
                        }
                    }
                }
            });
        }
        ui.separator();

        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("🖨 Drucken:").strong());
            ui.label(theme::muted("(PDF oeffnet im Viewer – dort Strg+P)", self.dark_mode));
            ui.add_space(6.0);

            if ui.add(theme::primary_button("Einzelne Abrechnung")).clicked() {
                self.statements = calc::calculate(&self.db, pid, year);
                if self.selected_unit.is_none() {
                    self.set_status("Bitte zuerst eine Einheit in der Liste waehlen.");
                    return;
                }
                let stmts = self.statements.clone();
                let Some(stmt) = find_stmt(&stmts, self.selected_unit, self.selected_tenant_period) else {
                    self.set_status("Bitte zuerst berechnen.");
                    return;
                };
                if stmt.vacant {
                    self.set_status("Diese Einheit ist im Abrechnungsjahr leerstehend.");
                    return;
                }
                let path = crate::pdf::temp_pdf_path(&format!("Einzel_{}_{}", crate::receipts::slug(&stmt.unit.label), year));
                match crate::pdf::generate_tenant_pdf(&path, &prop, stmt, year) {
                    Ok(_) => {
                        match crate::pdf::open_with_viewer(&path) {
                            Ok(_) => self.set_status(format!("PDF geoeffnet: {}", path)),
                            Err(e) => self.set_status(format!("PDF erstellt, Viewer-Fehler: {}", e)),
                        }
                    }
                    Err(e) => self.set_status(format!("PDF-Fehler: {}", e)),
                }
            }

            if ui.add(theme::primary_button("Alle Abrechnungen")).clicked() {
                if self.statements.is_empty() {
                    self.set_status("Bitte zuerst berechnen.");
                    return;
                }
                let stmts = self.statements.clone();
                let path = crate::pdf::temp_pdf_path(&format!("Alle_{}", year));
                match crate::pdf::generate_all_statements_pdf(&path, &prop, &stmts, year) {
                    Ok(_) => {
                        match crate::pdf::open_with_viewer(&path) {
                            Ok(_) => self.set_status(format!("PDF geoeffnet: {}", path)),
                            Err(e) => self.set_status(format!("PDF erstellt, Viewer-Fehler: {}", e)),
                        }
                    }
                    Err(e) => self.set_status(format!("PDF-Fehler: {}", e)),
                }
            }

            if ui.add(theme::primary_button("Uebersicht")).clicked() {
                if self.statements.is_empty() {
                    self.set_status("Bitte zuerst berechnen.");
                    return;
                }
                let stmts = self.statements.clone();
                let path = crate::pdf::temp_pdf_path(&format!("Uebersicht_{}", year));
                match crate::pdf::generate_overview_pdf(&path, &prop, &stmts, year) {
                    Ok(_) => {
                        match crate::pdf::open_with_viewer(&path) {
                            Ok(_) => self.set_status(format!("Uebersicht geoeffnet: {}", path)),
                            Err(e) => self.set_status(format!("PDF erstellt, Viewer-Fehler: {}", e)),
                        }
                    }
                    Err(e) => self.set_status(format!("PDF-Fehler: {}", e)),
                }
            }
        });
        ui.separator();

        if self.statements.is_empty() {
            ui.label(egui::RichText::new("Noch keine Berechnung. Klicke auf 'Berechnen'.").color(theme::TEXT));
            return;
        }

        let stmts = self.statements.clone();
        let mut new_sel: Option<(i64, i64)> = Some((self.selected_unit.unwrap_or(0), self.selected_tenant_period.unwrap_or(0)));
        let mut any_changed = false;
        let mut multi_unit: std::collections::HashSet<i64> = std::collections::HashSet::new();
        {
            let mut seen: std::collections::HashSet<i64> = std::collections::HashSet::new();
            for s in &stmts { if !seen.insert(s.unit.id) { multi_unit.insert(s.unit.id); } }
        }
        egui::Grid::new("stmt_summary").striped(true).num_columns(7).show(ui, |ui| {
            ui.label(egui::RichText::new("Einheit").strong().color(theme::TEXT)); ui.label(egui::RichText::new("Mieter").strong().color(theme::TEXT));
            ui.label(egui::RichText::new("Zeitraum").strong().color(theme::TEXT));
            ui.label(egui::RichText::new("Monate").strong().color(theme::TEXT));
            ui.label(egui::RichText::new("Kostenanteil").strong().color(theme::TEXT)); ui.label(egui::RichText::new("Vorauszahlung").strong().color(theme::TEXT)); ui.label(egui::RichText::new("Saldo").strong().color(theme::TEXT));
            ui.end_row();
            for s in &stmts {
                let is_sel = self.selected_unit == Some(s.unit.id)
                    && self.selected_tenant_period.unwrap_or(0) == s.period_id;
                if ui.selectable_label(is_sel, &s.unit.label).clicked() {
                    new_sel = Some((s.unit.id, s.period_id));
                    any_changed = true;
                }
                let tname = s.tenant.as_ref().map(|t| t.tenant_name.clone()).unwrap_or_else(|| "-".into());
                ui.label(egui::RichText::new(tname).color(theme::TEXT));
                let range = s.tenant.as_ref()
                    .map(|t| crate::models::period_range_label(t, year))
                    .unwrap_or_default();
                ui.label(theme::muted(&range, self.dark_mode));
                ui.label(egui::RichText::new(if s.vacant { "Leerstand".into() } else { format!("{}", s.months_occupied) }).color(theme::TEXT));
                ui.label(egui::RichText::new(crate::models::euro(s.total_share_cents)).color(theme::TEXT));
                ui.label(egui::RichText::new(crate::models::euro(s.prepayment_cents)).color(theme::TEXT));
                let (lbl, col) = if s.balance_cents >= 0 {
                    (format!("+{}", crate::models::euro(s.balance_cents)), egui::Color32::from_rgb(200, 80, 80))
                } else {
                    (crate::models::euro(s.balance_cents), egui::Color32::from_rgb(80, 180, 80))
                };
                ui.label(egui::RichText::new(lbl).color(col).strong());
                ui.end_row();
            }
        });
        if any_changed {
            if let Some((u, p)) = new_sel {
                self.selected_unit = Some(u);
                self.selected_tenant_period = Some(p);
            }
        }
        if !multi_unit.is_empty() {
            ui.label(theme::muted(
                "Einheit mit Mieterwechsel: Jeder Mieter hat seine eigene Zeile – Kosten und Vorauszahlung \
                 sind nach Belegungstagen geteilt.",
                self.dark_mode));
        }

        // 2.0: Unterstuetzungshinweis (Kaffeekasse / Erfahrung / Danke)
        // nach erfolgreicher Abrechnung – einmal je Objekt+Jahr.
        ui.add_space(8.0);
        self.ui_support_card(ui);
        ui.add_space(4.0);

        if self.selected_unit.is_some() {
            ui.add_space(8.0);
            ui.separator();
            let stmts = self.statements.clone();
            if let Some(stmt) = find_stmt(&stmts, self.selected_unit, self.selected_tenant_period) {
                let tname = stmt.tenant.as_ref().map(|t| t.tenant_name.clone()).unwrap_or_else(|| "Leerstand".into());
                let range = stmt.tenant.as_ref()
                    .map(|t| format!(" ({})", crate::models::period_range_label(t, year)))
                    .unwrap_or_default();
                ui.heading(egui::RichText::new(format!("Detail: {} - {}{}", stmt.unit.label, tname, range)).color(theme::TEXT));
                egui::Grid::new("detail").striped(true).num_columns(3).show(ui, |ui| {
                    ui.label(egui::RichText::new("Kostenart").strong().color(theme::TEXT)); ui.label(egui::RichText::new("Gesamt").strong().color(theme::TEXT)); ui.label(egui::RichText::new("Anteil").strong().color(theme::TEXT));
                    ui.end_row();
                    for l in &stmt.lines {
                        ui.label(egui::RichText::new(&l.cost_type_name).color(theme::TEXT));
                        ui.label(egui::RichText::new(crate::models::euro(l.total_cents)).color(theme::TEXT));
                        ui.label(egui::RichText::new(crate::models::euro(l.share_cents)).color(theme::TEXT));
                        ui.end_row();
                    }
                });
                ui.add_space(6.0);
                // Erklaert, warum der Mieteranteil kleiner ist als die Objektkosten:
                // Leerstand, nicht vermietete Flaechen (z. B. Wirtschaftsgebaeude),
                // nicht umlagefaehige Kosten und der CO2-Vermieteranteil.
                if stmt.not_allocable_cents > 0 {
                    ui.label(theme::muted(format!(
                        "Vermieteranteil: {} der Objektkosten trägt kein Mieter (Leerstand, nicht vermietete \
                         Flächen, nicht umlagefähige Kosten, CO₂-Anteil des Vermieters).",
                        crate::models::euro(stmt.not_allocable_cents)
                    ), self.dark_mode));
                    ui.add_space(4.0);
                }
                // Vorschlag aus dem eigenen Zeitraum ableiten: Ein Mieter, der
                // nur ein halbes Jahr da war, braucht die Haelfte als Monatsrate.
                let months = if stmt.months_occupied > 0 { stmt.months_occupied as f64 } else { 12.0 };
                let suggest = (((stmt.total_share_cents as f64 / months / 100.0).ceil()) * 100.0) as i64;
                let bisher = ((stmt.prepayment_cents as f64 / months).round()) as i64;
                ui.label(format!(
                    "Vorschlag neue monatliche Vorauszahlung: {} (bisher: {})",
                    crate::models::euro(suggest),
                    crate::models::euro(bisher)
                ));
                if ui.button("Vorschlag als Vorauszahlung fuer naechstes Jahr uebernehmen").clicked() {
                    let _ = self.db.set_prepayment(stmt.unit.id, year + 1, suggest * 12);
                    self.set_status(format!("Vorauszahlung {} fuer Einheit {} gesetzt.", year + 1, stmt.unit.label));
                }
            }
        }
    }
}
