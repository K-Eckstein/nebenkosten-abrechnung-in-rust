# Release 2.1.0 – NebenkostenFux

**Datum:** 2026-12-04
**Vorherige Version:** 2.0.0

## Download

| System | Datei |
|---|---|
| Windows | `nebenkosten-2.1.0.exe` (portabel, keine Installation) |
| Linux | `nebenkosten-2.1.0.AppImage` (`chmod +x`, dann starten) |
| Quellcode | Ordner `nebenkosten/` im Repo sowie automatisch `zip`/`tar.gz` unten bei den Assets |

## Worum es geht

Diese Version behebt die zwei Punkte aus einer Nutzer-Rückmeldung (Brauchwasser-Wärmepumpe,
Müll mit eigener Rechnung pro Wohnung) – und dabei ist ein CO₂-Fehler aufgefallen, der bei
vielen Konstellationen zu falschen Beträgen geführt hat.

## Neu: Brauchwasser-Wärmepumpe und Solarthermie

- Neue Vorlage **„nur Warmwasser"** im Kostenarten-Tab: eine einzige Kostenart
  `Wärmepumpe Strom – Warmwasser (Brauchwasser)`.
  - `100 % über Warmwasserzähler` – jede Wohnung zahlt nach ihren m³.
  - `30 % Fläche / 70 % Zähler` – für alle, die die HeizkostenV anwenden wollen.
- Eine Anlage, die **nur** Warmwasser macht (typisch: alte Öl-/Gasheizung + Brauchwasser-WP,
  oft mit Solarthermie), muss den Strom nicht mehr in Heizung und Warmwasser teilen.
- „Strom aufteilen…" akzeptiert jetzt eine Wärmemenge = 0 und 0–100 %.
- 2-Schlüssel-Mix: **0 %** ist erlaubt → „100 % nach Zähler" ohne Umweg.
- Solarthermie: nur den tatsächlich bezahlten Reststrom eintragen.
- Die Wärmepumpen-Vorlagen setzen kein Häkchen „Heizkosten (CO₂)" mehr: Strom ist kein
  Brennstoff im Sinne des CO2KostAufG.

## Neu: „laut Rechnung" – eine Rechnung pro Wohnung (z. B. Müll)

- Neue Einstellung je Kostenart: **„laut Rechnung je Einheit"**.
- Im Kostenarten-Tab erscheint der Block **„Laut Rechnung – Betrag je Einheit"** mit einer
  Zeile pro Wohnung und einer Summenzeile.
- Verteilt wird nichts mehr: jede Einheit trägt genau ihren Rechnungsbetrag, die Zeile heißt
  im PDF/Excel „… (laut Rechnung)".
- Der Gesamtbetrag der Kostenart ist automatisch die Summe der Einzelbeträge – Objektkosten,
  Liquidität und Excel bleiben stimmig.
- Leerstand mit eigener Rechnung trägt der Vermieter; bei Mieterwechsel im Jahr wird der
  Betrag tagesgenau geteilt.
- Jahreswechsel kopiert die Einzelbeträge mit; das Prüfprotokoll warnt bei fehlenden Beträgen
  oder Abweichungen.

## Fehler behoben: CO₂ wurde mehrfach berechnet

- Der CO₂-Anteil hing am Verteilerschlüssel: **jede** Kostenart mit „Verbrauch" bekam den
  vollen CO₂-Block – bei den Voreinstellungen also Heizung, Warmwasser **und** Wasser
  gleichzeitig (2- bis 3-fach).
- Jetzt entscheidet das Häkchen **„Heizkosten (CO₂)"** (Datenbankspalte `is_heating`, die es
  schon gab, aber nie benutzt wurde). Bestehende Heizkosten werden beim Öffnen automatisch
  nachgetragen (Name enthält „heiz", „brennstoff", „fernw", „pellet").
- Reiter „CO₂-Aufteilung" und Prüfprotokoll zeigen, auf welche Kostenarten verteilt wird, und
  warnen, wenn keine markiert ist.
- Zusätzlich: Der abgezogene CO₂-Betrag ist jetzt exakt der Betrag der Einheit – Basis + CO₂
  ergeben wieder den gebuchten Gesamtbetrag (vorher kam ein kleiner Rest obendrauf).

## Kompatibilität

- Neue Tabelle `unit_cost_entry`, neue Spalte `cost_type.is_direct` – rein additiv und
  idempotent (`CREATE TABLE IF NOT EXISTS`, `ALTER TABLE … ADD COLUMN … DEFAULT`).
- `SCHEMA_VERSION` bleibt **2**: 2.0 und 1.9.2 öffnen die Datei weiterhin. Sie ignorieren die
  neuen Felder und verteilen „laut Rechnung"-Posten nach dem hinterlegten Schlüssel (Summen
  stimmen weiter).
- Alle bestehenden Daten bleiben unverändert; nichts muss neu eingegeben werden.

## Sonstiges

- Hilfe im Programm erweitert: Brauchwasser-Wärmepumpe, Solarthermie, „laut Rechnung je
  Einheit", Häkchen „Heizkosten (CO₂)", Hinweis auf 0 % im 2-Schlüssel-Mix.
- Screenshots 1–21 neu aufgenommen (Demo-Objekt mit drei Wohnungen).
- 52 Tests grün.

## Prüfsummen

```
AppImage  502afa4327d41fda88bc5d2794fba7053abaaa04643778ae7563feba4d0c7574
EXE       7fe5d917d62f1dbe86c4ba700bd73be9bea475e13bff886e6d8eb47f7607859a
```
