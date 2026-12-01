//! Belege & Rechnungen: Scans ablegen, Kostenarten zuordnen und ins
//! Jahres-ZIP packen.
//!
//! Ablage (immer neben der Datenbank, damit alles an einem Platz liegt):
//! `belege/<jahr>/<objekt>/2025-10-10_Muellabfuhr.pdf`

use std::path::{Path, PathBuf};

/// Dateitypen, die als Beleg akzeptiert werden (Scans und Handyfotos).
pub const SUPPORTED_EXT: [&str; 9] = [
    "pdf", "jpg", "jpeg", "png", "tif", "tiff", "webp", "bmp", "gif",
];

pub fn is_supported(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| SUPPORTED_EXT.contains(&e.to_lowercase().as_str()))
        .unwrap_or(false)
}

fn base_dir(db_path: &str) -> PathBuf {
    Path::new(db_path)
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Wurzelordner aller Belege (neben der Datenbank).
pub fn belege_root(db_path: &str) -> PathBuf {
    base_dir(db_path).join("belege")
}

/// Legt die Ordner an, die das Programm braucht. Mehrfaches Aufrufen ist
/// unschaedlich – fehlende Ordner entstehen so bei jedem Start neu, egal
/// in welches Verzeichnis der Anwender das Programm kopiert hat.
pub fn ensure_dirs(db_path: &str) {
    let base = base_dir(db_path);
    for d in ["belege", "backups"] {
        let dir = base.join(d);
        if let Err(e) = std::fs::create_dir_all(&dir) {
            eprintln!("Ordner {} konnte nicht angelegt werden: {}", dir.display(), e);
        }
    }
}

/// Dateisystemtauglicher Name: Umlaute werden ersetzt, Sonderzeichen zu "_".
/// "Müllabfuhr / 2024" wird zu "Muellabfuhr_2024".
pub fn slug(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        match ch {
            'ä' => out.push_str("ae"),
            'Ä' => out.push_str("Ae"),
            'ö' => out.push_str("oe"),
            'Ö' => out.push_str("Oe"),
            'ü' => out.push_str("ue"),
            'Ü' => out.push_str("Ue"),
            'ß' => out.push_str("ss"),
            c if c.is_alphanumeric() || c == '-' => out.push(c),
            _ => {
                if !out.is_empty() && !out.ends_with('_') {
                    out.push('_');
                }
            }
        }
    }
    let t = out.trim_matches('_').to_string();
    if t.is_empty() { "Beleg".to_string() } else { t }
}

/// Ordnername des Objekts (z.B. "Haus_Wallesau").
pub fn object_slug(name: &str, id: i64) -> String {
    if name.trim().is_empty() {
        format!("Objekt_{}", id)
    } else {
        slug(name)
    }
}

pub fn year_object_dir(root: &Path, year: i32, object_slug: &str) -> PathBuf {
    root.join(year.to_string()).join(object_slug)
}

/// Kopiert eine Datei in den Belege-Ordner und vergibt dabei einen sauberen
/// Dateinamen (`stem` + Endung). Existiert der Name schon, wird `_2`, `_3` …
/// angehaengt. Das Original bleibt unangetastet.
/// Liefert (Dateiname, vollstaendiger Pfad).
pub fn import_file(
    root: &Path,
    year: i32,
    object_slug: &str,
    src: &Path,
    stem: &str,
) -> Result<(String, String), String> {
    let dir = year_object_dir(root, year, object_slug);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Ordner {}: {}", dir.display(), e))?;

    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .unwrap_or_else(|| "dat".to_string());
    let stem = slug(stem);

    let mut n = 1;
    let mut target = dir.join(format!("{}.{}", stem, ext));
    while target.exists() {
        n += 1;
        target = dir.join(format!("{}_{}.{}", stem, n, ext));
    }

    std::fs::copy(src, &target)
        .map_err(|e| format!("Kopieren nach {}: {}", target.display(), e))?;
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Beleg")
        .to_string();
    Ok((file_name, target.to_string_lossy().to_string()))
}

pub fn remove_file(path: &str) {
    let _ = std::fs::remove_file(path);
}

pub fn file_size(path: &str) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

pub fn human_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    }
}

pub fn icon_for(name: &str) -> &'static str {
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .unwrap_or_default();
    if ext == "pdf" { "📄" } else { "🖼" }
}

/// Dateiname fuer den ZIP-Eintrag: Endung bleibt erhalten, Rest wird gesaeubert.
pub fn zip_name(file_name: &str) -> String {
    let p = Path::new(file_name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("Beleg");
    let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("");
    let s = slug(stem);
    if ext.is_empty() { s } else { format!("{}.{}", s, ext) }
}

/// Alle unterstuetzten Dateien eines Ordners, alphabetisch sortiert.
pub fn collect_files(dir: &Path, recursive: bool) -> Vec<PathBuf> {
    fn walk(dir: &Path, recursive: bool, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return; };
        let mut files: Vec<PathBuf> = Vec::new();
        let mut dirs: Vec<PathBuf> = Vec::new();
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if is_supported(&p) {
                files.push(p);
            }
        }
        files.sort();
        dirs.sort();
        out.extend(files);
        if recursive {
            for d in dirs {
                walk(&d, true, out);
            }
        }
    }

    let mut out = Vec::new();
    walk(dir, recursive, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_macht_dateinamen_sicher() {
        assert_eq!(slug("Müllabfuhr"), "Muellabfuhr");
        assert_eq!(slug("Haus Wallesau / Whg. 1"), "Haus_Wallesau_Whg_1");
        assert_eq!(slug("  "), "Beleg");
        assert_eq!(slug("Öl-Heizung 2024/25"), "Oel-Heizung_2024_25");
        assert_eq!(zip_name("2025-10-10_Muellabfuhr.pdf"), "2025-10-10_Muellabfuhr.pdf");
        assert_eq!(zip_name("Rechnung Müller (Scan).JPG"), "Rechnung_Mueller_Scan.JPG");
    }

    #[test]
    fn import_vergibt_eindeutige_namen() {
        let root = std::env::temp_dir().join(format!("nk_receipts_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let src = root.join("scan.pdf");
        std::fs::write(&src, b"%PDF-1.4 test").unwrap();

        let (n1, p1) = import_file(&root, 2025, "Haus_Wallesau", &src, "2025-10-10_Muellabfuhr").unwrap();
        let (n2, _p2) = import_file(&root, 2025, "Haus_Wallesau", &src, "2025-10-10_Muellabfuhr").unwrap();

        assert_eq!(n1, "2025-10-10_Muellabfuhr.pdf");
        assert_eq!(n2, "2025-10-10_Muellabfuhr_2.pdf");
        assert!(Path::new(&p1).starts_with(&root));
        let _ = std::fs::remove_dir_all(&root);
    }
}
