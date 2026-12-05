use crate::models::{Co2Data, Co2Result};

/// Stufenmodell gemaess Anlage zu §§ 5-7 CO2KostAufG.
/// Rueckgabe: (Stufe 1-10, Mieter-%, Vermieter-%)
fn stufe(specific_co2: f64) -> (u8, f64, f64) {
    let s = specific_co2;
    if s < 12.0 { (1, 100.0, 0.0) }
    else if s < 17.0 { (2, 90.0, 10.0) }
    else if s < 22.0 { (3, 80.0, 20.0) }
    else if s < 27.0 { (4, 70.0, 30.0) }
    else if s < 32.0 { (5, 60.0, 40.0) }
    else if s < 37.0 { (6, 50.0, 50.0) }
    else if s < 42.0 { (7, 40.0, 60.0) }
    else if s < 47.0 { (8, 30.0, 70.0) }
    else if s < 52.0 { (9, 20.0, 80.0) }
    else { (10, 5.0, 95.0) }
}

/// `fallback_area` wird nur benutzt, wenn in den CO₂-Daten keine Gebäudefläche
/// hinterlegt ist (Summe aller Einheiten des Objekts).
pub fn calculate(d: &Co2Data, fallback_area: f64) -> Co2Result {
    // 1) CO2-Emissionen in kg
    //    Energie (kWh) * Umrechnungsfaktor * Emissionsfaktor (kg/kWh)
    let total_co2_kg = d.energy_kwh * d.conversion_factor * d.emission_factor;

    // 2) Spezifischer Ausstoss (kg/m2/a)
    // WICHTIG (§ 5 CO2KostAufG): Es zaehlt der spezifische Ausstoss des GEBaeUDES,
    // also Gesamtemissionen geteilt durch die Gebaeudeflaeche. Frueher wurde hier
    // die Flaeche der einzelnen Wohnung (bzw. die vermietete Flaeche) verwendet –
    // dadurch bekam jede Wohnung eine eigene, viel zu schlechte Einstufung und
    // der CO2-Reiter zeigte einen anderen Prozentsatz als die Abrechnung.
    let area = if d.building_area_m2 > 0.0 {
        d.building_area_m2
    } else {
        fallback_area.max(0.0)
    };
    let specific_co2_raw = if area > 0.0 {
        total_co2_kg / area
    } else {
        0.0
    };
    // § 5 Abs. 1 Satz 3 CO2KostAufG: spezifischen Ausstoß auf eine
    // Nachkommastelle runden, bevor er in die Stufentabelle eingeordnet wird.
    let specific_co2 = (specific_co2_raw * 10.0).round() / 10.0;

    // 3) Aufteilung
    let (st, _tenant_pct, landlord_pct) = if d.is_nonresidential {
        // Nichtwohngebaeude: pauschal 50/50
        (0, 50.0, 50.0)
    } else {
        stufe(specific_co2)
    };

    // Kein Denkmal-Sonderfall: Das aktuelle CO2KostAufG (§ 5 + Anlage) kennt
    // keine Sonderregel für Denkmäler – sie werden wie jedes Wohngebäude über
    // das Stufenmodell eingestuft.
    let tenant_pct = 100.0 - landlord_pct;

    // 5) Kosten
    //    CO2-Preis in EUR/t, Emissionen in kg -> t
    //    WICHTIG: Die Ölrechnung ist Brutto. Wir müssen 19 % MwSt. aufschlagen.
    const VAT_FACTOR: f64 = 1.19;
    let total_cost_eur = (total_co2_kg / 1000.0) * d.co2_price_eur_per_t * VAT_FACTOR;

    // 6) Aufteilung der Kosten
    let landlord_share_eur = total_cost_eur * (landlord_pct / 100.0);
    let tenant_share_eur = total_cost_eur * (tenant_pct / 100.0);

    Co2Result {
        specific_co2,
        stufe: st,
        tenant_pct,
        landlord_pct,
        total_co2_kg,
        total_cost_eur,
        landlord_share_eur,
        tenant_share_eur,
    }
}

/// Liefert die Stufenbeschreibung fuer die UI.
pub fn stufe_label(st: u8) -> &'static str {
    match st {
        1 => "1 (sehr gut, < 12 kg/m²·a)",
        2 => "2 (gut, 12–17 kg/m²·a)",
        3 => "3 (gut, 17–22 kg/m²·a)",
        4 => "4 (mittel, 22–27 kg/m²·a)",
        5 => "5 (mittel, 27–32 kg/m²·a)",
        6 => "6 (mittel, 32–37 kg/m²·a)",
        7 => "7 (schlecht, 37–42 kg/m²·a)",
        8 => "8 (schlecht, 42–47 kg/m²·a)",
        9 => "9 (sehr schlecht, 47–52 kg/m²·a)",
        10 => "10 (sehr schlecht, ≥ 52 kg/m²·a)",
        _ => "Nichtwohngebäude (50/50)",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Co2Data;

    fn daten(monument: bool) -> Co2Data {
        Co2Data {
            id: 0,
            property_id: 0,
            year: 2025,
            energy_kwh: 10_000.0,
            conversion_factor: 1.0,
            emission_factor: 0.3, // -> 3000 kg CO2
            co2_price_eur_per_t: 45.0,
            building_area_m2: 50.0, // -> 60 kg/m2·a = Stufe 10
            is_nonresidential: false,
            is_monument: monument,
        }
    }

    #[test]
    fn denkmal_wird_wie_jedes_wohngebaeude_eingestuft() {
        // 60 kg/m2·a -> Stufe 10 -> Vermieter 95 %, Mieter 5 %.
        // Früher wurde der Vermieteranteil bei Denkmal auf 25 % gekappt –
        // das ist nach aktuellem CO2KostAufG nicht mehr vorgesehen.
        let res = calculate(&daten(true), 0.0);
        assert_eq!(res.stufe, 10);
        assert!((res.landlord_pct - 95.0).abs() < 1e-9);
        assert!((res.tenant_pct - 5.0).abs() < 1e-9);
    }

    #[test]
    fn nichtwohngebaeude_bleibt_50_50() {
        let mut d = daten(false);
        d.is_nonresidential = true;
        let res = calculate(&d, 0.0);
        assert!((res.landlord_pct - 50.0).abs() < 1e-9);
        assert!((res.tenant_pct - 50.0).abs() < 1e-9);
    }

    #[test]
    fn spezifischer_ausstoss_wird_auf_eine_nachkommastelle_gerundet() {
        // 11,96 kg/m2·a -> gerundet 12,0 -> Stufe 2 (Vermieter 10 %).
        // Ungerundet waere es 11,96 < 12 -> Stufe 1 (Vermieter 0 %).
        let mut d = daten(false);
        d.energy_kwh = 598.0;
        d.emission_factor = 0.2; // -> 119,6 kg CO2
        d.building_area_m2 = 10.0; // -> 11,96 kg/m2·a
        let res = calculate(&d, 0.0);
        assert_eq!(res.stufe, 2);
        assert!((res.landlord_pct - 10.0).abs() < 1e-9);
    }
}
