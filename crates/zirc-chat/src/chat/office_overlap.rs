//! An overlap on the Office: two or more agent sessions changing the same files, as a card
//! to watch atop the office (the user's choices, 28 Nov 2026, the Office as a work board):
//! who, where, what they agreed once one of them said so (`zirc settle`), Message both and
//! Open. Nothing on it answers anything: the sessions agree between themselves, and the
//! person only watches and steps in.

use std::collections::BTreeMap;

use serde::Serialize;
use ts_rs::TS;
use zirc_proto::woke::{Settled, Tone, What, agreed_words};

use super::both::BothChanging;
use super::event_card::{
    CardLine, CardLook, CardOutcome, CardPart, CardState, CardStyle, EventAction, EventCard,
    EventDoes,
};
use super::woke::{settled_of, woke_of};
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
    /// What they agreed, or how it stands while they haven't: `Agreed: search-index
    /// lands first; checkout-form rebases onto it.`, `Same lines, and nothing agreed yet.`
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
    /// Whether its sessions said what they agreed ([`OfficeOverlap::said`]): then it needs
    /// nobody, and the health chip doesn't count it ([`Chat::office_health`]).
    pub settled: bool,
    /// How sorting it out stands, while its lines meet or once settled: `None` for one
    /// whose lines are apart, which needs no sorting.
    pub state: Option<OverlapState>,
    /// What it says of [`OfficeOverlap::state`], first on its line: [`OverlapState::words`],
    /// or who asked whom, `tls-rotation asked search-index`; empty for none.
    pub state_words: String,
    /// The mark before them, in their tone: `✓` sorted, `●` not sorted; none otherwise.
    pub state_mark: Option<String>,
    /// The overlap as the one card every app draws ([`EventCard`]): a callout toned by its
    /// state, its title, its sides on one line, then its state first with what was said, and
    /// Message both and Open. Its other fields go once every app draws this.
    pub card: EventCard,
    /// The theme role the mark and words are drawn in ([`zirc_proto::woke::Tone::role`]):
    /// `ok` sorted, `warning` not sorted, else `muted`, never the asking colour, which is a
    /// question waiting for the person. Empty for none.
    pub state_tone: String,
    /// The theme role the card's callout, its tinted fill and edge, is drawn in
    /// ([`OverlapState::callout_tone`]): `warning` while not sorted, else `muted` (the user's
    /// choice, 3 Dec 2026, through design review: "Callout, toned by state"). The card's
    /// look says it too ([`OfficeOverlap::card`]); this goes once every app draws the card.
    pub callout_tone: String,
}

/// How an overlap's sessions stand in sorting it out, from what they said: whether a person
/// need look (the user's choice, 3 Dec 2026, from the coordination review: half of a week's
/// 389 wakes for lines that met showed no settle or ask within 30 minutes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum OverlapState {
    /// Their lines met less than [`NOT_SORTED_AFTER`] ago, and nothing's said yet.
    Met,
    /// Their lines met [`NOT_SORTED_AFTER`] or more ago, and neither asked the other nor
    /// settled it.
    NotSorted,
    /// One asked the other about it (`zirc ask`), and they haven't settled it.
    Asked,
    /// They said who lands first, or what else they agreed (`zirc settle`).
    Sorted,
}

impl OverlapState {
    /// What its card says of it: `Just met`, `Not sorted yet`, `Asked each other` (when the
    /// wake doesn't say who asked whom), `Sorted`.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Met => "Just met",
            Self::NotSorted => "Not sorted yet",
            Self::Asked => "Asked each other",
            Self::Sorted => "Sorted",
        }
    }

    /// The tone of the callout a card of it is drawn as: an overlap is a warning only while
    /// nobody's sorting it out; just met, asked or sorted, it's calm.
    #[must_use]
    pub const fn callout_tone(state: Option<Self>) -> Tone {
        match state {
            Some(Self::NotSorted) => Tone::Person,
            _ => Tone::Quiet,
        }
    }

    /// Its mark and the tone it and its words are drawn in (design review, 3 Dec 2026: a
    /// card's state is the first word of its line, coloured by tone, and the core says both).
    #[must_use]
    pub const fn mark_and_tone(self) -> (Option<&'static str>, Tone) {
        match self {
            Self::Sorted => (Some(zirc_proto::incident::FIXED_MARK), Tone::Passed),
            Self::NotSorted => (Some(super::branch::LANDING_MARK), Tone::Person),
            Self::Met | Self::Asked => (None, Tone::Quiet),
        }
    }
}

/// How long after two sessions' lines meet, unasked and unsettled, the overlap is not sorted.
pub const NOT_SORTED_AFTER: chrono::Duration = chrono::Duration::minutes(15);

/// One session of an overlap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct OverlapSide {
    /// What comes before it where the sides are one line, in the body's words: nothing before
    /// the first, ` and ` before the last, `, ` between ([`zirc_proto::joiner`]), so no app
    /// joins them itself.
    pub before: String,
    /// Its name, in mono: `checkout-form`.
    pub name: String,
    /// Whose it is, muted after it: `Yours`, `Raj's`.
    pub whose: String,
    /// Its conversation, `raj-laptop/cc-5earch`.
    pub conversation: String,
}

/// `sides` with the words before each where they're one line ([`OverlapSide::before`]).
fn joined(sides: Vec<OverlapSide>) -> Vec<OverlapSide> {
    let of = sides.len();
    sides
        .into_iter()
        .enumerate()
        .map(|(at, side)| OverlapSide {
            before: zirc_proto::joiner(at, of).to_owned(),
            ..side
        })
        .collect()
}

/// `overlap` as the one card every app draws ([`OfficeOverlap::card`]).
fn overlap_card(overlap: &OfficeOverlap) -> EventCard {
    let sides = overlap
        .sides
        .iter()
        .flat_map(|side| {
            [
                (!side.before.is_empty()).then(|| CardPart::new(&side.before, CardStyle::Body)),
                Some(CardPart::new(&side.name, CardStyle::Mono)),
                (!side.whose.is_empty())
                    .then(|| CardPart::new(format!(" {}", side.whose), CardStyle::Muted)),
            ]
        })
        .flatten()
        .collect();
    let state = (!overlap.state_words.is_empty()).then(|| CardState {
        mark: overlap.state_mark.clone(),
        words: overlap.state_words.clone(),
        tone: overlap.state_tone.clone(),
    });
    EventCard {
        key: format!("overlap:{}", overlap.opens),
        look: CardLook::callout(OverlapState::callout_tone(overlap.state)),
        state: None,
        state_apart: false,
        lead: Some(overlap.title.clone()),
        lines: vec![CardLine {
            glyph: None,
            parts: sides,
        }],
        outcome: Some(CardOutcome {
            speaker: None,
            state,
            text: overlap.said.clone(),
        }),
        actions: vec![
            EventAction {
                label: overlap.message_both.clone(),
                primary: true,
                does: EventDoes::Draft {
                    room: overlap.message_in.clone(),
                    text: overlap.draft.clone(),
                },
            },
            EventAction {
                label: overlap.open.clone(),
                primary: false,
                does: EventDoes::Open {
                    conversation: overlap.opens.clone(),
                },
            },
        ],
        body: Vec::new(),
        more: None,
        progress: None,
        footer: Vec::new(),
        fold: None,
        opens: None,
        label: overlap.label.clone(),
    }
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

/// How an overlap stands at `now` ([`OverlapState`]): settled or not, its lines the same or
/// apart, when zircd first woke one of its sessions for the other's lines, if it did, and
/// whether one asked the other since. Lines apart, unsettled, need no sorting: `None`, as for
/// lines that met where no wake says when.
#[must_use]
pub fn state_of(
    settled: bool,
    same_lines: bool,
    met: Option<chrono::DateTime<chrono::Utc>>,
    asked: bool,
    now: chrono::DateTime<chrono::Utc>,
) -> Option<OverlapState> {
    if settled {
        Some(OverlapState::Sorted)
    } else if !same_lines {
        None
    } else if asked {
        Some(OverlapState::Asked)
    } else if now - met? >= NOT_SORTED_AFTER {
        Some(OverlapState::NotSorted)
    } else {
        Some(OverlapState::Met)
    }
}

/// A wake of one of an overlap's sessions by another: when, what woke it, the woken session
/// and the other.
type Wake = (chrono::DateTime<chrono::Utc>, What, String, String);

impl Chat {
    /// The overlaps among agent sessions for the Office: those with one of the person's own
    /// sessions first, at most [`OVERLAPS_SHOWN`].
    pub(super) fn office_overlaps(&self) -> Vec<OfficeOverlap> {
        let mut overlaps = self.overlaps();
        overlaps.truncate(OVERLAPS_SHOWN);
        overlaps
    }

    /// The sessions changing an overlap's files, `who`, as its card names them, with the words
    /// between them.
    fn overlap_sides(&self, who: &[super::both::BothChanger]) -> Vec<OverlapSide> {
        let sides: Vec<OverlapSide> = who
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
                    before: String::new(),
                    name: self.session_label(session),
                    whose,
                    conversation: agent_channel(&c.nick, session),
                })
            })
            .collect();
        joined(sides)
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
                let sides = self.overlap_sides(&first.who);
                let settled = self.settled_between(&first.who);
                let agreed = settled.is_some();
                let (state, asked) = self.overlap_state(&first.who, same_lines, agreed);
                let said = settled.map_or_else(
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
                let listed: String = sides
                    .iter()
                    .flat_map(|side| [side.before.as_str(), side.name.as_str()])
                    .collect();
                let (state_words, state_mark, state_tone) = self.state_said(state, asked);
                let callout_tone = OverlapState::callout_tone(state).role().to_owned();
                let label = format!("{OVERLAP}, {title}, {listed}. {said}");
                let label = if state_words.is_empty() {
                    label
                } else {
                    format!("{label} {state_words}.")
                };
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
                        settled: agreed,
                        state,
                        state_words,
                        state_mark,
                        state_tone,
                        callout_tone,
                        card: EventCard::default(),
                    },
                ))
            })
            .collect();
        // The person's own first; otherwise as found, by who's in them.
        overlaps.sort_by_key(|(mine, _)| !mine);
        overlaps
            .into_iter()
            .map(|(_, overlap)| OfficeOverlap {
                card: overlap_card(&overlap),
                ..overlap
            })
            .collect()
    }

    /// What a card says of `state`: its words, who asked whom (`asked`) for
    /// [`OverlapState::Asked`] when known, its mark and its tone's role.
    fn state_said(
        &self,
        state: Option<OverlapState>,
        asked: Option<(String, String)>,
    ) -> (String, Option<String>, String) {
        let Some(state) = state else {
            return (String::new(), None, String::new());
        };
        let words = match (state, asked) {
            (OverlapState::Asked, Some((by, to))) => format!(
                "{} asked {}",
                self.session_label(&by),
                self.session_label(&to)
            ),
            _ => state.words().to_owned(),
        };
        let (mark, tone) = state.mark_and_tone();
        (words, mark.map(str::to_owned), tone.role().to_owned())
    }

    /// How `who`'s overlap stands ([`OverlapState`]): sorted once settled; else, while
    /// their lines meet, asked once one asked another, else met or not sorted by how long
    /// since zircd first woke one of them for another's lines. Lines apart need nothing.
    fn overlap_state(
        &self,
        who: &[super::both::BothChanger],
        same_lines: bool,
        settled: bool,
    ) -> (Option<OverlapState>, Option<(String, String)>) {
        if settled {
            return (
                state_of(true, same_lines, None, false, (self.clock)()),
                None,
            );
        }
        let sides: Vec<(&str, &str)> = who
            .iter()
            .filter_map(|c| Some((c.nick.as_str(), c.session.as_deref()?)))
            .collect();
        let side = |nick: &str, session: &str| {
            sides
                .iter()
                .any(|(n, s)| n.eq_ignore_ascii_case(nick) && *s == session)
        };
        let wakes: Vec<Wake> = self
            .conversations
            .iter()
            .flat_map(|c| &c.entries)
            .filter_map(|entry| {
                let super::EntryKind::Zirc(message) = &entry.kind else {
                    return None;
                };
                let woke = woke_of(entry)?;
                let (from, session) = (woke.from.as_deref()?, woke.session.as_deref()?);
                (side(&entry.from, &message.session) && side(from, session)).then(|| {
                    (
                        entry.time,
                        woke.what,
                        message.session.clone(),
                        session.to_owned(),
                    )
                })
            })
            .collect();
        // What their machines said of it, live: when their lines first met, and who asked whom.
        let said = sides.iter().enumerate().find_map(|(at, a)| {
            sides[at + 1..]
                .iter()
                .find_map(|b| self.presence.met_between(*a, *b))
        });
        let said_at = said
            .and_then(|met| i64::try_from(met.at).ok())
            .and_then(|at| chrono::DateTime::from_timestamp(at, 0));
        let met = wakes
            .iter()
            .filter(|(_, what, ..)| matches!(what, What::Overlap | What::Conflict))
            .map(|(time, ..)| *time)
            .chain(said_at)
            .min();
        // Who asked whom first since: their machine says, else asked wakes the one asked,
        // answered the asker.
        let asked = said.and_then(|met| met.asked.clone()).or_else(|| {
            wakes
                .iter()
                .filter(|(time, ..)| met.is_none_or(|met| *time >= met))
                .filter_map(|(time, what, woken, other)| match what {
                    What::Asked => Some((*time, (other.clone(), woken.clone()))),
                    What::Answered => Some((*time, (woken.clone(), other.clone()))),
                    _ => None,
                })
                .min_by_key(|(time, _)| *time)
                .map(|(_, pair)| pair)
        });
        // zircd wakes them for each other's work only where their lines meet: a wake says so
        // where this machine couldn't compare them, as for two other machines' sessions.
        let same_lines = same_lines || met.is_some();
        let state = state_of(settled, same_lines, met, asked.is_some(), (self.clock)());
        (state, asked)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_overlap_is_sorted_once_settled_asked_once_asked_and_not_sorted_after_a_while() {
        let met = chrono::DateTime::parse_from_rfc3339("2026-12-03T10:00:00Z")
            .unwrap()
            .to_utc();
        let at = |minutes: i64| met + chrono::Duration::minutes(minutes);
        // Lines apart need nothing; settled is sorted, whatever else.
        assert_eq!(state_of(false, false, Some(met), false, at(60)), None);
        assert_eq!(
            state_of(true, true, Some(met), false, at(60)),
            Some(OverlapState::Sorted)
        );
        // Lines that met: just met, then not sorted once 15 minutes pass unasked.
        assert_eq!(
            state_of(false, true, Some(met), false, at(14)),
            Some(OverlapState::Met)
        );
        assert_eq!(
            state_of(false, true, Some(met), false, at(15)),
            Some(OverlapState::NotSorted)
        );
        assert_eq!(
            state_of(false, true, Some(met), true, at(60)),
            Some(OverlapState::Asked)
        );
        // No wake says when: nothing to say.
        assert_eq!(state_of(false, true, None, false, at(60)), None);
        let words: Vec<&str> = [
            OverlapState::Met,
            OverlapState::NotSorted,
            OverlapState::Asked,
            OverlapState::Sorted,
        ]
        .map(OverlapState::words)
        .to_vec();
        assert_eq!(
            words,
            ["Just met", "Not sorted yet", "Asked each other", "Sorted"]
        );
        let tones = [
            OverlapState::Sorted,
            OverlapState::NotSorted,
            OverlapState::Asked,
        ]
        .map(|state| {
            let (mark, tone) = state.mark_and_tone();
            (mark, tone.role())
        });
        assert_eq!(
            tones,
            [(Some("✓"), "ok"), (Some("●"), "warning"), (None, "muted")]
        );
        let callouts = [
            None,
            Some(OverlapState::Met),
            Some(OverlapState::NotSorted),
            Some(OverlapState::Sorted),
        ]
        .map(|state| OverlapState::callout_tone(state).role());
        assert_eq!(callouts, ["muted", "muted", "warning", "muted"]);
    }
}
