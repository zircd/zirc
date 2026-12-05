//! An overlap: two or more agent sessions changing the same files, as a session's page lists
//! the sessions it meets ([`super::session_page`]). No app pins a notice of one anywhere, on the
//! Office or atop the agents' room (the user's word, 3 Dec 2026: "I don't think we should show
//! any at all", then "Remove there too"); the sessions agree between themselves (`zirc
//! settle`), and the lines their meetings post in the agents' room are what people read.

use std::collections::BTreeMap;

use zirc_proto::woke::{Settled, agreed_words};

use super::both::BothChanging;
use super::woke::settled_of;
use super::{Chat, agent_channel};

/// An overlap among agent sessions: who's in it and how they stand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Overlap {
    /// The sessions, by name, each with whose it is.
    pub sides: Vec<OverlapSide>,
    /// What they agreed, or how it stands while they haven't: `Agreed: search-index
    /// lands first; checkout-form rebases onto it.`, `Same lines, and nothing agreed yet.`
    pub said: String,
}

/// One session of an overlap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OverlapSide {
    /// Its name: `checkout-form`.
    pub name: String,
    /// Whose it is: `Yours`, `Raj's`.
    pub whose: String,
    /// Its conversation, `raj-laptop/cc-5earch`.
    pub conversation: String,
}

/// How an overlap nobody has settled stands: on the same lines, or apart
/// ([`zirc_proto::woke::NO_CONFLICT`]).
#[must_use]
pub fn unsettled_words(same_lines: bool) -> &'static str {
    if same_lines {
        "Same lines, and nothing agreed yet."
    } else {
        zirc_proto::woke::NO_CONFLICT
    }
}

impl Chat {
    /// The sessions changing an overlap's files, `who`, by name and whose.
    fn overlap_sides(&self, who: &[super::both::BothChanger]) -> Vec<OverlapSide> {
        who.iter()
            .filter_map(|c| {
                let session = c.session.as_deref()?;
                let whose = self.whose(&c.nick).map_or_else(String::new, |(owner, _)| {
                    if owner.eq_ignore_ascii_case(self.me()) || self.ours(&c.nick) {
                        zirc_proto::sessions::YOURS.to_owned()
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
            .collect()
    }

    /// Every overlap among agent sessions, the person's own first.
    pub(super) fn overlaps(&self) -> Vec<Overlap> {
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
        let mut overlaps: Vec<(bool, Overlap)> = by_who
            .into_values()
            .filter_map(|items| {
                let first = items.first()?;
                let mine = items.iter().any(|item| item.mine);
                let same_lines = items.iter().any(|item| item.same_lines);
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
                let sides = self.overlap_sides(&first.who);
                Some((mine, Overlap { sides, said }))
            })
            .collect();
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
