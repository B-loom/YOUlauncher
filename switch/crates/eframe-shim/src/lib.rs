//! `eframe::egui` for the Switch launcher: the PC launcher's `crates/app/src/theme.rs` and
//! `icons.rs` are compiled into it as they are (`switch/crates/youlauncher-switch/src/main.rs`),
//! so the Switch shows the same colours, fonts, buttons and icons. eframe itself (its windows,
//! winit and glutin) is not needed there: the launcher draws with egui_glow on the console's GLES.

pub use egui;
