//! YOUlauncher: a native Minecraft launcher written in Rust.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod i18n;
mod icons;
mod images;
mod pages;
mod theme;

use std::sync::Arc;

use eframe::egui;

fn main() {
    let core = match youlauncher_core::Core::new() {
        Ok(c) => c,
        Err(e) => {
            rfd::MessageDialog::new()
                .set_title("YOUlauncher")
                .set_description(format!("YOUlauncher ne peut pas démarrer :\n{e:#}"))
                .set_level(rfd::MessageLevel::Error)
                .show();
            std::process::exit(1);
        }
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("YOUlauncher")
            .with_app_id("youlauncher")
            .with_inner_size([1240.0, 780.0])
            .with_min_inner_size([980.0, 620.0])
            .with_icon(Arc::new(window_icon())),
        // Keep the window state (size, position) between runs is left to the OS; no extra file.
        ..Default::default()
    };
    // `--page <nom>` opens a page directly (handy for shortcuts).
    let args: Vec<String> = std::env::args().collect();
    let page = args
        .iter()
        .position(|a| a == "--page")
        .and_then(|i| args.get(i + 1))
        .and_then(|p| app::Page::from_arg(p))
        .unwrap_or(app::Page::Home);
    let result = eframe::run_native("YOUlauncher", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, core, page)))));
    if let Err(e) = result {
        rfd::MessageDialog::new()
            .set_title("YOUlauncher")
            .set_description(format!("Erreur de l'interface graphique (OpenGL 2+ requis) :\n{e}"))
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
}

/// The window icon, drawn at start: the faceted "Y" on the accent gradient.
fn window_icon() -> egui::IconData {
    let size = 64u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let (a, b) = ([124.0, 92.0, 255.0], [0.0, 200.0, 255.0]);
    let radius = 14.0f32;
    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // Rounded square mask.
            let dx = (radius - fx).max(fx - (size as f32 - radius)).max(0.0);
            let dy = (radius - fy).max(fy - (size as f32 - radius)).max(0.0);
            let inside = (dx * dx + dy * dy).sqrt() <= radius;
            if !inside {
                continue;
            }
            let t = (fx + fy) / (2.0 * size as f32);
            let i = ((y * size + x) * 4) as usize;
            for c in 0..3 {
                rgba[i + c] = (a[c] + (b[c] - a[c]) * t) as u8;
            }
            rgba[i + 3] = 255;
            // The Y: two arms to the centre, a stem below.
            let c = size as f32 / 2.0;
            let on_arm = |x0: f32, y0: f32| {
                let (vx, vy) = (c - x0, c - y0);
                let len2 = vx * vx + vy * vy;
                let t = (((fx - x0) * vx + (fy - y0) * vy) / len2).clamp(0.0, 1.0);
                let (px, py) = (x0 + vx * t, y0 + vy * t);
                ((fx - px).powi(2) + (fy - py).powi(2)).sqrt() < 4.2
            };
            let stem = (fx - c).abs() < 4.2 && fy >= c && fy <= c + 18.0;
            if on_arm(c - 15.0, c - 17.0) || on_arm(c + 15.0, c - 17.0) || stem {
                rgba[i] = 255;
                rgba[i + 1] = 255;
                rgba[i + 2] = 255;
            }
        }
    }
    egui::IconData { rgba, width: size, height: size }
}
