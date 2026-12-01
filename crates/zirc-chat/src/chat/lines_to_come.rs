//! What a conversation just opened shows while its lines load (the user's choice, 1 Dec
//! 2026: navigate at once, a placeholder for what's loading, as Android's): faint bars where
//! its lines will be, once the core has been slow to answer. Every app draws it as this says.

use serde::Serialize;
use ts_rs::TS;

/// The placeholder's shape and when it shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct LinesToCome {
    /// Each bar's width, in percent of the row beside its face, top to bottom.
    pub widths: Vec<u8>,
    /// How long a page just opened stays empty before its bars show: the core answers in a
    /// tenth of a second as a rule, and bars for that long read as a flicker (the design
    /// review, 1 Dec 2026).
    pub after_ms: u32,
}

/// The placeholder every app draws while a conversation's lines load.
#[must_use]
pub fn lines_to_come() -> LinesToCome {
    LinesToCome {
        widths: vec![55, 80, 40, 70, 50],
        after_ms: 200,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_placeholder_waits_then_draws_a_few_lines_of_its_row() {
        let shape = lines_to_come();
        assert!(!shape.widths.is_empty());
        assert!(shape.widths.iter().all(|width| (1..=100).contains(width)));
        assert!(shape.after_ms > 0);
    }
}
