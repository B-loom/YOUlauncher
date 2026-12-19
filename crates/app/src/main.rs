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
            // No Windows title bar: the launcher draws its own (app.rs `title_bar`), in its theme.
            .with_decorations(false)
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

/// YOUlauncher's logo (`assets/icons`, made by `packaging/make-icons.py`): the window's and the
/// task bar's icon, and the one in the top bar.
pub const LOGO_PNG: &[u8] = include_bytes!("../../../assets/icons/youlauncher-128.png");

/// The window icon: the logo.
fn window_icon() -> egui::IconData {
    let image = image::load_from_memory(LOGO_PNG).expect("the logo is a PNG").into_rgba8();
    let (width, height) = image.dimensions();
    egui::IconData { rgba: image.into_raw(), width, height }
}
