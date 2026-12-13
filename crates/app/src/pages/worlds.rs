//! "Captures et mondes": worlds (backup, restore, duplicate, export, import, delete) and
//! screenshots of an instance.

use eframe::egui::{self, Align, Layout, RichText, Vec2};
use youlauncher_core::instance::Instance;
use youlauncher_core::util::human_size;
use youlauncher_core::worlds::{self, Backup, Screenshot, World};

use crate::app::{header, App, Level};
use crate::images::Source;
use crate::pages::instance_picker;
use crate::theme::{self, ACCENT, ACCENT2, MUTED};

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Tab {
    #[default]
    Worlds,
    Backups,
    Screenshots,
}

#[derive(Default)]
pub struct State {
    instance: Option<String>,
    tab: Tab,
    cache: Option<(String, Vec<World>, Vec<Backup>, Vec<Screenshot>)>,
    loading: bool,
    /// "Importer d'ailleurs": open, and the worlds found elsewhere once read (`worlds::elsewhere`).
    elsewhere_open: bool,
    elsewhere: Option<Vec<worlds::Found>>,
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    header(ui, crate::i18n::t("Captures et mondes"), crate::i18n::t("Mondes, sauvegardes et captures d'écran de chaque instance."));
    ui.horizontal(|ui| {
        ui.label("Instance");
        let mut selected = app.worlds.instance.clone();
        instance_picker(ui, "worlds-instance", &app.instances, &mut selected, |_| true);
        if selected != app.worlds.instance {
            app.worlds.instance = selected;
            app.worlds.cache = None;
        }
        if ui.button(crate::i18n::t("Actualiser")).clicked() {
            app.worlds.cache = None;
        }
    });
    let Some(inst) = app.worlds.instance.as_ref().and_then(|id| app.instance(id)).cloned() else {
        ui.label(theme::muted(crate::i18n::t("Crée d'abord une instance.")));
        return;
    };
    if app.worlds.cache.as_ref().is_none_or(|c| c.0 != inst.id) && !app.worlds.loading {
        reload(app, &inst);
    }
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let counts = app.worlds.cache.as_ref().map(|c| (c.1.len(), c.2.len(), c.3.len())).unwrap_or_default();
        ui.selectable_value(&mut app.worlds.tab, Tab::Worlds, format!("Mondes ({})", counts.0));
        ui.selectable_value(&mut app.worlds.tab, Tab::Backups, format!("Sauvegardes ({})", counts.1));
        ui.selectable_value(&mut app.worlds.tab, Tab::Screenshots, format!("Captures ({})", counts.2));
    });
    ui.add_space(8.0);
    let Some((_, worlds_list, backups, shots)) = app.worlds.cache.clone() else {
        ui.spinner();
        return;
    };
    match app.worlds.tab {
        Tab::Worlds => worlds_tab(app, ui, &inst, &worlds_list),
        Tab::Backups => backups_tab(app, ui, &inst, &backups),
        Tab::Screenshots => shots_tab(app, ui, &shots),
    }
}

fn reload(app: &mut App, inst: &Instance) {
    app.worlds.loading = true;
    let (core, inst) = (app.core.clone(), inst.clone());
    app.run(
        async move {
            tokio::task::spawn_blocking(move || {
                let d = &core.dirs;
                (inst.id.clone(), worlds::list(d, &inst), worlds::backups(d, &inst), worlds::screenshots(d, &inst))
            })
            .await
        },
        |app, r| {
            app.worlds.loading = false;
            if let Ok(c) = r {
                app.worlds.cache = Some(c);
            }
        },
    );
}

/// Runs a blocking world operation as a job, then refreshes the lists.
fn op(app: &mut App, inst: &Instance, title: String, done: String, f: impl FnOnce() -> anyhow::Result<()> + Send + 'static) {
    let inst = inst.clone();
    app.job(
        title.clone(),
        None,
        move |_, _| async move { tokio::task::spawn_blocking(f).await? },
        move |app, r| {
            match r {
                Ok(()) => app.notify(Level::Success, done),
                Err(e) => app.report(&title, &e),
            }
            reload(app, &inst);
        },
    );
}

/// The worlds found outside this instance, each with a button that copies it in.
fn elsewhere_dialog(app: &mut App, ctx: &egui::Context, inst: &Instance) {
    let mut chosen: Option<worlds::Found> = None;
    let mut close = false;
    egui::Modal::new(egui::Id::new("worlds-elsewhere")).show(ctx, |ui| {
        ui.set_width(620.0);
        ui.label(theme::section(&format!("Importer un monde dans {}", inst.name)));
        ui.label(theme::small(crate::i18n::t("Le monde est copié dans cette instance : l'original n'est ni déplacé ni modifié. Un monde d'une autre version de Minecraft est converti par le jeu à sa première ouverture : garde l'original comme sauvegarde.")));
        ui.add_space(8.0);
        match &app.worlds.elsewhere {
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(crate::i18n::t("Recherche des mondes…"));
                });
            }
            Some(list) if list.is_empty() => {
                ui.label(theme::muted(crate::i18n::t("Aucun autre monde trouvé (launcher officiel, autres versions de YOUlauncher, autres instances).")));
            }
            Some(list) => {
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    let mut source = "";
                    for (i, f) in list.iter().enumerate() {
                        if f.source != source {
                            source = &f.source;
                            ui.add_space(6.0);
                            ui.label(RichText::new(source).strong());
                        }
                        ui.push_id(i, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(&f.world.name);
                                if let Some(v) = &f.world.version {
                                    theme::badge(ui, &format!("Minecraft {v}"), ACCENT2());
                                }
                                ui.label(theme::small(format!("{} · {}", theme::ago(f.world.modified), human_size(f.world.size))));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.button("Importer").clicked() {
                                        chosen = Some(f.clone());
                                    }
                                });
                            });
                        });
                    }
                });
            }
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button(crate::i18n::t("Choisir un dossier de monde…")).clicked() {
                if let Some(path) = rfd::FileDialog::new().pick_folder() {
                    let world = World { folder: String::new(), name: path.display().to_string(), version: None, game_mode: None, hardcore: false, modified: 0, size: 0, path };
                    chosen = Some(worlds::Found { source: String::new(), world });
                }
            }
            if ui.button(crate::i18n::t("Fermer")).clicked() {
                close = true;
            }
        });
    });
    if let Some(f) = chosen {
        let (dirs, inst2, name) = (app.core.dirs.clone(), inst.clone(), f.world.name.clone());
        op(app, inst, format!("Importation de {name}"), format!("« {name} » importé dans {}.", inst.name), move || {
            worlds::import_folder(&dirs, &inst2, &f.world.path).map(|_| ())
        });
        close = true;
    }
    if close {
        app.worlds.elsewhere_open = false;
    }
}

fn worlds_tab(app: &mut App, ui: &mut egui::Ui, inst: &Instance, list: &[World]) {
    ui.horizontal(|ui| {
        if ui.button(crate::i18n::t("Importer un monde (.zip)…")).clicked() {
            if let Some(path) = rfd::FileDialog::new().add_filter(crate::i18n::t("Archive ZIP"), &["zip"]).pick_file() {
                let dirs = app.core.dirs.clone();
                let inst2 = inst.clone();
                op(app, inst, crate::i18n::t("Importation du monde").into(), crate::i18n::t("Monde importé.").into(), move || worlds::import_zip(&dirs, &inst2, &path).map(|_| ()));
            }
        }
        if ui.button(crate::i18n::t("Importer d'ailleurs…")).on_hover_text(crate::i18n::t("Un monde du launcher officiel, d'une autre version de YOUlauncher ou d'une autre instance : il est copié, l'original ne change pas.")).clicked() {
            app.worlds.elsewhere_open = true;
            app.worlds.elsewhere = None;
            let (core, inst2) = (app.core.clone(), inst.clone());
            app.run(
                async move { tokio::task::spawn_blocking(move || worlds::elsewhere(&core.dirs, &inst2)).await },
                |app, r| app.worlds.elsewhere = Some(r.unwrap_or_default()),
            );
        }
        if ui.button(crate::i18n::t("Ouvrir le dossier saves")).clicked() {
            let _ = youlauncher_core::paths::reveal(&worlds::saves_dir(&app.core.dirs, inst));
        }
    });
    if app.worlds.elsewhere_open {
        elsewhere_dialog(app, ui.ctx(), inst);
    }
    ui.add_space(6.0);
    if list.is_empty() {
        ui.label(theme::muted(crate::i18n::t("Aucun monde dans cette instance.")));
    }
    for w in list {
        ui.push_id(&w.folder, |ui| {
            theme::card().inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&w.name).font(theme::bold(15.0)));
                            if w.name != w.folder {
                                ui.label(theme::small(format!("dossier {}", w.folder)));
                            }
                        });
                        ui.horizontal(|ui| {
                            if let Some(v) = &w.version {
                                theme::badge(ui, &format!("Minecraft {v}"), ACCENT2());
                            }
                            if let Some(m) = w.game_mode {
                                theme::badge(ui, m, ACCENT());
                            }
                            if w.hardcore {
                                theme::badge(ui, "Hardcore", theme::DANGER());
                            }
                            ui.label(theme::small(format!("modifié {} · {}", theme::ago(w.modified), human_size(w.size))));
                        });
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(RichText::new(crate::i18n::t("Supprimer")).color(theme::DANGER())).clicked() {
                            let world = w.clone();
                            let inst2 = inst.clone();
                            app.ask(
                                format!("Supprimer le monde « {} » ?", w.name),
                                crate::i18n::t("Le monde part dans la corbeille de Windows. Pense à le sauvegarder avant."),
                                crate::i18n::t("Mettre à la corbeille"),
                                move |app| {
                                    let name = world.name.clone();
                                    op(app, &inst2, crate::i18n::t("Suppression du monde").into(), format!("« {name} » est dans la corbeille."), move || worlds::delete(&world));
                                },
                            );
                        }
                        if ui.button(crate::i18n::t("Exporter…")).clicked() {
                            if let Some(path) = rfd::FileDialog::new().set_file_name(format!("{}.zip", w.folder)).add_filter(crate::i18n::t("Archive ZIP"), &["zip"]).save_file() {
                                let world = w.clone();
                                op(app, inst, crate::i18n::t("Exportation du monde").into(), crate::i18n::t("Monde exporté.").into(), move || worlds::export(&world, &path));
                            }
                        }
                        if ui.button(crate::i18n::t("Dupliquer")).clicked() {
                            let (dirs, inst2, world) = (app.core.dirs.clone(), inst.clone(), w.clone());
                            op(app, inst, crate::i18n::t("Duplication du monde").into(), crate::i18n::t("Monde dupliqué.").into(), move || worlds::duplicate(&dirs, &inst2, &world).map(|_| ()));
                        }
                        if ui.button(RichText::new(crate::i18n::t("Sauvegarder")).strong()).clicked() {
                            let (dirs, inst2, world) = (app.core.dirs.clone(), inst.clone(), w.clone());
                            op(app, inst, format!("Sauvegarde de {}", w.name), format!("« {} » sauvegardé.", w.name), move || worlds::backup(&dirs, &inst2, &world).map(|_| ()));
                        }
                    });
                });
            });
        });
        ui.add_space(4.0);
    }
}

fn backups_tab(app: &mut App, ui: &mut egui::Ui, inst: &Instance, list: &[Backup]) {
    ui.horizontal(|ui| {
        ui.label(theme::small(crate::i18n::t("Sauvegardes rangées hors de l'instance : une réparation ou une mise à jour du launcher n'y touche pas.")));
        if ui.button(crate::i18n::t("Ouvrir le dossier")).clicked() {
            let _ = youlauncher_core::paths::reveal(&worlds::backups_dir(&app.core.dirs, inst));
        }
    });
    ui.add_space(6.0);
    if list.is_empty() {
        ui.label(theme::muted(crate::i18n::t("Aucune sauvegarde. Utilise « Sauvegarder » sur un monde.")));
    }
    for b in list {
        ui.push_id(&b.name, |ui| {
            theme::card().inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&b.name).font(theme::bold(14.0)));
                        ui.label(theme::small(format!("{} · {}", theme::ago(b.modified), human_size(b.size))));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(RichText::new(crate::i18n::t("Supprimer")).color(theme::DANGER())).clicked() {
                            let path = b.path.clone();
                            let inst2 = inst.clone();
                            app.ask(crate::i18n::t("Supprimer cette sauvegarde ?"), crate::i18n::t("L'archive part dans la corbeille."), crate::i18n::t("Mettre à la corbeille"), move |app| {
                                op(app, &inst2, crate::i18n::t("Suppression de la sauvegarde").into(), crate::i18n::t("Sauvegarde supprimée.").into(), move || youlauncher_core::util::to_trash(&path));
                            });
                        }
                        if ui.button(RichText::new(crate::i18n::t("Restaurer")).strong()).on_hover_text(crate::i18n::t("Restauré dans un nouveau dossier si le monde existe déjà : rien n'est écrasé.")).clicked() {
                            let (dirs, inst2, path) = (app.core.dirs.clone(), inst.clone(), b.path.clone());
                            op(app, inst, "Restauration".into(), crate::i18n::t("Monde restauré.").into(), move || worlds::import_zip(&dirs, &inst2, &path).map(|_| ()));
                        }
                    });
                });
            });
        });
        ui.add_space(4.0);
    }
}

fn shots_tab(app: &mut App, ui: &mut egui::Ui, list: &[Screenshot]) {
    if list.is_empty() {
        ui.label(theme::muted(crate::i18n::t("Aucune capture. Appuie sur F2 en jeu.")));
        return;
    }
    let width = ui.available_width();
    let per_row = ((width / 250.0).floor() as usize).max(1);
    let w = (width - (per_row as f32 - 1.0) * 10.0) / per_row as f32;
    let h = w * 9.0 / 16.0;
    for chunk in list.chunks(per_row) {
        ui.horizontal(|ui| {
            for s in chunk {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h + 24.0), egui::Sense::click());
                let img = egui::Rect::from_min_size(rect.min, Vec2::new(w, h));
                let path = s.path.clone();
                // Only decode what is on screen.
                let tex = if ui.is_rect_visible(img) {
                    app.images.get(&app.core, ui.ctx(), &format!("shot:{}", s.path.display()), Source::File(path), 480)
                } else {
                    None
                };
                match tex {
                    Some(t) => {
                        ui.painter().add(egui::epaint::RectShape::filled(img, 10.0, egui::Color32::WHITE).with_texture(t.id(), egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0))));
                    }
                    None => {
                        ui.painter().rect_filled(img, 10.0, theme::FIELD());
                    }
                }
                if resp.hovered() {
                    ui.painter().rect_stroke(img, 10.0, egui::Stroke::new(2.0_f32, ACCENT()), egui::StrokeKind::Inside);
                }
                ui.painter().text(img.left_bottom() + Vec2::new(2.0, 6.0), egui::Align2::LEFT_TOP, &s.name, egui::FontId::proportional(12.0), MUTED());
                let resp = resp.on_hover_text(crate::i18n::t("Clic : ouvrir · clic droit : options"));
                if resp.clicked() {
                    let _ = open::that_detached(&s.path);
                }
                resp.context_menu(|ui| {
                    if ui.button(crate::i18n::t("Ouvrir")).clicked() {
                        let _ = open::that_detached(&s.path);
                        ui.close_menu();
                    }
                    if ui.button(crate::i18n::t("Copier le chemin")).clicked() {
                        ui.ctx().copy_text(s.path.display().to_string());
                        ui.close_menu();
                    }
                    if ui.button(RichText::new(crate::i18n::t("Mettre à la corbeille")).color(theme::DANGER())).clicked() {
                        match worlds::delete_screenshot(s) {
                            Ok(()) => app.worlds.cache = None,
                            Err(e) => app.report("Capture", &e),
                        }
                        ui.close_menu();
                    }
                });
            }
        });
        ui.add_space(6.0);
    }
}
