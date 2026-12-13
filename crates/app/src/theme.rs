//! YOUlauncher's look (1.0.2): the colours of its logo (grass green, sky blue, a night navy),
//! a dark theme and a light one (`Settings::light_theme`), soft depth (thin borders, faint
//! shadows) and rounded corners. Fonts come from the system (Segoe UI on Windows) so nothing is
//! bundled; egui's own fonts stay as fallback for symbols.
//!
//! Every colour is a function of the theme in use, so a page never holds a colour of the other
//! theme: `theme::TEXT()`, `theme::CARD()`...

use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{
    self, epaint::Shadow, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Rect,
    RichText, Stroke, StrokeKind, TextStyle, Vec2,
};

/// The colours of one theme.
struct Palette {
    bg: Color32,
    sidebar: Color32,
    card: Color32,
    card_hover: Color32,
    field: Color32,
    border: Color32,
    text: Color32,
    muted: Color32,
    /// A button at rest, hovered.
    widget: Color32,
    widget_hover: Color32,
    /// The empty part of a progress bar, a disabled button.
    track: Color32,
    accent: Color32,
    accent2: Color32,
    success: Color32,
    warning: Color32,
    danger: Color32,
    shadow: u8,
}

const DARK: Palette = Palette {
    bg: Color32::from_rgb(13, 17, 26),
    sidebar: Color32::from_rgb(17, 22, 33),
    card: Color32::from_rgb(23, 29, 43),
    card_hover: Color32::from_rgb(29, 37, 54),
    field: Color32::from_rgb(12, 16, 24),
    border: Color32::from_rgb(37, 46, 65),
    text: Color32::from_rgb(232, 236, 243),
    muted: Color32::from_rgb(139, 150, 170),
    widget: Color32::from_rgb(31, 39, 57),
    widget_hover: Color32::from_rgb(41, 51, 73),
    track: Color32::from_rgb(34, 42, 60),
    accent: Color32::from_rgb(76, 182, 92),
    accent2: Color32::from_rgb(52, 152, 230),
    success: Color32::from_rgb(56, 205, 120),
    warning: Color32::from_rgb(255, 180, 50),
    danger: Color32::from_rgb(255, 92, 112),
    shadow: 70,
};

const LIGHT: Palette = Palette {
    bg: Color32::from_rgb(242, 244, 248),
    sidebar: Color32::from_rgb(255, 255, 255),
    card: Color32::from_rgb(255, 255, 255),
    card_hover: Color32::from_rgb(246, 248, 252),
    field: Color32::from_rgb(236, 239, 244),
    border: Color32::from_rgb(220, 225, 233),
    text: Color32::from_rgb(21, 26, 38),
    muted: Color32::from_rgb(102, 112, 130),
    widget: Color32::from_rgb(236, 239, 245),
    widget_hover: Color32::from_rgb(225, 230, 239),
    track: Color32::from_rgb(222, 227, 235),
    accent: Color32::from_rgb(46, 150, 70),
    accent2: Color32::from_rgb(28, 120, 205),
    success: Color32::from_rgb(24, 150, 80),
    warning: Color32::from_rgb(196, 120, 0),
    danger: Color32::from_rgb(210, 44, 70),
    shadow: 22,
};

static LIGHT_THEME: AtomicBool = AtomicBool::new(false);

/// Whether the light theme is in use.
pub fn is_light() -> bool {
    LIGHT_THEME.load(Ordering::Relaxed)
}

fn palette() -> &'static Palette {
    if is_light() { &LIGHT } else { &DARK }
}

macro_rules! colours {
    ($($name:ident => $field:ident),* $(,)?) => {
        $(
            #[allow(non_snake_case)]
            pub fn $name() -> Color32 {
                palette().$field
            }
        )*
    };
}

colours! {
    BG => bg,
    SIDEBAR => sidebar,
    CARD => card,
    CARD_HOVER => card_hover,
    FIELD => field,
    BORDER => border,
    TEXT => text,
    MUTED => muted,
    WIDGET => widget,
    WIDGET_HOVER => widget_hover,
    TRACK => track,
    ACCENT => accent,
    ACCENT2 => accent2,
    SUCCESS => success,
    WARNING => warning,
    DANGER => danger,
}

/// A white veil on the dark theme, a black one on the light: hover highlights.
pub fn veil(alpha: u8) -> Color32 {
    if is_light() { Color32::from_black_alpha(alpha / 2) } else { Color32::from_white_alpha(alpha) }
}

pub const RADIUS: u8 = 10;

/// Fonts and the theme (`light` or dark) for the whole interface. Called again when the player
/// switches theme.
pub fn install(ctx: &egui::Context, light: bool) {
    install_fonts(ctx);
    apply(ctx, light);
}

/// The theme's colours on every egui widget.
pub fn apply(ctx: &egui::Context, light: bool) {
    LIGHT_THEME.store(light, Ordering::Relaxed);
    let p = palette();
    ctx.style_mut(|style| {
        style.text_styles = [
            (TextStyle::Small, FontId::proportional(12.0)),
            (TextStyle::Body, FontId::proportional(14.5)),
            (TextStyle::Button, FontId::proportional(14.5)),
            (TextStyle::Heading, FontId::proportional(24.0)),
            (TextStyle::Monospace, FontId::monospace(13.0)),
        ]
        .into();
        let s = &mut style.spacing;
        s.item_spacing = Vec2::new(10.0, 8.0);
        s.button_padding = Vec2::new(14.0, 7.0);
        s.interact_size.y = 32.0;
        s.window_margin = Margin::same(18);
        s.scroll.bar_width = 8.0;
        s.slider_width = 220.0;

        let v = &mut style.visuals;
        *v = if light { egui::Visuals::light() } else { egui::Visuals::dark() };
        v.panel_fill = p.bg;
        v.window_fill = p.card;
        v.extreme_bg_color = p.field;
        v.faint_bg_color = p.card_hover;
        v.code_bg_color = p.field;
        v.window_stroke = Stroke::new(1.0_f32, p.border);
        v.window_corner_radius = CornerRadius::same(16);
        v.window_shadow = Shadow { offset: [0, 10], blur: 30, spread: 0, color: Color32::from_black_alpha(p.shadow * 2) };
        v.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(p.shadow + 30) };
        v.menu_corner_radius = CornerRadius::same(RADIUS);
        v.selection.bg_fill = p.accent.linear_multiply(if light { 0.35 } else { 0.55 });
        v.selection.stroke = Stroke::new(1.0_f32, p.text);
        v.hyperlink_color = p.accent2;
        v.override_text_color = None;
        let radius = CornerRadius::same(8);
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = radius;
        }
        v.widgets.noninteractive.bg_fill = p.card;
        v.widgets.noninteractive.weak_bg_fill = p.card;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
        v.widgets.inactive.bg_fill = p.widget;
        v.widgets.inactive.weak_bg_fill = p.widget;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
        v.widgets.hovered.bg_fill = p.widget_hover;
        v.widgets.hovered.weak_bg_fill = p.widget_hover;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent.linear_multiply(0.8));
        v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
        v.widgets.active.bg_fill = p.accent.linear_multiply(0.7);
        v.widgets.active.weak_bg_fill = p.accent.linear_multiply(0.7);
        v.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
        // Also egui's "strong" text colour (`RichText::strong`), so the text colour in both themes.
        v.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text);
        v.widgets.open.bg_fill = p.widget_hover;
        v.widgets.open.weak_bg_fill = p.widget_hover;
    });
}


fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let dir = std::env::var_os("WINDIR").map(|w| std::path::PathBuf::from(w).join("Fonts"));
    let load = |name: &str| -> Option<Vec<u8>> { std::fs::read(dir.as_ref()?.join(name)).ok() };
    if let Some(bytes) = load("segoeui.ttf") {
        fonts.font_data.insert("segoe".into(), FontData::from_owned(bytes).into());
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "segoe".into());
    }
    if let Some(bytes) = load("seguisb.ttf").or_else(|| load("segoeuib.ttf")) {
        fonts.font_data.insert("segoe-bold".into(), FontData::from_owned(bytes).into());
        let mut family = vec!["segoe-bold".to_string()];
        family.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
        fonts.families.insert(FontFamily::Name("bold".into()), family);
    } else {
        let regular = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
        fonts.families.insert(FontFamily::Name("bold".into()), regular);
    }
    // Symbols Segoe UI lacks (✓ ▾ ▶ …), last in every family so letters keep their font.
    if let Some(bytes) = load("seguisym.ttf") {
        fonts.font_data.insert("segoe-symbol".into(), FontData::from_owned(bytes).into());
        for family in fonts.families.values_mut() {
            family.push("segoe-symbol".into());
        }
    }
    if let Some(bytes) = load("consola.ttf") {
        fonts.font_data.insert("consolas".into(), FontData::from_owned(bytes).into());
        fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "consolas".into());
    }
    ctx.set_fonts(fonts);
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn title(text: impl Into<String>) -> RichText {
    RichText::new(text).font(bold(26.0)).color(TEXT())
}

pub fn section(text: impl Into<String>) -> RichText {
    RichText::new(text).font(bold(16.5)).color(TEXT())
}

pub fn muted(text: impl Into<String>) -> RichText {
    RichText::new(text).color(MUTED())
}

pub fn small(text: impl Into<String>) -> RichText {
    RichText::new(text).size(12.5).color(MUTED())
}

/// The rounded panel every block of content sits in.
pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD())
        .stroke(Stroke::new(1.0_f32, BORDER()))
        .corner_radius(CornerRadius::same(RADIUS + 2))
        .inner_margin(Margin::same(16))
        .shadow(Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(palette().shadow) })
}

/// A primary action: accent gradient, white bold text, lights up on hover.
pub fn primary_button(ui: &mut egui::Ui, text: &str, size: Vec2, enabled: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    let hover = ui.ctx().animate_bool(resp.id, enabled && resp.hovered());
    let radius = CornerRadius::same(RADIUS);
    let (a, b) = if enabled { (ACCENT(), ACCENT2()) } else { (TRACK(), TRACK()) };
    if hover > 0.0 {
        ui.painter().rect_filled(rect.expand(3.0 * hover), CornerRadius::same(RADIUS + 3), ACCENT().linear_multiply(0.18 * hover));
    }
    gradient_rect(ui.painter(), rect, a, b, radius);
    let font = bold((size.y * 0.36).clamp(14.0, 22.0));
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, font, if enabled { Color32::WHITE } else { MUTED() });
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// A horizontal two-colour gradient in a rounded rectangle: egui tessellates the rounded shape
/// (anti-aliased edges included), then each vertex takes the colour of its position.
pub fn gradient_rect(painter: &egui::Painter, rect: Rect, left: Color32, right: Color32, radius: CornerRadius) {
    let mut mesh = egui::Mesh::default();
    let mut tess = egui::epaint::Tessellator::new(painter.pixels_per_point(), Default::default(), [1, 1], Vec::new());
    tess.tessellate_rect(&egui::epaint::RectShape::filled(rect, radius, Color32::WHITE), &mut mesh);
    let width = rect.width().max(1.0);
    for v in &mut mesh.vertices {
        let t = ((v.pos.x - rect.left()) / width).clamp(0.0, 1.0);
        // The tessellator fades edges by alpha; keep that coverage.
        let coverage = v.color.a() as f32 / 255.0;
        v.color = lerp_color(left, right, t).gamma_multiply(coverage);
    }
    painter.add(egui::Shape::mesh(mesh));
}
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

/// A small coloured pill with text.
pub fn badge(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(12.0), color);
    let size = galley.size() + Vec2::new(16.0, 6.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(255), color.linear_multiply(0.14), Stroke::new(1.0_f32, color.linear_multiply(0.45)), StrokeKind::Inside);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
    resp
}

/// A thin progress bar with the accent gradient.
pub fn progress(ui: &mut egui::Ui, fraction: f32, width: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 6.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(3), TRACK());
    let f = fraction.clamp(0.0, 1.0);
    if f > 0.0 {
        let fill = Rect::from_min_size(rect.min, Vec2::new((rect.width() * f).max(6.0), rect.height()));
        gradient_rect(ui.painter(), fill, ACCENT(), ACCENT2(), CornerRadius::same(3));
    }
}

/// A status dot.
pub fn dot(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.0, color);
    ui.painter().circle_filled(rect.center(), 6.0, color.linear_multiply(0.18));
}

/// "il y a 3 h"-style dates for Unix seconds.
pub fn ago(unix: i64) -> String {
    if unix <= 0 {
        return "jamais".into();
    }
    let secs = (chrono_now() - unix).max(0);
    match secs {
        0..=59 => "à l'instant".into(),
        60..=3599 => format!("il y a {} min", secs / 60),
        3600..=86_399 => format!("il y a {} h", secs / 3600),
        86_400..=2_591_999 => format!("il y a {} j", secs / 86_400),
        _ => date(unix),
    }
}

pub fn date(unix: i64) -> String {
    let days = unix.div_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!("{d:02}/{m:02}/{y}")
}

fn chrono_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Howard Hinnant's days-to-civil algorithm.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn duration(secs: u64) -> String {
    match secs {
        0..=59 => format!("{secs} s"),
        60..=3599 => format!("{} min", secs / 60),
        _ => format!("{} h {:02}", secs / 3600, (secs % 3600) / 60),
    }
}

/// "2024-06-13" to "13/06/2024".
pub fn iso_day(s: &str) -> String {
    let parts: Vec<&str> = s.get(..10).unwrap_or(s).split('-').collect();
    match parts.as_slice() {
        [y, m, d] => format!("{d}/{m}/{y}"),
        _ => s.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(date(0), "01/01/1970");
        assert_eq!(date(1_700_000_000), "14/11/2023");
        assert_eq!(iso_day("2024-06-13T10:00:00+00:00"), "13/06/2024");
    }
}
