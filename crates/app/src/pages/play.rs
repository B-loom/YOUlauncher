//! "Jouer": the instances, creating and editing them, and the running game's log.

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Pos2, Rect, RichText, Stroke, StrokeKind, Vec2};
use youlauncher_core::download::Verify;
use youlauncher_core::instance::{self, Category, Instance, Loader};
use youlauncher_core::jobs::Resume;
use youlauncher_core::loaders::{self, LoaderKind, LoaderVersion};

use crate::app::{header, App, Level, Page};
use crate::icons::{self, Icon};
use crate::theme::{self, ACCENT, ACCENT2, BORDER, MUTED};

#[derive(Default)]
pub struct State {
    pub new: Option<NewInstance>,
    pub edit: Option<Instance>,
    pub log_open: bool,
    pub duplicate: Option<(String, String)>,
    /// The Minecraft EULA box ticked in a dialog (saved in the settings with the instance).
    pub eula_ticked: bool,
    /// The client tab shown: each client has its own instances, never mixed.
    pub category: Category,
}

/// Its colours and letter, for the tab icon.
fn category_style(category: Category) -> (Color32, Color32, &'static str) {
    match category {
        Category::Official => (Color32::from_rgb(80, 180, 90), Color32::from_rgb(40, 110, 70), "O"),
        Category::Horizon => (Color32::from_rgb(255, 140, 60), Color32::from_rgb(200, 70, 40), "H"),
        Category::Pomme => (Color32::from_rgb(230, 70, 80), Color32::from_rgb(140, 30, 50), "P"),
        Category::RustCraft => (Color32::from_rgb(200, 120, 60), Color32::from_rgb(110, 60, 30), "R"),
        Category::Leafish => (Color32::from_rgb(90, 200, 160), Color32::from_rgb(30, 120, 100), "L"),
        Category::Rust189 => (Color32::from_rgb(110, 150, 255), Color32::from_rgb(60, 80, 200), "Y"),
    }
}

/// A rounded square in the category's colours with its letter.
fn category_icon(ui: &mut egui::Ui, category: Category, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let (a, b, letter) = category_style(category);
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same((size * 0.25) as u8), a);
    painter.rect_filled(Rect::from_min_max(Pos2::new(rect.min.x, rect.center().y), rect.max), CornerRadius::same((size * 0.25) as u8), b);
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, letter, egui::FontId::proportional(size * 0.55), Color32::WHITE);
}

/// Why the category's client cannot start yet (program missing, Minecraft copy missing).
fn category_ready(app: &App, category: Category) -> Option<String> {
    let missing = |found: bool, why: &str| (!found).then(|| why.to_string());
    match category {
        Category::Official => None,
        Category::Horizon => {
            let microsoft = app.accounts.active().is_some_and(|a| a.kind == youlauncher_core::accounts::AccountKind::Microsoft);
            youlauncher_core::horizon::not_ready(&app.core, microsoft)
        }
        Category::Pomme => missing(youlauncher_core::pomme::available(), "PommeMC n'est pas compilé : packaging\\build-pomme.ps1"),
        Category::RustCraft => missing(youlauncher_core::rustcraft::available(), "RustCraft n'est pas compilé : packaging\\build-rustcraft.ps1"),
        Category::Leafish => missing(youlauncher_core::multi::available(), crate::i18n::t("youlauncher-multi.exe introuvable à côté de YOUlauncher.exe")),
        Category::Rust189 => missing(youlauncher_core::rust189::available(), crate::i18n::t("youlauncher-189.exe introuvable à côté de YOUlauncher.exe")),
    }
}

/// One tab per client, with its number of instances.
fn category_tabs(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        // No Officiel tab: YOUlauncher no longer offers Minecraft: Java Edition (1.0.1).
        for category in Category::ALL.into_iter().filter(|c| *c != Category::Official) {
            let count = app.instances.iter().filter(|i| i.category() == category).count();
            let selected = app.play.category == category;
            let frame = egui::Frame::NONE
                .fill(if selected { theme::ACCENT.gamma_multiply(0.25) } else { Color32::TRANSPARENT })
                .stroke(Stroke::new(1.0_f32, if selected { ACCENT } else { BORDER }))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(10, 6));
            let response = frame
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        category_icon(ui, category, 22.0);
                        // Not selectable: a selectable label would take the click meant for the tab.
                        ui.add(egui::Label::new(RichText::new(format!("{} ({count})", category.label())).strong()).selectable(false));
                    });
                })
                .response
                .interact(egui::Sense::click());
            if response.on_hover_text(format!("Versions : {}", category.versions_label())).clicked() {
                app.play.category = category;
            }
        }
    });
}

/// RustCraft's solo world: Mojang's official 1.8.9 server on this computer, which needs the
/// Minecraft EULA accepted once. Returns whether the choice can be saved.
fn solo_row(ui: &mut egui::Ui, solo: &mut bool, eula_ticked: &mut bool, accepted: bool) -> bool {
    ui.label("Solo");
    ui.vertical(|ui| {
        ui.checkbox(solo, crate::i18n::t("Monde solo (bouton Singleplayer de RustCraft)"));
        ui.label(theme::small(
            crate::i18n::t("Le vrai serveur 1.8.9 de Mojang tourne sur ce PC pendant la partie (hors ligne, invisible depuis le réseau) ; le monde est rangé dans l'instance et sauvegardé à la fermeture du jeu."),
        ));
        if *solo && !accepted {
            ui.horizontal(|ui| {
                ui.checkbox(eula_ticked, crate::i18n::t("J'accepte le CLUF de Minecraft"));
                ui.hyperlink_to("(lire)", youlauncher_core::local_server::EULA_URL);
            });
        }
    });
    ui.end_row();
    !*solo || accepted || *eula_ticked
}

pub struct NewInstance {
    pub name: String,
    name_touched: bool,
    pub minecraft: String,
    pub loader: Option<LoaderKind>,
    loader_versions: Option<Result<Vec<LoaderVersion>, String>>,
    fetched_for: Option<(LoaderKind, String)>,
    loader_version: String,
    snapshots: bool,
    /// Horizon engine: the build id (None = Java Edition).
    pub horizon: Option<String>,
    /// YOUlauncher 1.8.9 engine (Minecraft 1.8.9 rewritten in Rust).
    pub rust189: bool,
    /// Real multiplayer client in Rust (Leafish), 1.7.10 to 1.16.5.
    pub multi: bool,
    /// The Rust 26.3 engine on Minecraft 1.8.9 servers (`horizon` holds its build).
    pub servers_1_8: bool,
    /// RustCraft, a third-party Minecraft 1.8.9 client in Rust.
    pub rustcraft: bool,
    /// RustCraft with a solo world (`Instance::solo`).
    pub solo: bool,
    /// PommeMC.
    pub pomme: bool,
    /// The client tab it is created in: it decides the engine.
    pub category: Category,
}

impl NewInstance {
    pub fn with(minecraft: &str) -> NewInstance {
        NewInstance {
            name: format!("Minecraft {minecraft}"),
            name_touched: false,
            minecraft: minecraft.to_string(),
            loader: None,
            loader_versions: None,
            fetched_for: None,
            loader_version: String::new(),
            snapshots: false,
            horizon: None,
            rust189: false,
            multi: false,
            servers_1_8: false,
            rustcraft: false,
            solo: false,
            pomme: false,
            category: Category::Official,
        }
    }

    /// A new instance in `category`, with that client's engine and versions.
    pub fn in_category(category: Category, official_version: &str, builds: &[youlauncher_core::horizon::Build]) -> NewInstance {
        let mut n = NewInstance::with(official_version);
        n.category = category;
        match category {
            Category::Official => {}
            Category::Horizon => {
                n.horizon = Some(builds.first().map(|b| b.id.clone()).unwrap_or_default());
                n.minecraft = builds.first().map(|b| b.minecraft.clone()).unwrap_or_else(|| "26.3".into());
            }
            Category::Pomme => {
                n.pomme = true;
                n.minecraft = youlauncher_core::pomme::VERSION.into();
            }
            Category::RustCraft => {
                n.rustcraft = true;
                n.minecraft = youlauncher_core::rustcraft::VERSION.into();
            }
            Category::Leafish => {
                n.multi = true;
                n.minecraft = "1.19.2".into();
            }
            Category::Rust189 => {
                n.rust189 = true;
                n.minecraft = "1.8.9".into();
            }
        }
        n
    }
    fn default_name(&self) -> String {
        if self.pomme {
            return format!("PommeMC {}", self.minecraft);
        }
        if self.rustcraft {
            return crate::i18n::t("RustCraft 1.8.9").into();
        }
        if self.servers_1_8 {
            return crate::i18n::t("Rust 1.8.9").into();
        }
        if self.multi {
            return if self.minecraft == "1.19.2" { crate::i18n::t("Rust 1.19.2").into() } else { format!("Rust {} multijoueur", self.minecraft) };
        }
        if self.rust189 {
            return crate::i18n::t("Rust 1.8.9").into();
        }
        if self.horizon.is_some() {
            return format!("Rust {}", self.minecraft);
        }
        match self.loader {
            Some(k) => format!("{} {}", k.label(), self.minecraft),
            None => format!("Minecraft {}", self.minecraft),
        }
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| header(ui, "Jouer", crate::i18n::t("Tes instances : chacune a ses propres mods, mondes, réglages et captures.")));
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            if icons::text_button(ui, Icon::Plus, crate::i18n::t("Nouvelle instance")).clicked() {
                open_new_in(app, app.play.category);
            }
            if icons::text_button(ui, Icon::Folder, crate::i18n::t("Importer (.zip)")).clicked() {
                import_zip(app);
            }
        });
    });
    ui.add_space(4.0);
    category_tabs(app, ui);
    ui.add_space(6.0);

    if let Some(game) = app.last_game.clone() {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let running = game.is_running();
                theme::dot(ui, if running { theme::SUCCESS } else { MUTED });
                ui.label(theme::section(format!("{} — {}", game.instance_name, if running { crate::i18n::t("en cours") } else { crate::i18n::t("terminé") })));
                if let Some(msg) = game.exit_message() {
                    ui.label(theme::muted(msg));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if running && ui.button(crate::i18n::t("Arrêter le jeu")).clicked() {
                        if let Err(e) = game.kill() {
                            app.report(crate::i18n::t("Arrêt du jeu"), &e);
                        }
                    }
                    if ui.button("Journal").clicked() {
                        app.play.log_open = true;
                    }
                });
            });
            // A crash: the end of its output, so the cause shows without opening the log.
            if game.failed() {
                ui.add_space(4.0);
                for line in game.log_tail(8) {
                    ui.label(RichText::new(line).monospace().small().color(theme::DANGER));
                }
            }
        });
        ui.add_space(10.0);
    }

    let category = app.play.category;
    ui.horizontal(|ui| {
        category_icon(ui, category, 18.0);
        ui.label(theme::muted(format!("{} · versions : {}", category.label(), category.versions_label())));
        if let Some(missing) = category_ready(app, category) {
            ui.label(RichText::new(missing).color(theme::WARNING));
        }
    });
    ui.add_space(6.0);
    let instances: Vec<Instance> = app.instances.iter().filter(|i| i.category() == category).cloned().collect();
    if instances.is_empty() {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::section(format!("Aucune instance {}", category.label())));
            ui.label(theme::muted(if category == Category::Official {
                crate::i18n::t("Crée ta première instance : choisis une version de Minecraft et, si tu veux des mods, Fabric ou Quilt.")
            } else {
                crate::i18n::t("Crée une instance pour ce client : elle a son propre dossier de jeu, ses mondes et ses réglages.")
            }));
            ui.add_space(8.0);
            if theme::primary_button(ui, crate::i18n::t("Créer une instance"), Vec2::new(200.0, 40.0), true).clicked() {
                open_new_in(app, category);
            }
        });
        return;
    }

    for inst in &instances {
        ui.push_id(&inst.id, |ui| instance_row(app, ui, inst));
        ui.add_space(8.0);
    }
}

fn instance_row(app: &mut App, ui: &mut egui::Ui, inst: &Instance) {
    let running = app.core.running_games().iter().any(|g| g.instance_id == inst.id);
    let busy = app.core.jobs.is_busy(&Resume::Instance { id: inst.id.clone() });
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            instance_tile(ui, inst, 48.0);
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&inst.name).font(theme::bold(16.0)));
                    if running {
                        theme::badge(ui, crate::i18n::t("En jeu"), theme::SUCCESS);
                    } else if busy {
                        theme::badge(ui, crate::i18n::t("Préparation…"), ACCENT2);
                    }
                });
                ui.horizontal(|ui| {
                    theme::badge(ui, &format!("Minecraft {}", inst.shown_version()), ACCENT2);
                    if !inst.is_native() {
                        theme::badge(ui, &inst.loader_label(), if inst.loader.is_some() { ACCENT } else { MUTED });
                    }
                    engine_badge(ui, inst);
                });
                ui.label(theme::small(format!(
                    "Joué {} · {} de jeu",
                    theme::ago(inst.last_played.unwrap_or(0)),
                    theme::duration(inst.play_time_secs)
                )));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button(RichText::new("•••").size(13.0), |ui| {
                    if ui.button(crate::i18n::t("Ouvrir le dossier")).clicked() {
                        if let Err(e) = youlauncher_core::paths::reveal(&inst.game_dir(&app.core.dirs)) {
                            app.report("Ouverture", &e);
                        }
                        ui.close_menu();
                    }
                    if ui.button(crate::i18n::t("Dupliquer…")).clicked() {
                        app.play.duplicate = Some((inst.id.clone(), format!("{} (copie)", inst.name)));
                        ui.close_menu();
                    }
                    if ui.button(crate::i18n::t("Exporter (.zip)…")).clicked() {
                        export_zip(app, inst);
                        ui.close_menu();
                    }
                    if ui.button(crate::i18n::t("Réparer (revérifier tous les fichiers)")).clicked() {
                        app.install_instance(inst.clone(), Verify::Full);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button(RichText::new(crate::i18n::t("Supprimer…")).color(theme::DANGER)).clicked() {
                        let (id, name) = (inst.id.clone(), inst.name.clone());
                        app.ask(
                            format!("Supprimer « {name} » ?"),
                            crate::i18n::t("L'instance, ses mods, mondes et réglages vont dans la corbeille de Windows. Les fichiers du jeu partagés restent."),
                            crate::i18n::t("Mettre à la corbeille"),
                            move |app| match instance::delete(&app.core.dirs, &id) {
                                Ok(()) => {
                                    app.notify(Level::Success, format!("« {name} » est dans la corbeille."));
                                    app.reload_instances();
                                }
                                Err(e) => app.report("Suppression", &e),
                            },
                        );
                        ui.close_menu();
                    }
                });
                if icons::button(ui, Icon::Settings, crate::i18n::t("Modifier l'instance")).clicked() {
                    app.play.edit = Some(inst.clone());
                }
                if theme::primary_button(ui, if running { crate::i18n::t("En jeu") } else { "JOUER" }, Vec2::new(120.0, 40.0), !running && !busy).clicked() {
                    app.launch(inst.clone(), None);
                }
            });
        });
    });
}

/// What runs this instance, said plainly: the JVM or native Rust.
pub fn engine_badge(ui: &mut egui::Ui, inst: &Instance) {
    if inst.is_multi() {
        theme::badge(ui, crate::i18n::t("Rust natif · sans JVM · serveurs"), theme::SUCCESS)
            .on_hover_text(if inst.minecraft == "1.19.2" { crate::i18n::t("Client Minecraft 1.19.2 écrit en Rust (Leafish) : menu titre, Solo (monde Rust de YOUlauncher, créatif) et vrais serveurs 1.19.2.") } else { crate::i18n::t("Client Minecraft écrit en Rust (Leafish) : rejoint les vrais serveurs de cette version. Pas de solo.") });
    } else if inst.is_pomme() {
        let version = youlauncher_core::pomme::installed_version().unwrap_or_else(|| crate::i18n::t("non compilé").into());
        theme::badge(ui, crate::i18n::t("Rust natif · sans JVM · PommeMC"), theme::SUCCESS).on_hover_text(format!(
            "PommeMC ({version}) : client Minecraft 26.3 écrit en Rust par l'équipe PommeMC (projet tiers, GPL-3.0), serveurs 1.20 à 26.3. Connexion Microsoft dans PommeMC."
        ));
    } else if inst.is_rustcraft() {
        let version = youlauncher_core::rustcraft::installed_version().unwrap_or_else(|| crate::i18n::t("non compilé").into());
        theme::badge(ui, crate::i18n::t("Rust natif · sans JVM · RustCraft"), theme::SUCCESS).on_hover_text(format!(
            "RustCraft ({version}) : client Minecraft 1.8.9 écrit en Rust par l'équipe RustCraft (projet tiers, licence non commerciale). Ton compte Microsoft et la 1.8.9 officielle téléchargée par YOUlauncher."
        ));
    } else if inst.is_rust189() {
        theme::badge(ui, crate::i18n::t("Rust natif · sans JVM · prototype"), theme::SUCCESS)
            .on_hover_text(crate::i18n::t("Minecraft 1.8.9 réécrit en Rust par YOUlauncher : solo, mode créatif. Pas encore de mobs, survie, redstone ni multijoueur."));
    } else if inst.horizon_build().is_some() && inst.servers.is_some() {
        theme::badge(ui, crate::i18n::t("Rust natif · moteur 26.3 · serveurs 1.8.9"), theme::SUCCESS)
            .on_hover_text(crate::i18n::t("Le moteur Rust 26.3 sur les serveurs Minecraft 1.8.9 : il traduit leur protocole, sans JVM."));
    } else if inst.horizon_build().is_some() {
        theme::badge(ui, crate::i18n::t("Rust natif · sans JVM"), theme::SUCCESS)
            .on_hover_text(crate::i18n::t("Minecraft réécrit en Rust : le jeu tourne nativement, sans machine virtuelle Java."));
    } else {
        theme::badge(ui, crate::i18n::t("Java Edition · JVM"), MUTED)
            .on_hover_text(crate::i18n::t("Ce jeu tourne sur la machine virtuelle Java : YOUlauncher (Rust) le prépare et le lance."));
    }
}

/// A square tile with the instance's initial, coloured by its loader.
pub fn instance_tile(ui: &mut egui::Ui, inst: &Instance, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let (a, b) = match inst.loader.as_ref().map(|l| l.kind) {
        Some(LoaderKind::Fabric) => (Color32::from_rgb(196, 160, 104), Color32::from_rgb(120, 86, 52)),
        Some(LoaderKind::Quilt) => (Color32::from_rgb(160, 110, 255), Color32::from_rgb(70, 140, 255)),
        None => (Color32::from_rgb(80, 180, 90), Color32::from_rgb(40, 110, 70)),
    };
    theme::gradient_rect(ui.painter(), rect, a, b, CornerRadius::same(10));
    let initial = inst.name.chars().next().unwrap_or('?').to_uppercase().to_string();
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, initial, theme::bold(size * 0.48), Color32::WHITE);
}

/// The new-instance dialog for `category`'s client.
pub fn open_new_in(app: &mut App, category: Category) {
    let official = app.manifest.as_ref().map(|m| m.latest.release.clone()).unwrap_or_default();
    let builds = youlauncher_core::horizon::list(&app.core);
    app.play.new = Some(NewInstance::in_category(category, &official, &builds));
}

/// The new-instance dialog of the Rust 26.3 engine (Horizon): Minecraft: Java Edition is no longer
/// offered (1.0.1), so there is no official-version dialog any more.
pub fn open_new(app: &mut App, minecraft: Option<&str>) {
    app.play.category = Category::Horizon;
    open_new_in(app, Category::Horizon);
    if app.page != Page::Play && minecraft.is_none() {
        app.go(Page::Play);
    }
}

fn import_zip(app: &mut App) {
    let Some(path) = rfd::FileDialog::new().add_filter(crate::i18n::t("Instance YOUlauncher"), &["zip"]).pick_file() else { return };
    let core = app.core.clone();
    app.run(async move { tokio::task::spawn_blocking(move || instance::import_zip(&core.dirs, &path)).await? }, |app, r| match r {
        Ok(i) => {
            app.notify(Level::Success, format!("Instance « {} » importée.", i.name));
            app.reload_instances();
        }
        Err(e) => app.report("Importation", &e),
    });
}

fn export_zip(app: &mut App, inst: &Instance) {
    let Some(path) = rfd::FileDialog::new().set_file_name(format!("{}.zip", youlauncher_core::util::slug(&inst.name))).add_filter(crate::i18n::t("Archive ZIP"), &["zip"]).save_file() else {
        return;
    };
    let (core, id, name) = (app.core.clone(), inst.id.clone(), inst.name.clone());
    app.job(
        format!("Exportation de {name}"),
        None,
        move |_, _| async move { tokio::task::spawn_blocking(move || instance::export_zip(&core.dirs, &id, &path)).await? },
        move |app, r| match r {
            Ok(()) => app.notify(Level::Success, format!("« {name} » exportée.")),
            Err(e) => app.report("Exportation", &e),
        },
    );
}

/// Dialogs of this page, drawn above every page (the Versions page opens "new instance" too).
pub fn dialogs(app: &mut App, ctx: &egui::Context) {
    new_dialog(app, ctx);
    edit_dialog(app, ctx);
    duplicate_dialog(app, ctx);
    log_window(app, ctx);
}

fn new_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(mut n) = app.play.new.take() else { return };
    // Fetch loader versions when the pair changes.
    if let Some(kind) = n.loader {
        let key = (kind, n.minecraft.clone());
        if n.fetched_for.as_ref() != Some(&key) {
            n.fetched_for = Some(key.clone());
            n.loader_versions = None;
            n.loader_version.clear();
            let core = app.core.clone();
            app.run(async move { loaders::versions(&core, key.0, &key.1).await }, move |app, r| {
                if let Some(n) = app.play.new.as_mut() {
                    if n.fetched_for.as_ref() == Some(&(kind, n.minecraft.clone())) {
                        let r = r.map_err(|e| format!("{e:#}"));
                        if let Ok(list) = &r {
                            n.loader_version = list.iter().find(|v| v.stable).or(list.first()).map(|v| v.version.clone()).unwrap_or_default();
                        }
                        n.loader_versions = Some(r);
                    }
                }
            });
        }
    }
    let mut keep = true;
    let mut create = false;
    let builds = youlauncher_core::horizon::list(&app.core);
    let eula_accepted = app.core.settings().minecraft_eula_accepted;
    let mut eula_ticked = app.play.eula_ticked;
    let mut solo_ok = true;
    egui::Modal::new(egui::Id::new("new-instance")).show(ctx, |ui| {
        ui.set_width(540.0);
        ui.label(theme::section(crate::i18n::t("Nouvelle instance")));
        ui.add_space(8.0);
        egui::Grid::new("new-grid").num_columns(2).spacing([14.0, 10.0]).show(ui, |ui| {
            ui.label("Nom");
            if ui.add(egui::TextEdit::singleline(&mut n.name).desired_width(320.0)).changed() {
                n.name_touched = true;
            }
            ui.end_row();

            ui.label("Client");
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    category_icon(ui, n.category, 18.0);
                    ui.label(RichText::new(n.category.label()).strong());
                    ui.label(theme::muted(format!("· versions : {}", n.category.versions_label())));
                });
                if n.category == Category::Horizon {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut n.servers_1_8, false, crate::i18n::t("Minecraft 26.3"));
                        ui.selectable_value(&mut n.servers_1_8, true, crate::i18n::t("Moteur 26.3 sur serveurs 1.8.9"));
                    });
                }
                ui.label(theme::small(match n.category {
                    Category::Pomme => crate::i18n::t("PommeMC, un client Minecraft écrit en Rust par l'équipe PommeMC (projet tiers, GPL-3.0), sans JVM : le jeu 26.3, qui rejoint les serveurs de 1.20 à 26.3, et un solo intégré (SteelMC). YOUlauncher télécharge la 26.3 officielle ; PommeMC gère lui-même la connexion Microsoft."),
                    Category::RustCraft => crate::i18n::t("RustCraft, un client Minecraft 1.8.9 écrit en Rust par l'équipe RustCraft (projet tiers, licence non commerciale), sans JVM : menus, serveurs 1.8.9 (Hypixel, etc.). YOUlauncher télécharge la 1.8.9 officielle et lui transmet ton compte Microsoft."),
                    Category::Horizon if n.servers_1_8 => crate::i18n::t("Le moteur Rust 26.3 (ses graphismes, menus et sons) sur les vrais serveurs Minecraft 1.8.9 (Hypixel, etc.), sans JVM : le moteur traduit lui-même le protocole 1.8.9. Ton compte Microsoft pour les serveurs en ligne. Le solo reste un monde 26.3."),
                    Category::Horizon => crate::i18n::t("Horizon, Minecraft 26.3 réécrit en Rust : sans JVM pendant le jeu. Une seule version (26.3), mods natifs uniquement."),
                    Category::Rust189 => crate::i18n::t("Minecraft 1.8.9 réécrit en Rust par YOUlauncher : sans JVM. Prototype : solo en mode créatif, construire et explorer (pas encore de mobs, survie, redstone ni multijoueur). Mondes compatibles 1.8.9."),
                    Category::Leafish => crate::i18n::t("Un client Minecraft écrit en Rust (Leafish), sans JVM. En 1.19.2 : menu titre, Solo (un monde généré par YOUlauncher en Rust, mode créatif, sans mobs) et vrais serveurs 1.19.2. De 1.7.10 à 1.16.5 : serveurs seulement (Hypixel, etc.). Ton compte Microsoft pour les serveurs en ligne."),
                    Category::Official => crate::i18n::t("Le jeu officiel de Mojang, exécuté par Java. Toutes les versions, mods Fabric et Quilt."),
                }));
            });
            ui.end_row();

            if n.multi {
                ui.label("Version");
                egui::ComboBox::from_id_salt("new-multi").width(220.0).selected_text(&n.minecraft).height(320.0).show_ui(ui, |ui| {
                    for v in youlauncher_core::multi::VERSIONS {
                        ui.selectable_value(&mut n.minecraft, v.to_string(), v);
                    }
                });
                ui.end_row();
                if !youlauncher_core::multi::available() {
                    ui.label("");
                    ui.label(RichText::new(crate::i18n::t("youlauncher-multi.exe introuvable à côté de YOUlauncher.exe.")).color(theme::WARNING));
                    ui.end_row();
                }
                return;
            }

            if n.pomme {
                ui.label("Version");
                egui::ComboBox::from_id_salt("new-pomme").width(220.0).selected_text(&n.minecraft).height(320.0).show_ui(ui, |ui| {
                    for v in youlauncher_core::pomme::VERSIONS {
                        ui.selectable_value(&mut n.minecraft, v.to_string(), v);
                    }
                });
                ui.end_row();
                ui.label("PommeMC");
                match youlauncher_core::pomme::installed_version() {
                    Some(v) if youlauncher_core::pomme::available() => {
                        ui.label(v);
                    }
                    _ if youlauncher_core::pomme::available() => {
                        ui.label(theme::muted(crate::i18n::t("compilé (version inconnue)")));
                    }
                    _ => {
                        ui.label(
                            RichText::new(format!("Non compilé : {} introuvable. Lance packaging\\build-pomme.ps1.", youlauncher_core::pomme::exe().display()))
                                .color(theme::WARNING),
                        );
                    }
                }
                ui.end_row();
                ui.label("Compte");
                ui.label(theme::small(crate::i18n::t("PommeMC se connecte lui-même à ton compte Microsoft (menu de PommeMC, jetons dans le Gestionnaire d'identification de Windows).")));
                ui.end_row();
                return;
            }

            if n.rustcraft {
                ui.label("Version");
                ui.label(RichText::new(crate::i18n::t("Minecraft 1.8.9")).strong());
                ui.end_row();
                ui.label("RustCraft");
                match youlauncher_core::rustcraft::installed_version() {
                    Some(v) if youlauncher_core::rustcraft::available() => {
                        ui.label(v);
                    }
                    _ if youlauncher_core::rustcraft::available() => {
                        ui.label(theme::muted(crate::i18n::t("compilé (version inconnue)")));
                    }
                    _ => {
                        ui.label(
                            RichText::new(format!(
                                "Non compilé : {} introuvable. Lance packaging\\build-rustcraft.ps1.",
                                youlauncher_core::rustcraft::exe().display()
                            ))
                            .color(theme::WARNING),
                        );
                    }
                }
                ui.end_row();
                solo_ok = solo_row(ui, &mut n.solo, &mut eula_ticked, eula_accepted);
                return;
            }

            if n.rust189 {
                ui.label("Version");
                ui.label(RichText::new(crate::i18n::t("Minecraft 1.8.9")).strong());
                ui.end_row();
                if !youlauncher_core::rust189::available() {
                    ui.label("");
                    ui.label(RichText::new(crate::i18n::t("youlauncher-189.exe introuvable à côté de YOUlauncher.exe.")).color(theme::WARNING));
                    ui.end_row();
                }
                return;
            }

            if let Some(build_id) = n.horizon.clone() {
                ui.label("Moteur");
                if builds.is_empty() {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(crate::i18n::t("Aucun moteur Rust installé.")).color(theme::WARNING));
                        ui.label(theme::small("Choisis le dossier du moteur (youlauncher-game.exe, youlauncher-prepare.exe, exporters\\…)."));
                        if ui.button(RichText::new(crate::i18n::t("Importer le moteur Rust…")).strong()).clicked() {
                            import_horizon_build(app);
                        }
                    });
                } else {
                    let label = builds.iter().find(|b| b.id == build_id).map(|b| format!("{} · Minecraft {}", b.label(), b.minecraft)).unwrap_or_default();
                    egui::ComboBox::from_id_salt("new-horizon").width(320.0).selected_text(label).show_ui(ui, |ui| {
                        for b in &builds {
                            if ui.selectable_label(b.id == build_id, format!("{} · Minecraft {}", b.label(), b.minecraft)).clicked() {
                                n.horizon = Some(b.id.clone());
                                n.minecraft = b.minecraft.clone();
                            }
                        }
                    });
                }
                ui.end_row();
                return;
            }

            ui.label("Version");
            ui.horizontal(|ui| {
                let versions: Vec<(String, String)> = app
                    .manifest
                    .as_ref()
                    .map(|m| {
                        m.versions
                            .iter()
                            .filter(|v| n.snapshots || v.kind == "release")
                            .map(|v| (v.id.clone(), format!("{}  ·  {}", v.id, v.kind_label())))
                            .collect()
                    })
                    .unwrap_or_default();
                egui::ComboBox::from_id_salt("new-version").width(220.0).selected_text(&n.minecraft).height(320.0).show_ui(ui, |ui| {
                    for (id, label) in &versions {
                        ui.selectable_value(&mut n.minecraft, id.clone(), label);
                    }
                });
                ui.checkbox(&mut n.snapshots, crate::i18n::t("Snapshots et historiques"));
            });
            ui.end_row();

            ui.label("Modloader");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut n.loader, None, "Vanilla");
                for k in LoaderKind::ALL {
                    ui.selectable_value(&mut n.loader, Some(k), k.label());
                }
            });
            ui.end_row();

            if n.loader.is_some() {
                ui.label(crate::i18n::t("Version du loader"));
                match &n.loader_versions {
                    None => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(theme::muted(crate::i18n::t("Recherche…")));
                        });
                    }
                    Some(Err(e)) => {
                        ui.label(RichText::new(e).color(theme::DANGER));
                    }
                    Some(Ok(list)) if list.is_empty() => {
                        ui.label(RichText::new(format!("Pas disponible pour Minecraft {}", n.minecraft)).color(theme::WARNING));
                    }
                    Some(Ok(list)) => {
                        let list = list.clone();
                        egui::ComboBox::from_id_salt("loader-version").width(220.0).selected_text(&n.loader_version).show_ui(ui, |ui| {
                            for v in &list {
                                let label = if v.stable { v.version.clone() } else { format!("{} (bêta)", v.version) };
                                ui.selectable_value(&mut n.loader_version, v.version.clone(), label);
                            }
                        });
                    }
                }
                ui.end_row();
            }
        });
        ui.add_space(6.0);
        if n.horizon.is_none() && !n.rust189 && !n.multi && !n.rustcraft && !n.pomme {
            ui.label(theme::small(crate::i18n::t("Forge et NeoForge arrivent en 0.2.")));
        }
        if !n.name_touched {
            n.name = n.default_name();
        }
        ui.add_space(12.0);
        let engine_ready = match &n.horizon {
            _ if n.multi => youlauncher_core::multi::available(),
            _ if n.rustcraft => youlauncher_core::rustcraft::available(),
            _ if n.pomme => youlauncher_core::pomme::available(),
            _ if n.rust189 => youlauncher_core::rust189::available(),
            Some(id) => builds.iter().any(|b| &b.id == id),
            None => n.loader.is_none() || !n.loader_version.is_empty(),
        };
        let ready = !n.minecraft.is_empty() && !n.name.trim().is_empty() && engine_ready && (!n.rustcraft || solo_ok);
        ui.horizontal(|ui| {
            if theme::primary_button(ui, crate::i18n::t("Créer et installer"), Vec2::new(190.0, 38.0), ready).clicked() {
                create = true;
            }
            if ui.button(crate::i18n::t("Annuler")).clicked() {
                keep = false;
            }
        });
    });
    if create {
        let new = match &n.horizon {
            _ if n.multi => Instance::new_multi(&n.name, &n.minecraft),
            _ if n.rustcraft => Instance { solo: n.solo, ..Instance::new_rustcraft(&n.name) },
            _ if n.pomme => Instance::new_pomme(&n.name, &n.minecraft),
            _ if n.rust189 => Instance::new_rust189(&n.name),
            Some(build) if n.servers_1_8 => Instance::new_horizon_1_8(&n.name, &n.minecraft, build),
            Some(build) => Instance::new_horizon(&n.name, &n.minecraft, build),
            None => Instance::new(&n.name, &n.minecraft, n.loader.map(|kind| Loader { kind, version: n.loader_version.clone() })),
        };
        if new.solo && eula_ticked && !eula_accepted {
            if let Err(e) = app.core.update_settings(|s| s.minecraft_eula_accepted = true) {
                app.report(crate::i18n::t("Réglages"), &e);
            }
        }
        match instance::create(&app.core.dirs, new) {
            Ok(inst) => {
                app.play.category = inst.category();
                app.reload_instances();
                app.install_instance(inst, Verify::Size);
                app.go(Page::Play);
            }
            Err(e) => app.report(crate::i18n::t("Création"), &e),
        }
        keep = false;
    }
    app.play.eula_ticked = eula_ticked;
    if keep {
        app.play.new = Some(n);
    }
}

/// Imports a Horizon build folder and selects it in the open "new instance" dialog.
fn import_horizon_build(app: &mut App) {
    let Some(dir) = rfd::FileDialog::new().set_title(crate::i18n::t("Dossier du moteur Rust")).pick_folder() else { return };
    let core = app.core.clone();
    app.job(
        crate::i18n::t("Importation du moteur Rust"),
        None,
        move |_, _| async move { tokio::task::spawn_blocking(move || youlauncher_core::horizon::import_folder(&core, &dir, None)).await? },
        |app, r| match r {
            Ok(b) => {
                app.notify(Level::Success, format!("{} importé (Minecraft {}).", b.label(), b.minecraft));
                if let Some(n) = app.play.new.as_mut() {
                    n.minecraft = b.minecraft.clone();
                    n.horizon = Some(b.id.clone());
                }
            }
            Err(e) => app.report(crate::i18n::t("Import du moteur Rust"), &e),
        },
    );
}

fn edit_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(mut inst) = app.play.edit.take() else { return };
    let settings = app.core.settings();
    let mut eula_ticked = app.play.eula_ticked;
    let mut solo_ok = true;
    let total = youlauncher_core::settings::total_memory_mb().max(2048);
    let mut keep = true;
    let mut save = false;
    egui::Modal::new(egui::Id::new("edit-instance")).show(ctx, |ui| {
        ui.set_width(560.0);
        ui.label(theme::section(format!("Modifier « {} »", inst.name)));
        ui.label(theme::small(format!("Minecraft {} · {} · dossier {}", inst.shown_version(), inst.loader_label(), inst.id)));
        ui.add_space(10.0);
        egui::Grid::new("edit-grid").num_columns(2).spacing([14.0, 10.0]).show(ui, |ui| {
            ui.label("Nom");
            ui.add(egui::TextEdit::singleline(&mut inst.name).desired_width(340.0));
            ui.end_row();

            if inst.is_rustcraft() {
                solo_ok = solo_row(ui, &mut inst.solo, &mut eula_ticked, settings.minecraft_eula_accepted);
            }

            ui.label(crate::i18n::t("Mémoire"));
            ui.vertical(|ui| {
                let mut custom = inst.max_ram_mb.is_some();
                if ui.checkbox(&mut custom, crate::i18n::t("Personnaliser (sinon réglages globaux)")).changed() {
                    inst.max_ram_mb = custom.then_some(settings.max_ram_mb);
                    inst.min_ram_mb = custom.then_some(settings.min_ram_mb);
                }
                if let (Some(max), Some(min)) = (inst.max_ram_mb.as_mut(), inst.min_ram_mb.as_mut()) {
                    ui.add(egui::Slider::new(max, 512..=total).step_by(256.0).suffix(crate::i18n::t(" Mo")).text("max."));
                    ui.add(egui::Slider::new(min, 256..=(*max)).step_by(256.0).suffix(crate::i18n::t(" Mo")).text("min."));
                }
            });
            ui.end_row();

            ui.label(crate::i18n::t("Arguments JVM"));
            let mut args = inst.jvm_args.clone().unwrap_or_default();
            if ui.add(egui::TextEdit::singleline(&mut args).hint_text(crate::i18n::t("vide = réglages globaux")).desired_width(340.0)).changed() {
                inst.jvm_args = (!args.trim().is_empty()).then_some(args);
            }
            ui.end_row();

            ui.label(crate::i18n::t("Résolution"));
            ui.horizontal(|ui| {
                let mut custom = inst.width.is_some();
                if ui.checkbox(&mut custom, "Personnaliser").changed() {
                    inst.width = custom.then_some(settings.width);
                    inst.height = custom.then_some(settings.height);
                    inst.fullscreen = custom.then_some(settings.fullscreen);
                }
                if let (Some(w), Some(h)) = (inst.width.as_mut(), inst.height.as_mut()) {
                    ui.add(egui::DragValue::new(w).range(320..=7680));
                    ui.label(crate::i18n::t("×"));
                    ui.add(egui::DragValue::new(h).range(240..=4320));
                    let mut fs = inst.fullscreen.unwrap_or(false);
                    if ui.checkbox(&mut fs, crate::i18n::t("Plein écran")).changed() {
                        inst.fullscreen = Some(fs);
                    }
                }
            });
            ui.end_row();

            ui.label("Java");
            ui.vertical(|ui| {
                let mut path = inst.java_path.clone().unwrap_or_default();
                ui.horizontal(|ui| {
                    if ui.add(egui::TextEdit::singleline(&mut path).hint_text(crate::i18n::t("automatique (version requise détectée)")).desired_width(260.0)).changed() {
                        inst.java_path = (!path.trim().is_empty()).then_some(path.clone());
                    }
                    if ui.button(crate::i18n::t("Parcourir…")).clicked() {
                        if let Some(p) = rfd::FileDialog::new().add_filter("Java", &["exe"]).pick_file() {
                            inst.java_path = Some(p.display().to_string());
                        }
                    }
                    if inst.java_path.is_some() && ui.button("Auto").clicked() {
                        inst.java_path = None;
                    }
                });
                ui.label(theme::small(crate::i18n::t("Automatique : le Java exact demandé par la version, téléchargé chez Mojang s'il manque.")));
            });
            ui.end_row();
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if theme::primary_button(ui, "Enregistrer", Vec2::new(150.0, 38.0), !inst.name.trim().is_empty() && solo_ok).clicked() {
                save = true;
            }
            if ui.button(crate::i18n::t("Annuler")).clicked() {
                keep = false;
            }
        });
    });
    app.play.eula_ticked = eula_ticked;
    if save {
        if inst.solo && eula_ticked && !settings.minecraft_eula_accepted {
            if let Err(e) = app.core.update_settings(|s| s.minecraft_eula_accepted = true) {
                app.report(crate::i18n::t("Réglages"), &e);
            }
        }
        inst.name = inst.name.trim().to_string();
        match instance::save(&app.core.dirs, &inst) {
            Ok(()) => {
                app.notify(Level::Success, crate::i18n::t("Instance enregistrée."));
                app.reload_instances();
            }
            Err(e) => app.report("Enregistrement", &e),
        }
        keep = false;
    }
    if keep {
        app.play.edit = Some(inst);
    }
}

fn duplicate_dialog(app: &mut App, ctx: &egui::Context) {
    let Some((id, mut name)) = app.play.duplicate.take() else { return };
    let mut keep = true;
    let mut go = false;
    egui::Modal::new(egui::Id::new("dup-instance")).show(ctx, |ui| {
        ui.set_width(420.0);
        ui.label(theme::section(crate::i18n::t("Dupliquer l'instance")));
        ui.add_space(6.0);
        ui.add(egui::TextEdit::singleline(&mut name).desired_width(380.0));
        ui.label(theme::small(crate::i18n::t("Mods, mondes, réglages et captures sont copiés.")));
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if theme::primary_button(ui, crate::i18n::t("Dupliquer"), Vec2::new(140.0, 36.0), !name.trim().is_empty()).clicked() {
                go = true;
            }
            if ui.button(crate::i18n::t("Annuler")).clicked() {
                keep = false;
            }
        });
    });
    if go {
        let core = app.core.clone();
        let new_name = name.clone();
        let id = id.clone();
        app.job(
            format!("Copie de l'instance ({new_name})"),
            None,
            move |_, _| async move { tokio::task::spawn_blocking(move || instance::duplicate(&core.dirs, &id, &new_name)).await? },
            |app, r| match r {
                Ok(i) => {
                    app.notify(Level::Success, format!("« {} » créée.", i.name));
                    app.reload_instances();
                }
                Err(e) => app.report("Duplication", &e),
            },
        );
        keep = false;
    }
    if keep {
        app.play.duplicate = Some((id, name));
    }
}

fn log_window(app: &mut App, ctx: &egui::Context) {
    if !app.play.log_open {
        return;
    }
    let Some(game) = app.last_game.clone() else {
        app.play.log_open = false;
        return;
    };
    let mut open = true;
    egui::Window::new(format!("Journal — {}", game.instance_name))
        .open(&mut open)
        .default_size([760.0, 440.0])
        .resizable(true)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Copier").clicked() {
                    ctx.copy_text(game.log_lines().join("\n"));
                }
                if let Some(inst) = app.instance(&game.instance_id).cloned() {
                    if ui.button(crate::i18n::t("Ouvrir le dossier des journaux")).clicked() {
                        let _ = youlauncher_core::paths::reveal(&inst.dir(&app.core.dirs).join("logs"));
                    }
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                for line in game.log_lines() {
                    let color = if line.contains("ERROR") || line.contains("Exception") {
                        theme::DANGER
                    } else if line.contains("WARN") {
                        theme::WARNING
                    } else {
                        theme::TEXT
                    };
                    ui.label(RichText::new(line).monospace().size(12.0).color(color));
                }
            });
        });
    app.play.log_open = open;
}

/// A compact card for the home page's quick access grid.
pub fn quick_card(app: &mut App, ui: &mut egui::Ui, inst: &Instance, width: f32) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 76.0), egui::Sense::click());
    let hover = ui.ctx().animate_bool(resp.id, resp.hovered());
    ui.painter().rect(rect, 12.0, theme::lerp_color(theme::CARD, theme::CARD_HOVER, hover), Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    let inner = Rect::from_min_max(rect.min + Vec2::splat(12.0), rect.max - Vec2::new(56.0, 12.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(Layout::left_to_right(Align::Center)));
    child.set_clip_rect(inner);
    instance_tile(&mut child, inst, 48.0);
    child.vertical(|ui| {
        ui.add(egui::Label::new(RichText::new(&inst.name).font(theme::bold(14.5))).truncate());
        ui.add(egui::Label::new(theme::small(format!("{} · {}", inst.shown_version(), inst.loader_label()))).truncate());
    });
    let play = Rect::from_center_size(Pos2::new(rect.right() - 30.0, rect.center().y), Vec2::splat(34.0));
    ui.painter().circle_filled(play.center(), 17.0, theme::lerp_color(ACCENT.linear_multiply(0.25), ACCENT, hover));
    icons::paint(ui.painter(), play.shrink(10.0), Icon::Play, Color32::WHITE);
    if resp.on_hover_text("Jouer").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        app.launch(inst.clone(), None);
    }
}
