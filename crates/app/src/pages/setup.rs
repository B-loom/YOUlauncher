//! The first-launch setup (1.0.2): the theme, the official launcher's folder, adding the Rust
//! 26.3 engine to the official launcher, and a few other settings. It opens until it is gone
//! through once (`Settings::setup_done`); everything stays changeable in the settings.

use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke, StrokeKind, Vec2};
use youlauncher_core::official;
use youlauncher_core::Core;

use crate::app::{App, Level};
use crate::theme::{self, ACCENT, BORDER, MUTED, TEXT};

pub struct State {
    step: usize,
    light: bool,
    minecraft_dir: String,
    horizon_in_official: bool,
    language: String,
    minimize_on_launch: bool,
    notifications: bool,
    animations: bool,
}

const STEPS: usize = 5;

impl State {
    pub fn new(core: &Core) -> State {
        let s = core.settings();
        State {
            step: 0,
            light: s.light_theme,
            minecraft_dir: official::dir(core).map(|d| d.display().to_string()).unwrap_or_default(),
            horizon_in_official: s.horizon_in_official,
            language: s.language,
            minimize_on_launch: s.minimize_on_launch,
            notifications: s.notifications,
            animations: s.animations,
        }
    }
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    let Some(mut st) = app.setup.take() else { return };
    let mut finish = false;
    egui::Modal::new(egui::Id::new("first-setup")).show(ctx, |ui| {
        ui.set_width(620.0);
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::hover());
            let tex = app.logo_texture();
            ui.painter().image(tex.id(), rect, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)), Color32::WHITE);
            ui.vertical(|ui| {
                ui.label(RichText::new(crate::i18n::t("Bienvenue sur YOUlauncher")).font(theme::bold(22.0)).color(TEXT()));
                ui.label(theme::small(format!("{} {} / {STEPS}", crate::i18n::t("Réglages du premier lancement · étape"), st.step + 1)));
            });
        });
        ui.add_space(6.0);
        steps_bar(ui, st.step);
        ui.add_space(14.0);
        match st.step {
            0 => theme_step(ctx, ui, &mut st),
            1 => folder_step(ui, &mut st),
            2 => horizon_step(ui, &mut st),
            3 => other_step(ui, &mut st),
            _ => done_step(ui, &st),
        }
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            if st.step > 0 && ui.button(crate::i18n::t("Précédent")).clicked() {
                st.step -= 1;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let last = st.step + 1 == STEPS;
                let label = if last { crate::i18n::t("Commencer") } else { crate::i18n::t("Suivant") };
                if theme::primary_button(ui, label, Vec2::new(150.0, 38.0), true).clicked() {
                    if last {
                        finish = true;
                    } else {
                        st.step += 1;
                    }
                }
                if !last && ui.button(crate::i18n::t("Passer")).on_hover_text(crate::i18n::t("Garder les réglages par défaut (modifiables dans Paramètres)")).clicked() {
                    finish = true;
                }
            });
        });
    });
    if finish {
        save(app, &st);
    } else {
        app.setup = Some(st);
    }
}

fn steps_bar(ui: &mut egui::Ui, step: usize) {
    let width = ui.available_width();
    let gap = 6.0;
    let w = (width - gap * (STEPS as f32 - 1.0)) / STEPS as f32;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for i in 0..STEPS {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 5.0), egui::Sense::hover());
            if i <= step {
                theme::gradient_rect(ui.painter(), rect, ACCENT(), theme::ACCENT2(), CornerRadius::same(3));
            } else {
                ui.painter().rect_filled(rect, CornerRadius::same(3), theme::TRACK());
            }
        }
    });
}

fn theme_step(ctx: &egui::Context, ui: &mut egui::Ui, st: &mut State) {
    ui.label(theme::section(crate::i18n::t("Apparence")));
    ui.label(theme::muted(crate::i18n::t("Clair ou sombre ? Tu pourras changer dans les paramètres.")));
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        for (light, name) in [(false, crate::i18n::t("Sombre")), (true, crate::i18n::t("Clair"))] {
            if theme_card(ui, light, name, st.light == light).clicked() && st.light != light {
                st.light = light;
                theme::apply(ctx, light);
            }
        }
    });
}

/// A small picture of the launcher in that theme.
fn theme_card(ui: &mut egui::Ui, light: bool, name: &str, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(286.0, 170.0), egui::Sense::click());
    let (bg, side, card, text) = if light {
        (Color32::from_rgb(242, 244, 248), Color32::WHITE, Color32::WHITE, Color32::from_rgb(21, 26, 38))
    } else {
        (Color32::from_rgb(13, 17, 26), Color32::from_rgb(17, 22, 33), Color32::from_rgb(23, 29, 43), Color32::from_rgb(232, 236, 243))
    };
    let p = ui.painter();
    let frame = rect.shrink(4.0);
    p.rect_filled(frame, CornerRadius::same(14), bg);
    let rail = egui::Rect::from_min_size(frame.min, Vec2::new(34.0, frame.height() - 34.0));
    p.rect_filled(rail, CornerRadius { nw: 14, ne: 0, sw: 0, se: 0 }, side);
    for i in 0..4 {
        p.rect_filled(egui::Rect::from_min_size(rail.min + Vec2::new(9.0, 12.0 + i as f32 * 22.0), Vec2::splat(16.0)), CornerRadius::same(5), if i == 0 { ACCENT() } else { text.gamma_multiply(0.25) });
    }
    let banner = egui::Rect::from_min_max(frame.min + Vec2::new(44.0, 10.0), egui::Pos2::new(frame.right() - 10.0, frame.top() + 76.0));
    theme::gradient_rect(p, banner, Color32::from_rgb(46, 150, 70), Color32::from_rgb(28, 120, 205), CornerRadius::same(10));
    for i in 0..3 {
        let c = egui::Rect::from_min_size(egui::Pos2::new(banner.left() + i as f32 * 66.0, banner.bottom() + 8.0), Vec2::new(58.0, 44.0));
        p.rect(c, CornerRadius::same(8), card, Stroke::new(1.0_f32, text.gamma_multiply(0.12)), StrokeKind::Inside);
    }
    let label = egui::Rect::from_min_max(egui::Pos2::new(frame.left(), frame.bottom() - 34.0), frame.max);
    p.text(label.center(), egui::Align2::CENTER_CENTER, name, theme::bold(15.0), text);
    let stroke = if selected { Stroke::new(2.5_f32, ACCENT()) } else { Stroke::new(1.0_f32, BORDER()) };
    p.rect_stroke(rect.shrink(2.0), CornerRadius::same(16), stroke, StrokeKind::Inside);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn folder_step(ui: &mut egui::Ui, st: &mut State) {
    ui.label(theme::section(crate::i18n::t("Dossier de Minecraft")));
    ui.label(theme::muted(crate::i18n::t("Le dossier du launcher officiel (« .minecraft ») : YOUlauncher y liste tes versions, y ajoute Fabric, Forge… et y prend ta copie du jeu pour le moteur Rust.")));
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut st.minecraft_dir).desired_width(440.0));
        if ui.button(crate::i18n::t("Parcourir…")).clicked() {
            if let Some(p) = rfd::FileDialog::new().set_title(crate::i18n::t("Dossier Minecraft (.minecraft)")).pick_folder() {
                st.minecraft_dir = p.display().to_string();
            }
        }
    });
    let dir = std::path::PathBuf::from(st.minecraft_dir.trim());
    ui.add_space(6.0);
    if official::is_game_dir(&dir) {
        let versions = official::installed(&dir);
        let complete = versions.iter().filter(|v| v.complete).count();
        ui.label(RichText::new(format!("✓ {} · {complete} {}", crate::i18n::t("Dossier trouvé"), crate::i18n::t("version(s) téléchargée(s)"))).color(theme::SUCCESS()));
    } else {
        ui.label(RichText::new(crate::i18n::t("Pas de launcher officiel dans ce dossier. Installe-le et lance-le une fois, ou choisis un autre dossier.")).color(theme::WARNING()));
    }
    ui.label(theme::small(crate::i18n::t("Pour télécharger une version, passe toujours par le launcher officiel : il vérifie que tu possèdes le jeu.")));
}

fn horizon_step(ui: &mut egui::Ui, st: &mut State) {
    ui.label(theme::section(crate::i18n::t("Horizon 26.3 dans le launcher officiel")));
    ui.label(theme::muted(crate::i18n::t("Le launcher officiel peut lancer le moteur Rust 26.3 avec ton compte Microsoft, comme une version normale : l'installation « YOUlauncher Rust 26.3 » y est ajoutée.")));
    ui.add_space(10.0);
    ui.checkbox(&mut st.horizon_in_official, crate::i18n::t("Ajouter automatiquement Horizon 26.3 au launcher officiel"));
    ui.label(theme::small(crate::i18n::t("Elle est ajoutée (ou mise à jour) dès qu'une instance Rust 26.3 est prête. Le fichier launcher_profiles.json est sauvegardé une fois avant.")));
}

fn other_step(ui: &mut egui::Ui, st: &mut State) {
    ui.label(theme::section(crate::i18n::t("Autres réglages")));
    ui.add_space(8.0);
    egui::Grid::new("setup-other").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
        ui.label(crate::i18n::t("Langue"));
        ui.horizontal(|ui| {
            ui.selectable_value(&mut st.language, "auto".to_string(), crate::i18n::t("Auto (système)"));
            ui.selectable_value(&mut st.language, "fr".to_string(), crate::i18n::t("Français"));
            ui.selectable_value(&mut st.language, "en".to_string(), "English");
        });
        ui.end_row();
        ui.label(crate::i18n::t("Au lancement du jeu"));
        ui.checkbox(&mut st.minimize_on_launch, crate::i18n::t("Réduire YOUlauncher"));
        ui.end_row();
        ui.label("Notifications");
        ui.checkbox(&mut st.notifications, crate::i18n::t("Afficher les notifications"));
        ui.end_row();
        ui.label("Animations");
        ui.checkbox(&mut st.animations, crate::i18n::t("Transitions animées"));
        ui.end_row();
    });
}

fn done_step(ui: &mut egui::Ui, st: &State) {
    ui.label(theme::section(crate::i18n::t("C'est prêt")));
    ui.add_space(6.0);
    let line = |ui: &mut egui::Ui, k: &str, v: String| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(k).color(MUTED()));
            ui.label(RichText::new(v).strong());
        });
    };
    line(ui, crate::i18n::t("Thème :"), if st.light { crate::i18n::t("clair") } else { crate::i18n::t("sombre") }.into());
    line(ui, crate::i18n::t("Dossier Minecraft :"), st.minecraft_dir.clone());
    line(ui, crate::i18n::t("Horizon dans le launcher officiel :"), if st.horizon_in_official { crate::i18n::t("oui") } else { crate::i18n::t("non") }.into());
    ui.add_space(8.0);
    ui.label(theme::muted(crate::i18n::t("Tout reste modifiable dans Paramètres.")));
}

fn save(app: &mut App, st: &State) {
    let dir = st.minecraft_dir.trim().to_string();
    let minecraft_dir = (!dir.is_empty() && Some(std::path::PathBuf::from(&dir)) != official::default_dir()).then_some(dir);
    let result = app.core.update_settings(|s| {
        s.light_theme = st.light;
        s.minecraft_dir = minecraft_dir;
        s.horizon_in_official = st.horizon_in_official;
        s.language = st.language.clone();
        s.minimize_on_launch = st.minimize_on_launch;
        s.notifications = st.notifications;
        s.animations = st.animations;
        s.setup_done = true;
    });
    if let Err(e) = result {
        app.report(crate::i18n::t("Réglages"), &e);
        return;
    }
    youlauncher_core::i18n::apply(&st.language);
    app.apply_animation_setting();
    theme::apply(&app.ctx, st.light);
    app.versions.invalidate();
    app.sync_official_launcher();
    app.notify(Level::Success, crate::i18n::t("Réglages enregistrés. Bon jeu !"));
    // Then the tutorial, the first time.
    if !app.core.settings().tutorial_done {
        app.tutorial = Some(crate::pages::tutorial::State::default());
    }
}
