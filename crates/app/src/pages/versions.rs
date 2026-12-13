//! "Versions officielles": the versions in the official launcher's folder (`.minecraft`), and
//! Fabric, Quilt, Forge or NeoForge added on one of them. Downloading a version, and playing it,
//! goes through the official launcher (it checks the player owns the game): YOUlauncher only
//! adds a loader on a version already there.

use std::path::PathBuf;

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, RichText, Vec2};
use youlauncher_core::official::{self, Kind, Modded, Offer, Version};

use crate::app::{header, App, Level};
use crate::icons::{self, Icon};
use crate::theme::{self, ACCENT, ACCENT2, MUTED};

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Filter {
    #[default]
    All,
    Vanilla,
    Modded,
}

#[derive(Default)]
pub struct State {
    /// The folder the list was read from.
    loaded_for: Option<PathBuf>,
    list: Vec<Version>,
    filter: Filter,
    snapshots: bool,
    pub add: Option<AddLoader>,
}

/// The "add a loader" dialog.
pub struct AddLoader {
    minecraft: String,
    loader: Modded,
    offers: Option<Result<Vec<Offer>, String>>,
    fetched_for: Option<(Modded, String)>,
    version: String,
}

impl State {
    /// Reads the folder again next frame.
    pub fn invalidate(&mut self) {
        self.loaded_for = None;
    }
}

fn kind_style(kind: Kind) -> (Color32, &'static str) {
    match kind {
        Kind::Vanilla => (Color32::from_rgb(76, 175, 80), "Vanilla"),
        Kind::Loader(Modded::Fabric) => (Color32::from_rgb(196, 160, 104), "Fabric"),
        Kind::Loader(Modded::Quilt) => (Color32::from_rgb(150, 110, 255), "Quilt"),
        Kind::Loader(Modded::Forge) => (Color32::from_rgb(220, 120, 60), "Forge"),
        Kind::Loader(Modded::NeoForge) => (Color32::from_rgb(230, 150, 50), "NeoForge"),
        Kind::Other => (Color32::from_rgb(120, 140, 170), "Profil modifié"),
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            header(
                ui,
                crate::i18n::t("Versions officielles"),
                crate::i18n::t("Les versions de ton dossier Minecraft. Ajoute Fabric, Quilt, Forge ou NeoForge sur une version déjà téléchargée. Pour télécharger une autre version, passe par le launcher officiel : il vérifie que tu possèdes le jeu."),
            )
        });
    });
    let dir = official::dir(&app.core);
    ui.horizontal(|ui| {
        icons::paint(ui.painter(), egui::Rect::from_center_size(ui.cursor().min + Vec2::new(9.0, 12.0), Vec2::splat(16.0)), Icon::Folder, MUTED());
        ui.add_space(22.0);
        ui.label(theme::muted(dir.as_ref().map(|d| d.display().to_string()).unwrap_or_else(|| crate::i18n::t("dossier introuvable").into())));
        if ui.small_button(crate::i18n::t("Changer…")).clicked() {
            choose_dir(app);
        }
        if let Some(d) = &dir {
            if ui.small_button(crate::i18n::t("Ouvrir")).clicked() {
                let _ = youlauncher_core::paths::reveal(d);
            }
        }
        if ui.small_button(crate::i18n::t("Actualiser")).clicked() {
            app.versions.invalidate();
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if theme::primary_button(ui, crate::i18n::t("Ouvrir le launcher officiel"), Vec2::new(230.0, 38.0), true)
                .on_hover_text(crate::i18n::t("Pour télécharger une version, et pour jouer aux versions officielles avec ton compte Microsoft."))
                .clicked()
            {
                open_launcher(app);
            }
        });
    });
    ui.add_space(10.0);

    let Some(dir) = dir.filter(|d| official::is_game_dir(d)) else {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::section(crate::i18n::t("Aucun dossier Minecraft ici")));
            ui.label(theme::muted(crate::i18n::t("Installe le launcher officiel de Mojang et lance-le une fois, ou choisis le dossier où il range le jeu (« .minecraft »).")));
            ui.add_space(8.0);
            if ui.button(crate::i18n::t("Choisir le dossier…")).clicked() {
                choose_dir(app);
            }
        });
        return;
    };
    if app.versions.loaded_for.as_ref() != Some(&dir) {
        app.versions.list = official::installed(&dir);
        app.versions.loaded_for = Some(dir.clone());
    }

    // Snapshots and old versions hidden unless asked, in the counts too.
    let snapshots = app.versions.snapshots;
    let listed: Vec<&Version> = app.versions.list.iter().filter(|v| snapshots || v.kind != Kind::Vanilla || v.release_type == "release").collect();
    let all = listed.len();
    let vanilla = listed.iter().filter(|v| v.kind == Kind::Vanilla).count();
    ui.horizontal(|ui| {
        for (filter, label) in [
            (Filter::All, format!("{} ({all})", crate::i18n::t("Toutes"))),
            (Filter::Vanilla, format!("Vanilla ({vanilla})")),
            (Filter::Modded, format!("{} ({})", crate::i18n::t("Avec mods"), all - vanilla)),
        ] {
            ui.selectable_value(&mut app.versions.filter, filter, label);
        }
        ui.add_space(12.0);
        ui.checkbox(&mut app.versions.snapshots, crate::i18n::t("Snapshots et anciennes"));
    });
    ui.add_space(8.0);

    let filter = app.versions.filter;
    let shown: Vec<Version> = listed
        .into_iter()
        .filter(|v| match filter {
            Filter::All => true,
            Filter::Vanilla => v.kind == Kind::Vanilla,
            Filter::Modded => v.kind != Kind::Vanilla,
        })
        .cloned()
        .collect();
    if shown.is_empty() {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::section(crate::i18n::t("Aucune version")));
            ui.label(theme::muted(crate::i18n::t("Télécharge une version dans le launcher officiel (lance-la une fois), puis reviens ici pour y ajouter des mods.")));
        });
        return;
    }
    for v in &shown {
        ui.push_id(&v.id, |ui| version_row(app, ui, v, &dir));
        ui.add_space(8.0);
    }
}

fn version_row(app: &mut App, ui: &mut egui::Ui, v: &Version, dir: &std::path::Path) {
    let (color, kind_label) = kind_style(v.kind);
    theme::card().inner_margin(egui::Margin::symmetric(16, 12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (tile, _) = ui.allocate_exact_size(Vec2::splat(44.0), egui::Sense::hover());
            theme::gradient_rect(ui.painter(), tile, color, color.gamma_multiply(0.6), CornerRadius::same(10));
            let letter = kind_label.chars().next().unwrap_or('?').to_string();
            ui.painter().text(tile.center(), egui::Align2::CENTER_CENTER, letter, theme::bold(20.0), Color32::WHITE);
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(&v.id).font(theme::bold(15.5)));
                ui.horizontal(|ui| {
                    theme::badge(ui, kind_label, color);
                    if v.kind != Kind::Vanilla {
                        theme::badge(ui, &format!("Minecraft {}", v.minecraft), ACCENT2());
                    } else if v.release_type != "release" {
                        theme::badge(ui, youlauncher_core::manifest::kind_label(&v.release_type), theme::WARNING());
                    }
                    if !v.complete {
                        theme::badge(ui, crate::i18n::t("pas encore téléchargée"), MUTED())
                            .on_hover_text(crate::i18n::t("Lance-la une fois dans le launcher officiel : il télécharge le jeu."));
                    }
                });
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(crate::i18n::t("Jouer (launcher officiel)")).clicked() {
                    open_launcher(app);
                }
                if v.kind == Kind::Vanilla {
                    let enabled = v.complete;
                    ui.add_enabled_ui(enabled, |ui| {
                        ui.menu_button(RichText::new(crate::i18n::t("Ajouter des mods  ▾")).color(ACCENT()), |ui| {
                            for loader in Modded::ALL {
                                if ui.button(loader.label()).clicked() {
                                    app.versions.add = Some(AddLoader { minecraft: v.id.clone(), loader, offers: None, fetched_for: None, version: String::new() });
                                    ui.close_menu();
                                }
                            }
                        });
                    })
                    .response
                    .on_disabled_hover_text(crate::i18n::t("Télécharge d'abord cette version dans le launcher officiel."));
                }
                if icons::button(ui, Icon::Folder, crate::i18n::t("Ouvrir son dossier")).clicked() {
                    let _ = youlauncher_core::paths::reveal(&dir.join("versions").join(&v.id));
                }
            });
        });
    });
}

fn choose_dir(app: &mut App) {
    let Some(picked) = rfd::FileDialog::new().set_title(crate::i18n::t("Dossier Minecraft (.minecraft)")).pick_folder() else { return };
    let value = (Some(&picked) != official::default_dir().as_ref()).then(|| picked.display().to_string());
    match app.core.update_settings(|s| s.minecraft_dir = value) {
        Ok(()) => app.versions.invalidate(),
        Err(e) => app.report(crate::i18n::t("Réglages"), &e),
    }
}

fn open_launcher(app: &mut App) {
    match official::open_launcher() {
        Ok(()) => app.notify(Level::Info, crate::i18n::t("Le launcher officiel s'ouvre.")),
        Err(e) => app.report(crate::i18n::t("Launcher officiel"), &e),
    }
}

/// The "add a loader" dialog, drawn above every page.
pub fn dialogs(app: &mut App, ctx: &egui::Context) {
    let Some(mut add) = app.versions.add.take() else { return };
    let key = (add.loader, add.minecraft.clone());
    if add.fetched_for.as_ref() != Some(&key) {
        add.fetched_for = Some(key.clone());
        add.offers = None;
        let core = app.core.clone();
        let (loader, minecraft) = key.clone();
        app.run(async move { official::offers(&core, loader, &minecraft).await }, move |app, r| {
            if let Some(add) = app.versions.add.as_mut() {
                if add.fetched_for.as_ref() == Some(&key) {
                    let r = r.map_err(|e| format!("{e:#}"));
                    if let Ok(list) = &r {
                        add.version = list.iter().find(|o| o.stable).or(list.first()).map(|o| o.version.clone()).unwrap_or_default();
                    }
                    add.offers = Some(r);
                }
            }
        });
    }
    let mut keep = true;
    let mut install = false;
    egui::Modal::new(egui::Id::new("add-loader")).show(ctx, |ui| {
        ui.set_width(500.0);
        ui.label(theme::section(format!("{} {} Minecraft {}", add.loader.label(), crate::i18n::t("pour"), add.minecraft)));
        ui.label(theme::small(match add.loader {
            Modded::Fabric | Modded::Quilt => crate::i18n::t("Son profil est ajouté au dossier Minecraft et une installation apparaît dans le launcher officiel. Mets tes mods dans le dossier mods du jeu."),
            Modded::Forge | Modded::NeoForge => crate::i18n::t("Son installateur officiel est téléchargé et lancé avec le Java de cette version : il ajoute la version et son installation au launcher officiel. Compte une à plusieurs minutes."),
        }));
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label("Version");
            match &add.offers {
                None => {
                    ui.spinner();
                    ui.label(theme::muted(crate::i18n::t("Recherche…")));
                }
                Some(Err(e)) => {
                    ui.label(RichText::new(e).color(theme::DANGER()));
                }
                Some(Ok(list)) if list.is_empty() => {
                    ui.label(RichText::new(format!("{} {} Minecraft {}", add.loader.label(), crate::i18n::t("n'existe pas pour"), add.minecraft)).color(theme::WARNING()));
                }
                Some(Ok(list)) => {
                    let list = list.clone();
                    egui::ComboBox::from_id_salt("loader-offer").width(260.0).height(320.0).selected_text(&add.version).show_ui(ui, |ui| {
                        for o in &list {
                            let label = if o.stable { format!("{}  ✓", o.version) } else { o.version.clone() };
                            ui.selectable_value(&mut add.version, o.version.clone(), label);
                        }
                    });
                    ui.label(theme::small(crate::i18n::t("✓ = stable / recommandée")));
                }
            }
        });
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if theme::primary_button(ui, crate::i18n::t("Installer"), Vec2::new(150.0, 38.0), !add.version.is_empty()).clicked() {
                install = true;
            }
            if ui.button(crate::i18n::t("Annuler")).clicked() {
                keep = false;
            }
        });
    });
    if install {
        let Some(dir) = official::dir(&app.core) else {
            app.notify(Level::Error, crate::i18n::t("Dossier Minecraft introuvable."));
            return;
        };
        let (loader, minecraft, version) = (add.loader, add.minecraft.clone(), add.version.clone());
        let title = format!("{} {version} pour Minecraft {minecraft}", loader.label());
        app.job(
            title.clone(),
            None,
            move |core, job| async move { official::add_loader(&core, &job, &dir, loader, &minecraft, &version).await },
            move |app, r| {
                app.versions.invalidate();
                match r {
                    Ok(id) => app.notify(Level::Success, format!("{id} {}", crate::i18n::t("est ajoutée : lance-la dans le launcher officiel."))),
                    Err(e) => app.report(&title, &e),
                }
            },
        );
        keep = false;
    }
    if keep {
        app.versions.add = Some(add);
    }
}
