// Unter Windows kein Konsolenfenster neben der GUI anzeigen
#![windows_subsystem = "windows"]

mod archive;
mod backup;
mod calc;
mod checks;
mod co2;
mod csv_export;
mod db;
mod deadlines;
mod models;
mod pdf;
mod portfolio;
mod receipts;
mod snapshot;
mod waermepumpe;
mod xlsx_export;
mod ui;

/// Zentrale Versionsangabe aus Cargo.toml – wird in der Seitenleiste,
/// in der Hilfe und in den Einstellungen angezeigt.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Anzeigename des Programms (oben im Fenster, Hilfe, Einstellungen).
/// Bewusst nur Kosmetik: Binary, Datenordner und DB-Datei heissen weiter
/// "nebenkosten", damit bestehende Installationen ihre Daten finden.
pub const APP_NAME: &str = "NebenkostenFux";

/// Projektseite mit Quellcode (wird im Über-Dialog und in der Hilfe angezeigt).
pub const PROJECT_URL: &str = "https://github.com/K-Eckstein/nebenkosten-abrechnung-in-rust";

/// Kontaktadresse für Rückmeldungen und Fehlerberichte.
pub const AUTHOR_MAIL: &str = "Eckstein-Klaus@Arcor.de";

/// Fenster-Icon aus der mitgelieferten PNG-Datei (funktioniert unter Linux
/// und Windows gleich – unter Windows ersetzt das das fehlende Taskleisten-Icon).
fn load_window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../icon.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData { rgba: img.into_raw(), width, height })
}

fn main() -> eframe::Result {
    // WICHTIG: Vor dem App-Start pruefen, ob ein Restore vorgemerkt ist.
    // Das muss VOR dem Db::open() passieren, damit keine WAL-Dateien mehr da sind.
    let db_path = db::db_path();

    // Ordner anlegen: belege/ und backups/ neben der Datenbank. Passiert bei
    // jedem Start (idempotent), damit es egal ist, wohin das Programm kopiert wurde.
    eprintln!("Datenbank: {}", db_path);
    receipts::ensure_dirs(&db_path);

    // Datenpfad merken (nicht bei explizit gesetztem Datenordner), damit die
    // Daten auch nach dem Verschieben der Programmdatei gefunden werden.
    if std::env::var("NEBENKOSTEN_DATA_DIR").is_err() {
        db::remember_db_path(&db_path);
    }

    match backup::apply_pending_restore_if_any(&db_path) {
        Ok(Some(path)) => {
            eprintln!("Backup wiederhergestellt: {}", path);
        }
        Ok(None) => {}
        Err(e) => {
            eprintln!("Restore-Fehler beim Start: {}", e);
        }
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([1000.0, 640.0])
            .with_title(APP_NAME)
            .with_icon(load_window_icon().unwrap_or_default()),
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|cc| Ok(Box::new(ui::app::App::new(cc)))),
    )
}
