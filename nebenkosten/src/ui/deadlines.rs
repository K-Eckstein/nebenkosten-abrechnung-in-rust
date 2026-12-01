use super::app::{App, Tab};
use crate::deadlines::Severity;
use crate::ui::theme;
use eframe::egui;

impl App {
    pub fn ui_deadlines(&mut self, ui: &mut egui::Ui) {
        self.refresh_deadlines();
        let open: Vec<_> = self.deadlines.iter().filter(|d| !d.is_closed()).cloned().collect();
        let closed: Vec<_> = self.deadlines.iter().filter(|d| d.is_closed()).cloned().collect();
        let overdue = open.iter().filter(|d| d.days_left < 0).count();
        let soon = open.iter().filter(|d| d.days_left >= 0 && d.days_left <= 60).count();

        theme::section_title(ui, "⏰", "Fristen & Abrechnungstermine", self.dark_mode);
        ui.label(theme::muted(
            "Abrechnungsfrist nach § 556 Abs. 3 BGB: Die Abrechnung muss dem Mieter spätestens \
             12 Monate nach Ende des Abrechnungszeitraums zugehen – bei Abrechnung nach Kalenderjahr \
             also bis zum 31.12. des Folgejahres. Danach sind Nachforderungen ausgeschlossen. \
             Das Programm erinnert daran; es ersetzt keine Rechtsberatung.",
            self.dark_mode,
        ));
        ui.add_space(8.0);

        // ---------- Kopfzahlen ----------
        theme::card_frame(self.dark_mode).show(ui, |ui| {
            ui.set_min_width(ui.available_width() - 2.0_f32);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("{} offene Frist(en)", open.len()))
                        .strong()
                        .color(theme::TEXT),
                );
                if overdue > 0 {
                    ui.label(
                        egui::RichText::new(format!("· {} überfällig", overdue))
                            .color(theme::DANGER)
                            .strong(),
                    );
                }
                if soon > 0 {
                    ui.label(
                        egui::RichText::new(format!("· {} in den nächsten 60 Tagen", soon))
                            .color(theme::WARNING),
                    );
                }
                if !closed.is_empty() {
                    ui.label(theme::muted(
                        format!("· {} abgeschlossen", closed.len()),
                        self.dark_mode,
                    ));
                }
            });
        });
        ui.add_space(8.0);

        // ---------- Offene Fristen ----------
        let mut open_action: Option<(i64, i32)> = None;
        let mut close_action: Option<(i64, i32)> = None;

        theme::card_frame(self.dark_mode).show(ui, |ui| {
            ui.set_min_width(ui.available_width() - 2.0_f32);
            theme::section_title(ui, "📄", "Offene Abrechnungen", self.dark_mode);
            if open.is_empty() {
                ui.label(theme::muted(
                    "Keine offenen Fristen – für alle Jahre mit Daten ist die Abrechnung \
                     als abgeschlossen vermerkt (oder es liegen noch keine Beträge vor).",
                    self.dark_mode,
                ));
                return;
            }
            ui.label(theme::muted(
                "Fristen entstehen automatisch, sobald für ein Objekt Kosten, Vorauszahlungen \
                 oder Zählerstände erfasst sind.",
                self.dark_mode,
            ));
            ui.add_space(4.0);

            egui::Grid::new("fristen_offen")
                .num_columns(5)
                .striped(true)
                .spacing([16.0, 6.0])
                .show(ui, |ui| {
                    ui.strong("Objekt");
                    ui.strong("Jahr");
                    ui.strong("Frist");
                    ui.strong("Status");
                    ui.strong("");
                    ui.end_row();

                    for d in &open {
                        ui.label(egui::RichText::new(&d.property_name).color(theme::TEXT));
                        ui.label(format!("{}", d.year));
                        ui.label(d.due_german());
                        let (text, col) = match d.severity() {
                            Severity::Overdue => (d.days_text(), theme::DANGER),
                            Severity::Soon => (d.days_text(), theme::WARNING),
                            _ => (d.days_text(), theme::MUTED),
                        };
                        ui.label(egui::RichText::new(text).color(col).strong());

                        ui.horizontal(|ui| {
                            if ui
                                .small_button("Abrechnung")
                                .on_hover_text("Zum Abrechnung-Tab dieses Jahres wechseln")
                                .clicked()
                            {
                                open_action = Some((d.property_id, d.year));
                            }
                            if ui
                                .small_button("Abschließen")
                                .on_hover_text("Vermerkt: Abrechnung ist erstellt und versendet")
                                .clicked()
                            {
                                close_action = Some((d.property_id, d.year));
                            }
                        });
                        ui.end_row();
                    }
                });
        });

        if let Some((pid, year)) = open_action {
            self.selected_property = Some(pid);
            self.year = year;
            self.tab = Tab::Billing;
            self.reload_units();
            self.save_session();
        }

        if let Some((pid, year)) = close_action {
            match self.db.set_year_closed(pid, year, "") {
                Ok(_) => {
                    self.refresh_deadlines();
                    self.set_status(format!("Abrechnung {} als abgeschlossen vermerkt.", year));
                }
                Err(e) => self.set_error(format!("Speichern fehlgeschlagen: {}", e)),
            }
        }

        ui.add_space(8.0);

        // ---------- Abgeschlossene ----------
        if !closed.is_empty() {
            let mut reopen_action: Option<(i64, i32)> = None;
            theme::card_frame(self.dark_mode).show(ui, |ui| {
                ui.set_min_width(ui.available_width() - 2.0_f32);
                egui::CollapsingHeader::new(
                    egui::RichText::new(format!("✅  Abgeschlossen ({})", closed.len()))
                        .color(theme::TEXT)
                        .strong(),
                )
                .show(ui, |ui| {
                    egui::Grid::new("fristen_zu")
                        .num_columns(4)
                        .striped(true)
                        .spacing([16.0, 6.0])
                        .show(ui, |ui| {
                            ui.strong("Objekt");
                            ui.strong("Jahr");
                            ui.strong("Abgeschlossen am");
                            ui.strong("");
                            ui.end_row();
                            for d in &closed {
                                ui.label(egui::RichText::new(&d.property_name).color(theme::TEXT));
                                ui.label(format!("{}", d.year));
                                ui.label(
                                    d.closed_at.clone().unwrap_or_default(),
                                );
                                if ui
                                    .small_button("wieder öffnen")
                                    .on_hover_text("Vermerk entfernen – die Frist erscheint wieder")
                                    .clicked()
                                {
                                    reopen_action = Some((d.property_id, d.year));
                                }
                                ui.end_row();
                            }
                        });
                });
            });

            if let Some((pid, year)) = reopen_action {
                match self.db.reopen_year(pid, year) {
                    Ok(_) => {
                        self.refresh_deadlines();
                        self.set_status(format!("Abrechnung {} wieder als offen markiert.", year));
                    }
                    Err(e) => self.set_error(format!("Speichern fehlgeschlagen: {}", e)),
                }
            }
            ui.add_space(8.0);
        }

        // ---------- Hinweis ----------
        theme::card_frame(self.dark_mode).show(ui, |ui| {
            ui.set_min_width(ui.available_width() - 2.0_f32);
            theme::section_title(ui, "💡", "Gut zu wissen", self.dark_mode);
            ui.label(theme::muted(
                "• Die Frist gilt für den Zugang beim Mieter, nicht für das Datum des Schreibens. \
                 Zustellnachweis aufbewahren (Einwurf-Einschreiben, Bote, Empfangsbestätigung).",
                self.dark_mode,
            ));
            ui.label(theme::muted(
                "• Das Programm rechnet mit Abrechnungszeitraum = Kalenderjahr (01.01.–31.12.).",
                self.dark_mode,
            ));
            ui.label(theme::muted(
                "• „Abschließen“ setzt nur einen Vermerk mit Datum – du kannst ihn jederzeit \
                 wieder öffnen.",
                self.dark_mode,
            ));
        });
    }
}
