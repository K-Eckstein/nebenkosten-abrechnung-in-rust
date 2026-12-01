use eframe::egui::{self, Color32, FontFamily, FontId, Margin, Rounding, Stroke, TextStyle, Vec2};

pub const PRIMARY: Color32 = Color32::from_rgb(59, 130, 246);
pub const PRIMARY_DARK: Color32 = Color32::from_rgb(37, 99, 235);
pub const SUCCESS: Color32 = Color32::from_rgb(34, 197, 94);
pub const DANGER: Color32 = Color32::from_rgb(239, 68, 68);
pub const WARNING: Color32 = Color32::from_rgb(245, 158, 11);

pub const MUTED: Color32 = Color32::from_rgb(148, 163, 184);
pub const BG: Color32 = Color32::from_rgb(15, 23, 42);
pub const SURFACE: Color32 = Color32::from_rgb(30, 41, 59);
pub const SURFACE_ALT: Color32 = Color32::from_rgb(51, 65, 85);
pub const BORDER: Color32 = Color32::from_rgb(71, 85, 105);
pub const TEXT: Color32 = Color32::from_rgb(241, 245, 249);

// Farben für den Hellmodus
pub const L_BG: Color32 = Color32::from_rgb(241, 245, 249);
pub const L_SURFACE: Color32 = Color32::from_rgb(255, 255, 255);
pub const L_SURFACE_ALT: Color32 = Color32::from_rgb(226, 232, 240);
pub const L_BORDER: Color32 = Color32::from_rgb(203, 213, 225);
pub const L_TEXT: Color32 = Color32::from_rgb(15, 23, 42);
pub const L_MUTED: Color32 = Color32::from_rgb(100, 116, 139);

pub fn get_visuals(dark_mode: bool) -> egui::Visuals {
    let mut visuals = if dark_mode { egui::Visuals::dark() } else { egui::Visuals::light() };

    if dark_mode {
        visuals.panel_fill = BG;
        visuals.window_fill = SURFACE;
        visuals.extreme_bg_color = Color32::from_rgb(2, 6, 23);
        visuals.faint_bg_color = SURFACE;
        visuals.override_text_color = Some(Color32::WHITE);

        visuals.widgets.noninteractive.bg_fill = SURFACE;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
        
        visuals.widgets.inactive.bg_fill = SURFACE_ALT;
        visuals.widgets.inactive.weak_bg_fill = SURFACE_ALT;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);

        visuals.widgets.hovered.bg_fill = Color32::from_rgb(71, 85, 105);
        visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(71, 85, 105);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);

        visuals.widgets.active.bg_fill = PRIMARY_DARK;
        visuals.widgets.active.weak_bg_fill = PRIMARY_DARK;
        visuals.widgets.active.bg_stroke = Stroke::new(2.0_f32, Color32::WHITE);
        visuals.widgets.active.fg_stroke = Stroke::new(2.0_f32, Color32::WHITE);
        
        visuals.widgets.open.bg_fill = SURFACE_ALT;
        visuals.widgets.open.weak_bg_fill = SURFACE_ALT;
        visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, BORDER);
        visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, TEXT);

        visuals.selection.bg_fill = PRIMARY;
        visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    } else {
        visuals.panel_fill = L_BG;
        visuals.window_fill = L_SURFACE;
        visuals.extreme_bg_color = Color32::WHITE;
        visuals.faint_bg_color = L_SURFACE;
        visuals.override_text_color = Some(L_TEXT);

        visuals.widgets.noninteractive.bg_fill = L_SURFACE;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, L_BORDER);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, L_TEXT);
        
        visuals.widgets.inactive.bg_fill = L_SURFACE;
        visuals.widgets.inactive.weak_bg_fill = L_SURFACE_ALT;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, L_BORDER);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, L_TEXT);

        visuals.widgets.hovered.bg_fill = L_SURFACE_ALT;
        visuals.widgets.hovered.weak_bg_fill = L_SURFACE_ALT;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.5_f32, L_TEXT);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, L_TEXT);

        visuals.widgets.active.bg_fill = PRIMARY;
        visuals.widgets.active.weak_bg_fill = PRIMARY;
        visuals.widgets.active.bg_stroke = Stroke::new(2.0_f32, L_TEXT);
        visuals.widgets.active.fg_stroke = Stroke::new(2.0_f32, Color32::WHITE);
        
        visuals.widgets.open.bg_fill = L_SURFACE;
        visuals.widgets.open.weak_bg_fill = L_SURFACE;
        visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, L_BORDER);
        visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, L_TEXT);

        visuals.selection.bg_fill = PRIMARY;
        visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    }

    visuals.window_rounding = Rounding::same(10.0_f32);
    visuals.menu_rounding = Rounding::same(8.0_f32);
    visuals
}

pub fn apply_style(ctx: &egui::Context, dark_mode: bool) {
    let visuals = get_visuals(dark_mode);

    let mut style = (*ctx.style()).clone();

    style.spacing.item_spacing = Vec2::new(10.0_f32, 8.0_f32);
    style.spacing.button_padding = Vec2::new(14.0_f32, 8.0_f32);
    style.spacing.interact_size = Vec2::new(80.0_f32, 28.0_f32);

    use FontFamily::Proportional;
    style.text_styles.insert(TextStyle::Heading, FontId::new(22.0_f32, Proportional));
    style.text_styles.insert(TextStyle::Body, FontId::new(14.0_f32, Proportional));
    style.text_styles.insert(TextStyle::Button, FontId::new(14.0_f32, Proportional));
    style.text_styles.insert(TextStyle::Small, FontId::new(11.0_f32, Proportional));
    style.text_styles.insert(TextStyle::Monospace, FontId::new(13.0_f32, FontFamily::Monospace));

    // WICHTIG: egui waehlt den Style anhand des SYSTEM-Themes (hell/dunkel).
    // `set_style`/`set_visuals` aendern nur den gerade aktiven Style. Beim
    // Start ist das System-Theme noch unbekannt, egui nutzt den Fallback
    // (dunkel) und die Visuals landen im dunklen Style. Meldet das Betriebs-
    // system beim ersten Frame jedoch "hell" (unter Windows/Wine oft der
    // Fall), rendert egui anschliessend mit dem unveraenderten hellen
    // Standard-Style: dunkle, fast schwarze Schrift auf den explizit dunkel
    // gefuellten Flaechen -> Text kaum lesbar. Deshalb denselben Style samt
    // dunklen Visuals (weisse Schrift) fuer BEIDE Themes setzen und das
    // dunkle Theme zusaetzlich fest vorgeben.
    style.visuals = visuals.clone();
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
    ctx.set_theme(egui::ThemePreference::Dark);

    // Fallback-Schrift: Ubuntu-Light/NotoEmoji enthalten keinen Pfeil '→'
    // und kein '▸' -> sie wuerden als leeres Kaestchen gezeichnet. Hack
    // (die Monospace-Standardschrift von egui) hat beide Zeichen und wird
    // daher als letzte Reserve fuer Proportionalschrift eingetragen.
    let mut fonts = egui::FontDefinitions::default();
    if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
        if !family.iter().any(|f| f == "Hack") {
            family.push("Hack".to_owned());
        }
    }
    ctx.set_fonts(fonts);
}

pub fn card_frame(dark_mode: bool) -> egui::Frame {
    egui::Frame::none()
        .fill(if dark_mode { SURFACE } else { L_SURFACE })
        .stroke(Stroke::new(1.0_f32, if dark_mode { BORDER } else { L_BORDER }))
        .inner_margin(Margin::same(16.0_f32))
        .rounding(Rounding::same(10.0_f32))
}

pub fn panel_frame(dark_mode: bool) -> egui::Frame {
    egui::Frame::none()
        .fill(if dark_mode { SURFACE } else { L_SURFACE })
        .inner_margin(Margin::symmetric(16.0_f32, 10.0_f32))
}

pub fn section_title(ui: &mut egui::Ui, icon: &str, title: &str, dark_mode: bool) {
    let col = if dark_mode { TEXT } else { L_TEXT };
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(icon).size(20.0_f32).color(col));
        ui.label(egui::RichText::new(title).size(17.0_f32).strong().color(col));
    });
    ui.add_space(4.0_f32);
}

pub fn primary_button(text: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(text.into()).color(Color32::WHITE).strong())
        .fill(PRIMARY)
        .rounding(Rounding::same(6.0_f32))
        .min_size(Vec2::new(0.0_f32, 30.0_f32))
}

pub fn danger_button(text: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(text.into()).color(Color32::WHITE).strong())
        .fill(DANGER)
        .rounding(Rounding::same(6.0_f32))
        .min_size(Vec2::new(0.0_f32, 30.0_f32))
}

pub fn success_button(text: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(text.into()).color(Color32::WHITE).strong())
        .fill(SUCCESS)
        .rounding(Rounding::same(6.0_f32))
        .min_size(Vec2::new(0.0_f32, 30.0_f32))
}

pub fn ghost_button(text: impl Into<String>, dark_mode: bool) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(text.into()).color(if dark_mode { TEXT } else { L_TEXT }))
        .fill(if dark_mode { SURFACE_ALT } else { L_SURFACE_ALT })
        .rounding(Rounding::same(6.0_f32))
        .min_size(Vec2::new(0.0_f32, 30.0_f32))
}

pub fn muted(text: impl Into<String>, dark_mode: bool) -> egui::RichText {
    egui::RichText::new(text.into()).color(if dark_mode { MUTED } else { L_MUTED }).size(12.0_f32)
}

pub fn nav_button(ui: &mut egui::Ui, selected: bool, icon: &str, label: &str, dark_mode: bool) -> bool {
    let text = format!("{}  {}", icon, label);
    let fill = if selected { PRIMARY } else { Color32::TRANSPARENT };
    let col = if dark_mode { Color32::WHITE } else { L_TEXT };
    
    let btn = egui::Button::new(
        egui::RichText::new(text).color(col).size(14.0_f32).strong(),
    )
    .fill(fill)
    .stroke(Stroke::NONE)
    .rounding(Rounding::same(8.0_f32))
    // 2.0: 12 Reiter muessen auch in ein kleines Fenster passen
    .min_size(Vec2::new(180.0_f32, 33.0_f32));

    ui.add(btn).clicked()
}

/// Zerlegt eine Zahleneingabe mit deutscher Schreibweise:
/// „1.234,56“ → 1234.56, „1234,56“ → 1234.56, „1.500“ → 1500,
/// „63.5“ → 63.5, „12 345,00 €“ → 12345.0. Unlesbares gibt `None`
/// zurück, damit der alte Wert stehen bleibt (kein stillen Nullen).
pub fn parse_decimal(input: &str) -> Option<f64> {
    let mut t: String = input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '€' && *c != '\u{00A0}')
        .collect();
    if t.is_empty() { return Some(0.0); }

    let has_comma = t.contains(',');
    let has_dot = t.contains('.');
    if has_comma && has_dot {
        // Deutsche Schreibweise: Punkte sind Tausendertrenner
        t = t.replace('.', "").replace(',', ".");
    } else if has_comma {
        t = t.replace(',', ".");
    } else if has_dot {
        // Nur Punkte: Tausendertrenner nur, wenn jede Gruppe dahinter genau
        // drei Ziffern hat und die Zahl nicht mit 0 beginnt ("0.500" = 0,5).
        let parts: Vec<&str> = t.split('.').collect();
        let head = parts.first().copied().unwrap_or("");
        let thousands = parts.len() > 1
            && !head.is_empty()
            && head != "0" && head != "-0"
            && parts[1..].iter().all(|p| {
                p.len() == 3 && p.chars().all(|c| c.is_ascii_digit())
            });
        if thousands { t = t.replace('.', ""); }
    }
    t.parse::<f64>().ok()
}

pub fn drag_float<'a>(value: &'a mut f64) -> egui::DragValue<'a> {
    drag_float_prec(value, 2)
}

pub fn drag_float_prec<'a>(value: &'a mut f64, decimals: usize) -> egui::DragValue<'a> {
    egui::DragValue::new(value)
        .custom_parser(|s| parse_decimal(s))
        .custom_formatter(move |n, _| {
            if n == 0.0 { return String::new(); }
            let mut s = format!("{:.*}", decimals, n);
            if s.contains('.') {
                while s.ends_with('0') && s.split('.').last().unwrap().len() > 2 {
                    s.pop();
                }
            }
            s.replace('.', ",")
        })
}

#[cfg(test)]
mod tests {
    use super::parse_decimal;

    #[test]
    fn deutsche_zahleneingaben() {
        assert_eq!(parse_decimal("1.234,56"), Some(1234.56));
        assert_eq!(parse_decimal("1234,56"), Some(1234.56));
        assert_eq!(parse_decimal("1.500"), Some(1500.0));
        assert_eq!(parse_decimal("63.5"), Some(63.5));
        assert_eq!(parse_decimal("0.500"), Some(0.5));
        assert_eq!(parse_decimal("12 345,00 €"), Some(12345.0));
        assert_eq!(parse_decimal("-1.500,25"), Some(-1500.25));
        assert_eq!(parse_decimal(""), Some(0.0));
        assert_eq!(parse_decimal("abc"), None);
        assert_eq!(parse_decimal(",,"), None);
    }
}
