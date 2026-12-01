use super::app::{App, Tab};
use crate::models::{german_to_iso, iso_to_german, DeleteRequest, Receipt};
use crate::ui::theme;
use eframe::egui;
use std::path::PathBuf;

/// Zwischenstand beim Import (Dialog "Beleg übernehmen").
#[derive(Clone)]
pub struct ReceiptDraft {
    pub files: Vec<PathBuf>,
    pub cost_type_id: Option<i64>,
    pub date_display: String,
    pub amount_display: String,
    pub skipped: usize,
    pub error: Option<String>,
}

impl ReceiptDraft {
    pub fn new(files: Vec<PathBuf>, skipped: usize) -> Self {
        Self {
            files,
            cost_type_id: None,
            date_display: chrono::Local::now().format("%d.%m.%Y").to_string(),
            amount_display: String::new(),
            skipped,
            error: None,
        }
    }
}

/// "132,30" -> 13230 Cent. Leer = 0, ungültig = None.
fn parse_amount_cents(text: &str) -> Option<i64> {
    let mut t = text.trim().replace('€', "").replace(' ', "");
    if t.is_empty() {
        return Some(0);
    }
    if t.contains(',') {
        t = t.replace('.', "");
        t = t.replace(',', ".");
    }
    t.parse::<f64>().ok().map(|v| (v * 100.0).round() as i64)
}

/// 103900 -> "1.039,00 €"
fn fmt_eur(cents: i64) -> String {
    let neg = cents < 0;
    let cents = cents.abs();
    let euro = cents / 100;
    let rest = cents % 100;
    let mut out = String::new();
    let digits = euro.to_string();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    format!("{}{},{:02} €", if neg { "-" } else { "" }, out, rest)
}

impl App {
    /// Öffnet den Import-Dialog für die übergebenen Dateien (Drag & Drop,
    /// "+ Rechnung hinzufügen" oder "Belegordner einlesen").
    pub fn open_receipt_import(&mut self, files: Vec<PathBuf>) {
        if self.selected_property.is_none() {
            self.set_error("Bitte zuerst oben ein Objekt auswählen – dann Belege übernehmen.");
            return;
        }
        let mut ok = Vec::new();
        let mut skipped = 0usize;
        for f in files {
            if f.is_file() && crate::receipts::is_supported(&f) {
                ok.push(f);
            } else {
                skipped += 1;
            }
        }
        if ok.is_empty() {
            self.set_warning("Keine unterstützten Dateien gefunden (PDF, JPG, PNG, TIFF, WebP).");
            return;
        }
        self.receipt_draft = Some(ReceiptDraft::new(ok, skipped));
        self.tab = Tab::Receipts;
        self.reload_cost_types();
        self.save_session();
    }

    /// Dialog: Kostenart, Datum und Betrag für die ausgewählten Dateien.
    pub fn render_receipt_import(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.receipt_draft.clone() else { return; };
        let cost_types = self.cost_types.clone();
        let year = self.year;
        let mut apply = false;
        let mut cancel = false;

        let (dlg_fill, dlg_stroke) = if self.dark_mode {
            (theme::SURFACE, theme::BORDER)
        } else {
            (theme::L_SURFACE, theme::L_BORDER)
        };
        egui::Window::new("📄  Beleg übernehmen")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .frame(
                egui::Frame::none()
                    .fill(dlg_fill)
                    .stroke(egui::Stroke::new(1.0_f32, dlg_stroke))
                    .rounding(egui::Rounding::same(10.0_f32))
                    .inner_margin(egui::Margin::same(16.0_f32))
                    .shadow(egui::epaint::Shadow {
                        offset: egui::vec2(0.0, 6.0),
                        blur: 18.0,
                        spread: 0.0,
                        color: egui::Color32::from_black_alpha(140),
                    }),
            )
            .show(ctx, |ui| {
                ui.set_min_width(600.0_f32);
                ui.add_space(4.0_f32);
                ui.label(
                    egui::RichText::new(format!("{} Datei(en) ausgewählt", draft.files.len()))
                        .strong(),
                );
                for f in draft.files.iter().take(4) {
                    let name = f.file_name().and_then(|n| n.to_str()).unwrap_or("Datei");
                    ui.label(theme::muted(format!("• {}", name), self.dark_mode));
                }
                if draft.files.len() > 4 {
                    ui.label(theme::muted(
                        format!("… und {} weitere", draft.files.len() - 4),
                        self.dark_mode,
                    ));
                }
                if draft.skipped > 0 {
                    ui.label(theme::muted(
                        format!("{} Datei(en) übersprungen (kein PDF/Bild).", draft.skipped),
                        self.dark_mode,
                    ));
                }
                ui.separator();

                ui.horizontal(|ui| {
                    ui.label("Kostenart:");
                    let sel = draft
                        .cost_type_id
                        .and_then(|id| cost_types.iter().find(|c| c.id == id).map(|c| c.name.clone()))
                        .unwrap_or_else(|| "— ohne Zuordnung —".to_string());
                    egui::ComboBox::from_id_salt("receipt_import_ct")
                        .width(300.0_f32)
                        .selected_text(sel)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut draft.cost_type_id, None, "— ohne Zuordnung —");
                            for ct in &cost_types {
                                ui.selectable_value(&mut draft.cost_type_id, Some(ct.id), &ct.name);
                            }
                        });
                });

                ui.horizontal(|ui| {
                    ui.label("Datum:");
                    ui.add(
                        egui::TextEdit::singleline(&mut draft.date_display)
                            .desired_width(110.0_f32)
                            .hint_text("TT.MM.JJJJ"),
                    );
                    ui.add_space(14.0_f32);
                    ui.label("Betrag (EUR):");
                    ui.add(
                        egui::TextEdit::singleline(&mut draft.amount_display)
                            .desired_width(100.0_f32)
                            .hint_text("z. B. 132,30"),
                    );
                });
                if draft.files.len() > 1 {
                    ui.label(theme::muted(
                        "Bei mehreren Dateien bleibt der Betrag leer (pro Zeile eintragen).",
                        self.dark_mode,
                    ));
                }
                if let Ok(iso) = german_to_iso(&draft.date_display) {
                    if let Some(y) = iso.get(0..4).and_then(|s| s.parse::<i32>().ok()) {
                        if y != year {
                            ui.label(theme::muted(
                                format!("Wird im Jahr {} abgelegt – das Datum zählt.", y),
                                self.dark_mode,
                            ));
                        }
                    }
                }

                if let Some(err) = &draft.error {
                    ui.add_space(6.0_f32);
                    egui::Frame::none()
                        .fill(egui::Color32::from_rgb(60, 20, 20))
                        .stroke(egui::Stroke::new(1.0_f32, theme::DANGER))
                        .rounding(egui::Rounding::same(6.0_f32))
                        .inner_margin(egui::Margin::same(10.0_f32))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(format!("⚠  {}", err))
                                    .color(egui::Color32::from_rgb(255, 200, 200)),
                            );
                        });
                }

                ui.add_space(10.0_f32);
                ui.horizontal(|ui| {
                    let label = if draft.files.len() > 1 {
                        "Alle übernehmen"
                    } else {
                        "Übernehmen"
                    };
                    if ui.add(theme::primary_button(label)).clicked() {
                        apply = true;
                    }
                    if ui.add(theme::ghost_button("Abbrechen", self.dark_mode)).clicked() {
                        cancel = true;
                    }
                });
            });

        if cancel {
            self.receipt_draft = None;
            return;
        }
        self.receipt_draft = Some(draft);
        if apply {
            self.commit_receipt_draft();
        }
    }

    /// Kopiert die Dateien in den Belege-Ordner und legt die Datensätze an.
    fn commit_receipt_draft(&mut self) {
        let Some(draft) = self.receipt_draft.clone() else { return; };
        let Some(pid) = self.selected_property else {
            self.receipt_draft = None;
            self.set_error("Kein Objekt ausgewählt.");
            return;
        };
        let Some(prop) = self.current_property().cloned() else { return; };

        let date_iso = match german_to_iso(&draft.date_display) {
            Ok(iso) if !iso.is_empty() => iso,
            Ok(_) => chrono::Local::now().format("%Y-%m-%d").to_string(),
            Err(e) => {
                let mut d = draft;
                d.error = Some(e);
                self.receipt_draft = Some(d);
                return;
            }
        };
        let amount = match parse_amount_cents(&draft.amount_display) {
            Some(v) => v,
            None => {
                let bad = draft.amount_display.clone();
                let mut d = draft;
                d.error = Some(format!("Betrag '{}' ist keine Zahl (z. B. 132,30).", bad));
                self.receipt_draft = Some(d);
                return;
            }
        };
        let year: i32 = date_iso
            .get(0..4)
            .and_then(|s| s.parse().ok())
            .unwrap_or(self.year);
        let amount = if draft.files.len() > 1 { 0 } else { amount };

        let ct_name = draft
            .cost_type_id
            .and_then(|id| self.cost_types.iter().find(|c| c.id == id).map(|c| c.name.clone()))
            .unwrap_or_else(|| "Beleg".to_string());
        // Dateiname: Datum zuerst (chronologisch sortierbar), dann Kostenart.
        let stem = format!("{}_{}", date_iso, crate::receipts::slug(&ct_name));
        let object = crate::receipts::object_slug(&prop.name, prop.id);
        let root = crate::receipts::belege_root(&self.db.path);
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();

        let mut ok = 0usize;
        let mut err = 0usize;
        for file in &draft.files {
            match crate::receipts::import_file(&root, year, &object, file, &stem) {
                Ok((file_name, stored_path)) => {
                    let receipt = Receipt {
                        id: 0,
                        property_id: pid,
                        year,
                        cost_type_id: draft.cost_type_id,
                        file_name,
                        stored_path,
                        receipt_date: date_iso.clone(),
                        amount_cents: amount,
                        added_at: now.clone(),
                    };
                    if self.db.save_receipt(&receipt).is_ok() {
                        ok += 1;
                    } else {
                        err += 1;
                    }
                }
                Err(_) => err += 1,
            }
        }

        self.receipt_draft = None;
        self.year = year;
        self.receipts = self.db.list_receipts(pid, year).unwrap_or_default();
        self.save_session();

        let mut msg = format!(
            "{} Beleg(e) übernommen → belege/{}/{}/",
            ok, year, object
        );
        if err > 0 {
            msg.push_str(&format!(", {} Fehler", err));
            self.set_warning(msg);
        } else {
            self.set_status(msg);
        }
    }

    pub fn ui_receipts(&mut self, ui: &mut egui::Ui) {
        if self.selected_property.is_none() {
            ui.label(egui::RichText::new("Bitte oben ein Objekt auswählen.").color(theme::TEXT));
            return;
        }
        let pid = self.selected_property.unwrap();
        let year = self.year;
        if self.cost_types.is_empty() {
            self.reload_cost_types();
        }
        self.receipts = self.db.list_receipts(pid, year).unwrap_or_default();
        let receipts = self.receipts.clone();
        let cost_types = self.cost_types.clone();

        let total = receipts.len();
        let unassigned = receipts.iter().filter(|r| r.cost_type_id.is_none()).count();
        let missing = receipts
            .iter()
            .filter(|r| !std::path::Path::new(&r.stored_path).is_file())
            .count();
        let sum: i64 = receipts.iter().map(|r| r.amount_cents).sum();

        theme::section_title(ui, "🗄", &format!("Belege & Rechnungen {}", year), self.dark_mode);
        ui.label(theme::muted(
            "Scans ablegen, Kostenart zuordnen – beim Jahres-ZIP wandert alles nach Rechnungen/.",
            self.dark_mode,
        ));
        ui.add_space(8.0);

        // ---------- Übernehmen ----------
        let mut pick_files = false;
        let mut pick_folder = false;
        theme::card_frame(self.dark_mode).show(ui, |ui| {
            ui.set_min_width(ui.available_width() - 2.0_f32);
            theme::section_title(ui, "📥", "Belege übernehmen", self.dark_mode);
            ui.label(theme::muted(
                "PDF oder Handyfoto (JPG/PNG) – per Drag & Drop ins Fenster ziehen, hier auswählen \
                 oder einen vorhandenen Belegordner einlesen. Die Dateien werden in den Ordner belege/ \
                 kopiert; die Originale bleiben, wo sie sind.",
                self.dark_mode,
            ));
            ui.add_space(6.0);

            let hovering = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
            let (fill, stroke_col) = if hovering {
                (egui::Color32::from_rgb(23, 43, 77), theme::PRIMARY)
            } else if self.dark_mode {
                (theme::SURFACE_ALT, theme::BORDER)
            } else {
                (theme::L_SURFACE_ALT, theme::L_BORDER)
            };
            egui::Frame::none()
                .fill(fill)
                .stroke(egui::Stroke::new(1.5_f32, stroke_col))
                .rounding(egui::Rounding::same(8.0))
                .inner_margin(egui::Margin::symmetric(16.0, 14.0))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(egui::RichText::new("📄   🖼").size(22.0));
                        ui.label(
                            egui::RichText::new(if hovering {
                                "Loslassen – Dateien werden übernommen"
                            } else {
                                "Dateien hierher ziehen"
                            })
                            .color(theme::TEXT),
                        );
                    });
                });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.add(theme::primary_button("+ Rechnung hinzufügen")).clicked() {
                    pick_files = true;
                }
                if ui.add(theme::ghost_button("Belegordner einlesen", self.dark_mode)).clicked() {
                    pick_folder = true;
                }
            });
        });

        if pick_files {
            if let Some(files) = rfd::FileDialog::new()
                .add_filter(
                    "Belege (PDF, JPG, PNG, TIFF)",
                    &["pdf", "jpg", "jpeg", "png", "tif", "tiff", "webp", "bmp", "gif"],
                )
                .pick_files()
            {
                self.open_receipt_import(files);
            }
        }
        if pick_folder {
            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                let files = crate::receipts::collect_files(&dir, false);
                if files.is_empty() {
                    self.set_warning(format!(
                        "Im Ordner {} liegen keine PDF-/Bilddateien.",
                        dir.display()
                    ));
                } else {
                    self.open_receipt_import(files);
                }
            }
        }
        ui.add_space(8.0);

        // ---------- Kopfzahlen ----------
        theme::card_frame(self.dark_mode).show(ui, |ui| {
            ui.set_min_width(ui.available_width() - 2.0_f32);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("{} Beleg(e)", total))
                        .strong()
                        .color(theme::TEXT),
                );
                ui.label(theme::muted("·", self.dark_mode));
                ui.label(egui::RichText::new(format!("Summe {}", fmt_eur(sum))).color(theme::TEXT));
                if unassigned > 0 {
                    ui.label(
                        egui::RichText::new(format!("· {} ohne Kostenart", unassigned))
                            .color(theme::WARNING),
                    );
                }
                if missing > 0 {
                    ui.label(
                        egui::RichText::new(format!("· {} Datei(en) fehlen", missing))
                            .color(theme::DANGER),
                    );
                }
            });
        });
        ui.add_space(8.0);

        // ---------- Tabelle ----------
        let mut pending_delete: Option<DeleteRequest> = None;
        theme::card_frame(self.dark_mode).show(ui, |ui| {
            ui.set_min_width(ui.available_width() - 2.0_f32);
            theme::section_title(ui, "📄", &format!("Belege {}", year), self.dark_mode);
            if receipts.is_empty() {
                ui.label(theme::muted(
                    "Noch keine Belege in diesem Jahr. Dateien oben ablegen und der richtigen \
                     Kostenart zuordnen – dann landen sie im Jahres-ZIP.",
                    self.dark_mode,
                ));
                return;
            }

            egui::Grid::new("receipts_table")
                .num_columns(5)
                .striped(true)
                .spacing([14.0, 6.0])
                .show(ui, |ui| {
                    ui.strong("Datum");
                    ui.strong("Kostenart");
                    ui.strong("Datei");
                    ui.strong("Betrag");
                    ui.strong("");
                    ui.end_row();

                    for r in &receipts {
                        // Datum (änderbar). Der Text wird während der Eingabe
                        // gepuffert, damit halb getippte Daten nicht verloren gehen.
                        let mut date_display = self
                            .receipt_date_edits
                            .get(&r.id)
                            .cloned()
                            .unwrap_or_else(|| iso_to_german(&r.receipt_date));
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut date_display)
                                .desired_width(96.0_f32)
                                .hint_text("TT.MM.JJJJ"),
                        );
                        if resp.changed() {
                            self.receipt_date_edits.insert(r.id, date_display.clone());
                            if let Ok(iso) = german_to_iso(&date_display) {
                                if !iso.is_empty() {
                                    let _ = self.db.save_receipt(&Receipt {
                                        receipt_date: iso,
                                        ..r.clone()
                                    });
                                }
                            }
                        }
                        if resp.lost_focus() {
                            self.receipt_date_edits.remove(&r.id);
                        }

                        // Kostenart
                        let mut cid = r.cost_type_id;
                        let sel = cost_types
                            .iter()
                            .find(|c| Some(c.id) == r.cost_type_id)
                            .map(|c| c.name.clone())
                            .unwrap_or_else(|| "— ohne Zuordnung —".to_string());
                        let combo = egui::ComboBox::from_id_salt(format!("rc_ct_{}", r.id))
                            .width(210.0_f32)
                            .selected_text(sel)
                            .show_ui(ui, |ui| {
                                let mut changed = false;
                                if ui
                                    .selectable_value(&mut cid, None, "— ohne Zuordnung —")
                                    .changed()
                                {
                                    changed = true;
                                }
                                for ct in &cost_types {
                                    if ui
                                        .selectable_value(&mut cid, Some(ct.id), &ct.name)
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                }
                                changed
                            });
                        if combo.inner == Some(true) {
                            let _ = self.db.save_receipt(&Receipt {
                                cost_type_id: cid,
                                ..r.clone()
                            });
                        }

                        // Datei + Größe + Öffnen
                        let exists = std::path::Path::new(&r.stored_path).is_file();
                        ui.horizontal(|ui| {
                            let icon = crate::receipts::icon_for(&r.file_name);
                            ui.label(egui::RichText::new(icon).size(15.0));
                            let text = if exists {
                                egui::RichText::new(&r.file_name).color(theme::PRIMARY)
                            } else {
                                egui::RichText::new(format!("{} (fehlt)", r.file_name))
                                    .color(theme::DANGER)
                            };
                            let link = ui.link(text).on_hover_text(if exists {
                                "Beleg im Standard-Viewer öffnen"
                            } else {
                                "Datei wurde auf der Festplatte nicht gefunden"
                            });
                            if link.clicked() && exists {
                                let _ = crate::pdf::open_with_viewer(&r.stored_path);
                            }
                            if exists {
                                let size = crate::receipts::human_size(
                                    crate::receipts::file_size(&r.stored_path),
                                );
                                ui.label(theme::muted(size, self.dark_mode));
                            }
                        });

                        // Betrag
                        let mut euros = r.amount_cents as f64 / 100.0;
                        let amount_resp = ui.add(
                            theme::drag_float_prec(&mut euros, 2)
                                .speed(0.05_f32)
                                .suffix(" €")
                                .max_decimals(2),
                        );
                        if amount_resp.changed() {
                            let _ = self.db.save_receipt(&Receipt {
                                amount_cents: (euros * 100.0).round() as i64,
                                ..r.clone()
                            });
                        }

                        // Entfernen (mit Sicherheitsabfrage)
                        if ui.small_button("🗑").on_hover_text("Beleg entfernen").clicked() {
                            pending_delete = Some(DeleteRequest::Receipt {
                                id: r.id,
                                file_name: r.file_name.clone(),
                                stored_path: r.stored_path.clone(),
                            });
                        }
                        ui.end_row();
                    }
                });
        });

        if let Some(req) = pending_delete {
            self.delete_confirmation = Some(req);
        }
        ui.add_space(8.0);

        // ---------- Betragsabgleich ----------
        if total > 0 {
            struct Row {
                name: String,
                count: usize,
                sum: i64,
                booked: Option<i64>,
            }
            let mut rows: Vec<Row> = Vec::new();
            for ct in &cost_types {
                let booked = self.db.cost_entry(pid, ct.id, year);
                let mine: Vec<&Receipt> = receipts
                    .iter()
                    .filter(|r| r.cost_type_id == Some(ct.id))
                    .collect();
                if booked == 0 && mine.is_empty() {
                    continue;
                }
                rows.push(Row {
                    name: ct.name.clone(),
                    count: mine.len(),
                    sum: mine.iter().map(|r| r.amount_cents).sum(),
                    booked: Some(booked),
                });
            }
            let ohne: Vec<&Receipt> = receipts
                .iter()
                .filter(|r| r.cost_type_id.is_none())
                .collect();
            if !ohne.is_empty() {
                rows.push(Row {
                    name: "Ohne Zuordnung".to_string(),
                    count: ohne.len(),
                    sum: ohne.iter().map(|r| r.amount_cents).sum(),
                    booked: None,
                });
            }

            if !rows.is_empty() {
                theme::card_frame(self.dark_mode).show(ui, |ui| {
                    ui.set_min_width(ui.available_width() - 2.0_f32);
                    theme::section_title(ui, "⚖", "Belegsumme gegen gebuchte Beträge", self.dark_mode);
                    ui.label(theme::muted(
                        "Zeigt, ob die Belege zu den Beträgen in 'Kostenarten' passen.",
                        self.dark_mode,
                    ));
                    ui.add_space(4.0);
                    egui::Grid::new("receipt_check")
                        .num_columns(5)
                        .striped(true)
                        .spacing([16.0, 6.0])
                        .show(ui, |ui| {
                            ui.strong("Kostenart");
                            ui.strong("Belege");
                            ui.strong("Belegsumme");
                            ui.strong("gebucht");
                            ui.strong("Differenz");
                            ui.end_row();
                            for row in &rows {
                                ui.label(egui::RichText::new(&row.name).color(theme::TEXT));
                                ui.label(format!("{}", row.count));
                                ui.label(fmt_eur(row.sum));
                                match row.booked {
                                    Some(b) if b != 0 => {
                                        ui.label(fmt_eur(b));
                                        let diff = row.sum - b;
                                        let col = if diff == 0 { theme::SUCCESS } else { theme::WARNING };
                                        ui.label(
                                            egui::RichText::new(if diff == 0 {
                                                "passt".to_string()
                                            } else {
                                                fmt_eur(diff)
                                            })
                                            .color(col)
                                            .strong(),
                                        );
                                    }
                                    _ => {
                                        ui.label(theme::muted("—", self.dark_mode));
                                        ui.label(theme::muted("—", self.dark_mode));
                                    }
                                }
                                ui.end_row();
                            }
                        });
                });
                ui.add_space(8.0);
            }
        }

        // ---------- ZIP ----------
        let mut zip_now = false;
        theme::card_frame(self.dark_mode).show(ui, |ui| {
            ui.set_min_width(ui.available_width() - 2.0_f32);
            theme::section_title(ui, "💾", "Jahres-ZIP mit Belegen", self.dark_mode);
            ui.label(theme::muted(
                format!(
                    "{} Beleg(e) wandern unter Rechnungen/ ins ZIP – zusammen mit daten.json, den \
                     Mieter-PDFs und der Übersicht. Das ist das Paket für die 10-jährige Aufbewahrung.",
                    total
                ),
                self.dark_mode,
            ));
            ui.add_space(6.0);
            if ui
                .add(theme::primary_button("Jahres-ZIP jetzt erzeugen…"))
                .clicked()
            {
                zip_now = true;
            }
        });

        if zip_now {
            self.export_year_zip_dialog();
        }
    }

    /// Jahres-ZIP erzeugen (gleiche Datei wie im Reiter „Abrechnung").
    fn export_year_zip_dialog(&mut self) {
        let Some(pid) = self.selected_property else { return; };
        let year = self.year;
        let Some(prop) = self.current_property().cloned() else { return; };

        self.statements = crate::calc::calculate(&self.db, pid, year);
        if self.statements.is_empty() {
            self.set_warning(
                "Keine Mieter – es werden nur daten.json, die Übersicht und die Belege archiviert.",
            );
        }
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name(format!(
                "Archiv_{}_{}.zip",
                crate::receipts::slug(&prop.name),
                year
            ))
            .add_filter("ZIP-Archiv", &["zip"])
            .save_file()
        {
            let Some(data) = self.db.collect_year_data(pid, year) else {
                self.set_error("Daten konnten nicht gesammelt werden.");
                return;
            };
            let stmts = self.statements.clone();
            let anzahl = data.receipts.len();
            match crate::archive::create_year_zip(&path.to_string_lossy(), &self.db, &data, &stmts) {
                Ok(_) => {
                    // 2.0: Nachweis auch beim Export aus dem Belege-Tab
                    let _ = crate::snapshot::store(&self.db, &prop, &stmts, year, "zip",
                                                   None, "Jahresarchiv (ZIP, Belege-Tab)");
                    let _ = self.db.set_year_closed(pid, year, "automatisch nach Jahres-ZIP");
                    self.refresh_deadlines();
                    self.refresh_overview();
                    self.set_status(format!(
                        "Jahres-ZIP gespeichert: {} ({} Belege in Rechnungen/) – Frist erledigt",
                        path.display(),
                        anzahl
                    ))
                }
                Err(e) => self.set_error(format!("Archiv-Fehler: {}", e)),
            }
        }
    }
}
