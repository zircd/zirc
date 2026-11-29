//! What reaches a person's phone while its app is closed, and why: zirc-rules' rules
//! ([`why`]), which the tenant's pusher (zirc-sidecar) asks of each line its server keeps,
//! here by an entry's kind, so Activity and notifications go by the same.

pub use zirc_rules::push::{Heard, why};

use super::EntryKind;

/// What a pushed reaction's notification says: `reacted 👍: the login fix is in`, the start
/// of what was reacted to after the emoji, as Activity says it (`reacted 👍`).
#[must_use]
pub fn reacted(emoji: &str, quote: &str) -> String {
    let what = format!("{} {emoji}", super::activity::REACTED);
    if quote.is_empty() {
        what
    } else {
        format!("{what}: {quote}")
    }
}

/// The zirc message an entry of `kind` is, if it's one.
fn zirc(kind: &EntryKind) -> Option<&zirc_proto::Message> {
    match kind {
        EntryKind::Zirc(message) => Some(message),
        _ => None,
    }
}

/// Whether a line of `kind`, saying `words`, names `me` as said to them
/// ([`zirc_rules::push::names_me`]).
pub(super) fn names_me(kind: &EntryKind, words: &str, me: &str) -> bool {
    zirc_rules::push::names_me(zirc(kind), words, me)
}

/// Whether `kind` is an agent's question to `me` still waiting on an answer
/// ([`zirc_rules::push::asks`]).
pub(super) fn asks(kind: &EntryKind, me: &str) -> bool {
    zirc_rules::push::asks(zirc(kind), me)
}
