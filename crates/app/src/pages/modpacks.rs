//! "Modpacks": import and export `.mrpack`, install modpacks from Modrinth. An installed
//! modpack becomes an independent instance (own mods, configs, worlds, memory settings).

use eframe::egui::{self, Align, Layout, RichText, Vec2};
use youlauncher_core::modrinth::{self, Hit, ProjectType};
use youlauncher_core::mrpack;

use crate::app::{header, App, Level, Page};
use crate::images::Source;
use crate::pages::instance_picker;
use crate::theme::{self, ACCENT, MUTED};

#[derive(Default)]
pub struct State {
    query: String,
    results: Option<Result<Vec<Hit>, String>>,
    searching: bool,
    searched: bool,
    export_instance: Option<String>,
    export_version: String,
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    header(ui, "Modpacks", crate::i18n::t("Un modpack installé devient une instance indépendante : ses mods, ses réglages, ses mondes et sa mémoire."));
    ui.columns(2, |cols| {
        theme::card().show(&mut cols[0], |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::section("Importer"));
            ui.label(theme::muted(crate::i18n::t("Un fichier .mrpack (format Modrinth). Les fichiers sont téléchargés depuis les sources autorisées par le format et vérifiés.")));
            ui.add_space(8.0);
            if theme::primary_button(ui, crate::i18n::t("Importer un .mrpack…"), Vec2::new(220.0, 38.0), true).clicked() {
                if let Some(path) = rfd::FileDialog::new().add_filter(crate::i18n::t("Modpack Modrinth"), &["mrpack"]).pick_file() {
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    app.job(
                        format!("Modpack {name}"),
                        None,
                        move |core, job| async move { mrpack::import(&core, &job, &path).await },
                        |app, r| finish_install(app, r),
                    );
                }
            }
            ui.add_space(6.0);
            ui.label(theme::small(crate::i18n::t("Créer un modpack : crée une instance Fabric ou Quilt (page Jouer), ajoute ses mods, puis exporte-la ici.")));
        });
        theme::card().show(&mut cols[1], |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::section(crate::i18n::t("Exporter une instance")));
            instance_picker(ui, "export-instance", &app.instances, &mut app.modpacks.export_instance, |_| true);
            ui.horizontal(|ui| {
                ui.label(crate::i18n::t("Version du pack"));
                if app.modpacks.export_version.is_empty() {
                    app.modpacks.export_version = "1.0.0".into();
                }
                ui.add(egui::TextEdit::singleline(&mut app.modpacks.export_version).desired_width(100.0));
            });
            let inst = app.modpacks.export_instance.as_ref().and_then(|id| app.instance(id)).cloned();
            if ui.add_enabled(inst.is_some(), egui::Button::new(crate::i18n::t("Exporter en .mrpack…"))).clicked() {
                if let Some(inst) = inst {
                    let file = format!("{}-{}.mrpack", youlauncher_core::util::slug(&inst.name), app.modpacks.export_version);
                    if let Some(path) = rfd::FileDialog::new().set_file_name(file).add_filter(crate::i18n::t("Modpack Modrinth"), &["mrpack"]).save_file() {
                        let version = app.modpacks.export_version.clone();
                        let name = inst.name.clone();
                        app.job(
                            format!("Exportation du modpack {name}"),
                            None,
                            move |core, _| async move { mrpack::export(&core, &inst, &path, &version).await },
                            move |app, r| match r {
                                Ok(rep) => app.notify(
                                    Level::Success,
                                    format!("{name} exporté : {} mod(s) liés à Modrinth, {} inclus dans l'archive.", rep.linked, rep.embedded),
                                ),
                                Err(e) => app.report("Exportation", &e),
                            },
                        );
                    }
                }
            }
            ui.label(theme::small(crate::i18n::t("Mods Modrinth : liens de téléchargement. Autres mods, config, resource packs, shaders : inclus.")));
        });
    });
    ui.add_space(16.0);
    ui.label(theme::section(crate::i18n::t("Modpacks Modrinth (Fabric et Quilt)")));
    ui.add_space(4.0);
    let mut go = !app.modpacks.searched && !app.modpacks.searching;
    ui.horizontal(|ui| {
        let resp = ui.add(egui::TextEdit::singleline(&mut app.modpacks.query).hint_text(crate::i18n::t("Rechercher un modpack")).desired_width(320.0));
        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            go = true;
        }
        if ui.button("Rechercher").clicked() {
            go = true;
        }
    });
    if go {
        app.modpacks.searched = true;
        app.modpacks.searching = true;
        let core = app.core.clone();
        let text = app.modpacks.query.trim().to_string();
        app.run(
            async move {
                modrinth::search(&core, &modrinth::Query { text: &text, kind: ProjectType::Modpack, game_version: None, loaders: &["fabric", "quilt"], offset: 0 }).await
            },
            |app, r| {
                app.modpacks.searching = false;
                app.modpacks.results = Some(r.map(|s| s.hits).map_err(|e| format!("{e:#}")));
            },
        );
    }
    if app.modpacks.searching {
        ui.spinner();
    }
    ui.label(theme::small(crate::i18n::t("CurseForge : non intégré, son API exige une clé privée par application que ses conditions interdisent de distribuer dans un client open source.")));
    ui.add_space(6.0);
    match app.modpacks.results.clone() {
        Some(Err(e)) => {
            ui.label(RichText::new(e).color(theme::DANGER));
        }
        Some(Ok(hits)) => {
            for h in hits {
                ui.push_id(&h.project_id, |ui| {
                    theme::card().inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (rect, _) = ui.allocate_exact_size(Vec2::splat(56.0), egui::Sense::hover());
                            let tex = h.icon_url.clone().and_then(|u| app.images.get(&app.core, ui.ctx(), &format!("icon:{u}"), Source::Url(u.clone()), 96));
                            match tex {
                                Some(t) => ui.painter().add(egui::epaint::RectShape::filled(rect, 10.0, egui::Color32::WHITE).with_texture(t.id(), egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)))),
                                None => ui.painter().add(egui::epaint::RectShape::filled(rect, 10.0, theme::FIELD)),
                            };
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&h.title).font(theme::bold(15.0)));
                                ui.label(RichText::new(&h.description).size(13.0).color(MUTED));
                                ui.horizontal(|ui| {
                                    ui.label(theme::small(format!("{} téléchargements · par {}", crate::pages::mods::compact(h.downloads), h.author)));
                                    for c in h.categories.iter().take(3) {
                                        theme::badge(ui, c, ACCENT);
                                    }
                                });
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button(RichText::new("Installer").strong()).clicked() {
                                    let (id, title) = (h.project_id.clone(), h.title.clone());
                                    app.job(
                                        format!("Modpack {title}"),
                                        None,
                                        move |core, job| async move { mrpack::install_from_modrinth(&core, &job, &id).await },
                                        |app, r| finish_install(app, r),
                                    );
                                }
                            });
                        });
                    });
                });
                ui.add_space(4.0);
            }
        }
        None => {}
    }
}

fn finish_install(app: &mut App, r: anyhow::Result<youlauncher_core::instance::Instance>) {
    app.reload_instances();
    app.refresh_installed();
    match r {
        Ok(inst) => {
            app.notify(Level::Success, format!("Modpack « {} » installé : instance prête dans Jouer.", inst.name));
            app.go(Page::Play);
        }
        Err(e) => app.report("Modpack", &e),
    }
}
