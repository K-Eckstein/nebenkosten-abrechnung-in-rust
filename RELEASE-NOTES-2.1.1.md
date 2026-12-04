# Release 2.1.1 – NebenkostenFux

**Datum:** 2026-12-04
**Vorherige Version:** 2.1.0

## Download

| System | Datei |
|---|---|
| Windows | `nebenkosten-2.1.1.exe` (portabel, keine Installation) |
| Linux | `nebenkosten-2.1.1.AppImage` (`chmod +x`, dann starten) |
| Quellcode | Ordner `nebenkosten/` im Repo sowie automatisch `zip`/`tar.gz` unten bei den Assets |

## Worum es geht

Eine kurze Nachbesserung zu 2.1.0 nach einer Rückmeldung aus der Praxis: zwei Stellen in der
Oberfläche waren missverständlich – und beim Nachprüfen kam ein echter Fehler zum Vorschein.

## Kostenarten-Tab aufgeräumt

Bisher standen an jeder Kostenarten-Zeile zwei Häkchen („Heizkosten (CO₂)" und
„laut Rechnung je Einheit"). Das sah aus, als bekäme jede Kostenart einen CO₂-Anteil und
eine eigene Rechnung pro Wohnung.

- Die beiden Kennzeichen liegen jetzt im **„⋯"-Menü** der jeweiligen Zeile.
- Ist eines gesetzt, steht darunter ein kurzer Hinweis („CO₂-Anteil" bzw.
  „laut Rechnung je Einheit").
- Unter der Liste erklärt eine Zeile, wann welches Kennzeichen gilt.

## Dialog „Wärmepumpe: Strom aufteilen" – nur passende Kostenarten

Das Auswahlfeld bot jede Kostenart an, auch Frischwasser, Fernwasser, Abwasser,
Zählergebühr, Müll oder Grundsteuer. Das hatte mit dem Strom der Wärmepumpe nichts zu tun.

- **Kostenart Heizung:** alles, was heizt – Wärmepumpe, Heizstrom, Heizöl, Gas, Fernwärme,
  Pellets. Reine Warmwasserkostenarten erscheinen hier nicht mehr.
- **Kostenart Warmwasser:** Wärmepumpen-/Heizstrom-Kostenarten, Solarthermie.
- Ausnahmefälle über den Schalter **„alle Kostenarten anzeigen"**.

## Fehler behoben: „Fernwasser" wurde als Brennstoff markiert

Beim Übernehmen einer Datenbank aus 2.0/1.9.x wurde das CO₂-Kennzeichen anhand des Namens
nachgetragen. Das Muster „fernw" traf dabei auch **„Fernwasser gesamt"** – diese Kostenart
bekam also einen CO₂-Block, obwohl sie kein Brennstoff ist.

- Der Nachtrag trifft jetzt nur noch echte Brennstoffnamen (Heizung, Heizöl, Brennstoff,
  Fernwärme, Pellets, Hackschnitzel …).
- Er läuft genau **einmal** (Merker in der Datenbank). Bisher lief er bei jedem Start und
  hätte ein von Hand entferntes Kennzeichen immer wieder gesetzt.
- Die falsche Markierung aus 2.1.0 wird beim ersten Start automatisch entfernt.

## Datenbank

Alle Daten bleiben erhalten. Es wird nur eine Merkerzeile in `config` ergänzt,
`SCHEMA_VERSION` bleibt **2** – 2.0 und 1.9.2 öffnen dieselbe Datei weiterhin.

## Prüfsummen (SHA-256)

Die Programme sind nicht signiert. Bitte nach dem Download vergleichen:

```
1867afe1d10f1bc4369b22a7479ae838c2dd215005d810332a9a4487c8c8ce2a  nebenkosten-2.1.1.exe
87ddc939c8fa6f4d1dac3e27baa1c9ceabb963fc5b15f5fad384e8aa9d2b9414  nebenkosten-2.1.1.AppImage
```
