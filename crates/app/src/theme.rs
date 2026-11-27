//! YOUlauncher's look: a dark, slightly blue night with a violet-to-cyan accent, soft depth
//! (thin borders, faint shadows) and rounded corners. Fonts come from the system (Segoe UI on
//! Windows) so nothing is bundled; egui's own fonts stay as fallback for symbols.

use eframe::egui::{
    self, epaint::Shadow, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Rect,
    RichText, Stroke, StrokeKind, TextStyle, Vec2,
};

pub const BG: Color32 = Color32::from_rgb(10, 12, 18);
pub const SIDEBAR: Color32 = Color32::from_rgb(14, 17, 25);
pub const CARD: Color32 = Color32::from_rgb(21, 25, 36);
pub const CARD_HOVER: Color32 = Color32::from_rgb(27, 32, 46);
pub const FIELD: Color32 = Color32::from_rgb(12, 15, 22);
pub const BORDER: Color32 = Color32::from_rgb(36, 42, 58);
pub const TEXT: Color32 = Color32::from_rgb(230, 234, 242);
pub const MUTED: Color32 = Color32::from_rgb(138, 147, 166);
pub const ACCENT: Color32 = Color32::from_rgb(124, 92, 255);
pub const ACCENT2: Color32 = Color32::from_rgb(0, 200, 255);
pub const SUCCESS: Color32 = Color32::from_rgb(46, 212, 122);
pub const WARNING: Color32 = Color32::from_rgb(255, 176, 32);
pub const DANGER: Color32 = Color32::from_rgb(255, 84, 112);

pub const RADIUS: u8 = 10;

pub fn install(ctx: &egui::Context) {
    install_fonts(ctx);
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
        *v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = CARD;
        v.extreme_bg_color = FIELD;
        v.faint_bg_color = Color32::from_rgb(17, 20, 29);
        v.code_bg_color = FIELD;
        v.window_stroke = Stroke::new(1.0_f32, BORDER);
        v.window_corner_radius = CornerRadius::same(14);
        v.window_shadow = Shadow { offset: [0, 10], blur: 30, spread: 0, color: Color32::from_black_alpha(140) };
        v.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(120) };
        v.menu_corner_radius = CornerRadius::same(RADIUS);
        v.selection.bg_fill = ACCENT.linear_multiply(0.55);
        v.selection.stroke = Stroke::new(1.0_f32, TEXT);
        v.hyperlink_color = ACCENT2;
        let radius = CornerRadius::same(8);
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = radius;
        }
        v.widgets.noninteractive.bg_fill = CARD;
        v.widgets.noninteractive.weak_bg_fill = CARD;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
        v.widgets.inactive.bg_fill = Color32::from_rgb(30, 36, 51);
        v.widgets.inactive.weak_bg_fill = Color32::from_rgb(30, 36, 51);
        v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
        v.widgets.hovered.bg_fill = Color32::from_rgb(40, 47, 66);
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(40, 47, 66);
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT.linear_multiply(0.8));
        v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
        v.widgets.active.bg_fill = ACCENT.linear_multiply(0.7);
        v.widgets.active.weak_bg_fill = ACCENT.linear_multiply(0.7);
        v.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
        v.widgets.open.bg_fill = Color32::from_rgb(34, 40, 57);
        v.widgets.open.weak_bg_fill = Color32::from_rgb(34, 40, 57);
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
    RichText::new(text).font(bold(26.0)).color(TEXT)
}

pub fn section(text: impl Into<String>) -> RichText {
    RichText::new(text).font(bold(16.5)).color(TEXT)
}

pub fn muted(text: impl Into<String>) -> RichText {
    RichText::new(text).color(MUTED)
}

pub fn small(text: impl Into<String>) -> RichText {
    RichText::new(text).size(12.5).color(MUTED)
}

/// The rounded panel every block of content sits in.
pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(CornerRadius::same(RADIUS + 2))
        .inner_margin(Margin::same(16))
        .shadow(Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(60) })
}

/// A primary action: accent gradient, white bold text, lights up on hover.
pub fn primary_button(ui: &mut egui::Ui, text: &str, size: Vec2, enabled: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    let hover = ui.ctx().animate_bool(resp.id, enabled && resp.hovered());
    let radius = CornerRadius::same(RADIUS);
    let (a, b) = if enabled { (ACCENT, ACCENT2) } else { (Color32::from_rgb(52, 56, 70), Color32::from_rgb(52, 56, 70)) };
    if hover > 0.0 {
        ui.painter().rect_filled(rect.expand(3.0 * hover), CornerRadius::same(RADIUS + 3), ACCENT.linear_multiply(0.18 * hover));
    }
    gradient_rect(ui.painter(), rect, a, b, radius);
    let font = bold((size.y * 0.36).clamp(14.0, 22.0));
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, font, if enabled { Color32::WHITE } else { MUTED });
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
    ui.painter().rect_filled(rect, CornerRadius::same(3), Color32::from_rgb(32, 37, 52));
    let f = fraction.clamp(0.0, 1.0);
    if f > 0.0 {
        let fill = Rect::from_min_size(rect.min, Vec2::new((rect.width() * f).max(6.0), rect.height()));
        gradient_rect(ui.painter(), fill, ACCENT, ACCENT2, CornerRadius::same(3));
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
