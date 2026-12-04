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
                ui.label(RichText::new(crate::i18n::t("Crée d'abord une instance Rust 26.3 (Jouer > Horizon).")).color(theme::WARNING));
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
        frame = frame.stroke(egui::Stroke::new(1.0_f32, theme::ACCENT.linear_multiply(0.8)));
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
                        theme::badge(ui, crate::i18n::t("Actif"), ACCENT2);
                    }
                });
                match a.kind {
                    AccountKind::Microsoft => {
                        theme::badge(ui, crate::i18n::t("Compte Microsoft authentifié"), theme::SUCCESS);
                    }
                    AccountKind::Offline => {
                        theme::badge(ui, crate::i18n::t("Hors ligne : non authentifié"), theme::WARNING)
                            .on_hover_text(crate::i18n::t("Pour jouer en solo et sur les serveurs qui autorisent explicitement le mode hors ligne. Ne permet pas de rejoindre les serveurs en ligne."));
                    }
                }
                ui.label(theme::small(format!("UUID {}", a.uuid)));
                if a.kind == AccountKind::Offline {
                    skin_row(app, ui, a);
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(RichText::new(crate::i18n::t("Déconnecter")).color(theme::DANGER)).clicked() {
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
            ui.label(RichText::new(crate::i18n::t("Identifiant d'application Microsoft requis")).color(theme::WARNING).strong());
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
                        ui.painter().rect_filled(rect, 10.0, theme::FIELD);
                        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, &code.user_code, theme::bold(26.0), ACCENT2);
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
            ui.label(RichText::new(crate::i18n::t("Lettres, chiffres et _ uniquement, 3 à 16 caractères.")).color(theme::WARNING).size(12.5));
        }
        ui.add_space(4.0);
        ui.label(RichText::new(crate::i18n::t("Ce profil n'est pas un compte Microsoft et ne contourne aucune authentification.")).size(12.0).color(MUTED));
    });
}
