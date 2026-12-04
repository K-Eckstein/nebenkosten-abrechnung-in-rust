# 🦊 NebenkostenFux 2.1.1 — Nebenkostenabrechnung für Vermieter

Kostenlose, werbefreie Nebenkostenabrechnung für private Vermieter.
Native Desktop-App für **Windows** und **Linux**, geschrieben in **Rust** (egui/eframe) —
kein Browser, kein Electron, keine Cloud, kein Konto, keine Telemetrie.

Alle Daten liegen in **einer einzigen lokalen SQLite-Datei** (`nebenkosten.db`), die man
einfach auf einen USB-Stick kopieren kann.

![Screenshot](download/linux/6.png)

## 📥 Download (Version 2.1.1)

Die aktuellen Dateien liegen unter **[Releases](https://github.com/K-Eckstein/nebenkosten-abrechnung-in-rust/releases/latest)**:

| System | Datei | Hinweis |
|---|---|---|
| Windows | `nebenkosten-2.1.1.exe` | portabel, keine Installation, kein Setup |
| Linux | `nebenkosten-2.1.1.AppImage` | vor dem Start `chmod +x` |

**Quellcode:** der komplette Quelltext liegt im Ordner [`nebenkosten/`](nebenkosten).
Zusätzlich erzeugt GitHub zu jedem Tag automatisch `zip`/`tar.gz`-Pakete (Source code).

Screenshots, Anleitung (`liesmich`), Beschreibung und Changelog liegen zusätzlich im Ordner
[`download/`](download):

- [`download/windows/`](download/windows) — EXE, Screenshots 1–21, liesmich, beschreibung, changelog
- [`download/linux/`](download/linux) — AppImage, Screenshots 1–21, liesmich, beschreibung, changelog

## 🆕 Neu in 2.1.1

Nachbesserung zu 2.1.0 nach einer Rückmeldung aus der Praxis:

- **Kostenarten-Tab aufgeräumt**: Die Häkchen „Heizkosten (CO₂)" und „laut Rechnung je
  Einheit" standen an jeder Zeile und sahen aus, als bekäme jede Kostenart CO₂ und eine
  Rechnung pro Wohnung. Sie liegen jetzt im „⋯"-Menü der Zeile; gesetzte Kennzeichen
  erscheinen darunter als kurzer Hinweis.
- **„Wärmepumpe: Strom aufteilen…"** bietet nur noch passende Kostenarten an
  (Heizung bzw. Warmwasser). Frischwasser, Fernwasser, Abwasser, Müll und Grundsteuer
  waren dort fehl am Platz; für Ausnahmefälle gibt es „alle Kostenarten anzeigen".
- **Fehler behoben**: Beim Übernehmen einer Datenbank aus 2.0/1.9.x wurde „Fernwasser …"
  automatisch als Brennstoff markiert (Suchmuster „fernw") und bekam damit einen
  CO₂-Anteil. Der Nachtrag trifft jetzt nur echte Brennstoffnamen, läuft einmalig und
  räumt die falsche Markierung beim ersten Start auf.

Alle Daten bleiben erhalten, `SCHEMA_VERSION` bleibt **2**.

## Was 2.1.0 gebracht hat

- **Brauchwasser-Wärmepumpe / Solarthermie**: neue Vorlage „nur Warmwasser" — eine einzige
  Kostenart, wahlweise **100 % nach Warmwasserzähler** (m³) oder 30 % Fläche / 70 % Zähler.
  Der Strom wird nicht mehr in Heizung und Warmwasser gezwungen, wenn die Anlage nur Warmwasser
  macht. Bei Solarthermie trägt man nur den tatsächlichen Reststrom ein.
- **„Laut Rechnung je Einheit"**: Kostenarten mit eigener Rechnung pro Wohnung (typisch Müll)
  bekommen ein Häkchen und einen Block, in dem je Einheit der Rechnungsbetrag steht. Verteilt
  wird nichts; der Gesamtbetrag ergibt sich aus der Summe, die Zeile heißt auf der Abrechnung
  „… (laut Rechnung)". Leerstand mit eigener Rechnung trägt der Vermieter.
- **CO₂ nur noch auf Brennstoffkosten**: Fehler behoben, durch den der CO₂-Anteil auf *jeder*
  Kostenart mit Zählerschlüssel landete — bei den Voreinstellungen also auf Heizung, Warmwasser
  **und** Wasser gleichzeitig (2- bis 3-fach). Jetzt entscheidet das Häkchen „Heizkosten (CO₂)";
  bestehende Heizkosten werden beim ersten Start automatisch nachgetragen. Zusätzlich wird der
  CO₂-Betrag jetzt exakt von der jeweiligen Einheit abgezogen, sodass Basis + CO₂ wieder den
  gebuchten Betrag ergeben.
- **0 %** im 2-Schlüssel-Mix erlaubt („100 % nach Zähler"), Wärmemenge 0 beim Aufteilen erlaubt.
- Datenbank nur ergänzt (`unit_cost_entry`, `cost_type.is_direct`), `SCHEMA_VERSION` bleibt **2**.

Ausführlich: [CHANGELOG.md](CHANGELOG.md) · [RELEASE-NOTES-2.1.1.md](RELEASE-NOTES-2.1.1.md)

## ⚠️ Wichtig für Nutzer von 1.9.x (CO₂-Korrektur aus 2.0)

In 1.9.2 rechnete die Abrechnung die CO₂-Einstufung mit der Fläche der **einzelnen Wohnung**.
Maßgeblich ist nach § 5 CO2KostAufG der spezifische Ausstoß **des Gebäudes** (Gesamtemissionen
÷ Gebäudefläche). Seit 2.0 rechnen Reiter, Abrechnung, PDF und Excel gleich.
**Bitte nach dem Update die Abrechnung neu erzeugen**, wenn in 1.9.2 bereits ein CO₂-Anteil
ausgewiesen wurde. Bei einer Ölheizung gehört in den Emissionsfaktor **0,26640**
(bzw. 0,2968 brutto), nicht der Erdgas-Standardwert 0,20088.

## ✨ Funktionen

- **Übersicht als Startseite**: Kennzahlen (Objekte, Kosten mit Mieteranteil, Mieter-Saldo,
  überfällige Fristen), Kachel je Objekt mit Status, Erste-Schritte-Checkliste, Liquidität
- **Stammdaten**: beliebig viele Objekte, Wohneinheiten und Mieterperioden (inkl.
  Namenshistorie, Mieter-Nummern, eigenen Adressen, Logo/Briefkopf)
- **Kosten & Umlageschlüssel**: alle BetrKV-Kostenarten, unbegrenzt erweiterbar; Verteilung nach
  Wohnfläche, Personen, Verbrauch, Belegungstagen, 2-Schlüssel-Mix (z. B. 30/70 nach
  HeizkostenV), freier Bezugsfläche — oder **laut Rechnung je Einheit**
- **CO₂-Aufteilung** (CO2KostAufG): Stufenmodell 1–10, Vermieteranteil inkl. 19 % MwSt. aus der
  Öl-/Gasrechnung, korrekt von den Heizkosten abgezogen — Einstufung über die Gebäudefläche,
  Verteilung nur auf markierte Brennstoffkosten
- **Wärmepumpe**: Vorlage für „versorgt das ganze Haus" (Heizung + Warmwasser) **und** für
  Brauchwasser-Wärmepumpen (nur Warmwasser), dazu ein Helfer, der einen Strombetrag nach
  Wärmemengen (kWh) oder Prozenten aufteilt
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
cargo test                # 52 Tests
```

AppImage: `appimagetool` auf ein AppDir mit `usr/bin/nebenkosten`, Icon und `.desktop`-Datei
anwenden. Windows-Cross-Build (von Linux):
`cargo xwin build --release --target x86_64-pc-windows-msvc`

Weitere Skripte: `build.sh` (Linux), `build.bat` (Windows), `install.sh`.

## 🗂️ Projektstruktur

```
nebenkosten/
  src/db.rs            Schema, Migrationen, SCHEMA_VERSION
  src/models.rs        Datenmodelle (serde, Defaults)
  src/calc.rs          Abrechnungslogik
  src/co2.rs           CO₂-Stufenmodell (CO2KostAufG)
  src/waermepumpe.rs   Warmwasser-Vorlagen, Aufteilung Heizstrom
  src/pdf.rs           PDF-Erzeugung
  src/xlsx_export.rs   Excel-Export
  src/backup.rs        Sicherung/Wiederherstellung
  src/snapshot.rs      Nachweis erstellter Abrechnungen
  src/ui/              Oberfläche (egui), pro Tab eine Datei
CHANGELOG.md           Versionshistorie
```

## 🔐 Datenbank-Kompatibilität

Die Datenbank ist das Eigentum des Nutzers: Schemaänderungen sind ausschließlich **additiv**
(neue Tabellen, neue Spalten mit Default), `SCHEMA_VERSION` bleibt 2. Eine 2.1-Datenbank lässt
sich auch mit 2.0 oder 1.9.2 weiter öffnen; ältere Datenbanken werden beim Start automatisch
ergänzt, ohne Datenverlust. Positionsgenaue „laut Rechnung"-Beträge kennen die älteren
Versionen nicht — sie verteilen dann die gespeicherte Summe nach dem hinterlegten Schlüssel
(die Summen stimmen weiterhin). Kein WAL-Modus — die Ablage bleibt eine einzige, kopierbare Datei.

## 📄 Lizenz

GNU Affero General Public License v3.0 (`LICENSE`) — Nutzung frei, auch gewerblich; Weitergabe
oder Betrieb als Netz-Dienst verlangt offenen Quellcode.

Software aus eigener Vermieter-Praxis. Keine Rechts- oder Steuerberatung; Nutzung auf eigene
Gefahr.
