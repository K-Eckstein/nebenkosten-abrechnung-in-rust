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

## Nachkontrolle dieses Builds

Beim Durchprüfen der laufenden Programme kamen drei Stellen dazu, die in diesem Build
enthalten sind:

- **CO₂-Tab:** Ohne Brennstoffverbrauch stand dort „Einstufung 1 / Mieter 100 %“ und der
  Hinweis „Ohne Gebäudefläche …“, obwohl die Fläche eingetragen war. Jetzt erscheinen „–“
  bei Einstufung und Anteilen, und der Hinweis nennt den tatsächlich fehlenden Wert.
- **Dialog „Strom aufteilen“:** Die beiden Kostenarten-Felder stehen untereinander – vorher
  wurde die Beschriftung „Kostenart Warmwasser“ abgeschnitten.
- **Texte/Technik:** Ein fehlerhaft umbrochener Hinweistext beim Überschreib-Schutz ist
  korrigiert; sieben Gleitkomma-Literale sind typisiert (künftige Rust-Versionen würden
  sie als Fehler ablehnen).

## Datenbank

Alle Daten bleiben erhalten. Es wird nur eine Merkerzeile in `config` ergänzt,
`SCHEMA_VERSION` bleibt **2** – 2.0 und 1.9.2 öffnen dieselbe Datei weiterhin.

## Nachbesserung (2026-12-05)

Ohne Versionswechsel (2.1.1 bleibt) wurden Formulierung, Lizenzhinweise und eine CO₂-Berechnung korrigiert:

- Durchgängig **„Kaffeekasse“** als einheitliche Bezeichnung für die freiwillige
  Unterstützung (Programm, Changelog, Webseite).
- **Drittanbieter-Lizenzen dokumentiert:** neue Datei `THIRD-PARTY-LICENSES.txt`
  im Projektordner sowie Hinweise in Hilfe und README. Alle eingebundenen
  Bibliotheken (SQLite, zstd, zlib, bzip2, Schriften, Unicode-Daten u. a.) stehen
  unter mit der AGPL-3.0 vereinbaren Lizenzen – es besteht kein Lizenzkonflikt.
- **CO₂-Denkmalschutz-Sonderfall entfernt:** Die frühere Kappung des
  Vermieteranteils auf 25 % bei Denkmalobjekten hatte keine Grundlage im
  aktuellen CO2KostAufG. Denkmäler werden jetzt wie jedes andere Wohngebäude
  über das Stufenmodell eingestuft.
- **CO₂-Einstufung gerundet:** Der spezifische Ausstoß wird jetzt wie in § 5
  Abs. 1 CO2KostAufG vorgeschrieben auf eine Nachkommastelle gerundet, bevor
  er in die Stufentabelle eingeordnet wird.

## Prüfsummen (SHA-256)

Die Programme sind nicht signiert. Bitte nach dem Download vergleichen:

```
997858123cace0a1d137e09187fe0b66f83cebe3e6a95c4ba26354f3183bfe91  nebenkosten-2.1.1.exe
a0e270fa9a2607a74deeabbf6e85e8753ec8ddff6c667b2eca0ab17b18a7a1de  nebenkosten-2.1.1.AppImage
```
