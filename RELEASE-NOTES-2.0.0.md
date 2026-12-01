# Release 2.0.0 – NebenkostenFux

**Datum:** 2026-12-01
**Vorherige Version:** 1.9.2

## Download

| System | Datei |
|---|---|
| Windows | `Nebenkostenabrechnung-Portable.exe` (portabel, keine Installation) |
| Linux | `Nebenkostenabrechnung-2.0.0.AppImage` (`chmod +x`, dann starten) |
| Quellcode | Ordner `nebenkosten/` im Repo sowie automatisch `zip`/`tar.gz` unten bei den Assets |

## Neu in 2.0

- **Übersicht als Startseite** mit Kennzahlen, Status-Kacheln je Objekt, Erste-Schritte-Checkliste
  und Liquiditätsbetrachtung („davon Mieter").
- **Nachweis erstellter Abrechnungen** mit Datum und SHA-256-Prüfsumme; PDFs lassen sich identisch
  erneut erzeugen.
- **Verlauf (Logbuch)**: Änderungen an Beträgen, Zählerständen, Vorauszahlungen und Belegen.
- **Jahreswechsel-Assistent**: Kosten, Vorauszahlungen und Zählerstände ins neue Jahr übernehmen.
- **Excel-Export (.xlsx)** mit vier Blättern, Beträge als echte Zahlen.
- **Wärmepumpe**: Vorlage und Aufteilungshelfer für Heizstrom → Heizung/Warmwasser.
- **Teilabrechnung bei Mieterwechsel**: eine Abrechnung je Mieterperiode, tagesgenau (Tage/365),
  Vorauszahlung je Periode erfassbar.
- **Mieteranteil / Vermieteranteil getrennt** ausgewiesen (Übersicht, Liquidität, Abrechnung).
- **Über-Dialog**, Lizenz **AGPL-3.0**, Unterstützungshinweis (abschaltbar).
- Robustheit: deutsche Zahleneingaben, verständliche Meldung bei nicht öffnbarer Datenbank,
  geprüfte Backup-Wiederherstellung, Validierung der Eingaben, gesäuberte Dateinamen.

## Fehlerbehebung (wichtig)

**CO₂-Einstufung rechnete pro Wohnung.**
In 1.9.2 verwendete die Abrechnung die Fläche der einzelnen Wohnung als Bezugsgröße, der Reiter
„CO₂-Aufteilung" dagegen die Summe der vermieteten Flächen. Dadurch landete fast jede Wohnung in
Stufe 10 (95 % Vermieteranteil), während der Reiter z. B. Stufe 2 (10 %) anzeigte.

Jetzt gilt für alle Stellen der spezifische Ausstoß des Gebäudes (§ 5 CO2KostAufG:
Gesamtemissionen ÷ Gebäudefläche). Reiter, Abrechnung, PDF und Excel zeigen denselben
Prozentsatz. Fehlt die Gebäudefläche, wird die Summe aller Einheiten verwendet; fehlt auch die,
erscheint ein Hinweis statt einer falschen Stufe.

**Zu prüfen:** Wer mit 1.9.2 schon abgerechnet hat, sollte die betroffene Abrechnung neu erzeugen.

**Ölheizung:** In den Emissionsfaktor gehört 0,26640 (bzw. 0,2968 brutto), nicht der
Erdgas-Standardwert 0,20088. Der Hinweis steht jetzt auch in der Hilfe.

## Kompatibilität

- Datenbank wird ausschließlich additiv erweitert, `SCHEMA_VERSION` bleibt **2**.
- Bestehende Datenbanken öffnen ohne Migration und ohne Datenverlust.
- Eine 2.0-Datenbank lässt sich auch mit 1.9.2 weiter öffnen (Zusatztabellen werden ignoriert).
- Verteilerschlüssel, PDF-Layouts, CSV- und Excel-Formate unverändert.

## Tests

`cargo test` → **47 Tests grün**, darunter der neue Test
`co2_einstufung_gilt_fuer_das_gebaeude` (Reiter und Abrechnung müssen denselben Mieteranteil
zeigen).
