//! Abschluss-Checkliste fuer die Jahresabrechnung.
//!
//! Reine Lese-Logik: prueft, ob die Angaben fuer ein Objekt/Jahr vollstaendig
//! sind, und liefert eine Liste mit Haekchen. Wird von der Abrechnungsseite
//! (Anzeige) und vom Pruefprotokoll im Jahres-ZIP genutzt.

use crate::db::Db;
use crate::models::{AllocationKey, CostType, Property};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct CheckItem {
    pub label: String,
    pub ok: bool,
    /// Pflichtpunkt: muss erfuellt sein, damit die Abrechnung als rund gilt.
    pub required: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Default)]
pub struct Summary {
    pub units: usize,
    pub occupied: usize,
    pub tenants: usize,
    pub total_costs_cents: i64,
    pub prepayments_cents: i64,
    pub balance_cents: i64,
    pub receipts: usize,
}

impl Summary {
    pub fn ok_count(items: &[CheckItem]) -> usize {
        items.iter().filter(|i| i.ok).count()
    }

    pub fn open_required(items: &[CheckItem]) -> usize {
        items.iter().filter(|i| i.required && !i.ok).count()
    }

    pub fn all_required_ok(items: &[CheckItem]) -> bool {
        Self::open_required(items) == 0
    }
}

fn uses_consumption(ct: &CostType) -> bool {
    // 2.1: "laut Rechnung" verteilt nach Rechnung, nicht nach Zählern.
    if ct.direct_invoice { return false; }
    ct.allocation_key == AllocationKey::Consumption
        || (ct.allocation_key == AllocationKey::CustomSplit
            && (ct.split_key_a == AllocationKey::Consumption
                || ct.split_key_b == AllocationKey::Consumption))
}

/// Prueft alle Punkte und liefert die Kennzahlen fuer das Protokoll.
pub fn run(db: &Db, property_id: i64, year: i32) -> (Vec<CheckItem>, Summary) {
    let mut items: Vec<CheckItem> = Vec::new();
    let mut sum = Summary::default();

    let prop: Option<Property> = db
        .list_properties()
        .ok()
        .and_then(|ps| ps.into_iter().find(|p| p.id == property_id));
    let units = db.list_units(property_id).unwrap_or_default();
    let cost_types = db.list_cost_types().unwrap_or_default();
    let stmts = crate::calc::calculate(db, property_id, year);
    let receipts = db.list_receipts(property_id, year).unwrap_or_default();

    sum.units = units.len();
    // Belegte Einheiten zaehlen, nicht Abrechnungen: bei Mieterwechsel im Jahr
    // hat eine Einheit zwei Abrechnungen.
    let mut belegt: std::collections::HashSet<i64> = std::collections::HashSet::new();
    for s in stmts.iter().filter(|s| !s.vacant) { belegt.insert(s.unit.id); }
    sum.occupied = belegt.len();
    sum.total_costs_cents = db.total_costs(property_id, year);
    sum.prepayments_cents = stmts
        .iter()
        .filter(|s| !s.vacant)
        .map(|s| s.prepayment_cents)
        .sum();
    sum.balance_cents = stmts
        .iter()
        .filter(|s| !s.vacant)
        .map(|s| s.balance_cents)
        .sum();
    sum.receipts = receipts.len();
    sum.tenants = units
        .iter()
        .map(|u| {
            db.list_tenant_periods(u.id)
                .unwrap_or_default()
                .into_iter()
                .filter(|t| crate::calc::months_occupied(t, year) > 0)
                .count()
        })
        .sum();

    // 1) Stammdaten
    let mut missing: Vec<&str> = Vec::new();
    if let Some(p) = &prop {
        if p.name.trim().is_empty() { missing.push("Objektname"); }
        if p.address.trim().is_empty() { missing.push("Objektadresse"); }
        if p.landlord_name.trim().is_empty() { missing.push("Vermieter"); }
        if p.landlord_address.trim().is_empty() { missing.push("Vermieter-Adresse"); }
        if p.landlord_iban.trim().is_empty() { missing.push("IBAN"); }
    }
    items.push(CheckItem {
        label: "Stammdaten & Briefkopf".into(),
        ok: prop.is_some() && missing.is_empty(),
        required: true,
        detail: if prop.is_none() {
            "Objekt nicht gefunden".into()
        } else if missing.is_empty() {
            "Name, Adresse, Briefkopf und Bankverbindung vorhanden".into()
        } else {
            format!("Fehlt: {}", missing.join(", "))
        },
    });

    // 2) Einheiten
    let area: f64 = units.iter().map(|u| u.area).sum();
    items.push(CheckItem {
        label: "Einheiten vorhanden".into(),
        ok: !units.is_empty(),
        required: true,
        detail: if units.is_empty() {
            "Keine Einheit angelegt".into()
        } else {
            format!("{} Einheit(en), zusammen {:.1} m²", units.len(), area)
        },
    });

    // 2b) Flaechen: ohne Flaeche werden flaechenbezogene Kosten nicht verteilt
    items.push(CheckItem {
        label: "Wohnflächen eingetragen".into(),
        ok: !units.is_empty() && area > 0.0,
        required: false,
        detail: if units.is_empty() {
            "Keine Einheit vorhanden".into()
        } else if area <= 0.0 {
            "Alle Einheiten haben 0 m² – Kosten nach 'Wohnfläche' würden gar nicht verteilt. \
             Bitte Flächen im Tab 'Einheiten & Mieter' eintragen.".into()
        } else {
            format!("Zusammen {:.1} m² – Flächen sind gesetzt", area)
        },
    });

    // 3) Mieter im Jahr
    items.push(CheckItem {
        label: "Mieter im Abrechnungsjahr".into(),
        ok: sum.occupied > 0,
        required: true,
        detail: if units.is_empty() {
            "Keine Einheiten vorhanden".into()
        } else if sum.occupied == 0 {
            "Keine Einheit hat im Jahr einen Mieter".into()
        } else {
            format!(
                "{} von {} Einheit(en) belegt, {} Mieterperiode(n)",
                sum.occupied, units.len(), sum.tenants
            )
        },
    });

    // 3b) Mieterwechsel im Jahr: je Mieter eine Teilabrechnung
    let mut wechsel: Vec<String> = Vec::new();
    for u in &units {
        let ps = db.tenant_periods_in_year(u.id, year);
        if ps.len() > 1 {
            wechsel.push(format!("{} ({} Mieter)", u.label, ps.len()));
        }
    }
    if !wechsel.is_empty() {
        items.push(CheckItem {
            label: "Mieterwechsel im Jahr".into(),
            ok: true,
            required: false,
            detail: format!(
                "Teilabrechnung je Mieter: {}. Kosten und Vorauszahlung sind nach Belegungstagen geteilt.",
                wechsel.join(", ")
            ),
        });
    }

    // 4) Kostenbeträge
    let with_amount = cost_types
        .iter()
        .filter(|ct| db.cost_entry(property_id, ct.id, year) != 0)
        .count();
    items.push(CheckItem {
        label: "Kostenbeträge erfasst".into(),
        ok: sum.total_costs_cents > 0,
        required: true,
        detail: if sum.total_costs_cents > 0 {
            format!(
                "{} Kostenart(en), Summe {}",
                with_amount,
                crate::models::euro(sum.total_costs_cents)
            )
        } else {
            "Noch keine Beträge im Tab 'Kostenarten' erfasst".into()
        },
    });

    // 4a) Betrag laut Rechnung je Einheit (2.1)
    let direct_types: Vec<&CostType> = cost_types.iter().filter(|ct| ct.direct_invoice).collect();
    if !direct_types.is_empty() {
        let mut fehlend: Vec<String> = Vec::new();
        let mut abweichung: Vec<String> = Vec::new();
        for ct in &direct_types {
            let sum = db.unit_cost_sum(property_id, ct.id, year);
            for u in units.iter().filter(|u| belegt.contains(&u.id)) {
                if db.unit_cost_entry(property_id, ct.id, year, u.id) <= 0 {
                    fehlend.push(format!("{} · {}", ct.name, u.label));
                }
            }
            let total = db.cost_entry(property_id, ct.id, year);
            if total != sum {
                abweichung.push(format!("{}: Gesamt {}, Einzelbeträge {}",
                    ct.name, crate::models::euro(total), crate::models::euro(sum)));
            }
        }
        let ok = fehlend.is_empty() && abweichung.is_empty();
        items.push(CheckItem {
            label: "Beträge laut Rechnung".into(),
            ok,
            required: false,
            detail: if ok {
                if direct_types.len() == 1 {
                    "1 Kostenart mit Einzelbeträgen je Einheit – alles erfasst".to_string()
                } else {
                    format!(
                        "{} Kostenarten mit Einzelbeträgen je Einheit – alles erfasst",
                        direct_types.len()
                    )
                }
            } else {
                let mut p: Vec<String> = Vec::new();
                if !fehlend.is_empty() {
                    p.push(format!("Ohne Betrag: {}", fehlend.iter().take(4).cloned().collect::<Vec<_>>().join(", ")));
                }
                p.extend(abweichung);
                p.join(" · ")
            },
        });
    }

    // 4c) CO2: Daten vorhanden, aber keine Kostenart als Brennstoff markiert
    if db.get_co2_data(property_id, year).is_some() {
        let marked: Vec<&CostType> = cost_types.iter().filter(|ct| ct.is_heating).collect();
        let mit_betrag: Vec<&CostType> = marked.iter().copied()
            .filter(|ct| db.cost_entry(property_id, ct.id, year) != 0).collect();
        items.push(CheckItem {
            label: "CO₂-Kostenarten".into(),
            ok: !marked.is_empty(),
            required: false,
            detail: if marked.is_empty() {
                "CO₂-Daten sind erfasst, aber keine Kostenart ist als 'Heizkosten (CO₂)' \
                 markiert – der CO₂-Anteil wird nirgends berechnet. Im Tab 'Kostenarten' \
                 beim '⋯' der Heizung/Warmwasser-Kostenart das Kennzeichen setzen."
                    .into()
            } else if mit_betrag.is_empty() {
                format!("Markiert: {} – für {} ist noch kein Betrag gebucht",
                    marked.iter().map(|c| c.name.clone()).collect::<Vec<_>>().join(", "), year)
            } else {
                format!("CO₂-Anteil auf: {}",
                    mit_betrag.iter().map(|c| c.name.clone()).collect::<Vec<_>>().join(", "))
            },
        });
    }

    // 4b) Unplausible (negative) Betraege
    let negative_kosten: Vec<String> = cost_types
        .iter()
        .filter_map(|ct| {
            let v = db.cost_entry(property_id, ct.id, year);
            if v < 0 { Some(format!("{} {}", ct.name, crate::models::euro(v))) } else { None }
        })
        .collect();
    let negative_vz: Vec<String> = stmts
        .iter()
        .filter(|s| !s.vacant && s.prepayment_cents < 0)
        .map(|s| format!("{} {}", s.unit.label, crate::models::euro(s.prepayment_cents)))
        .collect();
    items.push(CheckItem {
        label: "Beträge plausibel".into(),
        ok: negative_kosten.is_empty() && negative_vz.is_empty(),
        required: false,
        detail: if negative_kosten.is_empty() && negative_vz.is_empty() {
            "Keine negativen Kosten- oder Vorauszahlungsbeträge".into()
        } else {
            let mut p: Vec<String> = Vec::new();
            if !negative_kosten.is_empty() {
                p.push(format!("Negative Kosten: {}", negative_kosten.iter().take(3).cloned().collect::<Vec<_>>().join(", ")));
            }
            if !negative_vz.is_empty() {
                p.push(format!("Negative Vorauszahlung: {}", negative_vz.join(", ")));
            }
            p.join(" · ")
        },
    });

    // 5) Zählerstände – nur prüfen, wenn eine Verbrauchs-Kostenart gebucht ist
    let consumption_types: Vec<&CostType> = cost_types
        .iter()
        .filter(|ct| uses_consumption(ct) && db.cost_entry(property_id, ct.id, year) > 0)
        .collect();
    if consumption_types.is_empty() {
        items.push(CheckItem {
            label: "Zählerstände".into(),
            ok: true,
            required: false,
            detail: "Nicht erforderlich (keine Kostenart mit Verbrauchsschlüssel gebucht)".into(),
        });
    } else {
        let mut fehlend: Vec<String> = Vec::new();
        for ct in &consumption_types {
            // Je Einheit einmal pruefen (bei Mieterwechsel gaebe es zwei Abrechnungen)
            for u in units.iter().filter(|u| belegt.contains(&u.id)) {
                if db.total_consumption(u.id, ct.id, year) <= 0.0 {
                    fehlend.push(format!("{} · {}", ct.name, u.label));
                }
            }
        }
        let detail = if fehlend.is_empty() {
            format!(
                "Alle Stände für {} Verbrauchs-Kostenart(en) erfasst",
                consumption_types.len()
            )
        } else {
            let mut s = format!("Fehlt bei: {}", fehlend.iter().take(4).cloned().collect::<Vec<_>>().join("; "));
            if fehlend.len() > 4 {
                s.push_str(&format!(" … und {} weitere", fehlend.len() - 4));
            }
            s
        };
        items.push(CheckItem {
            label: "Zählerstände".into(),
            ok: fehlend.is_empty(),
            required: true,
            detail,
        });
    }

    // 5b) Wärmepumpe: Heizstrom getrennt nach Heizung und Warmwasser?
    let (ct_heiz, ct_warm) = crate::waermepumpe::find_strom_cost_types(&cost_types);
    let wp_unsplit: Vec<&CostType> = cost_types
        .iter()
        .filter(|ct| {
            let n = ct.name.to_lowercase();
            n.contains("wärmepumpe")
                && n.contains("strom")
                && !n.contains("heizung")
                && !n.contains("warmwasser")
                && db.cost_entry(property_id, ct.id, year) != 0
        })
        .collect();
    if !wp_unsplit.is_empty() {
        items.push(CheckItem {
            label: "Wärmepumpe: Strom getrennt abrechnen".into(),
            ok: false,
            required: false,
            detail: format!(
                "„{}“ steht als ein Betrag. Heizwärme und Warmwasser müssen getrennt                  abgerechnet werden (HeizkostenV). Kostenarten-Tab → Wärmepumpe → Vorlage,                  dann „Strom aufteilen…“.",
                wp_unsplit[0].name
            ),
        });
    } else if ct_heiz.is_some() && ct_warm.is_some() {
        // Getrennte Kostenarten: Aufteilung = 0 ist ein Zeichen für "noch nicht gemacht"
        let summe = db.cost_entry(property_id, ct_heiz.unwrap(), year)
            + db.cost_entry(property_id, ct_warm.unwrap(), year);
        items.push(CheckItem {
            label: "Wärmepumpe: Strom getrennt abrechnen".into(),
            ok: summe > 0,
            required: false,
            detail: if summe > 0 {
                format!("Heizung und Warmwasser getrennt, zusammen {}", crate::models::euro(summe))
            } else {
                "Kostenarten vorhanden, aber noch kein Betrag aufgeteilt                  (Kostenarten-Tab → Wärmepumpe → „Strom aufteilen…“)".into()
            },
        });
    }

    // 6) Vorauszahlungen
    items.push(CheckItem {
        label: "Vorauszahlungen erfasst".into(),
        ok: sum.prepayments_cents > 0,
        required: true,
        detail: if sum.prepayments_cents > 0 {
            format!(
                "{} Jahressumme(n), zusammen {}",
                stmts.iter().filter(|s| !s.vacant && s.prepayment_cents > 0).count(),
                crate::models::euro(sum.prepayments_cents)
            )
        } else {
            "Keine Vorauszahlung eingetragen – Saldo wäre reine Nachzahlung".into()
        },
    });

    // 7) Belege (optional)
    let ohne_ct = receipts.iter().filter(|r| r.cost_type_id.is_none()).count();
    let fehlend_datei = receipts
        .iter()
        .filter(|r| !Path::new(&r.stored_path).is_file())
        .count();
    let receips_ok = !receipts.is_empty() && ohne_ct == 0 && fehlend_datei == 0;
    items.push(CheckItem {
        label: "Belege abgelegt (optional)".into(),
        ok: receips_ok,
        required: false,
        detail: if receipts.is_empty() {
            "Keine Belege hinterlegt – für die Aufbewahrung empfehlenswert".into()
        } else if receips_ok {
            format!("{} Beleg(e), alle mit Kostenart", receipts.len())
        } else {
            let mut parts: Vec<String> = vec![format!("{} Beleg(e)", receipts.len())];
            if ohne_ct > 0 { parts.push(format!("{} ohne Kostenart", ohne_ct)); }
            if fehlend_datei > 0 { parts.push(format!("{} Datei(en) fehlen", fehlend_datei)); }
            parts.join(", ")
        },
    });

    // 8) Belegsummen gegen gebuchte Beträge
    let mut abweichungen: Vec<String> = Vec::new();
    for ct in &cost_types {
        let belege: i64 = receipts
            .iter()
            .filter(|r| r.cost_type_id == Some(ct.id))
            .map(|r| r.amount_cents)
            .sum();
        let gebucht = db.cost_entry(property_id, ct.id, year);
        if belege > 0 && gebucht > 0 && belege != gebucht {
            abweichungen.push(format!(
                "{}: Belege {} / gebucht {}",
                ct.name,
                crate::models::euro(belege),
                crate::models::euro(gebucht)
            ));
        }
    }
    items.push(CheckItem {
        label: "Belegsummen stimmen (optional)".into(),
        ok: abweichungen.is_empty(),
        required: false,
        detail: if abweichungen.is_empty() {
            "Keine Abweichung zwischen Belegen und gebuchten Beträgen".into()
        } else {
            abweichungen.iter().take(3).cloned().collect::<Vec<_>>().join("; ")
        },
    });

    // 9) Abschluss / Frist
    let closure = db.year_closure(property_id, year);
    let due = crate::deadlines::deadline_date(year);
    let days = (due - chrono::Local::now().date_naive()).num_days();
    items.push(CheckItem {
        label: "Abrechnung abgeschlossen".into(),
        ok: closure.is_some(),
        required: false,
        detail: match &closure {
            Some(c) => format!("Vermerkt am {}", c.closed_at),
            None => format!(
                "Noch offen – Frist {} ({} Tage)",
                due.format("%d.%m.%Y"),
                days
            ),
        },
    });

    (items, sum)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_db() -> Db {
        let name = format!("nk_check_{}_{}.db", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let p = std::env::temp_dir().join(name);
        Db::open(p.to_str().unwrap()).unwrap()
    }

    #[test]
    fn leeres_objekt_hat_offene_pflichtpunkte() {
        let db = tmp_db();
        let pid: i64 = db.conn.query_row(
            "INSERT INTO property (name) VALUES ('Test') RETURNING id", [], |r| r.get(0)).unwrap();
        let (items, sum) = run(&db, pid, 2025);
        assert!(Summary::open_required(&items) >= 3);
        assert!(!Summary::all_required_ok(&items));
        assert_eq!(sum.units, 0);
        assert_eq!(sum.total_costs_cents, 0);
    }

    #[test]
    fn vollstaendige_abrechnung_hat_keine_offenen_pflichtpunkte() {
        let db = tmp_db();
        let pid: i64 = db.conn.query_row(
            "INSERT INTO property (name, address, landlord_name, landlord_address, landlord_iban)
             VALUES ('Haus Test','Weg 1, 12345 Stadt','Meier','Weg 2, 12345 Stadt','DE00 1234')
             RETURNING id", [], |r| r.get(0)).unwrap();
        let uid: i64 = db.conn.query_row(
            "INSERT INTO unit (property_id, label, area) VALUES (?1,'Whg 1', 60) RETURNING id",
            rusqlite::params![pid], |r| r.get(0)).unwrap();
        db.conn.execute(
            "INSERT INTO tenant_period (unit_id, tenant_name, lease_start, persons)
             VALUES (?1,'Muster','2020-01-01',2)", rusqlite::params![uid]).unwrap();
        let cid: i64 = db.conn.query_row(
            "INSERT INTO cost_type (name, allocation_key) VALUES ('Grundsteuer','area') RETURNING id",
            [], |r| r.get(0)).unwrap();
        db.set_cost_entry(pid, cid, 2025, 120000).unwrap();
        db.set_prepayment(uid, 2025, 100000).unwrap();

        let (items, sum) = run(&db, pid, 2025);
        assert_eq!(Summary::open_required(&items), 0, "offen: {:?}",
            items.iter().filter(|i| i.required && !i.ok).map(|i| &i.label).collect::<Vec<_>>());
        assert!(Summary::all_required_ok(&items));
        assert_eq!(sum.units, 1);
        assert_eq!(sum.occupied, 1);
        assert_eq!(sum.total_costs_cents, 120000);
        assert_eq!(sum.prepayments_cents, 100000);
        assert_eq!(sum.balance_cents, 20000);
    }

    #[test]
    fn fehlende_zaehlerstaende_werden_erkannt() {
        let db = tmp_db();
        let pid: i64 = db.conn.query_row(
            "INSERT INTO property (name, address, landlord_name, landlord_address, landlord_iban)
             VALUES ('Haus','Weg 1, 12345 Stadt','Meier','Weg 2, 12345 Stadt','DE00')
             RETURNING id", [], |r| r.get(0)).unwrap();
        let uid: i64 = db.conn.query_row(
            "INSERT INTO unit (property_id, label) VALUES (?1,'Whg') RETURNING id",
            rusqlite::params![pid], |r| r.get(0)).unwrap();
        db.conn.execute(
            "INSERT INTO tenant_period (unit_id, tenant_name, lease_start) VALUES (?1,'Muster','2020-01-01')",
            rusqlite::params![uid]).unwrap();
        let cid: i64 = db.conn.query_row(
            "INSERT INTO cost_type (name, allocation_key) VALUES ('Wasser','consumption') RETURNING id",
            [], |r| r.get(0)).unwrap();
        db.set_cost_entry(pid, cid, 2025, 50000).unwrap();
        db.set_prepayment(uid, 2025, 40000).unwrap();

        let (items, _) = run(&db, pid, 2025);
        let zaehler = items.iter().find(|i| i.label == "Zählerstände").unwrap();
        assert!(!zaehler.ok);
        assert!(zaehler.detail.contains("Fehlt bei"));
    }
}
