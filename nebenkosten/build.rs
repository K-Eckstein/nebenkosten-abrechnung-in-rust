//! Bettet das Programm-Icon in die Windows-EXE ein (Explorer-Symbol).
//!
//! Wichtig: In einem Build-Skript beschreibt `#[cfg(windows)]` den **Host**,
//! nicht das Ziel. Deshalb wird hier die Zielplattform über die Umgebungs-
//! variable `CARGO_CFG_TARGET_OS` geprüft – so bleibt der Linux-Build
//! unberührt.
//!
//! Schlägt das Einbetten fehl (z. B. weil kein Resource-Compiler vorhanden
//! ist), wird nur eine Warnung ausgegeben: das Programm läuft trotzdem und
//! setzt sein Fenster-Icon zur Laufzeit aus `icon.png`.

fn main() {
    println!("cargo:rerun-if-changed=icon.ico");
    println!("cargo:rerun-if-changed=icon.png");

    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let mut res = winresource::WindowsResource::new();
    res.set_icon("icon.ico");
    res.set("ProductName", "NebenkostenFux");
    res.set("FileDescription", "NebenkostenFux – Nebenkostenabrechnung");
    res.set("LegalCopyright", "NebenkostenFux");
    if let Err(e) = res.compile() {
        println!("cargo:warning=Icon konnte nicht in die EXE eingebettet werden: {}", e);
    }
}
