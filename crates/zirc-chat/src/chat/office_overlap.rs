//! An overlap on the Office: two or more agent sessions changing the same files, as a card
//! to watch atop the office (the user's choices, 28 Nov 2026, the Office as a work board):
//! who, where, what they agreed once one of them said so (`zirc settle`), Message both and
//! Open. Nothing on it answers anything: the sessions agree between themselves, and the
//! person only watches and steps in.

use std::collections::BTreeMap;

use serde::Serialize;
use ts_rs::TS;
use zirc_proto::woke::{Agreed, Settled};

use super::both::BothChanging;
use super::woke::settled_of;
use super::{Chat, agent_channel};

/// What an overlap's card is tagged, in small capitals.
pub const OVERLAP: &str = "Overlap";

/// The button that writes to every session of an overlap at once, in the agents' room.
pub const MESSAGE_BOTH: &str = "Message both";

/// The button that opens the person's own session of an overlap, else its first.
pub const OPEN_OVERLAP: &str = "Open";

/// How many overlaps the Office shows at most, the person's own first, so the hot desks stay
/// on the first screen: the agents' room shows them all.
pub const OVERLAPS_SHOWN: usize = 1;

/// An overlap's card on the Office ([`Chat::office`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct OfficeOverlap {
    /// What it's tagged: [`OVERLAP`].
    pub tag: String,
    /// Its heading: `Two sessions in api/payments.rs`, `Two sessions in 3 files`.
    pub title: String,
    /// The sessions, by name, each with whose it is.
    pub sides: Vec<OverlapSide>,
    /// What they agreed, or how it stands while they haven't: `They agreed: search-index
    /// lands first; checkout-form rebases after.`, `Same lines, and nothing agreed yet.`
    pub said: String,
    /// What [`OfficeOverlap::message_both`] opens: the agents' room.
    pub message_in: String,
    /// The draft it opens with there, naming each session, which wakes it:
    /// `checkout-form, search-index: `.
    pub draft: String,
    /// [`MESSAGE_BOTH`].
    pub message_both: String,
    /// [`OPEN_OVERLAP`].
    pub open: String,
    /// The conversation it opens: the person's own session's, else the first's.
    pub opens: String,
    /// What a screen reader says of the card: its tag, title, sides and what was said.
    pub label: String,
}

/// One session of an overlap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct OverlapSide {
    /// Its name, in mono: `checkout-form`.
    pub name: String,
    /// Whose it is, muted after it: `Yours`, `Raj's`.
    pub whose: String,
    /// Its conversation, `raj-laptop/cc-5earch`.
    pub conversation: String,
}

/// `n` as a word, for a heading: `Two`, `Three`, else the digits.
fn count_word(n: usize) -> String {
    match n {
        2 => "Two".to_owned(),
        3 => "Three".to_owned(),
        4 => "Four".to_owned(),
        n => n.to_string(),
    }
}

/// An overlap's heading: `Two sessions in api/payments.rs`, `Two sessions in 3 files`.
#[must_use]
pub fn overlap_title(sessions: usize, paths: &[String]) -> String {
    let place = match paths {
        [one] => one.clone(),
        many => format!("{} files", many.len()),
    };
    format!("{} sessions in {place}", count_word(sessions))
}

/// What a settled overlap says the sessions agreed, `first` and `second` as people read
/// them: `They agreed: search-index lands first; checkout-form rebases after.`
#[must_use]
pub fn agreed_words(agreed: Agreed, first: &str, second: &str) -> String {
    match agreed {
        Agreed::Order => {
            format!("They agreed: {first} lands first; {second} rebases after.")
        }
        Agreed::Leaves => format!("They agreed: {second} leaves the files to {first}."),
        Agreed::BuildsOn => {
            format!("They agreed: {second} builds on {first}'s branch and lands after it.")
        }
    }
}

/// How an overlap nobody has settled stands: on the same lines, or apart.
#[must_use]
pub fn unsettled_words(same_lines: bool) -> &'static str {
    if same_lines {
        "Same lines, and nothing agreed yet."
    } else {
        "Different lines, no conflict."
    }
}

impl Chat {
    /// The overlaps among agent sessions for the Office: those with one of the person's own
    /// sessions first, at most [`OVERLAPS_SHOWN`].
    pub(super) fn office_overlaps(&self) -> Vec<OfficeOverlap> {
        let mut overlaps = self.overlaps();
        overlaps.truncate(OVERLAPS_SHOWN);
        overlaps
    }

    /// Every overlap among agent sessions, the person's own first.
    pub(super) fn overlaps(&self) -> Vec<OfficeOverlap> {
        // By the sessions changing them, each overlap's files together.
        let mut by_who: BTreeMap<Vec<(String, String)>, Vec<BothChanging>> = BTreeMap::new();
        for item in self.both_changing_everywhere() {
            let Some(who) = item
                .who
                .iter()
                .map(|c| Some((c.nick.to_ascii_lowercase(), c.session.clone()?)))
                .collect::<Option<Vec<_>>>()
            else {
                // A person's own changes aren't a session's to agree.
                continue;
            };
            by_who.entry(who).or_default().push(item);
        }
        let mut overlaps: Vec<(bool, OfficeOverlap)> = by_who
            .into_values()
            .filter_map(|items| {
                let first = items.first()?;
                let mine = items.iter().any(|item| item.mine);
                let same_lines = items.iter().any(|item| item.same_lines);
                let mut paths: Vec<String> = items.iter().map(|item| item.path.clone()).collect();
                paths.dedup();
                let sides: Vec<OverlapSide> = first
                    .who
                    .iter()
                    .filter_map(|c| {
                        let session = c.session.as_deref()?;
                        let whose = self.whose(&c.nick).map_or_else(String::new, |(owner, _)| {
                            if owner.eq_ignore_ascii_case(self.me()) || self.ours(&c.nick) {
                                zirc_proto::hot_desks::YOURS.to_owned()
                            } else {
                                zirc_proto::possessive(&self.owner_name(&owner))
                            }
                        });
                        Some(OverlapSide {
                            name: self.session_label(session),
                            whose,
                            conversation: agent_channel(&c.nick, session),
                        })
                    })
                    .collect();
                let said = self.settled_between(&first.who).map_or_else(
                    || unsettled_words(same_lines).to_owned(),
                    |settled| {
                        agreed_words(
                            settled.agreed,
                            &self.session_label(&settled.first.session),
                            &self.session_label(&settled.second.session),
                        )
                    },
                );
                let opens = sides
                    .iter()
                    .find(|side| side.whose == zirc_proto::hot_desks::YOURS)
                    .or(sides.first())?
                    .conversation
                    .clone();
                let title = overlap_title(sides.len(), &paths);
                let names: Vec<&str> = sides.iter().map(|side| side.name.as_str()).collect();
                let label = format!("{OVERLAP}, {title}, {}. {said}", names.join(" and "));
                Some((
                    mine,
                    OfficeOverlap {
                        tag: OVERLAP.to_owned(),
                        title,
                        said,
                        message_in: zirc_proto::AGENTS_CHANNEL.to_owned(),
                        draft: format!("{}: ", names.join(", ")),
                        message_both: MESSAGE_BOTH.to_owned(),
                        open: OPEN_OVERLAP.to_owned(),
                        opens,
                        label,
                        sides,
                    },
                ))
            })
            .collect();
        // The person's own first; otherwise as found, by who's in them.
        overlaps.sort_by_key(|(mine, _)| !mine);
        overlaps.into_iter().map(|(_, overlap)| overlap).collect()
    }

    /// The latest settled overlap between two of `who`, if any of them said one.
    fn settled_between(&self, who: &[super::both::BothChanger]) -> Option<Settled> {
        let sides: Vec<(&str, &str)> = who
            .iter()
            .filter_map(|c| Some((c.nick.as_str(), c.session.as_deref()?)))
            .collect();
        self.conversations
            .iter()
            .flat_map(|c| &c.entries)
            .filter_map(|entry| Some((entry.time, settled_of(entry)?)))
            .filter(|(_, settled)| {
                sides
                    .iter()
                    .enumerate()
                    .any(|(at, a)| sides[at + 1..].iter().any(|b| settled.between(*a, *b)))
            })
            .max_by_key(|(time, _)| *time)
            .map(|(_, settled)| settled)
    }
}
