# 🦊 NebenkostenFux 2.0.0 — Nebenkostenabrechnung für Vermieter

Kostenlose, werbefreie Nebenkostenabrechnung für private Vermieter.
Native Desktop-App für **Windows** und **Linux**, geschrieben in **Rust** (egui/eframe) —
kein Browser, kein Electron, keine Cloud, kein Konto, keine Telemetrie.

Alle Daten liegen in **einer einzigen lokalen SQLite-Datei** (`nebenkosten.db`), die man
einfach auf einen USB-Stick kopieren kann.

![Screenshot](download/linux/1.png)

## 📥 Download (Version 2.0.0)

Die aktuellen Dateien liegen unter **[Releases](https://github.com/K-Eckstein/nebenkosten-abrechnung-in-rust/releases/latest)**:

| System | Datei | Hinweis |
|---|---|---|
| Windows | `Nebenkostenabrechnung-Portable.exe` | portabel, keine Installation, kein Setup |
| Linux | `Nebenkostenabrechnung-2.0.0.AppImage` | vor dem Start `chmod +x` |

**Quellcode:** ab Version 2.0.0 liegt der komplette Quelltext im Ordner [`nebenkosten/`](nebenkosten).
Zusätzlich erzeugt GitHub zu jedem Tag automatisch `zip`/`tar.gz`-Pakete (Source code).

Screenshots, Anleitung (`liesmich`), Beschreibung und Changelog liegen zusätzlich im Ordner
[`download/`](download):

- [`download/windows/`](download/windows) — EXE, Screenshots 1–19, liesmich, beschreibung, changelog
- [`download/linux/`](download/linux) — AppImage, Screenshots 1–19, liesmich, beschreibung, changelog

## ⚠️ Wichtig für Nutzer von 1.9.x: CO₂-Korrektur

In 1.9.2 rechnete die Abrechnung die CO₂-Einstufung mit der Fläche der **einzelnen Wohnung**,
der Reiter „CO₂-Aufteilung" dagegen mit der Summe der vermieteten Flächen. Folge: In der
Abrechnung landete fast jede Wohnung in Stufe 10 mit 95 % Vermieteranteil, während der Reiter
beispielsweise 10 % zeigte.

Maßgeblich ist nach § 5 CO2KostAufG der spezifische Ausstoß **des Gebäudes** (Gesamtemissionen
÷ Gebäudefläche). In 2.0.0 rechnen Reiter, Abrechnung, PDF und Excel deshalb gleich: eine
Einstufung für alle Wohnungen, überall derselbe Prozentsatz. Ist im Objekt keine Gebäudefläche
eingetragen, gilt die Summe aller Einheiten.

**Bitte nach dem Update die Abrechnung neu erzeugen**, wenn in 1.9.2 bereits ein CO₂-Anteil
ausgewiesen wurde.

Zusätzlich: Bei einer Ölheizung gehört in den Emissionsfaktor **0,26640** (bzw. 0,2968 für die
Brutto-Liter-Berechnung), nicht der Erdgas-Standardwert 0,20088 — sonst kommt eine zu gute
Stufe heraus.

Die Vorgängerversion 1.9.2 bleibt als Release
[1.9.2](https://github.com/K-Eckstein/nebenkosten-abrechnung-in-rust/releases/tag/1.9.2) verfügbar.

## ✨ Funktionen

- **Übersicht als Startseite**: Kennzahlen (Objekte, Kosten mit Mieteranteil, Mieter-Saldo,
  überfällige Fristen), Kachel je Objekt mit Status, Erste-Schritte-Checkliste, Liquidität
- **Stammdaten**: beliebig viele Objekte, Wohneinheiten und Mieterperioden (inkl.
  Namenshistorie, Mieter-Nummern, eigenen Adressen, Logo/Briefkopf)
- **Kosten & Umlageschlüssel**: alle BetrKV-Kostenarten, unbegrenzt erweiterbar; Verteilung nach
  Wohnfläche, Personen, Verbrauch, Belegungstagen, 2-Schlüssel-Mix (z. B. 30/70 nach
  HeizkostenV) oder freier Bezugsfläche
- **CO₂-Aufteilung** (CO2KostAufG): Stufenmodell 1–10, Vermieteranteil inkl. 19 % MwSt. aus der
  Öl-/Gasrechnung, korrekt von den Heizkosten abgezogen — Einstufung über die Gebäudefläche
- **Wärmepumpe**: Vorlage und Aufteilungshelfer, um einen Strombetrag nach Wärmemengen (kWh)
  oder Prozenten auf Heizung und Warmwasser zu verteilen
- **Zählerwechsel**: mehrere Zähler pro Einheit im laufenden Jahr, Verbrauch wird summiert
- **Teilabrechnung bei Mieterwechsel**: je Mieterperiode eine eigene Abrechnung, tagesgenau
  (Tage/365), Vorauszahlung je Periode erfassbar
- **Centgenau**: Rundungsausgleich, Leerstand, Vorschläge für neue Vorauszahlungen
- **PDF & Druck**: Mieteranschreiben (mit Logo), Vermieter-Übersicht, Vorauszahlungs-Schreiben
  nach § 560 Abs. 4 BGB, Prüfprotokoll
- **Nachweis & Verlauf**: jede erzeugte Abrechnung mit Datum und SHA-256-Prüfsumme, automatisches
  Logbuch aller Änderungen
- **Export**: CSV, Excel (.xlsx), Jahres-ZIP-Archiv für die 10-jährige Aufbewahrung
- **Fristen-Manager**: gesetzliche Abrechnungsfrist je Objekt und Jahr mit Erinnerung

## 🔨 Selbst bauen

Voraussetzungen: Rust (stable), unter Linux zusätzlich
`libgtk-3-dev`, `libxkbcommon-dev`, `pkg-config`, `build-essential`.

```bash
cd nebenkosten
cargo build --release     # ergibt target/release/nebenkosten
cargo test                # 47 Tests
```

AppImage: `cargo install cargo-appimage && cargo appimage`
Windows-Cross-Build (von Linux): `cargo xwin build --release --target x86_64-pc-windows-msvc`

Weitere Skripte: `build.sh` (Linux), `build.bat` (Windows), `install.sh`.

## 🗂️ Projektstruktur

```
nebenkosten/
  src/db.rs            Schema, Migrationen, SCHEMA_VERSION
  src/models.rs        Datenmodelle (serde, Defaults)
  src/calc.rs          Abrechnungslogik
  src/co2.rs           CO₂-Stufenmodell (CO2KostAufG)
  src/waermepumpe.rs   Aufteilung Heizstrom Heizung/Warmwasser
  src/pdf.rs           PDF-Erzeugung
  src/xlsx_export.rs   Excel-Export
  src/backup.rs        Sicherung/Wiederherstellung
  src/snapshot.rs      Nachweis erstellter Abrechnungen
  src/ui/              Oberfläche (egui), pro Tab eine Datei
CHANGELOG.md           Versionshistorie
```

## 🔐 Datenbank-Kompatibilität

Die Datenbank ist das Eigentum des Nutzers: Schemaänderungen sind ausschließlich **additiv**
(neue Tabellen, neue Spalten mit Default), `SCHEMA_VERSION` bleibt 2. Eine 2.0-Datenbank lässt
sich auch mit 1.9.2 weiter öffnen; ältere Datenbanken werden beim Start automatisch ergänzt,
ohne Datenverlust. Kein WAL-Modus — die Ablage bleibt eine einzige, kopierbare Datei.

## 📄 Lizenz

GNU Affero General Public License v3.0 (`LICENSE`) — Nutzung frei, auch gewerblich; Weitergabe
oder Betrieb als Netz-Dienst verlangt offenen Quellcode.

Software aus eigener Vermieter-Praxis. Keine Rechts- oder Steuerberatung, Nutzung auf eigene
Gefahr. Freiwillige Kaffeekasse: <https://www.paypal.me/KaffekasseNebenkoste>
