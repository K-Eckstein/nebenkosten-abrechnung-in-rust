use super::app::App;
use crate::ui::theme;
use eframe::egui;
use egui::Color32;

/// Ziel für freiwillige Unterstützung ("Kaffeekasse").
/// Zum Ändern des Links nur diese Zeile anpassen.
pub const PAYPAL_ME_URL: &str = "https://www.paypal.me/KaffekasseNebenkoste";

/// Öffnet eine URL im Standard-Browser (Linux, Windows, macOS).
pub fn open_url_in_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

fn tcol(dark: bool) -> Color32 {
    if dark { theme::TEXT } else { theme::L_TEXT }
}

impl App {
    pub fn ui_help(&mut self, ui: &mut egui::Ui) {
        let dark = self.dark_mode;
        let text = tcol(dark);

        theme::section_title(ui, "❓", "Hilfe & Handbuch", dark);
        ui.label(theme::muted(
            format!(
                "{} v{} – alle Funktionen Schritt für Schritt. \
                 Klicke auf einen Bereich, um ihn aufzuklappen.",
                crate::APP_NAME,
                crate::APP_VERSION
            ),
            dark,
        ));
        ui.add_space(10.0);

        donation_card(ui, dark);

        ui.add_space(14.0);

        // ============================================================
        // 1. Schnellstart
        // ============================================================
        egui::CollapsingHeader::new(header("🚀", "Schnellstart – in 10 Minuten zur ersten Abrechnung"))
            .default_open(true)
            .show(ui, |ui| {
                ui.add_space(4.0);
                let steps = [
                    ("1. Objekt anlegen", "Tab 'Objekte' → '+ Neu' → Name, Adresse, Gesamtfläche des Hauses (z. B. 114 m²) sowie die Vermieter-Daten (Briefkopf, Bank, IBAN/BIC) eintragen → '💾 Speichern'."),
                    ("2. Einheiten anlegen", "Tab 'Einheiten & Mieter' → Einheit links oben auswählen bzw. '+ Neue Einheit' → Bezeichnung, Fläche (m²), Zimmer → '💾 Einheit speichern'."),
                    ("3. Mieter anlegen", "In der Einheit auf '+ Neue Mieterperiode' → Mieter-Nr. (Vorschlag-Knopf), Name, Mietbeginn, Personenzahl. Mietende leer lassen, wenn der Mieter aktuell noch dort wohnt."),
                    ("4. Kostenarten prüfen", "Tab 'Kostenarten' → pro Zeile die Verteilungsart wählen (Standard: Wohnfläche) und die BetrKV-Nummer kontrollieren."),
                    ("5. Beträge eintragen", "Im Tab 'Kostenarten' im Block '💵 Beträge … (ganzjährig)' die Jahresbeträge pro Kostenart eintragen. Jede Änderung wird sofort gespeichert."),
                    ("6. Vorauszahlungen", "Im Tab 'Kostenarten' ganz unten die Jahressumme der Vorauszahlung pro Einheit eintragen."),
                    ("7. Verbrauch (optional)", "Tab 'Verbrauch' → Zählernummer, Anfangs- und Endstand für Kostenarten mit dem Schlüssel 'Verbrauch (Zählerstände)'."),
                    ("8. Belege sammeln (optional)", "Tab 'Belege & Rechnungen' → Stadtwerke-Rechnung, Müllabfuhr, Handwerker-Belege als PDF oder Foto ablegen und der Kostenart zuordnen. Sie wandern beim Jahres-ZIP automatisch in den Ordner 'Rechnungen/'."),
                    ("9. Abrechnen", "Tab 'Abrechnung' → '🚀 Alle Mieter jetzt abrechnen & PDFs erzeugen' → Zielordner wählen. Danach im Tab 'Fristen' auf 'Abschließen' klicken – damit ist vermerkt, dass die Abrechnung raus ist."),
                ];
                for (title, txt) in steps {
                    ui.horizontal(|ui| {
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new(format!("▸ {}", title)).strong().color(text));
                    });
                    ui.horizontal(|ui| {
                        ui.add_space(20.0);
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(txt).color(text));
                        });
                    });
                    ui.add_space(5.0);
                }
                ui.add_space(4.0);
                ui.label(egui::RichText::new(
                    "Tipp: Das Programm startet immer auf der Übersicht – dort steht auf einen \
                     Blick, wo etwas offen ist, und jede Kachel führt mit einem Klick ins Objekt. \
                     Objekt und Abrechnungsjahr werden weiterhin gemerkt."
                ).color(theme::SUCCESS).italics());
            });

        ui.add_space(4.0);

        // ============================================================
        // 1b. Übersicht (Dashboard)
        // ============================================================
        egui::CollapsingHeader::new(header("📊", "Übersicht (Startseite)"))
            .show(ui, |ui| {
                ui.add_space(4.0);
                help_section(ui, "KPI-Leiste oben",
                    "Vier Kacheln: Anzahl Objekte, Kostensumme des Jahres (mit 'davon Mieter'), \
                     Mieter-Saldo – also die Summe aus allen Abrechnungen der Mieter – und überfällige \
                     Fristen. Rot heißt: hier ist etwas zu tun. Ein negativer Mieter-Saldo ist ein \
                     Guthaben der Mieter, das ausgezahlt werden muss.", dark);
                help_section(ui, "Erste Schritte",
                    "Die Checkliste zeigt, was für das gewählte Objekt noch fehlt – vom Anlegen der \
                     Einheiten bis zum erzeugten PDF. Der Fortschritt kommt aus den eingegebenen \
                     Daten; sie verschwindet, wenn alles erledigt ist.", dark);
                help_section(ui, "Objekt-Kacheln",
                    "Je Objekt eine Kachel mit farbigem Statusstreifen (grün = erledigt, gelb = offen, \
                     rot = überfällig). Ein Klick wählt das Objekt aus und springt in den Objekte-Tab. \
                     Der Haken 'nur Handlungsbedarf' blendet alles Unauffällige aus.", dark);
                help_section(ui, "Liquidität",
                    "Soll = vereinbarte Vorauszahlungen, Ist = erfasste Kosten, dazu die Spalte \
                     'davon Mieter'. Die Zeile 'Deckung' zeigt, welcher Teil der Kosten durch \
                     Vorauszahlungen gedeckt ist; der Vermieteranteil (Leerstand, nicht vermietete \
                     Flächen, nicht umlagefähige Kosten) steht darunter. Wichtig: das Programm kennt \
                     keine tatsächlichen Zahlungseingänge, deshalb heißt es 'vereinbarte' \
                     Vorauszahlungen.", dark);
            });

        ui.add_space(4.0);

        // ============================================================
        // 1c. Nachweis, Verlauf, Excel, Wärmepumpe, Jahreswechsel
        // ============================================================
        egui::CollapsingHeader::new(header("📄", "Nachweis: erstellte Abrechnungen & Verlauf"))
            .show(ui, |ui| {
                ui.add_space(4.0);
                help_section(ui, "Erstellte Abrechnungen (Snapshot)",
                    "Bei jedem PDF- oder ZIP-Export speichert das Programm den kompletten Rechenstand \
                     mit Datum und Prüfsumme. Im Abrechnung-Tab unter 'Erstellte Abrechnungen' lässt \
                     sich später genau das damals versendete Ergebnis ansehen und erneut als PDF \
                     drucken – auch wenn Belege oder Zählerstände inzwischen geändert wurden.", dark);
                help_section(ui, "Wozu ist das gut?",
                    "Fragt ein Mieter Jahre später nach, wie seine Abrechnung zustande kam, kann man \
                     die Werte vom Versandtag zeigen statt der aktuellen Datenbank. Die Prüfsumme \
                     macht sichtbar, ob der Datensatz unverändert ist.", dark);
                help_section(ui, "Verlauf (Logbuch)",
                    "Jede Änderung an Beträgen, Zählerständen, Vorauszahlungen und Belegen wird \
                     automatisch festgehalten: wann, welche Kostenart, alter und neuer Betrag. Der \
                     Verlauf ist nur im Programm sichtbar, geht auf kein PDF und lässt sich nicht \
                     bearbeiten. Änderungen innerhalb von 15 Minuten werden zu einem Eintrag \
                     zusammengefasst.", dark);
            });

        ui.add_space(4.0);

        egui::CollapsingHeader::new(header("💶", "Excel-Export (.xlsx)"))
            .show(ui, |ui| {
                ui.add_space(4.0);
                help_section(ui, "Was entsteht?",
                    "Pro Objekt und Jahr eine Arbeitsmappe mit vier Blättern: 'Abrechnung' (Anteile je \
                     Einheit), 'Kosten' (Kostenarten mit Betrag und Schlüssel), 'Verbrauch' \
                     (Zählerstände) und 'Alle Jahre' (Summen je Jahr).", dark);
                help_section(ui, "Zahlen statt Text",
                    "Anders als beim CSV-Export sind die Beträge echte Zahlen mit deutschem \
                     Zahlenformat – in Excel kann man damit rechnen und Summen bilden.", dark);
            });

        ui.add_space(4.0);

        egui::CollapsingHeader::new(header("🔧", "Wärmepumpe richtig abrechnen"))
            .show(ui, |ui| {
                ui.add_space(4.0);
                help_section(ui, "Das Problem",
                    "Eine Wärmepumpe hat meist einen Stromzähler. Es gibt zwei ganz verschiedene Fälle: (1) die Anlage \
                     versorgt das ganze Haus mit Heizwärme UND Warmwasser – dann müssen beide getrennt abgerechnet werden \
                     (HeizkostenV). (2) eine Brauchwasser-Wärmepumpe erwärmt nur das Warmwasser – dann ist der ganze Strom \
                     Warmwasser und darf nicht geteilt werden.", dark);
                help_section(ui, "Brauchwasser-Wärmepumpe (nur Warmwasser)",
                    "Kostenarten-Tab → 'nur Warmwasser: 100 % über Warmwasserzähler'. Es entsteht EINE Kostenart. Den \
                     Strombetrag trägst du im Block 'Beträge' ein, die m³-Stände je Wohnung im Tab 'Verbrauch' unter genau \
                     dieser Kostenart. Ergebnis: jede Wohnung zahlt nach ihrem Warmwasserverbrauch, ohne Flächenanteil und \
                     ohne Schätzung. Wer die HeizkostenV anwenden will, nimmt stattdessen 'nur Warmwasser: 30 % Fläche / \
                     70 % Zähler'.", dark);
                help_section(ui, "Solarthermie auf dem Dach",
                    "Die Solaranlage erwärmt das Wasser mit, die Wärmepumpe liefert nur den Rest. Du musst nichts weiter \
                     einstellen: Trage als Betrag nur den tatsächlichen Strom der Wärmepumpe ein – das ist die Rechnung, \
                     die du bezahlst. Der Solarertrag taucht nirgends als Kosten auf, er kostet dich ja nichts.", dark);
                help_section(ui, "Elektrische Wärmepumpe und CO₂",
                    "Strom ist kein Brennstoff im Sinne des CO2KostAufG. Die Vorlagen legen ihre Kostenarten deshalb ohne \
                     Kennzeichen 'Heizkosten (CO₂)' an – es entsteht kein CO₂-Anteil. Öl/Gas daneben bekommt ihn wie gewohnt.", dark);
                help_section(ui, "Welche Kostenarten stehen im Dialog 'Strom aufteilen'?",
                    "Nur die, die zum Strom der Wärmepumpe passen: bei 'Kostenart Heizung' alles, was heizt (Wärmepumpe, \
                     Heizstrom, Heizöl, Gas, Fernwärme, Pellets), bei 'Kostenart Warmwasser' die Wärmepumpen- und \
                     Heizstrom-Kostenarten. Frischwasser, Fernwasser, Abwasser, Müll oder Grundsteuer haben mit dem \
                     Wärmepumpenstrom nichts zu tun und erscheinen nicht – bei Bedarf über 'alle Kostenarten anzeigen'.", dark);
                help_section(ui, "Mit Wärmemengenzählern (Standard)",
                    "Kostenarten-Tab → 'Vorlage mit Wärmemengenzählern'. Es entstehen zwei Kostenarten \
                     (Heizung und Warmwasser) mit 30 % Fläche / 70 % Verbrauch. Danach 'Strom \
                     aufteilen…': Gesamtstrom und beide Wärmemengen in kWh eingeben – das Programm \
                     rechnet das Verhältnis und zeigt die Kontrollsumme. Beispiel: 12.000 kWh Heizung \
                     und 3.000 kWh Warmwasser bei 1.500 € Strom = 1.200 € Heizung und 300 € \
                     Warmwasser.", dark);
                help_section(ui, "Ohne Zähler",
                    "Dann 'Vorlage ohne Zähler': Verteilung nach Wohnfläche (HeizkostenV § 12, wenn \
                     der Verbrauch nicht ermittelbar ist) und Aufteilung des Strombetrags in Prozent \
                     (z. B. 80 % Heizung). Das Prüfprotokoll vermerkt die Schätzung als Ausnahme; auf \
                     dem Mieter-PDF steht davon nichts.", dark);
                help_section(ui, "Wasserkosten nicht verwechseln",
                    "Frischwasser und Abwasser für das Brauchwasser sind eigene Rechnungen mit eigenem \
                     m³-Zähler. Sie werden als eigene Kostenarten erfasst und haben mit der \
                     Stromaufteilung nichts zu tun.", dark);
            });

        ui.add_space(4.0);

        egui::CollapsingHeader::new(header("🔄", "Jahreswechsel-Assistent"))
            .show(ui, |ui| {
                ui.add_space(4.0);
                help_section(ui, "Was er macht",
                    "Übersicht → 'Jahr vorbereiten…'. Er übernimmt Kostenbeträge, Vorauszahlungen \
                     (wahlweise mit Vorschlag aus den Kosten) und Zählerstände (Endstand wird neuer \
                     Anfangsstand) ins neue Jahr. Zum Schluss zeigt er ein Protokoll, was übernommen \
                     und was übersprungen wurde.", dark);
                help_section(ui, "Es wird nichts überschrieben",
                    "Vorhandene Einträge im Zieljahr bleiben unangetastet – nur leere Stellen werden \
                     gefüllt. Der Assistent lässt sich gefahrlos mehrfach ausführen.", dark);
            });

        ui.add_space(4.0);

        // ============================================================
        // 2. Objekte
        // ============================================================
        egui::CollapsingHeader::new(header("🏠", "Objekte & Vermieterdaten (Briefkopf)"))
            .show(ui, |ui| {
                ui.add_space(4.0);
                help_section(ui, "Mehrere Objekte verwalten",
                    "Oben in der Zeile 'Objekte:' stehen alle Objekte. '+ Neu' erzeugt ein leeres Objekt, ein Klick in der Liste lädt es in die Felder. \
                     '🗑 Objekt löschen' (neben der Auswahl) löscht das gewählte Objekt samt Einheiten, Mietern, Kosten und Abrechnungen – \
                     vorher kommt eine Sicherheitsabfrage. Ein doppelt angelegtes Objekt kann so einfach wieder entfernt werden.", dark);
                help_section(ui, "Objekt-Felder",
                    "Name des Objekts, Adresse und Gesamtfläche (m²). Die Gesamtfläche ist wichtig als Bezugsgröße für den Schlüssel \
                     'Anteil an Bezugsfläche' und als Plausibilitätscheck für die Summe der Einheiten.", dark);
                help_section(ui, "Vermieter-Briefkopf",
                    "Name, Adresse, Telefon und E-Mail erscheinen im Kopf der Mieter-PDFs. Bank, IBAN und BIC werden als Zahlungsziel \
                     auf jeder Abrechnung ausgegeben – bitte vollständig und korrekt eintragen.", dark);
                help_section(ui, "Logo",
                    "Über '📁 Wählen' eine Bilddatei auswählen; das Logo wird oben rechts auf jeder Mieter-PDF eingeblendet \
                     (ca. 40 mm breit). Mit '✖' entfernst du es wieder.", dark);
                help_section(ui, "Speichern",
                    "Alle Angaben werden mit '💾 Speichern' dauerhaft in der Datenbank abgelegt. Ohne Speichern gehen Änderungen verloren, \
                     sobald du das Objekt wechselst.", dark);
            });

        ui.add_space(4.0);

        // ============================================================
        // 3. Einheiten & Mieter
        // ============================================================
        egui::CollapsingHeader::new(header("🚪", "Einheiten, Mieterperioden & Haushalt"))
            .show(ui, |ui| {
                ui.add_space(4.0);
                help_section(ui, "Einheiten",
                    "Jede Wohnung/jedes Gewerbeobjekt ist eine Einheit. Pflichtfelder: Bezeichnung (z. B. 'Whg. 1. OG links'), \
                     Fläche in m² und Zimmerzahl. Die Fläche ist die Grundlage für die Umlage nach Wohnfläche. \
                     Nicht vermietete Einheiten (Leerstand) können mit Fläche angelegt bleiben – sie tauchen in der Abrechnung \
                     nur dann auf, wenn dort im Jahr ein Mieter aktiv war.", dark);
                help_section(ui, "Mieterperioden statt 'Mieter löschen'",
                    "Ein Mieterwechsel wird nicht durch Überschreiben gelöst, sondern durch eine neue Periode: alte Periode bekommt ein \
                     Mietende, neue Periode beginnt am Folgetag. So bleibt die Namenshistorie erhalten. Liegen zwei Perioden im selben \
                     Abrechnungsjahr, bekommt jeder Mieter seine eigene Teilabrechnung – Kosten und Vorauszahlung werden nach \
                     Belegungstagen geteilt.", dark);
                help_section(ui, "Felder der Mieterperiode",
                    "Mieter-Nr. (wird automatisch vorgeschlagen, kann leer bleiben = keine Nummer im PDF), Name, Mietbeginn (TT.MM.JJJJ), \
                     Mietende (leer = aktuell/unbefristet), Personenzahl (1–20) und optional die Mieter-Adresse als mehrzeiliger Text.\
                     Mit Enter beginnst du eine neue Zeile.", dark);
                help_section(ui, "Überschneidungen",
                    "Überlappen sich zwei Perioden derselben Einheit, erscheint oben ein orangefarbener Hinweis '⚠ N Mieterperiode(n) \
                     ueberschneiden sich (siehe Markierung)' und die betroffenen Zeilen sind farbig markiert. In der Abrechnung \
                     zählt dann jeder Tag doppelt – über ein volles Jahr hinaus wird aber nichts verteilt, der Überhang bleibt \
                     beim Vermieter. Bitte Mietende/Mietbeginn korrigieren.", dark);
                help_section(ui, "Haushaltsmitglieder",
                    "Unter der ausgewählten Periode können Vorname, Nachname und Geburtsdatum der Haushaltsmitglieder gepflegt werden. \
                     Wird eine bestehende Periode erneut gespeichert, bleiben die Mitglieder erhalten – sie müssen nicht neu eingegeben werden.", dark);
            });

        ui.add_space(4.0);

        // ============================================================
        // 4. Kostenarten & Schlüssel
        // ============================================================
        egui::CollapsingHeader::new(header("💰", "Kostenarten & Umlageschlüssel"))
            .show(ui, |ui| {
                ui.add_space(4.0);
                help_section(ui, "Kostenarten",
                    "Die 17 wichtigsten BetrKV-Kostenarten sind vorbelegt (Grundsteuer, Wasser, Heizung, Müll, Versicherung usw.). \
                     Neue eigene Kostenarten legst du über '➕ Neue Kostenart anlegen' an – inklusive BetrKV-Nr. (0 = individuell). \
                     '🗑' löscht eine Kostenart, die nicht mehr benötigt wird.", dark);
                help_section(ui, "BetrKV-Nummern",
                    "Die Nummer ist nur ein Ordnungskriterium und erscheint als Positionsnummer in der Tabelle; sie beeinflusst die \
                     Berechnung nicht.", dark);
                help_section(ui, "Betrag laut Rechnung je Einheit",
                    "Manche Rechnungen kommen pro Wohnung (typisch: Müll, teils Niederschlagswasser, Kabel-TV). Öffne in der \
                     Kostenarten-Zeile den Knopf '⋯' und setze dort 'laut Rechnung je Einheit' – dann erscheint unter den \
                     Beträgen der Block 'Laut Rechnung – Betrag je Einheit', in dem du je Wohnung den Betrag der eigenen \
                     Rechnung einträgst. Der Gesamtbetrag ergibt sich aus der Summe; verteilt wird nichts mehr. Auf der \
                     Abrechnung steht die Zeile als '… (laut Rechnung)'. Eine leere Wohnung mit eigener Rechnung trägt der Vermieter.", dark);
                help_section(ui, "Kennzeichen 'Heizkosten (CO₂)'",
                    "Nur Kostenarten mit diesem Kennzeichen (Knopf '⋯' in der Zeile) bekommen den CO₂-Anteil aus dem \
                     CO₂-Reiter (Brennstoffe: Öl, Gas, Fernwärme, Pellets). Wasser, Müll, Versicherung und \
                     Wärmepumpen-Strom bleiben unberührt. Bei den vorbelegten Kostenarten 'Heizung' und 'Warmwasser' ist \
                     es gesetzt; sonst verteilt sich der CO₂-Betrag nicht mehr mehrfach, sondern genau einmal. Steht am \
                     Zeilenende der Hinweis 'CO₂-Anteil', ist das Kennzeichen aktiv – sonst ist es aus.", dark);

                ui.add_space(4.0);
                ui.label(egui::RichText::new("Die acht Umlageschlüssel im Detail").strong().color(theme::PRIMARY));
                ui.add_space(4.0);
                let keys: [(&str, &str, &str); 8] = [
                    ("Wohnflaeche", "Einheit m² / Summe aller vermieteten m²", "Standard für Gebäudekosten (Versicherung, Grundsteuer, Allgemeinstrom)."),
                    ("Personen", "Personenzahl / Summe der Personen", "Sinnvoll bei stark unterschiedlicher Belegung."),
                    ("Gleiche Anteile (pro Einheit)", "1 / Anzahl der Einheiten", "Nur bei gleich großen, gleich genutzten Einheiten korrekt."),
                    ("Verbrauch (Zaehlerstaende)", "Endstand − Anfangsstand / Gesamtverbrauch", "Für Wasser und Heizung; ohne Zählerstände entsteht eine Warnung."),
                    ("Belegungstage", "Tage im Jahr / Summe aller Mietertage", "Faire Lösung bei unterjährigem Ein-/Auszug."),
                    ("Flaeche x Personen", "m² × Personen / Summe", "Typisch für Warmwasser, wenn kein Zähler vorhanden ist."),
                    ("2-Schluessel-Mix (X% A / Rest B)", "X % nach Schlüssel A + Rest nach Schlüssel B", "HeizkostenV: z. B. 30 % Fläche + 70 % Verbrauch. 0 % ist erlaubt – dann 100 % nach Schlüssel B (z. B. nur Zähler)."),
                    ("Anteil an Bezugsflaeche (frei einstellbar)", "Einheit m² / Bezugsfläche", "Fixkosten: nicht vermietete Fläche trägt der Vermieter."),
                ];
                egui::Grid::new("help_keys").striped(true).num_columns(3).spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label(egui::RichText::new("Schlüssel").strong().color(text));
                    ui.label(egui::RichText::new("Formel").strong().color(text));
                    ui.label(egui::RichText::new("Wann verwenden?").strong().color(text));
                    ui.end_row();
                    for (name, formula, when) in keys {
                        ui.label(egui::RichText::new(name).color(text));
                        ui.label(egui::RichText::new(formula).color(theme::PRIMARY));
                        ui.label(egui::RichText::new(when).color(text));
                        ui.end_row();
                    }
                });

                ui.add_space(6.0);
                help_section(ui, "2-Schlüssel-Mix einstellen",
                    "Verteilungsart '2-Schluessel-Mix (X% A / Rest B)' wählen → darunter erscheinen 'Anteil A:' (Prozent), 'Schlüssel A:' \
                     und 'Schlüssel B:'. Rechts steht zur Kontrolle der berechnete Rest (z. B. '| Rest 70%: Verbrauch'). \
                     Ein Schlüssel darf auch ohne Gewicht bleiben – dann zahlt diese Seite 0.", dark);
                help_section(ui, "Anteil an Bezugsfläche",
                    "Nutze diesen Schlüssel für Fixkosten (Grundsteuer, Versicherung), wenn du vermietete Fläche und Gesamtfläche hast. \
                     Beispiel: Haus 114 m², Wohnung 48,7 m². Rest trägt der Vermieter. Die Bezugsfläche kann pro Kostenart frei \
                     eingestellt werden (0 = Objekt-Gesamtfläche). In der PDF erscheint die Position als 'Name (48 m² / 114 m² Bezug)'.", dark);
                help_section(ui, "Umlagefähig oder nicht? (gemischte Rechnungen)",
                    "Viele Handwerker-Rechnungen enthalten beides: umlagefähige Leistungen (z. B. Wartung der \
                     Heizung, Anfahrt zum Wartungstermin) und nicht umlagefähige Positionen (Ersatzteile, \
                     Reparatur, Instandhaltung – und eine Montage, die zum Einbau des Ersatzteils gehört). \
                     Trage in diesem Fall nur den umlagefähigen Bruttobetrag als Kostenart ein (eigene Zeile, \
                     z. B. 'Heizung – Wartung'); die übrigen Positionen bleiben außerhalb der Abrechnung, die \
                     Rechnung selbst hebst du als Beleg auf.\n\n\
                     Beispiel: Wartung 180,00 € + Anfahrt 15,00 € = 195,00 € netto → 232,05 € brutto umlagefähig. \
                     Motor 199,50 € + Dichtung 18,00 € + Montage 154,25 € = 371,75 € netto bleiben beim Vermieter.\n\n\
                     Folge: In Übersicht und Liquidität stehen dann nur die umlagefähigen Kosten als \
                     Objektkosten – die nicht umlagefähigen Beträge sind bewusst nicht im Programm, sondern \
                     in der Rechnung (und damit in deiner Steuer) erfasst.", dark);
            });

        ui.add_space(4.0);

        // ============================================================
        // 4b. Belege & Rechnungen
        // ============================================================
        egui::CollapsingHeader::new(header("🗄", "Belege & Rechnungen (papierlose Ablage)"))
            .show(ui, |ui| {
                ui.add_space(4.0);
                help_section(ui, "Wozu dieser Tab?",
                    "Hier sammelst du die Originalbelege zum Abrechnungsjahr: Stadtwerke-Rechnung, Müllabfuhr, \
                     Versicherung, Handwerker-Rechnung – als PDF vom Kundenportal oder als Handyfoto. Alles, was \
                     du hier ablegst, landet beim Jahres-ZIP automatisch im Ordner 'Rechnungen/'.", dark);
                help_section(ui, "Beleg übernehmen",
                    "Drei Wege: Dateien mit der Maus ins Fenster ziehen (funktioniert in jedem Tab), oben auf \
                     '+ Rechnung hinzufügen' klicken oder mit 'Belegordner einlesen' einen ganzen Ordner wählen \
                     (z. B. den Scanner-Ordner oder einen Cloud-Sync-Ordner). Danach im kleinen Fenster Kostenart, \
                     Datum und – bei einer einzelnen Datei – den Betrag eintragen. Bei mehreren Dateien auf einmal \
                     gilt die Kostenart für alle.", dark);
                help_section(ui, "Wo liegen die Dateien?",
                    "Im Ordner 'belege' direkt neben der Datenbank: belege/<jahr>/<objekt>/2025-10-10_Muellabfuhr.pdf. \
                     Die Dateien werden kopiert und dabei sauber umbenannt (Datum zuerst, dann Kostenart) – die \
                     Originaldatei bleibt unangetastet. Der Button 'Belege-Ordner öffnen' in den Einstellungen zeigt \
                     den Ordner im Dateimanager.", dark);
                help_section(ui, "Zuordnung ändern",
                    "Die Kostenart lässt sich in der Tabelle pro Zeile jederzeit umstellen, ebenso Datum und Betrag. \
                     Wird eine Kostenart gelöscht, bleiben die Belege erhalten und rutschen auf 'Ohne Zuordnung'.", dark);
                help_section(ui, "Betragsabgleich",
                    "Der Kasten 'Belegsumme gegen gebuchte Beträge' zeigt je Kostenart, ob die Belege zu dem Betrag \
                     passen, den du im Tab 'Kostenarten' eingetragen hast. Stimmt es nicht, steht die Differenz in \
                     Gelb; passt es, steht dort 'passt'.", dark);
                help_section(ui, "Belege wieder entfernen",
                    "Das 🗑 in der Zeile fragt vorher nach. Gelöscht wird nur die Kopie im Belege-Ordner; deine \
                     Originaldatei bleibt, wo sie ist.", dark);
                help_section(ui, "Belege im Backup",
                    "Die automatischen Sicherungen beim Beenden enthalten nur die Datenbank (schnell, klein). \
                     Mit 'Backup mit Belegen (ZIP)' in den Einstellungen sicherst du Datenbank + kompletten Belege-Ordner \
                     in einer Datei; auch diese ZIP lässt sich über 'Backup wiederherstellen' zurückspielen.", dark);
            });

        ui.add_space(4.0);

        // ============================================================
        // 4c. Fristen
        // ============================================================
        egui::CollapsingHeader::new(header("⏰", "Fristen & Abrechnungstermine"))
            .show(ui, |ui| {
                ui.add_space(4.0);
                help_section(ui, "Wozu dieser Tab?",
                    "Er zeigt für jedes Objekt und Jahr, bis wann die Abrechnung dem Mieter zugegangen \
                     sein muss. Grundlage ist § 556 Abs. 3 BGB: 12 Monate nach Ende des \
                     Abrechnungszeitraums. Bei Abrechnung nach Kalenderjahr ist das der 31.12. des \
                     Folgejahres – für 2025 also der 31.12.2026. Danach sind Nachforderungen \
                     ausgeschlossen.", dark);
                help_section(ui, "Woher die Fristen kommen",
                    "Du trägst nichts ein: Sobald für ein Objekt und Jahr Kosten, Vorauszahlungen \
                     oder Zählerstände erfasst sind, entsteht die Frist automatisch. Die Liste ist \
                     nach Datum sortiert; überfällige Jahre stehen rot, Jahre in den nächsten \
                     60 Tagen gelb.", dark);
                help_section(ui, "Abrechnung abschließen",
                    "Sobald du im Tab 'Abrechnung' die Mieter-PDFs erzeugst oder das Jahres-ZIP \
                     speicherst, wird die Abrechnung automatisch als abgeschlossen vermerkt – die \
                     Frist und der Hinweisbalken verschwinden dann. Alternativ rechts in der Zeile \
                     auf 'Abschließen' klicken. Ein Klick auf 'wieder öffnen' im Bereich \
                     'Abgeschlossen' macht den Vermerk rückgängig, falls doch noch etwas geändert \
                     werden muss.", dark);
                help_section(ui, "Der Hinweis beim Start",
                    "Liegt eine Frist in den nächsten 60 Tagen oder ist sie überschritten, erscheint \
                     oben ein farbiger Balken mit Objekt, Jahr, Resttagen und Fristdatum. \
                     'Zur Abrechnung' springt direkt in das richtige Objekt und Jahr, 'Später' \
                     blendet den Balken für diese Sitzung aus. In der Seitenleiste steht die Zahl \
                     der offenen Fristen neben dem Tab.", dark);
                help_section(ui, "Grenzen",
                    "Die Frist gilt für den Zugang beim Mieter, nicht für das Datum des Schreibens – \
                     Zustellnachweis aufbewahren. Gerechnet wird mit Abrechnungszeitraum = \
                     Kalenderjahr; ein vertraglich abweichender Zeitraum wird (noch) nicht \
                     berücksichtigt. Das Programm ist eine Erinnerungshilfe und ersetzt keine \
                     Rechtsberatung.", dark);
            });

        ui.add_space(4.0);

        // ============================================================
        // 5. Beträge & Vorauszahlungen
        // ============================================================
        egui::CollapsingHeader::new(header("💵", "Jahresbeträge, Vorauszahlungen & Jahreswechsel"))
            .show(ui, |ui| {
                ui.add_space(4.0);
                help_section(ui, "Beträge (ganzjährig)",
                    "Im Block '💵 Beträge <Jahr> (ganzjährig)' trägst du die tatsächlichen Jahreskosten je Kostenart ein – so wie sie in den \
                     Rechnungen stehen (brutto, einschließlich MwSt.). Die Beträge werden pro Objekt und Jahr gespeichert, frühere Jahre \
                     bleiben also unverändert erhalten.", dark);
                help_section(ui, "Teiljahre tagesgenau",
                    "Der eingegebene Betrag gilt für das volle Kalenderjahr. Ist ein Mieter nur einen Teil des Jahres da, wird sein \
                     Kostenanteil automatisch mit 'Tage im Jahr / 365' gekürzt – auch bei einem Wechsel mitten im Monat wird also \
                     tagesgenau gerechnet. Der nicht belegte Teil bleibt Vermieteranteil.", dark);
                help_section(ui, "Mieterwechsel im Jahr",
                    "Wohnen in einem Kalenderjahr zwei Mieter in derselben Einheit, bekommt jeder seine eigene Teilabrechnung: \
                     Kostenanteil und Vorauszahlung werden nach Belegungstagen geteilt. Im Block '💳 Vorauszahlungen' steht dann \
                     jede Mieterperiode mit ihrem Zeitraum einzeln – dort kannst du unterschiedliche Beträge eintragen; bleibt ein \
                     Feld unverändert, gilt der Tagesanteil der Jahresvorauszahlung.", dark);
                help_section(ui, "Vorauszahlungen",
                    "Im Block '💳 Vorauszahlungen (Jahressumme) <Jahr>' trägst du je Einheit die Summe der im Jahr gezahlten Vorauszahlungen \
                     ein (12 × Monatsbetrag). Diese Summe wird direkt gegen den Kostenanteil des Mieters verrechnet; die Differenz ist \
                     Guthaben (negativ) oder Nachzahlung (positiv).", dark);
                help_section(ui, "Jahreswechsel kopieren",
                    "Der Block '🔄 Jahreswechsel: Daten aus Vorjahr kopieren' spart Tipparbeit: 'Kosten kopieren' übernimmt alle Beträge, \
                     'Vorauszahlungen kopieren' die Vorauszahlungen aus dem Vorjahr. Die Variante 'mit Vorschlag' berechnet einen \
                     sinnvollen neuen Monatsbetrag aus der letzten Abrechnung.", dark);
                help_section(ui, "Zahlen eingeben",
                    "Alle Betragsfelder sind Drag-Werte: Du kannst direkt tippen (Doppelklick) oder mit gedrückter Maustaste nach links/rechts \
                     ziehen. Gespeichert wird automatisch beim Verlassen des Feldes.", dark);
            });

        ui.add_space(4.0);

        // ============================================================
        // 6. Verbrauch
        // ============================================================
        egui::CollapsingHeader::new(header("📊", "Verbrauch & Zählerstände"))
            .show(ui, |ui| {
                ui.add_space(4.0);
                help_section(ui, "Wann erscheint dieser Tab?",
                    "Es werden nur Kostenarten mit dem Schlüssel 'Verbrauch (Zählerstaende)' – auch innerhalb eines 2-Schlüssel-Mixes – \
                     und mindestens eine Einheit angezeigt. Alles andere wird nicht über Zähler abgerechnet.", dark);
                help_section(ui, "Eingabe",
                    "Pro Kostenart gibt es eine Tabelle: Einheit, Zählernr., Anfang, Ende und der daraus berechnete Verbrauch. \
                     Der Verbrauch ist 'Ende − Anfang' und wird sofort in Blau angezeigt. Negative Stände (Zählertausch/Rücklauf) \
                     bitte als 0 oder korrigierten Stand erfassen.", dark);
                help_section(ui, "Zählerwechsel im Laufe des Jahres",
                    "Wurde ein Zähler unterjährig getauscht, klicke in der Zeile der Einheit auf '+ Zählerwechsel'. \
                     Es erscheint eine zusätzliche Zeile für den neuen Zähler: Zählernummer, Anfangsstand (bei einem neuen \
                     Zähler meist 0) und Endstand eintragen. Die Spalte 'Verbrauch' der Hauptzeile zeigt dann automatisch \
                     die Summe aller Zähler dieser Einheit – genau dieser Wert fließt in die Abrechnung ein. Mit \
                     '🗑 entfernen' löschst du eine Zusatzzeile wieder.", dark);
                help_section(ui, "Anfangsstände übernehmen",
                    "Mit '↩ Anfangsstände aus Endständen <Vorjahr> übernehmen' werden die Endstände des Vorjahres zu den Anfangsständen \
                     des neuen Jahres – die übliche Abrechnung über Zählergrenzen hinweg. Wurde der Zähler im Vorjahr getauscht, \
                     wird automatisch der zuletzt eingetragene (neue) Zähler übernommen.", dark);
                help_section(ui, "Fehlende Zählerstände",
                    "Hat eine Kostenart einen Betrag, aber keinen einzigen Zählerstand > 0, erscheint im Tab 'Abrechnung' eine Warnung und \
                     die Kostenart wird mit 0 € verteilt. Ohne Verbrauch lieber einen Flächen-/Personenschlüssel verwenden.", dark);
            });

        ui.add_space(4.0);

        // ============================================================
        // 7. CO2
        // ============================================================
        egui::CollapsingHeader::new(header("🌱", "CO₂-Kostenaufteilung (CO2KostAufG)"))
            .show(ui, |ui| {
                ui.add_space(4.0);
                help_section(ui, "Wann ist das relevant?",
                    "Nur wenn DU den Brennstoff einkaufst (Zentralheizung mit Öl-/Gastank bzw. -lieferung). Bei Etagenheizung oder \
                     Fernwärme ohne Brennstofflieferung bleibt der Tab leer.", dark);
                help_section(ui, "Eingabewerte",
                    "Brennstoffverbrauch in kWh (brennwertbezogen), Umrechnungsfaktor Heizwert/Brennwert (Erdgas 0,903), \
                     Emissionsfaktor in kg CO₂/kWh, CO₂-Preis in EUR/t sowie die Gebäudefläche in m² (alle beheizten \
                     Wohnflächen des Hauses; ist sie leer, wird sie aus den Einheiten übernommen). Zusätzlich ein Häkchen: \
                     'Nichtwohngebäude (50/50)'. Weiterer Hinweis: Bei Ölheizung gehört in \
                     den Emissionsfaktor 0,26640 (bzw. 0,2968 für die Brutto-Liter-Berechnung), nicht der Erdgas-Standardwert.", dark);
                help_section(ui, "Typische Emissionsfaktoren",
                    "Erdgas 0,20088 · Heizöl 0,26640 (bzw. 0,2968 für die Brutto-Liter-Berechnung) · Fernwärme je nach Anbieter. \
                     Diese Werte stehen als Hinweis direkt unter den Eingabefeldern.", dark);
                help_section(ui, "Wie funktioniert die Berechnung?",
                    "Stufenmodell (1–10) nach kg CO₂/m²·a: je schlechter das Gebäude, desto höher der Vermieteranteil. \
                     WICHTIG: Es zählt der spezifische Ausstoß des GEBÄUDES – die gesamten CO₂-Emissionen geteilt durch die \
                     Gebäudefläche, nicht die Fläche der einzelnen Wohnung. Deshalb gilt die Einstufung für alle Wohnungen \
                     gleich, und der Reiter 'CO₂-Aufteilung' zeigt denselben Prozentsatz wie die Abrechnung.", dark);
                help_section(ui, "Mehrwertsteuer beachten!",
                    "Die Öl-/Gasrechnung ist brutto. Das Programm rechnet die 19 % MwSt. automatisch mit ein, damit der Vermieteranteil \
                     exakt abgezogen wird.", dark);
                help_section(ui, "Ergebnis",
                    "Unter '📊 Berechnung' siehst du CO₂-Ausstoß, spezifischen Ausstoß, Einstufung, Mieter-/Vermieteranteil in Prozent und \
                     in Euro. Der Vermieteranteil wird bei der Abrechnung von den Heizkosten abgezogen – die Mieter tragen nur den Rest.", dark);
            });

        ui.add_space(4.0);

        // ============================================================
        // 8. Abrechnung
        // ============================================================
        egui::CollapsingHeader::new(header("📄", "Abrechnung, PDF & Export"))
            .show(ui, |ui| {
                ui.add_space(4.0);
                help_section(ui, "Warnungen vor der Berechnung",
                    "Oben im Tab erscheint ein gelber Kasten, wenn Angaben fehlen (z. B. 'Objekt hat keinen Namen', 'Kostenart hat \
                     250,00 EUR, aber keine Zaehlerstaende', 'Einheit ohne aktiven Mieter'). Die Warnungen blockieren nichts – \
                     sie zeigen nur, wo die Abrechnung unplausibel werden könnte.", dark);
                help_section(ui, "Schnellabrechnung",
                    "Ein Klick auf '🚀 Alle Mieter jetzt abrechnen & PDFs erzeugen' berechnet alle Mieter, erzeugt je Mieter eine \
                     PDF-Abrechnung, legt die Übersicht dazu und öffnet anschließend den Zielordner.", dark);
                help_section(ui, "Einzelne Auswertungen",
                    "'Berechnen' zeigt die Tabelle (Monate, Kostenanteil, Vorauszahlung, Saldo). Danach stehen dir zur Verfügung: \
                     'Einzel-PDF (ausgewaehlter Mieter)', 'Alle Mieter-PDFs erzeugen', 'Archiv-PDF (alle Einheiten)' und \
                     'Vermieter-Uebersicht (PDF)'.", dark);
                help_section(ui, "Abschluss-Checkliste",
                    "Oben im Tab steht für das gewählte Jahr eine Prüfliste: Stammdaten, Einheiten, Mieter, \
                     Kostenbeträge, Zählerstände (nur wenn eine Verbrauchs-Kostenart gebucht ist), \
                     Vorauszahlungen, Belege und Belegsummen. Ausrufezeichen in Rot sind Pflichtpunkte – \
                     solange einer offen ist, fehlt für eine saubere Abrechnung noch etwas. Die Liste \
                     rechnet mit denselben Werten wie die PDFs.", dark);
                help_section(ui, "Erinnerung verschwindet von selbst",
                    "Die Frist im Tab 'Fristen' und der Balken beim Start sind erledigt, sobald die \
                     Abrechnung erzeugt wurde: das Programm setzt den Abschluss-Vermerk \
                     automatisch, wenn du die Mieter-PDFs erzeugst oder das Jahres-ZIP speicherst.", dark);
                help_section(ui, "Prüfprotokoll",
                    "'Prüfprotokoll als PDF…' erzeugt eine Seite mit allen Kennzahlen (Einheiten, belegte \
                     Einheiten, Gesamtkosten, Vorauszahlungen, Saldo) und allen Prüfpunkten samt Ergebnis. \
                     Das Protokoll liegt zusätzlich automatisch im Jahres-ZIP als 'Pruefprotokoll_<Jahr>.pdf' – \
                     als Nachweis, dass die Abrechnung geprüft wurde.", dark);
                help_section(ui, "Vorauszahlungs-Schreiben",
                    "'Vorauszahlungs-Schreiben…' erzeugt pro Mieter ein kurzes Anschreiben zur neuen \
                     monatlichen Vorauszahlung (Grundlage: Kostenanteil ÷ belegte Monate, auf volle Euro gerundet; \
                     bei Mieterwechsel im Jahr bekommt jeder Mieter sein eigenes Schreiben). \
                     Im Dialog lassen sich Datum 'gültig ab' (Standard 1. Januar des Folgejahres) und die \
                     Beträge pro Mieter ändern; die Beträge werden auf Wunsch gleich als Vorauszahlung fürs \
                     Folgejahr gespeichert. Die Anpassung erfolgt in Textform auf Grundlage der Abrechnung.", dark);
                help_section(ui, "Jahresarchiv als ZIP",
                    "'Jahresarchiv (ZIP)' erzeugt ein ZIP mit daten.json, allen PDFs und dem Prüfprotokoll für \
                     die 10-jährige Aufbewahrung. Die im Tab 'Belege & Rechnungen' abgelegten Originalbelege \
                     liegen darin im Ordner 'Rechnungen/'.", dark);
                help_section(ui, "CSV-Export",
                    "Drei Varianten: 'Kosten je Kostenart' (eine Zeile pro Kostenart und Einheit), 'Positionen je Mieter' \
                     (eine Zeile pro Abrechnungsposition) und 'Zusammenfassung' (eine Zeile pro Einheit). Semikolon-getrennt, \
                     direkt in LibreOffice/Excel zu öffnen.", dark);
                help_section(ui, "Heizkosten & CO₂-Aufteilung in der PDF",
                    "Das Programm teilt die Position in zwei Zeilen auf: 1. 'Heizung' (ohne CO₂) und 2. 'Heizung (CO₂-Anteil)'. \
                     Ganz unten steht, wie viel der Vermieter übernommen hat.", dark);
                help_section(ui, "Guthaben/Nachzahlung",
                    "Das Programm berechnet automatisch die Differenz aus Kostenanteil und Vorauszahlung. Ein negativer Saldo \
                     bedeutet Guthaben des Mieters, ein positiver Saldo eine Nachzahlung.", dark);
                help_section(ui, "Hinweis nach der Abrechnung",
                    "Nach einer erfolgreichen Abrechnung erscheint unter der Tabelle ein kurzer Hinweis \
                     mit der Bitte um Unterstützung (Kaffeekasse, Danke oder Erfahrung per Mail). Er \
                     blockiert nichts: Das kleine × schließt ihn, beim nächsten Objekt oder Jahr kann \
                     er wieder erscheinen; 'Nie wieder anzeigen' schaltet ihn dauerhaft ab \
                     (einschaltbar in den Einstellungen). Höchstens einmal je Objekt und Jahr.", dark);
                help_section(ui, "Drucken",
                    "Die PDF öffnet sich im Standard-Viewer – dort mit Strg+P drucken. Auf jeder Abrechnung stehen Zahlungsziel \
                     (Bank, IBAN, BIC) und der Hinweis auf die Widerspruchsfrist.", dark);
            });

        ui.add_space(4.0);

        // ============================================================
        // 9. Vergleich
        // ============================================================
        egui::CollapsingHeader::new(header("📈", "Jahresvergleich"))
            .show(ui, |ui| {
                ui.add_space(4.0);
                help_section(ui, "Was zeigt dieser Tab?",
                    "Oben ein Balkendiagramm der Gesamtkosten pro Jahr – mit Betrag über jedem Balken und der Veränderung in Prozent \
                     in der Tabelle darunter. Darunter dasselbe je Kostenart: eine Gruppe pro Jahr, ein Balken je Kostenart, jede \
                     Kostenart mit eigener Farbe (Legende direkt über dem Diagramm). Die genauen Beträge stehen zusätzlich in der \
                     Tabelle 'Kostenarten im Detail'. So erkennst du Ausreißer (z. B. Wasser, Heizung) auf einen Blick.", dark);
                help_section(ui, "Maus darüber halten",
                    "Fährst du mit der Maus über ein Diagramm, zeigt es Kostenart, Jahr und Betrag an der Mausposition. Zoomen ist \
                     abgeschaltet, damit das Mausrad weiter die Seite scrollt.", dark);
                help_section(ui, "Voraussetzung",
                    "Es müssen für mehrere Jahre Beträge im Tab 'Kostenarten' erfasst sein. Die Zahlen kommen aus denselben Eingaben \
                     wie die Abrechnung – es wird nichts zusätzlich gepflegt.", dark);
            });

        ui.add_space(4.0);

        // ============================================================
        // 10. Backup
        // ============================================================
        egui::CollapsingHeader::new(header("💾", "Einstellungen, Backup & Datensicherheit"))
            .show(ui, |ui| {
                ui.add_space(4.0);
                help_section(ui, "Wo liegen meine Daten?",
                    "In der SQLite-Datei nebenkosten.db im Benutzerverzeichnis (der genaue Pfad steht oben im Tab 'Einstellungen'). \
                     Backups liegen im Unterordner backups/.", dark);
                help_section(ui, "Auto-Backup",
                    "Beim Beenden wird automatisch eine Sicherung im backups/-Ordner abgelegt (die letzten 10 werden behalten). \
                     Bei Bedarf erinnert dich das Programm nach einer einstellbaren Zahl von Tagen an ein manuelles Backup.", dark);
                help_section(ui, "Backup jetzt erstellen / wiederherstellen",
                    "'Backup jetzt erstellen...' speichert eine Kopie an einen frei gewählten Ort (empfohlen: USB-Stick oder Cloud-Ordner). \
                     'Backup wiederherstellen...' merkt die gewählte Datei vor und schließt das Programm; beim nächsten Start wird sie \
                     eingespielt.", dark);
                help_section(ui, "Umzug auf einen anderen Rechner",
                    "Programm auf dem neuen Rechner starten, dort 'Backup wiederherstellen...' mit der Kopie der nebenkosten.db ausführen. \
                     Logo-Datei(en) gegebenenfalls neu auswählen.", dark);
                help_section(ui, "Über, Lizenz & Unterstützung",
                    "Im Tab 'Einstellungen' unter 'Über' gibt es den Knopf zum Über-Dialog (Version, Autor, \
                     Lizenz, Quellcode-Link, Kaffeekasse) und den Schalter, mit dem der Unterstützungshinweis \
                     wieder eingeblendet wird. Derselbe Dialog öffnet sich per Klick auf die Versionszeile \
                     unten links in der Seitenleiste.", dark);
            });

        ui.add_space(4.0);

        // ============================================================
        // 11. Recht
        // ============================================================
        egui::CollapsingHeader::new(header("📜", "Rechtliche Hinweise (Kurzfassung)"))
            .show(ui, |ui| {
                ui.add_space(4.0);
                help_section(ui, "Abrechnungsfrist",
                    "Über die Nebenkosten muss binnen 12 Monaten nach Ende des Abrechnungszeitraums abgerechnet werden \
                     (§ 556 Abs. 3 BGB). Nach Ablauf dieser Frist sind Nachforderungen in der Regel ausgeschlossen.", dark);
                help_section(ui, "Widerspruchsfrist",
                    "Der Mieter hat 12 Monate nach Erhalt der Abrechnung Zeit für Einwände; er muss die Abrechnung auf Verlangen \
                     prüfen und Belegeinsicht gewähren.", dark);
                help_section(ui, "Aufbewahrung",
                    "Abrechnungen und Belege sollten mindestens 10 Jahre aufbewahrt werden (steuerlich 6 Jahre für \
                     Einkünfte aus Vermietung). Das Jahresarchiv (ZIP) ist dafür gedacht.", dark);
                help_section(ui, "HeizkostenV",
                    "Heizkosten müssen mindestens zur Hälfte verbrauchsabhängig abgerechnet werden (üblich: 30 % Grundkosten, \
                     70 % Verbrauch). Der '2-Schluessel-Mix' bildet das ab; fehlende Zähler führen zu einer Warnung.", dark);
                help_section(ui, "Vertragliche Schlüssel",
                    "Maßgeblich ist immer die Vereinbarung im Mietvertrag. Das Programm kennt alle gängigen Schlüssel, entscheidet aber \
                     nicht, welcher zulässig ist.", dark);
                help_section(ui, "Keine Rechts- oder Steuerberatung",
                    "Das Programm rechnet und dokumentiert, ersetzt aber keine Rechts- oder Steuerberatung. \
                     Für die Richtigkeit der eingegebenen Daten und die rechtliche Zulässigkeit der \
                     Abrechnung ist der Nutzer verantwortlich. Bitte jede Abrechnung vor dem Versand prüfen.", dark);
                help_section(ui, "Haftung",
                    "Die Nutzung erfolgt auf eigene Gefahr. Es wird keine Gewähr für die Richtigkeit, \
                     Vollständigkeit oder Verfügbarkeit übernommen – außer bei Vorsatz, grober \
                     Fahrlässigkeit und Personenschäden. Sichere regelmäßig die Datenbank (Backup), \
                     damit kein Datenverlust entsteht.", dark);
                help_section(ui, "Lizenz (AGPL-3.0)",
                    "Das Programm steht unter der GNU Affero General Public License v3.0. Nutzung, \
                     Anpassung und Weitergabe sind erlaubt; wer es weitergibt oder als Netz-Dienst \
                     anbietet, muss den Quellcode unter derselben Lizenz offenlegen. Ein geschlossenes \
                     (kommerzielles) Angebot ist damit nicht möglich. Der vollständige Lizenztext liegt \
                     als Datei LICENSE im Projektordner. Eingebundene Bibliotheken (z. B. SQLite, zstd, \
                     Schriften, Unicode-Daten) stehen unter eigenen, mit der AGPL vereinbaren Lizenzen \
                     (MIT, Apache-2.0, BSD, Zlib u. a.); deren Hinweise sind in der Datei \
                     THIRD-PARTY-LICENSES.txt aufgeführt.", dark);
                ui.add_space(2.0);
                ui.label(egui::RichText::new(
                    "Hinweis: Dieses Programm ist ein Rechen- und Dokumentationswerkzeug und ersetzt keine Rechtsberatung."
                ).color(theme::MUTED).italics());
            });

        ui.add_space(4.0);

        // ============================================================
        // 12. FAQ
        // ============================================================
        egui::CollapsingHeader::new(header("🆘", "Probleme & häufige Fragen"))
            .show(ui, |ui| {
                ui.add_space(4.0);
                let faq: [(&str, &str); 13] = [
                    ("Wartung umlagefähig, Ersatzteile nicht – wie buche ich das?",
                     "Nur den umlagefähigen Bruttobetrag als eigene Kostenart eintragen (z. B. 'Heizung – Wartung'): \
                      Wartung 180,00 € + Anfahrt 15,00 € = 195,00 € netto → 232,05 € brutto. Ersatzteile, Reparatur \
                      und eine Montage, die zum Einbau gehört, bleiben außerhalb der Abrechnung; die Rechnung \
                      hebst du als Beleg auf. Dann steht in Übersicht/Liquidität nur der umlagefähige Teil als \
                      Objektkosten."),
                    ("Ein Mieter erscheint mit 0,00 €",
                     "Für das Abrechnungsjahr ist keine Periode aktiv: Mietbeginn liegt danach oder Mietende davor. Datum korrigieren – \
                      im Tab 'Einheiten & Mieter' erscheint dazu auch eine Warnung."),
                    ("Eine Kostenart fehlt in der Abrechnung",
                     "Entweder ist der Jahresbetrag 0 oder es gibt keine Einheit mit aktivem Mieter in diesem Jahr. \
                      Betrageingabe und Mieterperioden prüfen."),
                    ("Kostenart mit Verbrauch ergibt 0,00 €",
                     "Es fehlen Zählerstände für dieses Jahr. Im Tab 'Verbrauch' eintragen oder 'Anfangsstände übernehmen' nutzen."),
                    ("Saldo/Nachzahlung sieht falsch aus",
                     "Die Vorauszahlung wird als Jahressumme erwartet (nicht pro Monat) und bei Teiljahren automatisch anteilig \
                      verrechnet. Auch die Summe der Einheitenflächen prüfen."),
                    ("Zwei Mieter in derselben Einheit im selben Jahr",
                     "Zwei Perioden mit exakt anschließenden Daten anlegen (alte Periode mit Mietende, neue mit Mietbeginn). \
                      Überschneidungen zeigen den orangefarbenen Hinweis."),
                    ("PDF zeigt alte Daten",
                     "Nach Änderungen erneut 'Berechnen' bzw. neu erzeugen. Stammdaten (Name, Briefkopf, Logo) wirken erst beim \
                      nächsten PDF-Lauf."),
                    ("Das Programm lässt sich nicht starten / Datenbank gesperrt",
                     "Es läuft evtl. noch eine zweite Instanz. Alle Fenster schließen und neu starten; hilft das nicht, mit \
                      'Backup wiederherstellen' eine Kopie einspielen."),
                    ("Zähler wurde im Laufe des Jahres gewechselt",
                     "Im Tab 'Verbrauch' in der Zeile der Einheit auf '+ Zählerwechsel' klicken und für den neuen Zähler \
                      Anfangs- und Endstand eintragen. Der Verbrauch beider Zähler wird automatisch summiert (Spalte \
                      'Verbrauch' der Hauptzeile). Ein manuelles Addieren ist nicht mehr nötig."),
                    ("Brauche ich einen Zähler für das ganze Gebäude?",
                     "Nein. Die Jahreskosten werden aus den Rechnungen als Betrag pro Kostenart eingetragen – ein Hauszähler \
                      ist dafür nicht erforderlich. Erfasst werden nur die Zähler der einzelnen Einheiten, deren Kostenart \
                      nach 'Verbrauch (Zählerstaende)' verteilt wird."),
                    ("Wo ist meine Datei nach dem Wechsel des Rechners?",
                     "Siehe Tab 'Einstellungen' – die nebenkosten.db ist die komplette Datenbank (ohne Logo-Datei)."),
                    ("Wie ändere ich den Unterstützungs-Link?",
                     "Der Link steht als Konstante PAYPAL_ME_URL oben in der Datei src/ui/help.rs und wird \
                      an mehreren Stellen angezeigt (Kasten oben in der Hilfe, Abschnitt 'Kaffeekasse', \
                      'Über das Programm' und im Über-Dialog)."),
                    ("Kann ich das Programm gewerblich einsetzen?",
                     "Ja. Die Lizenz (AGPL-3.0) erlaubt die Nutzung auch im gewerblichen Umfeld, ohne \
                      Registrierung. Wer das Programm weitergibt oder als Netz-Dienst anbietet, muss \
                      allerdings den Quellcode offenlegen. Eine Unterstützung ist freiwillig und \
                      ohne Gegenleistung."),
                ];
                for (q, a) in faq {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(format!("? {}", q)).strong().color(theme::PRIMARY));
                    ui.horizontal(|ui| {
                        ui.add_space(14.0);
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(a).color(text));
                        });
                    });
                }
            });

        ui.add_space(4.0);

        // ============================================================
        // 13. Kaffeekasse
        // ============================================================
        egui::CollapsingHeader::new(header("☕", "Kaffeekasse & Unterstützung"))
            .show(ui, |ui| {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(
                    "Dieses Programm ist ein Freizeitprojekt – kostenlos, werbefrei, ohne Konto. \
                     Wenn es dir Zeit oder Geld gespart hat, gibt es drei Arten zu helfen:"
                ).color(text).size(14.0));
                ui.add_space(2.0);
                for line in [
                    "eine ehrliche Erfahrung schreiben (z. B. in einer Facebook-Gruppe oder einem Forum) – \
                     das hilft anderen Vermietern bei der Entscheidung",
                    "ein kurzes Danke oder einen Verbesserungsvorschlag per Mail – daraus entstehen \
                     meist die besten Funktionen",
                    "einen kleinen, freiwilligen Beitrag für die Kaffeekasse",
                ] {
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new(format!("• {}", line)).color(text).size(14.0));
                    });
                }
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.add(theme::success_button("☕  Über PayPal unterstützen")).clicked() {
                        open_url_in_browser(PAYPAL_ME_URL);
                    }
                    ui.add_space(8.0);
                    if ui.add(theme::ghost_button("Erfahrung schreiben", dark)).clicked() {
                        open_url_in_browser(&super::about::feedback_mail());
                    }
                    ui.add_space(8.0);
                    if ui.add(theme::ghost_button("🔗 Link kopieren", dark)).clicked() {
                        ui.ctx().copy_text(PAYPAL_ME_URL.to_string());
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Link:").strong().color(text));
                    ui.add(egui::Label::new(
                        egui::RichText::new(PAYPAL_ME_URL).color(theme::PRIMARY).underline()
                    ).selectable(true));
                });
                ui.add_space(6.0);
                ui.label(theme::muted(
                    "Der Link öffnet sich im Standard-Browser. Der Betrag ist frei wählbar, es entstehen \
                     keine Verpflichtungen, und alle Funktionen bleiben kostenlos. Wer etwas beiträgt, \
                     bekommt bei Fragen und Wünschen erfahrungsgemäß schneller eine Antwort – versprechen \
                     kann ich das nicht, es bleibt ein Hobbyprojekt.",
                    dark,
                ));
            });

        ui.add_space(4.0);

        // ============================================================
        // 14. Über
        // ============================================================
        egui::CollapsingHeader::new(header("ℹ", "Über das Programm"))
            .show(ui, |ui| {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(format!("{} v{}", crate::APP_NAME, crate::APP_VERSION)).strong().size(14.0).color(text));
                ui.add_space(4.0);
                ui.label(egui::RichText::new("Plattformübergreifendes Desktop-Programm (Linux + Windows)").color(text));
                ui.label(egui::RichText::new("zur Erstellung von Nebenkostenabrechnungen nach deutschem Mietrecht.").color(text));
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Erstellt mit Rust, egui, SQLite und printpdf.").color(text));
                ui.add_space(6.0);
                ui.label(egui::RichText::new(format!("Lizenz: {}", super::about::LICENSE_SHORT)).color(text));
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Quellcode:").strong().color(text));
                    ui.add(egui::Label::new(
                        egui::RichText::new(crate::PROJECT_URL).color(theme::PRIMARY).underline()
                    ).selectable(true));
                    if ui.add(theme::ghost_button("Im Browser öffnen", dark)).clicked() {
                        open_url_in_browser(crate::PROJECT_URL);
                    }
                });
                ui.label(egui::RichText::new("Alle Daten bleiben auf deinem Rechner. Keine Cloud, keine Telemetrie, kein Tracking.").color(theme::SUCCESS).italics());
                ui.add_space(6.0);
                if ui.add(theme::ghost_button("Über-Dialog öffnen", dark)).clicked() {
                    self.show_about = true;
                }
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(6.0);
                ui.label(egui::RichText::new(
                    "Dieses Programm ist kostenlos. Wenn es Ihnen gefällt und nützlich ist, \
                     freue ich mich über einen kleinen Beitrag für die Kaffeekasse:"
                ).color(text));
                ui.horizontal(|ui| {
                    if ui.add(theme::success_button("☕  Kleiner Beitrag für die Kaffeekasse")).clicked() {
                        open_url_in_browser(PAYPAL_ME_URL);
                    }
                    ui.add(egui::Label::new(
                        egui::RichText::new(PAYPAL_ME_URL).color(theme::PRIMARY).underline()
                    ).selectable(true));
                });
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Idee: Klaus Eckstein").italics().color(theme::MUTED));
                ui.label(egui::RichText::new("mit kleiner Hilfe von DeepSeek").italics().color(theme::MUTED));
            });

        ui.add_space(20.0);
    }
}

fn header(icon: &str, title: &str) -> egui::RichText {
    egui::RichText::new(format!("{}  {}", icon, title))
        .size(15.0_f32)
        .strong()
        .color(theme::TEXT)
}

fn help_section(ui: &mut egui::Ui, title: &str, text: &str, dark_mode: bool) {
    ui.add_space(2.0);
    ui.label(egui::RichText::new(title).strong().color(theme::PRIMARY));
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.label(egui::RichText::new(text).color(tcol(dark_mode)));
        });
    });
    ui.add_space(4.0);
}

/// Hinweiskasten mit der Bitte um einen freiwilligen Beitrag.
fn donation_card(ui: &mut egui::Ui, dark: bool) {
    let fill = if dark {
        Color32::from_rgb(23, 46, 38)
    } else {
        Color32::from_rgb(236, 253, 245)
    };
    let border = if dark { theme::SUCCESS } else { Color32::from_rgb(22, 163, 74) };

    egui::Frame::none()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0_f32, border))
        .rounding(egui::Rounding::same(10.0_f32))
        .inner_margin(egui::Margin::same(16.0_f32))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("☕").size(20.0_f32));
                ui.label(egui::RichText::new("Kostenlos – und trotzdem mit viel Arbeit gemacht")
                    .size(15.0_f32).strong().color(tcol(dark)));
            });
            ui.add_space(6.0);
            ui.label(egui::RichText::new(
                "Dieses Programm ist ein Freizeitprojekt – kostenlos, werbefrei, ohne Konto. \
                 Wenn es dir Zeit oder Geld gespart hat, freue ich mich über:"
            ).color(tcol(dark)).size(14.0));
            ui.add_space(2.0);
            for line in [
                "eine ehrliche Erfahrung (z. B. in einer Facebook-Gruppe oder einem Forum)",
                "ein kurzes Danke oder einen Verbesserungsvorschlag per Mail",
                "einen kleinen Beitrag für die Kaffeekasse",
            ] {
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(format!("• {}", line)).color(tcol(dark)).size(14.0));
                });
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if ui.add(theme::success_button("☕  Über PayPal unterstützen")).clicked() {
                    open_url_in_browser(PAYPAL_ME_URL);
                }
                ui.add_space(8.0);
                if ui.add(theme::ghost_button("Erfahrung schreiben", dark)).clicked() {
                    open_url_in_browser(&super::about::feedback_mail());
                }
                ui.add_space(8.0);
                if ui.add(theme::ghost_button("🔗 Link kopieren", dark)).clicked() {
                    ui.ctx().copy_text(PAYPAL_ME_URL.to_string());
                }
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("PayPal:").strong().color(tcol(dark)));
                ui.add(egui::Label::new(
                    egui::RichText::new(PAYPAL_ME_URL).color(theme::PRIMARY).underline()
                ).selectable(true));
            });
            ui.add_space(4.0);
            ui.label(theme::muted(
                "Freiwillig, ohne Abo und ohne Registrierung – alle Funktionen bleiben kostenlos. \
                 Wer etwas beiträgt, bekommt bei Fragen und Wünschen erfahrungsgemäß schneller eine \
                 Antwort – ein Versprechen ist das nicht, es bleibt ein Hobbyprojekt.",
                dark,
            ));
        });
}
