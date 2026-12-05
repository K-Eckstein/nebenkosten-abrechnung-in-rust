# NebenkostenFux

Kostenlose Nebenkostenabrechnung für private Vermieter – als natives
Desktop-Programm für Windows und Linux, geschrieben in Rust. Kein Browser,
keine Cloud, kein Konto, keine Telemetrie. Alle Daten liegen in einer einzigen
lokalen SQLite-Datei, die man einfach auf einen USB-Stick kopieren kann.

## Funktionen

- **Stammdaten**: beliebig viele Objekte, Wohneinheiten und Mieterperioden
  (inkl. Namenshistorie, Mieter-Nummern, eigenen Adressen, Logo/Briefkopf)
- **Kosten & Umlageschlüssel**: alle BetrKV-Kostenarten, unbegrenzt erweiterbar;
  Verteilung nach Wohnfläche, Personen, Verbrauch, Belegungstagen,
  2-Schlüssel-Mix (z. B. 30/70 nach HeizkostenV) oder freier Bezugsfläche –
  oder ganz ohne Verteilung: **„laut Rechnung je Einheit“** für Posten mit
  eigener Rechnung pro Wohnung (z. B. Müll)
- **CO₂-Aufteilung** (CO2KostAufG): automatisches Stufenmodell inkl.
  Vermieteranteil und 19 % MwSt. aus der Öl-/Gasrechnung
- **Zählerwechsel**: mehrere Zähler pro Einheit im laufenden Jahr, Verbrauch
  wird summiert
- **Centgenau**: Rundungsausgleich, Teiljahres-Mieter, Leerstand, Vorschlag für
  neue Vorauszahlungen
- **PDF & Druck**: Mieteranschreiben (mit Logo) und Vermieter-Übersicht mit
  farbigen Salden
- **CSV- und Excel-Export** für Steuererklärung / Steuerberater
- **Archivierung**: Jahres-ZIP mit allen PDFs und Rohdaten
- **Fristen-Manager**: gesetzliche Abrechnungsfrist je Objekt und Jahr,
  Warnbanner beim Start
- **Abschluss-Checkliste** mit Prüfprotokoll als PDF
- **Vermieter-Journal** (Verlauf): automatische Protokollierung von Änderungen

## Neu in 2.1

- **Brauchwasser-Wärmepumpe / Solarthermie**: neue Vorlage „nur Warmwasser“ –
  eine einzige Kostenart, wahlweise **100 % nach Warmwasserzähler** oder
  30 % Fläche / 70 % Zähler. Der Strom wird nicht mehr in Heizung und
  Warmwasser gezwungen, wenn die Anlage nur Warmwasser macht.
- **„Laut Rechnung je Einheit“**: Kostenarten mit eigener Rechnung pro
  Wohnung (typisch Müll) bekommen ein Häkchen und einen Block, in dem je
  Einheit der Rechnungsbetrag steht. Verteilt wird nichts; der Gesamtbetrag
  ergibt sich aus der Summe, die Zeile heißt auf der Abrechnung
  „… (laut Rechnung)“.
- **CO₂ nur noch auf Brennstoffkosten**: Fehler behoben, durch den der
  CO₂-Anteil auf jeder Kostenart mit Zählerschlüssel landete – also auf
  Heizung, Warmwasser **und** Wasser gleichzeitig. Jetzt entscheidet das
  Häkchen „Heizkosten (CO₂)“; bestehende Heizkosten werden automatisch
  nachgetragen.
- **0 % im 2-Schlüssel-Mix** erlaubt („100 % nach Zähler“), und beim
  Aufteilen von Wärmepumpenstrom darf eine Wärmemenge 0 sein.
- Datenbank nur ergänzt (`unit_cost_entry`, `cost_type.is_direct`) –
  `SCHEMA_VERSION` bleibt 2, 2.0 und 1.9.2 öffnen die Datei weiterhin.

## Neu in 2.0

- **Übersicht** als Startseite: KPI-Leiste (Objekte, Kosten mit „davon Mieter",
  Mieter-Saldo, überfällige Fristen), Objekt-Kacheln mit Status,
  Erste-Schritte-Checkliste, Liquidität
- **Nachweis**: jede erstellte Abrechnung wird mit Datum und SHA-256-Prüfsumme
  gespeichert und lässt sich später erneut als PDF drucken
- **Verlauf** (Logbuch): Änderungen an Beträgen, Zählerständen, Vorauszahlungen
  und Belegen – nur im Programm sichtbar, nicht auf PDFs
- **Jahreswechsel-Assistent**: führt durch die Übernahme ins neue Jahr
- **Excel-Export** (.xlsx) zusätzlich zum CSV-Export
- **Wärmepumpe**: Vorlage für Heizstrom/Warmwasser und Helfer, um einen
  Strombetrag auf zwei Kostenarten aufzuteilen
- **Mieteranteil / Vermieteranteil getrennt**: Übersicht und Liquidität zeigen,
  welcher Teil der Kosten kein Mieter trägt (Leerstand, nicht vermietete
  Flächen, nicht umlagefähige Kosten, CO₂-Vermieteranteil)
- Anzeigename jetzt **NebenkostenFux** – Datenordner, Datenbank und
  Programmdatei heißen weiterhin `nebenkosten`, damit bestehende Installationen
  ihre Daten unverändert wiederfinden

## Starten

Fertige Programme gibt es auf der Release-Seite:

<https://github.com/K-Eckstein/nebenkosten-abrechnung-in-rust/releases>

- **Windows**: `Nebenkostenabrechnung-Portable.exe` – portable, keine
  Installation nötig
- **Linux**: `Nebenkostenabrechnung-<version>.AppImage` – ausführbar machen
  (`chmod +x`) und starten

Aus dem Quellcode bauen:

```bash
cargo build --release
./target/release/nebenkosten
```

Unter Windows entsteht `target\release\nebenkosten.exe`.

## Erste Schritte

Beim Start erscheint die Übersicht: Kacheln für alle Objekte, offene Fristen,
Liquidität und eine Erste-Schritte-Checkliste, die verschwindet, sobald alles
erledigt ist.

1. Objekt anlegen (inkl. Vermieter-Briefkopf)
2. Einheiten anlegen
3. Mieterperioden mit Datum (Namenshistorie)
4. Haushaltsmitglieder erfassen
5. Kostenarten und Beträge pflegen
6. Verbrauch / Zählerstände eintragen
7. Vorauszahlungen eintragen
8. Abrechnung berechnen
9. PDFs (einzeln, alle, Archiv) sowie CSV/Excel exportieren

## Umlagefähig oder nicht?

Handwerker-Rechnungen enthalten oft beides: umlagefähige Leistungen und
Positionen, die beim Vermieter bleiben.

| Rechnungsposten | Beispiel (netto) | Umlagefähig |
|---|---|---|
| Wartung der Heizung (§ 2 Nr. 4 BetrKV) | 180,00 € | ja |
| Anfahrt zum Wartungstermin | 15,00 € | ja |
| Ersatzteile, Reparatur, Instandhaltung | 217,50 € | nein |
| Montage, die zum Einbau des Ersatzteils gehört | 154,25 € | nein |

**Vorgehen:** nur den umlagefähigen Bruttobetrag als eigene Kostenart eintragen
(im Beispiel 195,00 € netto = 232,05 € brutto). Die übrigen Positionen bleiben
außerhalb der Abrechnung; die Rechnung selbst wird als Beleg abgelegt. Übersicht
und Liquidität zeigen dann nur die umlagefähigen Kosten – die nicht umlagefähigen
Beträge stecken in der Rechnung und damit in der Steuererklärung.

## Datenbank

- Linux: `~/.local/share/Nebenkosten/nebenkosten.db`
- Windows: `%APPDATA%\Nebenkosten\nebenkosten.db`

Beim Beenden wird automatisch eine Sicherung in `backups/` abgelegt (die letzten
zehn werden behalten); die Belegkopien liegen im Ordner `belege/` daneben.
Verzeichnisse lassen sich über die Umgebungsvariable `NEBENKOSTEN_DATA_DIR`
umlenken.

## Kompatibilität

Die Datenbank wird ausschließlich additiv erweitert (neue Tabellen, neue
Config-Schlüssel, keine Umbenennungen). Ältere Datenbanken laufen ohne Migration
weiter, und eine 2.1-Datenbank lässt sich auch mit 2.0 oder 1.9.2 öffnen – die
älteren Versionen ignorieren die neuen Felder und verteilen „laut Rechnung“-
Kosten nach dem hinterlegten Schlüssel (die Summen stimmen weiterhin).
CSV-Export, Jahres-ZIP, Backups und Dateinamen bleiben unverändert.

## Unterstützen

Dieses Programm ist ein Freizeitprojekt – kostenlos, werbefrei, ohne Konto.
Wenn es dir Zeit oder Geld gespart hat, freue ich mich über

- eine ehrliche Erfahrung (z. B. in einer Facebook-Gruppe oder einem Forum),
- ein kurzes Danke oder einen Verbesserungsvorschlag per Mail,
- einen kleinen Beitrag für die Kaffeekasse:
  <https://www.paypal.me/KaffekasseNebenkoste>

Wer etwas beiträgt, bekommt bei Fragen und Wünschen erfahrungsgemäß schneller
eine Antwort – ein Versprechen ist das nicht, es bleibt ein Hobbyprojekt.
Nach einer erfolgreichen Abrechnung erscheint dazu einmalig ein kurzer Hinweis
im Programm; er lässt sich dauerhaft ausblenden.

## Lizenz

Dieses Programm steht unter der **GNU Affero General Public License v3.0
(AGPL-3.0)** – siehe [LICENSE](LICENSE). Kurz gesagt:

- Nutzung, Anpassung und Weitergabe sind frei – auch im gewerblichen Umfeld.
- Wer das Programm (oder eine abgewandelte Fassung) weitergibt oder als
  Netz-Dienst anbietet, muss den Quellcode unter derselben Lizenz offenlegen.
- Ein geschlossenes kommerzielles Angebot (z. B. als Abo) ist damit nicht
  möglich.

## Lizenzen Dritter

Das Programm verwendet ausschließlich Bibliotheken unter Lizenzen, die mit der
AGPL-3.0 vereinbar sind (MIT, Apache-2.0, BSD-2/3-Clause, Zlib, Boost, ISC,
MPL-2.0, Unicode, CC0 u. a.) – es besteht kein Lizenzkonflikt. Einige dieser
Lizenzen verlangen, dass ihre Hinweise bei der Weitergabe mitgeliefert werden.
Sie sind in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt) gebündelt
(u. a. SQLite, zstd, zlib, bzip2, Schriften und Unicode-Daten).

## Haftung

Die Nutzung erfolgt auf eigene Gefahr. Es wird keine Gewähr für die Richtigkeit
der Berechnungen, für Vollständigkeit oder Verfügbarkeit übernommen – außer bei
Vorsatz, grober Fahrlässigkeit und Personenschäden. Das Programm ersetzt keine
Rechts- oder Steuerberatung; für die eingegebenen Daten und die rechtliche
Zulässigkeit der Abrechnung ist der Nutzer verantwortlich. Bitte jede Abrechnung
vor dem Versand prüfen.

## Kontakt

Klaus Eckstein – Eckstein-Klaus@Arcor.de
Anregungen und Fehlermeldungen sind willkommen.
