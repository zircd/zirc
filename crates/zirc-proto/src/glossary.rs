//! The few words of zirc a newcomer meets, each with the one line that says what it is, kept
//! here once for every app (the user's choice, 5 Dec 2026, newcomer simplification 3: "fewer
//! words to learn, each explained once"). An app shows them where a word is first met, as a
//! desk's page does under its wake count's "what's a wake?".

use crate::NAME;

/// A word and the line that explains it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    /// The word, capitalised as a heading says it: `Wake`.
    pub word: &'static str,
    /// What it is, in one line: `Zirc nudges a session to look, …`.
    pub line: String,
}

/// Your team's space.
pub const OFFICE: &str = "Office";
/// A standing job.
pub const DESK: &str = "Desk";
/// One run of an agent.
pub const SESSION: &str = "Session";
/// A shared chat.
pub const ROOM: &str = "Room";
/// What brings a session back to look.
pub const WAKE: &str = "Wake";
/// What CI does with a branch.
pub const LANDING: &str = "Landing";

/// The words, in the order people meet them.
pub const WORDS: [&str; 6] = [OFFICE, DESK, SESSION, ROOM, WAKE, LANDING];

/// `word`'s line, for one of [`WORDS`].
#[must_use]
pub fn line(word: &str) -> Option<String> {
    Some(match word {
        OFFICE => "your team's space".to_owned(),
        DESK => "a standing job, like Fixer".to_owned(),
        SESSION => "a Claude Code or Codex run".to_owned(),
        ROOM => "a shared chat, like #ops".to_owned(),
        WAKE => {
            format!("{NAME} nudges a session to look, for a message, a mention or a failed build")
        }
        LANDING => "CI tests a branch, then merges it".to_owned(),
        _ => return None,
    })
}

/// Every word with its line, in [`WORDS`]' order.
#[must_use]
pub fn terms() -> Vec<Term> {
    WORDS
        .iter()
        .map(|word| Term {
            word,
            line: line(word).unwrap_or_default(),
        })
        .collect()
}

/// What heads the words where they're shown together: `Zirc in six words`.
#[must_use]
pub fn title() -> String {
    format!("{NAME} in six words")
}

/// The words' lines as TypeScript, for zirc.dev's pages, which say them in their own sentences:
/// `GLOSSARY_LINES.Desk` is `a standing job, like Fixer`.
#[must_use]
pub fn typescript() -> Vec<String> {
    let lines = WORDS
        .iter()
        .map(|word| format!("{word:?}: {:?}", line(word).unwrap_or_default()))
        .collect::<Vec<_>>()
        .join(", ");
    vec![format!("const GLOSSARY_LINES = {{ {lines} }} as const;")]
}

/// The link after a desk's wake count that shows the words, [`WAKE`] marked.
pub const WHATS_A_WAKE: &str = "what's a wake?";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_has_one_line_and_the_title_counts_them() {
        let terms = terms();
        assert_eq!(terms.len(), 6);
        assert!(terms.iter().all(|term| !term.line.is_empty()));
        assert_eq!(title(), "Zirc in six words");
        assert_eq!(
            line(WAKE).unwrap(),
            "Zirc nudges a session to look, for a message, a mention or a failed build"
        );
        assert_eq!(line("Overlap"), None);
    }
}
