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
    header(ui, "Comptes", "Plusieurs comptes possibles ; le compte actif lance le jeu.");
    let list = app.accounts.list.clone();
    let active = app.accounts.active.clone();
    if list.is_empty() {
        ui.label(theme::muted("Aucun compte pour l'instant."));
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
                        theme::badge(ui, "Actif", ACCENT2);
                    }
                });
                match a.kind {
                    AccountKind::Microsoft => {
                        theme::badge(ui, "Compte Microsoft authentifié", theme::SUCCESS);
                    }
                    AccountKind::Offline => {
                        theme::badge(ui, "Hors ligne : non authentifié", theme::WARNING)
                            .on_hover_text("Pour jouer en solo et sur les serveurs qui autorisent explicitement le mode hors ligne. Ne permet pas de rejoindre les serveurs en ligne.");
                    }
                }
                ui.label(theme::small(format!("UUID {}", a.uuid)));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(RichText::new("Déconnecter").color(theme::DANGER)).clicked() {
                    let (uuid, name) = (a.uuid.clone(), a.name.clone());
                    app.ask(
                        format!("Retirer {name} ?"),
                        "Le compte et ses jetons sont effacés de cet ordinateur.",
                        "Retirer",
                        move |app| {
                            match accounts::remove(&app.core, &uuid) {
                                Ok(()) => app.notify(Level::Success, format!("{name} est déconnecté.")),
                                Err(e) => app.report("Déconnexion", &e),
                            }
                            app.reload_accounts();
                        },
                    );
                }
                if a.kind == AccountKind::Microsoft {
                    let busy = app.accounts_page.busy.as_deref() == Some(a.uuid.as_str());
                    if ui.add_enabled(!busy, egui::Button::new(if busy { "Renouvellement…" } else { "Renouveler" })).clicked() {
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
                if !active && ui.button("Utiliser").clicked() {
                    if let Err(e) = accounts::set_active(&app.core, &a.uuid) {
                        app.report("Compte", &e);
                    }
                    app.reload_accounts();
                }
            });
        });
    });
}

fn microsoft_card(app: &mut App, ui: &mut egui::Ui) {
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(theme::section("Compte Microsoft"));
        ui.label(theme::muted("Connexion officielle : tu valides sur la page de Microsoft, YOUlauncher ne voit jamais ton mot de passe. Les jetons sont gardés dans le gestionnaire d'identifiants de Windows."));
        ui.add_space(8.0);
        if app.core.settings().client_id().is_none() {
            ui.label(RichText::new("Identifiant d'application Microsoft requis").color(theme::WARNING).strong());
            ui.label(theme::small(
                "Mojang n'autorise la connexion qu'aux applications Azure qu'il a approuvées. Crée une application Azure (comptes personnels, flux public activé), demande son approbation à Mojang, puis colle son client ID ici. Guide : docs/microsoft-auth.md.",
            ));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut app.accounts_page.client_id).hint_text("00000000-0000-0000-0000-000000000000").desired_width(300.0));
                let id = app.accounts_page.client_id.trim().to_string();
                if ui.add_enabled(id.len() >= 32, egui::Button::new("Enregistrer")).clicked() {
                    match app.core.update_settings(|s| s.msa_client_id = id) {
                        Ok(()) => app.notify(Level::Success, "Identifiant d'application enregistré."),
                        Err(e) => app.report("Paramètres", &e),
                    }
                }
            });
            return;
        }
        match &app.accounts_page.sign_in {
            None => {
                if theme::primary_button(ui, "Se connecter avec Microsoft", Vec2::new(260.0, 40.0), true)
                    .on_hover_text("Ouvre la page de connexion officielle de Microsoft dans ton navigateur.")
                    .clicked()
                {
                    start_browser_sign_in(app);
                }
                ui.add_space(4.0);
                if ui
                    .link(theme::small("Autre appareil ou navigateur bloqué ? Se connecter avec un code"))
                    .clicked()
                {
                    start_sign_in(app);
                }
            }
            Some(s) => match &s.stage {
                Stage::Starting => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Contact de Microsoft…");
                    });
                }
                Stage::Browser(url) => {
                    let url = url.clone();
                    ui.label("La page de connexion Microsoft est ouverte dans ton navigateur. Connecte-toi, puis reviens ici.");
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(theme::muted("En attente de la connexion…"));
                    });
                    if ui.button("Rouvrir la page Microsoft").clicked() {
                        let _ = open::that_detached(&url);
                    }
                }
                Stage::Code(code) => {
                    let code = code.clone();
                    ui.label("1. Ouvre la page de Microsoft :");
                    if ui.link(&code.verification_uri).clicked() {
                        let _ = open::that_detached(&code.verification_uri);
                    }
                    ui.label("2. Saisis ce code :");
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(220.0, 52.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 10.0, theme::FIELD);
                        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, &code.user_code, theme::bold(26.0), ACCENT2);
                        if ui.button("Copier le code").clicked() {
                            ui.ctx().copy_text(code.user_code.clone());
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(theme::muted("En attente de ta validation…"));
                    });
                }
            },
        }
        if app.accounts_page.sign_in.is_some() && ui.button("Annuler").clicked() {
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
                    Err(e) => app.report("Connexion Microsoft", &e),
                }
                app.reload_accounts();
            });
        }
        Err(e) => {
            app.accounts_page.sign_in = None;
            app.report("Connexion Microsoft", &e);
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
                    Err(e) => app.report("Connexion Microsoft", &e),
                }
                app.reload_accounts();
            });
        }
        Err(e) => {
            app.accounts_page.sign_in = None;
            app.report("Connexion Microsoft", &e);
        }
    });
}

fn offline_card(app: &mut App, ui: &mut egui::Ui) {
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(theme::section("Profil hors ligne"));
        ui.label(theme::muted("Un simple pseudo local, sans authentification. Pour le solo et les serveurs qui autorisent explicitement le mode hors ligne."));
        ui.add_space(8.0);
        let name = app.accounts_page.offline_name.trim().to_string();
        let valid = accounts::valid_name(&name);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut app.accounts_page.offline_name).hint_text("Pseudo (3 à 16 caractères)").desired_width(220.0));
            if ui.add_enabled(valid, egui::Button::new("Ajouter")).clicked() {
                match accounts::add_offline(&app.core, &name) {
                    Ok(a) => {
                        app.notify(Level::Success, format!("Profil hors ligne {} ajouté.", a.name));
                        app.accounts_page.offline_name.clear();
                    }
                    Err(e) => app.report("Profil hors ligne", &e),
                }
                app.reload_accounts();
            }
        });
        if !name.is_empty() && !valid {
            ui.label(RichText::new("Lettres, chiffres et _ uniquement, 3 à 16 caractères.").color(theme::WARNING).size(12.5));
        }
        ui.add_space(4.0);
        ui.label(RichText::new("Ce profil n'est pas un compte Microsoft et ne contourne aucune authentification.").size(12.0).color(MUTED));
    });
}
