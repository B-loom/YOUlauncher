//! "Serveurs": saved servers with their live status (Server List Ping), favourites and Join.

use eframe::egui::{self, Align, Layout, RichText, Vec2};
use youlauncher_core::servers::{self, Server};

use crate::app::{header, App, Level, ServerState};
use crate::icons::{self, Icon};
use crate::images::Source;
use crate::pages::instance_picker;
use crate::theme::{self, ACCENT2, MUTED};

#[derive(Default)]
pub struct State {
    editing: Option<Edit>,
    pinged: bool,
}

struct Edit {
    server: Server,
    address: String,
    error: Option<String>,
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| header(ui, "Serveurs", crate::i18n::t("État, joueurs et latence tels que le serveur les annonce.")));
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            if icons::text_button(ui, Icon::Plus, crate::i18n::t("Ajouter un serveur")).clicked() {
                app.servers_page.editing = Some(Edit {
                    server: Server { id: 0, name: String::new(), address: String::new(), port: 25565, description: String::new(), instance: app.instances.first().map(|i| i.id.clone()), favorite: false },
                    address: String::new(),
                    error: None,
                });
            }
            if icons::text_button(ui, Icon::Refresh, crate::i18n::t("Actualiser")).clicked() {
                for id in app.servers.list.iter().map(|s| s.id).collect::<Vec<_>>() {
                    app.ping_server(id);
                }
            }
        });
    });
    if !app.servers_page.pinged {
        app.servers_page.pinged = true;
        for id in app.servers.list.iter().map(|s| s.id).collect::<Vec<_>>() {
            app.ping_server(id);
        }
    }
    edit_dialog(app, ui.ctx());
    if app.servers.list.is_empty() {
        ui.label(theme::muted(crate::i18n::t("Aucun serveur enregistré.")));
        return;
    }
    let mut list = app.servers.list.clone();
    list.sort_by_key(|s| !s.favorite);
    for s in list {
        ui.push_id(s.id, |ui| row(app, ui, &s));
        ui.add_space(6.0);
    }
    ui.label(theme::small(crate::i18n::t("Les adresses passant par un enregistrement DNS SRV doivent être saisies avec leur hôte et port réels.")));
}

fn row(app: &mut App, ui: &mut egui::Ui, s: &Server) {
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(52.0), egui::Sense::hover());
            let icon = match app.statuses.get(&s.id) {
                Some(ServerState::Online(st)) => st.icon.clone(),
                _ => None,
            };
            let tex = icon.and_then(|bytes| app.images.get(&app.core, ui.ctx(), &format!("server:{}", s.id), Source::Bytes(std::sync::Arc::new(bytes)), 64));
            match tex {
                Some(t) => {
                    ui.painter().image(t.id(), rect, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)), egui::Color32::WHITE);
                }
                None => {
                    ui.painter().rect_filled(rect, 10.0, theme::FIELD());
                    icons::paint(ui.painter(), rect.shrink(14.0), Icon::Servers, MUTED());
                }
            }
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&s.name).font(theme::bold(15.5)));
                    ui.label(theme::small(format!("{}:{}", s.address, s.port)));
                });
                match app.statuses.get(&s.id) {
                    Some(ServerState::Online(st)) => {
                        ui.horizontal(|ui| {
                            theme::dot(ui, theme::SUCCESS());
                            ui.label(RichText::new(format!("En ligne · {}/{} joueurs", st.online, st.max)).size(13.0));
                            if let Some(l) = st.latency_ms {
                                theme::badge(ui, &format!("{l} ms"), if l < 80 { theme::SUCCESS() } else if l < 200 { theme::WARNING() } else { theme::DANGER() });
                            }
                            theme::badge(ui, &st.version, ACCENT2());
                        });
                        if !st.motd.is_empty() {
                            ui.label(RichText::new(&st.motd).size(12.5).color(MUTED()));
                        }
                    }
                    Some(ServerState::Offline(e)) => {
                        ui.horizontal(|ui| {
                            theme::dot(ui, theme::DANGER());
                            ui.label(RichText::new(crate::i18n::t("Hors ligne ou injoignable")).size(13.0)).on_hover_text(e);
                        });
                    }
                    _ => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(theme::small(crate::i18n::t("Vérification…")));
                        });
                    }
                }
                if !s.description.is_empty() {
                    ui.label(theme::small(&s.description));
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icons::button(ui, Icon::Trash, crate::i18n::t("Supprimer")).clicked() {
                    let (id, name) = (s.id, s.name.clone());
                    app.ask(format!("Supprimer {name} ?"), crate::i18n::t("Le serveur est retiré de ta liste."), crate::i18n::t("Supprimer"), move |app| {
                        app.servers.list.retain(|x| x.id != id);
                        if let Err(e) = app.servers.save(&app.core) {
                            app.report("Serveurs", &e);
                        }
                    });
                }
                if icons::button(ui, Icon::Settings, "Modifier").clicked() {
                    app.servers_page.editing = Some(Edit { address: format!("{}:{}", s.address, s.port), server: s.clone(), error: None });
                }
                let star = icons::button(ui, Icon::Star, if s.favorite { crate::i18n::t("Retirer des favoris") } else { crate::i18n::t("Ajouter aux favoris") });
                if s.favorite {
                    icons::paint(ui.painter(), star.rect.shrink(8.0), Icon::Star, theme::WARNING());
                }
                if star.clicked() {
                    if let Some(x) = app.servers.list.iter_mut().find(|x| x.id == s.id) {
                        x.favorite = !x.favorite;
                    }
                    if let Err(e) = app.servers.save(&app.core) {
                        app.report("Serveurs", &e);
                    }
                }
                let inst = s.instance.as_ref().and_then(|id| app.instance(id)).cloned();
                let label = inst.as_ref().map(|i| format!("Rejoindre avec {}", i.name)).unwrap_or_else(|| "Rejoindre".into());
                if ui.add_enabled(inst.is_some(), egui::Button::new(RichText::new(label).strong())).on_disabled_hover_text(crate::i18n::t("Choisis une instance pour ce serveur (Modifier)")).clicked() {
                    if let Some(i) = inst {
                        app.launch(i, Some((s.address.clone(), s.port)));
                    }
                }
            });
        });
    });
}

fn edit_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(mut e) = app.servers_page.editing.take() else { return };
    let mut keep = true;
    let mut save = false;
    egui::Modal::new(egui::Id::new("server-edit")).show(ctx, |ui| {
        ui.set_width(480.0);
        ui.label(theme::section(if e.server.id == 0 { crate::i18n::t("Ajouter un serveur") } else { crate::i18n::t("Modifier le serveur") }));
        ui.add_space(8.0);
        egui::Grid::new("server-grid").num_columns(2).spacing([14.0, 10.0]).show(ui, |ui| {
            ui.label("Nom");
            ui.add(egui::TextEdit::singleline(&mut e.server.name).desired_width(300.0));
            ui.end_row();
            ui.label("Adresse");
            ui.add(egui::TextEdit::singleline(&mut e.address).hint_text(crate::i18n::t("play.exemple.fr ou ip:port")).desired_width(300.0));
            ui.end_row();
            ui.label("Description");
            ui.add(egui::TextEdit::singleline(&mut e.server.description).desired_width(300.0));
            ui.end_row();
            ui.label("Instance");
            instance_picker(ui, "server-instance", &app.instances, &mut e.server.instance, |_| true);
            ui.end_row();
            ui.label("");
            ui.checkbox(&mut e.server.favorite, crate::i18n::t("Favori (affiché sur l'accueil)"));
            ui.end_row();
        });
        if let Some(err) = &e.error {
            ui.label(RichText::new(err).color(theme::DANGER()));
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if theme::primary_button(ui, "Enregistrer", Vec2::new(140.0, 36.0), !e.server.name.trim().is_empty() && !e.address.trim().is_empty()).clicked() {
                save = true;
            }
            if ui.button(crate::i18n::t("Annuler")).clicked() {
                keep = false;
            }
        });
    });
    if save {
        match servers::parse_address(&e.address) {
            Ok((host, port)) => {
                e.server.address = host;
                e.server.port = port;
                e.server.name = e.server.name.trim().to_string();
                app.servers.upsert(e.server.clone());
                match app.servers.save(&app.core) {
                    Ok(()) => app.notify(Level::Success, format!("Serveur {} enregistré.", e.server.name)),
                    Err(err) => app.report("Serveurs", &err),
                }
                let id = app.servers.list.iter().find(|s| s.name == e.server.name && s.address == e.server.address).map(|s| s.id);
                if let Some(id) = id {
                    app.ping_server(id);
                }
                keep = false;
            }
            Err(err) => e.error = Some(format!("{err:#}")),
        }
    }
    if keep {
        app.servers_page.editing = Some(e);
    }
}
