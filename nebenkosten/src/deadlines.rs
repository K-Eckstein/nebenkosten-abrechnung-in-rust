//! Automatische Abrechnungsfristen (§ 556 Abs. 3 BGB).
//!
//! Bei einem Abrechnungszeitraum = Kalenderjahr muss die Abrechnung dem Mieter
//! spaetestens am 31.12. des Folgejahres zugehen. Danach sind Nachforderungen
//! ausgeschlossen. Das Programm erinnert daran – es prueft keine Rechtsfolgen
//! und ersetzt keine Rechtsberatung.

use crate::db::Db;
use crate::models::Property;
use chrono::NaiveDate;

/// Abrechnungsfrist fuer ein Kalenderjahr: 31.12. des Folgejahres.
pub fn deadline_date(year: i32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year + 1, 12, 31)
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(2100, 12, 31).expect("gueltiges Datum"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Closed,
    Ok,
    Soon,
    Overdue,
}

#[derive(Debug, Clone)]
pub struct DeadlineItem {
    pub property_id: i64,
    pub property_name: String,
    pub year: i32,
    pub due: NaiveDate,
    pub days_left: i64,
    pub closed_at: Option<String>,
}

impl DeadlineItem {
    pub fn is_closed(&self) -> bool {
        self.closed_at.is_some()
    }

    pub fn severity(&self) -> Severity {
        if self.is_closed() {
            Severity::Closed
        } else if self.days_left < 0 {
            Severity::Overdue
        } else if self.days_left <= 60 {
            Severity::Soon
        } else {
            Severity::Ok
        }
    }

    pub fn due_german(&self) -> String {
        self.due.format("%d.%m.%Y").to_string()
    }

    pub fn days_text(&self) -> String {
        match self.days_left {
            d if d < 0 => {
                let n = -d;
                if n == 1 { "1 Tag überfällig".to_string() } else { format!("{} Tage überfällig", n) }
            }
            0 => "heute fällig".to_string(),
            1 => "noch 1 Tag".to_string(),
            d => format!("noch {} Tage", d),
        }
    }
}

/// Sammelt die Fristen aller Objekte: jedes Jahr mit Daten (Kosten,
/// Vorauszahlungen, Zählerstände) bekommt eine Frist, solange die Abrechnung
/// nicht als abgeschlossen vermerkt ist.
pub fn collect(db: &Db, properties: &[Property], today: NaiveDate) -> Vec<DeadlineItem> {
    let mut out = Vec::new();
    for p in properties {
        for y in db.years_with_activity(p.id) {
            let due = deadline_date(y);
            out.push(DeadlineItem {
                property_id: p.id,
                property_name: p.name.clone(),
                year: y,
                due,
                days_left: (due - today).num_days(),
                closed_at: db.year_closure(p.id, y).map(|c| c.closed_at),
            });
        }
    }
    out.sort_by(|a, b| (a.due, &a.property_name).cmp(&(b.due, &b.property_name)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn frist_ist_ende_des_folgejahres() {
        assert_eq!(deadline_date(2025), date(2026, 12, 31));
        assert_eq!(deadline_date(2024), date(2025, 12, 31));
    }

    #[test]
    fn resttage_und_ampel() {
        let item = |days_left| DeadlineItem {
            property_id: 1,
            property_name: "Haus".into(),
            year: 2025,
            due: date(2026, 12, 31),
            days_left,
            closed_at: None,
        };
        assert_eq!(item(37).severity(), Severity::Soon);
        assert_eq!(item(61).severity(), Severity::Ok);
        assert_eq!(item(0).severity(), Severity::Soon);
        assert_eq!(item(-3).severity(), Severity::Overdue);
        assert_eq!(item(37).days_text(), "noch 37 Tage");
        assert_eq!(item(1).days_text(), "noch 1 Tag");
        assert_eq!(item(-3).days_text(), "3 Tage überfällig");
        assert_eq!(item(-1).days_text(), "1 Tag überfällig");
        let mut closed = item(-3);
        closed.closed_at = Some("2026-01-02 10:00".into());
        assert_eq!(closed.severity(), Severity::Closed);
    }

    #[test]
    fn sammelt_fristen_und_beachtet_abschluss() {
        let name = format!("nk_frist_{}_{}.db", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let path = std::env::temp_dir().join(name);
        let db = Db::open(path.to_str().unwrap()).unwrap();

        let pid: i64 = db.conn.query_row(
            "INSERT INTO property (name) VALUES ('Haus Frist') RETURNING id", [], |r| r.get(0)).unwrap();
        let uid: i64 = db.conn.query_row(
            "INSERT INTO unit (property_id, label) VALUES (?1, 'Whg') RETURNING id",
            rusqlite::params![pid], |r| r.get(0)).unwrap();
        let cid: i64 = db.conn.query_row(
            "INSERT INTO cost_type (name) VALUES ('Wasser') RETURNING id", [], |r| r.get(0)).unwrap();
        db.set_cost_entry(pid, cid, 2025, 1000).unwrap();
        db.set_prepayment(uid, 2024, 500).unwrap();

        let props = db.list_properties().unwrap();
        let items = collect(&db, &props, date(2026, 11, 20));
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].year, 2024); // Frist 31.12.2025 -> ueberfaellig
        assert_eq!(items[0].severity(), Severity::Overdue);
        assert_eq!(items[1].year, 2025);
        assert_eq!(items[1].days_left, 41);
        assert_eq!(items[1].severity(), Severity::Soon);

        // Abschliessen -> erscheint als abgeschlossen
        db.set_year_closed(pid, 2025, "").unwrap();
        let items = collect(&db, &props, date(2026, 11, 20));
        assert!(items.iter().find(|i| i.year == 2025).unwrap().is_closed());

        // Wieder oeffnen
        db.reopen_year(pid, 2025).unwrap();
        assert!(db.year_closure(pid, 2025).is_none());

        let _ = std::fs::remove_file(&path);
    }
}
