//! Übersicht-Tab (Portfolio-Dashboard), Verlauf und die Dialoge
//! Jahreswechsel-Assistent, Wärmepumpen-Aufteilung und Snapshot-Nachweis.
//!
//! Aufbau bewusst „wie ein Produkt": KPI-Leiste, Objekt-Kacheln mit Statusstreifen,
//! Erste-Schritte-Checkliste, Liquidität, Verlauf.

use super::app::App;
use crate::models::*;
use crate::ui::theme;
use eframe::egui;

// ============================================================
// Dialog-Zustände
// ============================================================

/// Anzeige einer erstellten Abrechnung (Snapshot).
#[derive(Clone)]
pub struct SnapshotView {
    pub snapshot: BillingSnapshot,
    pub payload: Option<SnapshotPayload>,
    pub error: Option<String>,
    /// Ergebnis der Hash-Prüfung.
    pub verified: bool,
}

/// Zustand des geführten Jahreswechsels.
pub struct JahreswechselDraft {
    pub to_year: i32,
    pub do_costs: bool,
    pub do_prepayments: bool,
    pub use_suggestion: bool,
    pub do_meters: bool,
    pub log: Vec<String>,
    pub done: bool,
}

impl JahreswechselDraft {
    pub fn new(to_year: i32) -> Self {
        Self {
            to_year,
            do_costs: true,
            do_prepayments: true,
            use_suggestion: true,
            do_meters: true,
            log: Vec::new(),
            done: false,
        }
    }
    pub fn from_year(&self) -> i32 { self.to_year - 1 }
}

/// Zustand des Wärmepumpen-Aufteilungshelfers.
pub struct WpSplitDraft {
    pub year: i32,
    pub total_eur: f64,
    pub mode: crate::waermepumpe::SplitMode,
    pub kwh_heating: f64,
    pub kwh_water: f64,
    pub pct_heating: f64,
    pub ct_heating: Option<i64>,
    pub ct_water: Option<i64>,
    /// Alle Kostenarten anzeigen (sonst nur Heiz-/Warmwasserkostenarten).
    pub zeige_alle: bool,
    /// Bestaetigung, vorhandene Betraege zu ueberschreiben (L.3.5).
    pub allow_overwrite: bool,
    pub error: Option<String>,
    pub info: Option<String>,
}

impl WpSplitDraft {
    pub fn new(year: i32, ct_heating: Option<i64>, ct_water: Option<i64>) -> Self {
        Self {
            year,
            total_eur: 0.0,
            mode: crate::waermepumpe::SplitMode::ByKwh,
            kwh_heating: 0.0,
            kwh_water: 0.0,
            pct_heating: 80.0,
            ct_heating,
            ct_water,
            zeige_alle: false,
            allow_overwrite: false,
            error: None,
            info: None,
        }
    }
    pub fn total_cents(&self) -> i64 { (self.total_eur * 100.0).round() as i64 }
    pub fn preview(&self) -> Result<(i64, i64), String> {
        crate::waermepumpe::split_cents(
            self.total_cents(), self.mode, self.kwh_heating, self.kwh_water, self.pct_heating)
    }
}

// ============================================================
// Daten laden
// ============================================================

impl App {
    /// Lädt alle Daten für die Übersicht neu (einmal pro Aufruf, nicht pro Frame).
    pub fn refresh_overview(&mut self) {
        let today = chrono::Local::now().date_naive();
        self.overview = crate::portfolio::collect(&self.db, self.year, today);
        self.overview_summary = crate::portfolio::OverviewSummary::from_rows(&self.overview);
        self.checklist = match self.selected_property {
            Some(pid) => crate::portfolio::checklist(&self.db, pid, self.year),
            None => Vec::new(),
        };
        self.audit_entries = match self.selected_property {
            Some(pid) => self.db.list_audit(pid, 100),
            None => Vec::new(),
        };
        self.snapshots = match self.selected_property {
            Some(pid) => self.db.list_billing_snapshots(pid, None),
            None => Vec::new(),
        };
    }

    /// Objekt auswählen und in den passenden Tab springen.
    pub fn open_property(&mut self, pid: i64, tab: super::app::Tab) {
        self.selected_property = Some(pid);
        if let Some(p) = self.properties.iter().find(|p| p.id == pid) {
            self.editing_property = p.clone();
        }
        self.reload_units();
        self.select_first_unit_if_none();
        self.tab = tab;
        self.save_session();
        self.refresh_overview();
    }

    // ------------------------------------------------------------
    // Der Tab selbst
    // ------------------------------------------------------------
    pub fn ui_overview(&mut self, ui: &mut egui::Ui) {
        // Daten nur bei Bedarf neu holen: bei Tabwechsel/Jahrwechsel ist der
        // Cache leer bzw. veraltet. (ui_overview wird nach refresh_overview
        // aufgerufen, siehe Navigation.)
        if self.overview.is_empty() {
            self.refresh_overview();
        }

        ui.horizontal(|ui| {
            ui.heading(egui::RichText::new(format!("Übersicht {}", self.year))
                .color(theme::TEXT));
            ui.add_space(12.0);
            ui.label(theme::muted(
                format!("{} Objekt(e) · Stand {}",
                    self.overview.len(),
                    chrono::Local::now().format("%d.%m.%Y")),
                self.dark_mode));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(theme::ghost_button("🔄  Aktualisieren", self.dark_mode)).clicked() {
                    self.refresh_overview();
                }
            });
        });
        ui.add_space(10.0);

        self.ui_kpi_leiste(ui);
        ui.add_space(14.0);

        self.ui_checkliste(ui);

        ui.add_space(6.0);
        self.ui_objekt_kacheln(ui);

        ui.add_space(16.0);
        self.ui_liquiditaet(ui);

        ui.add_space(16.0);
        self.ui_verlauf(ui);
    }

    // ------------------------------------------------------------
    // KPI-Leiste
    // ------------------------------------------------------------
    fn ui_kpi_leiste(&mut self, ui: &mut egui::Ui) {
        let s = self.overview_summary.clone();
        let dark = self.dark_mode;
        ui.columns(4, |cols| {
            kpi_tile(&mut cols[0], "🏠", "Objekte", &format!("{}", s.properties),
                &format!("{} Einheiten", s.units), theme::PRIMARY, dark);
            kpi_tile(&mut cols[1], "💰", "Kosten", &euro(s.costs_cents),
                &format!("davon Mieter {} · alle Objekte", euro(s.tenant_share_cents)), theme::TEXT, dark);
            // Kachel 3 zeigt bewusst den Mieter-Saldo (= Summe der Abrechnungen),
            // nicht Vorauszahlung minus Objektkosten: Letzteres zaehlt auch den
            // Vermieteranteil (Leerstand, Wirtschaftsgebaeude, CO2) mit und
            // widerspricht sonst den Abrechnungen.
            let payout = s.tenant_balance_cents < 0;
            kpi_tile(&mut cols[2], "💶", "Mieter-Saldo",
                &if payout {
                    format!("−{}", euro(-s.tenant_balance_cents))
                } else {
                    format!("+{}", euro(s.tenant_balance_cents))
                },
                if payout { "Guthaben der Mieter – wird ausgezahlt" }
                else if s.tenant_balance_cents > 0 { "Nachzahlung der Mieter" }
                else { "ausgeglichen" },
                if payout { theme::WARNING } else { theme::SUCCESS }, dark);
            kpi_tile(&mut cols[3], "⏰", "Fristen",
                &format!("{}", s.overdue),
                if s.overdue == 0 { "keine überfällig" } else { "überfällig – bitte abrechnen" },
                if s.overdue > 0 { theme::DANGER } else { theme::SUCCESS }, dark);
        });
    }

    // ------------------------------------------------------------
    // Erste-Schritte-Checkliste
    // ------------------------------------------------------------
    fn ui_checkliste(&mut self, ui: &mut egui::Ui) {
        if self.checklist.is_empty() { return; }
        if self.checklist.iter().all(|s| s.complete()) { return; }

        let done = self.checklist.iter().filter(|s| s.complete()).count();
        let total = self.checklist.len();
        let dark = self.dark_mode;

        theme::card_frame(dark).show(ui, |ui| {
            ui.set_min_width(ui.available_width() - 4.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("📋").size(18.0).color(theme::PRIMARY));
                ui.label(egui::RichText::new("Erste Schritte")
                    .size(16.0).strong().color(theme::TEXT));
                ui.label(theme::muted(format!("{} von {} erledigt", done, total), dark));
            });
            ui.label(theme::muted(
                "Diese Liste verschwindet, sobald alles erledigt ist. Sie kommt aus den \
                 eingegebenen Daten – nichts extra ausfüllen.", dark));
            ui.add_space(6.0);
            for step in &self.checklist {
                ui.horizontal(|ui| {
                    let (sym, col) = if step.complete() {
                        ("✔", theme::SUCCESS)
                    } else {
                        ("○", theme::MUTED)
                    };
                    ui.label(egui::RichText::new(sym).color(col).strong());
                    ui.label(egui::RichText::new(&step.title)
                        .color(if step.complete() { theme::MUTED } else { theme::TEXT }));
                    if !step.detail.is_empty() {
                        ui.label(theme::muted(&step.detail, dark));
                    }
                });
            }
        });
    }

    // ------------------------------------------------------------
    // Objekt-Kacheln
    // ------------------------------------------------------------
    fn ui_objekt_kacheln(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Objekte").size(17.0).strong().color(theme::TEXT));
            ui.add_space(10.0);
            ui.checkbox(&mut self.overview_filter_action,
                egui::RichText::new("nur Handlungsbedarf").color(theme::MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(theme::ghost_button("🔄  Jahr vorbereiten…", self.dark_mode)).clicked() {
                    // Vorschlag: das Folgejahr vorbereiten (Quelle = aktuelles Jahr)
                    self.jahreswechsel = Some(JahreswechselDraft::new(self.year + 1));
                }
            });
        });
        ui.add_space(8.0);

        if self.overview.is_empty() {
            theme::card_frame(self.dark_mode).show(ui, |ui| {
                ui.label(egui::RichText::new("Noch kein Objekt angelegt.").strong().color(theme::TEXT));
                ui.label(theme::muted(
                    "In drei Schritten zur ersten Abrechnung: Objekt anlegen → Einheiten und \
                     Mieter erfassen → Kosten und Zählerstände eintragen.", self.dark_mode));
                ui.add_space(6.0);
                if ui.add(theme::primary_button("Erstes Objekt anlegen")).clicked() {
                    self.tab = super::app::Tab::Objects;
                }
            });
            return;
        }

        let rows: Vec<crate::portfolio::OverviewRow> = self.overview.iter()
            .filter(|r| !self.overview_filter_action || r.needs_action())
            .cloned().collect();

        if rows.is_empty() {
            ui.label(theme::muted("Kein Objekt mit Handlungsbedarf.", self.dark_mode));
            return;
        }

        // Zwei Spalten, ganze Kachel klickbar
        let mut open: Option<(i64, super::app::Tab)> = None;
        ui.columns(2, |cols| {
            for (i, r) in rows.iter().enumerate() {
                let ui = &mut cols[i % 2];
                if let Some(action) = object_card(ui, r, self.dark_mode) {
                    open = Some(action);
                }
                ui.add_space(8.0);
            }
        });
        if let Some((pid, tab)) = open {
            self.open_property(pid, tab);
        }
    }

    // ------------------------------------------------------------
    // Liquidität
    // ------------------------------------------------------------
    fn ui_liquiditaet(&mut self, ui: &mut egui::Ui) {
        let dark = self.dark_mode;
        theme::card_frame(dark).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("💶").size(18.0).color(theme::PRIMARY));
                ui.label(egui::RichText::new("Liquidität: Vorauszahlungen gegen Kosten")
                    .size(16.0).strong().color(theme::TEXT));
            });
            ui.label(theme::muted(
                "Soll = vereinbarte Vorauszahlungen (das Programm erfasst keine tatsächlichen \
                 Zahlungseingänge). Ist = erfasste Kosten des Objekts. Deckung = Soll − Ist.\n\
                 'davon Mieter' ist der umlagefähige Anteil – die Differenz trägt der Vermieter \
                 (Leerstand, nicht vermietete Flächen, nicht umlagefähige Kosten, CO₂-Anteil).",
                dark));
            ui.add_space(6.0);

            if self.overview.is_empty() {
                ui.label(theme::muted("Keine Daten.", dark));
                return;
            }

            // Skala für die Balken
            let max = self.overview.iter()
                .map(|r| r.costs_cents.max(r.prepayments_cents).abs())
                .max().unwrap_or(1).max(1);

            egui::Grid::new("liq_grid").num_columns(6).striped(true)
                .spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label(egui::RichText::new("Objekt").strong().color(theme::TEXT));
                    ui.label(egui::RichText::new("Vorauszahlung").strong().color(theme::TEXT));
                    ui.label(egui::RichText::new("Kosten").strong().color(theme::TEXT));
                    ui.label(egui::RichText::new("davon Mieter").strong().color(theme::TEXT));
                    ui.label(egui::RichText::new("Deckung").strong().color(theme::TEXT));
                    ui.label(egui::RichText::new("Verhältnis").strong().color(theme::TEXT));
                    ui.end_row();

                    for r in &self.overview {
                        ui.label(egui::RichText::new(&r.name).color(theme::TEXT));
                        ui.label(theme::muted(euro(r.prepayments_cents), dark));
                        ui.label(theme::muted(euro(r.costs_cents), dark));
                        ui.label(theme::muted(euro(r.tenant_share_cents), dark));
                        let (col, txt) = if r.saldo_cents < 0 {
                            (theme::DANGER, format!("−{}", euro(-r.saldo_cents)))
                        } else {
                            (theme::SUCCESS, format!("+{}", euro(r.saldo_cents)))
                        };
                        ui.label(egui::RichText::new(txt).color(col).strong());
                        ratio_bar(ui, r.prepayments_cents as f32 / max as f32,
                                  r.costs_cents as f32 / max as f32, dark);
                        ui.end_row();
                    }
                });
            ui.add_space(4.0);
            ui.label(theme::muted("Grau = Vorauszahlungen, blau = Kosten. Ragt blau über grau hinaus, reicht das Geld nicht.", dark));
            let not_alloc: i64 = self.overview.iter().map(|r| r.not_allocable_cents()).sum();
            if not_alloc > 0 {
                let payout: i64 = self.overview.iter().map(|r| r.tenant_payout_cents()).sum();
                let due: i64 = self.overview.iter().map(|r| r.tenant_due_cents()).sum();
                let mut txt = format!(
                    "Vermieteranteil (trägt kein Mieter): {} dieser Kosten.",
                    euro(not_alloc));
                if payout > 0 {
                    txt.push_str(&format!(" Auszahlung an Mieter: {}.", euro(payout)));
                }
                if due > 0 {
                    txt.push_str(&format!(" Nachzahlung der Mieter: {}.", euro(due)));
                }
                ui.label(theme::muted(txt, dark));
            }
        });
    }

    // ------------------------------------------------------------
    // Verlauf
    // ------------------------------------------------------------
    fn ui_verlauf(&mut self, ui: &mut egui::Ui) {
        let dark = self.dark_mode;
        theme::card_frame(dark).show(ui, |ui| {
            egui::CollapsingHeader::new(
                egui::RichText::new(format!("📜  Verlauf ({})", self.audit_entries.len()))
                    .size(16.0).strong().color(theme::TEXT))
                .default_open(false)
                .id_salt("verlauf_card")
                .show(ui, |ui| {
                    ui.label(theme::muted(
                        "Automatisches Logbuch: jede Änderung an Beträgen, Zählerständen, \
                         Vorauszahlungen und Belegen – nur für dich sichtbar, nicht auf PDFs. \
                         Die letzten 100 Einträge.", dark));
                    ui.add_space(6.0);
                    if self.selected_property.is_none() {
                        ui.label(theme::muted("Bitte oben ein Objekt auswählen.", dark));
                        return;
                    }
                    if self.audit_entries.is_empty() {
                        ui.label(theme::muted(
                            "Noch keine Einträge. Änderungen an Beträgen und Zählerständen \
                             erscheinen hier ab der nächsten Bearbeitung.", dark));
                        return;
                    }
                    egui::Grid::new("audit_grid").num_columns(3).striped(true)
                        .spacing([12.0, 4.0]).show(ui, |ui| {
                            for e in &self.audit_entries {
                                ui.label(theme::muted(&e.at, dark));
                                ui.label(egui::RichText::new(e.action_label())
                                    .color(theme::PRIMARY).size(11.0));
                                ui.label(egui::RichText::new(&e.detail).color(theme::TEXT));
                                ui.end_row();
                            }
                        });
                });
        });
    }

    // ------------------------------------------------------------
    // Dialog: Snapshot (Nachweis) ansehen
    // ------------------------------------------------------------
    pub fn render_snapshot_dialog(&mut self, ctx: &egui::Context) {
        let Some(view) = self.snapshot_view.clone() else { return; };
        let mut close = false;
        let mut export = false;

        dialog_window(ctx, "📄  Erstellte Abrechnung (Nachweis)", self.dark_mode, |ui| {
            ui.set_min_width(700.0);
            let s = &view.snapshot;
            ui.label(theme::muted(format!(
                "{} · {} · {} · {}", s.created_at, s.kind_label(), s.year, s.short_hash()), self.dark_mode));
            ui.add_space(4.0);
            if view.verified {
                ui.label(egui::RichText::new("✔  Prüfsumme stimmt – Werte unverändert")
                    .color(theme::SUCCESS).strong());
            } else {
                ui.label(egui::RichText::new("⚠  Prüfsumme passt nicht – Datensatz wurde nachträglich verändert")
                    .color(theme::DANGER).strong());
            }
            ui.add_space(8.0);

            match (&view.payload, &view.error) {
                (_, Some(e)) => { ui.label(egui::RichText::new(e).color(theme::DANGER)); }
                (Some(p), _) => {
                    ui.label(theme::muted(format!(
                        "Objektsumme {} · Summe der Mieteranteile {} · erzeugt mit {}",
                        euro(p.total_costs_cents), euro(p.total_share_cents), p.created_with),
                        self.dark_mode));
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical()
                        .max_height(320.0)
                        .min_scrolled_height(150.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                        egui::Grid::new("snap_stmt").num_columns(4).striped(true)
                            .spacing([12.0, 4.0]).show(ui, |ui| {
                                ui.label(egui::RichText::new("Einheit").strong());
                                ui.label(egui::RichText::new("Mieter").strong());
                                ui.label(egui::RichText::new("Kostenanteil").strong());
                                ui.label(egui::RichText::new("Saldo").strong());
                                ui.end_row();
                                for st in &p.statements {
                                    ui.label(&st.unit.label);
                                    ui.label(st.tenant.as_ref().map(|t| t.tenant_name.clone())
                                        .unwrap_or_else(|| "leerstehend".into()));
                                    ui.label(euro(st.total_share_cents));
                                    ui.label(euro(st.balance_cents));
                                    ui.end_row();
                                }
                            });
                    });
                }
                (None, None) => {}
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.add(theme::primary_button("📄  PDF aus diesem Nachweis erneut erzeugen")).clicked() {
                    export = true;
                }
                if ui.add(theme::ghost_button("Schließen", self.dark_mode)).clicked() {
                    close = true;
                }
            });
        });

        if export {
            self.export_snapshot_pdf(&view);
            close = true;
        }
        if close { self.snapshot_view = None; }
    }

    /// Erzeugt aus dem Snapshot ein PDF (nicht aus der Live-DB!).
    fn export_snapshot_pdf(&mut self, view: &SnapshotView) {
        let Some(payload) = view.payload.clone() else {
            self.set_error("Snapshot nicht lesbar – kein PDF erzeugt.");
            return;
        };
        let prop = payload.property.clone();
        let year = payload.year;

        if let Some(unit_id) = view.snapshot.unit_id {
            // Einzelner Mieter
            let Some(stmt) = payload.statements.iter().find(|s| s.unit.id == unit_id) else {
                self.set_error("Einheit im Nachweis nicht gefunden.");
                return;
            };
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(format!("Abrechnung_{}_{}_{}.pdf",
                    crate::receipts::slug(&prop.name), crate::receipts::slug(&stmt.unit.label), year))
                .save_file()
            {
                match crate::pdf::generate_tenant_pdf(&path.to_string_lossy(), &prop, stmt, year) {
                    Ok(_) => self.set_status(format!("Nachweis-PDF gespeichert: {}", path.display())),
                    Err(e) => self.set_error(format!("PDF-Fehler: {}", e)),
                }
            }
        } else if let Some(path) = rfd::FileDialog::new()
            .set_file_name(format!("Archiv_{}_{}.pdf", crate::receipts::slug(&prop.name), year))
            .save_file()
        {
            match crate::pdf::generate_archive_pdf(&path.to_string_lossy(), &prop, &payload.statements, year) {
                Ok(_) => self.set_status(format!("Nachweis-Archiv gespeichert: {}", path.display())),
                Err(e) => self.set_error(format!("PDF-Fehler: {}", e)),
            }
        }
    }

    // ------------------------------------------------------------
    // Dialog: geführter Jahreswechsel
    // ------------------------------------------------------------
    pub fn render_jahreswechsel_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.jahreswechsel.as_mut().map(|d| {
            JahreswechselDraft {
                to_year: d.to_year, do_costs: d.do_costs, do_prepayments: d.do_prepayments,
                use_suggestion: d.use_suggestion, do_meters: d.do_meters,
                log: d.log.clone(), done: d.done,
            }
        }) else { return; };
        let mut close = false;
        let mut run = false;

        let Some(pid) = self.selected_property else {
            self.jahreswechsel = None;
            return;
        };
        let from_year = d.to_year - 1;
        // Direkt aus der DB: `self.units` ist evtl. noch nicht geladen, wenn der
        // Nutzer die Uebersicht nie verlassen hat.
        let units_count = self.db.list_units(pid).map(|u| u.len()).unwrap_or(0);
        let dark = self.dark_mode;

        dialog_window(ctx, "🔄  Jahreswechsel-Assistent", dark, |ui| {
            ui.set_min_width(640.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Zieljahr:").color(theme::TEXT));
                ui.add(egui::DragValue::new(&mut d.to_year).range(2000..=2100).speed(1.0));
                ui.label(theme::muted(format!("Quelle: {}", from_year), dark));
            });
            ui.add_space(6.0);
            ui.label(theme::muted(
                "Übernimmt die Daten des Vorjahres ins neue Jahr. Vorhandene Einträge werden \
                 nie überschrieben – nur leere Stellen gefüllt.", dark));
            ui.add_space(8.0);

            ui.checkbox(&mut d.do_costs,
                egui::RichText::new("Kostenbeträge übernehmen").color(theme::TEXT));
            ui.checkbox(&mut d.do_prepayments,
                egui::RichText::new("Vorauszahlungen übernehmen").color(theme::TEXT));
            ui.checkbox(&mut d.use_suggestion,
                egui::RichText::new("… statt 1:1 mit Vorschlag aus den Kosten (auf volle Euro aufgerundet)")
                    .color(theme::MUTED));
            ui.checkbox(&mut d.do_meters,
                egui::RichText::new("Zählerstände übernehmen (Endstand → neuer Anfangsstand)")
                    .color(theme::TEXT));
            ui.add_space(6.0);
            ui.label(theme::muted(format!(
                "Betroffen: {} Einheit(en). Kostenarten mit Verbrauchsschlüssel brauchen danach \
                 neue Endstände.", units_count), dark));

            if !d.log.is_empty() {
                ui.add_space(8.0);
                for line in &d.log {
                    ui.label(egui::RichText::new(line)
                        .color(if line.starts_with("✔") { theme::SUCCESS } else { theme::TEXT }));
                }
            }

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.add(theme::primary_button("Übernehmen")).clicked() { run = true; }
                if ui.add(theme::ghost_button(if d.done { "Schließen" } else { "Abbrechen" }, dark)).clicked() {
                    close = true;
                }
            });
        });
        self.jahreswechsel = Some(d);

        if run {
            if let Some(mut d) = self.jahreswechsel.take() {
                d.log.clear();
                let from = d.from_year();
                let to = d.to_year;
                if d.do_costs {
                    match self.db.copy_year_costs(pid, from, to) {
                        Ok(n) => d.log.push(format!("✔ Kosten: {} Beträge übernommen", n)),
                        Err(e) => d.log.push(format!("✖ Kosten: {}", e)),
                    }
                }
                if d.do_prepayments {
                    let r = if d.use_suggestion {
                        self.db.copy_prepayments_with_suggestion(pid, from, to)
                    } else {
                        self.db.copy_prepayments(pid, from, to)
                    };
                    match r {
                        Ok(n) => d.log.push(format!("✔ Vorauszahlungen: {} übernommen", n)),
                        Err(e) => d.log.push(format!("✖ Vorauszahlungen: {}", e)),
                    }
                }
                if d.do_meters {
                    match self.db.rollover_meter_readings(pid, from, to) {
                        Ok(n) => d.log.push(format!("✔ Zählerstände: {} übernommen", n)),
                        Err(e) => d.log.push(format!("✖ Zählerstände: {}", e)),
                    }
                }
                if !d.log.is_empty() {
                    d.log.push(format!("✔ Fertig. Abrechnungsjahr oben auf {} stellen.", to));
                    d.done = true;
                }
                self.jahreswechsel = Some(d);
                self.set_status(format!("Jahreswechsel {} → {} ausgeführt.", from, to));
                self.refresh_overview();
            }
        }
        if close { self.jahreswechsel = None; }
    }

    // ------------------------------------------------------------
    // Dialog: Wärmepumpen-Strom aufteilen
    // ------------------------------------------------------------
    pub fn render_wp_split_dialog(&mut self, ctx: &egui::Context) {
        if self.wp_split.is_none() { return; }
        let mut close = false;
        let mut apply = false;
        let dark = self.dark_mode;
        let mut d = self.wp_split.take().unwrap();

        // Kostenarten-Auswahl vorbereiten: nur Heiz- bzw. Warmwasserkostenarten
        // anbieten. Frisch-/Fern-/Abwasser, Müll oder Grundsteuer gehören nicht
        // in die Stromaufteilung – sie bleiben über „alle anzeigen“ erreichbar.
        use crate::waermepumpe::WpSeite;
        let alle_typen: Vec<(i64, String)> = self.cost_types.iter()
            .map(|c| (c.id, c.name.clone())).collect();
        let kandidaten = |seite: WpSeite, gewaehlt: Option<i64>| -> Vec<(i64, String)> {
            self.cost_types.iter()
                .filter(|c| crate::waermepumpe::passt_zur_wp_seite(c, seite)
                            || Some(c.id) == gewaehlt)
                .map(|c| (c.id, c.name.clone())).collect()
        };
        let heiz_typen = kandidaten(WpSeite::Heizung, d.ct_heating);
        let wasser_typen = kandidaten(WpSeite::Warmwasser, d.ct_water);

        // Pflichtenheft L.3.5: nichts stillschweigend ueberschreiben.
        let vorhanden: Option<(i64, i64)> = match (d.ct_heating, d.ct_water, self.selected_property) {
            (Some(h), Some(w), Some(pid)) => Some((
                self.db.cost_entry(pid, h, d.year),
                self.db.cost_entry(pid, w, d.year),
            )),
            _ => None,
        };
        let muss_fragen = vorhanden
            .map(|(h, w)| crate::waermepumpe::needs_overwrite_confirm(h, w))
            .unwrap_or(false);

        dialog_window(ctx, "🔧  Wärmepumpe: Strom aufteilen", dark, |ui| {
            ui.set_min_width(680.0);
            ui.label(theme::muted(
                "Die Wärmepumpe erzeugt Heizwärme und Warmwasser aus einem Stromzähler. \
                 Hier wird der eine Strombetrag auf zwei Kostenarten verteilt – vorher bitte \
                 die Vorlage (Kostenarten-Tab) anlegen.", dark));
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Gesamtstrom der Wärmepumpe (€):").color(theme::TEXT));
                ui.add(egui::DragValue::new(&mut d.total_eur).speed(1.0).range(0.0..=1_000_000.0));
                ui.label(theme::muted(format!("Jahr {}", d.year), dark));
            });
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Aufteilung:").color(theme::TEXT));
                ui.selectable_value(&mut d.mode, crate::waermepumpe::SplitMode::ByKwh,
                    "nach Wärmemengen (kWh)");
                ui.selectable_value(&mut d.mode, crate::waermepumpe::SplitMode::ByPercent,
                    "nach Prozent");
            });

            match d.mode {
                crate::waermepumpe::SplitMode::ByKwh => {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Wärmemenge Heizung (kWh):").color(theme::TEXT));
                        ui.add(egui::DragValue::new(&mut d.kwh_heating).speed(10.0).range(0.0..=10_000_000.0));
                        ui.add_space(12.0);
                        ui.label(egui::RichText::new("Wärmemenge Warmwasser (kWh):").color(theme::TEXT));
                        ui.add(egui::DragValue::new(&mut d.kwh_water).speed(10.0).range(0.0..=10_000_000.0));
                    });
                }
                crate::waermepumpe::SplitMode::ByPercent => {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Anteil Heizung (%):").color(theme::TEXT));
                        ui.add(egui::DragValue::new(&mut d.pct_heating).speed(1.0).range(0.0..=100.0));
                        ui.label(theme::muted(
                        format!("Warmwasser: {:.0} %", 100.0 - d.pct_heating).replace('.', ","),
                        dark));
                    });
                    ui.label(theme::muted(
                        "Ohne Wärmemengenzähler bleibt nur eine Schätzung – sie wird im \
                         Prüfprotokoll als Ausnahme geführt, nicht auf dem Mieter-PDF.", dark));
                }
            }

            ui.add_space(8.0);
            // Zwei Zeilen statt einer: mit zwei Auswahlfeldern nebeneinander
            // wurde die Beschriftung abgeschnitten, sobald das Fenster schmal war.
            egui::Grid::new("wp_cts").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label(egui::RichText::new("Kostenart Heizung:").color(theme::TEXT));
                combo(ui, "wp_ct_h", &mut d.ct_heating,
                      if d.zeige_alle { &alle_typen } else { &heiz_typen });
                ui.end_row();
                ui.label(egui::RichText::new("Kostenart Warmwasser:").color(theme::TEXT));
                combo(ui, "wp_ct_w", &mut d.ct_water,
                      if d.zeige_alle { &alle_typen } else { &wasser_typen });
                ui.end_row();
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut d.zeige_alle, "alle Kostenarten anzeigen")
                    .on_hover_text("Normalerweise werden nur Kostenarten angeboten, die zu Heizung \
                                    oder Warmwasser gehören. Wasser-, Müll- oder Grundsteuerkosten \
                                    haben mit dem Wärmepumpenstrom nichts zu tun.");
                ui.label(theme::muted(
                    "Es erscheinen nur Kostenarten für Heizung bzw. Warmwasser.", dark));
            });
            if heiz_typen.is_empty() || wasser_typen.is_empty() {
                ui.label(theme::muted(
                    "Fehlt hier eine Kostenart, lege sie im Kostenarten-Tab an \
                     (z. B. über die Vorlage „Wärmepumpe“).", dark));
            }

            ui.add_space(8.0);
            match d.preview() {
                Ok((h, w)) => {
                    let pct = crate::waermepumpe::heating_pct(d.mode, d.kwh_heating, d.kwh_water, d.pct_heating);
                    // deutsches Komma auch bei Prozentwerten
                    let p1 = |v: f64| format!("{:.1}", v).replace('.', ",");
                    ui.label(egui::RichText::new(format!(
                        "Heizung {} % = {}   ·   Warmwasser {} % = {}   ·   Kontrollsumme {}",
                        p1(pct), euro(h), p1(100.0 - pct), euro(w), euro(h + w)))
                        .color(theme::SUCCESS).strong());
                }
                Err(e) => { ui.label(egui::RichText::new(e).color(theme::MUTED)); }
            }

            if let Some((h, w)) = vorhanden {
                if muss_fragen {
                    ui.add_space(4.0);
                    egui::Frame::none()
                        .fill(if dark { egui::Color32::from_rgb(60, 45, 15) }
                              else { egui::Color32::from_rgb(255, 247, 224) })
                        .stroke(egui::Stroke::new(1.0_f32, theme::WARNING))
                        .rounding(egui::Rounding::same(6.0))
                        .inner_margin(egui::Margin::symmetric(10.0, 8.0))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(format!(
                                "⚠  Für {} stehen hier schon Beträge: Heizung {}, Warmwasser {}. \
                                 Beim Schreiben werden sie ersetzt.",
                                d.year, euro(h), euro(w)))
                                .color(if dark { theme::TEXT } else { theme::L_TEXT }));
                            ui.checkbox(&mut d.allow_overwrite,
                                egui::RichText::new("Vorhandene Beträge überschreiben")
                                    .color(theme::WARNING).strong());
                        });
                }
            }

            if let Some(info) = &d.info {
                let col = if info.starts_with("Bitte") { theme::WARNING } else { theme::SUCCESS };
                ui.label(egui::RichText::new(info).color(col));
            }

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.add(theme::primary_button("Beträge in Kostenarten schreiben")).clicked() {
                    apply = true;
                }
                if ui.add(theme::ghost_button("Schließen", dark)).clicked() { close = true; }
            });
        });

        if apply {
            // Ohne ausdrueckliche Bestaetigung wird nichts ueberschrieben.
            if muss_fragen && !d.allow_overwrite {
                d.info = Some("Bitte zuerst „Vorhandene Beträge überschreiben“ anhaken – \
                                es stehen bereits Beträge in den Kostenarten.".to_string());
                apply = false;
            }
        }
        if apply {
            match (d.ct_heating, d.ct_water, d.preview()) {
                (Some(cth), Some(ctw), Ok((h, w))) => {
                    let pid = self.selected_property;
                    if let Some(pid) = pid {
                        let r1 = self.db.set_cost_entry(pid, cth, d.year, h);
                        let r2 = self.db.set_cost_entry(pid, ctw, d.year, w);
                        if r1.is_ok() && r2.is_ok() {
                            d.info = Some(format!(
                                "Gespeichert: Heizung {}, Warmwasser {} (Summe {}).",
                                euro(h), euro(w), euro(h + w)));
                            self.set_status(format!("Wärmepumpen-Strom aufgeteilt: {} / {}", euro(h), euro(w)));
                            self.refresh_overview();
                        } else {
                            d.error = Some("Beträge konnten nicht gespeichert werden.".into());
                        }
                    }
                }
                (_, _, Err(e)) => { d.info = Some(e); }
                _ => { d.info = Some("Bitte beide Kostenarten auswählen.".into()); }
            }
        }

        if close { self.wp_split = None; } else { self.wp_split = Some(d); }
    }
}

// ============================================================
// Kleine UI-Bausteine
// ============================================================

/// Einheitliches Dialogfenster (gleicher Stil wie die übrigen Dialoge).
fn dialog_window(ctx: &egui::Context, title: &str, dark: bool,
                 add: impl FnOnce(&mut egui::Ui)) {
    let (fill, stroke) = if dark {
        (theme::SURFACE, theme::BORDER)
    } else {
        (theme::L_SURFACE, theme::L_BORDER)
    };
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .frame(egui::Frame::none()
            .fill(fill)
            .stroke(egui::Stroke::new(1.0_f32, stroke))
            .rounding(egui::Rounding::same(10.0))
            .inner_margin(egui::Margin::same(16.0))
            .shadow(egui::epaint::Shadow {
                offset: egui::vec2(0.0, 6.0), blur: 18.0, spread: 0.0,
                color: egui::Color32::from_black_alpha(140),
            }))
        .show(ctx, |ui| add(ui));
}

/// Große Zahlenkachel der KPI-Leiste.
fn kpi_tile(ui: &mut egui::Ui, icon: &str, label: &str, value: &str, sub: &str,
            color: egui::Color32, dark: bool) {
    let fill = if dark { theme::SURFACE } else { theme::L_SURFACE };
    let border = if dark { theme::BORDER } else { theme::L_BORDER };
    egui::Frame::none()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0_f32, border))
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(egui::Margin::symmetric(14.0, 12.0))
        .show(ui, |ui| {
            ui.set_min_height(74.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(icon).size(15.0));
                ui.label(egui::RichText::new(label).size(12.0)
                    .color(if dark { theme::MUTED } else { theme::L_MUTED }));
            });
            ui.label(egui::RichText::new(value).size(26.0).strong().color(color));
            ui.label(egui::RichText::new(sub).size(11.0)
                .color(if dark { theme::MUTED } else { theme::L_MUTED }));
        });
}

/// Objekt-Kachel. Gibt (property_id, Ziel-Tab) zurück, wenn geklickt.
fn object_card(ui: &mut egui::Ui, r: &crate::portfolio::OverviewRow, dark: bool)
    -> Option<(i64, super::app::Tab)> {
    let fill = if dark { theme::SURFACE } else { theme::L_SURFACE };
    let border = if dark { theme::BORDER } else { theme::L_BORDER };
    let stripe = match r.level() {
        2 => theme::DANGER,
        1 => theme::WARNING,
        _ => theme::SUCCESS,
    };
    let mut target: Option<(i64, super::app::Tab)> = None;

    let resp = egui::Frame::none()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0_f32, border))
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(egui::Margin::symmetric(12.0, 10.0))
        .show(ui, |ui| {
            // Volle Spaltenbreite, damit die Kacheln untereinander gleich breit sind
            ui.set_min_width(ui.available_width() - 4.0);
            ui.horizontal(|ui| {
                // Statusstreifen
                let (rect, _) = ui.allocate_exact_size(egui::vec2(5.0, 62.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 3.0, stripe);
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(&r.name)
                        .size(15.0).strong().color(if dark { theme::TEXT } else { theme::L_TEXT }));
                    if !r.address.is_empty() {
                        ui.label(egui::RichText::new(&r.address).size(11.0)
                            .color(if dark { theme::MUTED } else { theme::L_MUTED }));
                    }
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        ui.label(theme::muted(format!("🏠 {} / {} belegt", r.occupied, r.units), dark));
                        ui.label(theme::muted(format!("💰 {}", euro(r.costs_cents)), dark));
                        ui.label(theme::muted(format!("davon Mieter {}", euro(r.tenant_share_cents)), dark));
                    });
                    ui.horizontal(|ui| {
                        let frist = match (r.days_left, r.deadline_closed) {
                            (Some(_), true) => "⏰ abgeschlossen".to_string(),
                            (Some(d), false) if d < 0 => format!("⏰ {} Tage überfällig", -d),
                            (Some(d), false) => format!("⏰ Frist in {} Tagen", d),
                            (None, _) => "⏰ keine Daten".to_string(),
                        };
                        let fcol = match (r.days_left, r.deadline_closed) {
                            (Some(_), true) => theme::SUCCESS,
                            (Some(d), false) if d < 0 => theme::DANGER,
                            (Some(d), false) if d <= 60 => theme::WARNING,
                            _ => if dark { theme::MUTED } else { theme::L_MUTED },
                        };
                        ui.label(egui::RichText::new(frist).size(11.0).color(fcol));
                        match &r.last_snapshot {
                            Some((datum, art)) => ui.label(theme::muted(
                                format!("📄 {} ({})", &datum[..10.min(datum.len())], art), dark)),
                            None => ui.label(theme::muted("📄 keine Abrechnung", dark)),
                        };
                    });
                });
            });

            let reasons = r.reasons();
            if !reasons.is_empty() {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for reason in reasons.iter().take(3) {
                        ui.label(egui::RichText::new(format!("• {}", reason))
                            .size(11.0).color(stripe));
                    }
                });
            }
        }).response;

    let click = resp.interact(egui::Sense::click());
    if click.clicked() {
        target = Some((r.property_id, super::app::Tab::Objects));
    }
    if click.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    target
}

/// Zwei überlagerte Balken: Vorauszahlung (grau) und Kosten (blau).
fn ratio_bar(ui: &mut egui::Ui, soll: f32, ist: f32, dark: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(160.0, 14.0), egui::Sense::hover());
    let bg = if dark { theme::SURFACE_ALT } else { theme::L_SURFACE_ALT };
    ui.painter().rect_filled(rect, 3.0, bg);
    let clamp = |v: f32| v.clamp(0.0, 1.0);
    let h_soll = 6.0;
    let h_ist = 6.0;
    let soll_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left(), rect.top() + 1.0),
        egui::vec2(rect.width() * clamp(soll), h_soll));
    let ist_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left(), rect.top() + 1.0 + h_soll + 1.0),
        egui::vec2(rect.width() * clamp(ist), h_ist));
    ui.painter().rect_filled(soll_rect, 2.0,
        if dark { theme::MUTED } else { theme::L_MUTED });
    let ist_col = if ist > soll { theme::DANGER } else { theme::PRIMARY };
    ui.painter().rect_filled(ist_rect, 2.0, ist_col);
}

/// Combobox für Kostenarten (Wert = Option<i64>).
fn combo(ui: &mut egui::Ui, id: &str, current: &mut Option<i64>,
         optionen: &[(i64, String)]) {
    let label = current
        .and_then(|id| optionen.iter().find(|(cid, _)| *cid == id).map(|(_, n)| n.clone()))
        .unwrap_or_else(|| "— bitte wählen —".to_string());
    egui::ComboBox::from_id_salt(id)
        .selected_text(label)
        .width(210.0)
        .show_ui(ui, |ui| {
            for (id, name) in optionen {
                ui.selectable_value(current, Some(*id), name);
            }
        });
}
