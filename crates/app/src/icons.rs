//! YOUlauncher's icon set, drawn with vector strokes so every icon shares one line weight and
//! style and nothing depends on a font having the right glyph.

use std::f32::consts::{PI, TAU};

use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Home,
    Play,
    Versions,
    Mods,
    Modpacks,
    Account,
    Servers,
    Worlds,
    Download,
    Settings,
    Bell,
    Plus,
    Folder,
    Trash,
    Refresh,
    Star,
}

/// Paints `icon` inside `rect` (a square works best).
pub fn paint(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height());
    let c = rect.center();
    let w = (s * 0.085).max(1.4);
    let stroke = Stroke::new(w, color);
    // Coordinates in a 24×24 box centred on the rect.
    let p = |x: f32, y: f32| Pos2::new(c.x + (x - 12.0) * s / 24.0, c.y + (y - 12.0) * s / 24.0);
    let line = |pts: &[Pos2]| Shape::line(pts.to_vec(), stroke);
    let closed = |pts: Vec<Pos2>| Shape::closed_line(pts, stroke);
    let r = |v: f32| v * s / 24.0;
    let shapes: Vec<Shape> = match icon {
        Icon::Home => vec![
            line(&[p(3.0, 11.0), p(12.0, 3.5), p(21.0, 11.0)]),
            line(&[p(5.5, 9.5), p(5.5, 20.0), p(18.5, 20.0), p(18.5, 9.5)]),
            line(&[p(10.0, 20.0), p(10.0, 14.0), p(14.0, 14.0), p(14.0, 20.0)]),
        ],
        Icon::Play => vec![Shape::convex_polygon(vec![p(7.0, 4.5), p(19.5, 12.0), p(7.0, 19.5)], color, Stroke::NONE)],
        Icon::Versions => vec![
            closed(vec![p(12.0, 3.0), p(21.0, 7.5), p(12.0, 12.0), p(3.0, 7.5)]),
            line(&[p(3.0, 12.0), p(12.0, 16.5), p(21.0, 12.0)]),
            line(&[p(3.0, 16.5), p(12.0, 21.0), p(21.0, 16.5)]),
        ],
        Icon::Mods => vec![
            closed(vec![p(12.0, 2.5), p(20.5, 7.0), p(20.5, 17.0), p(12.0, 21.5), p(3.5, 17.0), p(3.5, 7.0)]),
            line(&[p(3.5, 7.0), p(12.0, 11.5), p(20.5, 7.0)]),
            line(&[p(12.0, 11.5), p(12.0, 21.5)]),
        ],
        Icon::Modpacks => vec![
            closed(vec![p(3.0, 8.0), p(21.0, 8.0), p(21.0, 20.0), p(3.0, 20.0)]),
            line(&[p(5.0, 8.0), p(7.0, 4.0), p(17.0, 4.0), p(19.0, 8.0)]),
            line(&[p(9.5, 12.5), p(14.5, 12.5)]),
        ],
        Icon::Account => vec![
            Shape::circle_stroke(p(12.0, 8.0), r(4.0), stroke),
            arc(p(12.0, 21.5), r(8.0), PI, TAU, stroke),
        ],
        Icon::Servers => vec![
            Shape::rect_stroke(Rect::from_min_max(p(3.5, 4.0), p(20.5, 10.5)), r(2.0), stroke, egui::StrokeKind::Middle),
            Shape::rect_stroke(Rect::from_min_max(p(3.5, 13.5), p(20.5, 20.0)), r(2.0), stroke, egui::StrokeKind::Middle),
            Shape::circle_filled(p(7.0, 7.25), r(1.1), color),
            Shape::circle_filled(p(7.0, 16.75), r(1.1), color),
        ],
        Icon::Worlds => vec![
            Shape::rect_stroke(Rect::from_min_max(p(3.0, 4.5), p(21.0, 19.5)), r(2.5), stroke, egui::StrokeKind::Middle),
            line(&[p(3.5, 17.0), p(9.0, 11.0), p(13.0, 15.0), p(16.0, 12.5), p(20.5, 16.5)]),
            Shape::circle_filled(p(16.0, 8.5), r(1.6), color),
        ],
        Icon::Download => vec![
            line(&[p(12.0, 3.5), p(12.0, 15.0)]),
            line(&[p(7.0, 10.5), p(12.0, 15.5), p(17.0, 10.5)]),
            line(&[p(4.0, 17.0), p(4.0, 20.0), p(20.0, 20.0), p(20.0, 17.0)]),
        ],
        Icon::Settings => {
            let mut v = vec![Shape::circle_stroke(c, r(3.2), stroke), Shape::circle_stroke(c, r(7.0), stroke)];
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                let d = Vec2::angled(a);
                v.push(Shape::line_segment([c + d * r(7.0), c + d * r(9.8)], Stroke::new(w * 1.6, color)));
            }
            v
        }
        Icon::Bell => vec![
            line(&[p(5.0, 17.0), p(6.5, 15.0), p(6.5, 10.5)]),
            arc(p(12.0, 10.5), r(5.5), PI, TAU, stroke),
            line(&[p(17.5, 10.5), p(17.5, 15.0), p(19.0, 17.0), p(5.0, 17.0)]),
            line(&[p(10.0, 20.0), p(14.0, 20.0)]),
        ],
        Icon::Plus => vec![line(&[p(12.0, 5.0), p(12.0, 19.0)]), line(&[p(5.0, 12.0), p(19.0, 12.0)])],
        Icon::Folder => vec![closed(vec![p(3.0, 6.0), p(9.5, 6.0), p(11.5, 8.0), p(21.0, 8.0), p(21.0, 19.0), p(3.0, 19.0)])],
        Icon::Trash => vec![
            line(&[p(4.0, 6.5), p(20.0, 6.5)]),
            line(&[p(9.0, 6.5), p(9.5, 3.5), p(14.5, 3.5), p(15.0, 6.5)]),
            line(&[p(6.0, 6.5), p(7.0, 20.5), p(17.0, 20.5), p(18.0, 6.5)]),
        ],
        Icon::Refresh => vec![
            arc(c, r(7.5), -PI * 0.25, PI * 1.35, stroke),
            line(&[p(17.0, 3.5), p(17.4, 7.0), p(14.0, 7.6)]),
        ],
        Icon::Star => {
            let pts: Vec<Pos2> = (0..10)
                .map(|i| {
                    let a = -PI / 2.0 + i as f32 * PI / 5.0;
                    let rad = if i % 2 == 0 { r(9.0) } else { r(3.8) };
                    c + Vec2::angled(a) * rad
                })
                .collect();
            vec![closed(pts)]
        }
    };
    painter.extend(shapes);
}

fn arc(center: Pos2, radius: f32, from: f32, to: f32, stroke: Stroke) -> Shape {
    let steps = 24;
    let pts = (0..=steps)
        .map(|i| {
            let a = from + (to - from) * i as f32 / steps as f32;
            center + Vec2::angled(a) * radius
        })
        .collect();
    Shape::line(pts, stroke)
}

/// A square icon button with a hover background. Returns the response.
pub fn button(ui: &mut egui::Ui, icon: Icon, tooltip: &str) -> egui::Response {
    let size = Vec2::splat(32.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let hover = ui.ctx().animate_bool(resp.id, resp.hovered());
    if hover > 0.0 {
        ui.painter().rect_filled(rect, 8.0, Color32::from_white_alpha((14.0 * hover) as u8));
    }
    let color = crate::theme::lerp_color(crate::theme::MUTED, crate::theme::TEXT, hover);
    paint(ui.painter(), rect.shrink(8.0), icon, color);
    resp.on_hover_text(tooltip).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A text button with a leading icon.
pub fn text_button(ui: &mut egui::Ui, icon: Icon, text: &str) -> egui::Response {
    let font = egui::FontId::proportional(14.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, crate::theme::TEXT);
    let size = Vec2::new(galley.size().x + 46.0, 34.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let hover = ui.ctx().animate_bool(resp.id, resp.hovered());
    let fill = crate::theme::lerp_color(Color32::from_rgb(30, 36, 51), Color32::from_rgb(42, 49, 68), hover);
    ui.painter().rect(rect, 8.0, fill, Stroke::new(1.0_f32, crate::theme::BORDER), egui::StrokeKind::Inside);
    let icon_rect = Rect::from_center_size(Pos2::new(rect.left() + 19.0, rect.center().y), Vec2::splat(16.0));
    paint(ui.painter(), icon_rect, icon, crate::theme::TEXT);
    ui.painter().galley(Pos2::new(rect.left() + 34.0, rect.center().y - galley.size().y / 2.0), galley, crate::theme::TEXT);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
