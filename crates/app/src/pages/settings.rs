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
    header(ui, "Paramètres", "Réglages globaux. Chaque instance peut remplacer la mémoire, les arguments, la résolution et Java.");
    let mut s = app.core.settings();
    let before = s.clone();

    group(ui, "Jeu", |ui| game(ui, &mut s));
    group(ui, "Java", |ui| java_section(app, ui));
    group(ui, "Téléchargements", |ui| {
        ui.add(egui::Slider::new(&mut s.parallel_downloads, 1..=32).text("téléchargements en parallèle"));
        ui.label(theme::small("8 convient à la plupart des connexions. Baisse si ta connexion sature."));
    });
    group(ui, "Connexion Microsoft", |ui| {
        ui.horizontal(|ui| {
            ui.label("Client ID Azure");
            ui.add(egui::TextEdit::singleline(&mut s.msa_client_id).hint_text("identifiant d'application approuvé par Mojang").desired_width(340.0));
        });
        ui.label(theme::small("Nécessaire pour les comptes Microsoft. Guide pas à pas : docs/microsoft-auth.md. Variable YOULAUNCHER_MSA_CLIENT_ID acceptée aussi."));
    });
    group(ui, "Stockage", |ui| {
        let root = app.core.dirs.root.clone();
        ui.horizontal(|ui| {
            ui.label("Dossier des données");
            ui.label(RichText::new(root.display().to_string()).monospace().size(12.5));
            if ui.button("Ouvrir").clicked() {
                let _ = youlauncher_core::paths::reveal(&root);
            }
        });
        ui.label(theme::small(if app.core.dirs.portable {
            "Mode portable : les données sont à côté de l'exécutable (portable.txt présent)."
        } else {
            "Instances, versions, bibliothèques, ressources, Java et sauvegardes sont rangés ici. Pour un autre disque : version portable ou variable YOULAUNCHER_HOME."
        }));
        ui.horizontal(|ui| {
            for (label, path) in [
                ("Instances", app.core.dirs.instances()),
                ("Sauvegardes", app.core.dirs.backups()),
                ("Java téléchargés", app.core.dirs.runtimes()),
            ] {
                if ui.button(label).clicked() {
                    let _ = youlauncher_core::paths::reveal(&path);
                }
            }
            if ui.button("Vider le cache").on_hover_text("Supprime les fichiers temporaires (manifestes, modpacks téléchargés). Rien d'important.").clicked() {
                let cache = app.core.dirs.cache();
                match std::fs::remove_dir_all(&cache) {
                    Ok(()) => app.notify(Level::Success, "Cache vidé."),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => app.notify(Level::Info, "Le cache est déjà vide."),
                    Err(e) => app.notify(Level::Error, format!("Cache : {e}")),
                }
            }
        });
    });
    group(ui, "Launcher", |ui| {
        ui.horizontal(|ui| {
            ui.label("Langue");
            egui::ComboBox::from_id_salt("lang").selected_text("Français").show_ui(ui, |ui| {
                ui.selectable_value(&mut s.language, "fr".to_string(), "Français");
            });
        });
        ui.checkbox(&mut s.animations, "Animations et transitions");
        ui.checkbox(&mut s.notifications, "Notifications à l'écran");
        ui.checkbox(&mut s.minimize_on_launch, "Réduire le launcher quand le jeu démarre");
        ui.horizontal(|ui| {
            ui.label("Image de l'accueil");
            if ui.button("Choisir…").clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("Image", &["png", "jpg", "jpeg", "webp"]).pick_file() {
                    s.home_background = Some(p.display().to_string());
                }
            }
            if s.home_background.is_some() && ui.button("Par défaut").clicked() {
                s.home_background = None;
            }
            if let Some(p) = &s.home_background {
                ui.label(theme::small(p));
            }
        });
    });
    group(ui, "À propos", |ui| {
        ui.label(format!("YOUlauncher {} · licence MIT · écrit en Rust", youlauncher_core::VERSION));
        ui.label(theme::small("Minecraft est une marque de Mojang AB et Microsoft. YOUlauncher n'est ni affilié ni approuvé par Mojang ou Microsoft."));
    });

    if s != before {
        let animations_changed = s.animations != before.animations;
        if let Err(e) = app.core.update_settings(|x| *x = s) {
            app.report("Paramètres", &e);
        }
        if animations_changed {
            app.apply_animation_setting();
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
    ui.add(egui::Slider::new(&mut s.max_ram_mb, 512..=max).step_by(256.0).suffix(" Mo").text("mémoire maximale"));
    let top = s.max_ram_mb;
    ui.add(egui::Slider::new(&mut s.min_ram_mb, 256..=top).step_by(256.0).suffix(" Mo").text("mémoire minimale"));
    if total > 0 {
        let warn = s.max_ram_mb > total * 3 / 4;
        ui.label(RichText::new(format!("Mémoire de l'ordinateur : {} Mo{}", total, if warn { " — attention, il en faut pour Windows" } else { "" }))
            .size(12.5)
            .color(if warn { theme::WARNING } else { MUTED }));
    }
    ui.horizontal(|ui| {
        ui.label("Arguments JVM");
        ui.add(egui::TextEdit::singleline(&mut s.jvm_args).hint_text("ex. -XX:+UseG1GC").desired_width(380.0));
    });
    ui.horizontal(|ui| {
        ui.label("Résolution");
        ui.add(egui::DragValue::new(&mut s.width).range(320..=7680));
        ui.label("×");
        ui.add(egui::DragValue::new(&mut s.height).range(240..=4320));
        ui.checkbox(&mut s.fullscreen, "Plein écran");
    });
}

fn java_section(app: &mut App, ui: &mut egui::Ui) {
    if app.settings_page.java.is_none() && !app.settings_page.scanning {
        scan(app);
    }
    ui.label(theme::small("Minecraft: Java Edition tourne sur Java. YOUlauncher choisit la version exacte que demande chaque version du jeu et télécharge celle de Mojang si elle manque."));
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui.button("Rechercher à nouveau").clicked() {
            scan(app);
        }
        ui.label("Télécharger (Mojang) :");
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
            ui.label(theme::muted("Aucun Java trouvé : il sera téléchargé automatiquement au premier lancement."));
        }
        for j in list {
            ui.horizontal(|ui| {
                theme::badge(ui, &format!("Java {}", j.major), ACCENT2);
                ui.label(RichText::new(&j.version).size(13.0));
                match &j.source {
                    JavaSource::System => theme::badge(ui, "Système", MUTED),
                    JavaSource::Mojang(c) => theme::badge(ui, &format!("Mojang · {c}"), theme::SUCCESS),
                };
                ui.add(egui::Label::new(RichText::new(j.path.display().to_string()).monospace().size(11.5).color(MUTED)).truncate())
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
