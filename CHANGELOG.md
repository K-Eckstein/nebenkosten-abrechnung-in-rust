# Changelog – NebenkostenFux

Alle Änderungen am Programm, neueste Version zuerst.
Hinweis: Ordnername, Datenbankdatei (`nebenkosten.db`) und Programmdatei heißen
weiterhin „nebenkosten". „NebenkostenFux" ist der Anzeigename im Programm.

---

## 2.1.1 – 2026-12-04

**Thema: Rückmeldung zu 2.1.0 – ruhigere Kostenarten-Zeile, passende Auswahl beim Wärmepumpenstrom.**

Alle Daten bleiben erhalten, `SCHEMA_VERSION` bleibt 2.

- **Kostenarten-Tab:** Die zwei Häkchen „Heizkosten (CO₂)“ und „laut Rechnung je
  Einheit“ standen an jeder Zeile und sahen aus, als bekäme jede Kostenart CO₂
  und eine Rechnung pro Wohnung. Sie stehen jetzt im „⋯“-Menü der Zeile;
  gesetzte Kennzeichen erscheinen darunter als kurzer Hinweis („CO₂-Anteil“,
  „laut Rechnung je Einheit“), ergänzt um eine Erklärzeile unter der Liste.
- **Dialog „Wärmepumpe: Strom aufteilen“:** Die Auswahl bot jede Kostenart an –
  auch Frischwasser, Fernwasser, Abwasser, Müll und Grundsteuer. Jetzt werden
  nur passende Kostenarten angeboten: auf der Heizungsseite alles, was heizt
  (Wärmepumpe, Heizstrom, Heizöl, Gas, Fernwärme, Pellets), auf der
  Warmwasserseite die Wärmepumpen-/Heizstrom-Kostenarten. Ausnahmefälle über
  „alle Kostenarten anzeigen“.
- **Fehler behoben:** Beim Öffnen einer Datenbank aus 2.0/1.9.x wurde das
  CO₂-Kennzeichen auch bei „Fernwasser …“ gesetzt (Suchmuster „fernw“); und der
  Nachtrag lief bei jedem Start, hätte also ein von Hand entferntes Kennzeichen
  wieder gesetzt. Er läuft jetzt einmalig, trifft nur Brennstoffnamen und räumt
  die Fehlmarkierung aus 2.1.0 auf.
- Hilfe und Hinweistexte auf das „⋯“-Menü und die neue Auswahl angepasst.
- **Nachkontrolle:** Im CO₂-Tab zeigte die Tabelle bei fehlendem Verbrauch
  „Einstufung 1“ und „Mieteranteil 100 %“, obwohl nichts gerechnet war, dazu
  den falschen Hinweis „Ohne Gebäudefläche“. Jetzt stehen dort „–“ und der
  Hinweis nennt den tatsächlich fehlenden Wert (Verbrauch oder Fläche).
- **Nachkontrolle:** Im Dialog „Strom aufteilen“ standen beide Auswahlfelder
  nebeneinander, wodurch die Beschriftung abgeschnitten wurde – jetzt
  untereinander. Ein Hinweistext beim Überschreib-Schutz war fehlerhaft
  umbrochen.
- **Nachkontrolle:** Sieben Gleitkomma-Literale (`1.0` bei `Stroke::new`)
  typisiert – die warnen bei künftigen Rust-Versionen als Fehler.

---

## 2.1.0 – 2026-12-04

**Thema: Brauchwasser-Wärmepumpe, „laut Rechnung“ und CO₂ nur noch auf Brennstoff.**

Alle Daten bleiben erhalten: Die Datenbank wird nur ergänzt (neue Tabelle,
neue Spalte), `SCHEMA_VERSION` bleibt 2 – 2.0 und 1.9.2 können dieselbe Datei
weiterhin öffnen.

### Neu: Brauchwasser-Wärmepumpe und Solarthermie
- Neue Vorlage **„nur Warmwasser“** im Kostenarten-Tab: eine einzige Kostenart
  `Wärmepumpe Strom – Warmwasser (Brauchwasser)`.
  - `100 % über Warmwasserzähler` – jede Wohnung zahlt nach ihren m³.
  - `30 % Fläche / 70 % Zähler` – für alle, die die HeizkostenV anwenden wollen.
- Der Strom einer Anlage, die **nur** Warmwasser macht, muss damit nicht mehr
  in Heizung und Warmwasser geteilt werden – genau da passte die 2.0 nicht.
- „Strom aufteilen…“ akzeptiert jetzt **eine Wärmemenge = 0** und **0–100 %**
  (vorher mussten beide Zähler > 0 sein, Prozent nur 1–99).
- 2-Schlüssel-Mix: **0 %** ist erlaubt → „100 % nach Zähler“ ohne Umweg.
- Solarthermie: einfach nur den tatsächlich bezahlten Reststrom der Wärmepumpe
  als Betrag eintragen – der Solarertrag ist keine Kostenposition.
- Die Wärmepumpen-Vorlagen setzen **kein** Häkchen „Heizkosten (CO₂)“ mehr:
  Strom ist kein Brennstoff im Sinne des CO2KostAufG.

### Neu: „laut Rechnung“ – eine Rechnung pro Wohnung (z. B. Müll)
- Neue Einstellung je Kostenart: **„laut Rechnung je Einheit“**.
- Im Kostenarten-Tab erscheint dann der Block **„Laut Rechnung – Betrag je
  Einheit“** mit einer Zeile pro Wohnung (und einer Summenzeile).
- Verteilt wird nichts mehr: jede Einheit trägt genau ihren Rechnungsbetrag,
  die Zeile heißt im PDF/Excel „… (laut Rechnung)“.
- Der Gesamtbetrag der Kostenart ist automatisch die Summe der Einzelbeträge –
  Objektkosten, Liquidität und Excel bleiben stimmig.
- Eine leer stehende Wohnung mit eigener Rechnung trägt der Vermieter.
- Der Jahreswechsel kopiert die Einzelbeträge mit; das Prüfprotokoll warnt,
  wenn für eine belegte Einheit ein Betrag fehlt oder die Summe abweicht.

### Fehler behoben: CO₂ wurde mehrfach berechnet
- Der CO₂-Anteil hing am Verteilerschlüssel: **jede** Kostenart mit „Verbrauch“
  bekam den vollen CO₂-Block – bei den Voreinstellungen also Heizung,
  Warmwasser **und** Wasser gleichzeitig (2- bis 3-fach).
- Jetzt entscheidet das Häkchen **„Heizkosten (CO₂)“** (Datenbankspalte
  `is_heating`, die es schon gab, aber nie benutzt wurde).
- Bestehende Datenbanken: Heizkosten werden beim Öffnen automatisch
  nachgetragen (Name enthält „heiz“, „brennstoff“, „fernw“, „pellet“), damit
  niemand seinen CO₂-Anteil verliert. Alles andere muss der Nutzer bewusst
  anhaken – der Reiter „CO₂-Aufteilung“ zeigt jetzt, auf welche Kostenarten
  verteilt wird, und warnt, wenn keine markiert ist.

### Kompatibilität
- Neue Tabelle `unit_cost_entry`, neue Spalte `cost_type.is_direct` – rein
  additiv und idempotent (`CREATE TABLE IF NOT EXISTS`, `ALTER TABLE … ADD
  COLUMN … DEFAULT`).
- 2.0/1.9.2 ignorieren beides und verteilen die gespeicherte **Summe** nach
  ihrem Schlüssel – die Summen stimmen also weiter, nur die Aufteilung je
  Einheit wäre dort die alte.
- `SCHEMA_VERSION` bleibt **2**.

### Hilfe
- Neue Abschnitte: Brauchwasser-Wärmepumpe, Solarthermie, „laut Rechnung je
  Einheit“, Häkchen „Heizkosten (CO₂)“; Hinweis, dass 0 % im 2-Schlüssel-Mix
  erlaubt ist.

---

## 2.0.0 – 2026-12-01

**Thema: mehrere Objekte im Blick, revisionssicher, schneller im Alltag.**

### Robustheit („idiotensicher")
- Zahleneingaben verstehen deutsche Schreibweise: `1.234,56`, `1234,56`,
  `1.500` → 1.500,00 €, `63.5` bleibt 63,5; unlesbare Eingaben lassen den
  alten Wert stehen, statt still 0 zu setzen.
- Öffnet die Datenbank nicht (beschädigt, gesperrt, schreibgeschützter
  Ordner), erscheint ein verständlicher Hinweis mit Pfad und Verweis auf
  `nebenkosten.db.bak` – kein Absturz.
- Backup-Wiederherstellung prüft die Datei vorher (SQLite-Header + Tabelle
  `property`): PDFs, Fotos oder fremde Dateien werden abgelehnt, die
  vorhandenen Daten bleiben unangetastet. Backup/Restore auf die laufende
  Datenbank selbst wird verhindert.
- Prüfungen erweitert: Warnung bei 0 m² Wohnfläche (flächenbezogene Kosten
  würden nicht verteilt) und bei negativen Kosten- oder
  Vorauszahlungsbeträgen.
- Eingabe validiert: Objekt ohne Namen, Einheit ohne Bezeichnung, negative
  Flächen/Zimmer, Mieter ohne Namen und Mietende **vor** Mietbeginn werden
  mit klarer Meldung abgelehnt.
- Dateinamen für PDF/ZIP/Excel werden gesäubert (`/`, `:`, Sonderzeichen),
  damit Objekt- und Einheitennamen keine Schreibfehler auslösen.
- Zwei gleichzeitig geöffnete Instanzen warten bis zu 5 s auf die Sperre
  (`busy_timeout`) statt sofort abzubrechen.

### Fehler behoben: CO₂-Einstufung rechnete pro Wohnung
- Die Abrechnung hat die CO₂-Stufe mit der Fläche der **einzelnen Wohnung**
  gerechnet, der Reiter „CO₂-Aufteilung" dagegen mit der Summe der vermieteten
  Flächen. Folge: In der Abrechnung landete fast jede Wohnung in Stufe 10
  (95 % Vermieteranteil), während der Reiter z. B. Stufe 2 (10 %) zeigte.
- Maßgeblich ist nach § 5 CO2KostAufG der spezifische Ausstoß **des Gebäudes**
  (Gesamtemissionen ÷ Gebäudefläche). So rechnen jetzt Reiter, Abrechnung, PDF
  und Excel: eine Einstufung für alle Wohnungen, überall derselbe Prozentsatz.
- Ist im Objekt keine Gebäudefläche eingetragen, gilt die Summe aller Einheiten
  (nicht die einer einzelnen Wohnung); fehlt beides, erscheint ein Hinweis
  statt einer falschen Stufe.
- Neuer Test `co2_einstufung_gilt_fuer_das_gebaeude` prüft, dass jede Abrechnung
  denselben Mieteranteil ausweist wie die Berechnung im Reiter.
- Hilfe korrigiert: dort stand fälschlich „Es zählt die beheizte Wohnfläche der
  Einheit, nicht die Gesamtfläche des Hauses". Ergänzt ist außerdem der Hinweis,
  dass bei Ölheizung 0,26640 (bzw. 0,2968 brutto) als Emissionsfaktor gehört –
  mit dem Erdgas-Standardwert kommt eine zu gute Stufe heraus.

### Neu: Unterstützen, Lizenz und klare Hinweise
- Nach einer erfolgreichen Abrechnung erscheint im Abrechnung-Tab ein dezenter
  Hinweis mit drei Wegen: ehrliche Erfahrung schreiben, kurzes Danke per Mail
  oder kleiner Beitrag für die Kaffeekasse. Kein Fenster, blockiert nichts.
- Leitplanken: höchstens einmal je Objekt+Jahr, höchstens eine Anzeige pro Tag.
  Das kleine „×“ schließt ihn (beim nächsten Objekt oder Jahr kann er wieder
  erscheinen), der Textlink „Nie wieder anzeigen“ schaltet ihn dauerhaft ab
  (in den Einstellungen wieder einschaltbar). Der Knopf „Danke oder Erfahrung
  schreiben“ öffnet nur das E-Mail-Programm mit vorbereitetem Betreff – es wird
  nichts automatisch versendet.
- Neuer **Über-Dialog** mit Version, Autor, Lizenz, Quellcode-Link und
  Kaffeekasse. Erreichbar über die Versionszeile in der Seitenleiste, über die
  Einstellungen und über die Hilfe.
- Hilfe ergänzt um die Abschnitte **Haftung**, **Keine Rechts- oder
  Steuerberatung** und **Lizenz (AGPL-3.0)**; die Kaffeekasse nennt jetzt
  ausdrücklich die drei Wege (Erfahrung, Danke, Kaffeekasse) – ohne Versprechen,
  nur „erfahrungsgemäß schneller“ bei Fragen und Wünschen.
- **Lizenz**: Das Projekt steht jetzt unter der GNU Affero General Public
  License v3.0 (`LICENSE` im Projektordner, `license`/`repository` in
  `Cargo.toml`). Nutzung auch gewerblich frei; Weitergabe bzw. Betrieb als
  Netz-Dienst verlangt offenen Quellcode – ein geschlossenes Abo-Produkt ist
  damit ausgeschlossen.
- Technisch: neue Config-Schlüssel `support_hint_disabled`,
  `support_hint_last_shown`, `support_hint_seen` – rein additiv, ältere
  Versionen ignorieren sie (`SCHEMA_VERSION` bleibt 2). Keine Änderungen an
  Rechenkern, PDF-Layouts, CSV- oder Excel-Formaten.

### Mieteranteil, Vermieteranteil und Mieter-Saldo getrennt
Bei Objekten, bei denen nicht alle Kosten auf Mieter umlagefähig sind (Leerstand,
nicht vermietete Flächen wie Neben- oder Wirtschaftsgebäude, nicht umlagefähige
Kosten, CO₂-Vermieteranteil), zeigte die Übersicht
„Saldo +774,15 € – Vorauszahlungen decken die Kosten", während die Abrechnung dem
Mieter 1.466,82 € Guthaben auswies. Beide Zahlen waren für sich richtig,
verglichen aber Unterschiedliches.

- KPI-Kachel 3 zeigt den **Mieter-Saldo** (Summe der Abrechnungen): „Guthaben der
  Mieter – wird ausgezahlt" bzw. „Nachzahlung der Mieter".
- KPI „Kosten" und Objekt-Kachel zeigen zusätzlich „davon Mieter …".
- Liquiditätstabelle: neue Spalte **„davon Mieter"**, die Spalte „Saldo" heißt
  jetzt „Deckung"; darunter stehen Vermieteranteil und – falls vorhanden –
  Auszahlung/Nachzahlung der Mieter.
- Abrechnung (Detail): Hinweis „Vermieteranteil: X der Objektkosten trägt kein
  Mieter (Leerstand, nicht vermietete Flächen, nicht umlagefähige Kosten,
  CO₂-Anteil des Vermieters)."

Technisch ist die Änderung rein additiv: Jede Abrechnung bekommt zusätzlich den
Vermieteranteil ausgewiesen, alte Nachweise (Snapshots) bleiben unverändert
lesbar. Die Zeilen der Abrechnung, der PDF-Aufbau und der CSV-Export sind
unverändert; der Excel-Export listet wie bisher Kostenanteil, Vorauszahlung und
Saldo. Neue Tests sichern den Fall „nur ein Teil der Fläche vermietet" und die
Lesbarkeit älterer Nachweise ab.

### Neu: Übersicht als Startseite
- Das Programm startet jetzt immer mit der Übersicht (statt im zuletzt geöffneten Tab).
- KPI-Leiste: Objekte, Kostensumme des Jahres (mit „davon Mieter"), Mieter-Saldo,
  überfällige Fristen.
- Kachel je Objekt mit farbigem Statusstreifen (grün = erledigt, gelb = offen,
  rot = überfällig), Einheiten/Belegung, Kosten, Frist, letzter Abrechnung und
  einer Liste der Gründe, warum Handlungsbedarf besteht.
- Filter „nur Handlungsbedarf", ein Klick öffnet das Objekt.

### Neu: Erste-Schritte-Checkliste
- Sieben Schritte vom Anlegen des Objekts bis zum erzeugten PDF; der Fortschritt
  kommt ausschließlich aus den vorhandenen Daten („9 von 17 Kostenarten haben
  einen Betrag"). Verschwindet, sobald alles erledigt ist.

### Neu: Liquidität
- Vorauszahlungen (Soll) gegen erfasste Kosten (Ist) je Objekt, mit Tabelle und
  Balken. Negativer Saldo = Unterdeckung (vorfinanziert).
- Bewusst als „vereinbarte" Vorauszahlungen bezeichnet: das Programm erfasst
  keine tatsächlichen Zahlungseingänge.

### Neu: Nachweis erstellter Abrechnungen
- Jeder PDF- und ZIP-Export wird mit Datum, Art und SHA-256-Prüfsumme gespeichert.
- „Ansehen" zeigt die Werte vom Versandtag, unabhängig von späteren Korrekturen;
  die Prüfsumme bestätigt, ob der Datensatz unverändert ist.
- PDF lässt sich aus dem Nachweis erneut erzeugen (identisches Ergebnis).

### Neu: Verlauf (Logbuch)
- Automatische Protokollierung von Änderungen an Kostenbeträgen, Zählerständen,
  Vorauszahlungen, Belegen und Jahresabschlüssen – mit altem und neuem Wert.
- Nur im Programm sichtbar, nicht auf PDFs, nicht bearbeitbar.
- Änderungen am selben Datensatz innerhalb von 15 Minuten werden zu einem
  Eintrag zusammengefasst (sonst würde jeder Tastendruck eine Zeile erzeugen).

### Neu: Jahreswechsel-Assistent
- Führt in einem Dialog durch die Übernahme ins neue Jahr: Kostenbeträge,
  Vorauszahlungen (wahlweise mit Vorschlag aus den Kosten), Zählerstände
  (Endstand wird neuer Anfangsstand).
- Protokolliert, was übernommen und was übersprungen wurde; vorhandene Einträge
  werden nie überschrieben.

### Neu: Excel-Export (.xlsx)
- Eine Arbeitsmappe pro Objekt und Jahr mit vier Blättern: Abrechnung, Kosten,
  Verbrauch, Alle Jahre.
- Beträge sind echte Zahlen mit deutschem Zahlenformat (Excel kann rechnen) –
  anders als beim CSV-Export, der unverändert bleibt.

### Neu: Wärmepumpe richtig abrechnen
- Vorlage „mit Wärmemengenzählern" (30 % Fläche / 70 % Verbrauch) und
  „ohne Zähler" (Verteilung nach Wohnfläche, § 12 HeizkostenV).
- Aufteilungshelfer: ein Strombetrag wird nach Wärmemengen (kWh) oder Prozent
  auf die zwei Kostenarten Heizung und Warmwasser verteilt – mit Kontrollsumme,
  die immer exakt stimmen muss.
- Neue Prüfzeile warnt, wenn der Heizstrom als ein Betrag gebucht ist statt
  getrennt, oder wenn noch nichts aufgeteilt wurde.
- Wasserkosten (Frischwasser/Abwasser) bleiben eigene Kostenarten mit eigenem
  Zähler – im Hilfetext ausdrücklich erklärt.

### Neu: Teilabrechnung bei Mieterwechsel im Jahr
- Wohnen im selben Abrechnungsjahr zwei Mieter in einer Einheit, bekommt jetzt
  jeder seine eigene Abrechnung – in Liste, PDF, Übersicht, Excel und
  Jahresarchiv. Kostenanteil der Einheit und Vorauszahlung werden nach
  Belegungstagen geteilt.
- Zeitanteil jetzt tagesgenau (`Tage / 365`) statt monatsweise (`Monate / 12`):
  ein Mieter vom 1.1.–30.6. trägt 181/365, nicht glatte 50 %.
- Vorauszahlung je Mieterperiode erfassbar (neue Tabelle `tenant_prepayment`).
  Ohne eigenen Eintrag gilt der Tagesanteil der Jahresvorauszahlung; im Block
  „Vorauszahlungen“ steht bei einem Mieterwechsel jede Periode mit Zeitraum
  einzeln da.
- „Vorauszahlungs-Schreiben“ erzeugt bei zwei Mietern zwei Schreiben und
  rechnet die Monatsrate auf die belegten Monate (nicht mehr ÷ 12).
- Leerstand und nicht belegte Tage bleiben wie bisher Vermieteranteil;
  überlappende Perioden werden auf ein volles Jahr normiert, damit nie mehr
  als 100 % verteilt wird.
- Prüfliste meldet „Mieterwechsel im Jahr“ als eigenen Punkt und zählt belegte
  Einheiten (nicht Abrechnungen).

### Kosmetik / Name
- Anzeigename jetzt **NebenkostenFux** (Fenstertitel, Seitenleiste, Hilfe,
  Einstellungen, README, Beschreibung).
- Neues echtes Multi-Size-Programm-Icon (16–256 px): Fenster-Icon zur Laufzeit
  und als Ressource in der Windows-EXE eingebettet.

### Kompatibilität
- Datenbank wird ausschließlich additiv erweitert (drei neue Tabellen,
  `SCHEMA_VERSION` bleibt 2). Bestehende Datenbanken öffnen ohne Migration und
  ohne Datenverlust; eine 2.0-Datenbank lässt sich auch mit der
  Vorgängerversion weiterverwenden (die Zusatztabelle wird von 1.9.2
  ignoriert).
- Verteilungsschlüssel (BetrKV/HeizkostenV/CO₂) und PDF-Layouts unverändert.
  Neu ist nur die zeitanteilige Aufteilung nach Tagen statt Monaten – bei
  ganzjähriger Miete ergeben sich exakt dieselben Beträge wie bisher.
- CSV-Export, Jahres-ZIP, Backups und Dateinamen unverändert.

---

## 1.9.2 – 2026-11-27
- Verbrauch-Tab erklärt, warum dort nur Kostenarten mit Verbrauchsschlüssel
  erscheinen (mit Anzahl „X von Y").
- Karte „Neue Kostenart anlegen" steht jetzt vor der Kostenarten-Liste.
- „Objekt löschen" sitzt neben der Objektauswahl im Objekte-Tab.
- Beim Öffnen von „Einheiten & Mieter" wird die erste Einheit automatisch gewählt.
- Fehler behoben: doppelte Widget-IDs bei gleichnamigen Kostenarten in den
  Verbrauchskarten.

## 1.9.1 – 2026-11-27
- Vergleichs-Tab neu gestaltet: Gesamtkosten-Balken mit Jahresübersicht,
  Kostenarten als gruppierte Balken (Gruppe = Jahr), eigene Legende,
  Hover-Informationen, Seiten passen auf einen Bildschirm.

## 1.9.0 – 2026-11-25
- Abschluss-Checkliste mit Prüfprotokoll als PDF (automatisch im Jahres-ZIP).
- Vorauszahlungs-Schreiben nach § 560 Abs. 4 BGB (Vorschlag: Kostenanteil ÷ 12).

## 1.8.0 – 2026-11-25
- Fristen-Manager: gesetzliche Abrechnungsfrist je Objekt und Jahr, Resttage,
  Warnbanner beim Start, Abschließen/Wiederöffnen.
