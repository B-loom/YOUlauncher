//! The launcher's language: French or English. The Langue setting is `auto` (the system's
//! language: French when Windows is in French, else English), `fr` or `en`.

use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

/// Whether the system's language is French (`fr`, `fr-FR`, `fr-CA`…).
pub fn system_is_french() -> bool {
    sys_locale::get_locale().is_some_and(|l| l.to_ascii_lowercase().starts_with("fr"))
}

/// Whether the Langue setting `language` means English.
pub fn english_for(language: &str) -> bool {
    match language {
        "en" => true,
        "fr" => false,
        _ => !system_is_french(),
    }
}

/// Applies the Langue setting: the interface follows it from the next frame.
pub fn apply(language: &str) {
    ENGLISH.store(english_for(language), Ordering::Relaxed);
}

/// Whether the interface is in English now.
pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// `fr` or `en`, as the interface is now.
pub fn pick<'a>(fr: &'a str, en: &'a str) -> &'a str {
    if english() { en } else { fr }
}
