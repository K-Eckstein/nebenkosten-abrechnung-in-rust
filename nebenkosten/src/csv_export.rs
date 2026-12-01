use crate::calc::Statement;
use crate::db::Db;
use std::fs::File;

fn write_csv<F: FnOnce(&mut csv::Writer<File>) -> csv::Result<()>>(
    path: &str,
    headers: &[&str],
    f: F,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut w = csv::Writer::from_path(path)?;
    w.write_record(headers)?;
    f(&mut w)?;
    w.flush()?;
    Ok(())
}

pub fn export_costs(db: &Db, path: &str, prop_id: i64, year: i32) -> Result<(), Box<dyn std::error::Error>> {
    let types = db.list_cost_types()?;
    write_csv(path, &["BetrKV-Nr", "Kostenart", "Schluessel", "Betrag in EUR"], |w| {
        for ct in &types {
            let amt = db.cost_entry(prop_id, ct.id, year);
            w.write_record(&[
                ct.betrkv_number.to_string(),
                ct.name.clone(),
                ct.allocation_key.label().to_string(),
                format!("{:.2}", amt as f64 / 100.0),
            ])?;
        }
        Ok(())
    })
}

pub fn export_statements(_db: &Db, path: &str, statements: &[Statement], year: i32) -> Result<(), Box<dyn std::error::Error>> {
    write_csv(path, &["Einheit", "Mieter", "Jahr", "Kostenart", "Gesamt EUR", "Anteil EUR"], |w| {
        for s in statements {
            if s.vacant { continue; }
            let tname = s.tenant.as_ref().map(|t| t.tenant_name.clone()).unwrap_or_default();
            for l in &s.lines {
                w.write_record(&[
                    s.unit.label.clone(),
                    tname.clone(),
                    year.to_string(),
                    l.cost_type_name.clone(),
                    format!("{:.2}", l.total_cents as f64 / 100.0),
                    format!("{:.2}", l.share_cents as f64 / 100.0),
                ])?;
            }
        }
        Ok(())
    })
}

pub fn export_summary(_db: &Db, path: &str, statements: &[Statement], year: i32) -> Result<(), Box<dyn std::error::Error>> {
    write_csv(path, &["Einheit", "Mieter", "Jahr", "Summe Anteil EUR", "Vorauszahlung EUR", "Saldo EUR"], |w| {
        for s in statements {
            if s.vacant { continue; }
            let tname = s.tenant.as_ref().map(|t| t.tenant_name.clone()).unwrap_or_default();
            w.write_record(&[
                s.unit.label.clone(),
                tname,
                year.to_string(),
                format!("{:.2}", s.total_share_cents as f64 / 100.0),
                format!("{:.2}", s.prepayment_cents as f64 / 100.0),
                format!("{:.2}", s.balance_cents as f64 / 100.0),
            ])?;
        }
        Ok(())
    })
}
