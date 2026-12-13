//! The Horizon engine section (Settings page): installed builds, their preparation state,
//! importing a build compiled from Horizon's sources, and the builds published on GitHub.

use eframe::egui::{self, Align, Layout, RichText};
use youlauncher_core::horizon::{self, Build, Release};

use crate::app::{App, Level, Page};
use crate::theme::{self, ACCENT2, MUTED};

#[derive(Default)]
pub struct State {
    releases: Option<Result<Vec<Release>, String>>,
    checking: bool,
    /// Build id → prepared, refreshed on demand (running --check is not free).
    prepared: std::collections::HashMap<String, bool>,
}

pub fn section(app: &mut App, ui: &mut egui::Ui) {
    let builds = horizon::list(&app.core);
    theme::card().stroke(egui::Stroke::new(1.0_f32, theme::SUCCESS().linear_multiply(0.5))).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(theme::section(crate::i18n::t("Moteur Rust YOUlauncher — Minecraft en Rust natif")));
            theme::badge(ui, crate::i18n::t("Sans JVM pendant le jeu"), theme::SUCCESS());
        });
        ui.label(theme::small(
            crate::i18n::t("Minecraft: Java Edition 26.3 réécrit en Rust (moteur YOUlauncher, LGPL). Ses ressources sont préparées une fois depuis ta propre copie de Minecraft 26.3 (le générateur de données de Mojang tourne sur Java pour cette étape seulement), puis le jeu tourne nativement."),
        ));
        ui.add_space(8.0);
        if builds.is_empty() {
            ui.label(theme::muted(crate::i18n::t("Aucun moteur Rust installé.")));
        }
        for b in &builds {
            ui.push_id(&b.id, |ui| build_row(app, ui, b));
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button(crate::i18n::t("Importer un moteur (dossier)…")).on_hover_text("Un dossier avec youlauncher-game, youlauncher-prepare, research-lock.json et exporters\\").clicked() {
                import(app);
            }
            if ui.add_enabled(!app.horizon.checking, egui::Button::new(crate::i18n::t("Builds publiés (GitHub)"))).clicked() {
                check_releases(app);
            }
            if app.horizon.checking {
                ui.spinner();
            }
            if !builds.is_empty() && ui.button(RichText::new(crate::i18n::t("Créer une instance Rust")).strong()).clicked() {
                crate::pages::play::open_new(app, Some(&builds[0].minecraft));
                if let Some(n) = app.play.new.as_mut() {
                    n.horizon = builds[0].id.clone();
                }
                app.go(Page::Play);
            }
        });
        match app.horizon.releases.clone() {
            Some(Err(e)) => {
                ui.label(RichText::new(e).color(theme::WARNING()).size(12.5));
            }
            Some(Ok(list)) if list.is_empty() => {
                ui.label(theme::small(crate::i18n::t("Aucun build de jeu Windows x64 publié.")));
            }
            Some(Ok(list)) => {
                for r in list.iter().take(8) {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&r.tag).strong());
                        theme::badge(ui, if r.prerelease { crate::i18n::t("Pré-version") } else { "Version" }, if r.prerelease { theme::WARNING() } else { theme::SUCCESS() });
                        ui.label(theme::small(theme::iso_day(&r.published)));
                        if ui.small_button("Installer").clicked() {
                            let r = r.clone();
                            let tag = r.tag.clone();
                            app.job(
                                format!("Moteur 26.3 {tag}"),
                                None,
                                move |core, job| async move { horizon::install_release(&core, &job, &r).await },
                                move |app, res| match res {
                                    Ok(b) => app.notify(Level::Success, format!("{} installé (SHA-256 vérifié).", b.label())),
                                    Err(e) => app.report(&format!("Moteur 26.3 {tag}"), &e),
                                },
                            );
                        }
                    });
                }
            }
            None => {}
        }
    });
    ui.add_space(14.0);
}

fn build_row(app: &mut App, ui: &mut egui::Ui, b: &Build) {
    if !app.horizon.prepared.contains_key(&b.id) {
        app.horizon.prepared.insert(b.id.clone(), horizon::is_prepared(&app.core, b));
    }
    let prepared = app.horizon.prepared.get(&b.id).copied().unwrap_or(false);
    ui.horizontal(|ui| {
        ui.label(RichText::new(b.label()).font(theme::bold(14.5)));
        theme::badge(ui, &format!("Minecraft {}", b.minecraft), ACCENT2());
        if b.is_developer() {
            theme::badge(ui, crate::i18n::t("Build développeur"), MUTED()).on_hover_text("Compilé depuis les sources (engine\\). Autorise le solo sans compte.");
        }
        if prepared {
            theme::badge(ui, crate::i18n::t("Ressources prêtes"), theme::SUCCESS());
        } else {
            theme::badge(ui, crate::i18n::t("À préparer (au premier lancement)"), theme::WARNING());
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.small_button(RichText::new(crate::i18n::t("Supprimer")).color(theme::DANGER())).clicked() {
                let (id, label) = (b.id.clone(), b.label());
                app.ask(format!("Supprimer {label} ?"), crate::i18n::t("Le build et ses ressources préparées vont dans la corbeille."), crate::i18n::t("Supprimer"), move |app| {
                    match horizon::delete(&app.core, &id) {
                        Ok(()) => app.notify(Level::Success, format!("{label} supprimé.")),
                        Err(e) => app.report(crate::i18n::t("Moteur Rust"), &e),
                    }
                    app.horizon.prepared.remove(&id);
                });
            }
            if ui.small_button("Dossier").clicked() {
                let _ = youlauncher_core::paths::reveal(&b.dir(&app.core));
            }
        });
    });
}

fn import(app: &mut App) {
    let Some(dir) = rfd::FileDialog::new().set_title(crate::i18n::t("Dossier du moteur Rust")).pick_folder() else { return };
    let core = app.core.clone();
    app.job(
        crate::i18n::t("Importation du moteur Rust"),
        None,
        move |_, _| async move { tokio::task::spawn_blocking(move || horizon::import_folder(&core, &dir, None)).await? },
        |app, r| match r {
            Ok(b) => {
                app.horizon.prepared.remove(&b.id);
                app.notify(Level::Success, format!("{} importé (Minecraft {}).", b.label(), b.minecraft));
            }
            Err(e) => app.report(crate::i18n::t("Import du moteur Rust"), &e),
        },
    );
}

fn check_releases(app: &mut App) {
    app.horizon.checking = true;
    let core = app.core.clone();
    app.run(async move { horizon::releases(&core, horizon::DEFAULT_REPO).await }, |app, r| {
        app.horizon.checking = false;
        app.horizon.releases = Some(r.map_err(|e| format!("{e:#}")));
    });
}

/// Forgets cached preparation states (after a launch prepared a build).
pub fn invalidate(app: &mut App) {
    app.horizon.prepared.clear();
}
