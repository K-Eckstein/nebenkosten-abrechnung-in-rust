use crate::models::*;
use rusqlite::{params, Connection, Result};

/// Aktuelle Schemaversion der Datenbank (steht in `PRAGMA user_version`).
///
/// REGEL FÜR ALLE KOMMENDEN VERSIONEN – damit niemand seine Daten neu
/// eingeben muss:
///   • nur ERGÄNZEN (neue Tabellen `CREATE TABLE IF NOT EXISTS`,
///     neue Spalten `ALTER TABLE … ADD COLUMN … DEFAULT …`)
///   • niemals Spalten umbenennen oder löschen, niemals Tabellen droppen
///   • bestehende Spalten behalten ihre Bedeutung
///   • `SCHEMA_VERSION` nur erhöhen, wenn ältere Versionen die Datei nicht
///     mehr lesen können (sonst warnt z. B. 1.9.2 unnötig)
/// Eine ältere Datenbank wird beim Öffnen automatisch auf diesen Stand
/// gebracht – vorhandene Daten bleiben dabei unangetastet.
///
/// Bewusst weiterhin 2 (2.0.0): 1.9.2 meldet beim Öffnen "Die Datenbank
/// stammt aus einer neueren Programmversion", sobald `user_version` höher
/// ist. Neue Tabellen werden ohnehin bei jedem Öffnen per
/// `CREATE TABLE IF NOT EXISTS` angelegt – die Nummer muss dafür nicht
/// steigen. Erst wenn ein Wechsel *nicht* rückwärts kompatibel wäre, wird
/// erhöht.
pub const SCHEMA_VERSION: i64 = 2;

pub struct Db {
    pub conn: Connection,
    pub path: String,
}

impl Db {
    pub fn open(path: &str) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        // Zwei Instanzen oder ein laufendes Backup sollen kurz warten duerfen,
        // statt mit "database is locked" abzubrechen.
        let _ = conn.busy_timeout(std::time::Duration::from_secs(5));
        let db = Db { conn, path: path.to_string() };
        db.migrate()?;
        db.seed_if_empty()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<()> {
        self.conn.execute_batch(r#"
            CREATE TABLE IF NOT EXISTS property (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL, address TEXT NOT NULL DEFAULT '',
                total_area REAL NOT NULL DEFAULT 0,
                landlord_name TEXT NOT NULL DEFAULT '',
                landlord_address TEXT NOT NULL DEFAULT '',
                landlord_phone TEXT NOT NULL DEFAULT '',
                landlord_email TEXT NOT NULL DEFAULT '',
                landlord_iban TEXT NOT NULL DEFAULT '',
                landlord_bic TEXT NOT NULL DEFAULT '',
                landlord_bank TEXT NOT NULL DEFAULT ''
            );
            CREATE TABLE IF NOT EXISTS unit (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                property_id INTEGER NOT NULL REFERENCES property(id) ON DELETE CASCADE,
                label TEXT NOT NULL, area REAL NOT NULL DEFAULT 0,
                rooms REAL NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS tenant_period (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                unit_id INTEGER NOT NULL REFERENCES unit(id) ON DELETE CASCADE,
                tenant_name TEXT NOT NULL,
                lease_start TEXT NOT NULL,
                lease_end TEXT,
                persons INTEGER NOT NULL DEFAULT 1
            );
            CREATE TABLE IF NOT EXISTS household_member (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                tenant_period_id INTEGER NOT NULL REFERENCES tenant_period(id) ON DELETE CASCADE,
                name TEXT NOT NULL, birth_date TEXT
            );
            CREATE TABLE IF NOT EXISTS cost_type (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL, betrkv_number INTEGER NOT NULL DEFAULT 0,
                allocation_key TEXT NOT NULL DEFAULT 'area',
                is_heating INTEGER NOT NULL DEFAULT 0,
                heating_share_pct INTEGER NOT NULL DEFAULT 30
            );
            CREATE TABLE IF NOT EXISTS cost_entry (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                property_id INTEGER NOT NULL REFERENCES property(id) ON DELETE CASCADE,
                cost_type_id INTEGER NOT NULL REFERENCES cost_type(id) ON DELETE CASCADE,
                year INTEGER NOT NULL, amount_cents INTEGER NOT NULL DEFAULT 0,
                UNIQUE(property_id, cost_type_id, year)
            );
            CREATE TABLE IF NOT EXISTS meter_reading (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                unit_id INTEGER NOT NULL REFERENCES unit(id) ON DELETE CASCADE,
                cost_type_id INTEGER NOT NULL REFERENCES cost_type(id) ON DELETE CASCADE,
                year INTEGER NOT NULL,
                meter_number TEXT NOT NULL DEFAULT '',
                start_value REAL NOT NULL DEFAULT 0,
                end_value REAL NOT NULL DEFAULT 0,
                UNIQUE(unit_id, cost_type_id, year)
            );
            CREATE TABLE IF NOT EXISTS meter_segment (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                unit_id INTEGER NOT NULL REFERENCES unit(id) ON DELETE CASCADE,
                cost_type_id INTEGER NOT NULL REFERENCES cost_type(id) ON DELETE CASCADE,
                year INTEGER NOT NULL,
                seq INTEGER NOT NULL DEFAULT 1,
                meter_number TEXT NOT NULL DEFAULT '',
                start_value REAL NOT NULL DEFAULT 0,
                end_value REAL NOT NULL DEFAULT 0,
                UNIQUE(unit_id, cost_type_id, year, seq)
            );
            CREATE TABLE IF NOT EXISTS prepayment (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                unit_id INTEGER NOT NULL REFERENCES unit(id) ON DELETE CASCADE,
                year INTEGER NOT NULL, amount_cents INTEGER NOT NULL DEFAULT 0,
                UNIQUE(unit_id, year)
            );
            -- 2.0: Vorauszahlung einer einzelnen Mieterperiode. Nur noetig,
            -- wenn in einem Jahr zwei Mieter in derselben Einheit wohnen und
            -- unterschiedliche Vorauszahlungen gezahlt haben. Rein additiv:
            -- 1.9.2 kennt die Tabelle nicht und ignoriert sie; fehlt eine
            -- Zeile, wird die Jahresvorauszahlung der Einheit nach Tagen
            -- aufgeteilt.
            CREATE TABLE IF NOT EXISTS tenant_prepayment (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                tenant_period_id INTEGER NOT NULL REFERENCES tenant_period(id) ON DELETE CASCADE,
                year INTEGER NOT NULL, amount_cents INTEGER NOT NULL DEFAULT 0,
                UNIQUE(tenant_period_id, year)
            );
            CREATE TABLE IF NOT EXISTS receipt (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                property_id INTEGER NOT NULL REFERENCES property(id) ON DELETE CASCADE,
                year INTEGER NOT NULL,
                cost_type_id INTEGER REFERENCES cost_type(id) ON DELETE SET NULL,
                file_name TEXT NOT NULL,
                stored_path TEXT NOT NULL,
                receipt_date TEXT NOT NULL DEFAULT '',
                amount_cents INTEGER NOT NULL DEFAULT 0,
                added_at TEXT NOT NULL DEFAULT ''
            );
            CREATE INDEX IF NOT EXISTS idx_receipt_prop_year ON receipt(property_id, year);
            CREATE TABLE IF NOT EXISTS year_closure (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                property_id INTEGER NOT NULL REFERENCES property(id) ON DELETE CASCADE,
                year INTEGER NOT NULL,
                closed_at TEXT NOT NULL DEFAULT '',
                note TEXT NOT NULL DEFAULT '',
                UNIQUE(property_id, year)
            );
            CREATE TABLE IF NOT EXISTS config (
                key TEXT PRIMARY KEY, value TEXT NOT NULL
            );
        "#)?;

        // Migrationen fuer bestehende DBs
        let _ = self.conn.execute("ALTER TABLE cost_type ADD COLUMN split_key_a TEXT DEFAULT 'area'", []);
        let _ = self.conn.execute("ALTER TABLE cost_type ADD COLUMN split_key_b TEXT DEFAULT 'consumption'", []);
        let _ = self.conn.execute("UPDATE cost_type SET split_key_a='area' WHERE split_key_a IS NULL", []);
        let _ = self.conn.execute("UPDATE cost_type SET split_key_b='consumption' WHERE split_key_b IS NULL", []);
        let _ = self.conn.execute("UPDATE cost_type SET allocation_key='custom_split' WHERE allocation_key='heating_split'", []);
        let _ = self.conn.execute("ALTER TABLE property ADD COLUMN logo_path TEXT", []);
        let _ = self.conn.execute("ALTER TABLE tenant_period ADD COLUMN tenant_address TEXT NOT NULL DEFAULT ''", []);
        let _ = self.conn.execute("ALTER TABLE tenant_period ADD COLUMN tenant_number TEXT NOT NULL DEFAULT ''", []);
        let _ = self.conn.execute("ALTER TABLE cost_type ADD COLUMN reference_area REAL NOT NULL DEFAULT 0", []);
        // 2.1: Betrag laut Rechnung je Einheit (z. B. Muell fuer jede Wohnung).
        // Rein additiv - 2.0 und 1.9.2 kennen die Spalte nicht und ignorieren sie.
        let _ = self.conn.execute("ALTER TABLE cost_type ADD COLUMN is_direct INTEGER NOT NULL DEFAULT 0", []);
        // 2.1: CO2 gilt nur fuer Brennstoff-Kostenarten. Bisher wurde das aus dem
        // Verteilerschluessel geraten (jeder Zaehler-Schluessel = Heizkosten),
        // dadurch bekamen auch Wasser und Waermepumpen-Strom einen CO2-Block.
        //
        // Der Nachtrag laeuft genau EINMAL (Merker in config): frueher lief er bei
        // jedem Start und haette ein von Hand entferntes Kennzeichen immer wieder
        // gesetzt. Nur klare Brennstoff-Namen - das alte Muster '%fernw%' traf
        // auch „Fernwasser“, solche Fehlmarkierungen aus 2.1.0 werden entfernt.
        let nachtrag_erledigt: bool = self.conn.query_row(
            "SELECT 1 FROM config WHERE key = 'co2_nachtrag' AND value = '2.1.1'", [],
            |_| Ok(true)).unwrap_or(false);
        if !nachtrag_erledigt {
            let _ = self.conn.execute(
                "UPDATE cost_type SET is_heating = 0
                   WHERE is_heating = 1
                     AND lower(name) LIKE '%wasser%'
                     AND lower(name) NOT LIKE '%heiz%'
                     AND lower(name) NOT LIKE '%wärmepumpe%' AND lower(name) NOT LIKE '%waermepumpe%'", []);
            let _ = self.conn.execute(
                "UPDATE cost_type SET is_heating = 1
                   WHERE is_heating = 0 AND allocation_key IN ('consumption','custom_split','area')
                     AND (lower(name) LIKE '%heizung%' OR lower(name) LIKE '%heizkosten%'
                          OR lower(name) LIKE '%heizöl%'  OR lower(name) LIKE '%heizoel%'
                          OR lower(name) LIKE '%heizkessel%' OR lower(name) LIKE '%heizstrom%'
                          OR lower(name) LIKE '%brennstoff%'
                          OR lower(name) LIKE '%fernwärm%' OR lower(name) LIKE '%fernwaerm%'
                          OR lower(name) LIKE '%pellet%' OR lower(name) LIKE '%hackschnitzel%')", []);
            let _ = self.conn.execute(
                "INSERT OR REPLACE INTO config (key, value) VALUES ('co2_nachtrag', '2.1.1')", []);
        }
        self.conn.execute_batch(r#"
            CREATE TABLE IF NOT EXISTS co2_data (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                property_id INTEGER NOT NULL REFERENCES property(id) ON DELETE CASCADE,
                year INTEGER NOT NULL,
                energy_kwh REAL NOT NULL DEFAULT 0,
                conversion_factor REAL NOT NULL DEFAULT 0.903,
                emission_factor REAL NOT NULL DEFAULT 0.20088,
                co2_price_eur_per_t REAL NOT NULL DEFAULT 45.0,
                building_area_m2 REAL NOT NULL DEFAULT 0,
                is_nonresidential INTEGER NOT NULL DEFAULT 0,
                is_monument INTEGER NOT NULL DEFAULT 0,
                UNIQUE(property_id, year)
            );
            -- 2.0: unveraenderliches Abbild jeder erstellten Abrechnung.
            -- Rein additiv: aeltere Programmversionen ignorieren die Tabelle,
            -- deshalb bleibt SCHEMA_VERSION bei 2 (siehe Leitprinzip L.3.2).
            CREATE TABLE IF NOT EXISTS billing_snapshot (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                property_id INTEGER NOT NULL REFERENCES property(id) ON DELETE CASCADE,
                year INTEGER NOT NULL,
                created_at TEXT NOT NULL DEFAULT '',
                kind TEXT NOT NULL DEFAULT 'all',
                unit_id INTEGER,
                format_version INTEGER NOT NULL DEFAULT 1,
                hash TEXT NOT NULL DEFAULT '',
                payload_json TEXT NOT NULL DEFAULT '{}',
                note TEXT NOT NULL DEFAULT ''
            );
            CREATE INDEX IF NOT EXISTS idx_snapshot_prop_year ON billing_snapshot(property_id, year);
            -- 2.1: Betrag laut Rechnung je Einheit (Muell o. ae.). Eine Rechnung
            -- pro Wohnung laesst sich in cost_entry (ein Betrag je Kostenart)
            -- nicht abbilden. Rein additiv: aeltere Versionen ignorieren die
            -- Tabelle und verteilen die Summe aus cost_entry nach ihrem Schluessel.
            CREATE TABLE IF NOT EXISTS unit_cost_entry (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                property_id INTEGER NOT NULL REFERENCES property(id) ON DELETE CASCADE,
                cost_type_id INTEGER NOT NULL REFERENCES cost_type(id) ON DELETE CASCADE,
                year INTEGER NOT NULL,
                unit_id INTEGER NOT NULL REFERENCES unit(id) ON DELETE CASCADE,
                amount_cents INTEGER NOT NULL DEFAULT 0,
                UNIQUE(property_id, cost_type_id, year, unit_id)
            );
            CREATE INDEX IF NOT EXISTS idx_uce_prop ON unit_cost_entry(property_id, cost_type_id, year);
            -- 2.0: "Verlauf" (Audit-Log) – nur Zahlen und Belege, nie Stammdaten.
            CREATE TABLE IF NOT EXISTS audit_log (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                at TEXT NOT NULL DEFAULT '',
                property_id INTEGER,
                entity TEXT NOT NULL DEFAULT '',
                entity_id INTEGER,
                action TEXT NOT NULL DEFAULT '',
                detail TEXT NOT NULL DEFAULT ''
            );
            CREATE INDEX IF NOT EXISTS idx_audit_prop ON audit_log(property_id, id);
        "#)?;

        // Fuer die naechsten Jahre: Schemaversion vermerken. Eine Datenbank aus
        // einer neueren Version laeuft weiter – es werden nur bekannte Felder
        // gelesen, damit niemand Daten neu eingeben muss.
        let current: i64 = self.conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap_or(0);
        if current > SCHEMA_VERSION {
            eprintln!(
                "Hinweis: Die Datenbank stammt aus einer neueren Programmversion (Schema {} statt {}).",
                current, SCHEMA_VERSION
            );
            eprintln!("Alle bekannten Daten bleiben nutzbar – bitte die neuere Version verwenden.");
        }
        if current < SCHEMA_VERSION {
            let _ = self.conn.pragma_update(None, "user_version", SCHEMA_VERSION);
        }
        Ok(())
    }

    fn seed_if_empty(&self) -> Result<()> {
        let n: i64 = self.conn.query_row("SELECT COUNT(*) FROM cost_type", [], |r| r.get(0))?;
        if n > 0 { return Ok(()); }
        let defaults: &[(&str, i32, &str, i32, &str, &str)] = &[
            ("Grundsteuer",           1,  "area",           0,  "area", "consumption"),
            ("Wasser",                2,  "consumption",    0,  "area", "consumption"),
            ("Abwasser",              3,  "area",           0,  "area", "consumption"),
            ("Heizung",               4,  "custom_split",  30,  "area", "consumption"),
            ("Warmwasser",            5,  "custom_split",  30,  "area", "consumption"),
            ("Aufzug",                6,  "units",          0,  "area", "consumption"),
            ("Strassenreinigung",     7,  "area",           0,  "area", "consumption"),
            ("Muellbeseitigung",      8,  "persons",        0,  "area", "consumption"),
            ("Gebaeudereinigung",     9,  "area",           0,  "area", "consumption"),
            ("Gartenpflege",         10,  "area",           0,  "area", "consumption"),
            ("Beleuchtung",          11,  "area",           0,  "area", "consumption"),
            ("Schornsteinreinigung", 12,  "area",           0,  "area", "consumption"),
            ("Versicherung",         13,  "area",           0,  "area", "consumption"),
            ("Hausmeister",          14,  "area",           0,  "area", "consumption"),
            ("Antenne/Breitband",    15,  "units",          0,  "area", "consumption"),
            ("Waschkueche",          16,  "persons",        0,  "area", "consumption"),
            ("Sonstige",             17,  "area",           0,  "area", "consumption"),
        ];
        for (name, nr, key, pct, a, b) in defaults {
            self.conn.execute(
                "INSERT INTO cost_type (name, betrkv_number, allocation_key, is_heating, heating_share_pct, split_key_a, split_key_b) VALUES (?1,?2,?3,?4,?5,?6,?7)",
                params![name, nr, key, if *key == "custom_split" { 1 } else { 0 }, pct, a, b],
            )?;
        }
        Ok(())
    }

    pub fn get_config(&self) -> Config {
        let mut cfg = Config::default();
        if let Ok(mut stmt) = self.conn.prepare("SELECT key, value FROM config") {
            if let Ok(rows) = stmt.query_map([], |r| Ok::<(String, String), _>((r.get(0)?, r.get(1)?))) {
                for row in rows.flatten() {
                    match row.0.as_str() {
                        "last_backup" if !row.1.is_empty() => cfg.last_backup = Some(row.1),
                        "backup_reminder_days" => cfg.backup_reminder_days = row.1.parse().unwrap_or(30),
                        "last_property_id" if !row.1.is_empty() => cfg.last_property_id = row.1.parse().ok(),
                        "last_year" if !row.1.is_empty() => cfg.last_year = row.1.parse().ok(),
                        "last_tab" if !row.1.is_empty() => cfg.last_tab = Some(row.1),
                        "support_hint_disabled" => cfg.support_hint_disabled = row.1 == "1" || row.1 == "true",
                        "support_hint_last_shown" if !row.1.is_empty() => cfg.support_hint_last_shown = Some(row.1),
                        "support_hint_seen" if !row.1.is_empty() => cfg.support_hint_seen = Some(row.1),
                        _ => {}
                    }
                }
            }
        }
        cfg
    }
    pub fn set_config(&self, cfg: &Config) -> Result<()> {
        let upsert = |k: &str, v: &str| -> Result<()> {
            self.conn.execute("INSERT OR REPLACE INTO config (key, value) VALUES (?1, ?2)",
                params![k, v])?;
            Ok(())
        };
        upsert("last_backup", cfg.last_backup.clone().unwrap_or_default().as_str())?;
        upsert("backup_reminder_days", cfg.backup_reminder_days.to_string().as_str())?;
        upsert("last_property_id", cfg.last_property_id.map(|v| v.to_string()).unwrap_or_default().as_str())?;
        upsert("last_year", cfg.last_year.map(|v| v.to_string()).unwrap_or_default().as_str())?;
        upsert("last_tab", cfg.last_tab.clone().unwrap_or_default().as_str())?;
        upsert("support_hint_disabled", if cfg.support_hint_disabled { "1" } else { "0" })?;
        upsert("support_hint_last_shown", cfg.support_hint_last_shown.clone().unwrap_or_default().as_str())?;
        upsert("support_hint_seen", cfg.support_hint_seen.clone().unwrap_or_default().as_str())?;
        Ok(())
    }

    pub fn list_properties(&self) -> Result<Vec<Property>> {
        let mut stmt = self.conn.prepare("SELECT id, name, address, total_area, landlord_name, landlord_address, landlord_phone, landlord_email, landlord_iban, landlord_bic, landlord_bank, logo_path FROM property ORDER BY name")?;
        let rows = stmt.query_map([], |r| Ok(Property {
            id: r.get(0)?, name: r.get(1)?, address: r.get(2)?, total_area: r.get(3)?,
            landlord_name: r.get(4)?, landlord_address: r.get(5)?, landlord_phone: r.get(6)?,
            landlord_email: r.get(7)?, landlord_iban: r.get(8)?, landlord_bic: r.get(9)?,
            landlord_bank: r.get(10)?,
            logo_path: r.get(11).ok(),
        }))?;
        rows.collect()
    }
    pub fn save_property(&self, p: &Property) -> Result<i64> {
        if p.id == 0 {
            self.conn.execute("INSERT INTO property (name, address, total_area, landlord_name, landlord_address, landlord_phone, landlord_email, landlord_iban, landlord_bic, landlord_bank, logo_path) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
                params![p.name, p.address, p.total_area, p.landlord_name, p.landlord_address, p.landlord_phone, p.landlord_email, p.landlord_iban, p.landlord_bic, p.landlord_bank, p.logo_path])?;
            Ok(self.conn.last_insert_rowid())
        } else {
            self.conn.execute("UPDATE property SET name=?1, address=?2, total_area=?3, landlord_name=?4, landlord_address=?5, landlord_phone=?6, landlord_email=?7, landlord_iban=?8, landlord_bic=?9, landlord_bank=?10, logo_path=?11 WHERE id=?12",
                params![p.name, p.address, p.total_area, p.landlord_name, p.landlord_address, p.landlord_phone, p.landlord_email, p.landlord_iban, p.landlord_bic, p.landlord_bank, p.logo_path, p.id])?;
            Ok(p.id)
        }
    }
    pub fn delete_property(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM property WHERE id=?1", params![id])?; Ok(())
    }

    pub fn list_units(&self, property_id: i64) -> Result<Vec<Unit>> {
        let mut stmt = self.conn.prepare("SELECT id, property_id, label, area, rooms FROM unit WHERE property_id=?1 ORDER BY label")?;
        let rows = stmt.query_map(params![property_id], |r| Ok(Unit {
            id: r.get(0)?, property_id: r.get(1)?, label: r.get(2)?, area: r.get(3)?, rooms: r.get(4)?,
        }))?;
        rows.collect()
    }
    pub fn save_unit(&self, u: &Unit) -> Result<i64> {
        if u.id == 0 {
            self.conn.execute("INSERT INTO unit (property_id, label, area, rooms) VALUES (?1,?2,?3,?4)",
                params![u.property_id, u.label, u.area, u.rooms])?;
            Ok(self.conn.last_insert_rowid())
        } else {
            self.conn.execute("UPDATE unit SET label=?1, area=?2, rooms=?3 WHERE id=?4",
                params![u.label, u.area, u.rooms, u.id])?;
            Ok(u.id)
        }
    }
    pub fn delete_unit(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM unit WHERE id=?1", params![id])?; Ok(())
    }

    pub fn list_tenant_periods(&self, unit_id: i64) -> Result<Vec<TenantPeriod>> {
        let mut stmt = self.conn.prepare("SELECT id, unit_id, tenant_name, lease_start, lease_end, persons, tenant_address, tenant_number FROM tenant_period WHERE unit_id=?1 ORDER BY lease_start")?;
        let rows = stmt.query_map(params![unit_id], |r| Ok(TenantPeriod {
            id: r.get(0)?, unit_id: r.get(1)?, tenant_name: r.get(2)?,
            lease_start: r.get(3)?, lease_end: r.get(4)?, persons: r.get(5)?,
            tenant_address: r.get(6).unwrap_or_default(),
            tenant_number: r.get(7).unwrap_or_default(),
        }))?;
        rows.collect()
    }
    pub fn save_tenant_period(&self, t: &TenantPeriod) -> Result<i64> {
        if t.id == 0 {
            self.conn.execute("INSERT INTO tenant_period (unit_id, tenant_name, lease_start, lease_end, persons, tenant_address, tenant_number) VALUES (?1,?2,?3,?4,?5,?6,?7)",
                params![t.unit_id, t.tenant_name, t.lease_start, t.lease_end, t.persons, t.tenant_address, t.tenant_number])?;
            Ok(self.conn.last_insert_rowid())
        } else {
            self.conn.execute("UPDATE tenant_period SET tenant_name=?1, lease_start=?2, lease_end=?3, persons=?4, tenant_address=?5, tenant_number=?6 WHERE id=?7",
                params![t.tenant_name, t.lease_start, t.lease_end, t.persons, t.tenant_address, t.tenant_number, t.id])?;
            Ok(t.id)
        }
    }
    pub fn delete_tenant_period(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM tenant_period WHERE id=?1", params![id])?; Ok(())
    }
    pub fn active_tenant(&self, unit_id: i64, year: i32) -> Option<TenantPeriod> {
        let ys = format!("{}-01-01", year);
        let ye = format!("{}-12-31", year);
        self.list_tenant_periods(unit_id).ok()?.into_iter().find(|t| {
            let end = t.lease_end.clone().unwrap_or_else(|| "9999-12-31".to_string());
            t.lease_start <= ye && end >= ys
        })
    }

    /// Naechste freie Mieter-Nummer im Objekt (3-stellig, fortlaufend).
    pub fn next_tenant_number(&self, property_id: i64) -> String {
        let units = self.list_units(property_id).unwrap_or_default();
        let mut max_num: i64 = 0;
        for u in units {
            if let Ok(periods) = self.list_tenant_periods(u.id) {
                for t in periods {
                    let digits: String = t.tenant_number.chars().filter(|c| c.is_ascii_digit()).collect();
                    if let Ok(v) = digits.parse::<i64>() {
                        if v > max_num { max_num = v; }
                    }
                }
            }
        }
        format!("{:03}", max_num + 1)
    }

    pub fn list_household(&self, period_id: i64) -> Result<Vec<HouseholdMember>> {
        let mut stmt = self.conn.prepare("SELECT id, tenant_period_id, name, birth_date FROM household_member WHERE tenant_period_id=?1 ORDER BY name")?;
        let rows = stmt.query_map(params![period_id], |r| Ok(HouseholdMember {
            id: r.get(0)?, tenant_period_id: r.get(1)?, name: r.get(2)?, birth_date: r.get(3)?,
        }))?;
        rows.collect()
    }
    pub fn save_household(&self, m: &HouseholdMember) -> Result<i64> {
        if m.id == 0 {
            self.conn.execute("INSERT INTO household_member (tenant_period_id, name, birth_date) VALUES (?1,?2,?3)",
                params![m.tenant_period_id, m.name, m.birth_date])?;
            Ok(self.conn.last_insert_rowid())
        } else {
            self.conn.execute("UPDATE household_member SET name=?1, birth_date=?2 WHERE id=?3",
                params![m.name, m.birth_date, m.id])?;
            Ok(m.id)
        }
    }
    pub fn delete_household(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM household_member WHERE id=?1", params![id])?; Ok(())
    }

    pub fn list_cost_types(&self) -> Result<Vec<CostType>> {
        let mut stmt = self.conn.prepare("SELECT id, name, betrkv_number, allocation_key, heating_share_pct, split_key_a, split_key_b, reference_area, is_heating, is_direct FROM cost_type ORDER BY betrkv_number, name")?;
        let rows = stmt.query_map([], |r| {
            let key_str: String = r.get(3)?;
            let a_str: String = r.get(5).unwrap_or_else(|_| "area".to_string());
            let b_str: String = r.get(6).unwrap_or_else(|_| "consumption".to_string());
            Ok(CostType {
                id: r.get(0)?,
                name: r.get(1)?,
                betrkv_number: r.get(2)?,
                allocation_key: AllocationKey::from_str(&key_str),
                share_pct: r.get(4).unwrap_or(30),
                split_key_a: AllocationKey::from_str(&a_str),
                split_key_b: AllocationKey::from_str(&b_str),
                reference_area: r.get(7).unwrap_or(0.0),
                is_heating: r.get::<_, i64>(8).unwrap_or(0) != 0,
                direct_invoice: r.get::<_, i64>(9).unwrap_or(0) != 0,
            })
        })?;
        rows.collect()
    }
    pub fn save_cost_type(&self, c: &CostType) -> Result<i64> {
        let is_split = c.allocation_key == AllocationKey::CustomSplit;
        let pct = if is_split { c.share_pct.clamp(0, 99) } else { 30 };
        let ref_area = if c.allocation_key == AllocationKey::AreaShare {
            c.reference_area.max(0.0)
        } else { 0.0 };
        let is_heating = if c.is_heating { 1 } else { 0 };
        let is_direct = if c.direct_invoice { 1 } else { 0 };
        if c.id == 0 {
            self.conn.execute(
                "INSERT INTO cost_type (name, betrkv_number, allocation_key, is_heating, heating_share_pct, split_key_a, split_key_b, reference_area, is_direct) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                params![c.name, c.betrkv_number, c.allocation_key.as_str(), is_heating,
                        pct, c.split_key_a.as_str(), c.split_key_b.as_str(), ref_area, is_direct])?;
            Ok(self.conn.last_insert_rowid())
        } else {
            self.conn.execute(
                "UPDATE cost_type SET name=?1, betrkv_number=?2, allocation_key=?3, is_heating=?4, heating_share_pct=?5, split_key_a=?6, split_key_b=?7, reference_area=?8, is_direct=?9 WHERE id=?10",
                params![c.name, c.betrkv_number, c.allocation_key.as_str(), is_heating,
                        pct, c.split_key_a.as_str(), c.split_key_b.as_str(), ref_area, is_direct, c.id])?;
            Ok(c.id)
        }
    }
    pub fn delete_cost_type(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM cost_type WHERE id=?1", params![id])?; Ok(())
    }

    pub fn cost_entry(&self, property_id: i64, cost_type_id: i64, year: i32) -> i64 {
        self.conn.query_row(
            "SELECT amount_cents FROM cost_entry WHERE property_id=?1 AND cost_type_id=?2 AND year=?3",
            params![property_id, cost_type_id, year], |r| r.get(0)
        ).unwrap_or(0)
    }
    pub fn set_cost_entry(&self, property_id: i64, cost_type_id: i64, year: i32, cents: i64) -> Result<()> {
        let old = self.cost_entry(property_id, cost_type_id, year);
        let name: String = self.conn.query_row(
            "SELECT name FROM cost_type WHERE id=?1", params![cost_type_id], |r| r.get(0)
        ).unwrap_or_default();
        self.conn.execute(
            "INSERT INTO cost_entry (property_id, cost_type_id, year, amount_cents) VALUES (?1,?2,?3,?4)
             ON CONFLICT(property_id, cost_type_id, year) DO UPDATE SET amount_cents=excluded.amount_cents",
            params![property_id, cost_type_id, year, cents])?;
        if old != cents {
            let detail = if old == 0 {
                format!("{} {}: {}", name, year, euro(cents))
            } else {
                format!("{} {}: {} → {}", name, year, euro(old), euro(cents))
            };
            self.audit(Some(property_id), "cost_entry", Some(cost_type_id), "update", &detail);
        }
        Ok(())
    }

    // ============================================================
    // 2.1 - Betrag laut Rechnung je Einheit (Muell o. ae.)
    // ============================================================

    /// Betrag einer Einheit fuer eine Kostenart mit "laut Rechnung".
    pub fn unit_cost_entry(&self, property_id: i64, cost_type_id: i64, year: i32, unit_id: i64) -> i64 {
        self.conn.query_row(
            "SELECT amount_cents FROM unit_cost_entry
              WHERE property_id=?1 AND cost_type_id=?2 AND year=?3 AND unit_id=?4",
            params![property_id, cost_type_id, year, unit_id], |r| r.get(0)
        ).unwrap_or(0)
    }

    /// Alle Einzelbetraege einer Kostenart im Jahr: (unit_id, cents).
    pub fn list_unit_costs(&self, property_id: i64, cost_type_id: i64, year: i32) -> Vec<(i64, i64)> {
        let mut stmt = match self.conn.prepare(
            "SELECT unit_id, amount_cents FROM unit_cost_entry
              WHERE property_id=?1 AND cost_type_id=?2 AND year=?3 ORDER BY unit_id") {
            Ok(s) => s, Err(_) => return vec![],
        };
        stmt.query_map(params![property_id, cost_type_id, year], |r| Ok((r.get(0)?, r.get(1)?)))
            .map(|it| it.filter_map(|r| r.ok()).collect()).unwrap_or_default()
    }

    /// Summe der Einzelbetraege einer Kostenart.
    pub fn unit_cost_sum(&self, property_id: i64, cost_type_id: i64, year: i32) -> i64 {
        self.conn.query_row(
            "SELECT COALESCE(SUM(amount_cents),0) FROM unit_cost_entry
              WHERE property_id=?1 AND cost_type_id=?2 AND year=?3",
            params![property_id, cost_type_id, year], |r| r.get(0)
        ).unwrap_or(0)
    }

    /// Einzelbetrag setzen und den Gesamtbetrag der Kostenart nachziehen.
    ///
    /// Der Gesamtbetrag bleibt die Summe der Einzelbetraege - so stimmen
    /// Objektkosten, Liquiditaet und - falls jemand die Datenbank mit einer
    /// aelteren Version oeffnet - wenigstens die Summen.
    pub fn set_unit_cost_entry(&self, property_id: i64, cost_type_id: i64,
                               year: i32, unit_id: i64, cents: i64) -> Result<()> {
        let old = self.unit_cost_entry(property_id, cost_type_id, year, unit_id);
        self.conn.execute(
            "INSERT INTO unit_cost_entry (property_id, cost_type_id, year, unit_id, amount_cents)
             VALUES (?1,?2,?3,?4,?5)
             ON CONFLICT(property_id, cost_type_id, year, unit_id)
             DO UPDATE SET amount_cents=excluded.amount_cents",
            params![property_id, cost_type_id, year, unit_id, cents])?;
        if old != cents {
            let ct: String = self.conn.query_row(
                "SELECT name FROM cost_type WHERE id=?1", params![cost_type_id], |r| r.get(0)
            ).unwrap_or_default();
            let unit: String = self.conn.query_row(
                "SELECT label FROM unit WHERE id=?1", params![unit_id], |r| r.get(0)
            ).unwrap_or_default();
            self.audit(Some(property_id), "unit_cost_entry", Some(cost_type_id), "update",
                &format!("{} {} laut Rechnung, {}: {} → {}",
                         ct, year, unit, euro(old), euro(cents)));
        }
        let sum = self.unit_cost_sum(property_id, cost_type_id, year);
        self.set_cost_entry(property_id, cost_type_id, year, sum)?;
        Ok(())
    }

    /// Zieht den Gesamtbetrag einer Kostenart auf die Summe der Einzelbetraege
    /// nach (z. B. nach dem Loeschen einer Einheit).
    pub fn sync_unit_cost_total(&self, property_id: i64, cost_type_id: i64, year: i32) -> i64 {
        let sum = self.unit_cost_sum(property_id, cost_type_id, year);
        let _ = self.set_cost_entry(property_id, cost_type_id, year, sum);
        sum
    }
    pub fn copy_year_costs(&self, property_id: i64, from_year: i32, to_year: i32) -> Result<usize> {
        let mut stmt = self.conn.prepare("SELECT cost_type_id, amount_cents FROM cost_entry WHERE property_id=?1 AND year=?2")?;
        let rows: Vec<(i64, i64)> = stmt.query_map(params![property_id, from_year], |r| Ok((r.get(0)?, r.get(1)?)))?
            .filter_map(|r| r.ok()).collect();
        drop(stmt);
        let n = rows.len();
        for (ct, amt) in &rows {
            // Direkt schreiben, damit die Jahresuebernahme EINEN Verlaufs-Eintrag
            // erzeugt statt einer Zeile pro Kostenart.
            self.conn.execute(
                "INSERT INTO cost_entry (property_id, cost_type_id, year, amount_cents) VALUES (?1,?2,?3,?4)
                 ON CONFLICT(property_id, cost_type_id, year) DO UPDATE SET amount_cents=excluded.amount_cents",
                params![property_id, ct, to_year, amt])?;
        }
        if n > 0 {
            self.audit(Some(property_id), "cost_entry", None, "copy_year",
                &format!("Kosten {} → {}: {} Beträge übernommen", from_year, to_year, n));
        }
        // 2.1: Einzelbetraege ("laut Rechnung") mitkopieren - sonst passt der
        // Gesamtbetrag nicht mehr zu den Einheiten.
        let direct_ids: Vec<i64> = match self.conn.prepare("SELECT id FROM cost_type WHERE is_direct = 1") {
            Ok(mut s) => s.query_map([], |r| r.get(0))
                .map(|it| it.filter_map(|r| r.ok()).collect()).unwrap_or_default(),
            Err(_) => Vec::new(),
        };
        for ct in direct_ids {
            for (uid, amt) in self.list_unit_costs(property_id, ct, from_year) {
                let _ = self.conn.execute(
                    "INSERT INTO unit_cost_entry (property_id, cost_type_id, year, unit_id, amount_cents)
                     VALUES (?1,?2,?3,?4,?5)
                     ON CONFLICT(property_id, cost_type_id, year, unit_id)
                     DO UPDATE SET amount_cents=excluded.amount_cents",
                    params![property_id, ct, to_year, uid, amt]);
            }
        }
        Ok(n)
    }

    pub fn meter_reading(&self, unit_id: i64, cost_type_id: i64, year: i32) -> Option<MeterReading> {
        self.conn.query_row(
            "SELECT id, unit_id, cost_type_id, year, meter_number, start_value, end_value FROM meter_reading WHERE unit_id=?1 AND cost_type_id=?2 AND year=?3",
            params![unit_id, cost_type_id, year],
            |r| Ok(MeterReading { id: r.get(0)?, unit_id: r.get(1)?, cost_type_id: r.get(2)?,
                year: r.get(3)?, meter_number: r.get(4)?, start_value: r.get(5)?, end_value: r.get(6)? })
        ).ok()
    }
    pub fn set_meter_reading(&self, m: &MeterReading) -> Result<()> {
        let old = self.meter_reading(m.unit_id, m.cost_type_id, m.year);
        self.conn.execute(
            "INSERT INTO meter_reading (unit_id, cost_type_id, year, meter_number, start_value, end_value) VALUES (?1,?2,?3,?4,?5,?6)
             ON CONFLICT(unit_id, cost_type_id, year) DO UPDATE SET
                meter_number=excluded.meter_number, start_value=excluded.start_value, end_value=excluded.end_value",
            params![m.unit_id, m.cost_type_id, m.year, m.meter_number, m.start_value, m.end_value])?;
        // Nur echte Zaehlerstands-Aenderungen protokollieren (das UI schreibt
        // beim Tippen mehrfach – `audit` fasst Aenderungen innerhalb von
        // 15 Minuten zu einer Zeile zusammen).
        let changed = match &old {
            Some(o) => (o.end_value - m.end_value).abs() > f64::EPSILON
                       || (o.start_value - m.start_value).abs() > f64::EPSILON
                       || o.meter_number != m.meter_number,
            None => m.end_value != 0.0 || m.start_value != 0.0,
        };
        if changed {
            let name: String = self.conn.query_row(
                "SELECT name FROM cost_type WHERE id=?1", params![m.cost_type_id], |r| r.get(0)
            ).unwrap_or_default();
            let label: String = self.conn.query_row(
                "SELECT label FROM unit WHERE id=?1", params![m.unit_id], |r| r.get(0)
            ).unwrap_or_default();
            let detail = match &old {
                Some(o) if (o.end_value - m.end_value).abs() > f64::EPSILON => format!(
                    "Zähler {} · {} {}: {:.3} → {:.3}",
                    label, name, m.year, o.end_value, m.end_value),
                _ => format!(
                    "Zähler {} · {} {}: {:.3} → {:.3}",
                    label, name, m.year, m.start_value, m.end_value),
            };
            self.audit(self.unit_property(m.unit_id), "meter_reading", Some(m.cost_type_id),
                "update", &detail);
        }
        Ok(())
    }
    pub fn rollover_meter_readings(&self, property_id: i64, from_year: i32, to_year: i32) -> Result<usize> {
        let units = self.list_units(property_id)?;
        let mut n = 0;
        for u in units {
            let mut stmt = self.conn.prepare("SELECT cost_type_id, meter_number, end_value FROM meter_reading WHERE unit_id=?1 AND year=?2")?;
            let rows: Vec<(i64, String, f64)> = stmt.query_map(params![u.id, from_year], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .filter_map(|r| r.ok()).collect();
            drop(stmt);
            for (ct, mn, end) in rows {
                // Wurde im Vorjahr ein Zaehler gewechselt, ist der LETZTE Zaehler
                // massgeblich: sein Endstand wird zum Anfangsstand des neuen Jahres.
                let segs = self.meter_segments(u.id, ct, from_year);
                let (mn_new, end_new) = match segs.iter().max_by_key(|s| s.seq) {
                    Some(s) => (s.meter_number.clone(), s.end_value),
                    None => (mn, end),
                };
                let m = MeterReading { id: 0, unit_id: u.id, cost_type_id: ct, year: to_year,
                    meter_number: mn_new, start_value: end_new, end_value: end_new };
                self.set_meter_reading(&m)?;
                // Zusatzzaehler gehoeren immer zu genau einem Jahr.
                self.clear_meter_segments(u.id, ct, to_year)?;
                n += 1;
            }
        }
        Ok(n)
    }

    // ---------- Zaehlerwechsel: zusaetzliche Zaehler im selben Jahr ----------

    /// Alle Zusatzzaehler einer Einheit/Kostenart/Periode (sortiert).
    pub fn meter_segments(&self, unit_id: i64, cost_type_id: i64, year: i32) -> Vec<MeterSegment> {
        let mut stmt = match self.conn.prepare(
            "SELECT id, unit_id, cost_type_id, year, seq, meter_number, start_value, end_value \
             FROM meter_segment WHERE unit_id=?1 AND cost_type_id=?2 AND year=?3 ORDER BY seq"
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt.query_map(params![unit_id, cost_type_id, year], |r| Ok(MeterSegment {
            id: r.get(0)?, unit_id: r.get(1)?, cost_type_id: r.get(2)?, year: r.get(3)?,
            seq: r.get(4)?, meter_number: r.get(5)?, start_value: r.get(6)?, end_value: r.get(7)?,
        }));
        match rows {
            Ok(it) => it.filter_map(|r| r.ok()).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn set_meter_segment(&self, s: &MeterSegment) -> Result<()> {
        self.conn.execute(
            "INSERT INTO meter_segment (unit_id, cost_type_id, year, seq, meter_number, start_value, end_value)
             VALUES (?1,?2,?3,?4,?5,?6,?7)
             ON CONFLICT(unit_id, cost_type_id, year, seq) DO UPDATE SET
                meter_number=excluded.meter_number, start_value=excluded.start_value, end_value=excluded.end_value",
            params![s.unit_id, s.cost_type_id, s.year, s.seq, s.meter_number, s.start_value, s.end_value])?;
        Ok(())
    }

    pub fn delete_meter_segment(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM meter_segment WHERE id=?1", params![id])?;
        Ok(())
    }

    pub fn clear_meter_segments(&self, unit_id: i64, cost_type_id: i64, year: i32) -> Result<()> {
        self.conn.execute(
            "DELETE FROM meter_segment WHERE unit_id=?1 AND cost_type_id=?2 AND year=?3",
            params![unit_id, cost_type_id, year])?;
        Ok(())
    }

    /// Gesamtverbrauch einer Einheit: Hauptzaehler + alle Zusatzzaehler
    /// (Zaehlerwechsel innerhalb des Jahres).
    pub fn total_consumption(&self, unit_id: i64, cost_type_id: i64, year: i32) -> f64 {
        let base = self.meter_reading(unit_id, cost_type_id, year)
            .map(|m| m.consumption()).unwrap_or(0.0);
        let extra: f64 = self.meter_segments(unit_id, cost_type_id, year)
            .iter().map(|s| s.consumption()).sum();
        base + extra
    }

    pub fn prepayment(&self, unit_id: i64, year: i32) -> i64 {
        self.conn.query_row(
            "SELECT amount_cents FROM prepayment WHERE unit_id=?1 AND year=?2",
            params![unit_id, year], |r| r.get(0)
        ).unwrap_or(0)
    }
    pub fn set_prepayment(&self, unit_id: i64, year: i32, cents: i64) -> Result<()> {
        let old = self.prepayment(unit_id, year);
        self.conn.execute(
            "INSERT INTO prepayment (unit_id, year, amount_cents) VALUES (?1,?2,?3)
             ON CONFLICT(unit_id, year) DO UPDATE SET amount_cents=excluded.amount_cents",
            params![unit_id, year, cents])?;
        if old != cents {
            let label: String = self.conn.query_row(
                "SELECT label FROM unit WHERE id=?1", params![unit_id], |r| r.get(0)
            ).unwrap_or_else(|_| format!("Einheit {}", unit_id));
            let detail = if old == 0 {
                format!("Vorauszahlung {} · {}: {}", label, year, euro(cents))
            } else {
                format!("Vorauszahlung {} · {}: {} → {}", label, year, euro(old), euro(cents))
            };
            self.audit(self.unit_property(unit_id), "prepayment", Some(unit_id), "update", &detail);
        }
        Ok(())
    }

    /// Alle Mieterperioden einer Einheit, die das Abrechnungsjahr beruehren,
    /// sortiert nach Mietbeginn. Grundlage der Teilabrechnung bei Mieterwechsel.
    pub fn tenant_periods_in_year(&self, unit_id: i64, year: i32) -> Vec<TenantPeriod> {
        let ys = format!("{}-01-01", year);
        let ye = format!("{}-12-31", year);
        let mut v: Vec<TenantPeriod> = self.list_tenant_periods(unit_id).unwrap_or_default()
            .into_iter()
            .filter(|t| {
                let end = t.lease_end.clone().unwrap_or_else(|| "9999-12-31".to_string());
                t.lease_start <= ye && end >= ys
            })
            .collect();
        v.sort_by(|a, b| a.lease_start.cmp(&b.lease_start).then(a.id.cmp(&b.id)));
        v
    }

    /// Vorauszahlung einer einzelnen Mieterperiode – `None`, wenn fuer diese
    /// Periode keine eigene Zeile erfasst wurde (dann gilt der Tagesanteil der
    /// Jahresvorauszahlung der Einheit).
    pub fn period_prepayment(&self, period_id: i64, year: i32) -> Option<i64> {
        self.conn.query_row(
            "SELECT amount_cents FROM tenant_prepayment WHERE tenant_period_id=?1 AND year=?2",
            params![period_id, year], |r| r.get(0)
        ).ok()
    }

    /// Setzt die Vorauszahlung einer Mieterperiode. 0 loescht die Zeile wieder,
    /// damit die Aufteilung nach Tagen greift.
    pub fn set_period_prepayment(&self, tenant_period_id: i64, year: i32, cents: i64) -> Result<()> {
        let old = self.period_prepayment(tenant_period_id, year);
        if cents == 0 {
            self.conn.execute(
                "DELETE FROM tenant_prepayment WHERE tenant_period_id=?1 AND year=?2",
                params![tenant_period_id, year])?;
        } else {
            self.conn.execute(
                "INSERT INTO tenant_prepayment (tenant_period_id, year, amount_cents) VALUES (?1,?2,?3)
                 ON CONFLICT(tenant_period_id, year) DO UPDATE SET amount_cents=excluded.amount_cents",
                params![tenant_period_id, year, cents])?;
        }
        if old != Some(cents) {
            let info: Option<(i64, String, String)> = self.conn.query_row(
                "SELECT unit_id, tenant_name, lease_start FROM tenant_period WHERE id=?1",
                params![tenant_period_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).ok();
            if let Some((unit_id, name, start)) = info {
                let detail = format!("Vorauszahlung {} · {} (ab {}): {}",
                    name, year, crate::models::iso_to_german(&start), euro(cents));
                self.audit(self.unit_property(unit_id), "prepayment", Some(unit_id), "update", &detail);
            }
        }
        Ok(())
    }

    /// Wirksame Vorauszahlung je Mieterperiode im Jahr:
    /// `(Periode, Betrag, eigene Zeile vorhanden)`.
    ///
    /// Wohnen zwei Mieter in einem Jahr in derselben Einheit, wird die
    /// Jahresvorauszahlung der Einheit nach Belegungstagen aufgeteilt – sofern
    /// nicht fuer die Periode ein eigener Betrag erfasst wurde.
    pub fn effective_period_prepayments(&self, unit_id: i64, year: i32) -> Vec<(TenantPeriod, i64, bool)> {
        let periods = self.tenant_periods_in_year(unit_id, year);
        let fracs = crate::models::period_fractions(&periods, year);
        let unit_pre = self.prepayment(unit_id, year);
        periods.into_iter().zip(fracs).map(|(p, f)| {
            match self.period_prepayment(p.id, year) {
                Some(v) => (p, v, true),
                None => (p, (unit_pre as f64 * f).round() as i64, false),
            }
        }).collect()
    }

    /// Summe der Vorauszahlungen einer Einheit im Jahr (eigene Zeilen bzw.
    /// Jahresbetrag – je nachdem, was erfasst ist).
    pub fn unit_prepayment_total(&self, unit_id: i64, year: i32) -> i64 {
        let rows = self.effective_period_prepayments(unit_id, year);
        if rows.is_empty() {
            self.prepayment(unit_id, year)
        } else {
            rows.iter().map(|(_, c, _)| *c).sum()
        }
    }

    /// Uebernimmt Vorauszahlungen ins naechste Jahr – mit intelligentem Vorschlag:
    /// - Wenn fuer das Vorjahr Kosten vorhanden sind, wird der auf 12 Monate
    ///   hochgerechnete Kostenanteil als neue Jahresvorauszahlung vorgeschlagen.
    /// - Sonst wird die bisherige Vorauszahlung 1:1 uebernommen.
    pub fn copy_prepayments_with_suggestion(&self, property_id: i64, from_year: i32, to_year: i32) -> Result<usize> {
        let units = self.list_units(property_id)?;
        let cost_types = self.list_cost_types()?;
        let mut n = 0;

        for u in units {
            let t = self.active_tenant(u.id, from_year);
            let months = t.as_ref().map(|x| crate::calc::months_occupied(x, from_year)).unwrap_or(0);
            let tenant = t.as_ref().map(|x| x.persons as f64).unwrap_or(1.0);

            // Kostenanteil schaetzen
            let mut total_share_cents: i64 = 0;
            for ct in &cost_types {
                let total = self.cost_entry(property_id, ct.id, from_year);
                if total == 0 { continue; }
                // Grobe Naeherung: bei Flaechenschluessel Flaeche nutzen
                let weight = match ct.allocation_key {
                    crate::models::AllocationKey::Area => u.area,
                    crate::models::AllocationKey::Persons => tenant,
                    crate::models::AllocationKey::Units => 1.0,
                    _ => 0.0,
                };
                if weight == 0.0 { continue; }
                total_share_cents += total / 10; // grobe Naeherung
            }

            let new_yearly = if total_share_cents > 0 && months > 0 {
                // Hochrechnung auf 12 Monate
                let full_year = (total_share_cents as f64 * 12.0 / months as f64).round() as i64;
                full_year
            } else {
                self.prepayment(u.id, from_year)
            };

            if new_yearly > 0 {
                self.set_prepayment(u.id, to_year, new_yearly)?;
                n += 1;
            }
        }

        Ok(n)
    }

    pub fn copy_prepayments(&self, property_id: i64, from_year: i32, to_year: i32) -> Result<usize> {
        let units = self.list_units(property_id)?;
        let mut n = 0;
        for u in units {
            let amt = self.prepayment(u.id, from_year);
            if amt > 0 { self.set_prepayment(u.id, to_year, amt)?; n += 1; }
        }
        Ok(n)
    }

    /// Welche Jahre haben ueberhaupt Daten (Kosten, Vorauszahlungen,
    /// Zaehlerstaende)? Grundlage fuer die automatischen Abrechnungsfristen.
    pub fn years_with_activity(&self, property_id: i64) -> Vec<i32> {
        let sql = "SELECT DISTINCT year FROM cost_entry WHERE property_id = ?1 AND amount_cents <> 0
                   UNION SELECT DISTINCT p.year FROM prepayment p
                         JOIN unit u ON u.id = p.unit_id
                        WHERE u.property_id = ?1 AND p.amount_cents <> 0
                   UNION SELECT DISTINCT m.year FROM meter_reading m
                         JOIN unit u ON u.id = m.unit_id
                        WHERE u.property_id = ?1
                   ORDER BY 1";
        let mut stmt = match self.conn.prepare(sql) { Ok(s) => s, Err(_) => return vec![] };
        stmt.query_map(params![property_id], |r| r.get(0))
            .map(|it| it.filter_map(|r| r.ok()).collect())
            .unwrap_or_default()
    }

    /// Alle "Abrechnung abgeschlossen"-Vermerke eines Objekts.
    pub fn list_year_closures(&self, property_id: i64) -> Vec<YearClosure> {
        let mut stmt = match self.conn.prepare(
            "SELECT id, property_id, year, closed_at, note FROM year_closure
             WHERE property_id = ?1 ORDER BY year DESC") {
            Ok(s) => s, Err(_) => return vec![],
        };
        stmt.query_map(params![property_id], |r| Ok(YearClosure {
            id: r.get(0)?, property_id: r.get(1)?, year: r.get(2)?,
            closed_at: r.get(3)?, note: r.get(4)?,
        })).map(|it| it.filter_map(|r| r.ok()).collect()).unwrap_or_default()
    }

    pub fn year_closure(&self, property_id: i64, year: i32) -> Option<YearClosure> {
        self.conn.query_row(
            "SELECT id, property_id, year, closed_at, note FROM year_closure
             WHERE property_id = ?1 AND year = ?2",
            params![property_id, year],
            |r| Ok(YearClosure { id: r.get(0)?, property_id: r.get(1)?, year: r.get(2)?,
                                closed_at: r.get(3)?, note: r.get(4)? }),
        ).ok()
    }

    /// Vermerkt eine Abrechnung als abgeschlossen (Zeitstempel = jetzt).
    pub fn set_year_closed(&self, property_id: i64, year: i32, note: &str) -> Result<()> {
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
        self.conn.execute(
            "INSERT INTO year_closure (property_id, year, closed_at, note) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(property_id, year) DO UPDATE SET closed_at = excluded.closed_at, note = excluded.note",
            params![property_id, year, now, note],
        )?;
        let detail = if note.is_empty() { format!("Abrechnung {} abgeschlossen", year) }
                     else { format!("Abrechnung {} abgeschlossen ({})", year, note) };
        self.audit(Some(property_id), "year_closure", Some(year as i64), "close_year", &detail);
        Ok(())
    }

    pub fn reopen_year(&self, property_id: i64, year: i32) -> Result<()> {
        self.conn.execute(
            "DELETE FROM year_closure WHERE property_id = ?1 AND year = ?2",
            params![property_id, year])?;
        self.audit(Some(property_id), "year_closure", Some(year as i64), "reopen_year",
            &format!("Abrechnung {} wieder geöffnet", year));
        Ok(())
    }

    /// Belege eines Objekts in einem Jahr. Zugeordnete zuerst.
    pub fn list_receipts(&self, property_id: i64, year: i32) -> Result<Vec<Receipt>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, property_id, year, cost_type_id, file_name, stored_path, receipt_date, amount_cents, added_at
             FROM receipt WHERE property_id = ?1 AND year = ?2
             ORDER BY (cost_type_id IS NULL), cost_type_id, receipt_date, file_name"
        )?;
        let rows = stmt.query_map(params![property_id, year], |r| Ok(Receipt {
            id: r.get(0)?,
            property_id: r.get(1)?,
            year: r.get(2)?,
            cost_type_id: r.get(3).ok(),
            file_name: r.get(4)?,
            stored_path: r.get(5)?,
            receipt_date: r.get(6)?,
            amount_cents: r.get(7)?,
            added_at: r.get(8)?,
        }))?;
        rows.collect()
    }

    pub fn save_receipt(&self, r: &Receipt) -> Result<i64> {
        if r.id == 0 {
            self.conn.execute(
                "INSERT INTO receipt (property_id, year, cost_type_id, file_name, stored_path, receipt_date, amount_cents, added_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                params![r.property_id, r.year, r.cost_type_id, r.file_name, r.stored_path,
                        r.receipt_date, r.amount_cents, r.added_at],
            )?;
            Ok(self.conn.last_insert_rowid())
        } else {
            self.conn.execute(
                "UPDATE receipt SET cost_type_id = ?1, file_name = ?2, stored_path = ?3,
                        receipt_date = ?4, amount_cents = ?5 WHERE id = ?6",
                params![r.cost_type_id, r.file_name, r.stored_path, r.receipt_date,
                        r.amount_cents, r.id],
            )?;
            Ok(r.id)
        }
    }

    pub fn delete_receipt(&self, id: i64) -> Result<()> {
        let info: Option<(i64, String, String)> = self.conn.query_row(
            "SELECT property_id, file_name, receipt_date FROM receipt WHERE id=?1",
            params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).ok();
        self.conn.execute("DELETE FROM receipt WHERE id = ?1", params![id])?;
        if let Some((pid, name, date)) = info {
            let detail = if date.is_empty() { format!("Beleg „{}“ gelöscht", name) }
                         else { format!("Beleg „{}“ ({}) gelöscht", name, iso_to_german(&date)) };
            self.audit(Some(pid), "receipt", Some(id), "delete", &detail);
        }
        Ok(())
    }

    pub fn collect_year_data(&self, property_id: i64, year: i32) -> Option<YearArchiveData> {
        let prop = self.list_properties().ok()?.into_iter().find(|p| p.id == property_id)?;
        let units = self.list_units(property_id).unwrap_or_default();
        let mut tenants = Vec::new();
        let mut households = Vec::new();
        let mut meter_readings = Vec::new();
        let mut meter_segments = Vec::new();
        let mut prepayments = Vec::new();

        let cost_types = self.list_cost_types().unwrap_or_default();

        for u in &units {
            let periods = self.list_tenant_periods(u.id).unwrap_or_default();
            for p in &periods {
                tenants.push(p.clone());
                let hh = self.list_household(p.id).unwrap_or_default();
                households.extend(hh);
            }
            // Bei Mieterwechsel im Jahr die Summe der Perioden-Betraege
            // archivieren, damit daten.json zur Abrechnung passt.
            let pp = self.unit_prepayment_total(u.id, year);
            prepayments.push(PrepaymentData {
                unit_id: u.id,
                unit_label: u.label.clone(),
                amount_cents: pp,
            });

            for ct in &cost_types {
                if let Some(m) = self.meter_reading(u.id, ct.id, year) {
                    meter_readings.push(m);
                }
                meter_segments.extend(self.meter_segments(u.id, ct.id, year));
            }
        }

        let mut cost_entries = Vec::new();
        for ct in &cost_types {
            let amt = self.cost_entry(property_id, ct.id, year);
            if amt != 0 {
                cost_entries.push(CostEntryData {
                    cost_type_id: ct.id,
                    cost_type_name: ct.name.clone(),
                    amount_cents: amt,
                });
            }
        }

        let mut receipts = Vec::new();
        for r in self.list_receipts(property_id, year).unwrap_or_default() {
            let cost_type = r.cost_type_id
                .and_then(|cid| cost_types.iter().find(|c| c.id == cid).map(|c| c.name.clone()))
                .unwrap_or_else(|| "Ohne Zuordnung".to_string());
            receipts.push(ReceiptData {
                file_name: r.file_name,
                cost_type,
                receipt_date: r.receipt_date,
                amount_cents: r.amount_cents,
                added_at: r.added_at,
                stored_path: r.stored_path,
            });
        }

        Some(YearArchiveData {
            year,
            exported_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            property: prop,
            units,
            tenants,
            households,
            cost_types,
            cost_entries,
            meter_readings,
            meter_segments,
            prepayments,
            receipts,
        })
    }

    pub fn get_co2_data(&self, property_id: i64, year: i32) -> Option<Co2Data> {
        self.conn.query_row(
            "SELECT id, property_id, year, energy_kwh, conversion_factor, emission_factor,
                    co2_price_eur_per_t, building_area_m2, is_nonresidential, is_monument
             FROM co2_data WHERE property_id=?1 AND year=?2",
            params![property_id, year],
            |r| Ok(Co2Data {
                id: r.get(0)?,
                property_id: r.get(1)?,
                year: r.get(2)?,
                energy_kwh: r.get(3)?,
                conversion_factor: r.get(4)?,
                emission_factor: r.get(5)?,
                co2_price_eur_per_t: r.get(6)?,
                building_area_m2: r.get(7)?,
                is_nonresidential: r.get::<_, i32>(8)? != 0,
                is_monument: r.get::<_, i32>(9)? != 0,
            }),
        ).ok()
    }

    pub fn save_co2_data(&self, d: &Co2Data) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO co2_data (property_id, year, energy_kwh, conversion_factor, emission_factor,
                                   co2_price_eur_per_t, building_area_m2, is_nonresidential, is_monument)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)
             ON CONFLICT(property_id, year) DO UPDATE SET
                energy_kwh=excluded.energy_kwh,
                conversion_factor=excluded.conversion_factor,
                emission_factor=excluded.emission_factor,
                co2_price_eur_per_t=excluded.co2_price_eur_per_t,
                building_area_m2=excluded.building_area_m2,
                is_nonresidential=excluded.is_nonresidential,
                is_monument=excluded.is_monument",
            params![
                d.property_id, d.year, d.energy_kwh, d.conversion_factor, d.emission_factor,
                d.co2_price_eur_per_t, d.building_area_m2,
                if d.is_nonresidential { 1 } else { 0 },
                if d.is_monument { 1 } else { 0 },
            ],
        )?;
        let id: i64 = self.conn.query_row(
            "SELECT id FROM co2_data WHERE property_id=?1 AND year=?2",
            params![d.property_id, d.year], |r| r.get(0),
        )?;
        Ok(id)
    }

    pub fn co2_landlord_share_cents(&self, property_id: i64, year: i32) -> i64 {
        if let Some(d) = self.get_co2_data(property_id, year) {
            // Die Einstufung gilt fuer das Gebaeude (Gebaeudeflaeche), nicht fuer
            // die einzelne Wohnung – so steht es in § 5 CO2KostAufG.
            let units_area: f64 = self.list_units(property_id).unwrap_or_default()
                .iter().map(|u| u.area).sum();
            let res = crate::co2::calculate(&d, units_area);
            (res.landlord_share_eur * 100.0).round() as i64
        } else {
            0
        }
    }

    pub fn total_costs(&self, property_id: i64, year: i32) -> i64 {
        self.conn.query_row(
            "SELECT COALESCE(SUM(amount_cents),0) FROM cost_entry WHERE property_id=?1 AND year=?2",
            params![property_id, year], |r| r.get(0)
        ).unwrap_or(0)
    }
    pub fn years_with_costs(&self, property_id: i64) -> Vec<i32> {
        let mut stmt = match self.conn.prepare("SELECT DISTINCT year FROM cost_entry WHERE property_id=?1 ORDER BY year") {
            Ok(s) => s, Err(_) => return vec![],
        };
        stmt.query_map(params![property_id], |r| r.get(0))
            .map(|iter| iter.filter_map(|r| r.ok()).collect()).unwrap_or_default()
    }

    // ============================================================
    // 2.0 – Abrechnungs-Snapshot (Nachweis) und Verlauf (Audit-Log)
    // ============================================================

    /// Eigentuemer-Objekt einer Einheit (fuer den Verlauf).
    pub fn unit_property(&self, unit_id: i64) -> Option<i64> {
        self.conn.query_row("SELECT property_id FROM unit WHERE id=?1",
            params![unit_id], |r| r.get(0)).ok()
    }

    /// Schreibt eine Zeile in den Verlauf. Fehler werden bewusst verschluckt:
    /// das Protokoll darf nie eine fachliche Aenderung verhindern.
    pub fn audit(&self, property_id: Option<i64>, entity: &str, entity_id: Option<i64>,
                 action: &str, detail: &str) {
        let now_dt = chrono::Local::now();
        let now = now_dt.format("%Y-%m-%d %H:%M").to_string();
        let detail: String = detail.chars().take(200).collect();

        // Zusammenfassen: gleiche Aktion am gleichen Datensatz innerhalb von
        // 15 Minuten ueberschreibt die letzte Zeile. Sonst wuerde jedes Tippen
        // im Betragsfeld eine eigene Zeile erzeugen.
        let last: Option<(i64, String, String)> = self.conn.query_row(
            "SELECT id, at, detail FROM audit_log
             WHERE entity=?1 AND action=?2
               AND COALESCE(entity_id,-1)=COALESCE(?3,-1)
               AND COALESCE(property_id,-1)=COALESCE(?4,-1)
             ORDER BY id DESC LIMIT 1",
            params![entity, action, entity_id, property_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).ok();

        if let Some((id, at, old_detail)) = last {
            let fresh = chrono::NaiveDateTime::parse_from_str(&at, "%Y-%m-%d %H:%M").ok()
                .map(|t| (now_dt.naive_local() - t).num_minutes() < 15)
                .unwrap_or(false);
            if fresh && old_detail != detail {
                let _ = self.conn.execute(
                    "UPDATE audit_log SET at=?1, detail=?2 WHERE id=?3",
                    params![now, detail, id]);
                return;
            }
        }
        let _ = self.conn.execute(
            "INSERT INTO audit_log (at, property_id, entity, entity_id, action, detail)
             VALUES (?1,?2,?3,?4,?5,?6)",
            params![now, property_id, entity, entity_id, action, detail]);
    }

    /// Letzte Verlaufseintraege eines Objekts (neueste zuerst).
    pub fn list_audit(&self, property_id: i64, limit: usize) -> Vec<AuditEntry> {
        let mut stmt = match self.conn.prepare(
            "SELECT id, at, property_id, entity, entity_id, action, detail
             FROM audit_log WHERE property_id=?1 ORDER BY id DESC LIMIT ?2") {
            Ok(s) => s, Err(_) => return vec![],
        };
        stmt.query_map(params![property_id, limit as i64], |r| Ok(AuditEntry {
            id: r.get(0)?, at: r.get(1)?, property_id: r.get(2)?,
            entity: r.get(3)?, entity_id: r.get(4)?, action: r.get(5)?, detail: r.get(6)?,
        })).map(|it| it.filter_map(|r| r.ok()).collect()).unwrap_or_default()
    }

    /// Anzahl Verlaufseintraege (fuer Badge/Hinweis).
    pub fn audit_count(&self, property_id: i64) -> i64 {
        self.conn.query_row("SELECT COUNT(*) FROM audit_log WHERE property_id=?1",
            params![property_id], |r| r.get(0)).unwrap_or(0)
    }

    /// Legt einen Snapshot an (payload_json kommt fertig aus `snapshot::build`).
    pub fn save_billing_snapshot(&self, property_id: i64, year: i32, kind: &str,
                                 unit_id: Option<i64>, payload_json: &str, hash: &str,
                                 note: &str) -> Result<i64> {
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        self.conn.execute(
            "INSERT INTO billing_snapshot (property_id, year, created_at, kind, unit_id,
                                           format_version, hash, payload_json, note)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![property_id, year, now, kind, unit_id,
                    crate::snapshot::FORMAT_VERSION, hash, payload_json, note])?;
        Ok(self.conn.last_insert_rowid())
    }

    fn snapshot_from_row(r: &rusqlite::Row<'_>) -> Result<BillingSnapshot> {
        Ok(BillingSnapshot {
            id: r.get(0)?, property_id: r.get(1)?, year: r.get(2)?,
            created_at: r.get(3)?, kind: r.get(4)?, unit_id: r.get(5)?,
            format_version: r.get(6)?, hash: r.get(7)?, payload_json: r.get(8)?,
            note: r.get(9)?,
        })
    }

    /// Alle Snapshots eines Objekts (optional nur ein Jahr), neueste zuerst.
    pub fn list_billing_snapshots(&self, property_id: i64, year: Option<i32>) -> Vec<BillingSnapshot> {
        let sql = match year {
            Some(_) => "SELECT id, property_id, year, created_at, kind, unit_id, format_version, hash, payload_json, note
                        FROM billing_snapshot WHERE property_id=?1 AND year=?2 ORDER BY id DESC",
            None => "SELECT id, property_id, year, created_at, kind, unit_id, format_version, hash, payload_json, note
                     FROM billing_snapshot WHERE property_id=?1 ORDER BY id DESC",
        };
        let mut stmt = match self.conn.prepare(sql) { Ok(s) => s, Err(_) => return vec![] };
        let map = |r: &rusqlite::Row<'_>| Self::snapshot_from_row(r);
        let rows: Vec<BillingSnapshot> = match year {
            Some(y) => stmt.query_map(params![property_id, y], map),
            None => stmt.query_map(params![property_id], map),
        }.map(|it| it.filter_map(|r| r.ok()).collect()).unwrap_or_default();
        rows
    }

    /// Einzelner Snapshot nach ID.
    pub fn billing_snapshot(&self, id: i64) -> Option<BillingSnapshot> {
        self.conn.query_row(
            "SELECT id, property_id, year, created_at, kind, unit_id, format_version, hash, payload_json, note
             FROM billing_snapshot WHERE id=?1",
            params![id], |r| Self::snapshot_from_row(r)).ok()
    }

    /// Neuester Snapshot eines Objekts/Jahres (fuer die Uebersicht-Kachel).
    pub fn latest_billing_snapshot(&self, property_id: i64, year: i32) -> Option<BillingSnapshot> {
        self.conn.query_row(
            "SELECT id, property_id, year, created_at, kind, unit_id, format_version, hash, payload_json, note
             FROM billing_snapshot WHERE property_id=?1 AND year=?2 ORDER BY id DESC LIMIT 1",
            params![property_id, year], |r| Self::snapshot_from_row(r)).ok()
    }

    /// Kosten je Objekt und Jahr (eine Abfrage fuer das Dashboard).
    pub fn costs_by_property_year(&self) -> Vec<(i64, i32, i64)> {
        let mut stmt = match self.conn.prepare(
            "SELECT property_id, year, SUM(amount_cents) FROM cost_entry GROUP BY property_id, year") {
            Ok(s) => s, Err(_) => return vec![],
        };
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map(|it| it.filter_map(|r| r.ok()).collect()).unwrap_or_default()
    }

    /// Anzahl Belege je Objekt und Jahr (Dashboard: Belege erfasst?).
    pub fn receipt_counts(&self) -> Vec<(i64, i32, i64)> {
        let mut stmt = match self.conn.prepare(
            "SELECT property_id, year, COUNT(*) FROM receipt GROUP BY property_id, year") {
            Ok(s) => s, Err(_) => return vec![],
        };
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map(|it| it.filter_map(|r| r.ok()).collect()).unwrap_or_default()
    }

    /// Summe der Vorauszahlungen im Objekt. Bei Mieterwechsel im Jahr zaehlen
    /// die je Periode gueltigen Betraege (siehe `unit_prepayment_total`),
    /// damit die Kennzahl zur Abrechnung passt.
    pub fn total_prepayments(&self, property_id: i64, year: i32) -> i64 {
        let any_period_rows: bool = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM tenant_prepayment tp
                            JOIN tenant_period t ON t.id = tp.tenant_period_id
                            JOIN unit u ON u.id = t.unit_id
                           WHERE u.property_id = ?1 AND tp.year = ?2)",
            params![property_id, year], |r| r.get(0)).unwrap_or(false);
        if !any_period_rows {
            return self.conn.query_row(
                "SELECT COALESCE(SUM(p.amount_cents),0) FROM prepayment p
                 JOIN unit u ON u.id = p.unit_id
                 WHERE u.property_id = ?1 AND p.year = ?2",
                params![property_id, year], |r| r.get(0)).unwrap_or(0);
        }
        self.list_units(property_id).unwrap_or_default()
            .iter()
            .map(|u| self.unit_prepayment_total(u.id, year))
            .sum()
    }
}

/// Ordner der laufenden .AppImage-Datei – aber nur, wenn $APPIMAGE wirklich zu
/// diesem Programm gehört. Hintergrund: Jedes Programm, das selbst als
/// AppImage läuft, vererbt $APPIMAGE an seine Kindprozesse. Ohne diese Prüfung
/// würden Daten im Ordner einer fremden AppImage landen.
fn appimage_dir() -> Option<std::path::PathBuf> {
    let ai = std::env::var("APPIMAGE").ok()?;
    let path = std::path::Path::new(&ai);
    let dir = path.parent()?.to_path_buf();

    let exe = std::env::current_exe().ok()?;
    let exe_dir_writable = exe.parent().map(is_dir_writable).unwrap_or(false);
    let ai_stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    let exe_stem = exe.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();

    // Wir laufen wirklich aus dem (schreibgeschuetzten) AppImage-Mount – oder
    // die Dateinamen passen zusammen (nebenkosten.AppImage <-> nebenkosten).
    let from_mount = !exe_dir_writable;
    let name_matches = !ai_stem.is_empty()
        && (ai_stem == exe_stem || ai_stem.starts_with(&exe_stem));
    if from_mount || name_matches {
        Some(dir)
    } else {
        None
    }
}

pub fn db_path() -> String {
    // 1) Environment-Variable (fuer Power-User)
    if let Ok(custom) = std::env::var("NEBENKOSTEN_DATA_DIR") {
        let mut p = std::path::PathBuf::from(custom);
        p.push("nebenkosten.db");
        return p.to_string_lossy().to_string();
    }

    let appimage_dir = appimage_dir();
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));

    // 2) Vorhandene DB neben der .AppImage (portabler Betrieb, z.B. USB-Stick)
    if let Some(dir) = &appimage_dir {
        let candidate = dir.join("nebenkosten.db");
        if candidate.exists() {
            return candidate.to_string_lossy().to_string();
        }
    }

    // 3) Vorhandene DB neben der ausfuehrbaren Datei
    if let Some(dir) = &exe_dir {
        let candidate = dir.join("nebenkosten.db");
        if candidate.exists() {
            return candidate.to_string_lossy().to_string();
        }
    }

    // 4) Zuletzt benutzte DB – greift, wenn das Programm (AppImage/EXE) in einen
    //    anderen Ordner verschoben wurde. So bleiben die Daten auffindbar.
    if let Some(prev) = last_known_db() {
        return prev.to_string_lossy().to_string();
    }

    // 5) Noch keine DB vorhanden: neben der .AppImage anlegen (portabel)
    if let Some(dir) = &appimage_dir {
        if is_dir_writable(dir) {
            let candidate = dir.join("nebenkosten.db");
            migrate_old_db(&candidate);
            return candidate.to_string_lossy().to_string();
        }
    }

    // 6) neben der ausfuehrbaren Datei anlegen
    if let Some(dir) = &exe_dir {
        if is_dir_writable(dir) {
            let candidate = dir.join("nebenkosten.db");
            migrate_old_db(&candidate);
            return candidate.to_string_lossy().to_string();
        }
    }

    // 7) Fallback: Standard-Datenverzeichnis (falls Programmordner nicht beschreibbar)
    let mut dir = dirs::data_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    dir.push("Nebenkosten");
    let _ = std::fs::create_dir_all(&dir);
    dir.push("nebenkosten.db");
    dir.to_string_lossy().to_string()
}

fn remember_file() -> Option<std::path::PathBuf> {
    dirs::data_dir().map(|d| d.join("Nebenkosten").join("last_db.txt"))
}

/// Merkt sich den zuletzt benutzten Datenbankpfad (kleine Textdatei im
/// Benutzerprofil). Damit findet das Programm seine Daten auch wieder, wenn
/// die Programmdatei – etwa das AppImage – in einen anderen Ordner wandert.
pub fn remember_db_path(db_path: &str) {
    let Some(f) = remember_file() else { return; };
    if let Some(parent) = f.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let old = std::fs::read_to_string(&f).unwrap_or_default();
    if old.trim() != db_path {
        let _ = std::fs::write(&f, db_path);
    }
}

fn last_known_db() -> Option<std::path::PathBuf> {
    let f = remember_file()?;
    let p = std::path::PathBuf::from(std::fs::read_to_string(&f).ok()?.trim());
    if !p.is_file() {
        return None;
    }
    let dir = p.parent()?;
    if is_dir_writable(dir) { Some(p) } else { None }
}

/// Kopiert eine vorhandene DB aus dem alten Datenverzeichnis an den neuen Ort
/// (einmalig, nur wenn dort noch keine DB liegt).
fn migrate_old_db(candidate: &std::path::Path) {
    if candidate.exists() { return; }
    if let Some(old_db) = old_data_dir_db() {
        if old_db.exists() {
            let _ = std::fs::copy(&old_db, candidate);
            eprintln!("Datenbank migriert: {} -> {}", old_db.display(), candidate.display());
        }
    }
}

fn old_data_dir_db() -> Option<std::path::PathBuf> {
    let mut dir = dirs::data_dir()?;
    dir.push("Nebenkosten");
    dir.push("nebenkosten.db");
    if dir.exists() { Some(dir) } else { None }
}

fn is_dir_writable(dir: &std::path::Path) -> bool {
    let test = dir.join(".nk_write_test");
    match std::fs::File::create(&test) {
        Ok(_) => {
            let _ = std::fs::remove_file(&test);
            true
        }
        Err(_) => false,
    }
}

#[cfg(test)]
impl Db {
    /// In-Memory-Datenbank mit vollem Schema (nur fuer Tests).
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let db = Db { conn, path: ":memory:".to_string() };
        db.migrate()?;
        db.seed_if_empty()?;
        Ok(db)
    }

    /// Testhelfer: Objekt anlegen, ID zurueckgeben.
    pub fn insert_property_for_test(&mut self, name: &str) -> i64 {
        self.conn.execute("INSERT INTO property (name) VALUES (?1)", params![name]).unwrap();
        self.conn.last_insert_rowid()
    }

    /// Testhelfer: Kostenart anlegen (Standard-Schluessel Flaeche).
    pub fn insert_cost_type_for_test(&mut self, name: &str) -> i64 {
        self.conn.execute("INSERT INTO cost_type (name) VALUES (?1)", params![name]).unwrap();
        self.conn.last_insert_rowid()
    }

    /// Testhelfer: Einheit anlegen.
    pub fn insert_unit_for_test(&mut self, property_id: i64, label: &str, area: f64) -> i64 {
        self.conn.execute(
            "INSERT INTO unit (property_id, label, area, rooms) VALUES (?1,?2,?3,2.0)",
            params![property_id, label, area]).unwrap();
        self.conn.last_insert_rowid()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Abwaertskompatibilitaet: eine Datenbank ohne die 2.0-Tabellen (also eine
    /// 1.9.x-Datenbank) muss sich ohne Datenverlust oeffnen lassen – die neuen
    /// Tabellen werden beim Start additiv angelegt.
    #[test]
    fn alte_datenbank_bekommt_neue_tabellen_ohne_datenverlust() {
        let name = format!("nk_alt_{}_{}.db", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let path = std::env::temp_dir().join(name);
        let p = path.to_str().unwrap().to_string();

        {
            let db = Db::open(&p).unwrap();
            let pid = db.list_properties().unwrap().len();
            let _ = pid;
            // 1.9.2-Zustand nachstellen: neue Tabellen entfernen
            db.conn.execute_batch("DROP TABLE billing_snapshot; DROP TABLE audit_log; DROP TABLE tenant_prepayment;").unwrap();
            db.conn.execute("INSERT INTO property (name) VALUES ('Mehrfamilienhaus Lindenweg')", []).unwrap();
            db.conn.execute(
                "INSERT INTO config (key, value) VALUES ('zukunftsschluessel', 'egal')", []).unwrap();
        }

        // Neu oeffnen wie 2.0: Tabellen entstehen, Daten bleiben
        let db = Db::open(&p).unwrap();
        let props = db.list_properties().unwrap();
        assert_eq!(props.len(), 1, "Objekt muss erhalten bleiben");
        assert_eq!(props[0].name, "Mehrfamilienhaus Lindenweg");
        // Unbekannte config-Schluessel duerfen nicht stoeren
        let cfg = db.get_config();
        assert_eq!(cfg.backup_reminder_days, 30);
        // Neue Tabellen sind da und leer
        assert!(db.list_billing_snapshots(props[0].id, None).is_empty());
        assert_eq!(db.audit_count(props[0].id), 0);
        // 2.0: Vorauszahlung je Mieterperiode – Tabelle entsteht beim Oeffnen
        assert!(db.period_prepayment(1, 2025).is_none());
        // Schema bleibt bei 2, damit 1.9.2 keine Warnung schreibt
        let v: i64 = db.conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(v, 2);

        let _ = std::fs::remove_file(&path);
    }

    /// 2.1: Der CO₂-Nachtrag beim Umstieg darf nur Brennstoffe treffen und
    /// laeuft nur einmal – ein vom Nutzer entferntes Haekchen bleibt entfernt.
    #[test]
    fn co2_nachtrag_trifft_nur_brennstoffe() {
        let name = format!("nk_co2_{}_{}.db", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let p = std::env::temp_dir().join(name);

        // 2.0-Stand: cost_type ohne is_direct, CO2 bisher aus dem Schluessel geraten.
        {
            let conn = Connection::open(&p).unwrap();
            conn.execute_batch(r#"
                CREATE TABLE cost_type (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL, betrkv_number INTEGER NOT NULL DEFAULT 0,
                    allocation_key TEXT NOT NULL DEFAULT 'area',
                    is_heating INTEGER NOT NULL DEFAULT 0,
                    heating_share_pct INTEGER NOT NULL DEFAULT 30
                );
                INSERT INTO cost_type (name, allocation_key) VALUES ('Heizung', 'area');
                INSERT INTO cost_type (name, allocation_key) VALUES ('Heizöl', 'consumption');
                INSERT INTO cost_type (name, allocation_key) VALUES ('Fernwärme', 'consumption');
                INSERT INTO cost_type (name, allocation_key) VALUES ('Fernwasser gesamt', 'consumption');
                INSERT INTO cost_type (name, allocation_key) VALUES ('Warmwasser (Frischwasser)', 'consumption');
            "#).unwrap();
        }

        let db = Db::open(p.to_str().unwrap()).unwrap();
        let typen = db.list_cost_types().unwrap();
        let flag = |n: &str| typen.iter().find(|c| c.name == n).unwrap().is_heating;
        assert!(flag("Heizung"));
        assert!(flag("Heizöl"));
        assert!(flag("Fernwärme"));
        assert!(!flag("Fernwasser gesamt"), "Fernwasser ist kein Brennstoff");
        assert!(!flag("Warmwasser (Frischwasser)"));

        // Haekchen entfernen -> bleibt nach dem naechsten Start entfernt.
        let mut ct = typen.into_iter().find(|c| c.name == "Heizung").unwrap();
        ct.is_heating = false;
        db.save_cost_type(&ct).unwrap();
        drop(db);
        let db = Db::open(p.to_str().unwrap()).unwrap();
        let nachher = db.list_cost_types().unwrap();
        assert!(!nachher.iter().find(|c| c.name == "Heizung").unwrap().is_heating);

        drop(db);
        let _ = std::fs::remove_file(&p);
    }

    /// 2.1.0 hatte „Fernwasser“ faelschlich als Brennstoff markiert – 2.1.1
    /// raeumt das einmalig auf.
    #[test]
    fn co2_nachtrag_raeumt_falsche_markierung() {
        let name = format!("nk_co2b_{}_{}.db", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let p = std::env::temp_dir().join(name);
        {
            let conn = Connection::open(&p).unwrap();
            conn.execute_batch(r#"
                CREATE TABLE cost_type (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL, betrkv_number INTEGER NOT NULL DEFAULT 0,
                    allocation_key TEXT NOT NULL DEFAULT 'area',
                    is_heating INTEGER NOT NULL DEFAULT 0,
                    heating_share_pct INTEGER NOT NULL DEFAULT 30,
                    is_direct INTEGER NOT NULL DEFAULT 0
                );
                INSERT INTO cost_type (name, allocation_key, is_heating)
                    VALUES ('Fernwasser gesamt', 'consumption', 1);
                INSERT INTO cost_type (name, allocation_key, is_heating)
                    VALUES ('Heizung', 'area', 0);
                INSERT INTO cost_type (name, allocation_key, is_heating)
                    VALUES ('Wärmepumpe Strom – Warmwasser', 'area', 0);
            "#).unwrap();
        }
        let db = Db::open(p.to_str().unwrap()).unwrap();
        let typen = db.list_cost_types().unwrap();
        let flag = |n: &str| typen.iter().find(|c| c.name == n).unwrap().is_heating;
        assert!(!flag("Fernwasser gesamt"), "Fehlmarkierung muss weg sein");
        assert!(flag("Heizung"));
        assert!(!flag("Wärmepumpe Strom – Warmwasser"));
        drop(db);
        let _ = std::fs::remove_file(&p);
    }

    /// 2.0: Die Schluessel fuer den Unterstuetzungshinweis sind rein additiv.
    /// Standardwerte stimmen, Werte ueberleben Speichern und erneutes Lesen,
    /// und eine Datenbank ohne diese Schluessel (aeltere Version) stoert nicht.
    #[test]
    fn unterstuetzungshinweis_config_additiv() {
        let db = Db::open_in_memory().unwrap();
        let mut cfg = db.get_config();
        assert!(!cfg.support_hint_disabled);
        assert!(cfg.support_hint_last_shown.is_none());
        assert!(cfg.support_hint_seen.is_none());

        cfg.support_hint_disabled = true;
        cfg.support_hint_last_shown = Some("2026-11-30".into());
        cfg.support_hint_seen = Some("1:2025,2:2025".into());
        db.set_config(&cfg).unwrap();

        let back = db.get_config();
        assert!(back.support_hint_disabled);
        assert_eq!(back.support_hint_last_shown.as_deref(), Some("2026-11-30"));
        assert_eq!(back.support_hint_seen.as_deref(), Some("1:2025,2:2025"));

        // Wieder einschalten (Einstellungen) setzt die Werte zurueck.
        let mut cfg = back;
        cfg.support_hint_disabled = false;
        cfg.support_hint_last_shown = None;
        cfg.support_hint_seen = None;
        db.set_config(&cfg).unwrap();
        let reset = db.get_config();
        assert!(!reset.support_hint_disabled);
        assert!(reset.support_hint_seen.is_none());
    }

    /// Der Verlauf fasst Aenderungen am selben Datensatz zusammen, statt bei
    /// jedem Tastendruck eine neue Zeile zu schreiben.
    #[test]
    fn verlauf_fasst_kurze_aenderungen_zusammen() {
        let mut db = Db::open_in_memory().unwrap();
        let pid = db.insert_property_for_test("Testobjekt");
        let cid = db.insert_cost_type_for_test("Heizung");
        let a = db.audit_count(pid);
        assert_eq!(a, 0);

        db.set_cost_entry(pid, cid, 2025, 100_000).unwrap();
        db.set_cost_entry(pid, cid, 2025, 100_150).unwrap();
        db.set_cost_entry(pid, cid, 2025, 100_300).unwrap();
        assert_eq!(db.audit_count(pid), 1, "drei Tipps = ein Verlaufseintrag");

        let e = &db.list_audit(pid, 10)[0];
        assert!(e.detail.contains("Heizung"), "Detail nennt die Kostenart: {}", e.detail);
        assert!(e.detail.contains("1.003,00"), "Detail nennt den neuen Betrag: {}", e.detail);

        // Eine andere Kostenart wird eine eigene Zeile
        let cid2 = db.insert_cost_type_for_test("Wasser");
        db.set_cost_entry(pid, cid2, 2025, 50_000).unwrap();
        assert_eq!(db.audit_count(pid), 2);
    }

    fn tmp_db() -> Db {
        let name = format!("nk_test_{}_{}.db", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let p = std::env::temp_dir().join(name);
        Db::open(p.to_str().unwrap()).unwrap()
    }

    /// Zaehlerwechsel: Verbrauch beider Zaehler wird summiert, und die
    /// Jahresuebernahme startet mit dem zuletzt eingebauten Zaehler.
    #[test]
    fn zaehlerwechsel_summiert_verbrauch() {
        let db = tmp_db();
        let pid: i64 = db.conn.query_row(
            "INSERT INTO property (name) VALUES ('Test') RETURNING id", [], |r| r.get(0)).unwrap();
        let uid: i64 = db.conn.query_row(
            "INSERT INTO unit (property_id, label, area) VALUES (?1,'Whg',50) RETURNING id",
            params![pid], |r| r.get(0)).unwrap();
        let cid: i64 = db.conn.query_row(
            "INSERT INTO cost_type (name, allocation_key) VALUES ('Wasser','consumption') RETURNING id",
            [], |r| r.get(0)).unwrap();

        // Alter Zaehler: 100 -> 130 (=30), nach Tausch neuer Zaehler: 0 -> 20 (=20)
        db.set_meter_reading(&MeterReading {
            unit_id: uid, cost_type_id: cid, year: 2025,
            meter_number: "alt 0815".into(), start_value: 100.0, end_value: 130.0, ..Default::default()
        }).unwrap();
        db.set_meter_segment(&MeterSegment {
            unit_id: uid, cost_type_id: cid, year: 2025, seq: 1,
            meter_number: "neu 4711".into(), start_value: 0.0, end_value: 20.0, ..Default::default()
        }).unwrap();

        assert_eq!(db.meter_reading(uid, cid, 2025).unwrap().consumption(), 30.0);
        assert_eq!(db.total_consumption(uid, cid, 2025), 50.0);

        // Uebernahme ins Folgejahr: neuer Zaehler, Zusatzzeilen nicht kopiert
        let n = db.rollover_meter_readings(pid, 2025, 2026).unwrap();
        assert_eq!(n, 1);
        let m = db.meter_reading(uid, cid, 2026).unwrap();
        assert_eq!(m.start_value, 20.0);
        assert_eq!(m.end_value, 20.0);
        assert_eq!(m.meter_number, "neu 4711");
        assert!(db.meter_segments(uid, cid, 2026).is_empty());
    }

    /// Belege: speichern, umhaengen (Kostenart loeschen -> "ohne"), im
    /// Jahres-Archiv mitliefern und Datei-Kopie wieder aufraeumen.
    #[test]
    fn belege_landen_im_jahresarchiv() {
        let db = tmp_db();
        let pid: i64 = db.conn.query_row(
            "INSERT INTO property (name) VALUES ('Haus Wallesau') RETURNING id", [], |r| r.get(0)).unwrap();
        let cid: i64 = db.conn.query_row(
            "INSERT INTO cost_type (name) VALUES ('Muellabfuhr') RETURNING id", [], |r| r.get(0)).unwrap();

        let root = crate::receipts::belege_root(&db.path);
        let src = std::env::temp_dir().join(format!("nk_beleg_{}.pdf", std::process::id()));
        std::fs::write(&src, b"%PDF-1.4 Belegtest").unwrap();
        let (name, path) = crate::receipts::import_file(
            &root, 2025, "Haus_Wallesau", &src, "2025-10-10_Muellabfuhr").unwrap();
        assert_eq!(name, "2025-10-10_Muellabfuhr.pdf");
        assert!(path.starts_with(&root.to_string_lossy().to_string()));

        let id = db.save_receipt(&Receipt {
            property_id: pid, year: 2025, cost_type_id: Some(cid),
            file_name: name.clone(), stored_path: path.clone(),
            receipt_date: "2025-10-10".into(), amount_cents: 13230,
            added_at: "2025-10-11 09:00".into(), id: 0,
        }).unwrap();

        let docs = db.list_receipts(pid, 2025).unwrap();
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].amount_cents, 13230);

        // Kostenart aendern
        db.save_receipt(&Receipt { cost_type_id: None, ..docs[0].clone() }).unwrap();
        assert!(db.list_receipts(pid, 2025).unwrap()[0].cost_type_id.is_none());

        // Kostenart loeschen -> Zuordnung faellt auf "ohne", Beleg bleibt
        db.conn.execute("DELETE FROM cost_type WHERE id = ?1", params![cid]).unwrap();
        let nachher = db.list_receipts(pid, 2025).unwrap();
        assert_eq!(nachher.len(), 1);
        assert!(nachher[0].cost_type_id.is_none());

        let data = db.collect_year_data(pid, 2025).unwrap();
        assert_eq!(data.receipts.len(), 1);
        assert_eq!(data.receipts[0].cost_type, "Ohne Zuordnung");
        assert_eq!(data.receipts[0].stored_path, path);

        let _ = std::fs::remove_file(&src);
        crate::receipts::remove_file(&path);
        assert!(!std::path::Path::new(&path).exists());
    }
    /// Kernversprechen: Eine Datenbank aus einer älteren Version wird beim
    /// Öffnen nur ERGÄNZT – alle eingegebenen Daten bleiben erhalten, nichts
    /// muss neu eingetippt werden.
    #[test]
    fn alte_datenbank_bleibt_erhalten() {
        let name = format!("nk_alt_{}_{}.db", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let p = std::env::temp_dir().join(name);

        // Alte Struktur von Hand anlegen: ohne logo_path, ohne Adressfelder beim
        // Mieter, ohne Split-Schluessel/Bezugsflaeche, ohne co2_data,
        // meter_segment und receipt.
        {
            let conn = Connection::open(&p).unwrap();
            conn.execute_batch(r#"
                CREATE TABLE property (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL, address TEXT NOT NULL DEFAULT '',
                    total_area REAL NOT NULL DEFAULT 0,
                    landlord_name TEXT NOT NULL DEFAULT '',
                    landlord_address TEXT NOT NULL DEFAULT '',
                    landlord_phone TEXT NOT NULL DEFAULT '',
                    landlord_email TEXT NOT NULL DEFAULT '',
                    landlord_iban TEXT NOT NULL DEFAULT '',
                    landlord_bic TEXT NOT NULL DEFAULT '',
                    landlord_bank TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE unit (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    property_id INTEGER NOT NULL REFERENCES property(id) ON DELETE CASCADE,
                    label TEXT NOT NULL, area REAL NOT NULL DEFAULT 0,
                    rooms REAL NOT NULL DEFAULT 0
                );
                CREATE TABLE tenant_period (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    unit_id INTEGER NOT NULL REFERENCES unit(id) ON DELETE CASCADE,
                    tenant_name TEXT NOT NULL,
                    lease_start TEXT NOT NULL,
                    lease_end TEXT,
                    persons INTEGER NOT NULL DEFAULT 1
                );
                CREATE TABLE household_member (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    tenant_period_id INTEGER NOT NULL REFERENCES tenant_period(id) ON DELETE CASCADE,
                    name TEXT NOT NULL, birth_date TEXT
                );
                CREATE TABLE cost_type (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL, betrkv_number INTEGER NOT NULL DEFAULT 0,
                    allocation_key TEXT NOT NULL DEFAULT 'area',
                    is_heating INTEGER NOT NULL DEFAULT 0,
                    heating_share_pct INTEGER NOT NULL DEFAULT 30
                );
                CREATE TABLE cost_entry (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    property_id INTEGER NOT NULL REFERENCES property(id) ON DELETE CASCADE,
                    cost_type_id INTEGER NOT NULL REFERENCES cost_type(id) ON DELETE CASCADE,
                    year INTEGER NOT NULL, amount_cents INTEGER NOT NULL DEFAULT 0,
                    UNIQUE(property_id, cost_type_id, year)
                );
                CREATE TABLE meter_reading (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    unit_id INTEGER NOT NULL REFERENCES unit(id) ON DELETE CASCADE,
                    cost_type_id INTEGER NOT NULL REFERENCES cost_type(id) ON DELETE CASCADE,
                    year INTEGER NOT NULL,
                    meter_number TEXT NOT NULL DEFAULT '',
                    start_value REAL NOT NULL DEFAULT 0,
                    end_value REAL NOT NULL DEFAULT 0,
                    UNIQUE(unit_id, cost_type_id, year)
                );
                CREATE TABLE prepayment (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    unit_id INTEGER NOT NULL REFERENCES unit(id) ON DELETE CASCADE,
                    year INTEGER NOT NULL, amount_cents INTEGER NOT NULL DEFAULT 0,
                    UNIQUE(unit_id, year)
                );
                CREATE TABLE config (key TEXT PRIMARY KEY, value TEXT NOT NULL);

                INSERT INTO property (name, address, total_area, landlord_name)
                    VALUES ('Altes Haus', 'Hauptstr. 1', 120, 'Meier');
                INSERT INTO unit (property_id, label, area, rooms) VALUES (1, 'Whg Alt', 55, 2.5);
                INSERT INTO tenant_period (unit_id, tenant_name, lease_start, persons)
                    VALUES (1, 'Schmidt', '2020-01-01', 3);
                INSERT INTO household_member (tenant_period_id, name) VALUES (1, 'Kind');
                INSERT INTO cost_type (name, betrkv_number, allocation_key) VALUES ('Wasser', 2, 'area');
                INSERT INTO cost_entry (property_id, cost_type_id, year, amount_cents) VALUES (1, 1, 2024, 12345);
                INSERT INTO meter_reading (unit_id, cost_type_id, year, start_value, end_value)
                    VALUES (1, 1, 2024, 100, 130);
                INSERT INTO prepayment (unit_id, year, amount_cents) VALUES (1, 2024, 5000);
                INSERT INTO config (key, value) VALUES ('last_year', '2024');
            "#).unwrap();
        }

        // Mit dem aktuellen Programm oeffnen -> Migration laeuft automatisch
        let db = Db::open(p.to_str().unwrap()).unwrap();

        let props = db.list_properties().unwrap();
        assert_eq!(props.len(), 1);
        assert_eq!(props[0].name, "Altes Haus");
        assert_eq!(props[0].address, "Hauptstr. 1");
        assert_eq!(props[0].total_area, 120.0);
        assert_eq!(props[0].landlord_name, "Meier");
        assert!(props[0].logo_path.is_none());

        let units = db.list_units(1).unwrap();
        assert_eq!(units[0].label, "Whg Alt");
        assert_eq!(units[0].area, 55.0);

        let periods = db.list_tenant_periods(1).unwrap();
        assert_eq!(periods[0].tenant_name, "Schmidt");
        assert_eq!(periods[0].tenant_address, "");
        assert_eq!(periods[0].tenant_number, "");

        let cts = db.list_cost_types().unwrap();
        assert_eq!(cts.len(), 1); // keine Standardwerte eingefuegt, es gab schon Daten
        assert_eq!(cts[0].name, "Wasser");
        assert_eq!(cts[0].split_key_a, AllocationKey::Area);
        assert_eq!(cts[0].split_key_b, AllocationKey::Consumption);
        assert_eq!(cts[0].reference_area, 0.0);

        assert_eq!(db.cost_entry(1, cts[0].id, 2024), 12345);
        assert_eq!(db.prepayment(1, 2024), 5000);
        assert_eq!(db.meter_reading(1, cts[0].id, 2024).unwrap().consumption(), 30.0);
        assert_eq!(db.get_config().last_year, Some(2024));

        // Neue Tabellen sind da und benutzbar
        assert!(db.list_receipts(1, 2024).unwrap().is_empty());
        db.save_receipt(&Receipt {
            property_id: 1, year: 2024, cost_type_id: Some(cts[0].id),
            file_name: "2024-05-01_Wasser.pdf".into(), stored_path: "/tmp/x.pdf".into(),
            receipt_date: "2024-05-01".into(), amount_cents: 111, added_at: String::new(), id: 0,
        }).unwrap();
        assert_eq!(db.list_receipts(1, 2024).unwrap().len(), 1);

        // 2.1: neue Spalte/Tabelle sind auf der alten Datei sofort nutzbar
        assert!(!cts[0].direct_invoice);
        assert!(!cts[0].is_heating);
        db.set_unit_cost_entry(1, cts[0].id, 2024, 1, 777).unwrap();
        assert_eq!(db.unit_cost_entry(1, cts[0].id, 2024, 1), 777);
        assert_eq!(db.cost_entry(1, cts[0].id, 2024), 777,
            "Gesamtbetrag folgt der Summe der Einzelbetraege");

        // Datenbank ist konsistent, keine verletzten Fremdschluessel
        let ok: String = db.conn.query_row("PRAGMA integrity_check", [], |r| r.get(0)).unwrap();
        assert_eq!(ok, "ok");
        let fk_bad: i64 = db.conn
            .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| r.get(0))
            .unwrap();
        assert_eq!(fk_bad, 0);
        let ver: i64 = db.conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(ver, SCHEMA_VERSION);

        // Zweites Oeffnen aendert nichts (idempotent)
        drop(db);
        let db2 = Db::open(p.to_str().unwrap()).unwrap();
        assert_eq!(db2.list_properties().unwrap().len(), 1);
        assert_eq!(db2.list_receipts(1, 2024).unwrap().len(), 1);

        let _ = std::fs::remove_file(&p);
    }

}
