use std::fs;
use std::io::Write;
use std::path::Path;

pub fn backup_database(db_path: &str, target: &str) -> Result<(), Box<dyn std::error::Error>> {
    if !Path::new(db_path).exists() {
        return Err(format!("Datenbank nicht gefunden: {}", db_path).into());
    }
    let target = if !target.to_lowercase().ends_with(".db") {
        format!("{}.db", target)
    } else { target.to_string() };
    if same_file(db_path, &target) {
        return Err("Das Ziel ist die aktuelle Datenbank selbst – bitte einen anderen Dateinamen wählen.".into());
    }
    fs::copy(db_path, &target)?;
    Ok(())
}

/// Prueft, ob zwei Pfade auf dieselbe Datei zeigen (auch ueber Symlinks).
fn same_file(a: &str, b: &str) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

pub fn restore_database(backup_path: &str, db_path: &str) -> Result<(), Box<dyn std::error::Error>> {
    if !Path::new(backup_path).exists() {
        return Err(format!("Backup nicht gefunden: {}", backup_path).into());
    }
    validate_backup_file(backup_path)?;
    if Path::new(db_path).exists() {
        let bak = format!("{}.bak", db_path);
        fs::copy(db_path, &bak)?;
    }
    fs::copy(backup_path, db_path)?;
    Ok(())
}

/// Prueft, ob eine Datei wirklich eine Nebenkosten-Datenbank (oder ein
/// Backup-ZIP mit einer Datenbank darin) ist. Verhindert, dass der Anwender
/// versehentlich ein PDF, ein Foto oder eine fremde Datei auswaehlt und damit
/// die eigene Datenbank ueberschreibt.
pub fn validate_backup_file(path: &str) -> Result<(), String> {
    const SQLITE_HEAD: &[u8; 16] = b"SQLite format 3\0";
    use std::io::Read;

    let lower = path.to_lowercase();
    if lower.ends_with(".zip") {
        let file = fs::File::open(path).map_err(|e| format!("Datei nicht lesbar: {}", e))?;
        let mut zip = zip::ZipArchive::new(file)
            .map_err(|e| format!("Kein gültiges ZIP-Backup: {}", e))?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
            if entry.name().to_lowercase().ends_with(".db") {
                let mut head = [0u8; 16];
                entry.read_exact(&mut head)
                    .map_err(|_| "Die Datenbank im ZIP ist leer oder beschädigt.".to_string())?;
                if &head != SQLITE_HEAD {
                    return Err("Die Datei im ZIP ist keine SQLite-Datenbank.".into());
                }
                return Ok(());
            }
        }
        return Err("Im ZIP ist keine nebenkosten.db enthalten.".into());
    }

    let mut f = fs::File::open(path).map_err(|e| format!("Datei nicht lesbar: {}", e))?;
    let mut head = [0u8; 16];
    f.read_exact(&mut head)
        .map_err(|_| "Die Datei ist zu klein für eine Nebenkosten-Datenbank.".to_string())?;
    if &head != SQLITE_HEAD {
        return Err("Das ist keine Nebenkosten-Datenbank (SQLite-Datei erwartet).".into());
    }

    // Gegenprobe: Die typische Tabelle muss existieren (rein lesend)
    let conn = rusqlite::Connection::open_with_flags(
        path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("Datei lässt sich nicht öffnen: {}", e))?;
    let found: Option<String> = conn.query_row(
        "SELECT name FROM sqlite_master WHERE type='table' AND name='property'",
        [], |r| r.get(0)).ok();
    if found.is_none() {
        return Err("Die Datei enthält keine Nebenkosten-Tabellen.".into());
    }
    Ok(())
}

/// Erstellt automatisch ein Backup der Datenbank im Standard-Backup-Ordner.
/// Behaelt die letzten `keep` Backups, aeltere werden geloescht.
/// Gibt den Pfad des erzeugten Backups zurueck.
pub fn auto_backup(db_path: &str, keep: usize) -> Result<String, Box<dyn std::error::Error>> {
    if !Path::new(db_path).exists() {
        return Err(format!("Datenbank nicht gefunden: {}", db_path).into());
    }

    // Backup-Ordner direkt neben der DB (nicht mehr in ~/.local/share)
    let db_parent = Path::new(db_path).parent().unwrap_or(Path::new("."));
    let backup_dir = db_parent.join("backups");
    std::fs::create_dir_all(&backup_dir)?;

    let ts = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
    let filename = format!("nebenkosten_{}.db", ts);
    let target = backup_dir.join(&filename);

    fs::copy(db_path, &target)?;

    // Alte Backups aufraeumen (die letzten `keep` behalten)
    if let Ok(entries) = std::fs::read_dir(&backup_dir) {
        let mut files: Vec<std::path::PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension().map(|e| e == "db").unwrap_or(false)
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n.starts_with("nebenkosten_"))
                        .unwrap_or(false)
            })
            .collect();
        files.sort();
        while files.len() > keep {
            if let Some(old) = files.first().cloned() {
                let _ = std::fs::remove_file(&old);
                files.remove(0);
            } else {
                break;
            }
        }
    }

    Ok(target.to_string_lossy().to_string())
}

/// Sicherung **mit Belegen**: eine ZIP mit der Datenbank und dem kompletten
/// `belege/`-Ordner. Wird nur auf Klick erstellt (die Auto-Backups beim
/// Beenden bleiben bewusst reine .db-Dateien, damit sie schnell sind).
/// Liefert (Anzahl Belegdateien, unkomprimierte Bytes).
pub fn backup_with_receipts(
    db_path: &str,
    target: &str,
) -> Result<(usize, u64), Box<dyn std::error::Error>> {
    if !Path::new(db_path).exists() {
        return Err(format!("Datenbank nicht gefunden: {}", db_path).into());
    }
    let target = if !target.to_lowercase().ends_with(".zip") {
        format!("{}.zip", target)
    } else {
        target.to_string()
    };

    let file = fs::File::create(&target)?;
    let mut zip = zip::ZipWriter::new(file);
    let options: zip::write::FileOptions<()> = zip::write::FileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .unix_permissions(0o644);

    zip.start_file("nebenkosten.db", options)?;
    zip.write_all(&fs::read(db_path)?)?;

    let root = crate::receipts::belege_root(db_path);
    let mut count = 0usize;
    let mut bytes = 0u64;
    add_dir_to_zip(&mut zip, &root, "belege", options, &mut count, &mut bytes)?;

    zip.finish()?;
    Ok((count, bytes))
}

fn add_dir_to_zip(
    zip: &mut zip::ZipWriter<fs::File>,
    dir: &Path,
    prefix: &str,
    options: zip::write::FileOptions<()>,
    count: &mut usize,
    bytes: &mut u64,
) -> Result<(), Box<dyn std::error::Error>> {
    let Ok(entries) = fs::read_dir(dir) else { return Ok(()); };
    let mut items: Vec<std::path::PathBuf> = entries.flatten().map(|e| e.path()).collect();
    items.sort();
    for p in items {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("datei").to_string();
        if p.is_dir() {
            add_dir_to_zip(zip, &p, &format!("{}/{}", prefix, name), options, count, bytes)?;
        } else if let Ok(data) = fs::read(&p) {
            zip.start_file(format!("{}/{}", prefix, name), options)?;
            zip.write_all(&data)?;
            *count += 1;
            *bytes += data.len() as u64;
        }
    }
    Ok(())
}

/// Stellt ein Backup wieder her. Unterstuetzt sowohl reine `.db`-Dateien als
/// auch ZIP-Backups (Datenbank + `belege/`). Gibt die Anzahl
/// wiederhergestellter Dateien zurueck.
pub fn restore_from_zip(zip_path: &str, db_path: &str) -> Result<usize, Box<dyn std::error::Error>> {
    let file = fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    let base = Path::new(db_path)
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| std::path::PathBuf::from("."));

    let mut restored = 0usize;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let name = entry.name().to_string();
        if name.contains("..") || name.starts_with('/') {
            continue; // kein Ausbrechen aus dem Zielordner
        }
        if name == "nebenkosten.db" {
            let mut out = fs::File::create(db_path)?;
            std::io::copy(&mut entry, &mut out)?;
            restored += 1;
        } else if let Some(rel) = name.strip_prefix("belege/") {
            let target = base.join("belege").join(rel);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut out = fs::File::create(&target)?;
            std::io::copy(&mut entry, &mut out)?;
            restored += 1;
        }
    }
    Ok(restored)
}

fn db_dir(db_path: &str) -> Option<std::path::PathBuf> {
    std::path::Path::new(db_path).parent().map(|p| p.to_path_buf())
}

/// Markiert einen Restore, der beim naechsten Programmstart ausgefuehrt wird.
pub fn set_pending_restore(db_path: &str, backup_path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let dir = db_dir(db_path).ok_or("Kein DB-Verzeichnis gefunden")?;
    let marker = dir.join("restore_pending.txt");
    std::fs::write(&marker, backup_path)?;
    Ok(())
}

/// Prueft, ob ein Restore vorgemerkt ist (ohne ihn auszufuehren).
pub fn has_pending_restore(db_path: &str) -> bool {
    db_dir(db_path)
        .map(|d| d.join("restore_pending.txt").exists())
        .unwrap_or(false)
}

/// Fuehrt einen vorgemerkten Restore aus (falls vorhanden).
/// Wird von main() beim Programmstart aufgerufen, BEVOR die DB geoeffnet wird.
pub fn apply_pending_restore_if_any(db_path: &str) -> Result<Option<String>, Box<dyn std::error::Error>> {
    let Some(dir) = db_dir(db_path) else { return Ok(None); };
    let marker = dir.join("restore_pending.txt");
    if !marker.exists() { return Ok(None); }

    let backup_path = std::fs::read_to_string(&marker)?.trim().to_string();

    if !Path::new(&backup_path).exists() {
        let _ = std::fs::remove_file(&marker);
        return Err(format!("Backup nicht gefunden: {}", backup_path).into());
    }

    // Wichtig: Nur echte Datenbanken uebernehmen. Sonst bliebe das Programm
    // mit einer unlesbaren Datei zurueck (der Anwender hat z. B. ein PDF
    // ausgewaehlt). Die vorhandene Datenbank bleibt dann unveraendert.
    if let Err(msg) = validate_backup_file(&backup_path) {
        let _ = std::fs::remove_file(&marker);
        return Err(format!(
            "Backup abgelehnt, vorhandene Daten bleiben unverändert: {}", msg).into());
    }

    // Nicht die laufende Datenbank ueber sich selbst kopieren (Datenverlust).
    if same_file(db_path, &backup_path) {
        let _ = std::fs::remove_file(&marker);
        return Err("Das gewählte Backup ist die laufende Datenbank selbst.".into());
    }

    // Aktuelle DB als .bak sichern
    if Path::new(db_path).exists() {
        let _ = std::fs::copy(db_path, format!("{}.bak", db_path));
    }

    // WICHTIG: WAL- und SHM-Dateien loeschen, sonst mischen sich alte Daten rein
    let _ = std::fs::remove_file(format!("{}-wal", db_path));
    let _ = std::fs::remove_file(format!("{}-shm", db_path));

    // Restore: ZIP-Backup (DB + belege/) oder reine .db-Datei
    if backup_path.to_lowercase().ends_with(".zip") {
        restore_from_zip(&backup_path, db_path)?;
    } else {
        fs::copy(&backup_path, db_path)?;
    }

    // Marker entfernen
    let _ = std::fs::remove_file(&marker);

    Ok(Some(backup_path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_pruefung_lehnt_fremddateien_ab() {
        let p = std::env::temp_dir().join(format!(
            "nk_fake_{}_{}.db", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::write(&p, b"%PDF-1.4 kein Backup").unwrap();
        assert!(validate_backup_file(p.to_str().unwrap()).is_err());
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn backup_pruefung_akzeptiert_eigene_datenbank() {
        let p = std::env::temp_dir().join(format!(
            "nk_ok_{}_{}.db", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        {
            let _db = crate::db::Db::open(p.to_str().unwrap()).unwrap();
        }
        assert!(validate_backup_file(p.to_str().unwrap()).is_ok());
        let _ = std::fs::remove_file(&p);
    }
}
