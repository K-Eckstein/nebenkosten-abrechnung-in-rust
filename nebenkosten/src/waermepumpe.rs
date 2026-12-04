//! Wärmepumpe: Heizstrom auf Heizung und Brauchwasser aufteilen.
//!
//! Hintergrund (Pflichtenheft 6a.2): Eine Wärmepumpe hat oft **einen** Stromzähler,
//! erzeugt aber Heizwärme **und** Warmwasser. Die HeizkostenV (§ 7) verlangt, beides
//! getrennt abzurechnen. Aus einem Strombetrag müssen also zwei Beträge werden.
//!
//! Das Programm rechnet danach unverändert weiter (30 % Fläche / 70 % Verbrauch
//! bzw. nach Wohnfläche) – hier wird nur der eine Betrag aufgeteilt.

use crate::db::Db;
use crate::models::*;

/// Wie wird der Strombetrag aufgeteilt?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitMode {
    /// Nach gemessenen Wärmemengen (kWh) – fachlich der saubere Weg.
    ByKwh,
    /// Nach Prozentwerten, die der Nutzer kennt (z. B. Vorjahr oder Schätzung).
    ByPercent,
}

impl SplitMode {
    pub fn label(&self) -> &'static str {
        match self {
            SplitMode::ByKwh => "nach Wärmemengen (kWh)",
            SplitMode::ByPercent => "nach Prozent (Schätzung)",
        }
    }
}

/// Teilt `total_cents` in (Heizung, Warmwasser).
///
/// Rundung: der Cent-Rest landet auf der Heizung, damit die Summe exakt dem
/// Gesamtbetrag entspricht (die Kontrollsumme muss immer stimmen).
pub fn split_cents(total_cents: i64, mode: SplitMode,
                   kwh_heating: f64, kwh_water: f64, pct_heating: f64) -> Result<(i64, i64), String> {
    if total_cents <= 0 {
        return Err("Bitte den Gesamtstrom der Wärmepumpe eingeben (größer 0).".into());
    }
    let ratio = match mode {
        SplitMode::ByKwh => {
            // 2.1: Eine Seite darf 0 sein - eine Brauchwasser-Wärmepumpe hat
            // keine Heizwärme, ihr Strom ist zu 100 % Warmwasser.
            let sum = kwh_heating + kwh_water;
            if kwh_heating < 0.0 || kwh_water < 0.0 || sum <= 0.0 {
                return Err("Für die Aufteilung nach Wärmemengen wird mindestens eine Wärmemenge \
                            größer 0 benötigt (Heizung oder Warmwasser).".into());
            }
            kwh_heating / sum
        }
        SplitMode::ByPercent => {
            if !(0.0..=100.0).contains(&pct_heating) {
                return Err("Der Heizungsanteil muss zwischen 0 und 100 Prozent liegen.".into());
            }
            pct_heating / 100.0
        }
    };
    let heating = (total_cents as f64 * ratio).round() as i64;
    let water = total_cents - heating;
    Ok((heating, water))
}

/// Heizungsanteil in Prozent (fuer die Anzeige).
pub fn heating_pct(mode: SplitMode, kwh_heating: f64, kwh_water: f64, pct_heating: f64) -> f64 {
    match mode {
        SplitMode::ByKwh => {
            let sum = kwh_heating + kwh_water;
            if sum <= 0.0 { 0.0 } else { kwh_heating / sum * 100.0 }
        }
        SplitMode::ByPercent => pct_heating,
    }
}

/// Ergebnis der Vorlagen-Erstellung.
#[derive(Debug, Clone, Default)]
pub struct TemplateResult {
    pub created: Vec<String>,
    pub skipped: Vec<String>,
}

/// Legt das Kostenarten-Set „Wärmepumpe" an.
///
/// * `with_meters` – Wärmemengenzähler vorhanden: 30 % Fläche / 70 % Verbrauch
/// * `with_water`  – zusätzlich Warmwasser/Abwasser als eigene Kostenarten
///
/// Vorhandene Kostenarten mit gleichem Namen werden nicht doppelt angelegt
/// (Leitprinzip: nichts überschreiben, nichts duplizieren).
pub fn create_template(db: &Db, with_meters: bool, with_water: bool) -> Result<TemplateResult, String> {
    let vorhanden: Vec<String> = db.list_cost_types()
        .map_err(|e| format!("Kostenarten nicht lesbar: {}", e))?
        .into_iter().map(|c| c.name.to_lowercase()).collect();

    let mut res = TemplateResult::default();

    let mut anlegen = |name: &str, betrkv: i32, key: AllocationKey, share: i32,
                       a: AllocationKey, b: AllocationKey, is_heating: bool,
                       res: &mut TemplateResult| -> Result<(), String> {
        if vorhanden.iter().any(|n| n == &name.to_lowercase()) {
            res.skipped.push(name.to_string());
            return Ok(());
        }
        let ct = CostType {
            id: 0,
            name: name.to_string(),
            betrkv_number: betrkv,
            allocation_key: key,
            share_pct: share,
            split_key_a: a,
            split_key_b: b,
            reference_area: 0.0,
            is_heating,
            direct_invoice: false,
        };
        db.save_cost_type(&ct).map_err(|e| format!("Kostenart '{}' konnte nicht angelegt werden: {}", name, e))?;
        res.created.push(name.to_string());
        Ok(())
    };

    // Heizung und Warmwasser aus dem Wärmepumpenstrom. Strom ist kein
    // Brennstoff im Sinne des CO2KostAufG - deshalb kein CO₂-Anteil (2.1).
    if with_meters {
        anlegen("Wärmepumpe Strom – Heizung", 4, AllocationKey::CustomSplit, 30,
                AllocationKey::Area, AllocationKey::Consumption, false, &mut res)?;
        anlegen("Wärmepumpe Strom – Warmwasser", 5, AllocationKey::CustomSplit, 30,
                AllocationKey::Area, AllocationKey::Consumption, false, &mut res)?;
    } else {
        // Ohne Zähler: HeizkostenV § 12 – Verbrauch nicht ermittelbar,
        // deshalb vollständig nach Wohnfläche.
        anlegen("Wärmepumpe Strom – Heizung", 4, AllocationKey::Area, 0,
                AllocationKey::Area, AllocationKey::Consumption, false, &mut res)?;
        anlegen("Wärmepumpe Strom – Warmwasser", 5, AllocationKey::Area, 0,
                AllocationKey::Area, AllocationKey::Consumption, false, &mut res)?;
    }

    if with_water {
        anlegen("Warmwasser (Frischwasser)", 2, AllocationKey::Consumption, 0,
                AllocationKey::Area, AllocationKey::Consumption, false, &mut res)?;
        anlegen("Abwasser Warmwasser", 3, AllocationKey::Consumption, 0,
                AllocationKey::Area, AllocationKey::Consumption, false, &mut res)?;
    }

    Ok(res)
}

/// 2.1: Brauchwasser-Wärmepumpe / Solarthermie-Unterstützung.
///
/// Die Anlage erwärmt **nur** Brauchwasser; die Heizwärme kommt aus einer
/// anderen Quelle (Öl, Gas, Kamin …) oder es gibt gar keine Heizkosten. Dann
/// darf der Strom nicht in Heizung und Warmwasser geteilt werden – er ist
/// vollständig Warmwasser. Bei Solarthermie ist der Rechnungsbetrag ohnehin
/// nur der Reststrom der Wärmepumpe, die Sonne liefert den Rest.
///
/// * `by_meter` – true: eine Kostenart, 100 % nach Warmwasserzähler (m³).
/// * `by_meter` – false: HeizkostenV § 9 – 30 % Fläche / 70 % Zähler.
///
/// Kein CO₂-Anteil: Strom ist kein Brennstoff im Sinne des CO2KostAufG.
pub fn create_hotwater_template(db: &Db, by_meter: bool, with_water: bool)
    -> Result<TemplateResult, String>
{
    let vorhanden: Vec<String> = db.list_cost_types()
        .map_err(|e| format!("Kostenarten nicht lesbar: {}", e))?
        .into_iter().map(|c| c.name.to_lowercase()).collect();

    let mut res = TemplateResult::default();

    let mut anlegen = |name: &str, betrkv: i32, key: AllocationKey, share: i32,
                       a: AllocationKey, b: AllocationKey,
                       res: &mut TemplateResult| -> Result<(), String> {
        if vorhanden.iter().any(|n| n == &name.to_lowercase()) {
            res.skipped.push(name.to_string());
            return Ok(());
        }
        let ct = CostType {
            id: 0,
            name: name.to_string(),
            betrkv_number: betrkv,
            allocation_key: key,
            share_pct: share,
            split_key_a: a,
            split_key_b: b,
            reference_area: 0.0,
            is_heating: false,
            direct_invoice: false,
        };
        db.save_cost_type(&ct)
            .map_err(|e| format!("Kostenart '{}' konnte nicht angelegt werden: {}", name, e))?;
        res.created.push(name.to_string());
        Ok(())
    };

    if by_meter {
        // 100 % nach Warmwasserzähler – so muss nichts geschätzt werden.
        anlegen("Wärmepumpe Strom – Warmwasser (Brauchwasser)", 5,
                AllocationKey::Consumption, 0,
                AllocationKey::Area, AllocationKey::Consumption, &mut res)?;
    } else {
        anlegen("Wärmepumpe Strom – Warmwasser (Brauchwasser)", 5,
                AllocationKey::CustomSplit, 30,
                AllocationKey::Area, AllocationKey::Consumption, &mut res)?;
    }

    if with_water {
        anlegen("Warmwasser (Frischwasser)", 2, AllocationKey::Consumption, 0,
                AllocationKey::Area, AllocationKey::Consumption, &mut res)?;
        anlegen("Abwasser Warmwasser", 3, AllocationKey::Consumption, 0,
                AllocationKey::Area, AllocationKey::Consumption, &mut res)?;
    }

    Ok(res)
}

/// Muss vor dem Schreiben nachgefragt werden?
///
/// Pflichtenheft L.3.5: bestehende Betraege werden nie stillschweigend
/// ueberschrieben. Sobald auf einer der beiden Kostenarten fuer das Jahr schon
/// ein Betrag steht, muss der Nutzer das Ueberschreiben ausdruecklich bestaetigen.
pub fn needs_overwrite_confirm(existing_heating: i64, existing_water: i64) -> bool {
    existing_heating != 0 || existing_water != 0
}

/// Seite der Stromaufteilung, für die eine Kostenart gesucht wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WpSeite {
    Heizung,
    Warmwasser,
}

/// Prüft, ob eine Kostenart überhaupt zu einer Seite der Stromaufteilung passt.
///
/// In 2.1.0 bot das Auswahlfeld jede Kostenart an – auch Frischwasser,
/// Fernwasser, Abwasser, Müll oder Grundsteuer. Für Wärmepumpenstrom sind aber
/// nur Kostenarten sinnvoll, die Heizwärme oder Warmwasser betreffen. Alles
/// andere bleibt hinter „alle Kostenarten anzeigen“ erreichbar.
pub fn passt_zur_wp_seite(ct: &CostType, seite: WpSeite) -> bool {
    let n = ct.name.to_lowercase();
    // Brennstoff im Sinne des CO2KostAufG heizt Heizung und Warmwasser.
    if ct.is_heating { return true; }
    let wp = n.contains("wärmepumpe") || n.contains("waermepumpe")
        || n.contains("heizstrom") || n.contains("wärmestrom") || n.contains("waermestrom")
        || n.contains("strom wp") || n.contains("wp strom");
    let warmwasser = n.contains("warmwasser") || n.contains("brauchwasser");
    let heizung = n.contains("heiz") || n.contains("fernwärme") || n.contains("fernwaerme")
        || n.contains("gas") || n.contains("öl") || n.contains("oel")
        || n.contains("pellets") || n.contains("hackschnitzel") || n.contains("brennstoff");
    match seite {
        // Heizungsseite: alles, was heizt – aber keine reine Warmwasserkostenart.
        WpSeite::Heizung => heizung && !(warmwasser && !n.contains("heizung")),
        // Warmwasserseite: Wärmepumpen-/Heizstrom und Solarthermie.
        WpSeite::Warmwasser => wp || n.contains("solarthermie"),
    }
}

/// Sucht die beiden Strom-Kostenarten der Wärmepumpe (nach Namensmuster).
pub fn find_strom_cost_types(types: &[CostType]) -> (Option<i64>, Option<i64>) {
    let find = |needle: &str| types.iter()
        .find(|c| {
            let n = c.name.to_lowercase();
            n.contains("wärmepumpe") && n.contains("strom") && n.contains(needle)
        })
        .map(|c| c.id);
    (find("heizung"), find("warmwasser"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ct(name: &str, is_heating: bool) -> CostType {
        CostType { name: name.to_string(), is_heating, ..Default::default() }
    }

    #[test]
    fn wp_auswahl_laesst_wasserkosten_weg() {
        // Nur Heiz-/Wärmepumpenkostenarten sind plausible Ziele.
        assert!(passt_zur_wp_seite(&ct("Wärmepumpe Strom – Heizung", false), WpSeite::Heizung));
        assert!(passt_zur_wp_seite(&ct("Wärmepumpe Strom – Warmwasser", false), WpSeite::Warmwasser));
        assert!(passt_zur_wp_seite(&ct("Heizöl", true), WpSeite::Heizung));
        assert!(passt_zur_wp_seite(&ct("Strom Heizraum", false), WpSeite::Heizung));
        assert!(passt_zur_wp_seite(&ct("Strom WP für Warmwasser EG+", false), WpSeite::Warmwasser));
        // Reine Warmwasserkostenart taucht auf der Heizungsseite nicht auf.
        assert!(!passt_zur_wp_seite(&ct("Wärmepumpe Strom – Warmwasser", false), WpSeite::Heizung));
        // Nicht plausible Kostenarten tauchen nicht auf.
        for n in ["Fernwasser gesamt", "Abwasser Warmwasser", "Warmwasser (Frischwasser)",
                  "Fernwasser Zählergebühr", "Müll 1.OG", "Grundsteuer gesamt",
                  "Feuerversicherung Mietshaus", "Allgemeinstrom"]
        {
            assert!(!passt_zur_wp_seite(&ct(n, false), WpSeite::Heizung), "Heizung: {}", n);
            assert!(!passt_zur_wp_seite(&ct(n, false), WpSeite::Warmwasser), "Warmwasser: {}", n);
        }
    }

    #[test]
    fn aufteilung_nach_kwh_summiert_exakt() {
        // 12.000 kWh Heizung, 3.000 kWh Warmwasser = 80/20 aus 1.500,00 €
        let (h, w) = split_cents(150_000, SplitMode::ByKwh, 12_000.0, 3_000.0, 0.0).unwrap();
        assert_eq!(h, 120_000);
        assert_eq!(w, 30_000);
        assert_eq!(h + w, 150_000);
    }

    #[test]
    fn rundungsrest_bleibt_in_der_summe() {
        // 1 Cent auf drei Teile laesst sich nicht glatt teilen
        let (h, w) = split_cents(101, SplitMode::ByPercent, 0.0, 0.0, 33.0).unwrap();
        assert_eq!(h + w, 101, "Kontrollsumme muss immer stimmen");
    }

    #[test]
    fn ueberschreiben_muss_bestaetigt_werden() {
        assert!(!needs_overwrite_confirm(0, 0), "leere Kostenarten: kein Nachfragen");
        assert!(needs_overwrite_confirm(85_000, 0), "Heizung belegt -> nachfragen");
        assert!(needs_overwrite_confirm(0, 12_500), "Warmwasser belegt -> nachfragen");
        assert!(needs_overwrite_confirm(1, 1), "auch 1 Cent ist ein vorhandener Betrag");
    }

    #[test]
    fn ohne_messwerte_kein_ergebnis() {
        assert!(split_cents(100_000, SplitMode::ByKwh, 0.0, 0.0, 0.0).is_err());
        assert!(split_cents(100_000, SplitMode::ByKwh, -1.0, 500.0, 0.0).is_err());
        assert!(split_cents(100_000, SplitMode::ByPercent, 0.0, 0.0, 120.0).is_err());
        assert!(split_cents(0, SplitMode::ByPercent, 0.0, 0.0, 80.0).is_err());
    }

    #[test]
    fn brauchwasser_waermepumpe_alles_warmwasser() {
        // Nur Warmwasser, keine Heizwärme: der ganze Strom bleibt Warmwasser.
        let (h, w) = split_cents(75_000, SplitMode::ByKwh, 0.0, 1_800.0, 0.0).unwrap();
        assert_eq!(h, 0);
        assert_eq!(w, 75_000);
        // Genauso über Prozent (0 % Heizung).
        let (h2, w2) = split_cents(75_000, SplitMode::ByPercent, 0.0, 0.0, 0.0).unwrap();
        assert_eq!((h2, w2), (0, 75_000));
        // 100 % Heizung bleibt ebenfalls exakt.
        let (h3, w3) = split_cents(75_000, SplitMode::ByPercent, 0.0, 0.0, 100.0).unwrap();
        assert_eq!((h3, w3), (75_000, 0));
    }

    #[test]
    fn brauchwasser_vorlage_ist_eine_kostenart_ohne_co2() {
        let mut db = Db::open_in_memory().unwrap();
        let res = create_hotwater_template(&db, true, false).unwrap();
        assert_eq!(res.created.len(), 1, "keine Heizungs-Kostenart");

        let types = db.list_cost_types().unwrap();
        let ct = types.iter()
            .find(|c| c.name.starts_with("Wärmepumpe Strom – Warmwasser (Brauchwasser)"))
            .expect("Vorlagen-Kostenart fehlt");
        assert_eq!(ct.allocation_key, AllocationKey::Consumption,
            "100 % nach Warmwasserzähler");
        assert!(!ct.is_heating, "Strom ist kein Brennstoff -> kein CO2");

        // 30/70-Variante: nach HeizkostenV, aber weiter ohne CO2-Anteil.
        let db2 = Db::open_in_memory().unwrap();
        create_hotwater_template(&db2, false, false).unwrap();
        let ct2 = db2.list_cost_types().unwrap().into_iter()
            .find(|c| c.name.starts_with("Wärmepumpe Strom – Warmwasser (Brauchwasser)"))
            .unwrap();
        assert_eq!(ct2.allocation_key, AllocationKey::CustomSplit);
        assert_eq!(ct2.share_pct, 30);
        assert!(!ct2.is_heating);

        // Zweiter Aufruf legt nichts doppelt an.
        let res2 = create_hotwater_template(&db, true, false).unwrap();
        assert!(res2.created.is_empty());
        assert_eq!(res2.skipped.len(), 1);
    }

    #[test]
    fn vorlage_legt_zwei_strom_kostenarten_an_und_dupliziert_nicht() {
        let mut db = Db::open_in_memory().unwrap();
        let res = create_template(&db, true, false).unwrap();
        assert_eq!(res.created.len(), 2, "Heizung + Warmwasser");
        assert!(res.skipped.is_empty());

        let types = db.list_cost_types().unwrap();
        let (h, w) = find_strom_cost_types(&types);
        assert!(h.is_some() && w.is_some(), "beide Strom-Kostenarten auffindbar");

        // Zweiter Aufruf darf nichts doppelt anlegen
        let res2 = create_template(&db, true, false).unwrap();
        assert!(res2.created.is_empty());
        assert_eq!(res2.skipped.len(), 2);
        let mut names: Vec<String> = db.list_cost_types().unwrap().into_iter()
            .filter(|c| c.name.starts_with("Wärmepumpe")).map(|c| c.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 2);
    }

    #[test]
    fn ohne_zaehler_wird_nach_flaeche_verteilt() {
        let mut db = Db::open_in_memory().unwrap();
        create_template(&db, false, true).unwrap();
        let types = db.list_cost_types().unwrap();
        // Achtung: die Standard-Kostenart "Heizung" existiert auch – hier muss
        // die Vorlagen-Kostenart geprueft werden.
        let heiz = types.iter()
            .find(|c| c.name == "Wärmepumpe Strom – Heizung")
            .expect("Vorlagen-Kostenart fehlt");
        assert_eq!(heiz.allocation_key, AllocationKey::Area,
            "ohne Wärmemengenzähler: HeizkostenV § 12 -> Wohnfläche");
        // Wasserkosten kommen zusätzlich mit
        assert!(types.iter().any(|c| c.name == "Warmwasser (Frischwasser)"));
        assert!(types.iter().any(|c| c.name == "Abwasser Warmwasser"));
    }
}
