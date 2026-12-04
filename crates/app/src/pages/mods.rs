//! "Mods": installed mods of an instance (enable, disable, remove, update) and Modrinth search.

use std::collections::HashSet;

use eframe::egui::{self, Align, Layout, RichText, Vec2};
use youlauncher_core::modrinth::{self, Hit, ProjectType};
use youlauncher_core::mods::{self, Compatibility, InstalledMod, Update};

use crate::app::{header, App, Level};
use crate::images::Source;
use crate::pages::instance_picker;
use crate::theme::{self, ACCENT, MUTED};

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Tab {
    #[default]
    Installed,
    Search,
    Updates,
}

#[derive(Default)]
pub struct State {
    pub instance: Option<String>,
    tab: Tab,
    installed: Option<(String, Vec<InstalledMod>)>,
    query: String,
    results: Option<Result<Vec<Hit>, String>>,
    searching: bool,
    searched_for: Option<String>,
    updates: Option<Result<Vec<Update>, String>>,
    checking: bool,
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    header(ui, "Mods", crate::i18n::t("Mods Java pour Fabric et Quilt, depuis Modrinth. Ils tournent dans Minecraft: Java Edition (JVM) : aucun fichier .jar n'est converti."));
    ui.horizontal(|ui| {
        ui.label("Instance");
        let mut selected = app.mods.instance.clone();
        instance_picker(ui, "mods-instance", &app.instances, &mut selected, |i| i.loader.is_some() || i.horizon_build().is_some());
        if selected != app.mods.instance {
            app.mods.instance = selected;
            app.mods.installed = None;
            app.mods.updates = None;
            app.mods.searched_for = None;
        }
    });
    let Some(inst) = app.mods.instance.as_ref().and_then(|id| app.instance(id)).cloned() else {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::section(crate::i18n::t("Aucune instance moddable")));
            ui.label(theme::muted(crate::i18n::t("Crée une instance Fabric, Quilt ou Rust natif (page Jouer › Nouvelle instance) pour gérer des mods.")));
        });
        return;
    };
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        for (tab, label) in [(Tab::Installed, crate::i18n::t("Installés")), (Tab::Search, crate::i18n::t("Rechercher sur Modrinth")), (Tab::Updates, crate::i18n::t("Mises à jour"))] {
            ui.selectable_value(&mut app.mods.tab, tab, label);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let horizon = inst.horizon_build().is_some();
            if ui.button(if horizon { crate::i18n::t("Ouvrir horizon-mods") } else { crate::i18n::t("Ouvrir le dossier mods") }).clicked() {
                let dir = if horizon { mods::horizon_mods_dir(&app.core.dirs, &inst) } else { inst.mods_dir(&app.core.dirs) };
                let _ = youlauncher_core::paths::reveal(&dir);
            }
        });
    });
    ui.add_space(8.0);
    if inst.horizon_build().is_some() && app.mods.tab != Tab::Installed {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::section(crate::i18n::t("Mods natifs du moteur Rust")));
            ui.label(theme::muted(
                crate::i18n::t("Le moteur Rust charge ses propres mods (.hmod, écrits en Rust) depuis le dossier horizon-mods de l'instance. Le catalogue en ligne des mods .hmod n'est plus accessible : dépose les .hmod dans ce dossier."),
            ));
            ui.label(theme::small(crate::i18n::t("Les mods Fabric/Quilt (.jar) ne fonctionnent pas dans le moteur Rust : leur auteur doit les porter à la main vers son API.")));
        });
        return;
    }
    match app.mods.tab {
        Tab::Installed => installed(app, ui, &inst),
        Tab::Search => search(app, ui, &inst),
        Tab::Updates => updates(app, ui, &inst),
    }
}

fn reload(app: &mut App, inst: &youlauncher_core::instance::Instance) {
    let list = mods::list(&app.core.dirs, inst);
    app.mods.installed = Some((inst.id.clone(), list));
}

fn installed(app: &mut App, ui: &mut egui::Ui, inst: &youlauncher_core::instance::Instance) {
    if app.mods.installed.as_ref().is_none_or(|(id, _)| id != &inst.id) {
        reload(app, inst);
    }
    let list = app.mods.installed.as_ref().map(|(_, l)| l.clone()).unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label(theme::small(format!("{} mod(s)", list.len())));
        if ui.small_button(crate::i18n::t("Actualiser")).clicked() {
            reload(app, inst);
        }
    });
    if list.is_empty() {
        ui.label(theme::muted(crate::i18n::t("Aucun mod. Cherche-en dans l'onglet Rechercher, ou dépose des .jar dans le dossier mods.")));
        return;
    }
    let mut changed = false;
    for m in &list {
        ui.push_id(&m.file_name, |ui| {
            theme::card().inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    icon(app, ui, m.meta.as_ref().and_then(|x| x.icon_url.clone()), 40.0);
                    ui.vertical(|ui| {
                        let title = m.meta.as_ref().map(|x| x.title.clone()).unwrap_or_else(|| m.file_name.clone());
                        ui.label(RichText::new(title).font(theme::bold(14.5)).color(if m.enabled { theme::TEXT } else { MUTED }));
                        ui.horizontal(|ui| {
                            match &m.compatibility {
                                Compatibility::Java => theme::badge(ui, &format!("Mod Java · {}", m.loader.label()), theme::SUCCESS),
                                Compatibility::Incompatible(why) => theme::badge(ui, &format!("Incompatible — {why}"), theme::DANGER),
                                Compatibility::NativeRust => theme::badge(ui, crate::i18n::t("Mod natif Rust"), theme::SUCCESS),
                                Compatibility::NeedsPort => theme::badge(ui, &format!("Mod Java {} · nécessite un portage", m.loader.label()), theme::WARNING)
                                    .on_hover_text(crate::i18n::t("Le moteur Rust ne charge pas les .jar. Seul l'auteur du mod peut le porter vers son API de mods.")),
                            };
                            if let Some(meta) = &m.meta {
                                ui.label(theme::small(format!("v{}", meta.version_number)));
                            } else {
                                ui.label(theme::small(crate::i18n::t("installé à la main")));
                            }
                            ui.label(theme::small(youlauncher_core::util::human_size(m.size)));
                        });
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(RichText::new(crate::i18n::t("Retirer")).color(theme::DANGER)).clicked() {
                            match mods::remove(&app.core.dirs, inst, m) {
                                Ok(()) => app.notify(Level::Success, format!("{} est dans la corbeille.", m.file_name)),
                                Err(e) => app.report(crate::i18n::t("Retrait du mod"), &e),
                            }
                            changed = true;
                        }
                        let mut on = m.enabled;
                        let label = if on { crate::i18n::t("Activé") } else { crate::i18n::t("Désactivé") };
                        if ui.checkbox(&mut on, label).changed() {
                            if let Err(e) = mods::set_enabled(&app.core.dirs, inst, &m.file_name, on) {
                                app.report("Mod", &e);
                            }
                            changed = true;
                        }
                    });
                });
            });
        });
        ui.add_space(4.0);
    }
    if changed {
        reload(app, inst);
    }
}

fn icon(app: &mut App, ui: &mut egui::Ui, url: Option<String>, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let tex = url.and_then(|u| app.images.get(&app.core, ui.ctx(), &format!("icon:{u}"), Source::Url(u.clone()), 96));
    match tex {
        Some(t) => {
            ui.painter().add(egui::epaint::RectShape::filled(rect, 8.0, egui::Color32::WHITE).with_texture(t.id(), egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0))));
        }
        None => {
            ui.painter().rect_filled(rect, 8.0, theme::FIELD);
            crate::icons::paint(ui.painter(), rect.shrink(size * 0.25), crate::icons::Icon::Mods, MUTED);
        }
    }
}

fn search(app: &mut App, ui: &mut egui::Ui, inst: &youlauncher_core::instance::Instance) {
    let mut go = false;
    ui.horizontal(|ui| {
        let resp = ui.add(egui::TextEdit::singleline(&mut app.mods.query).hint_text(crate::i18n::t("Rechercher un mod (ex. sodium, journeymap)")).desired_width(340.0));
        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            go = true;
        }
        if ui.button("Rechercher").clicked() {
            go = true;
        }
        ui.label(theme::small(format!("Filtré pour Minecraft {} · {}", inst.minecraft, inst.loader_label())));
    });
    // First visit: show popular mods for this instance.
    if app.mods.searched_for.as_deref() != Some(inst.id.as_str()) && !app.mods.searching {
        go = true;
    }
    if go {
        app.mods.searching = true;
        app.mods.searched_for = Some(inst.id.clone());
        let core = app.core.clone();
        let text = app.mods.query.trim().to_string();
        let mc = inst.minecraft.clone();
        let loaders = mods::modrinth_loaders(inst);
        app.run(
            async move {
                modrinth::search(&core, &modrinth::Query { text: &text, kind: ProjectType::Mod, game_version: Some(&mc), loaders: &loaders, offset: 0 }).await
            },
            |app, r| {
                app.mods.searching = false;
                app.mods.results = Some(r.map(|s| s.hits).map_err(|e| format!("{e:#}")));
            },
        );
    }
    ui.add_space(6.0);
    if app.mods.searching {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(theme::muted(crate::i18n::t("Recherche sur Modrinth…")));
        });
    }
    let installed: HashSet<String> = mods::read_index(&app.core.dirs, inst).values().map(|m| m.project_id.clone()).collect();
    match app.mods.results.clone() {
        Some(Err(e)) => {
            ui.label(RichText::new(e).color(theme::DANGER));
        }
        Some(Ok(hits)) => {
            if hits.is_empty() {
                ui.label(theme::muted(crate::i18n::t("Aucun résultat compatible.")));
            }
            for h in hits {
                ui.push_id(&h.project_id, |ui| hit_row(app, ui, inst, &h, installed.contains(&h.project_id)));
                ui.add_space(4.0);
            }
        }
        None => {}
    }
}

fn hit_row(app: &mut App, ui: &mut egui::Ui, inst: &youlauncher_core::instance::Instance, h: &Hit, installed: bool) {
    theme::card().inner_margin(egui::Margin::same(10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            icon(app, ui, h.icon_url.clone(), 52.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&h.title).font(theme::bold(15.0)));
                    ui.label(theme::small(format!("par {}", h.author)));
                });
                ui.label(RichText::new(&h.description).size(13.0).color(MUTED));
                ui.horizontal(|ui| {
                    ui.label(theme::small(format!("{} téléchargements", compact(h.downloads))));
                    for c in h.categories.iter().take(4) {
                        theme::badge(ui, c, ACCENT);
                    }
                });
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if installed {
                    theme::badge(ui, crate::i18n::t("Installé"), theme::SUCCESS);
                } else if ui.button(RichText::new("Installer").strong()).clicked() {
                    install(app, inst, &h.project_id, &h.title);
                }
                if ui.small_button("Page").on_hover_text(crate::i18n::t("Ouvrir la page Modrinth")).clicked() {
                    let _ = open::that_detached(format!("https://modrinth.com/mod/{}", h.slug));
                }
            });
        });
    });
}

fn install(app: &mut App, inst: &youlauncher_core::instance::Instance, project: &str, title: &str) {
    let (inst2, project, title) = (inst.clone(), project.to_string(), title.to_string());
    let inst_id = inst.id.clone();
    app.job(
        format!("Mod {title} → {}", inst.name),
        None,
        move |core, job| async move { mods::install(&core, &job, &inst2, &project, None).await },
        move |app, r| {
            match r {
                Ok(done) => {
                    let extra = if done.len() > 1 { format!(" (avec {} dépendance(s) : {})", done.len() - 1, done[1..].join(", ")) } else { String::new() };
                    app.notify(Level::Success, format!("{title} installé{extra}."));
                }
                Err(e) => app.report(&format!("Installation de {title}"), &e),
            }
            if app.mods.installed.as_ref().is_some_and(|(id, _)| id == &inst_id) {
                app.mods.installed = None;
            }
        },
    );
}

fn updates(app: &mut App, ui: &mut egui::Ui, inst: &youlauncher_core::instance::Instance) {
    ui.horizontal(|ui| {
        if ui.add_enabled(!app.mods.checking, egui::Button::new(crate::i18n::t("Vérifier les mises à jour"))).clicked() {
            app.mods.checking = true;
            let (core, inst2) = (app.core.clone(), inst.clone());
            app.run(async move { mods::check_updates(&core, &inst2).await }, |app, r| {
                app.mods.checking = false;
                app.mods.updates = Some(r.map_err(|e| format!("{e:#}")));
            });
        }
        if app.mods.checking {
            ui.spinner();
        }
    });
    ui.label(theme::small(crate::i18n::t("Compare l'empreinte de chaque fichier avec Modrinth, pour Minecraft et le loader de cette instance.")));
    ui.add_space(6.0);
    match app.mods.updates.clone() {
        None => {}
        Some(Err(e)) => {
            ui.label(RichText::new(e).color(theme::DANGER));
        }
        Some(Ok(list)) if list.is_empty() => {
            ui.label(theme::muted(crate::i18n::t("Tout est à jour.")));
        }
        Some(Ok(list)) => {
            if ui.button(RichText::new(format!("Tout mettre à jour ({})", list.len())).strong()).clicked() {
                apply(app, inst, list.clone());
                app.mods.updates = None;
            }
            for u in list {
                theme::card().inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&u.title).font(theme::bold(14.0)));
                        ui.label(theme::small(format!("{} → {}", u.current, u.latest.version_number)));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button(crate::i18n::t("Mettre à jour")).clicked() {
                                apply(app, inst, vec![u.clone()]);
                                if let Some(Ok(l)) = app.mods.updates.as_mut() {
                                    l.retain(|x| x.file_name != u.file_name);
                                }
                            }
                        });
                    });
                });
                ui.add_space(4.0);
            }
        }
    }
}

/// Applies updates one after the other: they all rewrite the same mods index.
fn apply(app: &mut App, inst: &youlauncher_core::instance::Instance, list: Vec<Update>) {
    let inst2 = inst.clone();
    let title = if list.len() == 1 { list[0].title.clone() } else { format!("{} mods", list.len()) };
    app.job(
        format!("Mise à jour de {title}"),
        None,
        move |core, job| async move {
            for u in &list {
                mods::apply_update(&core, &job, &inst2, u).await?;
            }
            Ok(())
        },
        move |app, r| {
            match r {
                Ok(()) => app.notify(Level::Success, format!("{title} mis à jour.")),
                Err(e) => app.report(&format!("Mise à jour de {title}"), &e),
            }
            app.mods.installed = None;
        },
    );
}

pub fn compact(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1_000..=999_999 => format!("{:.1} k", n as f64 / 1e3).replace('.', ","),
        _ => format!("{:.1} M", n as f64 / 1e6).replace('.', ","),
    }
}
