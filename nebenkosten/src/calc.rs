use crate::db::Db;
use crate::models::*;
use std::collections::HashMap;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Line {
    pub cost_type_name: String,
    pub total_cents: i64,
    pub share_cents: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Statement {
    pub unit: Unit,
    pub tenant: Option<TenantPeriod>,
    pub lines: Vec<Line>,
    pub total_share_cents: i64,
    pub prepayment_cents: i64,
    pub balance_cents: i64,
    pub months_occupied: i32,
    pub vacant: bool,
    /// Belegte Tage dieser Periode im Jahr (bis 2.0.0 gerechnet mit Monaten).
    #[serde(default)]
    pub days_occupied: i32,
    /// ID der Mieterperiode; 0 = Leerstand ohne Mieter.
    #[serde(default)]
    pub period_id: i64,
    /// Objektkosten, die auf keinen Mieter entfallen (Vermieteranteil:
    /// Leerstand, nicht vermietete Flaechen wie Wirtschaftsgebaeude, nicht
    /// umlagefaehige Kosten, CO2-Vermieteranteil). Alle Abrechnungen eines
    /// Objekts tragen denselben Wert – die Zeilen selbst bleiben unveraendert.
    /// `#[serde(default)]`, damit alte Snapshots weiter lesbar sind.
    #[serde(default)]
    pub not_allocable_cents: i64,
}

pub use crate::models::{days_occupied, months_occupied, period_fractions};

fn weight_for_key(db: &Db, u: &Unit, t: Option<&TenantPeriod>, ct_id: i64, year: i32, key: AllocationKey) -> f64 {
    let persons = t.map(|x| x.persons as f64).unwrap_or(1.0);
    match key {
        AllocationKey::Area => u.area,
        AllocationKey::Persons => persons,
        AllocationKey::Units => 1.0,
        AllocationKey::Consumption => db.total_consumption(u.id, ct_id, year),
        AllocationKey::Days => t.map(|x| days_occupied(x, year) as f64).unwrap_or(0.0),
        AllocationKey::AreaXPersons => u.area * persons,
        AllocationKey::CustomSplit => 0.0,
        AllocationKey::AreaShare => 0.0,
    }
}

pub fn calculate(db: &Db, property_id: i64, year: i32) -> Vec<Statement> {
    let units = db.list_units(property_id).unwrap_or_default();
    let cost_types = db.list_cost_types().unwrap_or_default();

    // Alle Mieterperioden je Einheit in diesem Jahr (fuer die Teilabrechnung
    // bei Mieterwechsel: jeder Mieter bekommt seine eigene Abrechnung).
    let unit_periods: HashMap<i64, Vec<TenantPeriod>> = units
        .iter()
        .map(|u| (u.id, db.tenant_periods_in_year(u.id, year)))
        .collect();

    // Verteilt wird weiterhin auf die Einheit; fuer die Schluessel "Personen"
    // und "Flaeche x Personen" zaehlt der Mieter mit den meisten Tagen im Jahr.
    let active: Vec<(Unit, Option<TenantPeriod>, i32)> = units
        .into_iter()
        .map(|u| {
            let ps = unit_periods.get(&u.id).cloned().unwrap_or_default();
            let main = ps.iter()
                .max_by_key(|p| days_occupied(p, year))
                .cloned();
            let m = ps.iter().map(|p| months_occupied(p, year)).sum::<i32>().clamp(0, 12);
            (u, main, m)
        })
        .collect();

    let occupied: Vec<&(Unit, Option<TenantPeriod>, i32)> =
        active.iter().filter(|(_, _, m)| *m > 0).collect();

    let mut prepayments: HashMap<i64, i64> = HashMap::new();
    for (u, _, _) in &active {
        prepayments.insert(u.id, db.prepayment(u.id, year));
    }

    let mut shares: HashMap<i64, Vec<Line>> = HashMap::new();
    for (u, _, _) in &active {
        shares.insert(u.id, Vec::new());
    }

    // Property-Gesamtflaeche fuer den Schluessel "Anteil Bezugsflaeche" ermitteln
    let property_total_area = db.list_properties().unwrap_or_default()
        .into_iter()
        .find(|p| p.id == property_id)
        .map(|p| p.total_area)
        .unwrap_or(0.0);

    // Flaeche aller Einheiten – Rueckfall, falls die Gebaeudeflaeche leer ist
    let units_area: f64 = db.list_units(property_id).unwrap_or_default()
        .iter().map(|u| u.area).sum();

    for ct in &cost_types {
        let total = db.cost_entry(property_id, ct.id, year);
        if total == 0 { continue; }

        // 2.1: Nur Kostenarten, die als Brennstoffkosten (Heizung/Warmwasser aus
        // Oel, Gas, Fernwaerme ...) markiert sind, bekommen den CO2-Anteil.
        // Fruehere Versionen leiteten das aus dem Verteilerschluessel ab - dadurch
        // bekamen auch Wasser und Waermepumpen-Strom einen CO2-Block.
        let is_heating_cost = ct.is_heating;

        // 1. Zuerst die vollen Heizkosten (oder normalen Kosten) auf die Mieter verteilen.
        //    "Laut Rechnung" (2.1) umgeht die Verteilung ganz: der Betrag steht je
        //    Einheit in der Rechnung.
        if ct.direct_invoice {
            distribute_direct(db, property_id, &occupied, ct, year, &mut shares);
            continue;
        }
        if ct.allocation_key == AllocationKey::CustomSplit {
            distribute_split(db, &occupied, ct, total, year, &mut shares);
        } else {
            distribute_simple(db, &occupied, ct, total, year, &mut shares, property_total_area);
        }

        // 2. Bei Heizkosten: CO2-Anteil transparent aufsplitten
        if is_heating_cost {
            if let Some(co2_data) = db.get_co2_data(property_id, year) {
                let total_share_sum: i64 = shares.values()
                    .flatten()
                    .filter(|l| l.cost_type_name.starts_with(&ct.name))
                    .map(|l| l.share_cents)
                    .sum();

                if total_share_sum > 0 {
                    for (u, _, _) in &occupied {
                        // CO2-Einstufung gilt fuer das ganze Gebaeude (Gebaeudeflaeche)
                        let res = crate::co2::calculate(&co2_data, units_area);

                        if let Some(lines) = shares.get_mut(&u.id) {
                            if let Some(line) = lines.iter_mut().find(|l| l.cost_type_name.starts_with(&ct.name)) {
                                // 1. Anteil dieser Einheit an den gesamten CO2-Kosten
                                let unit_co2_total_cents = (res.total_cost_eur * 100.0 * (line.share_cents as f64 / total_share_sum as f64)).round() as i64;
                                let unit_co2_landlord_cents = (unit_co2_total_cents as f64 * (res.landlord_pct / 100.0)).round() as i64;
                                let unit_co2_tenant_cents = unit_co2_total_cents - unit_co2_landlord_cents;

                                // 2. Basis-Heizkosten berechnen (Heizkosten ohne CO2).
                                // 2.1: genau den CO2-Betrag dieser Einheit abziehen.
                                // Vorher wurde proportional gekürzt – dadurch ergaben
                                // die Zeilen zusammen mehr als die Kostenart
                                // (CO2 wurde faktisch doppelt berechnet).
                                let base_share = (line.share_cents - unit_co2_total_cents).max(0);
                                line.total_cents -= unit_co2_total_cents;
                                line.share_cents = base_share;

                                // 3. CO2-Anteil als eigene Position hinzufügen
                                lines.push(Line {
                                    cost_type_name: format!("{} (CO2-Anteil)", ct.name),
                                    total_cents: unit_co2_total_cents,
                                    share_cents: unit_co2_tenant_cents,
                                });

                                // 4. Info-Zeile für den Vermieteranteil
                                lines.push(Line {
                                    cost_type_name: "Info: CO2-Vermieteranteil (wird vom Vermieter getragen)".to_string(),
                                    total_cents: unit_co2_landlord_cents,
                                    share_cents: 0,
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    // Eine Abrechnung je Mieterperiode: Die Jahresanteile der Einheit werden
    // nach Belegungstagen auf die Perioden aufgeteilt. Wohnte in einem Jahr nur
    // ein Mieter, bleibt es bei genau einer Abrechnung mit vollem Anteil.
    let mut out: Vec<Statement> = Vec::new();
    for (unit, _, _) in &active {
        let unit_lines = shares.remove(&unit.id).unwrap_or_default();
        let ps = unit_periods.get(&unit.id).cloned().unwrap_or_default();

        if ps.is_empty() {
            // Leerstand: wie bisher eine Zeile ohne Kostenanteil.
            let prepayment = *prepayments.get(&unit.id).unwrap_or(&0);
            out.push(Statement {
                unit: unit.clone(), tenant: None, lines: Vec::new(),
                total_share_cents: 0,
                prepayment_cents: prepayment,
                balance_cents: -prepayment,
                months_occupied: 0, days_occupied: 0, period_id: 0,
                vacant: true,
                not_allocable_cents: 0,
            });
            continue;
        }

        let fracs = period_fractions(&ps, year);
        let effective = db.effective_period_prepayments(unit.id, year);
        for (i, p) in ps.iter().enumerate() {
            let frac = fracs.get(i).copied().unwrap_or(0.0);
            let days = days_occupied(p, year);
            let months = months_occupied(p, year);

            let mut lines = unit_lines.clone();
            for l in lines.iter_mut() {
                l.share_cents = (l.share_cents as f64 * frac).round() as i64;
            }
            let total_share: i64 = lines.iter().map(|l| l.share_cents).sum();
            let prepayment = effective.iter()
                .find(|(ep, _, _)| ep.id == p.id)
                .map(|(_, c, _)| *c)
                .unwrap_or(0);
            out.push(Statement {
                unit: unit.clone(),
                tenant: Some(p.clone()),
                lines,
                total_share_cents: total_share,
                prepayment_cents: prepayment,
                balance_cents: total_share - prepayment,
                months_occupied: months,
                days_occupied: days,
                period_id: p.id,
                vacant: days == 0,
                not_allocable_cents: 0,
            });
        }
    }

    // Objektkosten, die kein Mieter traegt = Vermieteranteil. Bewusst nicht in
    // den Zeilen, sondern als Kennzahl: so bleibt die Abrechnung unveraendert
    // und trotzdem erklaerbar, warum Mieteranteil < Objektkosten ist.
    let object_costs = db.total_costs(property_id, year);
    let allocated: i64 = out.iter().map(|s| s.total_share_cents).sum();
    let not_allocable = object_costs - allocated;
    if not_allocable != 0 {
        for s in out.iter_mut() {
            s.not_allocable_cents = not_allocable;
        }
    }
    out
}

/// 2.1: Kostenart "laut Rechnung" - der Betrag steht je Einheit in der
/// Rechnung (z. B. Müll für jede Wohnung einzeln). Hier wird nichts verteilt:
/// jede belegte Einheit bekommt genau ihren Rechnungsbetrag. Einheiten ohne
/// Betrag erhalten keine Zeile (Hinweis im Prüfprotokoll), Leerstand bleibt
/// beim Vermieter.
fn distribute_direct(
    db: &Db,
    property_id: i64,
    occupied: &[&(Unit, Option<TenantPeriod>, i32)],
    ct: &CostType,
    year: i32,
    shares: &mut HashMap<i64, Vec<Line>>,
) {
    if occupied.is_empty() { return; }
    let entries = db.list_unit_costs(property_id, ct.id, year);
    // "(laut Rechnung)" nur anhängen, wenn der Name es nicht schon sagt - die
    // Kostenart darf frei benannt werden (z. B. "Müll laut Rechnung").
    let label = if ct.name.to_lowercase().contains("laut rechnung") {
        ct.name.clone()
    } else {
        format!("{} (laut Rechnung)", ct.name)
    };
    for (u, _, _) in occupied {
        let cents = entries.iter()
            .find(|(id, _)| *id == u.id)
            .map(|(_, c)| *c)
            .unwrap_or(0);
        if cents <= 0 { continue; }
        shares.entry(u.id).or_default().push(Line {
            cost_type_name: label.clone(),
            total_cents: cents,
            share_cents: cents,
        });
    }
}

fn distribute_simple(
    db: &Db,
    occupied: &[&(Unit, Option<TenantPeriod>, i32)],
    ct: &CostType,
    total: i64,
    year: i32,
    shares: &mut HashMap<i64, Vec<Line>>,
    property_total_area: f64,
) {
    if occupied.is_empty() { return; }

    // === Sonderfall: Anteil an Bezugsflaeche ===
    if ct.allocation_key == AllocationKey::AreaShare {
        let reference = if ct.reference_area > 0.0 {
            ct.reference_area
        } else if property_total_area > 0.0 {
            property_total_area
        } else {
            occupied.iter().map(|(u, _, _)| u.area).sum()
        };
        if reference <= 0.0 { return; }

        let sum_areas: f64 = occupied.iter().map(|(u, _, _)| u.area).sum();

        let mut calc: Vec<(i64, i64)> = Vec::new();
        let mut sum_calc: i64 = 0;
        for (u, _, _) in occupied {
            let share = (total as f64 * u.area / reference).round() as i64;
            calc.push((u.id, share));
            sum_calc += share;
        }

        let expected = (total as f64 * sum_areas / reference).round() as i64;
        let diff = expected - sum_calc;
        if diff != 0 && !calc.is_empty() {
            if let Some(idx) = calc.iter().enumerate()
                .max_by_key(|(_, (_, s))| *s)
                .map(|(i, _)| i)
            {
                calc[idx].1 += diff;
            }
        }

        let label = format!(
            "{} ({:.0} m² / {:.0} m² Bezug)",
            ct.name, sum_areas, reference
        );
        for (uid, share) in calc {
            shares.entry(uid).or_default().push(Line {
                cost_type_name: label.clone(),
                total_cents: total,
                share_cents: share,
            });
        }
        return;
    }

    // === Normale Schluessel ===
    let mut weights: Vec<(i64, f64)> = Vec::new();
    for (u, t, _) in occupied {
        let w = weight_for_key(db, u, t.as_ref(), ct.id, year, ct.allocation_key);
        weights.push((u.id, w.max(0.0)));
    }
    let sum: f64 = weights.iter().map(|(_, w)| *w).sum();
    if sum <= 0.0 { return; }

    let mut calc: Vec<(i64, i64)> = Vec::new();
    let mut sum_calc: i64 = 0;
    for (uid, w) in &weights {
        let share = (total as f64 * *w / sum).round() as i64;
        calc.push((*uid, share));
        sum_calc += share;
    }

    let diff = total - sum_calc;
    if diff != 0 && !calc.is_empty() {
        if let Some(max_idx) = calc.iter().enumerate()
            .max_by_key(|(_, (_, s))| *s)
            .map(|(i, _)| i)
        {
            calc[max_idx].1 += diff;
        }
    }

    for (uid, share) in calc {
        shares.entry(uid).or_default().push(Line {
            cost_type_name: ct.name.clone(),
            total_cents: total,
            share_cents: share,
        });
    }
}

fn distribute_split(
    db: &Db,
    occupied: &[&(Unit, Option<TenantPeriod>, i32)],
    ct: &CostType,
    total: i64,
    year: i32,
    shares: &mut HashMap<i64, Vec<Line>>,
) {
    if occupied.is_empty() { return; }
    // 2.1: 0 % ist erlaubt - damit lässt sich "100 % nach Warmwasserzähler"
    // einstellen (z. B. Brauchwasser-Wärmepumpe ohne Heizanteil).
    let pct_a = ct.share_pct.clamp(0, 100) as f64 / 100.0;
    let part_a = (total as f64 * pct_a).round() as i64;
    let part_b = total - part_a;

    let wa: Vec<(i64, f64)> = occupied.iter()
        .map(|(u, t, _)| (u.id, weight_for_key(db, u, t.as_ref(), ct.id, year, ct.split_key_a).max(0.0)))
        .collect();
    let wb: Vec<(i64, f64)> = occupied.iter()
        .map(|(u, t, _)| (u.id, weight_for_key(db, u, t.as_ref(), ct.id, year, ct.split_key_b).max(0.0)))
        .collect();
    let sum_a: f64 = wa.iter().map(|(_, w)| *w).sum();
    let sum_b: f64 = wb.iter().map(|(_, w)| *w).sum();

    let desc = format!(
        "{} ({}% {} / {}% {})",
        ct.name,
        ct.share_pct,
        ct.split_key_a.short_label(),
        100 - ct.share_pct,
        ct.split_key_b.short_label()
    );

    let mut calc: Vec<(i64, i64)> = Vec::new();
    let mut sum_calc: i64 = 0;
    for (u, _, _) in occupied {
        let wav = wa.iter().find(|(id, _)| *id == u.id).map(|(_, w)| *w).unwrap_or(0.0);
        let wbv = wb.iter().find(|(id, _)| *id == u.id).map(|(_, w)| *w).unwrap_or(0.0);
        let share_a = if sum_a > 0.0 { (part_a as f64 * wav / sum_a).round() as i64 } else { 0 };
        let share_b = if sum_b > 0.0 { (part_b as f64 * wbv / sum_b).round() as i64 } else { 0 };
        let s = share_a + share_b;
        calc.push((u.id, s));
        sum_calc += s;
    }

    let diff = total - sum_calc;
    if diff != 0 && !calc.is_empty() {
        if let Some(max_idx) = calc.iter().enumerate()
            .max_by_key(|(_, (_, s))| *s)
            .map(|(i, _)| i)
        {
            calc[max_idx].1 += diff;
        }
    }

    for (uid, share) in calc {
        shares.entry(uid).or_default().push(Line {
            cost_type_name: desc.clone(),
            total_cents: total,
            share_cents: share,
        });
    }
}

pub fn suggest_monthly(total_share_cents: i64) -> i64 {
    ((total_share_cents + 12 * 100 - 1) / (12 * 100) * 100).max(0)
}

pub fn collect_warnings(db: &Db, property_id: i64, year: i32) -> Vec<String> {
    let mut warnings = Vec::new();
    let units = db.list_units(property_id).unwrap_or_default();
    let cost_types = db.list_cost_types().unwrap_or_default();

    if let Some(p) = db.list_properties().ok().and_then(|ps| ps.into_iter().find(|x| x.id == property_id)) {
        if p.name.trim().is_empty() {
            warnings.push("Objekt hat keinen Namen.".to_string());
        }
        if p.landlord_name.trim().is_empty() {
            warnings.push("Vermieter-Name ist leer (erscheint im PDF-Briefkopf).".to_string());
        }
    }

    for ct in &cost_types {
        let total = db.cost_entry(property_id, ct.id, year);
        if total == 0 { continue; }

        let uses_consumption = ct.allocation_key == AllocationKey::Consumption
            || (ct.allocation_key == AllocationKey::CustomSplit
                && (ct.split_key_a == AllocationKey::Consumption || ct.split_key_b == AllocationKey::Consumption));

        if uses_consumption {
            let mut has_readings = false;
            for u in &units {
                if db.total_consumption(u.id, ct.id, year) > 0.0 { has_readings = true; break; }
            }
            if !has_readings {
                warnings.push(format!(
                    "Kostenart '{}' hat {}, aber keine Zählerstände für {}.",
                    ct.name, crate::models::euro(total), year
                ));
            }
        }
    }

    for u in &units {
        if db.active_tenant(u.id, year).is_none() {
            warnings.push(format!(
                "Einheit '{}' hat keinen Mieter im Jahr {}. Wird als Leerstand behandelt.",
                u.label, year
            ));
        }
    }

    for u in &units {
        if let Ok(ps) = db.list_tenant_periods(u.id) {
            for t in ps {
                if t.tenant_name.trim().is_empty() {
                    warnings.push(format!("Einheit '{}': Mieter ohne Namen.", u.label));
                }
            }
        }
    }

    // Belege (Rechnungen/Scans)
    if let Ok(receipts) = db.list_receipts(property_id, year) {
        let ohne = receipts.iter().filter(|r| r.cost_type_id.is_none()).count();
        let fehlend = receipts
            .iter()
            .filter(|r| !std::path::Path::new(&r.stored_path).is_file())
            .count();
        if ohne > 0 {
            warnings.push(format!(
                "{} Beleg(e) ohne Kostenart – sie landen im ZIP unter 'Ohne Zuordnung'.",
                ohne
            ));
        }
        if fehlend > 0 {
            warnings.push(format!(
                "{} Belegdatei(en) fehlen auf der Festplatte und werden nicht ins ZIP gepackt.",
                fehlend
            ));
        }
        // Belegsumme gegen gebuchten Betrag
        for ct in &cost_types {
            let summe: i64 = receipts
                .iter()
                .filter(|r| r.cost_type_id == Some(ct.id))
                .map(|r| r.amount_cents)
                .sum();
            let gebucht = db.cost_entry(property_id, ct.id, year);
            if summe > 0 && gebucht > 0 && summe != gebucht {
                warnings.push(format!(
                    "Kostenart '{}': Belege {}, gebucht {}.",
                    ct.name,
                    crate::models::euro(summe),
                    crate::models::euro(gebucht)
                ));
            }
        }
    }
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mieterwechsel zum 01.07.: beide Mieter bekommen eine eigene Abrechnung,
    /// die Kosten der Einheit werden nach Belegungstagen geteilt (181/184 Tage
    /// im Jahr 2025) und die Jahresvorauszahlung ebenfalls.
    #[test]
    fn mieterwechsel_im_jahr_ergibt_zwei_teilabrechnungen() {
        let mut db = Db::open_in_memory().unwrap();
        let pid = db.insert_property_for_test("Haus");
        let cid = db.insert_cost_type_for_test("Grundsteuer");
        let uid = db.insert_unit_for_test(pid, "EG", 80.0);
        db.conn.execute(
            "INSERT INTO tenant_period (unit_id, tenant_name, lease_start, lease_end, persons) \
             VALUES (?1,'Altmieter','2025-01-01','2025-06-30',2)",
            rusqlite::params![uid]).unwrap();
        db.conn.execute(
            "INSERT INTO tenant_period (unit_id, tenant_name, lease_start, persons) \
             VALUES (?1,'Neumieter','2025-07-01',2)",
            rusqlite::params![uid]).unwrap();
        db.set_cost_entry(pid, cid, 2025, 100_000).unwrap();   // 1.000,00 EUR
        db.set_prepayment(uid, 2025, 120_000).unwrap();       // 1.200,00 EUR / Jahr

        let stmts = calculate(&db, pid, 2025);
        assert_eq!(stmts.len(), 2, "je Mieter eine Abrechnung");
        assert_eq!(stmts[0].tenant.as_ref().unwrap().tenant_name, "Altmieter");
        assert_eq!(stmts[1].tenant.as_ref().unwrap().tenant_name, "Neumieter");
        assert!(stmts.iter().all(|s| !s.vacant));

        assert_eq!(stmts[0].days_occupied, 181);
        assert_eq!(stmts[1].days_occupied, 184);

        // Volle Jahr vermietet -> alles beim Mieter, nichts beim Vermieter
        let share_sum: i64 = stmts.iter().map(|s| s.total_share_cents).sum();
        assert_eq!(share_sum, 100_000);
        assert_eq!(stmts[0].total_share_cents, 49_589);
        assert_eq!(stmts[1].total_share_cents, 50_411);
        assert_eq!(stmts[0].not_allocable_cents, 0);

        // Vorauszahlung 1.200,00 EUR wird genauso geteilt
        let pre_sum: i64 = stmts.iter().map(|s| s.prepayment_cents).sum();
        assert_eq!(pre_sum, 120_000);
        assert_eq!(stmts[0].prepayment_cents, 59_507);
        assert_eq!(stmts[1].prepayment_cents, 60_493);
        assert_eq!(stmts[0].balance_cents, 49_589 - 59_507);
    }

    /// Eigene Vorauszahlung je Mieterperiode hat Vorrang vor der Aufteilung.
    #[test]
    fn eigene_vorauszahlung_je_periode_hat_vorrang() {
        let mut db = Db::open_in_memory().unwrap();
        let pid = db.insert_property_for_test("Haus");
        let cid = db.insert_cost_type_for_test("Grundsteuer");
        let uid = db.insert_unit_for_test(pid, "EG", 80.0);
        db.conn.execute(
            "INSERT INTO tenant_period (unit_id, tenant_name, lease_start, lease_end, persons) \
             VALUES (?1,'Altmieter','2025-01-01','2025-06-30',2)",
            rusqlite::params![uid]).unwrap();
        db.conn.execute(
            "INSERT INTO tenant_period (unit_id, tenant_name, lease_start, persons) \
             VALUES (?1,'Neumieter','2025-07-01',2)",
            rusqlite::params![uid]).unwrap();
        db.set_cost_entry(pid, cid, 2025, 100_000).unwrap();
        db.set_prepayment(uid, 2025, 120_000).unwrap();
        let first = db.tenant_periods_in_year(uid, 2025)[0].id;
        db.set_period_prepayment(first, 2025, 90_000).unwrap();

        let stmts = calculate(&db, pid, 2025);
        assert_eq!(stmts[0].prepayment_cents, 90_000, "eigene Zeile zaehlt");
        // Die andere Periode nimmt weiter den Tagesanteil der Jahresvorauszahlung
        assert_eq!(stmts[1].prepayment_cents, 60_493);
        // 0 loescht den Eintrag wieder -> Aufteilung greift erneut
        db.set_period_prepayment(first, 2025, 0).unwrap();
        let stmts = calculate(&db, pid, 2025);
        assert_eq!(stmts[0].prepayment_cents, 59_507);
    }

    /// Ein Mieter, der nur das halbe Jahr da war: er traegt seinen Zeitanteil,
    /// der Rest der Objektkosten bleibt Vermieteranteil (Leerstand).
    #[test]
    fn halbes_jahr_miete_laesst_rest_beim_vermieter() {
        let mut db = Db::open_in_memory().unwrap();
        let pid = db.insert_property_for_test("Haus");
        let cid = db.insert_cost_type_for_test("Grundsteuer");
        let uid = db.insert_unit_for_test(pid, "EG", 80.0);
        db.conn.execute(
            "INSERT INTO tenant_period (unit_id, tenant_name, lease_start, lease_end, persons) \
             VALUES (?1,'Kurzmieter','2025-01-01','2025-06-30',2)",
            rusqlite::params![uid]).unwrap();
        db.set_cost_entry(pid, cid, 2025, 100_000).unwrap();

        let stmts = calculate(&db, pid, 2025);
        assert_eq!(stmts.len(), 1);
        assert_eq!(stmts[0].total_share_cents, 49_589);     // 181 von 365 Tagen
        assert_eq!(stmts[0].not_allocable_cents, 50_411);  // Rest = Vermieter
    }

    /// Zwei Einheiten, ein Mieterwechsel in einer: die andere Einheit bekommt
    /// nichts von der Aufteilung mit, ihre Abrechnung bleibt voll.
    #[test]
    fn mieterwechsel_veraendert_nachbareinheit_nicht() {
        let mut db = Db::open_in_memory().unwrap();
        let pid = db.insert_property_for_test("Haus");
        let cid = db.insert_cost_type_for_test("Grundsteuer");
        let u1 = db.insert_unit_for_test(pid, "EG", 50.0);
        let u2 = db.insert_unit_for_test(pid, "OG", 50.0);
        for (uid, name, start, end) in [
            (u1, "Alt", "2025-01-01", Some("2025-06-30")),
            (u1, "Neu", "2025-07-01", None),
            (u2, "Dauer", "2025-01-01", None),
        ] {
            db.conn.execute(
                "INSERT INTO tenant_period (unit_id, tenant_name, lease_start, lease_end, persons) VALUES (?1,?2,?3,?4,2)",
                rusqlite::params![uid, name, start, end]).unwrap();
        }
        db.set_cost_entry(pid, cid, 2025, 100_000).unwrap();

        let stmts = calculate(&db, pid, 2025);
        assert_eq!(stmts.len(), 3);
        let og = stmts.iter().find(|s| s.unit.id == u2).unwrap();
        assert_eq!(og.total_share_cents, 50_000, "Nachbareinheit bleibt bei 50 %");
        let eg_sum: i64 = stmts.iter().filter(|s| s.unit.id == u1).map(|s| s.total_share_cents).sum();
        assert_eq!(eg_sum, 50_000, "beide Mieter der EG zusammen 50 %");
    }

    /// Sonderfall wie eine ehemalige Gaertnerei: das Gebaeude hat 114 m2, davon
    /// sind nur 48,53 m2 vermietet (Rest Wirtschaftsgebaeude ohne Wasser/Heizung).
    /// Flaechenkosten laufen ueber die Bezugsflaeche 114 m2, der Rest ist
    /// Vermieteranteil – die Zeilen des Mieters bleiben unveraendert.
    #[test]
    fn vermieteranteil_ist_objektkosten_minus_mieteranteil() {
        let mut db = Db::open_in_memory().unwrap();
        let pid = db.insert_property_for_test("Gaertnerei Musterstadt");
        db.conn.execute("UPDATE property SET total_area = 114.0 WHERE id = ?1",
            rusqlite::params![pid]).unwrap();
        let cid = db.insert_cost_type_for_test("Grundsteuer");
        db.conn.execute(
            "UPDATE cost_type SET allocation_key = 'area_share', reference_area = 114.0 WHERE id = ?1",
            rusqlite::params![cid]).unwrap();
        let uid = db.insert_unit_for_test(pid, "Wohnung", 48.53);
        db.conn.execute(
            "INSERT INTO tenant_period (unit_id, tenant_name, lease_start, persons) VALUES (?1,'Familie Huber','2025-01-01',1)",
            rusqlite::params![uid]).unwrap();
        db.set_cost_entry(pid, cid, 2025, 120_000).unwrap();

        let stmts = calculate(&db, pid, 2025);
        assert_eq!(stmts.len(), 1);
        let st = &stmts[0];

        // 1200,00 EUR * 48,53 / 114 = 510,84 EUR
        assert_eq!(st.total_share_cents, 51_084);
        // 1200,00 - 510,84 = 689,16 EUR traegt der Vermieter
        assert_eq!(st.not_allocable_cents, 68_916);
        assert_eq!(st.total_share_cents + st.not_allocable_cents, 120_000);
    }

    /// Ohne nicht umlagefaehige Kosten bleibt die Kennzahl 0 – dann zeigt die
    /// Oberflaeche keinen zusaetzlichen Hinweis.
    #[test]
    fn ohne_vermieteranteil_ist_die_kennzahl_null() {
        let mut db = Db::open_in_memory().unwrap();
        let pid = db.insert_property_for_test("Haus");
        let cid = db.insert_cost_type_for_test("Grundsteuer");
        let uid = db.insert_unit_for_test(pid, "EG", 50.0);
        db.conn.execute(
            "INSERT INTO tenant_period (unit_id, tenant_name, lease_start, persons) VALUES (?1,'M. Schuster','2025-01-01',2)",
            rusqlite::params![uid]).unwrap();
        db.set_cost_entry(pid, cid, 2025, 10_000).unwrap();

        let stmts = calculate(&db, pid, 2025);
        assert_eq!(stmts[0].total_share_cents, 10_000);
        assert_eq!(stmts[0].not_allocable_cents, 0);
    }

    /// CO2-Einstufung gilt fuer das GEBaeUDE (Gebaeudeflaeche), nicht fuer die
    /// einzelne Wohnung. Frueher rechnete die Abrechnung mit der Wohnflaeche und
    /// kam auf Stufe 10 (95 % Vermieteranteil), waehrend der CO2-Tab 30 % zeigte.
    #[test]
    fn co2_einstufung_gilt_fuer_das_gebaeude() {
        use crate::models::{AllocationKey, Co2Data, MeterReading};

        let mut db = Db::open_in_memory().unwrap();
        let pid = db.insert_property_for_test("Haus");
        db.conn.execute("UPDATE property SET total_area = 140.0 WHERE id = ?1",
            rusqlite::params![pid]).unwrap();

        // Heizkosten mit Verbrauchsschluessel (zaehlt als Heizkosten -> CO2)
        let cid = db.insert_cost_type_for_test("Heizung");
        db.conn.execute(
            "UPDATE cost_type SET allocation_key = 'consumption', is_heating = 1 WHERE id = ?1",
            rusqlite::params![cid]).unwrap();

        let u1 = db.insert_unit_for_test(pid, "EG", 80.0);
        let u2 = db.insert_unit_for_test(pid, "OG", 60.0);
        for (u, end) in [(u1, 1_200.0), (u2, 800.0)] {
            db.conn.execute(
                "INSERT INTO tenant_period (unit_id, tenant_name, lease_start, persons) VALUES (?1,'Mieter','2025-01-01',2)",
                rusqlite::params![u]).unwrap();
            db.set_meter_reading(&MeterReading {
                id: 0, unit_id: u, cost_type_id: cid, year: 2025,
                meter_number: "HZ-1".into(), start_value: 0.0, end_value: end,
            }).unwrap();
        }
        db.set_cost_entry(pid, cid, 2025, 200_000).unwrap(); // 2.000,00 EUR

        // Erdgas: 18.720 kWh -> 3.395,7 kg CO2; / 140 m2 = 24,3 -> Stufe 4 (30 % Vermieter)
        let data = Co2Data {
            property_id: pid, year: 2025,
            energy_kwh: 18_720.0, conversion_factor: 0.903,
            emission_factor: 0.20088, co2_price_eur_per_t: 45.0,
            building_area_m2: 140.0, ..Default::default()
        };
        db.save_co2_data(&data).unwrap();
        let erwartet = crate::co2::calculate(&data, 0.0);
        assert_eq!(erwartet.stufe, 4);
        assert_eq!(erwartet.landlord_pct, 30.0);

        let stmts = calculate(&db, pid, 2025);
        assert_eq!(stmts.len(), 2);
        for st in &stmts {
            let line = st.lines.iter()
                .find(|l| l.cost_type_name.starts_with("Heizung (CO2-Anteil)"))
                .expect("CO2-Zeile vorhanden");
            assert!(line.total_cents > 0);
            let mieter_pct = line.share_cents as f64 / line.total_cents as f64 * 100.0;
            assert!((mieter_pct - erwartet.tenant_pct).abs() < 0.5,
                "Mieteranteil {:.1} % je Wohnung, erwartet {:.1} % (Einheit {})",
                mieter_pct, erwartet.tenant_pct, st.unit.label);
        }
        let _ = AllocationKey::Consumption;
    }

    /// 2.1: Müll kommt als eigene Rechnung pro Wohnung – dann wird nichts
    /// verteilt, jede Einheit trägt genau ihren Rechnungsbetrag.
    #[test]
    fn muell_laut_rechnung_je_einheit() {
        let mut db = Db::open_in_memory().unwrap();
        let pid = db.insert_property_for_test("Haus");
        let cid = db.save_cost_type(&CostType {
            id: 0, name: "Müll".into(), betrkv_number: 8,
            allocation_key: AllocationKey::Persons, share_pct: 0,
            split_key_a: AllocationKey::Area, split_key_b: AllocationKey::Consumption,
            reference_area: 0.0, is_heating: false, direct_invoice: true,
        }).unwrap();

        let mut units = Vec::new();
        for label in ["EG", "OG", "DG"] {
            let uid = db.insert_unit_for_test(pid, label, 50.0);
            db.conn.execute(
                "INSERT INTO tenant_period (unit_id, tenant_name, lease_start, persons) \
                 VALUES (?1,'Mieter','2025-01-01',2)",
                rusqlite::params![uid]).unwrap();
            units.push(uid);
        }
        for (uid, cents) in units.iter().zip([12_000i64, 14_000, 16_000]) {
            db.set_unit_cost_entry(pid, cid, 2025, *uid, cents).unwrap();
        }
        // Gesamtbetrag ist automatisch die Summe der Einzelrechnungen.
        assert_eq!(db.cost_entry(pid, cid, 2025), 42_000);

        let stmts = calculate(&db, pid, 2025);
        assert_eq!(stmts.len(), 3);
        for (uid, erwartet) in units.iter().zip([12_000i64, 14_000, 16_000]) {
            let st = stmts.iter().find(|s| s.unit.id == *uid).expect("Abrechnung fehlt");
            assert_eq!(st.total_share_cents, erwartet, "Einheit {}", st.unit.label);
            let line = st.lines.iter()
                .find(|l| l.cost_type_name.starts_with("Müll"))
                .expect("Müll-Zeile vorhanden");
            assert_eq!(line.share_cents, erwartet);
            assert_eq!(line.cost_type_name, "Müll (laut Rechnung)");
        }
        assert_eq!(stmts[0].not_allocable_cents, 0, "alles bei den Mietern");

        // Leerstand mit eigener Rechnung bleibt beim Vermieter.
        let leer = db.insert_unit_for_test(pid, "Leer", 50.0);
        db.set_unit_cost_entry(pid, cid, 2025, leer, 5_000).unwrap();
        let stmts = calculate(&db, pid, 2025);
        assert_eq!(stmts[0].not_allocable_cents, 5_000,
            "Rechnung der leeren Wohnung trägt der Vermieter");
    }

    /// 2.1: CO₂ nur auf Brennstoffkosten. Vorher bekam jede Kostenart mit
    /// Zählerschlüssel den CO₂-Block – auch Wasser (und damit doppelt).
    #[test]
    fn co2_nur_auf_brennstoffkosten() {
        use crate::models::{Co2Data, MeterReading};

        let mut db = Db::open_in_memory().unwrap();
        let pid = db.insert_property_for_test("Haus");
        db.conn.execute("UPDATE property SET total_area = 140.0 WHERE id = ?1",
            rusqlite::params![pid]).unwrap();

        let heiz = db.save_cost_type(&CostType {
            id: 0, name: "Heizung".into(), betrkv_number: 4,
            allocation_key: AllocationKey::CustomSplit, share_pct: 30,
            split_key_a: AllocationKey::Area, split_key_b: AllocationKey::Consumption,
            reference_area: 0.0, is_heating: true, direct_invoice: false,
        }).unwrap();
        let wasser = db.save_cost_type(&CostType {
            id: 0, name: "Wasser".into(), betrkv_number: 2,
            allocation_key: AllocationKey::Consumption, share_pct: 0,
            split_key_a: AllocationKey::Area, split_key_b: AllocationKey::Consumption,
            reference_area: 0.0, is_heating: false, direct_invoice: false,
        }).unwrap();

        let u1 = db.insert_unit_for_test(pid, "EG", 80.0);
        let u2 = db.insert_unit_for_test(pid, "OG", 60.0);
        for uid in [u1, u2] {
            db.conn.execute(
                "INSERT INTO tenant_period (unit_id, tenant_name, lease_start, persons) \
                 VALUES (?1,'Mieter','2025-01-01',2)",
                rusqlite::params![uid]).unwrap();
            for (ct, end) in [(heiz, 1_000.0), (wasser, 40.0)] {
                db.set_meter_reading(&MeterReading {
                    id: 0, unit_id: uid, cost_type_id: ct, year: 2025,
                    meter_number: "Z-1".into(), start_value: 0.0, end_value: end,
                }).unwrap();
            }
        }
        db.set_cost_entry(pid, heiz, 2025, 200_000).unwrap();
        db.set_cost_entry(pid, wasser, 2025, 40_000).unwrap();

        let data = Co2Data {
            property_id: pid, year: 2025,
            energy_kwh: 18_720.0, conversion_factor: 0.903,
            emission_factor: 0.20088, co2_price_eur_per_t: 45.0,
            building_area_m2: 140.0, ..Default::default()
        };
        db.save_co2_data(&data).unwrap();
        let res = crate::co2::calculate(&data, 0.0);

        let stmts = calculate(&db, pid, 2025);
        for st in &stmts {
            assert!(st.lines.iter().any(|l| l.cost_type_name.starts_with("Heizung (CO2-Anteil)")),
                "Heizung bekommt CO2");
            assert!(!st.lines.iter().any(|l| l.cost_type_name.contains("Wasser (CO2")),
                "Wasser ist kein Brennstoff: {}", st.unit.label);
        }
        // Der CO2-Betrag wird genau EINMAL verteilt, nicht je Kostenart.
        let co2_summe: i64 = stmts.iter()
            .flat_map(|s| s.lines.iter())
            .filter(|l| l.cost_type_name.contains("(CO2-Anteil)"))
            .map(|l| l.total_cents)
            .sum();
        let erwartet = (res.total_cost_eur * 100.0).round() as i64;
        assert!((co2_summe - erwartet).abs() <= 2,
            "CO2 {} x verteilt statt einmal ({} vs {})",
            stmts.len(), co2_summe, erwartet);

        // Basis + CO2 (Mieter + Vermieteranteil) ergeben den Betrag der Kostenart.
        let heiz_summe: i64 = stmts.iter()
            .flat_map(|s| s.lines.iter())
            .filter(|l| l.cost_type_name.starts_with("Heizung"))
            .map(|l| l.share_cents)
            .sum();
        let vermieter_co2: i64 = stmts.iter()
            .flat_map(|s| s.lines.iter())
            .filter(|l| l.cost_type_name.starts_with("Info: CO2-Vermieteranteil"))
            .map(|l| l.total_cents)
            .sum();
        assert_eq!(heiz_summe + vermieter_co2, 200_000,
            "Heizung + CO2-Anteil muessen den gebuchten Betrag ergeben");
    }

    /// 2.1: Brauchwasser-Wärmepumpe – 0 % Fläche, 100 % nach Warmwasserzähler.
    #[test]
    fn warmwasser_nur_nach_zaehler() {
        use crate::models::MeterReading;

        let mut db = Db::open_in_memory().unwrap();
        let pid = db.insert_property_for_test("Haus");
        let cid = db.save_cost_type(&CostType {
            id: 0, name: "Wärmepumpe Strom – Warmwasser (Brauchwasser)".into(),
            betrkv_number: 5, allocation_key: AllocationKey::CustomSplit, share_pct: 0,
            split_key_a: AllocationKey::Area, split_key_b: AllocationKey::Consumption,
            reference_area: 0.0, is_heating: false, direct_invoice: false,
        }).unwrap();
        assert_eq!(db.list_cost_types().unwrap().iter()
            .find(|c| c.id == cid).unwrap().share_pct, 0,
            "0 % muss erhalten bleiben");

        let u1 = db.insert_unit_for_test(pid, "EG", 80.0);
        let u2 = db.insert_unit_for_test(pid, "OG", 60.0);
        for (uid, m3) in [(u1, 30.0), (u2, 70.0)] {
            db.conn.execute(
                "INSERT INTO tenant_period (unit_id, tenant_name, lease_start, persons) \
                 VALUES (?1,'Mieter','2025-01-01',2)",
                rusqlite::params![uid]).unwrap();
            db.set_meter_reading(&MeterReading {
                id: 0, unit_id: uid, cost_type_id: cid, year: 2025,
                meter_number: "WW-1".into(), start_value: 0.0, end_value: m3,
            }).unwrap();
        }
        db.set_cost_entry(pid, cid, 2025, 100_000).unwrap();

        let stmts = calculate(&db, pid, 2025);
        let eg = stmts.iter().find(|s| s.unit.id == u1).unwrap();
        let og = stmts.iter().find(|s| s.unit.id == u2).unwrap();
        assert_eq!(eg.total_share_cents, 30_000, "30 von 100 m³");
        assert_eq!(og.total_share_cents, 70_000, "70 von 100 m³");
    }
}

