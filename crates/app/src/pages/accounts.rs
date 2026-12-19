//! "Comptes": Microsoft accounts (official sign-in in the browser, or with a device code) and
//! offline profiles.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use eframe::egui::{self, Align, Layout, RichText, Vec2};
use youlauncher_core::accounts::{self, Account, AccountKind};
use youlauncher_core::microsoft::DeviceCode;

use crate::app::{header, App, Level};
use crate::theme::{self, ACCENT2, MUTED};

#[derive(Default)]
pub struct State {
    offline_name: String,
    client_id: String,
    sign_in: Option<SignIn>,
    busy: Option<String>,
}

struct SignIn {
    stage: Stage,
    cancel: Arc<AtomicBool>,
}

enum Stage {
    Starting,
    /// Microsoft's page is open in the browser; the URL is kept to reopen it.
    Browser(String),
    Code(DeviceCode),
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    header(ui, "Comptes", crate::i18n::t("Plusieurs comptes possibles ; le compte actif lance le jeu."));
    let list = app.accounts.list.clone();
    let active = app.accounts.active.clone();
    if list.is_empty() {
        ui.label(theme::muted(crate::i18n::t("Aucun compte pour l'instant.")));
    }
    for a in &list {
        ui.push_id(&a.uuid, |ui| account_row(app, ui, a, active.as_deref() == Some(&a.uuid)));
        ui.add_space(6.0);
    }
    ui.add_space(14.0);
    ui.columns(2, |cols| {
        microsoft_card(app, &mut cols[0]);
        offline_card(app, &mut cols[1]);
    });
    ui.add_space(14.0);
    official_card(app, ui);
    ui.add_space(12.0);
    switch_card(app, ui);
}

/// Playing the Rust 26.3 engine with the Microsoft account of the official launcher, which signs
/// in and hands the session to `youlauncher-java-bridge.exe` (`horizon::add_to_official_launcher`).
fn official_card(app: &mut App, ui: &mut egui::Ui) {
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(theme::section(crate::i18n::t("Ton compte du launcher officiel")));
        ui.label(theme::muted(crate::i18n::t("Joue au moteur Rust 26.3 avec le compte Microsoft déjà connecté dans le launcher officiel de Minecraft : serveurs en ligne, ton vrai skin. YOUlauncher ajoute au launcher officiel une installation « YOUlauncher Rust 26.3 » ; le launcher officiel te connecte et la lance, sur ton instance Rust 26.3 de YOUlauncher (mêmes mondes et réglages).")));
        ui.add_space(6.0);
        let inst = app.instances.iter().find(|i| i.horizon_build().is_some()).cloned();
        match inst {
            None => {
                ui.label(RichText::new(crate::i18n::t("Crée d'abord une instance Rust 26.3 (Jouer > Horizon).")).color(theme::WARNING()));
            }
            Some(inst) => {
                ui.label(theme::small(format!("Instance utilisée : {}. Ferme le launcher officiel avant de cliquer.", inst.name)));
                if ui.button(RichText::new(crate::i18n::t("Ajouter au launcher officiel")).strong()).clicked() {
                    match youlauncher_core::horizon::add_to_official_launcher(&app.core, &inst) {
                        Ok(_) => app.notify(
                            Level::Success,
                            crate::i18n::t("C'est prêt : ouvre le launcher officiel, choisis l'installation « YOUlauncher Rust 26.3 » et clique Jouer."),
                        ),
                        Err(e) => app.report(crate::i18n::t("Launcher officiel"), &e),
                    }
                }
            }
        }
    });
}

fn account_row(app: &mut App, ui: &mut egui::Ui, a: &Account, active: bool) {
    let mut frame = theme::card();
    if active {
        frame = frame.stroke(egui::Stroke::new(1.0_f32, theme::ACCENT().linear_multiply(0.8)));
    }
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(46.0), egui::Sense::hover());
            app.paint_head(ui, rect, Some(a));
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&a.name).font(theme::bold(16.0)));
                    if active {
                        theme::badge(ui, crate::i18n::t("Actif"), ACCENT2());
                    }
                });
                match a.kind {
                    AccountKind::Microsoft => {
                        theme::badge(ui, crate::i18n::t("Compte Microsoft authentifié"), theme::SUCCESS());
                    }
                    AccountKind::Offline => {
                        theme::badge(ui, crate::i18n::t("Hors ligne : non authentifié"), theme::WARNING())
                            .on_hover_text(crate::i18n::t("Pour jouer en solo et sur les serveurs qui autorisent explicitement le mode hors ligne. Ne permet pas de rejoindre les serveurs en ligne."));
                    }
                }
                ui.label(theme::small(format!("UUID {}", a.uuid)));
                if a.kind == AccountKind::Offline {
                    skin_row(app, ui, a);
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(RichText::new(crate::i18n::t("Déconnecter")).color(theme::DANGER())).clicked() {
                    let (uuid, name) = (a.uuid.clone(), a.name.clone());
                    app.ask(
                        format!("Retirer {name} ?"),
                        crate::i18n::t("Le compte et ses jetons sont effacés de cet ordinateur."),
                        crate::i18n::t("Retirer"),
                        move |app| {
                            match accounts::remove(&app.core, &uuid) {
                                Ok(()) => app.notify(Level::Success, format!("{name} est déconnecté.")),
                                Err(e) => app.report(crate::i18n::t("Déconnexion"), &e),
                            }
                            app.reload_accounts();
                        },
                    );
                }
                if a.kind == AccountKind::Microsoft {
                    let busy = app.accounts_page.busy.as_deref() == Some(a.uuid.as_str());
                    if ui.add_enabled(!busy, egui::Button::new(if busy { crate::i18n::t("Renouvellement…") } else { crate::i18n::t("Renouveler") })).clicked() {
                        app.accounts_page.busy = Some(a.uuid.clone());
                        let (core, account) = (app.core.clone(), a.clone());
                        app.run(async move { accounts::refresh_account(&core, &account).await }, |app, r| {
                            app.accounts_page.busy = None;
                            match r {
                                Ok(a) => app.notify(Level::Success, format!("Session de {} renouvelée.", a.name)),
                                Err(e) => app.report("Renouvellement", &e),
                            }
                            app.reload_accounts();
                        });
                    }
                }
                if !active && ui.button(crate::i18n::t("Utiliser")).clicked() {
                    if let Err(e) = accounts::set_active(&app.core, &a.uuid) {
                        app.report("Compte", &e);
                    }
                    app.reload_accounts();
                }
            });
        });
    });
}

/// An offline profile's own skin: pick a PNG, classic or slim arms, or back to the default one.
fn skin_row(app: &mut App, ui: &mut egui::Ui, a: &accounts::Account) {
    let has = accounts::skin_path(&app.core, &a.uuid).is_file();
    ui.horizontal(|ui| {
        ui.label(theme::small(if has { crate::i18n::t("Skin : le tien") } else { crate::i18n::t("Skin : par défaut") }));
        if ui.small_button(crate::i18n::t("Choisir un skin…")).on_hover_text(crate::i18n::t("Une image PNG de skin Minecraft (64×64). Tu la vois sur toi en jeu ; les autres joueurs ne voient un skin que s'il vient d'un compte Microsoft.")).clicked() {
            if let Some(png) = rfd::FileDialog::new().add_filter(crate::i18n::t("Skin Minecraft (PNG)"), &["png"]).pick_file() {
                match accounts::set_skin(&app.core, &a.uuid, &png, a.skin_slim) {
                    Ok(()) => app.notify(Level::Success, format!("Skin de {} enregistré : relance le jeu pour le voir.", a.name)),
                    Err(e) => app.report("Skin", &e),
                }
                app.reload_accounts();
            }
        }
        if has {
            let mut slim = a.skin_slim;
            if ui.checkbox(&mut slim, crate::i18n::t("Bras fins")).changed() {
                if let Err(e) = accounts::set_skin_slim(&app.core, &a.uuid, slim) {
                    app.report("Skin", &e);
                }
                app.reload_accounts();
            }
            if ui.small_button(crate::i18n::t("Retirer")).clicked() {
                if let Err(e) = accounts::remove_skin(&app.core, &a.uuid) {
                    app.report("Skin", &e);
                }
                app.reload_accounts();
            }
        }
    });
}

fn microsoft_card(app: &mut App, ui: &mut egui::Ui) {
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(theme::section(crate::i18n::t("Compte Microsoft")));
        ui.label(theme::muted(crate::i18n::t("Connexion officielle : tu valides sur la page de Microsoft, YOUlauncher ne voit jamais ton mot de passe. Les jetons sont gardés dans le gestionnaire d'identifiants de Windows.")));
        ui.add_space(8.0);
        if app.core.settings().client_id().is_none() {
            ui.label(RichText::new(crate::i18n::t("Identifiant d'application Microsoft requis")).color(theme::WARNING()).strong());
            ui.label(theme::small(
                crate::i18n::t("Mojang n'autorise la connexion qu'aux applications Azure qu'il a approuvées. Crée une application Azure (comptes personnels, flux public activé), demande son approbation à Mojang, puis colle son client ID ici. Guide : docs/microsoft-auth.md."),
            ));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut app.accounts_page.client_id).hint_text("00000000-0000-0000-0000-000000000000").desired_width(300.0));
                let id = app.accounts_page.client_id.trim().to_string();
                if ui.add_enabled(id.len() >= 32, egui::Button::new("Enregistrer")).clicked() {
                    match app.core.update_settings(|s| s.msa_client_id = id) {
                        Ok(()) => app.notify(Level::Success, crate::i18n::t("Identifiant d'application enregistré.")),
                        Err(e) => app.report(crate::i18n::t("Paramètres"), &e),
                    }
                }
            });
            return;
        }
        match &app.accounts_page.sign_in {
            None => {
                if theme::primary_button(ui, crate::i18n::t("Se connecter avec Microsoft"), Vec2::new(260.0, 40.0), true)
                    .on_hover_text(crate::i18n::t("Ouvre la page de connexion officielle de Microsoft dans ton navigateur."))
                    .clicked()
                {
                    start_browser_sign_in(app);
                }
                ui.add_space(4.0);
                if ui
                    .link(theme::small(crate::i18n::t("Autre appareil ou navigateur bloqué ? Se connecter avec un code")))
                    .clicked()
                {
                    start_sign_in(app);
                }
            }
            Some(s) => match &s.stage {
                Stage::Starting => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(crate::i18n::t("Contact de Microsoft…"));
                    });
                }
                Stage::Browser(url) => {
                    let url = url.clone();
                    ui.label(crate::i18n::t("La page de connexion Microsoft est ouverte dans ton navigateur. Connecte-toi, puis reviens ici."));
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(theme::muted(crate::i18n::t("En attente de la connexion…")));
                    });
                    if ui.button(crate::i18n::t("Rouvrir la page Microsoft")).clicked() {
                        let _ = open::that_detached(&url);
                    }
                }
                Stage::Code(code) => {
                    let code = code.clone();
                    ui.label(crate::i18n::t("1. Ouvre la page de Microsoft :"));
                    if ui.link(&code.verification_uri).clicked() {
                        let _ = open::that_detached(&code.verification_uri);
                    }
                    ui.label(crate::i18n::t("2. Saisis ce code :"));
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(220.0, 52.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 10.0, theme::FIELD());
                        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, &code.user_code, theme::bold(26.0), ACCENT2());
                        if ui.button(crate::i18n::t("Copier le code")).clicked() {
                            ui.ctx().copy_text(code.user_code.clone());
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(theme::muted(crate::i18n::t("En attente de ta validation…")));
                    });
                }
            },
        }
        if app.accounts_page.sign_in.is_some() && ui.button(crate::i18n::t("Annuler")).clicked() {
            if let Some(s) = app.accounts_page.sign_in.take() {
                s.cancel.store(true, Ordering::Relaxed);
            }
        }
    });
}

fn start_browser_sign_in(app: &mut App) {
    let cancel = Arc::new(AtomicBool::new(false));
    app.accounts_page.sign_in = Some(SignIn { stage: Stage::Starting, cancel: cancel.clone() });
    let core = app.core.clone();
    app.run(async move { accounts::begin_microsoft_browser(&core).await }, move |app, r| match r {
        Ok(login) => {
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            let url = login.url.clone();
            let _ = open::that_detached(&url);
            if let Some(s) = app.accounts_page.sign_in.as_mut() {
                s.stage = Stage::Browser(url);
            }
            let core = app.core.clone();
            app.run(async move { accounts::finish_microsoft_browser(&core, login, &cancel).await }, |app, r| {
                app.accounts_page.sign_in = None;
                match r {
                    Ok(a) => app.notify(Level::Success, format!("Connecté : {}", a.name)),
                    Err(e) => app.report(crate::i18n::t("Connexion Microsoft"), &e),
                }
                app.reload_accounts();
            });
        }
        Err(e) => {
            app.accounts_page.sign_in = None;
            app.report(crate::i18n::t("Connexion Microsoft"), &e);
        }
    });
}

fn start_sign_in(app: &mut App) {
    let cancel = Arc::new(AtomicBool::new(false));
    app.accounts_page.sign_in = Some(SignIn { stage: Stage::Starting, cancel: cancel.clone() });
    let core = app.core.clone();
    app.run(async move { accounts::begin_microsoft(&core).await }, move |app, r| match r {
        Ok(code) => {
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            let _ = open::that_detached(&code.verification_uri);
            if let Some(s) = app.accounts_page.sign_in.as_mut() {
                s.stage = Stage::Code(code.clone());
            }
            let core = app.core.clone();
            app.run(async move { accounts::finish_microsoft(&core, &code, &cancel).await }, |app, r| {
                app.accounts_page.sign_in = None;
                match r {
                    Ok(a) => app.notify(Level::Success, format!("Connecté : {}", a.name)),
                    Err(e) => app.report(crate::i18n::t("Connexion Microsoft"), &e),
                }
                app.reload_accounts();
            });
        }
        Err(e) => {
            app.accounts_page.sign_in = None;
            app.report(crate::i18n::t("Connexion Microsoft"), &e);
        }
    });
}

fn offline_card(app: &mut App, ui: &mut egui::Ui) {
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(theme::section(crate::i18n::t("Profil hors ligne")));
        ui.label(theme::muted(crate::i18n::t("Un simple pseudo local, sans authentification. Pour le solo et les serveurs qui autorisent explicitement le mode hors ligne.")));
        ui.add_space(8.0);
        let name = app.accounts_page.offline_name.trim().to_string();
        let valid = accounts::valid_name(&name);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut app.accounts_page.offline_name).hint_text(crate::i18n::t("Pseudo (3 à 16 caractères)")).desired_width(220.0));
            if ui.add_enabled(valid, egui::Button::new("Ajouter")).clicked() {
                match accounts::add_offline(&app.core, &name) {
                    Ok(a) => {
                        app.notify(Level::Success, format!("Profil hors ligne {} ajouté.", a.name));
                        app.accounts_page.offline_name.clear();
                    }
                    Err(e) => app.report(crate::i18n::t("Profil hors ligne"), &e),
                }
                app.reload_accounts();
            }
        });
        if !name.is_empty() && !valid {
            ui.label(RichText::new(crate::i18n::t("Lettres, chiffres et _ uniquement, 3 à 16 caractères.")).color(theme::WARNING()).size(12.5));
        }
        ui.add_space(4.0);
        ui.label(RichText::new(crate::i18n::t("Ce profil n'est pas un compte Microsoft et ne contourne aucune authentification.")).size(12.0).color(MUTED()));
    });
}

/// The Nintendo Switch's online account: the session the official launcher gave the bridge,
/// sent over the Wi-Fi to the Switch's launcher (Compte > Recevoir la session du PC), which shows
/// its address and a code (`youlauncher_core::switch`).
fn switch_card(app: &mut App, ui: &mut egui::Ui) {
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        // The Switch or YOUlauncher for Android: the same exchange, its own words.
        let android_id = ui.id().with("device-android");
        let mut android: bool = ui.data_mut(|d| d.get_temp(android_id)).unwrap_or(false);
        ui.horizontal(|ui| {
            ui.label(theme::section(crate::i18n::t("Console et téléphone")));
            ui.add_space(8.0);
            ui.selectable_value(&mut android, false, crate::i18n::t("Nintendo Switch"));
            ui.selectable_value(&mut android, true, crate::i18n::t("Android"));
        });
        ui.data_mut(|d| d.insert_temp(android_id, android));
        // Each request names the device chosen here: the other one refuses it.
        youlauncher_core::switch::target(android);
        if android {
            ui.label(theme::muted(crate::i18n::t("Joue sur les serveurs en ligne depuis le téléphone avec ton compte : lance une fois « YOUlauncher Rust 26.3 » depuis le launcher officiel (YOUlauncher garde sa session, valable environ 24 h), puis dans YOUlauncher sur le téléphone ouvre Comptes > Recevoir la session du PC et entre ici l'adresse et le code affichés.")));
            ui.label(theme::muted(crate::i18n::t("Au premier lancement, le téléphone vérifie aussi que Minecraft Java Edition est sur ce PC : même adresse, même code.")));
        } else {
            ui.label(theme::muted(crate::i18n::t("Joue sur les serveurs en ligne depuis la Switch avec ton compte : lance une fois « YOUlauncher Rust 26.3 » depuis le launcher officiel (YOUlauncher garde sa session, valable environ 24 h), puis sur la Switch ouvre Compte > Recevoir la session du PC et entre ici l'adresse et le code affichés.")));
            ui.label(theme::muted(crate::i18n::t("Au premier lancement, la Switch vérifie aussi que Minecraft Java Edition est sur ce PC : même adresse, même code.")));
        }
        match youlauncher_core::switch::minecraft_proof(&app.core) {
            Some((versions, profile)) => {
                ui.label(RichText::new(format!("✓ Minecraft Java Edition · {versions} {} · {profile}", crate::i18n::t("version(s) téléchargée(s)"))).color(theme::SUCCESS()));
            }
            None => {
                ui.label(RichText::new(crate::i18n::t("Minecraft Java Edition n'est pas sur ce PC : installe-le, connecte ton compte au launcher officiel et lance le jeu une fois.")).color(theme::WARNING()));
            }
        }
        ui.add_space(6.0);
        match youlauncher_core::switch::kept() {
            Ok(Some(s)) if s.hours_left() > 0 => {
                ui.label(RichText::new(format!("{} {} · {} {} h", crate::i18n::t("Session de"), s.name, crate::i18n::t("encore"), s.hours_left())).color(theme::SUCCESS()));
            }
            Ok(Some(_)) => {
                ui.label(RichText::new(crate::i18n::t("Session expirée : relance une fois « YOUlauncher Rust 26.3 » depuis le launcher officiel.")).color(theme::WARNING()));
            }
            Ok(None) => {
                ui.label(RichText::new(crate::i18n::t("Aucune session : lance une fois « YOUlauncher Rust 26.3 » depuis le launcher officiel.")).color(theme::WARNING()));
            }
            Err(e) => {
                ui.label(RichText::new(format!("{e:#}")).color(theme::WARNING()));
            }
        }
        ui.add_space(6.0);
        let code_id = ui.id().with("switch-code");
        let mut code: String = ui.data_mut(|d| d.get_temp(code_id)).unwrap_or_default();
        // The console's address stays for this session only, never saved: shown in the window
        // after every start, it said where the player's console is on their network to anyone
        // watching (a stream, a screenshot). An address saved by an earlier version is forgotten.
        let address_id = ui.id().with("switch-address");
        let mut address: String = ui.data_mut(|d| d.get_temp(address_id)).unwrap_or_default();
        if !app.core.settings().switch_address.is_empty() {
            if let Err(e) = app.core.update_settings(|s| s.switch_address.clear()) {
                app.report(crate::i18n::t("Réglages"), &e);
            }
        }
        ui.horizontal(|ui| {
            ui.label(crate::i18n::t("Adresse"));
            ui.add(egui::TextEdit::singleline(&mut address).hint_text("192.168.1.1").desired_width(150.0));
            ui.label(crate::i18n::t("Code"));
            ui.add(egui::TextEdit::singleline(&mut code).hint_text("1234").desired_width(60.0));
            let send = if android { crate::i18n::t("Envoyer au téléphone") } else { crate::i18n::t("Envoyer à la Switch") };
            if ui.button(RichText::new(send).strong()).clicked() {
                let (to, with) = (address.trim().to_owned(), code.trim().to_owned());
                let core = app.core.clone();
                app.run(
                    async move {
                        // The Microsoft account signed in here gives its session too, without a
                        // launch from the official launcher first (the bridge's, kept otherwise).
                        youlauncher_core::switch::keep_account(&core).await;
                        let skin = match youlauncher_core::switch::player_name(&core) {
                            Some(name) => youlauncher_core::accounts::public_skin(&core.http, &name).await,
                            None => None,
                        };
                        tokio::task::spawn_blocking(move || youlauncher_core::switch::send(&core, &to, &with, skin)).await
                    },
                    move |app, r| match r {
                        Ok(Ok(youlauncher_core::switch::Sent::Session(name))) => app.notify(
                            Level::Success,
                            format!("{} {name}.", if android { crate::i18n::t("Session envoyée au téléphone : serveurs en ligne ouverts pour") } else { crate::i18n::t("Session envoyée à la Switch : serveurs en ligne ouverts pour") }),
                        ),
                        Ok(Ok(youlauncher_core::switch::Sent::Minecraft { .. })) => {
                            app.notify(Level::Success, if android { crate::i18n::t("Minecraft vérifié sur le téléphone.") } else { crate::i18n::t("Minecraft vérifié sur la Switch.") }.to_owned())
                        }
                        Ok(Err(e)) => app.report(crate::i18n::t("Nintendo Switch"), &e),
                        Err(e) => app.notify(Level::Error, format!("Nintendo Switch : {e}")),
                    },
                );
            }
        });
        switch_files(app, ui, &address, &code, android);
        ui.data_mut(|d| {
            d.insert_temp(code_id, code);
            d.insert_temp(address_id, address);
        });
        if !android {
            ui.add_space(4.0);
            ui.label(theme::small(crate::i18n::t("Avant d'aller en ligne avec la Switch, bloque les serveurs de Nintendo sur ton emuMMC (fichier hosts d'Atmosphère ou 90DNS) : sinon ta console risque un bannissement.")));
        }
    });
}

/// The worlds on the Switch, as its last listing gave them (`switch_files`).
static SWITCH_WORLDS: std::sync::Mutex<Option<Vec<youlauncher_core::switch::SwitchWorld>>> = std::sync::Mutex::new(None);

/// What "Tout envoyer" / "Tout récupérer" is at (which world or pack), shown after the transfer's name.
static SWITCH_STEP: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// The transfer with the Switch under way: what it is, and how far it is.
static SWITCH_TRANSFER: std::sync::Mutex<Option<(String, std::sync::Arc<youlauncher_core::switch::Progress>)>> = std::sync::Mutex::new(None);

/// Starts a transfer with the Switch on a blocking thread, its progress bar shown until it ends.
fn transfer<T: Send + 'static>(
    app: &mut App,
    what: String,
    work: impl FnOnce(&youlauncher_core::switch::Progress) -> anyhow::Result<T> + Send + 'static,
    done: impl FnOnce(&mut App, T) + Send + 'static,
) {
    let progress = std::sync::Arc::new(youlauncher_core::switch::Progress::default());
    *SWITCH_TRANSFER.lock().unwrap_or_else(|e| e.into_inner()) = Some((what, progress.clone()));
    app.run(async move { tokio::task::spawn_blocking(move || work(&progress)).await }, move |app, r| {
        SWITCH_TRANSFER.lock().unwrap_or_else(|e| e.into_inner()).take();
        SWITCH_STEP.lock().unwrap_or_else(|e| e.into_inner()).take();
        match r {
            Ok(Ok(value)) => done(app, value),
            Ok(Err(e)) => app.report(crate::i18n::t("Nintendo Switch"), &e),
            Err(e) => app.notify(Level::Error, format!("Nintendo Switch : {e}")),
        }
    });
}

/// Resource packs and worlds to the Switch, worlds back from it: with the address and the code its
/// "Échanger avec le PC" window shows (Captures et mondes), or the game's "Open Pack Folder".
fn switch_files(app: &mut App, ui: &mut egui::Ui, address: &str, code: &str, android: bool) {
    ui.add_space(6.0);
    ui.label(theme::small(if android {
        crate::i18n::t("Packs de ressources et mondes : dans YOUlauncher sur le téléphone, ouvre Captures et mondes > Échanger avec le PC, et entre l'adresse et le code affichés.")
    } else {
        crate::i18n::t("Packs de ressources et mondes : sur la Switch, ouvre Captures et mondes > Échanger avec le PC (ou, dans le jeu, le dossier des packs), et entre l'adresse et le code affichés.")
    }));
    let (to, with) = (address.trim().to_owned(), code.trim().to_owned());
    let busy = SWITCH_TRANSFER.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(what, p)| (what.clone(), p.fraction()));
    let busy = busy.map(|(what, fraction)| match SWITCH_STEP.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        Some(step) => (format!("{what} · {step}"), fraction),
        None => (what, fraction),
    });
    ui.add_enabled_ui(busy.is_none(), |ui| {
        // Everything at once, both ways (1.0.4): a game folder's worlds and packs over there, every
        // world from over there into a folder here.
        ui.horizontal(|ui| {
            if ui
                .button(RichText::new(crate::i18n::t("Tout envoyer…")).strong())
                .on_hover_text(crate::i18n::t("Choisis un dossier du jeu sur ce PC (celui qui contient saves et resourcepacks) : tous ses mondes et packs partent, l'un après l'autre."))
                .clicked()
            {
                if let Some(game) = rfd::FileDialog::new().set_title(crate::i18n::t("Dossier du jeu à envoyer (avec saves et resourcepacks)")).pick_folder() {
                    let (to, with, core) = (to.clone(), with.clone(), app.core.clone());
                    transfer(
                        app,
                        crate::i18n::t("Tout envoyer").to_owned(),
                        move |progress| {
                            let step = |s: String| *SWITCH_STEP.lock().unwrap_or_else(|e| e.into_inner()) = Some(s);
                            youlauncher_core::switch::send_all(&core, &to, &with, &game, &step, progress)
                        },
                        |app, (worlds, packs)| {
                            app.notify(Level::Success, format!("{worlds} {} · {packs} {}", crate::i18n::t("monde(s) envoyé(s)"), crate::i18n::t("pack(s) envoyé(s)")))
                        },
                    );
                }
            }
            if ui
                .button(RichText::new(crate::i18n::t("Tout récupérer…")).strong())
                .on_hover_text(crate::i18n::t("Tous les mondes de l'autre appareil, dans un dossier de ce PC que tu choisis."))
                .clicked()
            {
                if let Some(dest) = rfd::FileDialog::new().set_title(crate::i18n::t("Où enregistrer les mondes")).pick_folder() {
                    let (to, with, core) = (to.clone(), with.clone(), app.core.clone());
                    transfer(
                        app,
                        crate::i18n::t("Tout récupérer").to_owned(),
                        move |progress| {
                            let step = |s: String| *SWITCH_STEP.lock().unwrap_or_else(|e| e.into_inner()) = Some(s);
                            youlauncher_core::switch::fetch_all(&core, &to, &with, &dest, &step, progress)
                        },
                        move |app, worlds| app.notify(Level::Success, format!("{worlds} {}", crate::i18n::t("monde(s) récupéré(s) sur ce PC."))),
                    );
                }
            }
        });
        ui.horizontal(|ui| {
            if ui.button(crate::i18n::t("Envoyer des packs…")).clicked() {
                if let Some(packs) = rfd::FileDialog::new().add_filter(crate::i18n::t("Pack de ressources (.zip)"), &["zip"]).pick_files() {
                    let (to, with) = (to.clone(), with.clone());
                    let what = match packs.as_slice() {
                        [one] => format!("{} {}", crate::i18n::t("Envoi du pack"), one.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
                        many => format!("{} {}", many.len(), crate::i18n::t("packs envoyés à la Switch")),
                    };
                    transfer(
                        app,
                        what,
                        move |progress| packs.iter().map(|pack| youlauncher_core::switch::send_pack(&to, &with, pack, progress)).collect::<anyhow::Result<Vec<String>>>(),
                        |app, done| app.notify(Level::Success, format!("{} {}", done.join(" "), crate::i18n::t("Dans le jeu, rouvre Options > Packs de ressources pour l'activer."))),
                    );
                }
            }
            if ui.button(crate::i18n::t("Envoyer un monde…")).on_hover_text(crate::i18n::t("Le dossier d'un monde (celui qui contient level.dat).")).clicked() {
                if let Some(world) = rfd::FileDialog::new().set_title(crate::i18n::t("Dossier du monde à envoyer")).pick_folder() {
                    let (to, with, core) = (to.clone(), with.clone(), app.core.clone());
                    let what = format!("{} {}", crate::i18n::t("Envoi du monde"), world.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
                    transfer(app, what, move |progress| youlauncher_core::switch::send_world(&core, &to, &with, &world, progress), |app, done| app.notify(Level::Success, done));
                }
            }
            if ui.button(crate::i18n::t("Récupérer un monde…")).clicked() {
                let (to, with) = (to.clone(), with.clone());
                app.run(
                    async move { tokio::task::spawn_blocking(move || youlauncher_core::switch::switch_worlds(&to, &with)).await },
                    |app, r| match r {
                        Ok(Ok(worlds)) if worlds.is_empty() => app.notify(Level::Info, crate::i18n::t("Aucun monde sur la Switch.").to_owned()),
                        Ok(Ok(worlds)) => *SWITCH_WORLDS.lock().unwrap_or_else(|e| e.into_inner()) = Some(worlds),
                        Ok(Err(e)) => app.report(crate::i18n::t("Nintendo Switch"), &e),
                        Err(e) => app.notify(Level::Error, format!("Nintendo Switch : {e}")),
                    },
                );
            }
            // The game's resources, prepared here from the player's own Minecraft, to the phone or
            // the Switch (never in the app or the homebrew).
            let (label, tip) = if android {
                ("Envoyer les ressources (Android)…", "Pour YOUlauncher sur Android : les ressources du jeu, préparées sur ce PC depuis ton Minecraft 26.3 (environ 750 Mo).")
            } else {
                ("Envoyer les ressources (Switch)…", "Pour la Switch, depuis son écran Échanger avec le PC (pas pendant une partie) : les ressources du jeu, préparées sur ce PC depuis ton Minecraft 26.3 (environ 750 Mo). Elles remplacent les anciennes une fois toutes reçues.")
            };
            if ui.button(crate::i18n::t(label)).on_hover_text(crate::i18n::t(tip)).clicked() {
                match youlauncher_core::horizon::prepared_resources(&app.core) {
                    Some(resources) => {
                        let (to, with) = (to.clone(), with.clone());
                        transfer(
                            app,
                            if android { crate::i18n::t("Envoi des ressources du jeu au téléphone") } else { crate::i18n::t("Envoi des ressources du jeu à la Switch") }.to_owned(),
                            move |progress| youlauncher_core::switch::send_resources(&to, &with, &resources, progress),
                            |app, done| app.notify(Level::Success, done),
                        );
                    }
                    None => app.notify(
                        Level::Error,
                        crate::i18n::t("Les ressources du jeu ne sont pas encore prêtes sur ce PC : lance une fois l'instance Rust 26.3, elle les prépare.").to_owned(),
                    ),
                }
            }
            // The Switch's game folder in File Explorer, as with a USB cable (its ftp.rs, while its
            // exchange window is open).
            if !android
                && ui
                    .button(crate::i18n::t("Ouvrir les fichiers de la Switch"))
                    .on_hover_text(crate::i18n::t("Dans l'Explorateur de fichiers, comme avec un câble USB : sur la Switch, ouvre « Échanger avec le PC » (ou « Ouvrir le dossier du monde » en jeu), puis entre ici son adresse et son code."))
                    .clicked()
            {
                let url = format!("ftp://switch:{with}@{to}:28775/");
                if let Err(e) = std::process::Command::new("explorer.exe").arg(&url).spawn() {
                    app.notify(Level::Error, format!("Explorateur : {e}"));
                }
            }
        });
    });
    if let Some((what, fraction)) = busy {
        ui.add_space(4.0);
        let text = match fraction {
            Some(f) => format!("{what} · {} %", (f * 100.0).round() as u32),
            None => format!("{what} · {}", crate::i18n::t("la Switch prépare le monde…")),
        };
        let bar = egui::ProgressBar::new(fraction.unwrap_or(0.0)).text(text).desired_width(ui.available_width().min(520.0));
        ui.add(if fraction.is_none() { bar.animate(true) } else { bar });
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(150));
    }
    let listed: Option<Vec<(String, u64)>> =
        SWITCH_WORLDS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|w| w.iter().map(|w| (w.folder.clone(), w.bytes)).collect());
    let Some(worlds) = listed else { return };
    ui.add_space(4.0);
    ui.label(theme::small(crate::i18n::t("Mondes de la Switch : choisis-en un, puis le dossier du PC où l'enregistrer.")));
    let mut close = false;
    let idle = SWITCH_TRANSFER.lock().unwrap_or_else(|e| e.into_inner()).is_none();
    for (folder, bytes) in worlds {
        ui.horizontal(|ui| {
            ui.label(format!("{folder} · {:.1} Mo", bytes as f64 / 1_048_576.0));
            if ui.add_enabled(idle, egui::Button::new(crate::i18n::t("Enregistrer sur le PC…")).small()).clicked() {
                if let Some(dest) = rfd::FileDialog::new().set_title(crate::i18n::t("Où enregistrer le monde")).pick_folder() {
                    let (to, with, core) = (to.clone(), with.clone(), app.core.clone());
                    let what = format!("{} {folder}", crate::i18n::t("Récupération du monde"));
                    transfer(
                        app,
                        what,
                        move |progress| youlauncher_core::switch::fetch_world(&core, &to, &with, &folder, &dest, progress),
                        |app, path| app.notify(Level::Success, format!("{} {}", crate::i18n::t("Monde enregistré :"), path.display())),
                    );
                }
            }
        });
    }
    if ui.small_button(crate::i18n::t("Fermer la liste")).clicked() {
        close = true;
    }
    if close {
        SWITCH_WORLDS.lock().unwrap_or_else(|e| e.into_inner()).take();
    }
}
