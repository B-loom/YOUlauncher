//! "Versions": every version of Mojang's official manifest, with filters, install state and
//! the Install / Play / Delete actions.

use std::collections::HashMap;

use eframe::egui::{self, RichText};
use egui_extras::{Column, TableBuilder};
use youlauncher_core::download::Verify;
use youlauncher_core::instance::{self, Instance};
use youlauncher_core::{install, manifest::ManifestVersion};

use crate::app::{header, App, Level, Page};
use crate::theme::{self, ACCENT, ACCENT2, MUTED};

#[derive(Default)]
pub struct State {
    search: String,
    installed_only: bool,
    /// Java major of installed versions, read once from their JSON.
    java: HashMap<String, Option<u32>>,
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    header(ui, "Versions", crate::i18n::t("Le moteur Rust de YOUlauncher (26.3) et toutes les versions de Minecraft: Java Edition publiées par Mojang."));
    crate::pages::horizon::section(app, ui);
    ui.label(theme::section(crate::i18n::t("Minecraft: Java Edition (JVM)")));
    ui.add_space(6.0);
    let mut settings = app.core.settings();
    let before = settings.clone();
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut app.versions.search).hint_text(crate::i18n::t("Rechercher une version (ex. 1.20.1)")).desired_width(260.0));
        ui.toggle_value(&mut settings.show_snapshots, "Snapshots");
        ui.toggle_value(&mut settings.show_historical, crate::i18n::t("Historiques (alpha, bêta)"));
        ui.toggle_value(&mut app.versions.installed_only, crate::i18n::t("Installées"));
        if ui.button(crate::i18n::t("Actualiser")).clicked() {
            app.load_manifest();
            app.refresh_installed();
        }
    });
    if settings != before {
        let _ = app.core.update_settings(|s| *s = settings.clone());
    }
    if app.manifest_offline {
        ui.label(RichText::new(crate::i18n::t("Hors connexion : liste tirée de la dernière copie locale.")).color(theme::WARNING));
    }
    ui.add_space(8.0);
    let Some(manifest) = app.manifest.clone() else {
        match &app.manifest_error {
            Some(e) => {
                ui.label(RichText::new(e).color(theme::DANGER));
            }
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(theme::muted(crate::i18n::t("Chargement du manifeste Mojang…")));
                });
            }
        }
        return;
    };
    let q = app.versions.search.trim().to_lowercase();
    let rows: Vec<&ManifestVersion> = manifest
        .versions
        .iter()
        .filter(|v| match v.kind.as_str() {
            "release" => true,
            "snapshot" => settings.show_snapshots,
            _ => settings.show_historical,
        })
        .filter(|v| q.is_empty() || v.id.to_lowercase().contains(&q))
        .filter(|v| !app.versions.installed_only || app.installed_versions.contains(&v.id))
        .collect();
    ui.label(theme::small(format!(
        "{} versions affichées · dernière release {} · dernier snapshot {}",
        rows.len(),
        manifest.latest.release,
        manifest.latest.snapshot
    )));
    ui.add_space(4.0);

    let mut action: Option<(String, Act)> = None;
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        TableBuilder::new(ui)
            .striped(true)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::initial(130.0).at_least(100.0))
            .column(Column::initial(120.0))
            .column(Column::initial(100.0))
            .column(Column::initial(105.0))
            .column(Column::initial(110.0))
            .column(Column::remainder().at_least(240.0).clip(true))
            .max_scroll_height(520.0)
            .header(26.0, |mut h| {
                for t in ["Version", "Type", "Publication", crate::i18n::t("État"), crate::i18n::t("Compatibilité"), "Actions"] {
                    h.col(|ui| {
                        ui.label(RichText::new(t).color(MUTED).size(12.5));
                    });
                }
            })
            .body(|body| {
                body.rows(40.0, rows.len(), |mut row| {
                    let v = rows[row.index()];
                    let installed = app.installed_versions.contains(&v.id);
                    row.col(|ui| {
                        ui.label(RichText::new(&v.id).font(theme::bold(14.0)));
                    });
                    row.col(|ui| {
                        let color = match v.kind.as_str() {
                            "release" => theme::SUCCESS,
                            "snapshot" => theme::WARNING,
                            _ => ACCENT,
                        };
                        theme::badge(ui, v.kind_label(), color);
                    });
                    row.col(|ui| {
                        ui.label(theme::iso_day(v.date()));
                    });
                    row.col(|ui| {
                        if installed {
                            theme::badge(ui, crate::i18n::t("Installée"), theme::SUCCESS);
                        } else {
                            ui.label(theme::small(crate::i18n::t("Non installée")));
                        }
                    });
                    row.col(|ui| {
                        let major = if installed {
                            let dirs = &app.core.dirs;
                            *app.versions.java.entry(v.id.clone()).or_insert_with(|| {
                                youlauncher_core::version::VersionJson::read(&dirs.version_json(&v.id)).ok().map(|j| j.java_major())
                            })
                        } else {
                            None
                        };
                        let java = major.map(|m| format!("JVM · Java {m}")).unwrap_or_else(|| "JVM".into());
                        theme::badge(ui, &java, ACCENT2).on_hover_text(crate::i18n::t("Minecraft: Java Edition, exécuté par la machine virtuelle Java."));
                    });
                    row.col(|ui| {
                        if !installed && ui.button("Installer").clicked() {
                            action = Some((v.id.clone(), Act::Install));
                        }
                        if ui.button(RichText::new("Jouer").strong()).clicked() {
                            action = Some((v.id.clone(), Act::Play));
                        }
                        if ui.button(crate::i18n::t("Instance…")).on_hover_text(crate::i18n::t("Créer une instance de cette version (Fabric, Quilt…)")).clicked() {
                            action = Some((v.id.clone(), Act::NewInstance));
                        }
                        if installed && ui.button(RichText::new(crate::i18n::t("Supprimer")).color(theme::DANGER)).clicked() {
                            action = Some((v.id.clone(), Act::Delete));
                        }
                    });
                });
            });
    });
    if let Some((id, act)) = action {
        run(app, &id, act);
    }
    ui.add_space(8.0);
    ui.label(theme::small(
        crate::i18n::t("Fichiers téléchargés uniquement depuis les serveurs de Mojang (piston-meta, piston-data, libraries.minecraft.net, resources.download.minecraft.net), vérifiés par SHA-1."),
    ));
}

enum Act {
    Install,
    Play,
    NewInstance,
    Delete,
}

/// The vanilla instance a version's Play button uses, created on first use.
fn vanilla_instance(app: &mut App, id: &str) -> anyhow::Result<Instance> {
    if let Some(i) = app.instances.iter().find(|i| i.minecraft == id && i.loader.is_none() && !i.is_native()) {
        return Ok(i.clone());
    }
    let inst = instance::create(&app.core.dirs, Instance::new(&format!("Minecraft {id}"), id, None))?;
    app.reload_instances();
    Ok(inst)
}

fn run(app: &mut App, id: &str, act: Act) {
    match act {
        Act::Install => {
            // An instance-less install: the shared files and the Java this version needs.
            let probe = Instance::new(id, id, None);
            let id = id.to_string();
            app.job(
                format!("Installation de Minecraft {id}"),
                None,
                move |core, job| async move { install::prepare(&core, &job, &probe, Verify::Size).await.map(|_| ()) },
                move |app, r| {
                    app.refresh_installed();
                    match r {
                        Ok(()) => app.notify(Level::Success, format!("Minecraft {id} est installé.")),
                        Err(e) => app.report(&format!("Installation de {id}"), &e),
                    }
                },
            );
        }
        Act::Play => match vanilla_instance(app, id) {
            Ok(inst) => app.launch(inst, None),
            Err(e) => app.report(crate::i18n::t("Création de l'instance"), &e),
        },
        Act::NewInstance => {
            crate::pages::play::open_new(app, Some(id));
            app.go(Page::Play);
        }
        Act::Delete => {
            let id = id.to_string();
            app.ask(
                format!("Supprimer Minecraft {id} ?"),
                crate::i18n::t("Le dossier de la version va dans la corbeille. Les bibliothèques et ressources partagées restent pour les autres versions."),
                crate::i18n::t("Supprimer"),
                move |app| match install::delete_version(&app.core, &id) {
                    Ok(()) => {
                        app.refresh_installed();
                        app.notify(Level::Success, format!("Minecraft {id} supprimé."));
                    }
                    Err(e) => app.report("Suppression", &e),
                },
            );
        }
    }
}
