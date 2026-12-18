//! The launcher in the phone's language (Android's settings), as the game follows it
//! (`game.rs follow_system_language`). Every French text of the launcher, with its English,
//! Spanish, German, Italian and Portuguese, in `i18n.tsv` (`français<TAB>English<TAB>español<TAB>
//! Deutsch<TAB>italiano<TAB>português`, one per line). A console in another language gets the
//! English; a text missing from the table stays French. The table is the Switch's, with the phone's own texts added.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;

/// The table's column for the phone's language: 0 for French (the texts as written), 1 to 5
/// for the others.
fn column() -> usize {
    static COLUMN: OnceLock<usize> = OnceLock::new();
    if let Some(&column) = COLUMN.get() {
        return column;
    }
    // Not kept before the app is known: a text asked that early would fix French for good.
    let Some(language) = crate::system::language() else { return 0 };
    *COLUMN.get_or_init(|| match language.split('_').next() {
        Some("fr") => 0,
        Some("es") => 2,
        Some("de") => 3,
        Some("it") => 4,
        Some("pt") => 5,
        _ => 1,
    })
}

fn table() -> &'static HashMap<&'static str, [&'static str; 5]> {
    static TABLE: OnceLock<HashMap<&'static str, [&'static str; 5]>> = OnceLock::new();
    TABLE.get_or_init(|| {
        include_str!("i18n.tsv")
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .filter_map(|l| {
                let mut cells = l.split('\t');
                let fr = cells.next()?;
                let mut others = [""; 5];
                for other in &mut others {
                    *other = cells.next()?;
                }
                Some((fr, others))
            })
            .collect()
    })
}

/// `fr` in the console's language.
pub fn tr(fr: &'static str) -> &'static str {
    match column() {
        0 => fr,
        n => table().get(fr).map_or(fr, |texts| texts[n - 1]),
    }
}

/// `fr` in the console's language, its `{}` filled in order with `args`.
pub fn trf(fr: &'static str, args: &[&dyn Display]) -> String {
    let mut out = String::new();
    let mut args = args.iter();
    let mut rest = tr(fr);
    while let Some(at) = rest.find("{}") {
        out.push_str(&rest[..at]);
        if let Some(arg) = args.next() {
            out.push_str(&arg.to_string());
        }
        rest = &rest[at + 2..];
    }
    out.push_str(rest);
    out
}

/// How long ago, as the PC launcher's `theme::ago` (in French there).
pub fn ago(unix: i64) -> String {
    if unix <= 0 {
        return tr("jamais").to_owned();
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let secs = (now - unix).max(0);
    match secs {
        0..=59 => tr("à l'instant").to_owned(),
        60..=3599 => trf("il y a {} min", &[&(secs / 60)]),
        3600..=86_399 => trf("il y a {} h", &[&(secs / 3600)]),
        86_400..=2_591_999 => trf("il y a {} j", &[&(secs / 86_400)]),
        _ => crate::theme::date(unix),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_line_has_six_texts_and_the_same_blanks() {
        for (n, line) in include_str!("i18n.tsv").lines().enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let cells: Vec<&str> = line.split('\t').collect();
            assert_eq!(cells.len(), 6, "i18n.tsv line {}", n + 1);
            let blanks = cells[0].matches("{}").count();
            for cell in &cells {
                assert!(!cell.is_empty(), "i18n.tsv line {}", n + 1);
                assert_eq!(cell.matches("{}").count(), blanks, "i18n.tsv line {}: {cell}", n + 1);
            }
        }
    }
}
