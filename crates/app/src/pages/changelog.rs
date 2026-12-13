//! "What's new": after an update, the first start shows this version's section of the CHANGELOG
//! (French or English, as the interface), once (`Settings::seen_version`). A first install has
//! nothing to compare with and goes through the setup instead.

use eframe::egui::{self, RichText};

use crate::app::App;
use crate::theme;

const VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct State {
    /// The section's lines, each a heading (`### …`) or a paragraph or list item, joined.
    lines: Vec<Line>,
}

enum Line {
    Heading(String),
    Item(String),
    Text(String),
}

/// At start: this version's news when the player last saw an older one, or came from a version
/// before 1.0.2 (instances already there); either way this version counts as seen.
pub fn at_start(app: &mut App) {
    let seen = app.core.settings().seen_version;
    if seen == VERSION {
        return;
    }
    if !seen.is_empty() || !app.instances.is_empty() {
        let text = if youlauncher_core::i18n::english() {
            include_str!("../../../../CHANGELOG.en.md")
        } else {
            include_str!("../../../../CHANGELOG.md")
        };
        let lines = section(text, VERSION);
        if !lines.is_empty() {
            app.changelog = Some(State { lines });
        }
    }
    if let Err(e) = app.core.update_settings(|s| s.seen_version = VERSION.to_owned()) {
        app.report(crate::i18n::t("Réglages"), &e);
    }
}

/// The lines of `## [version]` up to the next `## [`, wrapped lines joined to their item.
fn section(text: &str, version: &str) -> Vec<Line> {
    let start = format!("## [{version}]");
    let mut lines = Vec::new();
    let mut inside = false;
    for raw in text.lines() {
        if raw.starts_with("## [") {
            if inside {
                break;
            }
            inside = raw.starts_with(&start);
            continue;
        }
        if !inside || raw.trim().is_empty() {
            continue;
        }
        let clean = |s: &str| s.trim().replace("**", "").replace('`', "");
        if let Some(h) = raw.strip_prefix("### ") {
            lines.push(Line::Heading(clean(h)));
        } else if let Some(item) = raw.strip_prefix("- ") {
            lines.push(Line::Item(clean(item)));
        } else if raw.starts_with(' ') {
            match lines.last_mut() {
                Some(Line::Item(t) | Line::Text(t)) => {
                    t.push(' ');
                    t.push_str(&clean(raw));
                }
                _ => lines.push(Line::Text(clean(raw))),
            }
        } else {
            lines.push(Line::Text(clean(raw)));
        }
    }
    lines
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    // After the setup, if it is open.
    if app.setup.is_some() {
        return;
    }
    let Some(state) = &app.changelog else { return };
    let mut close = false;
    egui::Modal::new(egui::Id::new("changelog")).show(ctx, |ui| {
        ui.set_width(560.0);
        ui.label(theme::section(format!("{} {VERSION}", crate::i18n::t("Nouveautés de YOUlauncher"))));
        ui.add_space(8.0);
        egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
            for line in &state.lines {
                match line {
                    Line::Heading(h) => {
                        ui.add_space(6.0);
                        ui.label(RichText::new(h).strong());
                    }
                    Line::Item(t) => {
                        ui.horizontal_top(|ui| {
                            ui.label("•");
                            ui.add(egui::Label::new(t.as_str()).wrap());
                        });
                    }
                    Line::Text(t) => {
                        ui.add(egui::Label::new(theme::muted(t.as_str())).wrap());
                    }
                }
            }
        });
        ui.add_space(10.0);
        ui.label(theme::small(crate::i18n::t("Tes instances, mondes, serveurs et réglages sont gardés.")));
        ui.add_space(8.0);
        if ui.button(RichText::new(crate::i18n::t("Fermer")).strong()).clicked() {
            close = true;
        }
    });
    if close {
        app.changelog = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_takes_only_that_version_and_joins_wrapped_lines() {
        let text = "# Changelog\n\n## [Non publié]\n- not this\n\n## [1.0.2] — 2026-12-09\n\n### Ajouté\n- **Un** truc\n  sur deux `lignes`.\n\n## [1.0.1]\n- old\n";
        let lines = section(text, "1.0.2");
        assert_eq!(lines.len(), 2);
        assert!(matches!(&lines[0], Line::Heading(h) if h == "Ajouté"));
        assert!(matches!(&lines[1], Line::Item(t) if t == "Un truc sur deux lignes."));
    }

    #[test]
    fn this_version_has_news_in_both_languages() {
        for text in [include_str!("../../../../CHANGELOG.md"), include_str!("../../../../CHANGELOG.en.md")] {
            assert!(!section(text, VERSION).is_empty(), "no ## [{VERSION}] section");
        }
    }
}
