//! "Jouer": the instances, creating and editing them, and the running game's log.

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Pos2, Rect, RichText, Stroke, StrokeKind, Vec2};
use youlauncher_core::download::Verify;
use youlauncher_core::instance::{self, Instance, Loader};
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
}

/// RustCraft's solo world: Mojang's official 1.8.9 server on this computer, which needs the
/// Minecraft EULA accepted once. Returns whether the choice can be saved.
fn solo_row(ui: &mut egui::Ui, solo: &mut bool, eula_ticked: &mut bool, accepted: bool) -> bool {
    ui.label("Solo");
    ui.vertical(|ui| {
        ui.checkbox(solo, "Monde solo (bouton Singleplayer de RustCraft)");
        ui.label(theme::small(
            "Le vrai serveur 1.8.9 de Mojang tourne sur ce PC pendant la partie (hors ligne, invisible depuis le réseau) ; le monde est rangé dans l'instance et sauvegardé à la fermeture du jeu.",
        ));
        if *solo && !accepted {
            ui.horizontal(|ui| {
                ui.checkbox(eula_ticked, "J'accepte le CLUF de Minecraft");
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
        }
    }
    fn default_name(&self) -> String {
        if self.rustcraft {
            return "RustCraft 1.8.9".into();
        }
        if self.servers_1_8 {
            return "Rust 1.8.9".into();
        }
        if self.multi {
            return if self.minecraft == "1.19.2" { "Rust 1.19.2".into() } else { format!("Rust {} multijoueur", self.minecraft) };
        }
        if self.rust189 {
            return "Rust 1.8.9".into();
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
        ui.vertical(|ui| header(ui, "Jouer", "Tes instances : chacune a ses propres mods, mondes, réglages et captures."));
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            if icons::text_button(ui, Icon::Plus, "Nouvelle instance").clicked() {
                open_new(app, None);
            }
            if icons::text_button(ui, Icon::Folder, "Importer (.zip)").clicked() {
                import_zip(app);
            }
        });
    });

    if let Some(game) = app.last_game.clone() {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let running = game.is_running();
                theme::dot(ui, if running { theme::SUCCESS } else { MUTED });
                ui.label(theme::section(format!("{} — {}", game.instance_name, if running { "en cours" } else { "terminé" })));
                if let Some(msg) = game.exit_message() {
                    ui.label(theme::muted(msg));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if running && ui.button("Arrêter le jeu").clicked() {
                        if let Err(e) = game.kill() {
                            app.report("Arrêt du jeu", &e);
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

    if app.instances.is_empty() {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::section("Aucune instance"));
            ui.label(theme::muted("Crée ta première instance : choisis une version de Minecraft et, si tu veux des mods, Fabric ou Quilt."));
            ui.add_space(8.0);
            if theme::primary_button(ui, "Créer une instance", Vec2::new(200.0, 40.0), true).clicked() {
                open_new(app, None);
            }
        });
        return;
    }

    let instances = app.instances.clone();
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
                        theme::badge(ui, "En jeu", theme::SUCCESS);
                    } else if busy {
                        theme::badge(ui, "Préparation…", ACCENT2);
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
                    if ui.button("Ouvrir le dossier").clicked() {
                        if let Err(e) = youlauncher_core::paths::reveal(&inst.game_dir(&app.core.dirs)) {
                            app.report("Ouverture", &e);
                        }
                        ui.close_menu();
                    }
                    if ui.button("Dupliquer…").clicked() {
                        app.play.duplicate = Some((inst.id.clone(), format!("{} (copie)", inst.name)));
                        ui.close_menu();
                    }
                    if ui.button("Exporter (.zip)…").clicked() {
                        export_zip(app, inst);
                        ui.close_menu();
                    }
                    if ui.button("Réparer (revérifier tous les fichiers)").clicked() {
                        app.install_instance(inst.clone(), Verify::Full);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button(RichText::new("Supprimer…").color(theme::DANGER)).clicked() {
                        let (id, name) = (inst.id.clone(), inst.name.clone());
                        app.ask(
                            format!("Supprimer « {name} » ?"),
                            "L'instance, ses mods, mondes et réglages vont dans la corbeille de Windows. Les fichiers du jeu partagés restent.",
                            "Mettre à la corbeille",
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
                if icons::button(ui, Icon::Settings, "Modifier l'instance").clicked() {
                    app.play.edit = Some(inst.clone());
                }
                if theme::primary_button(ui, if running { "En jeu" } else { "JOUER" }, Vec2::new(120.0, 40.0), !running && !busy).clicked() {
                    app.launch(inst.clone(), None);
                }
            });
        });
    });
}

/// What runs this instance, said plainly: the JVM or native Rust.
pub fn engine_badge(ui: &mut egui::Ui, inst: &Instance) {
    if inst.is_multi() {
        theme::badge(ui, "Rust natif · sans JVM · serveurs", theme::SUCCESS)
            .on_hover_text(if inst.minecraft == "1.19.2" { "Client Minecraft 1.19.2 écrit en Rust (Leafish) : menu titre, Solo (monde Rust de YOUlauncher, créatif) et vrais serveurs 1.19.2." } else { "Client Minecraft écrit en Rust (Leafish) : rejoint les vrais serveurs de cette version. Pas de solo." });
    } else if inst.is_rustcraft() {
        let version = youlauncher_core::rustcraft::installed_version().unwrap_or_else(|| "non compilé".into());
        theme::badge(ui, "Rust natif · sans JVM · RustCraft", theme::SUCCESS).on_hover_text(format!(
            "RustCraft ({version}) : client Minecraft 1.8.9 écrit en Rust par l'équipe RustCraft (projet tiers, licence non commerciale). Ton compte Microsoft et la 1.8.9 officielle téléchargée par YOUlauncher."
        ));
    } else if inst.is_rust189() {
        theme::badge(ui, "Rust natif · sans JVM · prototype", theme::SUCCESS)
            .on_hover_text("Minecraft 1.8.9 réécrit en Rust par YOUlauncher : solo, mode créatif. Pas encore de mobs, survie, redstone ni multijoueur.");
    } else if inst.horizon_build().is_some() && inst.servers.is_some() {
        theme::badge(ui, "Rust natif · moteur 26.3 · serveurs 1.8.9", theme::SUCCESS)
            .on_hover_text("Le moteur Rust 26.3 sur les serveurs Minecraft 1.8.9 : il traduit leur protocole, sans JVM.");
    } else if inst.horizon_build().is_some() {
        theme::badge(ui, "Rust natif · sans JVM", theme::SUCCESS)
            .on_hover_text("Minecraft réécrit en Rust : le jeu tourne nativement, sans machine virtuelle Java.");
    } else {
        theme::badge(ui, "Java Edition · JVM", MUTED)
            .on_hover_text("Ce jeu tourne sur la machine virtuelle Java : YOUlauncher (Rust) le prépare et le lance.");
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

pub fn open_new(app: &mut App, minecraft: Option<&str>) {
    let default = minecraft
        .map(str::to_string)
        .or_else(|| app.manifest.as_ref().map(|m| m.latest.release.clone()))
        .unwrap_or_default();
    app.play.new = Some(NewInstance::with(&default));
    if app.page != Page::Play && minecraft.is_none() {
        app.go(Page::Play);
    }
}

fn import_zip(app: &mut App) {
    let Some(path) = rfd::FileDialog::new().add_filter("Instance YOUlauncher", &["zip"]).pick_file() else { return };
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
    let Some(path) = rfd::FileDialog::new().set_file_name(format!("{}.zip", youlauncher_core::util::slug(&inst.name))).add_filter("Archive ZIP", &["zip"]).save_file() else {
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
        ui.label(theme::section("Nouvelle instance"));
        ui.add_space(8.0);
        egui::Grid::new("new-grid").num_columns(2).spacing([14.0, 10.0]).show(ui, |ui| {
            ui.label("Nom");
            if ui.add(egui::TextEdit::singleline(&mut n.name).desired_width(320.0)).changed() {
                n.name_touched = true;
            }
            ui.end_row();

            ui.label("Moteur");
            ui.vertical(|ui| {
                // 0 = Java Edition, 1 = Rust 26.3, 2 = Rust 1.8.9 solo, 3 = Rust multiplayer client,
                // 4 = the Rust 26.3 engine on 1.8.9 servers, 5 = RustCraft 1.8.9.
                let before = if n.rustcraft { 5 } else if n.servers_1_8 { 4 } else if n.multi { 3 } else if n.rust189 { 2 } else if n.horizon.is_some() { 1 } else { 0 };
                let mut engine = before;
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut engine, 0, "Java Edition (JVM)");
                    ui.selectable_value(&mut engine, 4, "Rust 1.8.9 (moteur 26.3)");
                    ui.selectable_value(&mut engine, 1, "Rust natif 26.3");
                });
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut engine, 3, "Rust 1.19.2 et serveurs (Leafish)");
                    ui.selectable_value(&mut engine, 2, "Rust 1.8.9 solo (prototype)");
                    ui.selectable_value(&mut engine, 5, "RustCraft 1.8.9");
                });
                if engine != before {
                    n.rust189 = engine == 2;
                    n.multi = engine == 3;
                    n.servers_1_8 = engine == 4;
                    n.rustcraft = engine == 5;
                    n.horizon = if engine == 1 || engine == 4 { builds.first().map(|b| b.id.clone()).or(Some(String::new())) } else { None };
                    match engine {
                        1 | 4 => {
                            if let Some(b) = builds.first() {
                                n.minecraft = b.minecraft.clone();
                            }
                        }
                        2 => n.minecraft = "1.8.9".into(),
                        5 => n.minecraft = youlauncher_core::rustcraft::VERSION.into(),
                        3 => n.minecraft = "1.19.2".into(),
                        _ => {}
                    }
                    n.loader = None;
                }
                ui.label(theme::small(match engine {
                    5 => "RustCraft, un client Minecraft 1.8.9 écrit en Rust par l'équipe RustCraft (projet tiers, licence non commerciale), sans JVM : menus, serveurs 1.8.9 (Hypixel, etc.). YOUlauncher télécharge la 1.8.9 officielle et lui transmet ton compte Microsoft.",
                    4 => "Le moteur Rust 26.3 de YOUlauncher (ses graphismes, menus et sons) sur les vrais serveurs Minecraft 1.8.9 (Hypixel, etc.), sans JVM : le moteur traduit lui-même le protocole 1.8.9. Ton compte Microsoft pour les serveurs en ligne. Le solo reste un monde 26.3.",
                    1 => "Moteur Rust de YOUlauncher : sans JVM pendant le jeu. Une seule version (26.3), mods natifs uniquement.",
                    2 => "Minecraft 1.8.9 réécrit en Rust par YOUlauncher : sans JVM. Prototype : solo en mode créatif, construire et explorer (pas encore de mobs, survie, redstone ni multijoueur). Mondes compatibles 1.8.9.",
                    3 => "Un client Minecraft écrit en Rust (Leafish), sans JVM. En 1.19.2 : menu titre, Solo (un monde généré par YOUlauncher en Rust, mode créatif, sans mobs) et vrais serveurs 1.19.2. De 1.7.10 à 1.16.5 : serveurs seulement (Hypixel, etc.). Ton compte Microsoft pour les serveurs en ligne.",
                    _ => "Le jeu officiel de Mojang, exécuté par Java. Toutes les versions, mods Fabric et Quilt.",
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
                    ui.label(RichText::new("youlauncher-multi.exe introuvable à côté de YOUlauncher.exe.").color(theme::WARNING));
                    ui.end_row();
                }
                return;
            }

            if n.rustcraft {
                ui.label("Version");
                ui.label(RichText::new("Minecraft 1.8.9").strong());
                ui.end_row();
                ui.label("RustCraft");
                match youlauncher_core::rustcraft::installed_version() {
                    Some(v) if youlauncher_core::rustcraft::available() => {
                        ui.label(v);
                    }
                    _ if youlauncher_core::rustcraft::available() => {
                        ui.label(theme::muted("compilé (version inconnue)"));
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
                ui.label(RichText::new("Minecraft 1.8.9").strong());
                ui.end_row();
                if !youlauncher_core::rust189::available() {
                    ui.label("");
                    ui.label(RichText::new("youlauncher-189.exe introuvable à côté de YOUlauncher.exe.").color(theme::WARNING));
                    ui.end_row();
                }
                return;
            }

            if let Some(build_id) = n.horizon.clone() {
                ui.label("Moteur");
                if builds.is_empty() {
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Aucun moteur Rust installé.").color(theme::WARNING));
                        ui.label(theme::small("Choisis le dossier du moteur (youlauncher-game.exe, youlauncher-prepare.exe, exporters\\…)."));
                        if ui.button(RichText::new("Importer le moteur Rust…").strong()).clicked() {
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
                ui.checkbox(&mut n.snapshots, "Snapshots et historiques");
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
                ui.label("Version du loader");
                match &n.loader_versions {
                    None => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(theme::muted("Recherche…"));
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
        if n.horizon.is_none() && !n.rust189 && !n.multi && !n.rustcraft {
            ui.label(theme::small("Forge et NeoForge arrivent en 0.2."));
        }
        if !n.name_touched {
            n.name = n.default_name();
        }
        ui.add_space(12.0);
        let engine_ready = match &n.horizon {
            _ if n.multi => youlauncher_core::multi::available(),
            _ if n.rustcraft => youlauncher_core::rustcraft::available(),
            _ if n.rust189 => youlauncher_core::rust189::available(),
            Some(id) => builds.iter().any(|b| &b.id == id),
            None => n.loader.is_none() || !n.loader_version.is_empty(),
        };
        let ready = !n.minecraft.is_empty() && !n.name.trim().is_empty() && engine_ready && (!n.rustcraft || solo_ok);
        ui.horizontal(|ui| {
            if theme::primary_button(ui, "Créer et installer", Vec2::new(190.0, 38.0), ready).clicked() {
                create = true;
            }
            if ui.button("Annuler").clicked() {
                keep = false;
            }
        });
    });
    if create {
        let new = match &n.horizon {
            _ if n.multi => Instance::new_multi(&n.name, &n.minecraft),
            _ if n.rustcraft => Instance { solo: n.solo, ..Instance::new_rustcraft(&n.name) },
            _ if n.rust189 => Instance::new_rust189(&n.name),
            Some(build) if n.servers_1_8 => Instance::new_horizon_1_8(&n.name, &n.minecraft, build),
            Some(build) => Instance::new_horizon(&n.name, &n.minecraft, build),
            None => Instance::new(&n.name, &n.minecraft, n.loader.map(|kind| Loader { kind, version: n.loader_version.clone() })),
        };
        if new.solo && eula_ticked && !eula_accepted {
            if let Err(e) = app.core.update_settings(|s| s.minecraft_eula_accepted = true) {
                app.report("Réglages", &e);
            }
        }
        match instance::create(&app.core.dirs, new) {
            Ok(inst) => {
                app.reload_instances();
                app.install_instance(inst, Verify::Size);
                app.go(Page::Play);
            }
            Err(e) => app.report("Création", &e),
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
    let Some(dir) = rfd::FileDialog::new().set_title("Dossier du moteur Rust").pick_folder() else { return };
    let core = app.core.clone();
    app.job(
        "Importation du moteur Rust",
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
            Err(e) => app.report("Import du moteur Rust", &e),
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

            ui.label("Mémoire");
            ui.vertical(|ui| {
                let mut custom = inst.max_ram_mb.is_some();
                if ui.checkbox(&mut custom, "Personnaliser (sinon réglages globaux)").changed() {
                    inst.max_ram_mb = custom.then_some(settings.max_ram_mb);
                    inst.min_ram_mb = custom.then_some(settings.min_ram_mb);
                }
                if let (Some(max), Some(min)) = (inst.max_ram_mb.as_mut(), inst.min_ram_mb.as_mut()) {
                    ui.add(egui::Slider::new(max, 512..=total).step_by(256.0).suffix(" Mo").text("max."));
                    ui.add(egui::Slider::new(min, 256..=(*max)).step_by(256.0).suffix(" Mo").text("min."));
                }
            });
            ui.end_row();

            ui.label("Arguments JVM");
            let mut args = inst.jvm_args.clone().unwrap_or_default();
            if ui.add(egui::TextEdit::singleline(&mut args).hint_text("vide = réglages globaux").desired_width(340.0)).changed() {
                inst.jvm_args = (!args.trim().is_empty()).then_some(args);
            }
            ui.end_row();

            ui.label("Résolution");
            ui.horizontal(|ui| {
                let mut custom = inst.width.is_some();
                if ui.checkbox(&mut custom, "Personnaliser").changed() {
                    inst.width = custom.then_some(settings.width);
                    inst.height = custom.then_some(settings.height);
                    inst.fullscreen = custom.then_some(settings.fullscreen);
                }
                if let (Some(w), Some(h)) = (inst.width.as_mut(), inst.height.as_mut()) {
                    ui.add(egui::DragValue::new(w).range(320..=7680));
                    ui.label("×");
                    ui.add(egui::DragValue::new(h).range(240..=4320));
                    let mut fs = inst.fullscreen.unwrap_or(false);
                    if ui.checkbox(&mut fs, "Plein écran").changed() {
                        inst.fullscreen = Some(fs);
                    }
                }
            });
            ui.end_row();

            ui.label("Java");
            ui.vertical(|ui| {
                let mut path = inst.java_path.clone().unwrap_or_default();
                ui.horizontal(|ui| {
                    if ui.add(egui::TextEdit::singleline(&mut path).hint_text("automatique (version requise détectée)").desired_width(260.0)).changed() {
                        inst.java_path = (!path.trim().is_empty()).then_some(path.clone());
                    }
                    if ui.button("Parcourir…").clicked() {
                        if let Some(p) = rfd::FileDialog::new().add_filter("Java", &["exe"]).pick_file() {
                            inst.java_path = Some(p.display().to_string());
                        }
                    }
                    if inst.java_path.is_some() && ui.button("Auto").clicked() {
                        inst.java_path = None;
                    }
                });
                ui.label(theme::small("Automatique : le Java exact demandé par la version, téléchargé chez Mojang s'il manque."));
            });
            ui.end_row();
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if theme::primary_button(ui, "Enregistrer", Vec2::new(150.0, 38.0), !inst.name.trim().is_empty() && solo_ok).clicked() {
                save = true;
            }
            if ui.button("Annuler").clicked() {
                keep = false;
            }
        });
    });
    app.play.eula_ticked = eula_ticked;
    if save {
        if inst.solo && eula_ticked && !settings.minecraft_eula_accepted {
            if let Err(e) = app.core.update_settings(|s| s.minecraft_eula_accepted = true) {
                app.report("Réglages", &e);
            }
        }
        inst.name = inst.name.trim().to_string();
        match instance::save(&app.core.dirs, &inst) {
            Ok(()) => {
                app.notify(Level::Success, "Instance enregistrée.");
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
        ui.label(theme::section("Dupliquer l'instance"));
        ui.add_space(6.0);
        ui.add(egui::TextEdit::singleline(&mut name).desired_width(380.0));
        ui.label(theme::small("Mods, mondes, réglages et captures sont copiés."));
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if theme::primary_button(ui, "Dupliquer", Vec2::new(140.0, 36.0), !name.trim().is_empty()).clicked() {
                go = true;
            }
            if ui.button("Annuler").clicked() {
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
                    if ui.button("Ouvrir le dossier des journaux").clicked() {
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
