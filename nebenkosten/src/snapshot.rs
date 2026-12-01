//! Abrechnungs-Snapshot: unveraenderliches Abbild jeder erstellten Abrechnung.
//!
//! Zweck: Ein PDF ist eine Datei – aber spaeter laesst sich nicht mehr zeigen,
//! auf welchen Zahlen es beruhte, wenn zwischenzeitlich Belege oder Zaehler-
//! staende korrigiert wurden. Deshalb wird bei jedem Export der komplette
//! Rechenstand als JSON mit SHA-256 in der Datenbank abgelegt.
//!
//! Regeln (siehe Pflichtenheft L.3):
//!   * nur INSERT, nie UPDATE/DELETE bestehender Daten
//!   * rein additiv – aeltere Programmversionen ignorieren die Tabelle
//!   * PDF-Ausgabe bleibt unveraendert (der Snapshot speist nur die Wiederholung)

use crate::db::Db;
use crate::models::*;
use sha2::{Digest, Sha256};

/// Version der Payload-Struktur. Erhoehen, wenn sich das JSON-Format aendert –
/// alte Snapshots bleiben dann lesbar (format_version wird mitgespeichert).
pub const FORMAT_VERSION: i64 = 1;

/// Baut die Payload aus dem aktuellen Rechenstand.
pub fn build_payload(property: &Property, statements: &[crate::calc::Statement],
                     year: i32, total_costs_cents: i64) -> SnapshotPayload {
    let total_share_cents = statements.iter().map(|s| s.total_share_cents).sum();
    SnapshotPayload {
        format_version: FORMAT_VERSION,
        created_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        created_with: format!("{} v{}", crate::APP_NAME, crate::APP_VERSION),
        year,
        property: property.clone(),
        statements: statements.to_vec(),
        total_costs_cents,
        total_share_cents,
    }
}

/// SHA-256 ueber die serialisierte Payload (hex).
pub fn hash_payload(payload_json: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(payload_json.as_bytes());
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{:02x}", b)).collect()
}

/// Prueft, ob die gespeicherte Payload noch zum gespeicherten Hash passt.
/// `true` = unveraendert, `false` = nachtraeglich manipuliert/beschaedigt.
pub fn verify(snapshot: &BillingSnapshot) -> bool {
    hash_payload(&snapshot.payload_json) == snapshot.hash
}

/// Serialisiert die Payload (kompakt, damit die DB klein bleibt).
pub fn payload_json(payload: &SnapshotPayload) -> Result<String, String> {
    serde_json::to_string(payload).map_err(|e| format!("Snapshot konnte nicht erzeugt werden: {}", e))
}

/// Liest eine Payload aus einem Snapshot.
pub fn parse_payload(snapshot: &BillingSnapshot) -> Result<SnapshotPayload, String> {
    serde_json::from_str(&snapshot.payload_json)
        .map_err(|e| format!("Snapshot nicht lesbar (Format {}): {}", snapshot.format_version, e))
}

/// Kurzweg: Rechenstand als Snapshot speichern.
///
/// `kind`: "single" | "all" | "zip". Fehler werden zurueckgegeben, damit der
/// Aufrufer sie melden kann (der Export selbst gilt trotzdem als gelungen).
pub fn store(db: &Db, property: &Property, statements: &[crate::calc::Statement],
             year: i32, kind: &str, unit_id: Option<i64>, note: &str) -> Result<i64, String> {
    let total_costs = db.total_costs(property.id, year);
    let payload = build_payload(property, statements, year, total_costs);
    let json = payload_json(&payload)?;
    let hash = hash_payload(&json);
    db.save_billing_snapshot(property.id, year, kind, unit_id, &json, &hash, note)
        .map_err(|e| format!("Snapshot konnte nicht gespeichert werden: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload() -> SnapshotPayload {
        let mut prop = Property::default();
        prop.id = 1;
        prop.name = "Mehrfamilienhaus Lindenweg".into();
        SnapshotPayload {
            format_version: FORMAT_VERSION,
            created_at: "2026-11-28 10:00:00".into(),
            created_with: "NebenkostenFux v2.0.0".into(),
            year: 2025,
            property: prop,
            statements: Vec::new(),
            total_costs_cents: 123_456,
            total_share_cents: 100_000,
        }
    }

    #[test]
    fn payload_roundtrip_bleibt_gleich() {
        let p = payload();
        let json = payload_json(&p).unwrap();
        let back: SnapshotPayload = serde_json::from_str(&json).unwrap();
        assert_eq!(back.year, 2025);
        assert_eq!(back.total_costs_cents, 123_456);
        assert_eq!(back.property.name, "Mehrfamilienhaus Lindenweg");
    }

    /// Voller Weg: rechnen → Snapshot speichern → wiederfinden → PDF daraus.
    #[test]
    fn snapshot_wird_gespeichert_wiederfindbar_und_druckbar() {
        let mut db = Db::open_in_memory().unwrap();
        let pid = db.insert_property_for_test("Mehrfamilienhaus Lindenweg");
        let cid = db.insert_cost_type_for_test("Grundsteuer");
        let uid = db.insert_unit_for_test(pid, "EG links", 78.0);
        db.set_cost_entry(pid, cid, 2025, 120_000).unwrap();
        db.conn.execute(
            "INSERT INTO tenant_period (unit_id, tenant_name, lease_start, persons) VALUES (?1,'Familie Huber','2025-01-01',3)",
            rusqlite::params![uid]).unwrap();

        let prop = db.list_properties().unwrap().into_iter().next().unwrap();
        let stmts = crate::calc::calculate(&db, pid, 2025);
        assert!(!stmts.is_empty());

        let id = store(&db, &prop, &stmts, 2025, "all", None, "Test").unwrap();
        let sn = db.billing_snapshot(id).unwrap();
        assert!(verify(&sn), "frischer Snapshot muss gueltig sein");

        let payload = parse_payload(&sn).unwrap();
        assert_eq!(payload.statements.len(), stmts.len());
        assert_eq!(payload.total_share_cents,
                   stmts.iter().map(|s| s.total_share_cents).sum::<i64>());
        assert_eq!(payload.property.name, "Mehrfamilienhaus Lindenweg");

        // Nachweis-PDF aus dem Snapshot erzeugen (nicht aus der Live-DB)
        let dir = std::env::temp_dir().join(format!("nk_snap_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("nachweis.pdf");
        crate::pdf::generate_archive_pdf(&path.to_string_lossy(), &payload.property,
                                         &payload.statements, payload.year).unwrap();
        let size = std::fs::metadata(&path).unwrap().len();
        assert!(size > 1000, "PDF muss Inhalt haben, ist {} Bytes", size);
        let _ = std::fs::remove_file(&path);
    }

    /// Abwaertskompatibilitaet: Snapshots aus 2.0.0 kennen das Feld
    /// `not_allocable_cents` nicht – sie muessen weiter lesbar bleiben und
    /// duerfen die Pruefsumme nicht kaputtmachen.
    #[test]
    fn alter_snapshot_ohne_vermieteranteil_bleibt_lesbar() {
        let mut db = Db::open_in_memory().unwrap();
        let pid = db.insert_property_for_test("Mehrfamilienhaus Lindenweg");
        let cid = db.insert_cost_type_for_test("Grundsteuer");
        let uid = db.insert_unit_for_test(pid, "EG links", 50.0);
        db.set_cost_entry(pid, cid, 2025, 100_000).unwrap();
        db.conn.execute(
            "INSERT INTO tenant_period (unit_id, tenant_name, lease_start, persons) VALUES (?1,'Familie Huber','2025-01-01',2)",
            rusqlite::params![uid]).unwrap();

        let stmts = crate::calc::calculate(&db, pid, 2025);
        let json = serde_json::to_string(&stmts).unwrap();

        // Feld entfernen = Zustand einer alten Abrechnung
        let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
        v.get_mut(0).and_then(|x| x.as_object_mut())
            .map(|o| o.remove("not_allocable_cents"));
        let ohne = serde_json::to_string(&v).unwrap();
        assert!(!ohne.contains("not_allocable_cents"));

        let back: Vec<crate::calc::Statement> = serde_json::from_str(&ohne).unwrap();
        assert_eq!(back.len(), stmts.len());
        assert_eq!(back[0].total_share_cents, 100_000);
        assert_eq!(back[0].not_allocable_cents, 0, "Standardwert bei alten Snapshots");
    }

    #[test]
    fn hash_erkennt_manipulation() {
        let json = payload_json(&payload()).unwrap();
        let hash = hash_payload(&json);
        let mut snap = BillingSnapshot::default();
        snap.payload_json = json.clone();
        snap.hash = hash.clone();
        assert!(verify(&snap), "unveraenderter Snapshot muss gueltig sein");

        // Ein einziges Zeichen im Betrag aendern -> Hash passt nicht mehr
        snap.payload_json = json.replace("123456", "999456");
        assert!(!verify(&snap), "manipulierter Snapshot muss auffallen");
        assert_eq!(hash.len(), 64, "SHA-256 hex hat 64 Zeichen");
    }
}
