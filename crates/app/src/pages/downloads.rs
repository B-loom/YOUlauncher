//! "Téléchargements": live jobs (progress, speed, size, time left), pause and resume of
//! installs, interrupted installs from a previous session, and the history.

use std::sync::atomic::Ordering;

use eframe::egui::{self, Align, Layout, RichText};
use youlauncher_core::download::Verify;
use youlauncher_core::jobs::{JobState, Resume};
use youlauncher_core::util::human_size;

use crate::app::{header, App, Level};
use crate::theme::{self, MUTED};

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    header(
        ui,
        crate::i18n::t("Téléchargements"),
        &format!(
            "{} téléchargement(s) en parallèle (réglable dans Paramètres). Les fichiers déjà vérifiés sont réutilisés, jamais retéléchargés.",
            app.core.settings().parallel_downloads
        ),
    );

    let jobs = app.core.jobs.all();
    ui.horizontal(|ui| {
        ui.label(theme::section(crate::i18n::t("Cette session")));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if jobs.iter().any(|j| !j.is_running()) && ui.small_button(crate::i18n::t("Retirer les terminés")).clicked() {
                app.core.jobs.clear_finished();
            }
        });
    });
    ui.add_space(4.0);
    if jobs.is_empty() {
        ui.label(theme::muted(crate::i18n::t("Aucun téléchargement en cours.")));
    }
    for job in jobs.iter().rev() {
        ui.push_id(job.id, |ui| {
            theme::card().inner_margin(egui::Margin::same(14)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let state = job.state();
                ui.horizontal(|ui| {
                    let (color, label) = match &state {
                        JobState::Running => (theme::ACCENT2(), crate::i18n::t("En cours")),
                        JobState::Done => (theme::SUCCESS(), crate::i18n::t("Terminé")),
                        JobState::Cancelled => (theme::WARNING(), if job.resume.is_some() { crate::i18n::t("En pause") } else { crate::i18n::t("Annulé") }),
                        JobState::Failed(_) => (theme::DANGER(), crate::i18n::t("Échec")),
                    };
                    ui.label(RichText::new(&job.title).font(theme::bold(15.0)));
                    theme::badge(ui, label, color);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if state == JobState::Running {
                            let label = if job.resume.is_some() { "Pause" } else { crate::i18n::t("Annuler") };
                            if ui.button(label).on_hover_text(crate::i18n::t("Les fichiers déjà terminés et vérifiés sont conservés.")).clicked() {
                                job.cancel();
                            }
                        } else if let (Some(resume), JobState::Cancelled | JobState::Failed(_)) = (&job.resume, &state) {
                            if ui.button(RichText::new("Reprendre").strong()).clicked() {
                                resume_job(app, resume.clone());
                            }
                        }
                    });
                });
                let done = job.bytes_done.load(Ordering::Relaxed);
                let total = job.bytes_total.load(Ordering::Relaxed);
                let files = (job.files_done.load(Ordering::Relaxed), job.files_total.load(Ordering::Relaxed));
                if state == JobState::Running {
                    ui.label(theme::small(job.stage()));
                    ui.add_space(4.0);
                    theme::progress(ui, job.fraction(), ui.available_width());
                    ui.add_space(4.0);
                    let speed = job.speed.load(Ordering::Relaxed);
                    let eta = job.eta_secs().map(|s| format!(" · reste ~{}", theme::duration(s))).unwrap_or_default();
                    ui.label(theme::small(format!(
                        "{} / {} · {}/s · {} / {} fichiers{eta}",
                        human_size(done),
                        if total > 0 { human_size(total) } else { "?".into() },
                        human_size(speed),
                        files.0,
                        files.1
                    )));
                } else {
                    let detail = match &state {
                        JobState::Failed(e) => e.clone(),
                        _ => format!("{} téléchargés · {} fichiers · {}", human_size(done), files.0, theme::duration(job.elapsed_secs() as u64)),
                    };
                    ui.label(RichText::new(detail).size(12.5).color(if matches!(state, JobState::Failed(_)) { theme::DANGER() } else { MUTED() }));
                }
            });
        });
        ui.add_space(6.0);
    }

    let pending: Vec<Resume> = app
        .core
        .jobs
        .pending()
        .into_iter()
        .filter(|r| !jobs.iter().any(|j| j.resume.as_ref() == Some(r)))
        .collect();
    if !pending.is_empty() {
        ui.add_space(10.0);
        ui.label(theme::section(crate::i18n::t("Interrompus lors d'une session précédente")));
        ui.add_space(4.0);
        for r in pending {
            let Resume::Instance { id } = &r;
            let name = app.instance(id).map(|i| i.name.clone());
            theme::card().inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Installation de {}", name.clone().unwrap_or_else(|| id.clone()))).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Oublier").clicked() {
                            app.core.jobs.forget_pending(&r);
                        }
                        if name.is_some() && ui.button(RichText::new("Reprendre").strong()).clicked() {
                            resume_job(app, r.clone());
                        }
                    });
                });
            });
            ui.add_space(4.0);
        }
    }

    ui.add_space(14.0);
    let history = app.core.jobs.history();
    ui.horizontal(|ui| {
        ui.label(theme::section("Historique"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if !history.is_empty() && ui.small_button(crate::i18n::t("Effacer l'historique")).clicked() {
                app.core.jobs.clear_history();
            }
        });
    });
    ui.add_space(4.0);
    if history.is_empty() {
        ui.label(theme::muted("Vide."));
    }
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        for h in history.iter().take(40) {
            ui.horizontal(|ui| {
                let (color, text) = match h.result.as_str() {
                    "ok" => (theme::SUCCESS(), crate::i18n::t("Terminé").to_string()),
                    "cancelled" => (theme::WARNING(), crate::i18n::t("Annulé").to_string()),
                    e => (theme::DANGER(), format!("Échec : {e}")),
                };
                theme::dot(ui, color);
                ui.label(RichText::new(&h.title).size(13.5));
                ui.label(theme::small(format!("{} · {} · {} fichiers", theme::ago(h.finished_at), human_size(h.bytes), h.files)));
                ui.label(RichText::new(text).size(12.0).color(color)).on_hover_text(&h.result);
            });
        }
    });
}

fn resume_job(app: &mut App, r: Resume) {
    let Resume::Instance { id } = &r;
    match app.instance(id).cloned() {
        Some(inst) => app.install_instance(inst, Verify::Size),
        None => {
            app.core.jobs.forget_pending(&r);
            app.notify(Level::Info, crate::i18n::t("Cette instance n'existe plus."));
        }
    }
}
