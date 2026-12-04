use crate::db::Db;
use crate::models::*;
use crate::ui::theme;
use chrono::Datelike;
use eframe::egui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab { Overview, Objects, Units, Costs, Receipts, Readings, Billing, Deadlines, Co2, Reports, Settings, Help }

impl Tab {
    pub fn label(&self) -> &'static str {
        match self {
            Tab::Overview => "Übersicht",
            Tab::Objects => "Objekte", Tab::Units => "Einheiten & Mieter",
            Tab::Costs => "Kostenarten", Tab::Receipts => "Belege & Rechnungen",
            Tab::Readings => "Verbrauch",
            Tab::Billing => "Abrechnung",
            Tab::Deadlines => "Fristen",
            Tab::Co2 => "CO₂-Aufteilung", Tab::Reports => "Vergleich",
            Tab::Settings => "Einstellungen",
            Tab::Help => "Hilfe",
        }
    }
    pub fn icon(&self) -> &'static str {
        match self {
            Tab::Overview => "📊",
            Tab::Objects => "🏠", Tab::Units => "🚪", Tab::Costs => "💰",
            Tab::Receipts => "🗄",
            Tab::Readings => "📊", Tab::Billing => "📄",
            Tab::Deadlines => "⏰",
            Tab::Co2 => "🌱", Tab::Reports => "📈",
            Tab::Settings => "⚙",
            Tab::Help => "❓",
        }
    }
    pub fn all() -> [Tab; 12] {
        [Tab::Overview, Tab::Objects, Tab::Units, Tab::Costs, Tab::Receipts, Tab::Readings,
         Tab::Billing, Tab::Deadlines, Tab::Co2, Tab::Reports, Tab::Settings, Tab::Help]
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            Tab::Overview => "overview",
            Tab::Objects => "objects", Tab::Units => "units", Tab::Costs => "costs",
            Tab::Receipts => "receipts",
            Tab::Readings => "readings", Tab::Billing => "billing",
            Tab::Deadlines => "deadlines",
            Tab::Co2 => "co2",
            Tab::Reports => "reports", Tab::Settings => "settings",
            Tab::Help => "help",
        }
    }
    pub fn from_str(s: &str) -> Tab {
        match s {
            "units" => Tab::Units, "costs" => Tab::Costs,
            "receipts" => Tab::Receipts,
            "readings" => Tab::Readings,
            "billing" => Tab::Billing,
            "deadlines" => Tab::Deadlines,
            "co2" => Tab::Co2, "reports" => Tab::Reports,
            "overview" => Tab::Overview,
            "settings" => Tab::Settings,
            "help" => Tab::Help, _ => Tab::Objects,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKind { Info, Success, Warning, Error }

pub struct App {
    pub db: Db,
    pub cfg: Config,
    pub tab: Tab,
    pub year: i32,
    pub dark_mode: bool,
    pub status: String,
    pub status_kind: StatusKind,
    pub show_backup_banner: bool,

    pub properties: Vec<Property>,
    pub selected_property: Option<i64>,
    pub editing_property: Property,
    pub editing_unit: Unit,
    pub editing_tenant: TenantPeriod,
    pub lease_start_display: String,
    pub lease_end_display: String,
    pub editing_household: HouseholdMember,
    pub editing_cost_type: CostType,
    pub units: Vec<Unit>,
    pub selected_unit: Option<i64>,
    pub tenant_periods: Vec<TenantPeriod>,
    pub household: Vec<HouseholdMember>,
    pub selected_tenant_period: Option<i64>,
    pub cost_types: Vec<CostType>,
    pub statements: Vec<crate::calc::Statement>,

    pub receipts: Vec<Receipt>,
    pub receipt_draft: Option<crate::ui::receipts::ReceiptDraft>,
    /// Puffer fuer Datums-Eingaben in der Belegtabelle (id -> Text)
    pub receipt_date_edits: std::collections::HashMap<i64, String>,

    /// Automatisch berechnete Abrechnungsfristen (offen + abgeschlossen)
    pub prepayment_draft: Option<crate::ui::checks::PrepaymentDraft>,

    pub deadlines: Vec<crate::deadlines::DeadlineItem>,
    /// Banner fuer diese Sitzung weggeklickt
    pub deadline_banner_dismissed: bool,

    pub delete_confirmation: Option<DeleteRequest>,

    // ---- 2.0: Uebersicht, Verlauf, Nachweise ----
    /// Zeilen der Portfolio-Uebersicht (alle Objekte im Abrechnungsjahr).
    pub overview: Vec<crate::portfolio::OverviewRow>,
    pub overview_summary: crate::portfolio::OverviewSummary,
    /// Erste-Schritte-Checkliste des aktuell gewaehlten Objekts.
    pub checklist: Vec<crate::portfolio::ChecklistStep>,
    /// Verlaufseintraege des gewaehlten Objekts (neueste zuerst).
    pub audit_entries: Vec<crate::models::AuditEntry>,
    /// Erstellte Abrechnungen (Snapshots) des gewaehlten Objekts.
    pub snapshots: Vec<crate::models::BillingSnapshot>,
    /// Dialog: Nachweis ansehen / PDF aus Snapshot erneut erzeugen.
    pub snapshot_view: Option<crate::ui::overview::SnapshotView>,
    /// Dialog: gefuehrter Jahreswechsel.
    pub jahreswechsel: Option<crate::ui::overview::JahreswechselDraft>,
    /// Dialog: Wärmepumpen-Strom aufteilen.
    pub wp_split: Option<crate::ui::overview::WpSplitDraft>,
    /// Nur auf der Uebersicht: Filter "nur Handlungsbedarf".
    pub overview_filter_action: bool,
    /// 2.0: "Über das Programm"-Dialog (Lizenz, Quelle, Unterstützung).
    pub show_about: bool,
    /// 2.0: Unterstuetzungshinweis nach einer Abrechnung einblenden.
    pub show_support_card: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply_style(&cc.egui_ctx, true);
        let path = crate::db::db_path();
        // "Idiotensicher": Eine defekte, gesperrte oder schreibgeschuetzte
        // Datenbank darf nicht als Panik enden. Statt dessen verstaendliche
        // Meldung mit Pfad und Hinweis auf die .bak-Sicherung, dann beenden.
        let db = match Db::open(&path) {
            Ok(db) => db,
            Err(e) => {
                eprintln!("Datenbank konnte nicht geoeffnet werden: {} ({})", e, path);
                let _ = rfd::MessageDialog::new()
                    .set_level(rfd::MessageLevel::Error)
                    .set_title("NebenkostenFux – Datenbank nicht verfügbar")
                    .set_description(format!(
                        "Die Datenbank konnte nicht geöffnet werden:\n\n{}\n\nDatei:\n{}\n\n\
                         Mögliche Ursachen:\n\
                         • Der Ordner ist nicht beschreibbar (z. B. schreibgeschützter Stick).\n\
                         • Eine zweite Programm-Instanz hält die Datei.\n\
                         • Die Datei ist beschädigt (dann hilft meist die Sicherung \"nebenkosten.db.bak\" \
                         im selben Ordner).",
                        e, path))
                    .set_buttons(rfd::MessageButtons::Ok)
                    .show();
                std::process::exit(1);
            }
        };
        let cfg = db.get_config();
        let last_pid = cfg.last_property_id;
        let last_year = cfg.last_year;
        let last_tab = cfg.last_tab.clone();

        let mut app = Self {
            db, cfg, tab: Tab::Objects, year: chrono::Local::now().year(),
            dark_mode: true,
            status: String::new(), status_kind: StatusKind::Info,
            show_backup_banner: false,
            properties: Vec::new(), selected_property: None,
            editing_property: Property::default(),
            editing_unit: Unit::default(),
            editing_tenant: TenantPeriod::default(),
            lease_start_display: String::new(),
            lease_end_display: String::new(),
            editing_household: HouseholdMember::default(),
            editing_cost_type: CostType::default(),
            units: Vec::new(), selected_unit: None,
            tenant_periods: Vec::new(), household: Vec::new(),
            selected_tenant_period: None,
            cost_types: Vec::new(), statements: Vec::new(),
            receipts: Vec::new(), receipt_draft: None,
            receipt_date_edits: std::collections::HashMap::new(),
            prepayment_draft: None,
            deadlines: Vec::new(), deadline_banner_dismissed: false,
            delete_confirmation: None,
            overview: Vec::new(),
            overview_summary: crate::portfolio::OverviewSummary::default(),
            checklist: Vec::new(),
            audit_entries: Vec::new(),
            snapshots: Vec::new(),
            snapshot_view: None,
            jahreswechsel: None,
            wp_split: None,
            overview_filter_action: false,
            show_about: false,
            show_support_card: false,
        };
        app.reload_properties();
        app.reload_cost_types();
        app.refresh_deadlines();

        if let Some(pid) = last_pid {
            if app.properties.iter().any(|p| p.id == pid) {
                app.selected_property = Some(pid);
                app.reload_units();
                app.select_first_unit_if_none();
                if let Some(p) = app.properties.iter().find(|p| p.id == pid) {
                    app.editing_property = p.clone();
                }
            }
        }
        if let Some(y) = last_year {
            if y >= 2000 && y <= 2100 { app.year = y; }
        }
        // 2.0: Beim Start immer die Uebersicht zeigen (Entscheidung im
        // Pflichtenheft 1.2) – `last_tab` wird weiter gespeichert, aber nicht
        // mehr ausgewertet. Fuer Screenshots/Tests laesst sich der Start-Tab
        // ueber NEBENKOSTEN_START_TAB=<tab> erzwingen.
        app.tab = match std::env::var("NEBENKOSTEN_START_TAB") {
            Ok(t) if !t.trim().is_empty() => Tab::from_str(&t.trim()),
            _ => Tab::Overview,
        };
        let _ = &last_tab;

        app.check_backup_reminder();
        app.debug_open_dialog();
        app
    }

    /// Nur in Debug-Builds: erlaubt es, einen Dialog direkt beim Start zu
    /// oeffnen (`NEBENKOSTEN_DEBUG_DIALOG=wp|jahreswechsel|snapshot`).
    /// Wird fuer Screenshots gebraucht, weil sich Dialoge nicht per Skript
    /// anklicken lassen. In Release-Builds existiert die Funktion nicht.
    #[cfg(debug_assertions)]
    fn debug_open_dialog(&mut self) {
        // Fuer Screenshots: Abrechnung vorberechnen, damit die Tabelle im
        // Bild erscheint (Klick auf 'Berechnen' laesst sich nicht skripten).
        if std::env::var("NEBENKOSTEN_DEBUG_CALC").is_ok() {
            if let Some(pid) = self.selected_property {
                self.statements = crate::calc::calculate(&self.db, pid, self.year);
                self.maybe_show_support_hint(pid, self.year);
                self.tab = Tab::Billing;
            }
        }
        let Ok(was) = std::env::var("NEBENKOSTEN_DEBUG_DIALOG") else { return; };
        match was.as_str() {
            "wp" => {
                self.tab = Tab::Costs;
                let (h, w) = crate::waermepumpe::find_strom_cost_types(&self.cost_types);
                let mut d = crate::ui::overview::WpSplitDraft::new(self.year, h, w);
                d.total_eur = 1500.0;
                d.kwh_heating = 12_000.0;
                d.kwh_water = 3_000.0;
                self.wp_split = Some(d);
            }
            "jahreswechsel" => {
                self.jahreswechsel = Some(
                    crate::ui::overview::JahreswechselDraft::new(self.year));
            }
            "snapshot" => {
                self.tab = Tab::Billing;
                if let Some(pid) = self.selected_property {
                    // Fuer Screenshots: liegt fuer das Jahr noch kein Nachweis
                    // vor, wird er einmal erzeugt (nur Debug-Build).
                    let mut snaps = self.db.list_billing_snapshots(pid, None);
                    self.statements = crate::calc::calculate(&self.db, pid, self.year);
                    if self.db.list_billing_snapshots(pid, Some(self.year)).is_empty() {
                        if let Some(prop) = self.current_property().cloned() {
                            let stmts = crate::calc::calculate(&self.db, pid, self.year);
                            if !stmts.is_empty() {
                                let _ = crate::snapshot::store(&self.db, &prop, &stmts,
                                    self.year, "all", None, "Schnellabrechnung: alle Mieter");
                                snaps = self.db.list_billing_snapshots(pid, None);
                            }
                        }
                    }
                    if let Some(sn) = snaps.into_iter().next() {
                        let verified = crate::snapshot::verify(&sn);
                        let (payload, error) = match crate::snapshot::parse_payload(&sn) {
                            Ok(p) => (Some(p), None),
                            Err(e) => (None, Some(e)),
                        };
                        self.snapshot_view = Some(crate::ui::overview::SnapshotView {
                            snapshot: sn, payload, error, verified,
                        });
                    }
                }
            }
            "about" => {
                self.show_about = true;
            }
            "support" => {
                // Nur fuer Screenshots/Pruefung: Abrechnung berechnen und den
                // Unterstuetzungshinweis sofort anzeigen.
                self.tab = Tab::Billing;
                if let Some(pid) = self.selected_property {
                    self.statements = crate::calc::calculate(&self.db, pid, self.year);
                    self.show_support_card = !self.statements.is_empty();
                }
            }
            _ => {}
        }
    }

    #[cfg(not(debug_assertions))]
    fn debug_open_dialog(&mut self) {}

    pub fn set_status(&mut self, s: impl Into<String>) {
        self.status = s.into();
        self.status_kind = StatusKind::Success;
    }
    pub fn set_error(&mut self, s: impl Into<String>) {
        self.status = s.into();
        self.status_kind = StatusKind::Error;
    }

    pub fn set_warning(&mut self, s: impl Into<String>) {
        self.status = s.into();
        self.status_kind = StatusKind::Warning;
    }

    /// Prueft, ob die gegebene Periode sich mit einer bestehenden Periode
    /// derselben Einheit ueberschneidet. Gibt den Namen des kollidierenden
    /// Mieters zurueck (falls vorhanden). `current_id` wird ignoriert
    /// (also die Periode, die gerade gespeichert wird).
    pub fn check_tenant_overlap(
        &self,
        current_id: i64,
        unit_id: i64,
        lease_start_iso: &str,
        lease_end_iso: Option<&str>,
    ) -> Option<(String, String, String)> {
        let start = lease_start_iso.trim();
        if start.is_empty() { return None; }
        let end_s = lease_end_iso
            .map(|e| e.trim())
            .filter(|e| !e.is_empty())
            .unwrap_or("9999-12-31");

        for t in &self.tenant_periods {
            // Nur Perioden derselben Einheit vergleichen
            if t.unit_id != unit_id { continue; }
            if t.id == current_id { continue; }
            let ts = t.lease_start.trim();
            if ts.is_empty() { continue; }
            let te_s = t.lease_end.as_ref()
                .map(|e| e.trim())
                .filter(|e| !e.is_empty())
                .unwrap_or("9999-12-31");
            if start <= te_s && ts <= end_s {
                let fmt = |iso: &str| {
                    chrono::NaiveDate::parse_from_str(iso, "%Y-%m-%d")
                        .map(|d| d.format("%d.%m.%Y").to_string())
                        .unwrap_or_else(|_| iso.to_string())
                };
                let other_range = format!(
                    "{} - {}",
                    fmt(ts),
                    t.lease_end.as_ref().map(|e| fmt(e)).unwrap_or_else(|| "offen".into())
                );
                let new_range = format!(
                    "{} - {}",
                    fmt(start),
                    lease_end_iso.map(fmt).unwrap_or_else(|| "offen".into())
                );
                return Some((
                    t.tenant_name.clone(),
                    other_range,
                    new_range,
                ));
            }
        }
        None
    }

    /// Liefert alle IDs der aktuellen Mieterperioden, die sich mit einer
    /// anderen Periode ueberschneiden (fuer die Tabellen-Markierung).
    pub fn find_overlapping_tenant_ids(&self) -> std::collections::HashSet<i64> {
        let mut result = std::collections::HashSet::new();
        let p = &self.tenant_periods;
        for i in 0..p.len() {
            for j in (i + 1)..p.len() {
                let a = &p[i];
                let b = &p[j];
                // Nur innerhalb derselben Einheit vergleichen
                if a.unit_id != b.unit_id { continue; }
                let a_end = a.lease_end.as_ref()
                    .map(|e| e.trim())
                    .filter(|e| !e.is_empty())
                    .unwrap_or("9999-12-31");
                let b_end = b.lease_end.as_ref()
                    .map(|e| e.trim())
                    .filter(|e| !e.is_empty())
                    .unwrap_or("9999-12-31");
                if a.lease_start.trim() <= b_end && b.lease_start.trim() <= a_end {
                    result.insert(a.id);
                    result.insert(b.id);
                }
            }
        }
        result
    }

    pub fn save_session(&mut self) {
        self.cfg.last_property_id = self.selected_property;
        self.cfg.last_year = Some(self.year);
        self.cfg.last_tab = Some(self.tab.as_str().to_string());
        let _ = self.db.set_config(&self.cfg);
    }

    /// Lädt eine Mieterperiode in den Editor und konvertiert Daten ins DE-Format.
    pub fn load_tenant_into_editor(&mut self, t: &TenantPeriod) {
        self.editing_tenant = t.clone();
        self.lease_start_display = crate::models::iso_to_german(&t.lease_start);
        self.lease_end_display = t.lease_end.as_ref()
            .map(|e| crate::models::iso_to_german(e))
            .unwrap_or_default();
    }

    /// Leert den Mieter-Editor (für neue Periode / nach Löschen).
    pub fn clear_tenant_editor(&mut self) {
        self.editing_tenant = TenantPeriod::default();
        self.lease_start_display.clear();
        self.lease_end_display.clear();
    }

    /// Überträgt die DE-Datumsstrings zurück ins ISO-Format im editing_tenant.
    /// Atomar: bei Fehler bleibt editing_tenant unverändert.
    pub fn commit_tenant_dates(&mut self) -> Result<(), String> {
        if self.lease_start_display.trim().is_empty() {
            return Err("Mietbeginn darf nicht leer sein.".to_string());
        }
        let iso_start = crate::models::german_to_iso(&self.lease_start_display)?;
        let iso_end = if self.lease_end_display.trim().is_empty() {
            None
        } else {
            Some(crate::models::german_to_iso(&self.lease_end_display)?)
        };
        // Plausibilitaet: ein Mietende vor dem Mietbeginn ergaebe 0 Monate und
        // eine unsichtbare, aber verwirrende Periode.
        if let Some(end) = iso_end.as_ref() {
            if end.as_str() < iso_start.as_str() {
                return Err("Mietende liegt vor dem Mietbeginn – bitte die Daten prüfen.".to_string());
            }
        }
        self.editing_tenant.lease_start = iso_start;
        self.editing_tenant.lease_end = iso_end;
        Ok(())
    }

    pub fn save_pending_editors(&mut self) {
        if self.editing_property.id != 0 && !self.editing_property.name.trim().is_empty() {
            let _ = self.db.save_property(&self.editing_property);
        }
        if self.editing_unit.id != 0 && !self.editing_unit.label.trim().is_empty() {
            let _ = self.db.save_unit(&self.editing_unit);
        }
        if self.editing_tenant.id != 0 && !self.editing_tenant.tenant_name.trim().is_empty() {
            if self.commit_tenant_dates().is_ok() {
                let _ = self.db.save_tenant_period(&self.editing_tenant);
            }
        }
        if self.editing_household.id != 0 && !self.editing_household.name.trim().is_empty() {
            let _ = self.db.save_household(&self.editing_household);
        }
        if self.editing_cost_type.id != 0 && !self.editing_cost_type.name.trim().is_empty() {
            let _ = self.db.save_cost_type(&self.editing_cost_type);
        }
    }

    pub fn save_and_quit(&mut self, ctx: &egui::Context) {
        // Bei vorgemerktem Restore: NICHTS speichern,
        // sonst wuerden die aktuellen (alten) Daten das Backup ueberschreiben.
        if crate::backup::has_pending_restore(&self.db.path) {
            eprintln!("Restore vorgemerkt – speichere nichts.");
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        self.save_pending_editors();
        self.save_session();
        // Auto-Backup (behaelt die letzten 10)
        match crate::backup::auto_backup(&self.db.path, 10) {
            Ok(path) => {
                eprintln!("Auto-Backup erstellt: {}", path);
            }
            Err(e) => {
                eprintln!("Auto-Backup fehlgeschlagen: {}", e);
            }
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    pub fn reload_properties(&mut self) {
        self.properties = self.db.list_properties().unwrap_or_default();
        if self.selected_property.is_none() {
            self.selected_property = self.properties.first().map(|p| p.id);
        }
    }
    pub fn reload_units(&mut self) {
        if let Some(pid) = self.selected_property {
            self.units = self.db.list_units(pid).unwrap_or_default();
        } else { self.units.clear(); }
        self.reload_tenant_periods();
    }
    /// Beim Oeffnen des Tabs "Einheiten & Mieter" die erste Einheit vorauswaehlen,
    /// damit nicht ein leeres Formular erscheint.
    pub fn select_first_unit_if_none(&mut self) {
        if self.selected_unit.is_none() {
            if let Some(u) = self.units.first().cloned() {
                self.selected_unit = Some(u.id);
                self.editing_unit = u;
                self.reload_tenant_periods();
            }
        }
    }
    pub fn reload_tenant_periods(&mut self) {
        if let Some(uid) = self.selected_unit {
            self.tenant_periods = self.db.list_tenant_periods(uid).unwrap_or_default();
        } else { self.tenant_periods.clear(); }
        self.reload_household();
    }
    pub fn reload_household(&mut self) {
        if let Some(tid) = self.selected_tenant_period {
            self.household = self.db.list_household(tid).unwrap_or_default();
        } else { self.household.clear(); }
    }
    pub fn reload_cost_types(&mut self) {
        self.cost_types = self.db.list_cost_types().unwrap_or_default();
    }
    /// Fristen neu berechnen (nach Objekt-/Jahreswechsel, Abschluss, Start).
    pub fn refresh_deadlines(&mut self) {
        self.deadlines = crate::deadlines::collect(
            &self.db, &self.properties, chrono::Local::now().date_naive());
    }
    pub fn current_property(&self) -> Option<&Property> {
        self.selected_property.and_then(|id| self.properties.iter().find(|p| p.id == id))
    }
    fn check_backup_reminder(&mut self) {
        let days = self.cfg.backup_reminder_days;
        if days <= 0 { return; }
        let need = match &self.cfg.last_backup {
            None => true,
            Some(date) => {
                if let Ok(d) = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d") {
                    (chrono::Local::now().date_naive() - d).num_days() > days
                } else { true }
            }
        };
        self.show_backup_banner = need;
    }
    pub fn mark_backup_done(&mut self) {
        self.cfg.last_backup = Some(chrono::Local::now().format("%Y-%m-%d").to_string());
        let _ = self.db.set_config(&self.cfg);
        self.show_backup_banner = false;
    }

    /// 2.0: Unterstuetzungshinweis nach einer erfolgreichen Abrechnung.
    /// Leitplanken: hoechstens einmal je Objekt+Jahr, hoechstens eine Anzeige
    /// pro Tag, abschaltbar. Rein additiv in der Config – aeltere Versionen
    /// ignorieren die Schluessel.
    pub fn maybe_show_support_hint(&mut self, pid: i64, year: i32) {
        if self.cfg.support_hint_disabled { return; }
        let key = format!("{}:{}", pid, year);
        let seen_list = self.cfg.support_hint_seen.clone().unwrap_or_default();
        if seen_list.split(',').any(|k| k.trim() == key) { return; }
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        if self.cfg.support_hint_last_shown.as_deref() == Some(today.as_str()) { return; }

        // Sofort vermerken: Wer den Hinweis wegklickt oder das Programm
        // schliesst, bekommt ihn nicht beim naechsten Start wieder.
        let mut seen: Vec<String> = seen_list
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        seen.push(key);
        self.cfg.support_hint_seen = Some(seen.join(","));
        self.cfg.support_hint_last_shown = Some(today);
        let _ = self.db.set_config(&self.cfg);
        self.show_support_card = true;
    }

    /// Schließen (×) des Unterstuetzungshinweises – nur fuer diese Anzeige.
    pub fn dismiss_support_hint(&mut self) {
        self.show_support_card = false;
    }

    /// "Nie wieder anzeigen" – dauerhaft in der Config.
    pub fn disable_support_hint(&mut self) {
        self.cfg.support_hint_disabled = true;
        self.show_support_card = false;
        let _ = self.db.set_config(&self.cfg);
        self.set_status("Danke – der Hinweis erscheint nicht mehr. Die Kaffeekasse bleibt in der Hilfe.");
    }

    /// In den Einstellungen wieder einschalten.
    pub fn reset_support_hint(&mut self) {
        self.cfg.support_hint_disabled = false;
        self.cfg.support_hint_seen = None;
        self.cfg.support_hint_last_shown = None;
        self.show_support_card = false;
        let _ = self.db.set_config(&self.cfg);
        self.set_status("Der Unterstützungshinweis erscheint nach der nächsten Abrechnung wieder.");
    }

    fn render_delete_confirmation(&mut self, ctx: &egui::Context) {
        let Some(req) = self.delete_confirmation.clone() else { return; };
        let mut confirmed = false;
        let mut cancelled = false;

        egui::Window::new("🗑  Löschen bestätigen")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_min_width(440.0_f32);
                ui.add_space(8.0_f32);
                let (title, warning) = match &req {
                    DeleteRequest::Property { name, .. } => (
                        format!("Objekt »{}« löschen?", name),
                        "Alle zugehörigen Einheiten, Mieter, Verbrauchswerte, Kosten und Vorauszahlungen werden unwiderruflich gelöscht!",
                    ),
                    DeleteRequest::Unit { label, tenant_count, .. } => (
                        format!("Einheit »{}« löschen?", label),
                        if *tenant_count > 0 {
                            "Diese Einheit hat noch Mieterperioden. Alle zugehörigen Mieter, Haushaltsmitglieder, Verbrauchswerte und Vorauszahlungen werden gelöscht!"
                        } else {
                            "Zugehörige Verbrauchswerte und Vorauszahlungen werden gelöscht."
                        },
                    ),
                    DeleteRequest::Tenant { name, .. } => (
                        format!("Mieterperiode »{}« löschen?", name),
                        "Zugehörige Haushaltsmitglieder werden mitgelöscht.",
                    ),
                    DeleteRequest::Household { name, .. } => (
                        format!("Haushaltsmitglied »{}« löschen?", name),
                        "",
                    ),
                    DeleteRequest::CostType { name, .. } => (
                        format!("Kostenart »{}« löschen?", name),
                        "Alle erfassten Beträge zu dieser Kostenart in allen Jahren werden gelöscht!",
                    ),
                    DeleteRequest::Receipt { file_name, .. } => (
                        format!("Beleg »{}« entfernen?", file_name),
                        "Die Kopie im Belege-Ordner wird gelöscht. Deine Originaldatei (Scanner-Ordner, Desktop) bleibt unberührt.",
                    ),
                };
                ui.label(egui::RichText::new(title).size(16.0_f32).strong());
                if !warning.is_empty() {
                    ui.add_space(8.0_f32);
                    egui::Frame::none()
                        .fill(egui::Color32::from_rgb(60, 20, 20))
                        .stroke(egui::Stroke::new(1.0_f32, theme::DANGER))
                        .rounding(egui::Rounding::same(6.0_f32))
                        .inner_margin(egui::Margin::same(10.0_f32))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("⚠").color(theme::DANGER).size(18.0_f32));
                            ui.label(egui::RichText::new(warning).color(egui::Color32::from_rgb(255, 200, 200)));
                        });
                }
                ui.add_space(12.0_f32);
                ui.horizontal(|ui| {
                    if ui.add(theme::danger_button("🗑  Endgültig löschen")).clicked() { confirmed = true; }
                    if ui.add(theme::ghost_button("Abbrechen", self.dark_mode)).clicked() { cancelled = true; }
                });
            });

        if confirmed {
            match req {
                DeleteRequest::Property { id, .. } => {
                    let _ = self.db.delete_property(id);
                    self.selected_property = None;
                    self.editing_property = Property::default();
                    self.reload_properties();
                }
                DeleteRequest::Unit { id, .. } => {
                    let _ = self.db.delete_unit(id);
                    self.selected_unit = None;
                    self.editing_unit = Unit::default();
                    self.reload_units();
                }
                DeleteRequest::Tenant { id, .. } => {
                    let _ = self.db.delete_tenant_period(id);
                    self.selected_tenant_period = None;
                    self.editing_tenant = TenantPeriod::default();
                    self.reload_tenant_periods();
                }
                DeleteRequest::Household { id, .. } => {
                    let _ = self.db.delete_household(id);
                    self.reload_household();
                }
                DeleteRequest::CostType { id, .. } => {
                    let _ = self.db.delete_cost_type(id);
                    self.reload_cost_types();
                }
                DeleteRequest::Receipt { id, stored_path, .. } => {
                    crate::receipts::remove_file(&stored_path);
                    let _ = self.db.delete_receipt(id);
                    self.receipts.retain(|r| r.id != id);
                }
            }
            self.delete_confirmation = None;
            self.set_status("Gelöscht.");
        }
        if cancelled { self.delete_confirmation = None; }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Belege per Drag & Drop übernehmen – funktioniert in jedem Reiter.
        // Es wird nichts sofort gespeichert: erst der Import-Dialog (Kostenart,
        // Datum, Betrag), dann landet die Kopie im Belege-Ordner.
        let dropped: Vec<std::path::PathBuf> = ctx.input(|i| {
            i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect()
        });
        if !dropped.is_empty() {
            self.open_receipt_import(dropped);
        }
        if !ctx.input(|i| i.raw.hovered_files.is_empty()) {
            let pos = ctx.screen_rect().center() - egui::vec2(210.0, 34.0);
            egui::Area::new(egui::Id::new("drop_overlay"))
                .order(egui::Order::Foreground)
                .fixed_pos(pos)
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .fill(theme::SURFACE_ALT)
                        .stroke(egui::Stroke::new(2.0_f32, theme::PRIMARY))
                        .rounding(egui::Rounding::same(10.0_f32))
                        .inner_margin(egui::Margin::symmetric(22.0, 14.0))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("📥  Dateien ablegen = Beleg übernehmen")
                                .size(16.0_f32).strong().color(theme::TEXT));
                        });
                });
        }

        egui::TopBottomPanel::top("topbar").frame(theme::panel_frame(self.dark_mode)).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("{}", crate::APP_NAME))
                    .size(20.0_f32).strong().color(theme::TEXT));
                ui.add_space(20.0_f32);
                ui.label(egui::RichText::new("Jahr:").color(theme::MUTED));
                let year_resp = ui.add(
                    egui::DragValue::new(&mut self.year).range(2000..=2100).speed(1.0_f32));
                if year_resp.changed() {
                    // Jahr gewechselt: alles, was vom Abrechnungsjahr abhängt, neu laden
                    self.reload_units();
                    self.select_first_unit_if_none();
                    self.refresh_deadlines();
                    self.refresh_overview();
                    // Der Unterstuetzungshinweis gehoert zur alten Abrechnung
                    self.show_support_card = false;
                }
                ui.add_space(20.0_f32);
                ui.label(egui::RichText::new("Objekt:").color(theme::MUTED));
                let sel = self.current_property().map(|p| p.name.clone())
                    .unwrap_or_else(|| "— bitte wählen —".into());
                egui::ComboBox::from_id_salt("prop")
                    .selected_text(sel).width(260.0_f32)
                    .show_ui(ui, |ui| {
                        let ids: Vec<(i64, String)> = self.properties.iter()
                            .map(|p| (p.id, p.name.clone())).collect();
                        for (id, name) in ids {
                            if ui.selectable_label(self.selected_property == Some(id), name).clicked() {
                                self.selected_property = Some(id);
                                self.reload_units();
                                self.show_support_card = false;
                                if let Some(p) = self.properties.iter().find(|p| p.id == id) {
                                    self.editing_property = p.clone();
                                }
                            }
                        }
                    });


            });
        });

        if self.show_backup_banner {
            egui::TopBottomPanel::top("backup_banner")
                .frame(egui::Frame::none().fill(theme::WARNING)
                    .inner_margin(egui::Margin::symmetric(16.0_f32, 8.0_f32)))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        let dark = egui::Color32::from_rgb(30, 30, 30);
                        ui.label(egui::RichText::new("⚠ Backup fällig!").color(dark).strong());
                        ui.label(egui::RichText::new(match &self.cfg.last_backup {
                            Some(d) => format!("Letztes Backup: {}", d),
                            None => "Noch kein Backup erstellt.".to_string(),
                        }).color(dark));
                        ui.add_space(10.0_f32);
                        if ui.add(theme::ghost_button("Backup jetzt erstellen", self.dark_mode)).clicked() {
                            self.tab = Tab::Settings;
                        }
                        if ui.add(theme::ghost_button("Ignorieren", self.dark_mode)).clicked() {
                            self.show_backup_banner = false;
                        }
                    });
                });
        }

        // Fristen-Banner (§ 556 Abs. 3 BGB): warnt, bevor die Frist platzt.
        if !self.deadline_banner_dismissed {
            let worst = self.deadlines.iter()
                .filter(|d| !d.is_closed() && d.days_left <= 60)
                .min_by_key(|d| d.days_left)
                .cloned();
            if let Some(d) = worst {
                let overdue = d.days_left < 0;
                let fill = if overdue { theme::DANGER } else { theme::WARNING };
                let text_col = if overdue {
                    egui::Color32::WHITE
                } else {
                    egui::Color32::from_rgb(35, 25, 5)
                };
                egui::TopBottomPanel::top("deadline_banner")
                    .frame(egui::Frame::none().fill(fill)
                        .inner_margin(egui::Margin::symmetric(16.0_f32, 8.0_f32)))
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("⏰ Frist:").color(text_col).strong());
                            ui.label(egui::RichText::new(format!(
                                "Abrechnung {} für {} – {} (Frist {})",
                                d.year, d.property_name, d.days_text(), d.due_german()
                            )).color(text_col).strong());
                            ui.add_space(10.0_f32);
                            if ui.add(theme::ghost_button("Zur Abrechnung", self.dark_mode)).clicked() {
                                self.selected_property = Some(d.property_id);
                                self.year = d.year;
                                self.tab = Tab::Billing;
                                self.reload_units();
                                self.save_session();
                            }
                            if ui.add(theme::ghost_button("Später", self.dark_mode)).clicked() {
                                self.deadline_banner_dismissed = true;
                            }
                        });
                    });
            }
        }

        if !self.status.is_empty() {
            let color = match self.status_kind {
                StatusKind::Success => theme::SUCCESS,
                StatusKind::Error => theme::DANGER,
                StatusKind::Warning => egui::Color32::from_rgb(200, 100, 0),
                StatusKind::Info => theme::PRIMARY,
            };
            egui::TopBottomPanel::bottom("status_bar")
                .frame(egui::Frame::none().fill(color)
                    .inner_margin(egui::Margin::symmetric(16.0_f32, 6.0_f32)))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        let prefix = if matches!(self.status_kind, StatusKind::Warning) { "⚠  " } else { "" };
                        ui.label(egui::RichText::new(format!("{}{}", prefix, &self.status))
                            .color(egui::Color32::WHITE).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("×").clicked() { self.status.clear(); }
                        });
                    });
                });
        }

        egui::SidePanel::left("nav")
            .exact_width(220.0_f32).resizable(false)
            .frame(egui::Frame::none().fill(theme::SURFACE)
                .inner_margin(egui::Margin::symmetric(12.0_f32, 16.0_f32)))
            .show(ctx, |ui| {
                ui.add_space(4.0_f32);
                ui.label(egui::RichText::new("NAVIGATION")
                    .size(11.0_f32).color(theme::MUTED).strong());
                ui.add_space(6.0_f32);
                // 2.0: 12 Tabs + Fussbereich passen nicht immer in die Hoehe.
                // Deshalb scrollt nur die Liste; der Beenden-Knopf bleibt sichtbar.
                let reserviert = 74.0_f32;
                let hoehe = (ui.available_height() - reserviert).max(120.0_f32);
                egui::ScrollArea::vertical()
                    .max_height(hoehe)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                for t in Tab::all() {
                    let offen = if t == Tab::Deadlines {
                        self.deadlines.iter().filter(|d| !d.is_closed()).count()
                    } else { 0 };
                    let label = if offen > 0 {
                        format!("{} ({})", t.label(), offen)
                    } else {
                        t.label().to_string()
                    };
                    if theme::nav_button(ui, self.tab == t, t.icon(), &label, self.dark_mode) {
                        self.tab = t;
                        if t == Tab::Units { self.reload_units(); self.select_first_unit_if_none(); }
                        if t == Tab::Costs { self.reload_cost_types(); }
                        if t == Tab::Receipts { self.reload_cost_types(); }
                        if t == Tab::Deadlines { self.refresh_deadlines(); }
                        if t == Tab::Overview { self.refresh_overview(); }
                        if t == Tab::Billing { self.reload_cost_types(); }
                        self.save_session();
                    }
                    ui.add_space(1.0_f32);
                }
                    });
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(4.0_f32);
                    // 2.0: Klick auf die Versionszeile oeffnet „Über das Programm"
                    // (Lizenz, Quellcode, Kaffeekasse).
                    let about = ui.add(
                        egui::Label::new(egui::RichText::new(
                            format!("v{} · Über & Lizenz", crate::APP_VERSION))
                            .size(10.0_f32).color(theme::MUTED))
                        .sense(egui::Sense::click()));
                    if about.on_hover_text("Über das Programm, Lizenz und Unterstützung").clicked() {
                        self.show_about = true;
                    }
                    ui.add_space(6.0_f32);
                    let quit_btn = egui::Button::new(
                        egui::RichText::new("🚪  Beenden & Speichern")
                            .color(egui::Color32::WHITE).strong(),
                    )
                    .fill(theme::DANGER)
                    .rounding(egui::Rounding::same(8.0_f32))
                    .min_size(egui::Vec2::new(180.0_f32, 42.0_f32));
                    if ui.add(quit_btn)
                        .on_hover_text("Speichert offene Formulare und schließt die App")
                        .clicked()
                    {
                        self.save_and_quit(ui.ctx());
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(theme::BG)
                .inner_margin(egui::Margin::same(20.0_f32)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    Tab::Overview => self.ui_overview(ui),
                    Tab::Objects => self.ui_objects(ui),
                    Tab::Units => self.ui_units(ui),
                    Tab::Costs => self.ui_costs(ui),
                    Tab::Receipts => self.ui_receipts(ui),
                    Tab::Readings => self.ui_readings(ui),
                    Tab::Billing => self.ui_billing(ui),
                    Tab::Deadlines => self.ui_deadlines(ui),
                    Tab::Co2 => self.ui_co2(ui),
                    Tab::Reports => self.ui_reports(ui),
                    Tab::Settings => self.ui_settings(ui),
                    Tab::Help => self.ui_help(ui),
                });
            });

        self.render_delete_confirmation(ctx);
        self.ui_about_window(ctx);
        self.render_receipt_import(ctx);
        self.render_prepayment_dialog(ctx);
        self.render_snapshot_dialog(ctx);
        self.render_jahreswechsel_dialog(ctx);
        self.render_wp_split_dialog(ctx);

        if ctx.input(|i| i.viewport().close_requested()) {
            // Bei vorgemerktem Restore: nichts speichern
            if !crate::backup::has_pending_restore(&self.db.path) {
                self.save_pending_editors();
                self.save_session();
                let _ = crate::backup::auto_backup(&self.db.path, 10);
            }
        }
    }
}
