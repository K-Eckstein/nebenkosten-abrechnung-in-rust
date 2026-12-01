use std::fs::File;
use std::io::Write;
use zip::write::FileOptions;

pub fn create_year_zip(
    zip_path: &str,
    db: &crate::db::Db,
    data: &crate::models::YearArchiveData,
    statements: &[crate::calc::Statement],
) -> Result<(), Box<dyn std::error::Error>> {
    let json = serde_json::to_string_pretty(data)?;

    let file = File::create(zip_path)?;
    let mut zip = zip::ZipWriter::new(file);
    let options: FileOptions<()> = FileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .unix_permissions(0o644);

    // 1. Daten als JSON
    zip.start_file("daten.json", options)?;
    zip.write_all(json.as_bytes())?;

    // 2. Einzel-PDFs
    for stmt in statements {
        if stmt.vacant { continue; }
        let pdf_bytes = crate::pdf::generate_tenant_pdf_bytes(&data.property, stmt, data.year)?;
        let name = format!(
            "Abrechnung_{}_{}.pdf",
            stmt.unit.label.replace([' ', '/', '\\'], "_"),
            data.year
        );
        zip.start_file(name, options)?;
        zip.write_all(&pdf_bytes)?;
    }

    // 3. Übersicht
    let overview_bytes = crate::pdf::generate_overview_pdf_bytes(&data.property, statements, data.year)?;
    zip.start_file(format!("Uebersicht_{}.pdf", data.year), options)?;
    zip.write_all(&overview_bytes)?;

    // 4. Belege/Rechnungen (Scans) – flach im Ordner "Rechnungen/".
    //    Dateien, die auf der Platte fehlen, werden übersprungen.
    for r in &data.receipts {
        let src = std::path::Path::new(&r.stored_path);
        if !src.is_file() { continue; }
        zip.start_file(format!("Rechnungen/{}", crate::receipts::zip_name(&r.file_name)), options)?;
        zip.write_all(&std::fs::read(src)?)?;
    }

    // 5. Prüfprotokoll (Abschluss-Checkliste zum Jahr)
    let (items, sum) = crate::checks::run(db, data.property.id, data.year);
    let protokoll = crate::pdf::generate_protocol_pdf_bytes(&data.property, data.year, &items, &sum)?;
    zip.start_file(format!("Pruefprotokoll_{}.pdf", data.year), options)?;
    zip.write_all(&protokoll)?;

    zip.finish()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn tmp_db() -> Db {
        let name = format!("nk_zip_{}_{}.db", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let p = std::env::temp_dir().join(name);
        Db::open(p.to_str().unwrap()).unwrap()
    }

    #[test]
    fn zip_enthaelt_daten_abrechnung_und_belege() {
        let db = tmp_db();
        let pid: i64 = db.conn.query_row(
            "INSERT INTO property (name, total_area) VALUES ('Haus Wallesau', 50) RETURNING id",
            [], |r| r.get(0)).unwrap();
        let uid: i64 = db.conn.query_row(
            "INSERT INTO unit (property_id, label, area) VALUES (?1, 'Whg 1', 50) RETURNING id",
            rusqlite::params![pid], |r| r.get(0)).unwrap();
        db.conn.execute(
            "INSERT INTO tenant_period (unit_id, tenant_name, lease_start, persons) VALUES (?1, 'Meier', '2024-01-01', 2)",
            rusqlite::params![uid]).unwrap();
        let cid: i64 = db.conn.query_row(
            "INSERT INTO cost_type (name) VALUES ('Muellabfuhr') RETURNING id", [], |r| r.get(0)).unwrap();
        db.set_cost_entry(pid, cid, 2025, 13230).unwrap();

        // Beleg anlegen (Datei + Datensatz)
        let root = crate::receipts::belege_root(&db.path);
        let src = std::env::temp_dir().join(format!("nk_beleg_zip_{}.pdf", std::process::id()));
        std::fs::write(&src, b"%PDF-1.4 Beleg").unwrap();
        // eigener Objektordner pro Testlauf, damit parallele Tests sich nicht stoeren
        let obj = format!("Obj_{}", std::process::id());
        let obj_dir = root.join("2025").join(&obj);
        let _ = std::fs::remove_dir_all(&obj_dir);
        let (name, path) = crate::receipts::import_file(
            &root, 2025, &obj, &src, "2025-10-10_Muellabfuhr").unwrap();
        db.save_receipt(&crate::models::Receipt {
            property_id: pid, year: 2025, cost_type_id: Some(cid),
            file_name: name.clone(), stored_path: path.clone(),
            receipt_date: "2025-10-10".into(), amount_cents: 13230,
            added_at: "2025-10-11 09:00".into(), id: 0,
        }).unwrap();

        let data = db.collect_year_data(pid, 2025).unwrap();
        let stmts = crate::calc::calculate(&db, pid, 2025);
        let zip_path = std::env::temp_dir().join(format!("nk_archiv_{}.zip", std::process::id()));
        create_year_zip(&zip_path.to_string_lossy(), &db, &data, &stmts).unwrap();

        let file = std::fs::File::open(&zip_path).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let names: Vec<String> = (0..archive.len())
            .map(|i| archive.by_index(i).unwrap().name().to_string())
            .collect();
        assert!(names.contains(&"daten.json".to_string()), "{:?}", names);
        assert!(names.contains(&"Rechnungen/2025-10-10_Muellabfuhr.pdf".to_string()), "{:?}", names);
        assert!(names.iter().any(|n| n == "Uebersicht_2025.pdf"), "{:?}", names);
        assert!(names.iter().any(|n| n == "Pruefprotokoll_2025.pdf"), "{:?}", names);

        let _ = std::fs::remove_file(&src);
        let _ = std::fs::remove_dir_all(&obj_dir);
        let _ = std::fs::remove_file(&zip_path);
    }
}
