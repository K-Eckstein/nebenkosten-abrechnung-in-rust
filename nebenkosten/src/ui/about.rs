use super::app::App;
use super::help::{open_url_in_browser, PAYPAL_ME_URL};
use crate::ui::theme;
use eframe::egui;
use egui::Color32;

/// Anzeigename der Lizenz (Kurzform fuer UI-Texte).
pub const LICENSE_SHORT: &str = "AGPL-3.0 (GNU Affero General Public License v3)";

/// Baut einen mailto-Link fuer Rueckmeldungen (Betreff bereits gefuellt).
pub fn feedback_mail() -> String {
    format!(
        "mailto:{}?subject=Erfahrung%20mit%20{}",
        crate::AUTHOR_MAIL,
        crate::APP_NAME
    )
}

impl App {
    /// Fenster „Über das Programm": Name, Version, Autor, Lizenz, Quellcode
    /// und die Bitte um Unterstützung. Erreichbar über die Versionszeile in
    /// der Seitenleiste, die Einstellungen und die Hilfe.
    pub fn ui_about_window(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }
        let dark = self.dark_mode;
        let mut open = true;
        let mut close = false;

        egui::Window::new("Über das Programm")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_min_width(470.0_f32);
                ui.add_space(4.0_f32);

                ui.label(
                    egui::RichText::new(format!("{}  v{}", crate::APP_NAME, crate::APP_VERSION))
                        .size(20.0_f32)
                        .strong()
                        .color(theme::TEXT),
                );
                ui.label(
                    egui::RichText::new("Nebenkostenabrechnung für private Vermieter – kostenlos, werbefrei, ohne Konto.")
                        .color(theme::TEXT),
                );
                ui.label(theme::muted(
                    "Alle Daten bleiben auf dem eigenen Rechner. Keine Cloud, keine Telemetrie.",
                    dark,
                ));
                ui.add_space(10.0_f32);
                ui.separator();
                ui.add_space(8.0_f32);

                ui.label(egui::RichText::new("Lizenz").strong().color(theme::TEXT));
                ui.label(egui::RichText::new(LICENSE_SHORT).color(theme::TEXT));
                ui.label(theme::muted(
                    "Nutzung, Anpassung und Weitergabe sind frei – wer das Programm (oder eine \
                     abgewandelte Fassung) weitergibt oder als Netz-Dienst anbietet, muss den \
                     Quellcode offenlegen. Ein geschlossenes Abo-Produkt ist damit nicht möglich.",
                    dark,
                ));
                ui.add_space(8.0_f32);

                ui.label(egui::RichText::new("Quellcode").strong().color(theme::TEXT));
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(crate::PROJECT_URL)
                            .color(theme::PRIMARY)
                            .underline(),
                    );
                    if ui
                        .add(theme::ghost_button("Im Browser öffnen", dark))
                        .clicked()
                    {
                        open_url_in_browser(crate::PROJECT_URL);
                    }
                });
                ui.add_space(8.0_f32);

                ui.label(egui::RichText::new("Autor").strong().color(theme::TEXT));
                ui.label(egui::RichText::new("Klaus Eckstein").color(theme::TEXT));
                ui.label(theme::muted(crate::AUTHOR_MAIL, dark));
                ui.add_space(10.0_f32);
                ui.separator();
                ui.add_space(8.0_f32);

                ui.label(
                    egui::RichText::new("Hat dir das Programm geholfen?")
                        .strong()
                        .color(theme::TEXT),
                );
                ui.label(theme::muted(
                    "Dieses Programm ist ein Freizeitprojekt. Über eine ehrliche Erfahrung, \
                     ein kurzes Danke per Mail oder einen kleinen Beitrag für die Kaffeekasse \
                     freue ich mich – verpflichtend ist nichts, alle Funktionen bleiben kostenlos.",
                    dark,
                ));
                ui.add_space(6.0_f32);
                ui.horizontal_wrapped(|ui| {
                    if ui.add(theme::success_button("Kaffeekasse")).clicked() {
                        open_url_in_browser(PAYPAL_ME_URL);
                    }
                    if ui
                        .add(theme::ghost_button("Erfahrung schreiben", dark))
                        .clicked()
                    {
                        open_url_in_browser(&feedback_mail());
                    }
                });
                ui.add_space(10.0_f32);
                ui.horizontal(|ui| {
                    if ui.add(theme::ghost_button("Schließen", dark)).clicked() {
                        close = true;
                    }
                });
            });

        if close || !open {
            self.show_about = false;
        }
    }

    /// Dezenter Hinweis nach einer erfolgreichen Abrechnung. Erscheint nur,
    /// wenn `maybe_show_support_hint` ihn freigegeben hat (einmal je
    /// Objekt+Jahr, höchstens einmal pro Tag, abschaltbar) und blockiert
    /// nichts – kein Fenster, keine Verzögerung.
    pub fn ui_support_card(&mut self, ui: &mut egui::Ui) {
        if !self.show_support_card {
            return;
        }
        let dark = self.dark_mode;
        let fill = if dark {
            Color32::from_rgb(23, 46, 38)
        } else {
            Color32::from_rgb(236, 253, 245)
        };
        let border = if dark {
            theme::SUCCESS
        } else {
            Color32::from_rgb(22, 163, 74)
        };

        let mut dismiss = false;
        let mut never = false;

        egui::Frame::none()
            .fill(fill)
            .stroke(egui::Stroke::new(1.0_f32, border))
            .rounding(egui::Rounding::same(10.0_f32))
            .inner_margin(egui::Margin::same(14.0_f32))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Hat dir diese Abrechnung geholfen?")
                            .size(15.0_f32)
                            .strong()
                            .color(theme::TEXT),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let x = ui
                            .add(egui::Button::new(
                                egui::RichText::new("×").size(18.0_f32).color(theme::MUTED))
                                .frame(false))
                            .on_hover_text(
                                "Schließen – bei der nächsten Abrechnung (anderes Objekt oder Jahr) \
                                 erscheint der Hinweis wieder");
                        if x.clicked() {
                            dismiss = true;
                        }
                    });
                });
                ui.add_space(2.0_f32);
                ui.label(
                    egui::RichText::new(
                        "Dieses Programm ist ein Freizeitprojekt – kostenlos, werbefrei, ohne Konto. \
                         Wenn es dir Zeit oder Geld gespart hat, freue ich mich über eine ehrliche \
                         Erfahrung, ein kurzes Danke oder einen kleinen Beitrag für die Kaffeekasse.",
                    )
                    .color(theme::TEXT),
                );
                ui.add_space(8.0_f32);
                ui.horizontal_wrapped(|ui| {
                    if ui.add(theme::success_button("Kaffeekasse")).clicked() {
                        open_url_in_browser(PAYPAL_ME_URL);
                    }
                    if ui
                        .add(theme::ghost_button("Danke oder Erfahrung schreiben", dark))
                        .on_hover_text("Öffnet das E-Mail-Programm mit einem vorbereiteten Betreff – Absenden entscheidest du")
                        .clicked()
                    {
                        open_url_in_browser(&feedback_mail());
                    }
                });
                ui.add_space(6.0_f32);
                let never_link = ui
                    .add(egui::Label::new(
                        egui::RichText::new("Nie wieder anzeigen")
                            .size(11.0_f32)
                            .color(theme::MUTED)
                            .underline())
                        .sense(egui::Sense::click()))
                    .on_hover_text(
                        "Dauerhaft abschalten – wieder einschaltbar in den Einstellungen unter 'Über'");
                if never_link.clicked() {
                    never = true;
                }
            });

        if dismiss {
            self.dismiss_support_hint();
        }
        if never {
            self.disable_support_hint();
        }
    }
}
