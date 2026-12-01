use crate::calc::Statement;
use crate::models::*;
use printpdf::*;
use std::fs::File;
use std::io::BufWriter;

const FONT_H: f32 = 10.0;
const FONT_H_B: f32 = 10.0;
const LEFT: f32 = 20.0;
const RIGHT: f32 = 190.0;

/// Betrag mit Tausenderpunkten: 213318 -> "2.133,18 EUR"
fn eur(cents: i64) -> String {
    let neg = cents < 0;
    let c = cents.abs();
    let euro = (c / 100).to_string();
    let mut out = String::new();
    for (i, ch) in euro.chars().enumerate() {
        if i > 0 && (euro.len() - i) % 3 == 0 { out.push('.'); }
        out.push(ch);
    }
    format!("{}{},{:02} EUR", if neg { "-" } else { "" }, out, c % 100)
}

fn wrap_text(text: &str, max_chars: usize) -> Vec<String> {
    let mut result = Vec::new();
    for paragraph in text.split('\n') {
        if paragraph.trim().is_empty() {
            result.push(String::new());
            continue;
        }
        let words: Vec<&str> = paragraph.split_whitespace().collect();
        let mut current = String::new();
        for word in words {
            if current.is_empty() {
                current = word.to_string();
            } else if current.chars().count() + 1 + word.chars().count() <= max_chars {
                current.push(' ');
                current.push_str(word);
            } else {
                result.push(current);
                current = word.to_string();
            }
        }
        if !current.is_empty() {
            result.push(current);
        }
    }
    result
}

/// Ermittelt aus der Vermieter-Adresse den Ort (für "Berlin, den …")
fn extract_city(addr: &str) -> String {
    let lines: Vec<&str> = addr.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.is_empty() { return String::new(); }

    let last = lines.last().unwrap().trim();

    // Fall: "Musterstraße 12, 12345 Berlin"
    if let Some((_, after)) = last.rsplit_once(',') {
        let after = after.trim();
        let cleaned: String = after.chars()
            .skip_while(|c| c.is_ascii_digit() || c.is_whitespace())
            .collect();
        if !cleaned.is_empty() { return cleaned; }
    }

    // Fall: "12345 Berlin" → "Berlin"
    let cleaned: String = last.chars()
        .skip_while(|c| c.is_ascii_digit() || c.is_whitespace())
        .collect();
    if !cleaned.is_empty() { cleaned } else { last.to_string() }
}

struct Ctx {
    layer: PdfLayerReference,
    font: IndirectFontRef,
    font_b: IndirectFontRef,
    y: f32,
    page_no: usize,
}

impl Ctx {
    fn new(
        doc: &PdfDocumentReference,
        font: &IndirectFontRef,
        font_b: &IndirectFontRef,
        page_idx: PdfPageIndex,
        layer_idx: PdfLayerIndex,
    ) -> Self {
        let layer = doc.get_page(page_idx).get_layer(layer_idx);
        layer.use_text("Seite 1", 8.0_f32, Mm(95.0), Mm(12.0), font);
        Ctx { layer, font: font.clone(), font_b: font_b.clone(), y: 285.0, page_no: 1 }
    }
    fn next_page(&mut self, doc: &PdfDocumentReference) {
        let (page_idx, layer_idx) = doc.add_page(Mm(210.0), Mm(297.0), "Ebene");
        self.layer = doc.get_page(page_idx).get_layer(layer_idx);
        self.page_no += 1;
        let txt = format!("Seite {}", self.page_no);
        self.layer.use_text(&txt, 8.0_f32, Mm(95.0), Mm(12.0), &self.font);
        self.y = 285.0;
    }
    fn need(&mut self, doc: &PdfDocumentReference, h: f32) {
        if self.y < 30.0 + h { self.next_page(doc); }
    }
    fn text_at(&mut self, s: &str, size: f32, x: f32, y: f32, bold: bool) {
        let f = if bold { &self.font_b } else { &self.font };
        self.layer.use_text(s, size, Mm(x), Mm(y), f);
    }
    fn text_at_colored(&mut self, s: &str, size: f32, x: f32, y: f32, bold: bool, r: f32, g: f32, b: f32) {
        let f = if bold { &self.font_b } else { &self.font };
        self.layer.set_fill_color(Color::Rgb(Rgb::new(r, g, b, None)));
        self.layer.use_text(s, size, Mm(x), Mm(y), f);
        self.layer.set_fill_color(Color::Rgb(Rgb::new(0.0, 0.0, 0.0, None)));
    }
    fn paragraph(&mut self, doc: &PdfDocumentReference, text: &str, size: f32, max_chars: usize, bold: bool) {
        for line in wrap_text(text, max_chars) {
            self.need(doc, size * 0.6);
            let f = if bold { &self.font_b } else { &self.font };
            self.layer.use_text(&line, size, Mm(LEFT), Mm(self.y), f);
            self.y -= size * 0.55;
        }
    }
    fn hr(&mut self, doc: &PdfDocumentReference) {
        self.need(doc, 4.0);
        self.layer.set_outline_thickness(0.3_f32);
        self.layer.add_line(printpdf::Line {
            points: vec![
                (printpdf::Point::new(Mm(LEFT), Mm(self.y)), false),
                (printpdf::Point::new(Mm(RIGHT), Mm(self.y)), false),
            ],
            is_closed: false,
        });
        self.y -= 3.0;
    }
    fn text_right(&mut self, s: &str, size: f32, right_x: f32, y: f32, bold: bool) {
        let x = (right_x - approx_text_width(s, size)).max(LEFT);
        self.text_at(s, size, x, y, bold);
    }
    fn text_right_colored(&mut self, s: &str, size: f32, right_x: f32, y: f32, bold: bool,
                          r: f32, g: f32, b: f32) {
        let x = (right_x - approx_text_width(s, size)).max(LEFT);
        self.text_at_colored(s, size, x, y, bold, r, g, b);
    }
    fn nl(&mut self, h: f32) { self.y -= h; }
}

/// Grobe Textbreite in mm (Helvetica, mittlere Zeichenbreite ~0,5 em).
fn approx_text_width(s: &str, size: f32) -> f32 {
    s.chars().count() as f32 * size * 0.5 * 0.3528
}

fn draw_logo(ctx: &Ctx, prop: &Property) {
    let Some(path) = &prop.logo_path else { return; };
    if path.trim().is_empty() { return; }

    let Ok(dyn_img) = ::image::open(path) else { return; };
    let w_px = dyn_img.width();
    let h_px = dyn_img.height();
    if w_px == 0 || h_px == 0 { return; }

    let pdf_image = Image::from_dynamic_image(&dyn_img);

    // Max. 40mm breit, max. 15mm hoch; Seitenverhältnis bleibt erhalten
    let target_w_mm = 40.0_f32;
    let target_h_mm = 15.0_f32;
    let orig_w_mm = w_px as f32 / 300.0 * 25.4;
    let orig_h_mm = h_px as f32 / 300.0 * 25.4;
    let scale = (target_w_mm / orig_w_mm).min(target_h_mm / orig_h_mm);

    // Position: rechte Kante bei x=190, unterhalb der Ort/Datum-Zeile
    let transform = ImageTransform {
        translate_x: Some(Mm(190.0 - target_w_mm)),
        translate_y: Some(Mm(255.0)),
        scale_x: Some(scale),
        scale_y: Some(scale),
        ..Default::default()
    };
    pdf_image.add_to_layer(ctx.layer.clone(), transform);
}

fn letterhead(ctx: &mut Ctx, prop: &Property, recipient: &str, tenant_address: &str, tenant_number: &str, subject: &str) {
    draw_logo(ctx, prop);

    // ============ VERMIETER-BLOCK (oben links) ============
    let mut y = 285.0;
    if !prop.landlord_name.trim().is_empty() {
        ctx.text_at(&prop.landlord_name, 11.0, LEFT, y, true);
        y -= 5.0;
    }
    for line in prop.landlord_address.lines() {
        if line.trim().is_empty() { continue; }
        for wrapped in wrap_text(line, 42) {
            ctx.text_at(&wrapped, 10.0, LEFT, y, false);
            y -= 4.5;
        }
    }
    if !prop.landlord_phone.trim().is_empty() {
        ctx.text_at(&format!("Tel.: {}", prop.landlord_phone), 9.0, LEFT, y, false);
        y -= 4.0;
    }
    if !prop.landlord_email.trim().is_empty() {
        ctx.text_at(&format!("E-Mail: {}", prop.landlord_email), 9.0, LEFT, y, false);
        y -= 4.0;
    }
    let has_bank = !prop.landlord_bank.trim().is_empty()
        || !prop.landlord_iban.trim().is_empty()
        || !prop.landlord_bic.trim().is_empty();
    if has_bank {
        y -= 2.0;
        if !prop.landlord_bank.trim().is_empty() {
            ctx.text_at(&prop.landlord_bank, 8.5, LEFT, y, false);
            y -= 3.5;
        }
        if !prop.landlord_iban.trim().is_empty() {
            let iban = if !prop.landlord_bic.trim().is_empty() {
                format!("IBAN: {}   BIC: {}", prop.landlord_iban, prop.landlord_bic)
            } else {
                format!("IBAN: {}", prop.landlord_iban)
            };
            ctx.text_at(&iban, 8.5, LEFT, y, false);
            y -= 3.5;
        }
    }

    // ============ ORT/DATUM (oben rechts) ============
    let city = extract_city(&prop.landlord_address);
    let today = chrono::Local::now().format("%d.%m.%Y").to_string();
    let ort_datum = if city.is_empty() {
        format!("den {}", today)
    } else {
        format!("{}, den {}", city, today)
    };
    let approx_w_mm = (ort_datum.chars().count() as f32) * 10.0 * 0.5 * 0.3528;
    let x = (RIGHT - approx_w_mm).max(100.0);
    ctx.text_at(&ort_datum, 10.0, x, 285.0, false);

    // ============ EMPFÄNGER-BLOCK (Mieter) ============
    // Deterministisch: mindestens 8mm unter dem Vermieter-Block,
    // aber in einem festen Bereich (210..240mm von unten = 57..87mm von oben).
    let empfaenger_top = (y - 8.0).clamp(210.0, 240.0);
    let mut ey = empfaenger_top;

    // Mieter-Name
    let addr: &str = if tenant_address.trim().is_empty() {
        &prop.address
    } else {
        tenant_address
    };

    // Prüfen, ob der Name bereits in der ersten Zeile der Adresse steht
    let first_addr_line = addr.lines().next().unwrap_or("").trim();
    let name_in_addr = !first_addr_line.is_empty() && first_addr_line.eq_ignore_ascii_case(recipient.trim());

    if !recipient.trim().is_empty() && !name_in_addr {
        for line in recipient.lines() {
            for wrapped in wrap_text(line, 60) {
                ctx.text_at(&wrapped, 11.0, LEFT, ey, false);
                ey -= 5.5;
            }
        }
    }

    // Mieter-Adresse
    for line in addr.lines() {
        if line.trim().is_empty() { continue; }
        for wrapped in wrap_text(line, 60) {
            ctx.text_at(&wrapped, 11.0, LEFT, ey, false);
            ey -= 5.5;
        }
    }

    // ============ MIETER-NR. (falls vorhanden) ============
    if !tenant_number.trim().is_empty() {
        ctx.text_at(&format!("Mieter-Nr.: {}", tenant_number), 10.0, LEFT, ey.max(200.0), false);
        ey -= 5.0;
    }

    // ============ BETREFF (fett) ============
    // Fest zwischen 180 und 200mm (also mind. 10mm unter Empfänger)
    let betreff_top = (ey - 10.0).clamp(180.0, 205.0);
    for (i, line) in wrap_text(subject, 75).iter().take(2).enumerate() {
        let yy = betreff_top - (i as f32) * 5.0;
        ctx.text_at(line, 11.5, LEFT, yy, true);
    }

    // Body beginnt 12mm unter dem Betreff
    ctx.y = betreff_top - 12.0;
}

fn render_statement_body(
    ctx: &mut Ctx,
    doc: &PdfDocumentReference,
    prop: &Property,
    stmt: &Statement,
    year: i32,
) {
    ctx.paragraph(doc, "Sehr geehrte Damen und Herren,", FONT_H, 80, false);
    ctx.nl(3.0);

    let body = format!(
        "hiermit erhalten Sie die Nebenkostenabrechnung fuer das Kalenderjahr {} fuer die Wohnung {}.",
        year, stmt.unit.label
    );
    ctx.paragraph(doc, &body, FONT_H, 80, false);
    // Bei Mieterwechsel im Jahr ist es eine Teilabrechnung – Zeitraum nennen.
    if let Some(t) = stmt.tenant.as_ref() {
        if t.lease_start > format!("{}-01-01", year)
            || t.lease_end.clone().unwrap_or_default() < format!("{}-12-31", year)
        {
            let text = format!(
                "Abrechnungszeitraum: {} bis {} ({} von {} Tagen).",
                crate::models::iso_to_german(&t.lease_start.clone().max(format!("{}-01-01", year))),
                crate::models::iso_to_german(t.lease_end.clone().unwrap_or_else(|| format!("{}-12-31", year)).as_str()),
                stmt.days_occupied,
                crate::models::days_in_year(year)
            );
            ctx.nl(1.0);
            ctx.paragraph(doc, &text, FONT_H, 80, false);
        }
    }
    ctx.nl(2.0);

    ctx.paragraph(
        doc,
        "Die angefallenen Betriebskosten wurden gemaess den gesetzlichen Vorschriften (BetrKV, HeizkostenV) und dem Mietvertrag auf die Mieter verteilt. Nachfolgend finden Sie die Einzelpositionen:",
        FONT_H, 80, false,
    );
    ctx.nl(4.0);

    // Tabellenkopf
    ctx.need(doc, 12.0);
    ctx.text_at("Pos.", FONT_H_B, LEFT, ctx.y, true);
    ctx.text_at("Kostenart", FONT_H_B, LEFT + 12.0, ctx.y, true);
    ctx.text_at("Gesamt", FONT_H_B, 130.0, ctx.y, true);
    ctx.text_at("Ihr Anteil", FONT_H_B, 165.0, ctx.y, true);
    ctx.nl(5.0);
    ctx.hr(doc);

    for (i, l) in stmt.lines.iter().enumerate() {
        ctx.need(doc, 6.0);
        ctx.text_at(&format!("{}", i + 1), FONT_H, LEFT, ctx.y, false);
        let name: String = if l.cost_type_name.chars().count() > 55 {
            l.cost_type_name.chars().take(52).collect::<String>() + "..."
        } else {
            l.cost_type_name.clone()
        };
        ctx.text_at(&name, FONT_H, LEFT + 12.0, ctx.y, false);
        ctx.text_at(&eur(l.total_cents), FONT_H, 130.0, ctx.y, false);
        ctx.text_at(&eur(l.share_cents), FONT_H, 165.0, ctx.y, false);
        ctx.nl(5.0);
    }
    ctx.hr(doc);

    ctx.need(doc, 25.0);
    ctx.text_at("Summe Ihrer Kostenanteile:", FONT_H_B, LEFT, ctx.y, true);
    ctx.text_at(&eur(stmt.total_share_cents), FONT_H_B, 165.0, ctx.y, true);
    ctx.nl(4.0);
    ctx.text_at("Geleistete Vorauszahlungen:", FONT_H, LEFT, ctx.y, false);
    ctx.text_at(&eur(stmt.prepayment_cents), FONT_H, 165.0, ctx.y, false);
    ctx.nl(4.0);

    let label = if stmt.balance_cents >= 0 {
        "Nachzahlung zu Ihren Lasten:"
    } else {
        "Guthaben zu Ihren Gunsten:"
    };
    ctx.text_at(label, FONT_H_B, LEFT, ctx.y, true);
    ctx.text_at(&eur(stmt.balance_cents.abs()), FONT_H_B, 165.0, ctx.y, true);
    ctx.nl(6.0);

    ctx.need(doc, 30.0);
    if stmt.balance_cents > 0 {
        let bank = format!(
            "Bitte ueberweisen Sie den Nachzahlungsbetrag bis 4 Wochen nach Erhalt dieses Schreibens auf das oben genannte Konto unter Angabe der Wohnungsnummer {} und des Jahres {}.",
            stmt.unit.label, year
        );
        ctx.paragraph(doc, &bank, FONT_H, 80, false);
        ctx.nl(2.0);
    } else if stmt.balance_cents < 0 {
        // Satz entfernt, da der Vermieter das Guthaben selbst zurück überweist
        ctx.nl(2.0);
    }

    // Vorschlag je Monat aus dem eigenen Zeitraum (Teiljahr = Teilbetrag).
    let months = if stmt.months_occupied > 0 { stmt.months_occupied as f64 } else { 12.0 };
    let monthly_suggest = (((stmt.total_share_cents as f64 / months / 100.0).ceil()) * 100.0) as i64;
    let monthly_hint = if stmt.prepayment_cents > 0 {
        format!(
            "Neue monatliche Vorauszahlung ab 01.01.{}: {} (bisher: {})",
            year + 1,
            eur(monthly_suggest),
            eur((stmt.prepayment_cents as f64 / months).round() as i64),
        )
    } else {
        format!(
            "Neue monatliche Vorauszahlung ab 01.01.{}: {}",
            year + 1,
            eur(monthly_suggest),
        )
    };
    ctx.paragraph(doc, &monthly_hint, FONT_H, 80, false);
    ctx.nl(8.0);

    // Gruß + Unterschrift brauchen rund 36 mm; 50 mm haben das Schreiben
    // unnoetig auf eine zweite Seite geschoben, obwohl unten noch Platz war.
    ctx.need(doc, 40.0);
    ctx.paragraph(doc, "Mit freundlichen Gruessen", FONT_H, 80, false);
    ctx.nl(9.0);
    ctx.paragraph(doc, &prop.landlord_name, FONT_H_B, 80, true);
    ctx.nl(9.0);
    ctx.hr(doc);
    let note = format!(
        "Erstellt am {} - Abrechnungsjahr {}",
        chrono::Local::now().format("%d.%m.%Y"),
        year
    );
    ctx.paragraph(doc, &note, 8.0, 100, false);
}

fn make_doc() -> (
    PdfDocumentReference,
    PdfPageIndex,
    PdfLayerIndex,
    IndirectFontRef,
    IndirectFontRef,
) {
    let (doc, page_idx, layer_idx) = PdfDocument::new("Nebenkosten", Mm(210.0), Mm(297.0), "Ebene");
    let f = doc.add_builtin_font(BuiltinFont::Helvetica).expect("font");
    let fb = doc.add_builtin_font(BuiltinFont::HelveticaBold).expect("font bold");
    (doc, page_idx, layer_idx, f, fb)
}

pub fn generate_tenant_pdf(
    path: &str,
    prop: &Property,
    stmt: &Statement,
    year: i32,
) -> Result<(), Box<dyn std::error::Error>> {
    let (doc, page_idx, layer_idx, f, fb) = make_doc();
    let mut ctx = Ctx::new(&doc, &f, &fb, page_idx, layer_idx);
    let tenant_name = stmt.tenant.as_ref().map(|t| t.tenant_name.clone()).unwrap_or_else(|| "-".into());
    let subject = format!("Nebenkostenabrechnung {} - {}", year, stmt.unit.label);
    let tenant_addr = stmt.tenant.as_ref().map(|t| t.tenant_address.clone()).unwrap_or_default();
    let tenant_num = stmt.tenant.as_ref().map(|t| t.tenant_number.clone()).unwrap_or_default();
    letterhead(&mut ctx, prop, &tenant_name, &tenant_addr, &tenant_num, &subject);
    render_statement_body(&mut ctx, &doc, prop, stmt, year);

    let mut file = BufWriter::new(File::create(path)?);
    doc.save(&mut file)?;
    Ok(())
}

pub fn generate_archive_pdf(
    path: &str,
    prop: &Property,
    statements: &[Statement],
    year: i32,
) -> Result<(), Box<dyn std::error::Error>> {
    let (doc, page_idx, layer_idx, f, fb) = make_doc();
    let mut ctx = Ctx::new(&doc, &f, &fb, page_idx, layer_idx);

    ctx.text_at(&format!("Abrechnungsarchiv {} - {}", year, prop.name), 16.0, LEFT, 275.0, true);
    ctx.text_at(&prop.address, 10.0, LEFT, 268.0, false);
    ctx.text_at(&format!("Erstellt am {}", chrono::Local::now().format("%d.%m.%Y")), 9.0, LEFT, 262.0, false);
    ctx.nl(30.0);

    for stmt in statements {
        if stmt.vacant { continue; }
        ctx.need(&doc, 60.0);
        let tname = stmt.tenant.as_ref().map(|t| t.tenant_name.clone()).unwrap_or_else(|| "-".into());
        ctx.paragraph(&doc, &format!("Einheit {} - {}", stmt.unit.label, tname), 12.0, 70, true);
        ctx.paragraph(
            &doc,
            &format!("Flaeche: {:.1} m2 - belegt: {} Tage ({} Monate) [{}]",
                stmt.unit.area, stmt.days_occupied, stmt.months_occupied,
                stmt.tenant.as_ref().map(|t| crate::models::period_range_label(t, year)).unwrap_or_default()),
            9.0, 80, false,
        );
        ctx.hr(&doc);
        for l in &stmt.lines {
            ctx.need(&doc, 6.0);
            let name: String = if l.cost_type_name.chars().count() > 55 {
                l.cost_type_name.chars().take(52).collect::<String>() + "..."
            } else {
                l.cost_type_name.clone()
            };
            ctx.text_at(&name, 9.5, LEFT, ctx.y, false);
            ctx.text_at(&eur(l.share_cents), 9.5, 165.0, ctx.y, false);
            ctx.nl(5.0);
        }
        ctx.hr(&doc);
        ctx.text_at("Summe", 10.0, LEFT, ctx.y, true);
        ctx.text_at(&eur(stmt.total_share_cents), 10.0, 165.0, ctx.y, true);
        ctx.nl(5.0);
        ctx.text_at("Vorauszahlung", 9.5, LEFT, ctx.y, false);
        ctx.text_at(&eur(stmt.prepayment_cents), 9.5, 165.0, ctx.y, false);
        ctx.nl(5.0);
        let lbl = if stmt.balance_cents >= 0 { "Nachzahlung" } else { "Guthaben" };
        ctx.text_at(lbl, 10.0, LEFT, ctx.y, true);
        ctx.text_at(&eur(stmt.balance_cents.abs()), 10.0, 165.0, ctx.y, true);
        ctx.nl(10.0);
    }

    let mut file = BufWriter::new(File::create(path)?);
    doc.save(&mut file)?;
    Ok(())
}

pub fn generate_overview_pdf(
    path: &str,
    prop: &Property,
    statements: &[Statement],
    year: i32,
) -> Result<(), Box<dyn std::error::Error>> {
    let (doc, page_idx, layer_idx, f, fb) = make_doc();
    let mut ctx = Ctx::new(&doc, &f, &fb, page_idx, layer_idx);

    // Spalten: Text linksbuendig, Zahlen rechtsbuendig an der jeweiligen Kante (mm)
    const COL_UNIT:    f32 = 15.0;
    const COL_TENANT:  f32 = 48.0;
    const COL_MONTHS:  f32 = 112.0;
    const COL_COSTS:   f32 = 140.0;
    const COL_PRE:     f32 = 167.0;
    const COL_SALDO:   f32 = 194.0;

    const RED:   (f32, f32, f32) = (0.80, 0.10, 0.10);
    const GREEN: (f32, f32, f32) = (0.05, 0.55, 0.20);

    // ---- Titelblock ----
    ctx.text_at(&format!("Abrechnungsübersicht {}", year), 16.0, COL_UNIT, 275.0, true);
    ctx.text_at(&format!("Objekt: {}", prop.name), 11.0, COL_UNIT, 268.0, false);
    ctx.text_at(&prop.address, 10.0, COL_UNIT, 262.0, false);
    ctx.text_at(&format!("Vermieter: {}", prop.landlord_name), 9.0, COL_UNIT, 256.0, false);
    ctx.text_at(
        &format!("Erstellt am {}", chrono::Local::now().format("%d.%m.%Y")),
        9.0, COL_UNIT, 250.0, false,
    );
    ctx.nl(42.0);
    ctx.hr(&doc);
    ctx.nl(2.0);

    // ---- Tabellenkopf ----
    ctx.need(&doc, 12.0);
    ctx.text_at("Einheit", 10.0, COL_UNIT, ctx.y, true);
    ctx.text_at("Mieter", 10.0, COL_TENANT, ctx.y, true);
    ctx.text_right("Mon.", 10.0, COL_MONTHS, ctx.y, true);
    ctx.text_right("Kostenanteil", 10.0, COL_COSTS, ctx.y, true);
    ctx.text_right("Vorauszahlung", 10.0, COL_PRE, ctx.y, true);
    ctx.text_right("Saldo", 10.0, COL_SALDO, ctx.y, true);
    ctx.nl(6.0);
    ctx.hr(&doc);

    // ---- Daten ----
    let mut total_costs: i64 = 0;
    let mut total_pre: i64 = 0;
    let mut total_bal: i64 = 0;
    let mut total_nach: i64 = 0;
    let mut total_gut: i64 = 0;
    let mut count_nach: usize = 0;
    let mut count_gut: usize = 0;
    let mut count_leer: usize = 0;

    for stmt in statements {
        if stmt.vacant {
            count_leer += 1;
            ctx.need(&doc, 6.0);
            ctx.text_at(&trunc(&stmt.unit.label, 22), 9.5, COL_UNIT, ctx.y, false);
            ctx.text_at("(Leerstand)", 9.5, COL_TENANT, ctx.y, false);
            ctx.text_right("-", 9.5, COL_MONTHS, ctx.y, false);
            ctx.text_right("-", 9.5, COL_COSTS, ctx.y, false);
            ctx.text_right("-", 9.5, COL_PRE, ctx.y, false);
            ctx.text_right("-", 9.5, COL_SALDO, ctx.y, false);
            ctx.nl(6.0);
            continue;
        }

        ctx.need(&doc, 6.0);
        let tname = stmt.tenant.as_ref().map(|t| t.tenant_name.clone()).unwrap_or_else(|| "-".into());

        ctx.text_at(&trunc(&stmt.unit.label, 20), 9.5, COL_UNIT, ctx.y, false);
        ctx.text_at(&trunc(&tname, 28), 9.5, COL_TENANT, ctx.y, false);
        ctx.text_right(&format!("{}", stmt.months_occupied), 9.5, COL_MONTHS, ctx.y, false);
        ctx.text_right(&eur(stmt.total_share_cents), 9.5, COL_COSTS, ctx.y, false);
        ctx.text_right(&eur(stmt.prepayment_cents), 9.5, COL_PRE, ctx.y, false);

        if stmt.balance_cents > 0 {
            let s = format!("+{}", eur(stmt.balance_cents));
            ctx.text_right_colored(&s, 9.5, COL_SALDO, ctx.y, true, RED.0, RED.1, RED.2);
            total_nach += stmt.balance_cents;
            count_nach += 1;
        } else if stmt.balance_cents < 0 {
            let s = format!("-{}", eur(stmt.balance_cents.abs()));
            ctx.text_right_colored(&s, 9.5, COL_SALDO, ctx.y, true, GREEN.0, GREEN.1, GREEN.2);
            total_gut += stmt.balance_cents.abs();
            count_gut += 1;
        } else {
            ctx.text_right(&eur(0), 9.5, COL_SALDO, ctx.y, false);
        }

        total_costs += stmt.total_share_cents;
        total_pre += stmt.prepayment_cents;
        total_bal += stmt.balance_cents;
        ctx.nl(6.0);
    }

    ctx.hr(&doc);
    ctx.nl(1.5);

    // ---- Summenzeile ----
    ctx.need(&doc, 15.0);
    ctx.text_at("Gesamt", 10.0, COL_UNIT, ctx.y, true);
    ctx.text_right(&eur(total_costs), 10.0, COL_COSTS, ctx.y, true);
    ctx.text_right(&eur(total_pre), 10.0, COL_PRE, ctx.y, true);
    if total_bal > 0 {
        let s = format!("+{}", eur(total_bal));
        ctx.text_right_colored(&s, 10.0, COL_SALDO, ctx.y, true, RED.0, RED.1, RED.2);
    } else if total_bal < 0 {
        let s = format!("-{}", eur(total_bal.abs()));
        ctx.text_right_colored(&s, 10.0, COL_SALDO, ctx.y, true, GREEN.0, GREEN.1, GREEN.2);
    } else {
        ctx.text_right(&eur(0), 10.0, COL_SALDO, ctx.y, true);
    }
    ctx.nl(14.0);

    // ---- Zusammenfassung ----
    ctx.need(&doc, 30.0);
    ctx.text_at("Zusammenfassung", 12.0, COL_UNIT, ctx.y, true);
    ctx.nl(8.0);

    if count_nach > 0 {
        ctx.text_at(&format!("Nachzahlungen ({} Mieter):", count_nach), 10.0, COL_UNIT, ctx.y, false);
        let s = format!("+{}", eur(total_nach));
        ctx.text_right_colored(&s, 10.0, COL_SALDO, ctx.y, true, RED.0, RED.1, RED.2);
        ctx.nl(6.0);
    }
    if count_gut > 0 {
        ctx.text_at(&format!("Guthaben ({} Mieter):", count_gut), 10.0, COL_UNIT, ctx.y, false);
        let s = format!("-{}", eur(total_gut));
        ctx.text_right_colored(&s, 10.0, COL_SALDO, ctx.y, true, GREEN.0, GREEN.1, GREEN.2);
        ctx.nl(6.0);
    }
    if count_leer > 0 {
        ctx.text_at(&format!("Leerstände: {}", count_leer), 10.0, COL_UNIT, ctx.y, false);
        ctx.nl(6.0);
    }

    ctx.nl(6.0);

    // ---- Unterm Strich ----
    ctx.need(&doc, 15.0);
    ctx.hr(&doc);
    ctx.nl(2.0);
    if total_bal > 0 {
        let label = format!("Unterm Strich: Nachzahlung von {}", eur(total_bal));
        ctx.text_at_colored(&label, 12.0, COL_UNIT, ctx.y, true, RED.0, RED.1, RED.2);
    } else if total_bal < 0 {
        let label = format!("Unterm Strich: Guthaben von {}", eur(total_bal.abs()));
        ctx.text_at_colored(&label, 12.0, COL_UNIT, ctx.y, true, GREEN.0, GREEN.1, GREEN.2);
    } else {
        ctx.text_at("Unterm Strich: ausgeglichen", 12.0, COL_UNIT, ctx.y, true);
    }

    // ---- Footer ----
    // (y muss ueber 34 mm liegen, sonst erzwingt hr() per need() eine leere Seite 2)
    ctx.y = 42.0;
    ctx.hr(&doc);
    ctx.text_at(
        &format!("Abrechnungsjahr {} - erstellt am {}",
            year, chrono::Local::now().format("%d.%m.%Y")),
        8.0, COL_UNIT, ctx.y, false,
    );

    let mut file = BufWriter::new(File::create(path)?);
    doc.save(&mut file)?;
    Ok(())
}

fn trunc(s: &str, max_chars: usize) -> String {
    if s.chars().count() > max_chars {
        s.chars().take(max_chars.saturating_sub(3)).collect::<String>() + "..."
    } else {
        s.to_string()
    }
}

/// Öffnet eine PDF im Standard-Viewer des Systems.
pub fn open_with_viewer(path: &str) -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open").arg(path).spawn()?;
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd").args(["/C", "start", "", path]).spawn()?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(path).spawn()?;
    }
    Ok(())
}

/// Liefert einen eindeutigen Temp-Dateinamen.
pub fn temp_pdf_path(prefix: &str) -> String {
    let ts = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let mut p = std::env::temp_dir();
    p.push(format!("nebenkosten_{}_{}.pdf", prefix, ts));
    p.to_string_lossy().to_string()
}

/// Kombiniert alle Mieter-Abrechnungen (ohne Leerstand) in ein PDF.
/// Jeder Brief beginnt auf einer neuen Seite.
pub fn generate_all_statements_pdf(
    path: &str,
    prop: &Property,
    statements: &[Statement],
    year: i32,
) -> Result<(), Box<dyn std::error::Error>> {
    let (doc, page_idx, layer_idx, f, fb) = make_doc();
    let mut ctx = Ctx::new(&doc, &f, &fb, page_idx, layer_idx);

    let mut first = true;
    let mut count = 0;
    for stmt in statements {
        if stmt.vacant { continue; }
        if !first {
            ctx.next_page(&doc);
        }
        first = false;
        count += 1;

        ctx.y = 285.0;
        let tenant_name = stmt.tenant.as_ref().map(|t| t.tenant_name.clone()).unwrap_or_else(|| "-".into());
        let subject = format!("Nebenkostenabrechnung {} - {}", year, stmt.unit.label);
        let tenant_addr = stmt.tenant.as_ref().map(|t| t.tenant_address.clone()).unwrap_or_default();
    let tenant_num = stmt.tenant.as_ref().map(|t| t.tenant_number.clone()).unwrap_or_default();
    letterhead(&mut ctx, prop, &tenant_name, &tenant_addr, &tenant_num, &subject);
        render_statement_body(&mut ctx, &doc, prop, stmt, year);
    }

    if count == 0 {
        return Err("Keine Mieter-Abrechnungen zum Drucken vorhanden.".into());
    }

    let mut file = BufWriter::new(File::create(path)?);
    doc.save(&mut file)?;
    Ok(())
}

use std::io::Cursor;

pub fn generate_tenant_pdf_bytes(
    prop: &Property,
    stmt: &Statement,
    year: i32,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let (doc, page_idx, layer_idx, f, fb) = make_doc();
    let mut ctx = Ctx::new(&doc, &f, &fb, page_idx, layer_idx);
    let tenant_name = stmt.tenant.as_ref().map(|t| t.tenant_name.clone()).unwrap_or_else(|| "-".into());
    let tenant_addr = stmt.tenant.as_ref().map(|t| t.tenant_address.clone()).unwrap_or_default();
    let tenant_num = stmt.tenant.as_ref().map(|t| t.tenant_number.clone()).unwrap_or_default();
    let subject = format!("Nebenkostenabrechnung {} - {}", year, stmt.unit.label);
    letterhead(&mut ctx, prop, &tenant_name, &tenant_addr, &tenant_num, &subject);
    render_statement_body(&mut ctx, &doc, prop, stmt, year);

    let mut buffer = Vec::new();
    doc.save(&mut BufWriter::new(Cursor::new(&mut buffer)))?;
    Ok(buffer)
}

pub fn generate_overview_pdf_bytes(
    prop: &Property,
    statements: &[Statement],
    year: i32,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    // Wir rufen die existierende Funktion auf, aber mit einem temporären Pfad
    // und lesen die Datei danach ein. (Einfacher als die ganze Funktion zu duplizieren.)
    let temp = temp_pdf_path(&format!("ov_archive_{}", year));
    generate_overview_pdf(&temp, prop, statements, year)?;
    let bytes = std::fs::read(&temp)?;
    let _ = std::fs::remove_file(&temp);
    Ok(bytes)
}

// ===========================================================================
// Vorauszahlungs-Anpassung (§ 560 Abs. 4 BGB) und Prüfprotokoll
// ===========================================================================

pub fn generate_prepayment_pdf(
    path: &str,
    prop: &Property,
    stmt: &Statement,
    year: i32,
    old_monthly_cents: i64,
    new_monthly_cents: i64,
    effective_display: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let (doc, page_idx, layer_idx, f, fb) = make_doc();
    let mut ctx = Ctx::new(&doc, &f, &fb, page_idx, layer_idx);

    let tenant_name = stmt.tenant.as_ref().map(|t| t.tenant_name.clone()).unwrap_or_else(|| "-".into());
    let tenant_addr = stmt.tenant.as_ref().map(|t| t.tenant_address.clone()).unwrap_or_default();
    let tenant_num = stmt.tenant.as_ref().map(|t| t.tenant_number.clone()).unwrap_or_default();
    let subject = format!("Anpassung der Nebenkosten-Vorauszahlung ab {}", effective_display);
    letterhead(&mut ctx, prop, &tenant_name, &tenant_addr, &tenant_num, &subject);

    ctx.paragraph(&doc, "Sehr geehrte Damen und Herren,", FONT_H, 80, false);
    ctx.nl(3.0);

    let saldo = if stmt.balance_cents > 0 {
        format!("Sie schließt mit einer Nachzahlung von {} ab.", eur(stmt.balance_cents))
    } else if stmt.balance_cents < 0 {
        format!("Sie schließt mit einem Guthaben von {} ab.", eur(stmt.balance_cents.abs()))
    } else {
        "Sie schließt ausgeglichen ab.".to_string()
    };
    ctx.paragraph(
        &doc,
        &format!(
            "für die Wohnung {} haben wir die Nebenkostenabrechnung {} erstellt. {}",
            stmt.unit.label, year, saldo
        ),
        FONT_H, 80, false,
    );
    ctx.nl(3.0);

    ctx.paragraph(
        &doc,
        &format!(
            "Auf Grundlage dieser Abrechnung passen wir Ihre monatliche Vorauszahlung für die Betriebskosten \
             ab dem {} auf {} an (bisher {}).",
            effective_display, eur(new_monthly_cents), eur(old_monthly_cents)
        ),
        FONT_H, 80, false,
    );
    ctx.nl(4.0);

    ctx.need(&doc, 16.0);
    ctx.text_at("Vorauszahlung", FONT_H_B, LEFT, ctx.y, true);
    ctx.text_at("bisher", FONT_H_B, 130.0, ctx.y, true);
    ctx.text_at("neu", FONT_H_B, 165.0, ctx.y, true);
    ctx.nl(5.0);
    ctx.hr(&doc);
    ctx.text_at("je Monat", FONT_H, LEFT, ctx.y, false);
    ctx.text_at(&eur(old_monthly_cents), FONT_H, 130.0, ctx.y, false);
    ctx.text_at(&eur(new_monthly_cents), FONT_H, 165.0, ctx.y, false);
    ctx.nl(5.0);
    ctx.text_at("je Jahr", FONT_H, LEFT, ctx.y, false);
    ctx.text_at(&eur(old_monthly_cents * 12), FONT_H, 130.0, ctx.y, false);
    ctx.text_at(&eur(new_monthly_cents * 12), FONT_H, 165.0, ctx.y, false);
    ctx.nl(4.0);
    ctx.hr(&doc);
    ctx.nl(4.0);

    ctx.paragraph(
        &doc,
        "Die neue Vorauszahlung ist ab dem genannten Zeitpunkt zusammen mit der Miete zu zahlen. \
         Bitte passen Sie gegebenenfalls Ihren Dauerauftrag an.",
        FONT_H, 80, false,
    );
    ctx.nl(2.0);
    ctx.paragraph(
        &doc,
        "Diese Mitteilung erfolgt in Textform und beruht auf der Abrechnung für das genannte Jahr.",
        FONT_H, 80, false,
    );
    ctx.nl(3.0);
    ctx.paragraph(&doc, "Für Rückfragen stehen wir Ihnen gerne zur Verfügung.", FONT_H, 80, false);
    ctx.nl(6.0);
    ctx.paragraph(&doc, "Mit freundlichen Grüßen", FONT_H, 80, false);
    ctx.nl(9.0);
    if !prop.landlord_name.trim().is_empty() {
        ctx.text_at(&prop.landlord_name, FONT_H, LEFT, ctx.y, false);
    }

    let mut file = BufWriter::new(File::create(path)?);
    doc.save(&mut file)?;
    Ok(())
}

/// Prüfprotokoll als Datei speichern.
pub fn generate_protocol_pdf(
    path: &str,
    prop: &Property,
    year: i32,
    items: &[crate::checks::CheckItem],
    sum: &crate::checks::Summary,
) -> Result<(), Box<dyn std::error::Error>> {
    let bytes = generate_protocol_pdf_bytes(prop, year, items, sum)?;
    std::fs::write(path, bytes)?;
    Ok(())
}

/// Prüfprotokoll als Bytes (für das Jahres-ZIP).
pub fn generate_protocol_pdf_bytes(
    prop: &Property,
    year: i32,
    items: &[crate::checks::CheckItem],
    sum: &crate::checks::Summary,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let (doc, page_idx, layer_idx, f, fb) = make_doc();
    let mut ctx = Ctx::new(&doc, &f, &fb, page_idx, layer_idx);

    ctx.text_at("Prüfprotokoll zur Jahresabrechnung", 16.0, LEFT, 275.0, true);
    ctx.text_at(&format!("{} – {}", prop.name, year), 12.0, LEFT, 267.0, true);
    if !prop.address.trim().is_empty() {
        ctx.text_at(&prop.address, 9.5, LEFT, 261.0, false);
    }
    ctx.text_at(
        &format!("Erstellt am {}", chrono::Local::now().format("%d.%m.%Y %H:%M")),
        9.5, LEFT, 255.0, false,
    );
    ctx.y = 246.0;
    ctx.hr(&doc);
    ctx.nl(2.0);

    let rows: Vec<(&str, String)> = vec![
        ("Einheiten", format!("{}", sum.units)),
        ("Belegte Einheiten", format!("{}", sum.occupied)),
        ("Mieterperioden im Jahr", format!("{}", sum.tenants)),
        ("Gesamtkosten (Objekt)", eur(sum.total_costs_cents)),
        ("Vorauszahlungen (Mieter)", eur(sum.prepayments_cents)),
        ("Saldo (Nachzahlung positiv)", eur(sum.balance_cents)),
        ("Belege", format!("{}", sum.receipts)),
    ];
    for (k, v) in rows {
        ctx.need(&doc, 6.0);
        ctx.text_at(k, 9.5, LEFT, ctx.y, false);
        ctx.text_at(&v, 9.5, 130.0, ctx.y, true);
        ctx.nl(5.0);
    }
    ctx.nl(4.0);
    ctx.hr(&doc);
    ctx.nl(3.0);

    ctx.text_at("Prüfpunkte", 11.0, LEFT, ctx.y, true);
    ctx.nl(7.0);
    for it in items {
        ctx.need(&doc, 16.0);
        let mark = if it.ok {
            "[ OK ]"
        } else if it.required {
            "[FEHLT]"
        } else {
            "[offen]"
        };
        ctx.text_at(mark, 9.0, LEFT, ctx.y, true);
        ctx.text_at(&it.label, 9.5, LEFT + 18.0, ctx.y, true);
        ctx.nl(4.6);
        for line in wrap_text(&it.detail, 76) {
            ctx.need(&doc, 4.0);
            ctx.text_at(&line, 8.5, LEFT + 18.0, ctx.y, false);
            ctx.nl(3.8);
        }
        ctx.nl(2.0);
    }

    ctx.need(&doc, 24.0);
    ctx.hr(&doc);
    ctx.nl(2.0);
    let open = crate::checks::Summary::open_required(items);
    let ergebnis = if open == 0 {
        "Ergebnis: Alle Pflichtpunkte erfüllt.".to_string()
    } else {
        format!("Ergebnis: {} Pflichtpunkt(e) noch offen.", open)
    };
    ctx.text_at(&ergebnis, 10.5, LEFT, ctx.y, true);
    ctx.nl(9.0);
    ctx.paragraph(
        &doc,
        "Dieses Protokoll wurde automatisch aus den erfassten Daten erstellt. Es dokumentiert die \
         Prüfung, ersetzt aber keine Rechtsberatung.",
        8.0, 100, false,
    );

    let mut buffer = Vec::new();
    doc.save(&mut BufWriter::new(Cursor::new(&mut buffer)))?;
    Ok(buffer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn tmp_db() -> Db {
        let name = format!("nk_pdf_{}_{}.db", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let p = std::env::temp_dir().join(name);
        Db::open(p.to_str().unwrap()).unwrap()
    }

    fn aufbau(db: &Db) -> (i64, i64) {
        let pid: i64 = db.conn.query_row(
            "INSERT INTO property (name, address, total_area, landlord_name, landlord_address,
                landlord_iban, landlord_bank)
             VALUES ('Haus Wallesau','Marktstraße 12, 91235 Wallesau',100,'Klaus Eckstein',
                'Lindenweg 4, 91235 Wallesau','DE89 3704 0044 0532 0130 00','Commerzbank')
             RETURNING id", [], |r| r.get(0)).unwrap();
        let uid: i64 = db.conn.query_row(
            "INSERT INTO unit (property_id, label, area) VALUES (?1,'Whg. 1 EG', 50) RETURNING id",
            rusqlite::params![pid], |r| r.get(0)).unwrap();
        db.conn.execute(
            "INSERT INTO tenant_period (unit_id, tenant_name, lease_start, persons, tenant_address)
             VALUES (?1,'Familie Brandl','2020-03-01',4,'Marktstraße 12, 91235 Wallesau')",
            rusqlite::params![uid]).unwrap();
        let cid: i64 = db.conn.query_row(
            "INSERT INTO cost_type (name, allocation_key) VALUES ('Grundsteuer','area') RETURNING id",
            [], |r| r.get(0)).unwrap();
        db.set_cost_entry(pid, cid, 2025, 120000).unwrap();
        db.set_prepayment(uid, 2025, 100000).unwrap();
        (pid, cid)
    }

    /// Teilabrechnung bei Mieterwechsel: fuer jeden Mieter entsteht ein PDF
    /// (mit Abrechnungszeitraum) und die Uebersicht listet beide Zeilen.
    #[test]
    fn teilabrechnung_bei_mieterwechsel_erzeugt_pdfs() {
        let db = tmp_db();
        let (pid, _) = aufbau(&db);
        let props = db.list_properties().unwrap();
        let prop = props.iter().find(|p| p.id == pid).unwrap();
        let uid: i64 = db.conn.query_row(
            "SELECT id FROM unit WHERE property_id = ?1", rusqlite::params![pid],
            |r| r.get(0)).unwrap();
        // Altmieter zieht zum 30.06. aus, ab 01.07. wohnt der neue Mieter
        db.conn.execute(
            "UPDATE tenant_period SET lease_end='2025-06-30' WHERE unit_id=?1",
            rusqlite::params![uid]).unwrap();
        db.conn.execute(
            "INSERT INTO tenant_period (unit_id, tenant_name, lease_start, persons)
             VALUES (?1,'Neumieter','2025-07-01',2)",
            rusqlite::params![uid]).unwrap();

        let stmts = crate::calc::calculate(&db, pid, 2025);
        assert_eq!(stmts.len(), 2);
        for (i, stmt) in stmts.iter().enumerate() {
            let p = std::env::temp_dir().join(format!("nk_teil_{}_{}.pdf", std::process::id(), i));
            generate_tenant_pdf(p.to_str().unwrap(), prop, stmt, 2025).unwrap();
            let bytes = std::fs::read(&p).unwrap();
            assert!(bytes.starts_with(b"%PDF"));
            assert!(bytes.len() > 2000);
            let _ = std::fs::remove_file(&p);
        }

        let p3 = std::env::temp_dir().join(format!("nk_teil_ueber_{}.pdf", std::process::id()));
        generate_overview_pdf(p3.to_str().unwrap(), prop, &stmts, 2025).unwrap();
        let bytes = std::fs::read(&p3).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
        let _ = std::fs::remove_file(&p3);
    }

    #[test]
    fn vorauszahlungsschreiben_und_pruefprotokoll_entstehen() {
        let db = tmp_db();
        let (pid, _) = aufbau(&db);
        let props = db.list_properties().unwrap();
        let prop = props.iter().find(|p| p.id == pid).unwrap();
        let stmts = crate::calc::calculate(&db, pid, 2025);
        let stmt = stmts.iter().find(|s| !s.vacant).expect("Mieter");

        let p1 = std::env::temp_dir().join(format!("nk_vz_{}.pdf", std::process::id()));
        generate_prepayment_pdf(p1.to_str().unwrap(), prop, stmt, 2025, 8333, 10000, "01.01.2026").unwrap();
        let bytes = std::fs::read(&p1).unwrap();
        assert!(bytes.starts_with(b"%PDF"), "kein PDF: {:?}", &bytes[..8.min(bytes.len())]);
        assert!(bytes.len() > 2000);

        let (items, sum) = crate::checks::run(&db, pid, 2025);
        let p2 = std::env::temp_dir().join(format!("nk_proto_{}.pdf", std::process::id()));
        generate_protocol_pdf(p2.to_str().unwrap(), prop, 2025, &items, &sum).unwrap();
        let bytes = std::fs::read(&p2).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
        assert!(bytes.len() > 2000);

        let _ = std::fs::remove_file(&p1);
        let _ = std::fs::remove_file(&p2);
    }
}
