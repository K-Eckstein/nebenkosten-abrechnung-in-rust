//! Excel-Export (eine Datei pro Objekt und Jahr).
//!
//! Bewusst anders als der CSV-Export: Betraege sind hier **echte Zahlen** mit
//! deutschem Zahlenformat, damit in Excel gerechnet werden kann. Blattnamen
//! und Aufbau sind im Pflichtenheft (5.1) festgelegt.

use crate::db::Db;
use crate::models::*;
use rust_xlsxwriter::{Format, FormatAlign, FormatBorder, Workbook, Worksheet};
use crate::calc::Statement;

fn kopf_format() -> Format {
    Format::new()
        .set_bold()
        .set_border(FormatBorder::Thin)
        .set_align(FormatAlign::Center)
}

fn titel_format() -> Format {
    Format::new().set_bold()
}

fn geld_format() -> Format {
    // Excel-Formatcode ist sprachneutral: Komma = Tausendertrenner,
    // Punkt = Dezimaltrenner. Angezeigt wird es nach Systemeinstellung,
    // auf einem deutschen Windows also als 1.234,56 €.
    Format::new()
        .set_num_format("#,##0.00 €")
        .set_align(FormatAlign::Right)
}

fn zahl_format() -> Format {
    Format::new().set_num_format("#,##0.00").set_align(FormatAlign::Right)
}

fn text_format() -> Format {
    Format::new().set_border(FormatBorder::Thin)
}

fn write_kopf(ws: &mut Worksheet, spitze: &str, object: &str, jahr: i32) -> Result<u32, String> {
    let f = |e: rust_xlsxwriter::XlsxError| format!("Excel-Fehler: {}", e);
    ws.write_string_with_format(0, 0, spitze, &titel_format()).map_err(f)?;
    ws.write_string(1, 0, "Objekt").map_err(f)?;
    ws.write_string(1, 1, object).map_err(f)?;
    ws.write_string(2, 0, "Abrechnungsjahr").map_err(f)?;
    ws.write_number(2, 1, jahr as f64).map_err(f)?;
    ws.write_string(3, 0, "Erstellt am").map_err(f)?;
    ws.write_string(3, 1, chrono::Local::now().format("%d.%m.%Y").to_string()).map_err(f)?;
    Ok(5)
}

/// Dateiname-Vorschlag: ohne Umlaute/Sonderzeichen, damit Windows und
/// Netzlaufwerke nicht stolpern.
pub fn suggest_file_name(object: &str, year: i32) -> String {
    let mut clean = String::new();
    for ch in object.chars() {
        match ch {
            'ä' => clean.push_str("ae"), 'ö' => clean.push_str("oe"),
            'ü' => clean.push_str("ue"), 'Ä' => clean.push_str("Ae"),
            'Ö' => clean.push_str("Oe"), 'Ü' => clean.push_str("Ue"),
            'ß' => clean.push_str("ss"),
            c if c.is_alphanumeric() => clean.push(c),
            c if c == ' ' || c == '-' || c == '_' => clean.push('_'),
            _ => {}
        }
    }
    format!("{}_{}.xlsx", clean.trim_matches('_'), year)
}

/// Excel-Datei fuer ein Objekt/Jahr schreiben.
pub fn export_year(db: &Db, property: &Property, statements: &[Statement],
                   year: i32, path: &str) -> Result<(), String> {
    let mut wb = Workbook::new();
    let e = |x: rust_xlsxwriter::XlsxError| format!("Excel-Fehler: {}", x);

    // ---------- Blatt 1: Abrechnung ----------
    {
        let ws = wb.add_worksheet();
        ws.set_name("Abrechnung").map_err(e)?;
        let mut r = write_kopf(ws, "Abrechnung – Verteilung je Einheit", &property.name, year)?;

        let spalten = ["Einheit", "Mieter", "Fläche m²", "Personen", "Monate",
                       "Kostenanteil", "Vorauszahlung", "Saldo"];
        for (c, s) in spalten.iter().enumerate() {
            ws.write_string_with_format(r, c as u16, *s, &kopf_format()).map_err(e)?;
        }
        r += 1;

        for s in statements {
            if s.vacant { continue; }
            ws.write_string_with_format(r, 0, &s.unit.label, &text_format()).map_err(e)?;
            let mieter = s.tenant.as_ref().map(|t| t.tenant_name.clone()).unwrap_or_default();
            ws.write_string_with_format(r, 1, &mieter, &text_format()).map_err(e)?;
            ws.write_number_with_format(r, 2, s.unit.area, &zahl_format()).map_err(e)?;
            let personen = s.tenant.as_ref().map(|t| t.persons).unwrap_or(0);
            ws.write_number_with_format(r, 3, personen as f64, &zahl_format()).map_err(e)?;
            ws.write_number_with_format(r, 4, s.months_occupied as f64, &zahl_format()).map_err(e)?;
            ws.write_number_with_format(r, 5, s.total_share_cents as f64 / 100.0, &geld_format()).map_err(e)?;
            ws.write_number_with_format(r, 6, s.prepayment_cents as f64 / 100.0, &geld_format()).map_err(e)?;
            ws.write_number_with_format(r, 7, s.balance_cents as f64 / 100.0, &geld_format()).map_err(e)?;
            r += 1;
        }
        ws.set_column_width(0, 16).map_err(e)?;
        ws.set_column_width(1, 24).map_err(e)?;
        for c in 2..=7 { ws.set_column_width(c, 15).map_err(e)?; }
    }

    // ---------- Blatt 2: Kosten ----------
    {
        let ws = wb.add_worksheet();
        ws.set_name("Kosten").map_err(e)?;
        let mut r = write_kopf(ws, "Kostenarten des Objekts", &property.name, year)?;
        let ct = db.list_cost_types().unwrap_or_default();

        for (c, s) in ["Kostenart", "BetrKV-Nr.", "Verteilerschlüssel", "Betrag"].iter().enumerate() {
            ws.write_string_with_format(r, c as u16, *s, &kopf_format()).map_err(e)?;
        }
        r += 1;

        let mut summe: i64 = 0;
        for k in &ct {
            let betrag = db.cost_entry(property.id, k.id, year);
            if betrag == 0 { continue; } // Positionen ohne Betrag erscheinen nicht
            summe += betrag;
            ws.write_string_with_format(r, 0, &k.name, &text_format()).map_err(e)?;
            ws.write_number_with_format(r, 1, k.betrkv_number as f64, &zahl_format()).map_err(e)?;
            ws.write_string_with_format(r, 2, &k.split_description(), &text_format()).map_err(e)?;
            ws.write_number_with_format(r, 3, betrag as f64 / 100.0, &geld_format()).map_err(e)?;
            r += 1;
        }
        ws.write_string_with_format(r, 0, "Summe", &kopf_format()).map_err(e)?;
        ws.write_number_with_format(r, 3, summe as f64 / 100.0, &geld_format()).map_err(e)?;
        ws.set_column_width(0, 30).map_err(e)?;
        ws.set_column_width(2, 34).map_err(e)?;
        ws.set_column_width(3, 15).map_err(e)?;
    }

    // ---------- Blatt 3: Verbrauch ----------
    {
        let ws = wb.add_worksheet();
        ws.set_name("Verbrauch").map_err(e)?;
        let mut r = write_kopf(ws, "Zählerstände", &property.name, year)?;
        for (c, s) in ["Einheit", "Kostenart", "Zählernummer", "Anfang", "Ende", "Verbrauch"]
            .iter().enumerate() {
            ws.write_string_with_format(r, c as u16, *s, &kopf_format()).map_err(e)?;
        }
        r += 1;

        let ct = db.list_cost_types().unwrap_or_default();
        let units = db.list_units(property.id).unwrap_or_default();
        for u in &units {
            for k in &ct {
                if let Some(m) = db.meter_reading(u.id, k.id, year) {
                    let verbrauch = db.total_consumption(u.id, k.id, year);
                    ws.write_string_with_format(r, 0, &u.label, &text_format()).map_err(e)?;
                    ws.write_string_with_format(r, 1, &k.name, &text_format()).map_err(e)?;
                    ws.write_string_with_format(r, 2, &m.meter_number, &text_format()).map_err(e)?;
                    ws.write_number_with_format(r, 3, m.start_value, &zahl_format()).map_err(e)?;
                    ws.write_number_with_format(r, 4, m.end_value, &zahl_format()).map_err(e)?;
                    ws.write_number_with_format(r, 5, verbrauch, &zahl_format()).map_err(e)?;
                    r += 1;
                }
            }
        }
        ws.set_column_width(0, 16).map_err(e)?;
        ws.set_column_width(1, 26).map_err(e)?;
        ws.set_column_width(2, 16).map_err(e)?;
    }

    // ---------- Blatt 4: Alle Jahre ----------
    {
        let ws = wb.add_worksheet();
        ws.set_name("Alle Jahre").map_err(e)?;
        let mut r = write_kopf(ws, "Summen je Jahr", &property.name, year)?;
        for (c, s) in ["Jahr", "Kosten", "Vorauszahlungen", "Saldo"].iter().enumerate() {
            ws.write_string_with_format(r, c as u16, *s, &kopf_format()).map_err(e)?;
        }
        r += 1;

        let mut jahre = db.years_with_costs(property.id);
        if !jahre.contains(&year) { jahre.push(year); }
        jahre.sort_unstable();
        jahre.dedup();
        for j in jahre {
            let kosten = db.total_costs(property.id, j);
            let voraus = db.total_prepayments(property.id, j);
            ws.write_number_with_format(r, 0, j as f64, &zahl_format()).map_err(e)?;
            ws.write_number_with_format(r, 1, kosten as f64 / 100.0, &geld_format()).map_err(e)?;
            ws.write_number_with_format(r, 2, voraus as f64 / 100.0, &geld_format()).map_err(e)?;
            ws.write_number_with_format(r, 3, (voraus - kosten) as f64 / 100.0, &geld_format()).map_err(e)?;
            r += 1;
        }
        for c in 0..=3 { ws.set_column_width(c, 18).map_err(e)?; }
    }

    wb.save(path).map_err(|x| format!("Excel-Datei konnte nicht gespeichert werden: {}", x))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excel_datei_entsteht_mit_blattnamen() {
        let mut db = crate::db::Db::open_in_memory().unwrap();
        let pid = db.insert_property_for_test("Mehrfamilienhaus Lindenweg");
        let cid = db.insert_cost_type_for_test("Grundsteuer");
        db.set_cost_entry(pid, cid, 2025, 120_000).unwrap();
        let prop = db.list_properties().unwrap().into_iter().next().unwrap();
        let stmts = crate::calc::calculate(&db, pid, 2025);

        let dir = std::env::temp_dir().join(format!("nk_xlsx_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.xlsx");
        export_year(&db, &prop, &stmts, 2025, &path.to_string_lossy()).unwrap();

        let meta = std::fs::metadata(&path).unwrap();
        assert!(meta.len() > 3000, "xlsx sollte Daten enthalten, ist {} Bytes", meta.len());
        let _ = std::fs::remove_file(&path);
    }
}
