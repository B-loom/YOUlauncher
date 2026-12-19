//! The tutorial (1.0.4): what matters once the first-launch setup is done, in a few pages: start
//! the game, Minecraft in the official launcher, accounts, the Switch and the phone, updates. It
//! opens once (`Settings::tutorial_done`), and again from Settings.

use eframe::egui::{self, RichText, Stroke, Vec2};

use crate::app::{App, Page};
use crate::theme::{self, ACCENT, TEXT};

#[derive(Default)]
pub struct State {
    page: usize,
}

/// Each page's title, text (in French: crate::i18n::t gives the English) and the launcher page it
/// shows behind the window.
const PAGES: [(&str, &str, Page); 5] = [
    ("Lancer le jeu", "Choisis une installation dans Jouer (ou le grand bouton JOUER de l'accueil), puis clique sur JOUER. « Rust 26.3 » est le moteur Rust : rapide, sans Java. Les versions officielles (avec Fabric, Forge…) se lancent de la même façon.", Page::Play),
    ("Minecraft dans le launcher officiel", "YOUlauncher ajoute « YOUlauncher Rust 26.3 » au launcher Minecraft officiel. Ouvre le launcher officiel, choisis cette installation et clique sur Jouer : c'est ce qui prouve que tu as Minecraft et donne la session pour les serveurs en ligne (environ 24 h). Réglage : Paramètres > Ajouter automatiquement Horizon 26.3 au launcher officiel.", Page::Home),
    ("Changer de compte", "Dans Comptes : ajoute ton compte Microsoft ou des profils hors ligne (Joueur1, Joueur2…). Clique sur un compte pour jouer avec. Le compte choisi est celui de la tête en bas à gauche.", Page::Accounts),
    ("Switch et téléphone", "Comptes > Nintendo Switch ou Android : envoie ta session, les ressources du jeu, tes packs et tes mondes, juste avec l'adresse et le code que la console ou le téléphone affiche.", Page::Accounts),
    ("Mises à jour", "YOUlauncher cherche une nouvelle version à chaque démarrage et te la propose. Une mise à jour marquée obligatoire doit être installée avant de jouer. Ce tutoriel se rouvre dans Paramètres.", Page::Settings),
];

pub fn show(app: &mut App, ctx: &egui::Context) {
    let Some(mut st) = app.tutorial.take() else { return };
    let (title, text, page) = PAGES[st.page];
    // The window explains the page behind it: each step opens the page it talks about.
    app.go(page);
    let mut done = false;
    egui::Window::new("tutorial")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-20.0, -20.0))
        .fixed_size(Vec2::new(400.0, 0.0))
        .frame(egui::Frame::window(&ctx.style()).stroke(Stroke::new(2.0, ACCENT())).inner_margin(egui::Margin::same(18)))
        .show(ctx, |ui| {
            ui.label(theme::small(format!("{} {} / {}", crate::i18n::t("Tutoriel"), st.page + 1, PAGES.len())));
            ui.add_space(4.0);
            ui.label(RichText::new(crate::i18n::t(title)).font(theme::bold(18.0)).color(TEXT()));
            ui.add_space(6.0);
            ui.add(egui::Label::new(RichText::new(crate::i18n::t(text)).size(14.0)).wrap());
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if st.page > 0 && ui.button(crate::i18n::t("Précédent")).clicked() {
                    st.page -= 1;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let last = st.page + 1 == PAGES.len();
                    let label = if last { crate::i18n::t("Terminer") } else { crate::i18n::t("Suivant") };
                    if theme::primary_button(ui, label, Vec2::new(130.0, 34.0), true).clicked() {
                        if last {
                            done = true;
                        } else {
                            st.page += 1;
                        }
                    }
                    if !last && ui.button(crate::i18n::t("Passer")).clicked() {
                        done = true;
                    }
                });
            });
        });
    if done {
        app.go(Page::Home);
        if let Err(e) = app.core.update_settings(|s| s.tutorial_done = true) {
            app.report(crate::i18n::t("Réglages"), &e);
        }
    } else {
        app.tutorial = Some(st);
    }
}
