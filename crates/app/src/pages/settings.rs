//! "Paramètres": game defaults, Java, downloads, Microsoft sign-in, storage and the launcher.

use eframe::egui::{self, RichText};
use youlauncher_core::java::{self, JavaInstall, Source as JavaSource};
use youlauncher_core::settings::{total_memory_mb, Settings};

use crate::app::{header, App, Level};
use crate::theme::{self, ACCENT2, MUTED};

#[derive(Default)]
pub struct State {
    java: Option<Vec<JavaInstall>>,
    scanning: bool,
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    header(ui, crate::i18n::t("Paramètres"), crate::i18n::t("Réglages globaux. Chaque instance peut remplacer la mémoire, les arguments, la résolution et Java."));
    let mut s = app.core.settings();
    let before = s.clone();

    group(ui, crate::i18n::t("Apparence"), |ui| {
        ui.horizontal(|ui| {
            ui.label(crate::i18n::t("Thème"));
            ui.selectable_value(&mut s.light_theme, false, crate::i18n::t("Sombre"));
            ui.selectable_value(&mut s.light_theme, true, crate::i18n::t("Clair"));
        });
    });
    group(ui, crate::i18n::t("Launcher officiel"), |ui| {
        let dir = youlauncher_core::official::dir(&app.core);
        ui.horizontal(|ui| {
            ui.label(crate::i18n::t("Dossier Minecraft"));
            ui.label(RichText::new(dir.as_ref().map(|d| d.display().to_string()).unwrap_or_default()).monospace().size(12.5));
            if ui.button(crate::i18n::t("Changer…")).clicked() {
                if let Some(p) = rfd::FileDialog::new().set_title(crate::i18n::t("Dossier Minecraft (.minecraft)")).pick_folder() {
                    s.minecraft_dir = (Some(&p) != youlauncher_core::official::default_dir().as_ref()).then(|| p.display().to_string());
                }
            }
            if s.minecraft_dir.is_some() && ui.button(crate::i18n::t("Par défaut")).clicked() {
                s.minecraft_dir = None;
            }
        });
        ui.label(theme::small(crate::i18n::t("Ses versions sont listées dans Versions officielles ; le moteur Rust y prend ta copie du jeu.")));
        ui.checkbox(&mut s.horizon_in_official, crate::i18n::t("Ajouter automatiquement Horizon 26.3 au launcher officiel"));
        if ui.button(crate::i18n::t("Revoir les réglages du premier lancement")).clicked() {
            app.setup = Some(crate::pages::setup::State::new(&app.core));
        }
        if ui.button(crate::i18n::t("Revoir le tutoriel")).clicked() {
            app.tutorial = Some(crate::pages::tutorial::State::default());
        }
    });
    group(ui, crate::i18n::t("Jeu"), |ui| game(ui, &mut s));
    // The Rust engine's builds (formerly on the Versions page, removed with Java Edition in 1.0.1).
    crate::pages::horizon::section(app, ui);
    ui.add_space(12.0);
    group(ui, "Java", |ui| java_section(app, ui));
    group(ui, crate::i18n::t("Téléchargements"), |ui| {
        ui.add(egui::Slider::new(&mut s.parallel_downloads, 1..=32).text(crate::i18n::t("téléchargements en parallèle")));
        ui.label(theme::small(crate::i18n::t("8 convient à la plupart des connexions. Baisse si ta connexion sature.")));
    });
    group(ui, crate::i18n::t("Connexion Microsoft"), |ui| {
        ui.horizontal(|ui| {
            ui.label(crate::i18n::t("Client ID Azure"));
            ui.add(egui::TextEdit::singleline(&mut s.msa_client_id).hint_text(crate::i18n::t("identifiant d'application approuvé par Mojang")).desired_width(340.0));
        });
        ui.label(theme::small(crate::i18n::t("Nécessaire pour les comptes Microsoft. Guide pas à pas : docs/microsoft-auth.md. Variable YOULAUNCHER_MSA_CLIENT_ID acceptée aussi.")));
    });
    group(ui, crate::i18n::t("Stockage"), |ui| {
        let root = app.core.dirs.root.clone();
        ui.horizontal(|ui| {
            ui.label(crate::i18n::t("Dossier des données"));
            ui.label(RichText::new(root.display().to_string()).monospace().size(12.5));
            if ui.button(crate::i18n::t("Ouvrir")).clicked() {
                let _ = youlauncher_core::paths::reveal(&root);
            }
        });
        ui.label(theme::small(if app.core.dirs.portable {
            crate::i18n::t("Mode portable : les données sont à côté de l'exécutable (portable.txt présent).")
        } else {
            crate::i18n::t("Instances, versions, bibliothèques, ressources, Java et sauvegardes sont rangés ici. Pour un autre disque : version portable ou variable YOULAUNCHER_HOME.")
        }));
        ui.horizontal(|ui| {
            for (label, path) in [
                ("Instances", app.core.dirs.instances()),
                (crate::i18n::t("Sauvegardes"), app.core.dirs.backups()),
                (crate::i18n::t("Java téléchargés"), app.core.dirs.runtimes()),
            ] {
                if ui.button(label).clicked() {
                    let _ = youlauncher_core::paths::reveal(&path);
                }
            }
            if ui.button(crate::i18n::t("Vider le cache")).on_hover_text(crate::i18n::t("Supprime les fichiers temporaires (manifestes, modpacks téléchargés). Rien d'important.")).clicked() {
                let cache = app.core.dirs.cache();
                match std::fs::remove_dir_all(&cache) {
                    Ok(()) => app.notify(Level::Success, crate::i18n::t("Cache vidé.")),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => app.notify(Level::Info, crate::i18n::t("Le cache est déjà vide.")),
                    Err(e) => app.notify(Level::Error, format!("Cache : {e}")),
                }
            }
        });
    });
    group(ui, "Launcher", |ui| {
        ui.horizontal(|ui| {
            ui.label(crate::i18n::t("Langue"));
            let shown = match s.language.as_str() {
                "fr" => crate::i18n::t("Français"),
                "en" => "English",
                _ => crate::i18n::t("Auto (système)"),
            };
            egui::ComboBox::from_id_salt("lang").selected_text(crate::i18n::t(shown)).show_ui(ui, |ui| {
                ui.selectable_value(&mut s.language, "auto".to_string(), crate::i18n::t("Auto (système)"));
                ui.selectable_value(&mut s.language, "fr".to_string(), crate::i18n::t("Français"));
                ui.selectable_value(&mut s.language, "en".to_string(), "English");
            });
        });
        ui.checkbox(&mut s.animations, crate::i18n::t("Animations et transitions"));
        ui.checkbox(&mut s.notifications, crate::i18n::t("Notifications à l'écran"));
        ui.checkbox(&mut s.minimize_on_launch, crate::i18n::t("Réduire le launcher quand le jeu démarre"));
        ui.horizontal(|ui| {
            ui.label(crate::i18n::t("Image de l'accueil"));
            if ui.button(crate::i18n::t("Choisir…")).clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("Image", &["png", "jpg", "jpeg", "webp"]).pick_file() {
                    s.home_background = Some(p.display().to_string());
                }
            }
            if s.home_background.is_some() && ui.button(crate::i18n::t("Par défaut")).clicked() {
                s.home_background = None;
            }
            if let Some(p) = &s.home_background {
                ui.label(theme::small(p));
            }
        });
    });
    group(ui, crate::i18n::t("À propos"), |ui| {
        ui.label(format!("YOUlauncher {} · licence MIT · écrit en Rust", youlauncher_core::VERSION));
        ui.label(theme::small(crate::i18n::t("Minecraft est une marque de Mojang AB et Microsoft. YOUlauncher n'est ni affilié ni approuvé par Mojang ou Microsoft.")));
    });

    if s != before {
        let animations_changed = s.animations != before.animations;
        let s_theme_changed = s.light_theme != before.light_theme;
        let light = s.light_theme;
        let folder_changed = s.minecraft_dir != before.minecraft_dir;
        let official_turned_on = s.horizon_in_official && !before.horizon_in_official;
        if s.language != before.language {
            youlauncher_core::i18n::apply(&s.language);
        }
        if let Err(e) = app.core.update_settings(|x| *x = s) {
            app.report(crate::i18n::t("Paramètres"), &e);
        }
        if animations_changed {
            app.apply_animation_setting();
        }
        if s_theme_changed {
            theme::apply(&app.ctx, light);
        }
        if folder_changed {
            app.versions.invalidate();
        }
        if official_turned_on {
            app.sync_official_launcher();
        }
    }
}

fn group(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(theme::section(title));
        ui.add_space(6.0);
        body(ui);
    });
    ui.add_space(10.0);
}

fn game(ui: &mut egui::Ui, s: &mut Settings) {
    let total = total_memory_mb();
    let max = total.max(2048);
    ui.add(egui::Slider::new(&mut s.max_ram_mb, 512..=max).step_by(256.0).suffix(crate::i18n::t(" Mo")).text(crate::i18n::t("mémoire maximale")));
    let top = s.max_ram_mb;
    ui.add(egui::Slider::new(&mut s.min_ram_mb, 256..=top).step_by(256.0).suffix(crate::i18n::t(" Mo")).text(crate::i18n::t("mémoire minimale")));
    if total > 0 {
        let warn = s.max_ram_mb > total * 3 / 4;
        ui.label(RichText::new(format!("Mémoire de l'ordinateur : {} Mo{}", total, if warn { crate::i18n::t(" — attention, il en faut pour Windows") } else { "" }))
            .size(12.5)
            .color(if warn { theme::WARNING() } else { MUTED() }));
    }
    ui.horizontal(|ui| {
        ui.label(crate::i18n::t("Arguments JVM"));
        ui.add(egui::TextEdit::singleline(&mut s.jvm_args).hint_text(crate::i18n::t("ex. -XX:+UseG1GC")).desired_width(380.0));
    });
    ui.horizontal(|ui| {
        ui.label(crate::i18n::t("Résolution"));
        ui.add(egui::DragValue::new(&mut s.width).range(320..=7680));
        ui.label(crate::i18n::t("×"));
        ui.add(egui::DragValue::new(&mut s.height).range(240..=4320));
        ui.checkbox(&mut s.fullscreen, crate::i18n::t("Plein écran"));
    });
}

fn java_section(app: &mut App, ui: &mut egui::Ui) {
    if app.settings_page.java.is_none() && !app.settings_page.scanning {
        scan(app);
    }
    ui.label(theme::small(crate::i18n::t("Minecraft: Java Edition tourne sur Java. YOUlauncher choisit la version exacte que demande chaque version du jeu et télécharge celle de Mojang si elle manque.")));
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui.button(crate::i18n::t("Rechercher à nouveau")).clicked() {
            scan(app);
        }
        ui.label(crate::i18n::t("Télécharger (Mojang) :"));
        for (major, component) in [(8, "jre-legacy"), (17, "java-runtime-gamma"), (21, "java-runtime-delta"), (25, "java-runtime-epsilon")] {
            if ui.button(format!("Java {major}")).clicked() {
                let component = component.to_string();
                app.job(
                    format!("Java {major} (Mojang)"),
                    None,
                    move |core, job| async move { java::install_runtime(&core, &job, &component).await },
                    move |app, r| {
                        match r {
                            Ok(p) => app.notify(Level::Success, format!("Java {major} installé : {}", p.display())),
                            Err(e) => app.report(&format!("Java {major}"), &e),
                        }
                        app.settings_page.java = None;
                    },
                );
            }
        }
    });
    ui.add_space(6.0);
    if app.settings_page.scanning {
        ui.spinner();
    }
    if let Some(list) = &app.settings_page.java {
        if list.is_empty() {
            ui.label(theme::muted(crate::i18n::t("Aucun Java trouvé : il sera téléchargé automatiquement au premier lancement.")));
        }
        for j in list {
            ui.horizontal(|ui| {
                theme::badge(ui, &format!("Java {}", j.major), ACCENT2());
                ui.label(RichText::new(&j.version).size(13.0));
                match &j.source {
                    JavaSource::System => theme::badge(ui, crate::i18n::t("Système"), MUTED()),
                    JavaSource::Mojang(c) => theme::badge(ui, &format!("Mojang · {c}"), theme::SUCCESS()),
                };
                ui.add(egui::Label::new(RichText::new(j.path.display().to_string()).monospace().size(11.5).color(MUTED())).truncate())
                    .on_hover_text(j.path.display().to_string());
            });
        }
    }
}

fn scan(app: &mut App) {
    app.settings_page.scanning = true;
    let core = app.core.clone();
    app.run(async move { tokio::task::spawn_blocking(move || java::detect(&core)).await.unwrap_or_default() }, |app, list| {
        app.settings_page.scanning = false;
        app.settings_page.java = Some(list);
    });
}
