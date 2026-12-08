//! The phones' Activity tab as what changed for the person (the user's choice, 28 Nov 2026,
//! review board 5 "Activity: what changed for you"): their sessions' landings, the default
//! branch breaking with one of their sessions named, overlaps their sessions settled, their
//! sessions sitting at or leaving a coworker's desk, and what people said to them (mentions,
//! replies, answers and reactions, [`Chat::activity`]), newest first under each day, read
//! from what the conversations hold. Once the office's server has said the person's Activity
//! ([`Chat::activity_kept`]), it's what's aimed at them alone, as the server keeps it (the
//! user's choice, 30 Nov 2026): questions to them, mentions, replies, reactions and their
//! landings.

use chrono::{DateTime, FixedOffset, Utc};
use serde::Serialize;
use ts_rs::TS;
use zirc_proto::push::ActivityState;
use zirc_proto::{Event, ci};

use super::activity::ActivityKind;
use super::conversation::EntryKind;
use super::view::day_label;
use super::words::ACTIVITY;
use super::{Chat, profile};

/// Under Activity's title.
pub const WHAT_CHANGED: &str = "What changed for you";

/// While nothing has.
pub const NOTHING_CHANGED: &str = "Nothing has changed for you yet.";

/// How many of the person's landings in a day fold into one row: `3 of your sessions landed`.
pub const LANDINGS_FOLDED: usize = 3;

/// What a row of Activity is about, which its tile's glyph and tone say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum ChangeKind {
    /// One of the person's sessions landed, or several in a day.
    Landed,
    /// The default branch broke with one of the person's sessions named.
    MasterBroke,
    /// One of the person's sessions settled an overlap with another.
    Overlap,
    /// One of the person's sessions sat at or left a coworker's desk.
    Desk,
    /// Someone answered a question of the person's.
    Answered,
    /// Someone named the person.
    Mention,
    /// Someone replied to the person.
    Reply,
    /// Someone reacted to what the person said.
    Reaction,
    /// A coworker or session asked the person something.
    Asked,
    /// A landing of the person's failed, or CI named them on one that didn't land.
    LandingFailed,
    /// CI named the person on a landing still under way.
    LandingUnderWay,
    /// Someone wrote to the person directly while they were away.
    Direct,
}

impl ChangeKind {
    /// Its tile's glyph.
    #[must_use]
    pub const fn glyph(self) -> &'static str {
        match self {
            Self::Landed => "✓",
            Self::MasterBroke => "!",
            Self::Overlap => "⇄",
            Self::Desk => "↪",
            Self::Answered | Self::Asked => "?",
            Self::Mention => "@",
            Self::Reply => "↩",
            Self::Reaction => "♥",
            Self::LandingFailed => "✗",
            Self::LandingUnderWay => "…",
            Self::Direct => "✉",
        }
    }

    /// Its tile's tone, by zirc-theme's name for it.
    #[must_use]
    pub const fn tone(self) -> &'static str {
        match self {
            Self::Landed => "ok",
            Self::MasterBroke | Self::LandingFailed => "error",
            Self::Overlap | Self::Answered | Self::Asked => "warning",
            Self::Desk => "agent",
            Self::Mention | Self::Reply | Self::Reaction | Self::LandingUnderWay | Self::Direct => {
                "signal"
            }
        }
    }
}

/// One row of Activity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ChangeRow {
    /// What it's about.
    pub kind: ChangeKind,
    /// Its tile's glyph ([`ChangeKind::glyph`]).
    pub glyph: String,
    /// Its tile's tone ([`ChangeKind::tone`]).
    pub tone: String,
    /// Its first words, in bold: `checkout-form`, `Master broke`, `Jari Korhonen`.
    pub lead: String,
    /// The rest of its line: ` landed`, ` on build 431, naming checkout-form`.
    pub rest: String,
    /// Under it, muted: `build 433`, what was said.
    pub under: Option<String>,
    /// When, on the view's clock: `09:41`.
    pub clock: String,
    /// The conversation a tap opens.
    pub conversation: String,
    /// The line to open it at, when there's one.
    pub key: Option<String>,
    /// Whether it's after what the person has read there.
    pub unread: bool,
    /// When, in milliseconds since 1970.
    pub time_ms: i64,
}

/// A day of Activity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ActivityDay {
    /// `Today`, `Yesterday`, `Thursday 26 November 2026`.
    pub heading: String,
    /// Its rows, newest first.
    pub rows: Vec<ChangeRow>,
}

/// The Activity tab ([`Chat::activity_page`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ActivityPage {
    /// [`ACTIVITY`].
    pub title: String,
    /// [`WHAT_CHANGED`].
    pub under: String,
    /// What waits for the person's answer, over the days, as every app's Activity leads with
    /// it ([`super::ActivityCard::waiting`]).
    pub waiting: Option<super::WaitingCard>,
    /// Over the days while something waits: [`super::ActivityCard::rest_heading`].
    pub rest_heading: Option<String>,
    /// Its days, newest first.
    pub days: Vec<ActivityDay>,
    /// [`NOTHING_CHANGED`] while there are none, and nothing waits.
    pub empty: Option<String>,
}

/// A row before its time is put on the view's clock.
struct Change {
    kind: ChangeKind,
    lead: String,
    rest: String,
    under: Option<String>,
    conversation: String,
    key: Option<String>,
    unread: bool,
    at: DateTime<Utc>,
}

impl Chat {
    /// Activity as what changed for the person, times on a clock `offset` from UTC: see
    /// [`ActivityPage`].
    #[must_use]
    pub fn activity_page(&self, offset: FixedOffset) -> ActivityPage {
        let card = self.activity_card(offset);
        let mut changes = if self.activity_kept() {
            Vec::new()
        } else {
            self.our_changes()
        };
        changes.extend(card.rest.into_iter().map(|row| {
            let kind = match row.kind {
                ActivityKind::Mention => ChangeKind::Mention,
                ActivityKind::Reply if zirc_rules::aimed::asks_in_words(&row.text) => {
                    ChangeKind::Answered
                }
                ActivityKind::Reply => ChangeKind::Reply,
                ActivityKind::Reaction => ChangeKind::Reaction,
                ActivityKind::Question => ChangeKind::Asked,
                ActivityKind::Direct => ChangeKind::Direct,
                ActivityKind::Landing => match row.state {
                    Some(ActivityState::Landed) => ChangeKind::Landed,
                    Some(ActivityState::Running) | None => ChangeKind::LandingUnderWay,
                    Some(_) => ChangeKind::LandingFailed,
                },
            };
            Change {
                kind,
                lead: row.speaker.name.clone(),
                rest: format!(" {}", row.headline),
                under: Some(row.excerpt).filter(|text| !text.is_empty()),
                conversation: row.conversation,
                key: Some(row.key),
                unread: row.unread,
                at: DateTime::from_timestamp_millis(row.time_ms).unwrap_or_default(),
            }
        }));
        changes.sort_by_key(|change| std::cmp::Reverse(change.at));
        let today = (self.clock)().with_timezone(&offset).date_naive();
        let mut days: Vec<(chrono::NaiveDate, Vec<Change>)> = Vec::new();
        for change in changes {
            let date = change.at.with_timezone(&offset).date_naive();
            match days.last_mut() {
                Some((day, list)) if *day == date => list.push(change),
                _ => days.push((date, vec![change])),
            }
        }
        let days: Vec<ActivityDay> = days
            .into_iter()
            .map(|(date, list)| ActivityDay {
                heading: day_label(date, today),
                rows: fold_landings(list)
                    .into_iter()
                    .map(|change| ChangeRow {
                        glyph: change.kind.glyph().to_owned(),
                        tone: change.kind.tone().to_owned(),
                        clock: profile::clock(change.at.with_timezone(&offset).naive_local()),
                        time_ms: change.at.timestamp_millis(),
                        kind: change.kind,
                        lead: change.lead,
                        rest: change.rest,
                        under: change.under,
                        conversation: change.conversation,
                        key: change.key,
                        unread: change.unread,
                    })
                    .collect(),
            })
            .collect();
        ActivityPage {
            title: ACTIVITY.to_owned(),
            under: WHAT_CHANGED.to_owned(),
            empty: (days.is_empty() && card.waiting.is_none()).then(|| NOTHING_CHANGED.to_owned()),
            // Over our own changes too, which come with the rest ([`Chat::our_changes`]).
            rest_heading: super::activity::rest_heading(card.waiting.is_some(), !days.is_empty()),
            waiting: card.waiting,
            days,
        }
    }

    /// What the person's own sessions did that changed things for them, from every
    /// conversation: their landings, the default branch breaking with one named, overlaps
    /// they settled and desks they sat at or left.
    fn our_changes(&self) -> Vec<Change> {
        let mut changes = Vec::new();
        let mut landings = std::collections::HashSet::new();
        for conversation in &self.conversations {
            for entry in &conversation.entries {
                let EntryKind::Zirc(message) = &entry.kind else {
                    continue;
                };
                let change = |kind, lead: String, rest: String, under: Option<String>| Change {
                    kind,
                    lead,
                    rest,
                    under,
                    conversation: conversation.name.clone(),
                    key: entry.id.clone(),
                    unread: conversation.read.is_some_and(|read| entry.time > read),
                    at: entry.time,
                };
                if let Event::Custom { kind, data, .. } = &message.event {
                    let data = ci::Data::of(data);
                    // An older CI's event names no machine: then the session is ours if one
                    // of our machines runs it.
                    let ours = match (data.machine.as_deref(), data.session.as_deref()) {
                        (Some(machine), _) => self.is_ours_machine(machine),
                        (None, Some(session)) => self.runs_ours(session),
                        (None, None) => false,
                    };
                    let session = data.session.as_deref().map(|id| self.session_label(id));
                    let build = data.build.as_deref().map(|build| format!("build {build}"));
                    let state = data.state.as_deref();
                    if kind == ci::LANDING_KIND && ours && state == Some("passed") {
                        let id = data.landing.clone().or(data.build.clone());
                        if id.is_none_or(|id| landings.insert(id)) {
                            changes.push(change(
                                ChangeKind::Landed,
                                session.unwrap_or_default(),
                                " landed".to_owned(),
                                build,
                            ));
                        }
                    } else if kind == ci::CHECK_KIND && ours && state == Some("failed") {
                        let on = build.map(|b| format!(" on {b}")).unwrap_or_default();
                        let naming = session.map(|s| format!(", naming {s}")).unwrap_or_default();
                        changes.push(change(
                            ChangeKind::MasterBroke,
                            "Master broke".to_owned(),
                            format!("{on}{naming}"),
                            data.subject.clone(),
                        ));
                    }
                }
                if let Some(settled) = zirc_proto::woke::Settled::of(&message.event) {
                    let ours = [&settled.first, &settled.second]
                        .iter()
                        .any(|side| self.is_ours_machine(&side.machine));
                    if ours {
                        let first = self.session_label(&settled.first.session);
                        let second = self.session_label(&settled.second.session);
                        // Its line's first part, `replay-metrics and tls-rotation both
                        // change `, and its files, the second in bold.
                        let [said, files, ..] = settled.sentences(&first, &second);
                        changes.push(change(
                            ChangeKind::Overlap,
                            second.clone(),
                            format!("{}{files}", said.strip_prefix(&second).unwrap_or(&said)),
                            Some(zirc_proto::woke::agreed_words(
                                settled.agreed,
                                &first,
                                &second,
                            )),
                        ));
                    }
                }
                if let Some(seat) = zirc_proto::desk::SeatChange::of(&message.event)
                    && self.is_ours_machine(&seat.holder.machine)
                {
                    let who = seat.holder.session.who().to_owned();
                    let said = zirc_proto::desk::seat_words(
                        &who,
                        &self.coworker_name(&seat.role),
                        seat.took,
                    );
                    changes.push(change(
                        ChangeKind::Desk,
                        who.clone(),
                        said.strip_prefix(&who).unwrap_or(&said).to_owned(),
                        None,
                    ));
                }
            }
        }
        changes
    }

    /// Whether session `session` runs on one of the person's machines, as a watch or a
    /// conversation with it says.
    fn runs_ours(&self, session: &str) -> bool {
        self.our_sessions()
            .iter()
            .map(String::as_str)
            .chain(self.conversations.iter().map(|c| c.name.as_str()))
            .filter_map(super::conversation::agent)
            .any(|(nick, id)| id == session && self.is_ours_machine(nick))
    }

    /// Whether the machine `nick` is one of the person's own.
    fn is_ours_machine(&self, nick: &str) -> bool {
        self.ours(nick)
            || self
                .whose(nick)
                .is_some_and(|(owner, _)| owner.eq_ignore_ascii_case(self.me()))
    }
}

/// A day's changes, the person's landings folded into one row when there are
/// [`LANDINGS_FOLDED`] or more: `3 of your sessions` ` landed`, their names under it.
fn fold_landings(changes: Vec<Change>) -> Vec<Change> {
    let landed = changes
        .iter()
        .filter(|change| change.kind == ChangeKind::Landed)
        .count();
    if landed < LANDINGS_FOLDED {
        return changes;
    }
    let mut out = Vec::new();
    let mut names = Vec::new();
    let mut folded: Option<usize> = None;
    for change in changes {
        if change.kind != ChangeKind::Landed {
            out.push(change);
            continue;
        }
        names.push(change.lead.clone());
        if folded.is_none() {
            folded = Some(out.len());
            out.push(Change {
                lead: format!("{landed} of your sessions"),
                key: None,
                ..change
            });
        }
    }
    if let Some(at) = folded {
        out[at].under = Some(names.join(", "));
    }
    out
}
