//! Activity, as every app lists it: what concerns us, newest first. The phones show it in a
//! tab of its own, the desktops and web in the header's inbox (the user's choice, 11 Nov
//! 2026). It lists what was aimed at us and nothing else (the user's choice, 13 Nov 2026):
//! a coworker's or session's question to us, answered or not, mentions of us in channels,
//! CI's included, replies to our messages there, and reactions to what we said anywhere,
//! each saying what happened in words every app shares; never a landing of ours failing (the
//! user's choice, 1 Dec 2026: "Drop them"), which its session, #agents and its row say. Direct messages aren't Activity, a reply in one included: the sidebar's own rows
//! and badges say those, as they say an agent's post or a channel set to notify everything.
//!
//! What waits for the person's answer leads it, answered in place, in every app (newcomer
//! simplification 10, the user's choices, 5 Dec 2026): `WAITING FOR YOU · 2`, as Waiting for
//! you has it ([`super::waiting`]), then the rest under `FOR YOUR INFORMATION`
//! ([`Chat::activity_card`]). A question still waiting is only up there; one its session
//! withdrew leaves Activity altogether; one answered stays in the rest, saying how:
//! `asked you · answered yes`.
//!
//! The office's server keeps it for a week (zirc-sidecar's pusher, [`zirc_proto::push`]):
//! asked for on each connect, it's said whole, then each item as it comes, and how far the
//! person has seen it, which opening Activity on any app moves to its newest
//! ([`Chat::see_activity`]). Until the server has said it whole, or from a server that
//! doesn't keep it, it's made from what the conversations loaded, as it was before.

use std::cmp::Reverse;
use std::collections::HashSet;

use chrono::FixedOffset;
use serde::Serialize;
use ts_rs::TS;
use zirc_proto::push::{self, ActivityItem, ActivityState, PUSHER, Said};

use super::conversation::{Conversation, Entry, EntryKind, Kind};
use super::describe::notice_text;
use super::lines::Keys;
use super::words::ACTIVITY;
use super::{Chat, Line, LineSpeaker};

/// What a mention's row says it is.
pub const MENTIONED: &str = "mentioned you";
/// What a reply's row says it is.
pub const REPLIED: &str = "replied to you";
/// What a direct message's row says it is.
pub const WROTE: &str = "wrote to you";
/// What a reaction's row says it is, before its emoji: `reacted 👍`.
pub const REACTED: &str = "reacted";
/// What a question's row says it is: [`zirc_proto::home::ASKED_YOU`] after a name.
#[must_use]
pub fn asked() -> String {
    zirc_proto::home::ASKED_YOU.to_lowercase()
}

/// Over the rest of Activity while something waits for the person ([`ActivityCard`]), in
/// capitals as Waiting for you's heading is.
pub const FOR_YOUR_INFORMATION: &str = "For your information";
/// What a landing's row says it is, by how it stands ([`landing_words`]).
pub const LANDING_FAILED: &str = "landing failed";
/// A landing that landed, CI having named us on it: the office's word for one.
pub use super::office::LANDED;
/// A landing stopped before it was done.
pub const LANDING_CANCELLED: &str = "landing cancelled";
/// A landing still to start or under way, CI having named us on it.
pub const LANDING_UNDER_WAY: &str = "landing under way";
/// After a count, on the inbox's button: `3 unread`.
pub const UNREAD: &str = "unread";

/// What happened, on an Activity row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum ActivityKind {
    /// Someone named us in a channel.
    Mention,
    /// Someone answered one of our messages.
    Reply,
    /// Someone reacted to one of our messages.
    Reaction,
    /// A coworker or session asked us something, answered or not.
    Question,
    /// A landing of ours: one that failed, or one CI named us in.
    Landing,
    /// Someone wrote to us directly, or in a group, while no app of ours was in front.
    Direct,
}

impl ActivityKind {
    /// As the office's server says it.
    #[must_use]
    pub const fn of(kind: push::ActivityKind) -> Self {
        match kind {
            push::ActivityKind::Mention => Self::Mention,
            push::ActivityKind::Reply => Self::Reply,
            push::ActivityKind::Reaction => Self::Reaction,
            push::ActivityKind::Question => Self::Question,
            push::ActivityKind::Landing => Self::Landing,
            push::ActivityKind::Direct => Self::Direct,
        }
    }
}

/// Activity as the office's server keeps it: its items, newest first, and how far the
/// person has seen them.
#[derive(Debug, Default)]
pub(super) struct Kept {
    /// What it's said, newest first.
    items: Vec<ActivityItem>,
    /// Until when the person has seen it, in milliseconds since the Unix epoch.
    seen_ms: i64,
    /// Whether it's said all of it, since this app connected or before: until then,
    /// Activity is made from the conversations.
    whole: bool,
    /// What it's said since it was asked, until it says that's all.
    asked: Option<Vec<ActivityItem>>,
    /// What it said woke sessions lately, as their pages asked ([`super::recent_wakes`]).
    pub(super) wakes: super::recent_wakes::Heard,
    /// A report's line id → the nick of the desk it said it woke for it, live
    /// ([`zirc_proto::job_report::Taken`]): where that report's card goes.
    pub(super) report_taken: std::collections::HashMap<String, String>,
}

/// Keeps `item` in `items`, newest first, in place of one with its id: but for a landing that
/// failed, which an office's server kept for the week before the user dropped them from
/// Activity (1 Dec 2026: "Drop them"; zirc-rules' aimed). Its session wakes for it, and
/// #agents and that session's row say it.
fn keep(items: &mut Vec<ActivityItem>, item: ActivityItem) {
    items.retain(|kept| kept.id != item.id);
    if item.kind == push::ActivityKind::Landing && item.state == Some(ActivityState::Failed) {
        return;
    }
    let at = items.partition_point(|kept| kept.at_ms > item.at_ms);
    items.insert(at, item);
    items.truncate(push::ACTIVITY_MOST);
}

/// One row of Activity, ready to draw and send as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ActivityRow {
    /// What happened.
    pub kind: ActivityKind,
    /// The conversation it happened in, to open.
    pub conversation: String,
    /// That conversation as the sidebar names it: `#web`, `Rajesh Iyer`.
    pub place: String,
    /// The message to open it at, as its line's key: theirs for a mention or a reply, ours
    /// for a reaction.
    pub key: String,
    /// Who: who named us, answered or reacted, as a line's head shows them.
    pub speaker: LineSpeaker,
    /// What they did, in every app's words: `mentioned you`, `replied to you`, `reacted 👍`.
    pub what: String,
    /// What they did and where, as a row says it after who: `replied to you in #web`; in a
    /// conversation with them alone, what they did: `reacted 👍`.
    pub headline: String,
    /// For a reaction, its emoji.
    pub emoji: Option<String>,
    /// For a question, its request's id, as Waiting for you has it.
    pub request: Option<String>,
    /// How a question or a landing stands, as the office's server said: what the phones'
    /// tab tells a landing by ([`super::ChangeKind`]), never words.
    #[serde(skip)]
    #[ts(skip)]
    pub state: Option<ActivityState>,
    /// The words: theirs for a mention or a reply, ours for what they reacted to.
    pub text: String,
    /// Those words as a row shows them ([`Chat::shown_text`]): plain, each mention by the
    /// name it shows as.
    pub excerpt: String,
    /// When it happened, in milliseconds since 1970: a reaction's when it was given.
    pub time_ms: i64,
    /// Whether it's after what the person has read of its conversation: Activity's badge
    /// counts these ([`super::Badges::activity`]).
    pub unread: bool,
}

/// Activity as every app draws it, the header's bell panel and the phones' tab alike
/// ([`Chat::activity_card`]): what waits for the person's answer, with its buttons, then
/// the rest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ActivityCard {
    /// What waits for the person's answer, as Waiting for you has it, its heading
    /// `WAITING FOR YOU · 2`: `None` while nothing does.
    pub waiting: Option<super::WaitingCard>,
    /// Over the rest while something waits and there's any: `FOR YOUR INFORMATION`.
    pub rest_heading: Option<String>,
    /// The rest, newest first ([`Chat::activity`]).
    pub rest: Vec<ActivityRow>,
    /// How many of the rest the bell's popover shows, on zirc.dev and the Mac
    /// ([`LATEST`]): past them, See all opens Activity whole.
    pub latest: u8,
}

/// How many of Activity's rows the bell's popover shows, newest first
/// ([`ActivityCard::latest`]).
const LATEST: u8 = 8;

/// The inbox's button in a header, as the web, the desktop and the Mac draw it (the user's
/// choice, 12 Nov 2026): a bell that opens Activity in a panel under it, with a dot while
/// anything there is unread. The phones have Activity's tab instead, with its count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct InboxButton {
    /// Whether anything in Activity waits or is unread ([`Chat::activity_unread`]): the
    /// bell's dot.
    pub dot: bool,
    /// What it's called, on hover and to a screen reader: `Activity`, or with what's
    /// unread, `Activity, 3 unread`.
    pub label: String,
}

/// One of Activity's rows before it's worded: what [`Chat::activity`] words and
/// [`Chat::activity_unread`] counts.
struct Hit<'a> {
    kind: ActivityKind,
    key: String,
    /// Who: the entry they said, or for a reaction one made up for them.
    who: Entry,
    said: String,
    emoji: Option<&'a str>,
    at: i64,
    unread: bool,
}

impl Chat {
    /// The line asking the office's server for all of our Activity, on connecting to a server
    /// that may keep it: one with read markers, which zirc's are. An Ergo with read markers
    /// but no pusher, or an older one, never says it's all ([`Said::ActivityDone`]), and
    /// Activity stays made from the conversations. What it said before stays until it says
    /// all of it again.
    pub(super) fn ask_activity(&mut self) -> Option<Line> {
        if !self.link.as_ref().is_some_and(|link| link.read_marker) {
            return None;
        }
        self.kept_activity.asked = Some(Vec::new());
        Some(to_pusher(&Said::ActivityAsk {}))
    }

    /// What the office's server said of our Activity in `line`, if it's that: `false` for
    /// any other line.
    pub(super) fn activity_said(&mut self, line: &Line) -> bool {
        let from_pusher = super::nick_of(line).eq_ignore_ascii_case(PUSHER);
        let Some(said) = line
            .tag(push::TAG)
            .filter(|_| from_pusher)
            .and_then(Said::of)
        else {
            return false;
        };
        if let Said::Wakes {
            machine,
            session,
            wakes,
        } = said
        {
            self.recent_wakes_said(&machine, session, wakes);
            return true;
        }
        let kept = &mut self.kept_activity;
        match said {
            Said::ActivityItems { items } => {
                for item in items {
                    if let Some(asked) = kept.asked.as_mut() {
                        keep(asked, item.clone());
                    }
                    keep(&mut kept.items, item);
                }
            }
            Said::ActivityDone { seen_ms } => {
                if let Some(asked) = kept.asked.take() {
                    kept.items = asked;
                }
                kept.seen_ms = kept.seen_ms.max(seen_ms);
                kept.whole = true;
            }
            Said::ActivitySeen { at_ms } => kept.seen_ms = kept.seen_ms.max(at_ms),
            _ => return false,
        }
        true
    }

    /// The person opened Activity, which reads all of it, on every app of theirs (the user's
    /// choice, 30 Nov 2026): the line telling the office's server, when there's anything
    /// unread to see. Nothing while Activity is made from the conversations.
    pub fn see_activity(&mut self) -> Vec<Line> {
        let kept = &mut self.kept_activity;
        let newest = kept.items.first().map_or(0, |item| item.at_ms);
        if !kept.whole || newest <= kept.seen_ms || self.link.is_none() {
            return Vec::new();
        }
        kept.seen_ms = newest;
        vec![to_pusher(&Said::ActivitySeen { at_ms: newest })]
    }

    /// Activity as every app draws it ([`ActivityCard`]), times on a clock `offset` from UTC:
    /// what waits for the person's answer, then the rest.
    #[must_use]
    pub fn activity_card(&self, offset: FixedOffset) -> ActivityCard {
        let waiting = self.waiting_card(None, offset);
        let requests: HashSet<String> = waiting
            .iter()
            .flat_map(|card| &card.items)
            .filter(|item| item.kind == super::WaitingKind::Request)
            .map(|item| item.key.clone())
            .collect();
        let rest = self.activity_but(&requests);
        ActivityCard {
            rest_heading: rest_heading(waiting.is_some(), !rest.is_empty()),
            waiting,
            rest,
            latest: LATEST,
        }
    }

    /// Activity's rest, newest first ([`ActivityCard::rest`]): what's aimed at us, as the
    /// office's server keeps it ([`Kept`]), but a question waiting for us, which leads it, and
    /// one withdrawn; until it's said all of it, mentions of us and replies to our messages in
    /// channels, and reactions to our messages in every conversation we have, never our own.
    #[must_use]
    pub fn activity(&self) -> Vec<ActivityRow> {
        let _naming = self.naming();
        self.activity_but(&self.waiting_ids().0)
    }

    /// [`Chat::activity`], leaving out the requests `waiting`, by their ids.
    fn activity_but(&self, waiting: &HashSet<String>) -> Vec<ActivityRow> {
        // Each session's one name, worked out once for every row.
        let called = self.sessions_called();
        if self.kept_activity.whole {
            return self
                .kept_activity
                .items
                .iter()
                .filter(|item| self.shows(item, waiting))
                .map(|item| self.kept_row(&called, item))
                .collect();
        }
        let mut rows: Vec<ActivityRow> = self
            .conversations
            .iter()
            .flat_map(|conversation| {
                let place = self.title(&conversation.name);
                self.activity_in(conversation)
                    .into_iter()
                    .map(|hit| self.activity_row(&called, conversation, &place, hit))
                    .collect::<Vec<_>>()
            })
            .collect();
        rows.sort_by_key(|row| Reverse(row.time_ms));
        rows
    }

    /// The header's inbox button ([`InboxButton`]).
    #[must_use]
    pub fn inbox_button(&self) -> InboxButton {
        let unread = self.activity_unread();
        InboxButton {
            dot: unread > 0,
            label: if unread > 0 {
                format!("{ACTIVITY}, {unread} {UNREAD}")
            } else {
                ACTIVITY.to_owned()
            },
        }
    }

    /// What Activity's badge counts: everything waiting for the person's answer, read or not,
    /// and the rest's rows unread ([`ActivityRow::unread`]).
    #[must_use]
    pub fn activity_unread(&self) -> usize {
        let (requests, questions) = self.waiting_ids();
        let waiting = requests.len() + questions;
        let kept = &self.kept_activity;
        if kept.whole {
            return waiting
                + kept
                    .items
                    .iter()
                    .filter(|item| self.unread_item(item) && self.shows(item, &requests))
                    .count();
        }
        waiting
            + self
                .conversations
                .iter()
                .map(|conversation| {
                    self.activity_in(conversation)
                        .iter()
                        .filter(|hit| hit.unread)
                        .count()
                })
                .sum::<usize>()
    }

    /// Whether Activity is the office server's ([`Kept`]), not made from the conversations.
    #[must_use]
    pub fn activity_kept(&self) -> bool {
        self.kept_activity.whole
    }

    /// `item`, as the office's server kept it, as Activity's row of it.
    pub(super) fn kept_row(&self, called: &super::Called, item: &ActivityItem) -> ActivityRow {
        let kind = ActivityKind::of(item.kind);
        let at = chrono::DateTime::from_timestamp_millis(item.at_ms).unwrap_or_default();
        // A session's line is said by it, by its title, never its machine's nick (newcomer
        // simplification 4, the user's choice, 5 Dec 2026); one seated at a desk is its
        // coworker's (the user's choice, 4 Dec 2026). Where it opens: [`Chat::opens`].
        let session = item
            .session
            .as_deref()
            .filter(|session| !session.is_empty());
        let room = session.map(|session| super::conversation::agent_channel(&item.from, session));
        let desk = room.as_deref().and_then(|room| self.folds_into_role(room));
        let said = match (session, &desk) {
            (_, Some(role)) => said_by(role, at),
            // Its tool's face, as its lines have: whose it is and its tool, as known here.
            (Some(session), None) => {
                let mut message = zirc_proto::Message::new(
                    session,
                    zirc_proto::Event::Text {
                        body: String::new(),
                    },
                );
                message.tool = self.presence.tool_of(&item.from, session);
                Entry {
                    kind: EntryKind::Zirc(message),
                    owner: self.whose(&item.from).map(|(owner, _)| owner),
                    ..said_by(&item.from, at)
                }
            }
            (None, None) => said_by(&item.from, at),
        };
        let conversation = self.opens(item);
        let place = self.title(&conversation);
        let alone = !zirc_proto::names::is_channel(&conversation);
        let what = match (kind, item.emoji.as_deref(), item.state) {
            (ActivityKind::Reaction, Some(emoji), _) => format!("{REACTED} {emoji}"),
            (ActivityKind::Reaction, None, _) => REACTED.to_owned(),
            (ActivityKind::Reply, ..) => REPLIED.to_owned(),
            (ActivityKind::Mention, ..) => MENTIONED.to_owned(),
            (ActivityKind::Direct, ..) => WROTE.to_owned(),
            // Answered, in Waiting for you's words: `asked you · answered yes`.
            (ActivityKind::Question, _, Some(ActivityState::Answered | ActivityState::Held)) => {
                let how = item
                    .request
                    .as_deref()
                    .and_then(|id| self.request_settled(id, FixedOffset::east_opt(0)?))
                    .unwrap_or_else(|| super::waiting::ANSWERED.to_owned());
                format!("{} · {}", asked(), how.to_lowercase())
            }
            (ActivityKind::Question, ..) => asked(),
            (ActivityKind::Landing, _, state) => landing_words(state).to_owned(),
        };
        ActivityRow {
            kind,
            conversation,
            key: item.msgid.clone(),
            speaker: self.line_speaker_in(called, &said),
            headline: if alone {
                what.clone()
            } else {
                format!("{what} in {place}")
            },
            place,
            what,
            emoji: item.emoji.clone(),
            request: item.request.clone(),
            state: item.state,
            excerpt: self.shown_text(&item.text),
            text: item.text.clone(),
            time_ms: item.at_ms,
            unread: self.unread_item(item),
        }
    }

    /// The conversation `item` opens: where it was said, but a session's question or direct
    /// message its own conversation, as its row opens, or its desk's one conversation.
    fn opens(&self, item: &ActivityItem) -> String {
        // One said in a group stays the group's.
        let own = match item.kind {
            push::ActivityKind::Question => true,
            push::ActivityKind::Direct => !zirc_proto::names::is_channel(&item.conversation),
            _ => false,
        };
        let room = item
            .session
            .as_deref()
            .filter(|session| own && !session.is_empty())
            .map(|session| super::conversation::agent_channel(&item.from, session));
        let desk = room.as_deref().and_then(|room| self.folds_into_role(room));
        desk.or(room).unwrap_or_else(|| item.conversation.clone())
    }

    /// Whether `item` is after what the person has seen of Activity; a direct message, also
    /// after what they've read of its conversation, as reading it there is seeing it.
    fn unread_item(&self, item: &ActivityItem) -> bool {
        if item.at_ms <= self.kept_activity.seen_ms {
            return false;
        }
        if item.kind != push::ActivityKind::Direct {
            return true;
        }
        let read = self
            .conversation(&self.opens(item))
            .and_then(|conversation| conversation.read);
        read.is_none_or(|read| read.timestamp_millis() < item.at_ms)
    }

    /// Whether Activity shows `item` ([`shown`]): a direct message only from someone not
    /// blocked, in a conversation that notifies, by its level and mute here.
    fn shows(&self, item: &ActivityItem, waiting: &HashSet<String>) -> bool {
        if !shown(item, waiting) {
            return false;
        }
        if item.kind != push::ActivityKind::Direct {
            return true;
        }
        let conversation = self.opens(item);
        !self.is_blocked(&item.from)
            && !self.is_muted(&conversation)
            && self.level(&conversation) != super::Level::Nothing
    }

    /// `hit`, in `conversation`, called `place` in the sidebar, as Activity's row of it.
    fn activity_row(
        &self,
        called: &super::Called,
        conversation: &Conversation,
        place: &str,
        hit: Hit<'_>,
    ) -> ActivityRow {
        let alone = conversation.kind == Kind::Query;
        let what = match (hit.kind, hit.emoji) {
            (ActivityKind::Reaction, Some(emoji)) => format!("{REACTED} {emoji}"),
            (ActivityKind::Reaction, None) => REACTED.to_owned(),
            (ActivityKind::Reply, _) => REPLIED.to_owned(),
            (ActivityKind::Mention, _) => MENTIONED.to_owned(),
            // The office's server's alone ([`Chat::kept_row`]).
            (ActivityKind::Direct, _) => WROTE.to_owned(),
            (ActivityKind::Question, _) => asked(),
            (ActivityKind::Landing, _) => landing_words(None).to_owned(),
        };
        ActivityRow {
            kind: hit.kind,
            conversation: conversation.name.clone(),
            place: place.to_owned(),
            key: hit.key,
            speaker: self.line_speaker_in(called, &hit.who),
            headline: if alone {
                what.clone()
            } else {
                format!("{what} in {place}")
            },
            what,
            emoji: hit.emoji.map(str::to_owned),
            request: None,
            state: None,
            excerpt: self.shown_text(&hit.said),
            text: hit.said,
            time_ms: hit.at,
            unread: hit.unread,
        }
    }

    /// `conversation`'s Activity, unworded.
    fn activity_in<'a>(&self, conversation: &'a Conversation) -> Vec<Hit<'a>> {
        let mut hits = Vec::new();
        let mine = |entry: &Entry| entry.from.eq_ignore_ascii_case(&self.me);
        // After what's read: since the server's read marker, or without one, what arrived
        // live while it's unread.
        let unread = |at: chrono::DateTime<chrono::Utc>, history: bool| match conversation.read {
            Some(read) => at > read,
            None => !history && conversation.unread > 0,
        };
        let ours: HashSet<&str> = conversation
            .entries
            .iter()
            .filter(|entry| mine(entry))
            .filter_map(|entry| entry.id.as_deref())
            .collect();
        // What's said in a conversation with one nick is a direct message, which the
        // sidebar says: only a reaction there is Activity.
        let channel = conversation.kind == Kind::Channel;
        // Each entry's key as its line has it, made only for those that are Activity.
        let mut keys = Keys::default();
        for entry in conversation.entries.iter().filter(|_| channel) {
            // A reply that names us too is a reply.
            let kind = if entry.from.is_empty() || mine(entry) {
                None
            } else if entry
                .reply_to
                .as_deref()
                .is_some_and(|id| ours.contains(id))
            {
                Some(ActivityKind::Reply)
            } else if entry.mention {
                Some(ActivityKind::Mention)
            } else {
                None
            };
            let Some((kind, said)) = kind.and_then(|kind| Some((kind, words(entry)?))) else {
                keys.skip(entry);
                continue;
            };
            hits.push(Hit {
                kind,
                key: keys.of(entry),
                who: entry.clone(),
                said,
                emoji: None,
                at: entry.time.timestamp_millis(),
                unread: unread(entry.time, entry.history),
            });
        }
        for given in conversation.given() {
            if given.nick.eq_ignore_ascii_case(&self.me) {
                continue;
            }
            let Some(entry) = conversation
                .entries
                .iter()
                .find(|entry| mine(entry) && entry.id.as_deref() == Some(given.id.as_str()))
            else {
                continue;
            };
            let Some(said) = words(entry) else {
                continue;
            };
            // Who reacted, as their own line's head would show them.
            let them = said_by(&given.nick, given.at);
            hits.push(Hit {
                kind: ActivityKind::Reaction,
                // Found by its id, which is its key.
                key: given.id.clone(),
                who: them,
                said,
                emoji: Some(&given.emoji),
                at: given.at.timestamp_millis(),
                unread: conversation.read.is_some_and(|read| given.at > read),
            });
        }
        hits
    }
}

/// The heading over Activity's rest ([`ActivityCard::rest_heading`]): only while something
/// waits above it and the rest has anything. In capitals here, as Waiting for you's heading is:
/// the native apps draw it as it comes, and the web's caps rule uppercases it again, harmlessly.
pub(super) fn rest_heading(waiting: bool, rest: bool) -> Option<String> {
    (waiting && rest).then(|| FOR_YOUR_INFORMATION.to_uppercase())
}

/// Whether Activity's rest shows `item`: not a question withdrawn, nor one waiting for us,
/// whose request is among `waiting`, as Waiting for you leads with it.
fn shown(item: &ActivityItem, waiting: &HashSet<String>) -> bool {
    item.kind != push::ActivityKind::Question
        || (item.state != Some(ActivityState::Withdrawn)
            && !item
                .request
                .as_deref()
                .is_some_and(|id| waiting.contains(id)))
}

/// What a landing's row says it is, by how it stands: each state worded once.
#[must_use]
pub const fn landing_words(state: Option<ActivityState>) -> &'static str {
    match state {
        Some(ActivityState::Landed) => LANDED,
        Some(ActivityState::Cancelled) => LANDING_CANCELLED,
        Some(ActivityState::Running) | None => LANDING_UNDER_WAY,
        // Never a landing's; failed, as CI's "needs a look" is.
        Some(
            ActivityState::Failed
            | ActivityState::Open
            | ActivityState::Held
            | ActivityState::Answered
            | ActivityState::Withdrawn,
        ) => LANDING_FAILED,
    }
}

/// An entry said by `nick` at `at`, saying nothing: who did something, as their own line's
/// head would show them.
fn said_by(nick: &str, at: chrono::DateTime<chrono::Utc>) -> Entry {
    Entry {
        from: nick.to_owned(),
        owner: None,
        time: at,
        id: None,
        kind: EntryKind::Message(String::new()),
        history: false,
        mention: false,
        sent_from: None,
        reply_to: None,
        formatted: None,
        edited: false,
        sealed: None,
        files: Vec::new(),
    }
}

/// `said` as a line to the office's server's pusher ([`zirc_proto::push`]).
pub(super) fn to_pusher(said: &Said) -> Line {
    let mut line = Line::new("TAGMSG", [PUSHER]);
    line.tags.push((push::TAG.to_owned(), Some(said.tag())));
    line
}

/// What `entry` says, when it's a message, an action, a notice or a zirc post.
fn words(entry: &Entry) -> Option<String> {
    match &entry.kind {
        EntryKind::Message(text) | EntryKind::Action(text) | EntryKind::Notice(text) => {
            Some(text.clone())
        }
        EntryKind::Zirc(message) => notice_text(&message.event),
        _ => None,
    }
}
