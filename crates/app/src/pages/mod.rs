//! One module per sidebar page. Each owns its `State` (kept in `App`) and a `show` function.

pub mod accounts;
pub mod changelog;
pub mod downloads;
pub mod home;
pub mod horizon;
pub mod mods;
pub mod play;
pub mod servers;
pub mod settings;
pub mod setup;
pub mod tutorial;
pub mod versions;
pub mod worlds;

use eframe::egui;
use youlauncher_core::instance::Instance;

/// A combo box choosing an instance id among `instances` that pass `filter`.
/// Keeps `selected` valid: an unknown id falls back to the first match.
pub fn instance_picker(ui: &mut egui::Ui, id: &str, instances: &[Instance], selected: &mut Option<String>, filter: impl Fn(&Instance) -> bool) {
    let choices: Vec<&Instance> = instances.iter().filter(|i| filter(i)).collect();
    if selected.as_ref().is_none_or(|s| !choices.iter().any(|i| &i.id == s)) {
        *selected = choices.first().map(|i| i.id.clone());
    }
    let text = selected
        .as_ref()
        .and_then(|s| choices.iter().find(|i| &i.id == s))
        .map(|i| format!("{}  ·  {} {}", i.name, i.shown_version(), i.loader_label()))
        .unwrap_or_else(|| crate::i18n::t("Aucune instance compatible").into());
    egui::ComboBox::from_id_salt(id).width(340.0).selected_text(text).show_ui(ui, |ui| {
        for i in &choices {
            ui.selectable_value(selected, Some(i.id.clone()), format!("{}  ·  {} {}", i.name, i.shown_version(), i.loader_label()));
        }
    });
}
