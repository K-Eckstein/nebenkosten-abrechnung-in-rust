//! Portfolio-Uebersicht (Dashboard-Daten) und Liquiditaet.
//!
//! Bewusst ohne UI: hier werden nur Zahlen zusammengetragen und Regeln
//! angewendet ("was braucht Aufmerksamkeit?"), damit das testbar bleibt.
//!
//! Fachliche Festlegung fuer die Liquiditaet (Pflichtenheft 2.1):
//!   Soll = Summe der **vereinbarten** Vorauszahlungen (das Programm erfasst
//!          keine Ist-Zahlungen!)
//!   Ist  = Summe der erfassten Kosten des Objekts im Jahr
//!   Saldo = Soll - Ist  → negativ = Unterdeckung (Vermieter hat vorfinanziert)
//!                         → positiv = Ueberdeckung  (Mieter-Guthaben)

use crate::db::Db;
use crate::models::*;
use chrono::NaiveDate;

/// Eine Zeile der Uebersicht – ein Objekt im Abrechnungsjahr.
#[derive(Debug, Clone, Default)]
pub struct OverviewRow {
    pub property_id: i64,
    pub name: String,
    pub address: String,
    pub year: i32,
    pub units: usize,
    pub occupied: usize,
    /// Kosten des Objekts im Jahr (Ist).
    pub costs_cents: i64,
    /// Auf Mieter umlagefaehiger Anteil der Kosten (Summe der Abrechnungen).
    /// `costs_cents - tenant_share_cents` = Vermieteranteil (Leerstand,
    /// Wirtschaftsgebaeude, nicht umlagefaehige Kosten, CO2-Vermieteranteil).
    pub tenant_share_cents: i64,
    /// Summe der Mieter-Salden aus den Abrechnungen (negativ = Guthaben der
    /// Mieter, das der Vermieter auszahlen muss).
    pub tenant_balance_cents: i64,
    /// Vereinbarte Vorauszahlungen (Soll).
    pub prepayments_cents: i64,
    /// Soll - Ist.
    pub saldo_cents: i64,
    /// Offene Pflichtpunkte aus der Abschluss-Checkliste.
    pub open_required: usize,
    pub receipts: usize,
    pub cost_types_total: usize,
    pub cost_types_with_amount: usize,
    /// Frist: negative Tage = ueberfaellig; None = keine Daten fuer das Jahr.
    pub days_left: Option<i64>,
    pub deadline_closed: bool,
    /// Letzter Snapshot (Datum, Art) – Nachweis einer erstellten Abrechnung.
    pub last_snapshot: Option<(String, String)>,
}

impl OverviewRow {
    /// Grunde, warum das Objekt Aufmerksamkeit braucht (leer = alles ruhig).
    pub fn reasons(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(d) = self.days_left {
            if !self.deadline_closed {
                if d < 0 {
                    out.push(format!("Frist überfällig ({} Tage)", -d));
                } else if d <= 60 {
                    out.push(format!("Frist in {} Tagen", d));
                }
            }
        }
        if self.open_required > 0 {
            out.push(format!(
                "{} Pflichtpunkt(e) offen",
                self.open_required
            ));
        }
        if self.costs_cents > 0 && self.cost_types_with_amount == 0 {
            out.push("keine Kostenart mit Betrag".to_string());
        }
        if self.saldo_cents < 0 {
            out.push(format!("Unterdeckung {}", euro(-self.saldo_cents)));
        }
        out
    }

    pub fn needs_action(&self) -> bool {
        !self.reasons().is_empty()
    }

    /// Kleinste Ampel: 2 = rot, 1 = gelb, 0 = gruen.
    pub fn level(&self) -> u8 {
        if let Some(d) = self.days_left {
            if !self.deadline_closed && d < 0 {
                return 2;
            }
        }
        if self.needs_action() { 1 } else { 0 }
    }

    /// Kosten je Einheit (0.0 bei keiner Einheit) – fuer die Kachel.
    pub fn costs_per_unit(&self) -> f64 {
        if self.units == 0 { 0.0 } else { self.costs_cents as f64 / self.units as f64 / 100.0 }
    }

    /// Was kein Mieter traegt (Vermieteranteil), nie negativ.
    pub fn not_allocable_cents(&self) -> i64 {
        (self.costs_cents - self.tenant_share_cents).max(0)
    }

    /// Guthaben der Mieter – wird vom Vermieter ausgezahlt.
    pub fn tenant_payout_cents(&self) -> i64 {
        (-self.tenant_balance_cents).max(0)
    }

    /// Nachzahlungen, die die Mieter leisten.
    pub fn tenant_due_cents(&self) -> i64 {
        self.tenant_balance_cents.max(0)
    }
}

/// Gesamtkopf ueber alle Objekte.
#[derive(Debug, Clone, Default)]
pub struct OverviewSummary {
    pub properties: usize,
    pub units: usize,
    pub costs_cents: i64,
    pub tenant_share_cents: i64,
    pub tenant_balance_cents: i64,
    pub prepayments_cents: i64,
    pub saldo_cents: i64,
    pub overdue: usize,
    pub needs_action: usize,
}

impl OverviewSummary {
    pub fn from_rows(rows: &[OverviewRow]) -> Self {
        let mut s = OverviewSummary { properties: rows.len(), ..Default::default() };
        for r in rows {
            s.units += r.units;
            s.costs_cents += r.costs_cents;
            s.tenant_share_cents += r.tenant_share_cents;
            s.tenant_balance_cents += r.tenant_balance_cents;
            s.prepayments_cents += r.prepayments_cents;
            s.saldo_cents += r.saldo_cents;
            if let Some(d) = r.days_left {
                if !r.deadline_closed && d < 0 {
                    s.overdue += 1;
                }
            }
            if r.needs_action() {
                s.needs_action += 1;
            }
        }
        s
    }
}

/// Ein Punkt der Erste-Schritte-Checkliste (Onboarding).
#[derive(Debug, Clone)]
pub struct ChecklistStep {
    pub title: String,
    pub done: bool,
    /// Kurzer Fortschritt, z. B. "3 von 4 Einheiten haben einen Mieter".
    pub detail: String,
}

impl ChecklistStep {
    pub fn complete(&self) -> bool { self.done }
}

/// Erste-Schritte-Checkliste fuer ein Objekt – Fortschritt kommt ausschliesslich
/// aus vorhandenen Daten, es wird nichts zusaetzlich abgefragt.
pub fn checklist(db: &Db, property_id: i64, year: i32) -> Vec<ChecklistStep> {
    let units = db.list_units(property_id).unwrap_or_default();
    let cost_types = db.list_cost_types().unwrap_or_default();

    let mut occupied = 0usize;
    let mut with_meter = 0usize;
    let mut needs_meter = 0usize;
    let mut with_prepayment = 0usize;
    for u in &units {
        if db.active_tenant(u.id, year).is_some() {
            occupied += 1;
            if db.prepayment(u.id, year) > 0 { with_prepayment += 1; }
        }
        for ct in &cost_types {
            let uses_consumption = ct.allocation_key == AllocationKey::Consumption
                || (ct.allocation_key == AllocationKey::CustomSplit
                    && (ct.split_key_a == AllocationKey::Consumption
                        || ct.split_key_b == AllocationKey::Consumption));
            if uses_consumption && db.cost_entry(property_id, ct.id, year) != 0 {
                needs_meter += 1;
                if db.meter_reading(u.id, ct.id, year).is_some() { with_meter += 1; }
            }
        }
    }

    let with_amount = cost_types.iter()
        .filter(|ct| db.cost_entry(property_id, ct.id, year) != 0)
        .count();
    let costs = db.total_costs(property_id, year);

    let statements = crate::calc::calculate(db, property_id, year);
    let billed = !statements.is_empty() && db.latest_billing_snapshot(property_id, year).is_some();

    vec![
        ChecklistStep {
            title: "Objekt angelegt".into(),
            done: true,
            detail: String::new(),
        },
        ChecklistStep {
            title: "Einheiten erfassen".into(),
            done: !units.is_empty(),
            detail: format!("{} Einheit(en)", units.len()),
        },
        ChecklistStep {
            title: "Mieter mit Zeitraum eintragen".into(),
            done: !units.is_empty() && occupied == units.len(),
            detail: format!("{} von {} Einheit(en) haben einen Mieter", occupied, units.len()),
        },
        ChecklistStep {
            title: "Kostenarten mit Beträgen füllen".into(),
            done: with_amount > 0,
            detail: format!("{} von {} Kostenarten haben {} einen Betrag", with_amount, cost_types.len(), year),
        },
        ChecklistStep {
            title: "Zählerstände eintragen".into(),
            done: needs_meter == 0 || with_meter == needs_meter,
            detail: if needs_meter == 0 {
                "keine Kostenart mit Verbrauchsschlüssel betroffen".into()
            } else {
                format!("{} von {} Zählerständen erfasst", with_meter, needs_meter)
            },
        },
        ChecklistStep {
            title: "Vorauszahlungen eintragen".into(),
            done: occupied == 0 || with_prepayment > 0,
            detail: format!("{} von {} Mietern mit Vorauszahlung", with_prepayment, occupied),
        },
        ChecklistStep {
            title: "Abrechnung prüfen und als PDF erzeugen".into(),
            done: billed && costs > 0,
            detail: if billed {
                "PDF erzeugt – Nachweis im Abrechnung-Tab vorhanden".into()
            } else {
                "noch nicht abgeschlossen".into()
            },
        },
    ]
}

/// Sammelt alle Objekte fuer die Uebersicht. `today` wird hereingereicht,
/// damit Tests deterministisch sind.
pub fn collect(db: &Db, year: i32, today: NaiveDate) -> Vec<OverviewRow> {
    let properties = db.list_properties().unwrap_or_default();
    let cost_types = db.list_cost_types().unwrap_or_default();
    let mut rows = Vec::new();

    for p in &properties {
        let units = db.list_units(p.id).unwrap_or_default();
        let mut occupied = 0usize;
        for u in &units {
            if db.active_tenant(u.id, year).is_some() { occupied += 1; }
        }

        let costs_cents = db.total_costs(p.id, year);
        let prepayments_cents = db.total_prepayments(p.id, year);
        // Mieteranteil und Mieter-Salden kommen aus dem Rechenkern – damit die
        // Uebersicht dieselben Zahlen zeigt wie die Abrechnung.
        let statements = crate::calc::calculate(db, p.id, year);
        let tenant_share_cents: i64 = statements.iter().map(|s| s.total_share_cents).sum();
        let tenant_balance_cents: i64 = statements.iter().map(|s| s.balance_cents).sum();
        let with_amount = cost_types.iter()
            .filter(|ct| db.cost_entry(p.id, ct.id, year) != 0)
            .count();

        let (_items, _summary) = crate::checks::run(db, p.id, year);
        let open_required = crate::checks::Summary::open_required(&_items);
        let receipts = db.list_receipts(p.id, year).map(|r| r.len()).unwrap_or(0);

        // Frist nur zeigen, wenn es fuer das Jahr ueberhaupt Daten gibt
        let has_data = costs_cents != 0 || occupied > 0 || with_amount > 0;
        let closure = db.year_closure(p.id, year);
        let (days_left, deadline_closed) = if has_data {
            let due = crate::deadlines::deadline_date(year);
            (Some((due - today).num_days()), closure.is_some())
        } else {
            (None, false)
        };

        let last_snapshot = db.latest_billing_snapshot(p.id, year)
            .map(|s| (s.created_at.clone(), s.kind_label().to_string()));

        rows.push(OverviewRow {
            property_id: p.id,
            name: p.name.clone(),
            address: p.address.clone(),
            year,
            units: units.len(),
            occupied,
            costs_cents,
            tenant_share_cents,
            tenant_balance_cents,
            prepayments_cents,
            saldo_cents: prepayments_cents - costs_cents,
            open_required,
            receipts,
            cost_types_total: cost_types.len(),
            cost_types_with_amount: with_amount,
            days_left,
            deadline_closed,
            last_snapshot,
        });
    }

    rows.sort_by(|a, b| b.level().cmp(&a.level()).then(a.name.cmp(&b.name)));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(costs: i64, prep: i64, days: Option<i64>, closed: bool, open: usize) -> OverviewRow {
        OverviewRow {
            name: "Test".into(), costs_cents: costs, prepayments_cents: prep,
            saldo_cents: prep - costs, days_left: days, deadline_closed: closed,
            open_required: open, units: 2,
            // Kostenarten mit Betrag muessen gesetzt sein, sonst meldet die
            // Regel "keine Kostenart mit Betrag" – das waere hier ein Testfehler.
            cost_types_total: 3, cost_types_with_amount: 3,
            ..Default::default()
        }
    }

    #[test]
    fn unterdeckung_wird_erkannt() {
        let r = row(100_000, 80_000, Some(200), false, 0);
        assert_eq!(r.saldo_cents, -20_000);
        assert!(r.reasons().iter().any(|s| s.contains("Unterdeckung")));
        assert!(r.needs_action());
    }

    #[test]
    fn ueberdeckung_ist_kein_alarm() {
        let r = row(100_000, 120_000, Some(200), false, 0);
        assert_eq!(r.saldo_cents, 20_000);
        assert!(r.reasons().is_empty(), "Guthaben der Mieter ist kein Handlungsbedarf");
        assert_eq!(r.level(), 0);
    }

    #[test]
    fn ueberfaellige_frist_ist_rot() {
        let r = row(100_000, 100_000, Some(-12), false, 0);
        assert_eq!(r.level(), 2);
        assert!(r.reasons()[0].contains("überfällig"));
    }

    #[test]
    fn abgeschlossenes_jahr_ist_ruhig() {
        let r = row(100_000, 100_000, Some(-12), true, 0);
        assert_eq!(r.level(), 0, "abgeschlossenes Jahr darf nicht mahnen");
        assert!(!r.needs_action());
    }

    #[test]
    fn summe_zaehlt_objekte_und_ueberfaellige() {
        let rows = vec![
            row(100_000, 90_000, Some(-5), false, 1),
            row(50_000, 50_000, Some(300), true, 0),
        ];
        let s = OverviewSummary::from_rows(&rows);
        assert_eq!(s.properties, 2);
        assert_eq!(s.units, 4);
        assert_eq!(s.costs_cents, 150_000);
        assert_eq!(s.saldo_cents, -10_000);
        assert_eq!(s.overdue, 1);
        assert_eq!(s.needs_action, 1);
    }

    /// Vermieteranteil = Objektkosten minus Mieteranteil; Mieter-Saldo ist die
    /// Summe der Abrechnungen (negativ = Guthaben, das ausgezahlt wird).
    #[test]
    fn mieteranteil_und_vermieteranteil_getrennt() {
        let r = OverviewRow {
            name: "Gaertnerei".into(),
            costs_cents: 282_585,
            tenant_share_cents: 213_318,
            tenant_balance_cents: -146_682, // 3600,00 Vorauszahlung - 2133,18
            prepayments_cents: 360_000,
            saldo_cents: 360_000 - 282_585,
            ..Default::default()
        };
        assert_eq!(r.not_allocable_cents(), 69_267);
        assert_eq!(r.tenant_payout_cents(), 146_682);
        assert_eq!(r.tenant_due_cents(), 0);
        assert_eq!(r.saldo_cents, 77_415, "Deckung bleibt die alte Zahl");
    }

    #[test]
    fn nachzahlung_der_mieter_ist_kein_guthaben() {
        let r = OverviewRow {
            costs_cents: 100_000,
            tenant_share_cents: 100_000,
            tenant_balance_cents: 25_000,
            ..Default::default()
        };
        assert_eq!(r.tenant_payout_cents(), 0);
        assert_eq!(r.tenant_due_cents(), 25_000);
        assert_eq!(r.not_allocable_cents(), 0);
    }

    #[test]
    fn summary_summiert_mieterzahlen() {
        let rows = vec![
            OverviewRow { costs_cents: 200_000, tenant_share_cents: 150_000,
                          tenant_balance_cents: -50_000, units: 1, ..Default::default() },
            OverviewRow { costs_cents: 100_000, tenant_share_cents: 90_000,
                          tenant_balance_cents: 10_000, units: 1, ..Default::default() },
        ];
        let s = OverviewSummary::from_rows(&rows);
        assert_eq!(s.tenant_share_cents, 240_000);
        assert_eq!(s.tenant_balance_cents, -40_000);
    }
}
