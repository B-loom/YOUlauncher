//! The interface's English: every French text of the interface, with its English, in `en.tsv`
//! (`français<TAB>English`, one per line). `t` gives a text in the interface's language
//! (`youlauncher_core::i18n`): the English when there is one, else the French as written.

use std::collections::HashMap;
use std::sync::OnceLock;

fn english_texts() -> &'static HashMap<&'static str, &'static str> {
    static TEXTS: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    TEXTS.get_or_init(|| {
        include_str!("en.tsv")
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .filter_map(|l| l.split_once('\t'))
            .collect()
    })
}

/// `fr` in the interface's language.
pub fn t(fr: &'static str) -> &'static str {
    if !youlauncher_core::i18n::english() {
        return fr;
    }
    english_texts().get(fr).copied().unwrap_or(fr)
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_line_has_a_french_and_an_english_text() {
        for (n, line) in include_str!("en.tsv").lines().enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (fr, en) = line.split_once('\t').unwrap_or_else(|| panic!("en.tsv line {}: no tab", n + 1));
            assert!(!fr.is_empty() && !en.is_empty(), "en.tsv line {}", n + 1);
        }
    }
}
