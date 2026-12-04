use super::app::App;
use crate::ui::theme;
use eframe::egui::{self, Align2, Color32, Stroke};
use egui_plot::{Bar, BarChart, Plot, PlotPoint, Text};

/// Farben für die Kostenarten-Balken (gut lesbar auf hellem und dunklem Grund).
const SERIES_COLORS: [(u8, u8, u8); 10] = [
    (59, 130, 246),   // Blau
    (34, 197, 94),    // Grün
    (245, 158, 11),   // Bernstein
    (239, 68, 68),    // Rot
    (168, 85, 247),   // Violett
    (6, 182, 212),    // Türkis
    (236, 72, 153),   // Pink
    (132, 204, 22),   // Limette
    (251, 146, 60),   // Orange
    (99, 102, 241),   // Indigo
];

fn series_color(i: usize) -> Color32 {
    let (r, g, b) = SERIES_COLORS[i % SERIES_COLORS.len()];
    Color32::from_rgb(r, g, b)
}

/// Achsenbeschriftung in Euro, ohne Nachkommastellen: 2825.85 -> "2.826 €"
fn axis_euro(v: f64) -> String {
    let s = crate::models::euro((v.round() as i64) * 100);
    let s = s.trim_end_matches(" €").trim_end_matches(",00");
    format!("{s} €")
}

/// Zahl ohne überflüssige Nullen: "17,80" -> "17,8"
fn trim_num(s: String) -> String {
    let t = s.trim_end_matches('0').trim_end_matches(',');
    if t.is_empty() { "0".to_string() } else { t.to_string() }
}

/// Kurzes Label über einem Balken: große Beträge werden abgekürzt.
fn bar_label(v: f64) -> String {
    if v >= 1_000_000.0 {
        format!("{} Mio €", trim_num(crate::models::dec2(v / 1_000_000.0)))
    } else if v >= 10_000.0 {
        format!("{} Tsd €", trim_num(crate::models::dec2(v / 1_000.0)))
    } else {
        format!("{} €", crate::models::euro((v.round() as i64) * 100))
    }
}

/// Jahresachse: nur ganzzahlige Positionen beschriften (1 -> "2026"),
/// Zwischenmarken bleiben leer, damit keine krummen Zahlen wie "2024.7" entstehen.
fn year_tick(mark: &egui_plot::GridMark, years: &[i32]) -> String {
    let idx = mark.value.round();
    if (mark.value - idx).abs() < 0.01 {
        years.get(idx as usize).map(|y| y.to_string()).unwrap_or_default()
    } else {
        String::new()
    }
}

/// Ordnet eine x-Position im Balkendiagramm dem Jahr und der Kostenart zu.
/// Gruppenbreite `group_w`, innerhalb einer Gruppe ein Balken je Kostenart.
fn hover_pick(x: f64, n_years: usize, n_types: usize, group_w: f64) -> (usize, usize) {
    let n_types = n_types.max(1);
    let bar_w = group_w / n_types as f64;
    let year_idx = (x + group_w / 2.0)
        .floor()
        .clamp(0.0, (n_years.saturating_sub(1)) as f64) as usize;
    let offset = x - (year_idx as f64 - group_w / 2.0);
    let type_idx = ((offset / bar_w).floor() as i64).clamp(0, (n_types - 1) as i64) as usize;
    (year_idx, type_idx)
}

impl App {
    pub fn ui_reports(&mut self, ui: &mut egui::Ui) {
        let Some(pid) = self.selected_property else {
            ui.label(egui::RichText::new("Bitte oben ein Objekt auswählen.").color(theme::TEXT));
            return;
        };
        theme::section_title(ui, "📈", "Jahresvergleich", self.dark_mode);
        ui.add_space(8.0);

        let years = self.db.years_with_costs(pid);
        if years.is_empty() {
            ui.label(egui::RichText::new("Noch keine Kostendaten erfasst.").color(theme::TEXT));
            return;
        }

        // Gesamtkosten je Jahr (EUR)
        let totals: Vec<f64> = years
            .iter()
            .map(|y| self.db.total_costs(pid, *y) as f64 / 100.0)
            .collect();

        // Kostenarten mit Werten (Name, Beträge je Jahr)
        let mut rows: Vec<(String, Vec<f64>)> = Vec::new();
        for ct in self.db.list_cost_types().unwrap_or_default() {
            let vals: Vec<f64> = years
                .iter()
                .map(|y| self.db.cost_entry(pid, ct.id, *y) as f64 / 100.0)
                .collect();
            if vals.iter().any(|v| *v > 0.0) {
                rows.push((ct.name.clone(), vals));
            }
        }
        // Größte Kostenart zuerst
        rows.sort_by(|a, b| {
            let sa: f64 = a.1.iter().sum();
            let sb: f64 = b.1.iter().sum();
            sb.partial_cmp(&sa).unwrap_or(std::cmp::Ordering::Equal)
        });

        if years.len() < 2 {
            ui.label(
                egui::RichText::new(
                    "Hinweis: Für einen echten Vergleich braucht es mindestens zwei Jahre mit Kostendaten.",
                )
                .color(theme::MUTED),
            );
            ui.add_space(8.0);
        }

        // ---------- Karte 1: Gesamtkosten je Jahr ----------
        theme::card_frame(self.dark_mode).show(ui, |ui| {
            ui.set_min_width(ui.available_width() - 2.0);
            // Diagramm und Jahrestabelle nebeneinander: spart Höhe auf kleinen Bildschirmen
            let card_w = ui.available_width();
            let table_w = 350.0_f32.min(card_w * 0.45);
            let chart_w = (card_w - table_w - 50.0).max(280.0);
            ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
            ui.label(egui::RichText::new("Gesamtkosten pro Jahr").strong().color(theme::TEXT));
            ui.add_space(6.0);

            let max_total = totals.iter().cloned().fold(0.0_f64, f64::max);
            // Bei wenigen Jahren schmalere Balken, sonst wirken sie wie ein Block.
            let bar_width = if years.len() <= 5 { 0.42 } else if years.len() <= 10 { 0.6 } else { 0.75 };
            let bars: Vec<Bar> = totals
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let year = years.get(i).copied().unwrap_or_default();
                    Bar::new(i as f64, *v)
                        .width(bar_width)
                        .fill(theme::PRIMARY)
                        .stroke(Stroke::new(1.0_f32, theme::PRIMARY_DARK))
                        .name(year.to_string())
                })
                .collect();

            let y_tick_years = years.clone();
            let hover_years = years.clone();
            let y_max = if max_total > 0.0 { max_total * 1.18 } else { 1.0 };
            Plot::new("year_totals")
                .width(chart_w)
                .height(170.0)
                .show_grid([false, true])
                .allow_zoom(false)
                .allow_scroll(false)
                .allow_drag(false)
                .include_y(0.0)
                .include_y(y_max)
                .include_x(-0.6)
                .include_x(years.len() as f64 - 0.4)
                .y_axis_formatter(|m, _| axis_euro(m.value))
                .x_axis_formatter(move |m, _| year_tick(&m, &y_tick_years))
                .label_formatter(move |_name, p| {
                    let idx = p.x.round().clamp(0.0, (hover_years.len().saturating_sub(1)) as f64);
                    let year = hover_years.get(idx as usize).copied().unwrap_or_default();
                    format!("{year}: {}", crate::models::euro_f(p.y))
                })
                .show(ui, |plot_ui| {
                    plot_ui.bar_chart(BarChart::new(bars).element_formatter(Box::new(
                        |bar: &Bar, _: &BarChart| format!("{}: {}", bar.name, crate::models::euro_f(bar.value)),
                    )));
                    if totals.len() <= 15 {
                        for (i, v) in totals.iter().enumerate() {
                            if *v > 0.0 {
                                plot_ui.text(
                                    Text::new(PlotPoint::new(i as f64, *v), bar_label(*v))
                                        .color(theme::TEXT)
                                        .anchor(Align2::CENTER_BOTTOM),
                                );
                            }
                        }
                    }
                });

            });
            ui.add_space(16.0);
            // Trennlinie mit fester Hoehe (ui.separator() wuerde die Zeile auf volle Hoehe ziehen)
            {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(1.0, 150.0),
                    egui::Sense::hover(),
                );
                ui.painter().vline(
                    rect.center().x,
                    rect.y_range(),
                    Stroke::new(1.0_f32, if self.dark_mode { theme::BORDER } else { theme::L_BORDER }),
                );
            }
            ui.add_space(16.0);
            ui.vertical(|ui| {
            ui.set_min_width(table_w);
            ui.label(egui::RichText::new("Jahresübersicht").strong().color(theme::TEXT));
            ui.add_space(6.0);
            egui::ScrollArea::horizontal()
                .id_salt("year_total_table")
                .auto_shrink([false, true])
                .max_height(160.0)
                .show(ui, |ui| {
                egui::Grid::new("year_table")
                    .striped(true)
                    .num_columns(3)
                    .spacing([28.0, 6.0])
                    .show(ui, |ui| {
                        for h in ["Jahr", "Gesamtkosten", "Veränderung"] {
                            ui.label(egui::RichText::new(h).strong().color(theme::TEXT));
                        }
                        ui.end_row();
                        let mut prev: Option<f64> = None;
                        for (y, v) in years.iter().zip(totals.iter()) {
                            ui.label(egui::RichText::new(y.to_string()).color(theme::TEXT));
                            ui.label(egui::RichText::new(crate::models::euro_f(*v)).color(theme::TEXT));
                            match prev {
                                Some(p) if p > 0.0 => {
                                    let d = (v - p) / p * 100.0;
                                    let col = if d > 0.0 { theme::DANGER } else { theme::SUCCESS };
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{}{} %",
                                            if d > 0.0 { "+" } else { "" },
                                            crate::models::dec2(d)
                                        ))
                                        .color(col),
                                    );
                                }
                                _ => {
                                    ui.label(egui::RichText::new("–").color(theme::MUTED));
                                }
                            }
                            ui.end_row();
                            prev = Some(*v);
                        }
                    });
            });
            });
            });
        });

        // ---------- Karte 2: Kostenarten im Jahresvergleich ----------
        if !rows.is_empty() {
            ui.add_space(12.0);
            theme::card_frame(self.dark_mode).show(ui, |ui| {
                ui.set_min_width(ui.available_width() - 2.0);
                ui.label(
                    egui::RichText::new("Kosten pro Kostenart und Jahr").strong().color(theme::TEXT),
                );
                ui.label(
                    egui::RichText::new("Ein Balken je Kostenart, gruppiert nach Jahr.")
                        .color(theme::MUTED)
                        .size(12.0),
                );
                ui.add_space(6.0);

                // Eigene Legende: die Legende von egui_plot wird am rechten Rand abgeschnitten.
                ui.horizontal_wrapped(|ui| {
                    for (ti, (name, _)) in rows.iter().enumerate() {
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(9.0, 9.0), egui::Sense::hover());
                        ui.painter().circle_filled(rect.center(), 4.5, series_color(ti));
                        ui.label(egui::RichText::new(name).color(theme::TEXT).size(12.0));
                        ui.add_space(10.0);
                    }
                });
                ui.add_space(6.0);

                // Gruppierte Balken: eine Gruppe pro Jahr, ein Balken pro Kostenart
                let group_w = 0.82_f64;
                let bar_w = group_w / rows.len() as f64;
                let mut bars: Vec<Bar> = Vec::new();
                for (yi, _year) in years.iter().enumerate() {
                    for (ti, (name, vals)) in rows.iter().enumerate() {
                        let v = vals[yi];
                        if v <= 0.0 {
                            continue;
                        }
                        let x = yi as f64 - group_w / 2.0 + bar_w * (ti as f64 + 0.5);
                        let year = years.get(yi).copied().unwrap_or_default();
                        bars.push(
                            Bar::new(x, v)
                                .width(bar_w * 0.92)
                                .fill(series_color(ti))
                                .stroke(Stroke::new(1.0_f32, series_color(ti)))
                                .name(format!("{name} {year}")),
                        );
                    }
                }

                let max_v = rows
                    .iter()
                    .flat_map(|(_, v)| v.iter().cloned())
                    .fold(0.0_f64, f64::max);
                let y_tick_years = years.clone();
                let hover_years = years.clone();
                let hover_types: Vec<String> = rows.iter().map(|(n, _)| n.clone()).collect();
                let hover_group_w = group_w;
                Plot::new("year_by_type")
                    .height(175.0)
                    .show_grid([false, true])
                    .allow_zoom(false)
                    .allow_scroll(false)
                    .allow_drag(false)
                    .include_y(0.0)
                    .include_y(if max_v > 0.0 { max_v * 1.10 } else { 1.0 })
                    .include_x(-0.6)
                    .include_x(years.len() as f64 - 0.4)
                    .y_axis_formatter(|m, _| axis_euro(m.value))
                    .x_axis_formatter(move |m, _| year_tick(&m, &y_tick_years))
                    .label_formatter(move |_name, p| {
                        let (year_idx, type_idx) = hover_pick(
                            p.x,
                            hover_years.len(),
                            hover_types.len(),
                            hover_group_w,
                        );
                        let year = hover_years.get(year_idx).copied().unwrap_or_default();
                        let type_name = hover_types.get(type_idx).map(|s| s.as_str()).unwrap_or("");
                        if type_name.is_empty() {
                            format!("{year}: {}", crate::models::euro_f(p.y))
                        } else {
                            format!("{type_name} {year}: {}", crate::models::euro_f(p.y))
                        }
                    })
                    .show(ui, |plot_ui| {
                        plot_ui.bar_chart(BarChart::new(bars).element_formatter(Box::new(
                            |bar: &Bar, _: &BarChart| format!("{}: {}", bar.name, crate::models::euro_f(bar.value)),
                        )));
                    });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Kostenarten im Detail").strong().color(theme::TEXT));
                ui.add_space(4.0);
                egui::ScrollArea::horizontal()
                    .id_salt("type_table")
                    .auto_shrink([false, true])
                    .max_height(320.0)
                    .show(ui, |ui| {
                    egui::Grid::new("type_year_table")
                        .striped(true)
                        .num_columns(years.len() + 2)
                        .spacing([24.0, 6.0])
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("Kostenart").strong().color(theme::TEXT));
                            for y in &years {
                                ui.label(egui::RichText::new(y.to_string()).strong().color(theme::TEXT));
                            }
                            ui.label(egui::RichText::new("Ø pro Jahr").strong().color(theme::TEXT));
                            ui.end_row();

                            for (ti, (name, vals)) in rows.iter().enumerate() {
                                // Farbiger Punkt vor dem Namen macht die Zuordnung zum Balken leicht
                                ui.horizontal(|ui| {
                                    let (rect, _) = ui.allocate_exact_size(
                                        egui::vec2(10.0, 10.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().circle_filled(rect.center(), 4.0, series_color(ti));
                                    ui.label(egui::RichText::new(name).color(theme::TEXT));
                                });
                                let col_max = vals.iter().cloned().fold(0.0_f64, f64::max);
                                for v in vals {
                                    let col = if *v <= 0.0 {
                                        theme::MUTED
                                    } else if *v >= col_max {
                                        theme::TEXT
                                    } else {
                                        theme::MUTED
                                    };
                                    let txt = if *v <= 0.0 {
                                        "–".to_string()
                                    } else {
                                        crate::models::euro_f(*v)
                                    };
                                    ui.label(egui::RichText::new(txt).color(col));
                                }
                                let avg = vals.iter().sum::<f64>() / vals.len().max(1) as f64;
                                ui.label(egui::RichText::new(crate::models::euro_f(avg)).color(theme::MUTED));
                                ui.end_row();
                            }
                        });
                });
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::hover_pick;

    #[test]
    fn hover_trifft_jahr_und_kostenart() {
        // 3 Jahre, 9 Kostenarten, Gruppenbreite 0.82
        let (gw, n_t) = (0.82, 9);
        // erster Balken der ersten Gruppe
        assert_eq!(hover_pick(-0.41 + 0.01, 3, n_t, gw), (0, 0));
        // Mitte der ersten Gruppe -> mittlere Kostenart
        assert_eq!(hover_pick(0.0, 3, n_t, gw), (0, 4));
        // letzter Balken des zweiten Jahres
        assert_eq!(hover_pick(1.0 + 0.41 - 0.01, 3, n_t, gw), (1, 8));
        // Mitte des dritten Jahres
        assert_eq!(hover_pick(2.0, 3, n_t, gw), (2, 4));
        // außerhalb der Gruppen wird auf das äußerste Jahr begrenzt
        assert_eq!(hover_pick(99.0, 3, n_t, gw).0, 2);
        assert_eq!(hover_pick(-99.0, 3, n_t, gw).0, 0);
        // ein einziges Jahr mit nur einer Kostenart
        assert_eq!(hover_pick(0.3, 1, 1, gw), (0, 0));
    }
}
