//! A coworker's desk, as people and the sessions sitting there read it.
//!
//! One session at a time sits at a coworker's desk, only by command (`zirc desk take john`),
//! from a checkout of its repository. The desk is a lease ([`crate::leases`]) named [`lease`],
//! which the sidecar hears too, so who sits there ([`Seat`]) is worked out alike everywhere,
//! and a session that leaves, or whose watch goes, frees it. A direct message to the
//! coworker's nick wakes whoever sits there, as does anything its triggers or a report match:
//! the sidecar sends the wake on to that session's machine ([`Wake`]), and what the session
//! says as the coworker ([`Say`]) goes out from the coworker's nick. To an empty desk a message
//! waits, and only its sender is told how to fill it ([`Vacant`]); a desk taken or left is said
//! in the agents' room ([`SeatChange`]). The events' kinds had role-era names, still read
//! ([`ROLE_ERA_KINDS`]).
//!
//! What a session sitting down is handed, so it carries on as the coworker rather than
//! starting afresh (the user's choice, 27 Nov 2026: re-seating is the sentence each time, so
//! `zirc desk take` hands the new session what the last one was doing and what's waiting).
//! The server's sidecar keeps it for each coworker beside its seat, whose last holder `zirc
//! desk take` says already: what a session at the desk last said it was doing there, what
//! woke the coworker lately and what waits for it ([`Handover`]). Machines ask for it at
//! [`HANDOVER_PATH`], on the organisation's server alone: it holds what people wrote, which
//! never leaves the server.
//!
//! Every word `zirc desk take` prints of it is here ([`Handover::lines`]).
//!
//! A desk nobody sits at keeps what comes for its coworker, and says how much ([`empty`]):
//! the person who hired the coworker is told once each time it empties with work waiting, or
//! work comes to it empty, by a direct message from the coworker ([`Emptied`]), which their
//! phone is pushed as any direct message is.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::is_zero;
use crate::woke::Woke;

/// Where a machine asks for coworker `{name}`'s handover, under the server's content API.
pub const HANDOVER_PATH: &str = "/coworkers/{name}/handover";

/// How many of a coworker's latest wakes are kept for its handover.
pub const RECENT: usize = 5;

/// How much of what came a handover's line shows, in characters.
pub const SHOWN: usize = 160;

/// What starts the line a session says as its desk when it leaves it, `handover: <note>`,
/// which the server keeps for the next session there ([`Handover::left`]): `zirc desk leave
/// --note` says it (the user's choice, 4 Dec 2026: leaving asks for a handover note).
pub const HANDOVER: &str = "handover:";

/// The most a handover note keeps, in characters.
pub const MAX_NOTE: usize = 500;

/// The line that hands `note` over: `handover: <note>`.
#[must_use]
pub fn handover(note: &str) -> String {
    format!("{HANDOVER} {}", note.trim())
}

/// The note a desk's line `text` hands over, when it starts [`HANDOVER`], whatever the case.
#[must_use]
pub fn handed_over(text: &str) -> Option<&str> {
    crate::says(text, HANDOVER).then(|| text.trim_start()[HANDOVER.len()..].trim())
}

/// Something that came for a coworker: what woke it, or waits to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Came {
    /// What woke it, or will.
    pub woke: Woke,
    /// Its words: a direct message's, or what woke it.
    pub text: String,
    /// When, unix seconds.
    pub at: u64,
}

impl Came {
    /// It as a handover's line says it, `now` being unix seconds: `3 h ago, Rajesh wrote to
    /// it: the login page 500s`.
    #[must_use]
    pub fn line(&self, now: u64) -> String {
        let what = self.woke.words(self.woke.from.as_deref());
        let text = crate::clip_line(&self.text, SHOWN);
        let when = ago(now.saturating_sub(self.at));
        if text.is_empty() {
            format!("{when}, {what}")
        } else {
            format!("{when}, {what}: {text}")
        }
    }
}

/// What a coworker's desk hands the next session to sit there.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Handover {
    /// The coworker.
    pub coworker: String,
    /// What the last session to leave the desk left for the next, at most [`MAX_NOTE`]
    /// characters ([`HANDOVER`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<String>,
    /// What a session at the desk last said it was doing there: its latest `taking:` or
    /// intent, said as the coworker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doing: Option<String>,
    /// What woke the coworker lately, oldest first, at most [`RECENT`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent: Vec<Came>,
    /// What waits for it, oldest first: what reaches the new session's watch once it sits.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting: Vec<Came>,
}

impl Handover {
    /// Whether there's nothing to hand over: a coworker no session has sat at, nothing come.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.left.is_none()
            && self.doing.is_none()
            && self.recent.is_empty()
            && self.waiting.is_empty()
    }

    /// What `zirc desk take` prints of it, after the coworker's brief, a line each, `now`
    /// being unix seconds: none when there's nothing to hand over.
    #[must_use]
    pub fn lines(&self, now: u64) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(left) = &self.left {
            lines.push(format!(
                "the last session at {} left you: {left}",
                self.coworker
            ));
        }
        if let Some(doing) = &self.doing {
            lines.push(format!("{} was on: {doing}", self.coworker));
        }
        if !self.recent.is_empty() {
            lines.push(format!("what woke {} lately:", self.coworker));
            lines.extend(
                self.recent
                    .iter()
                    .map(|came| format!("  {}", came.line(now))),
            );
        }
        if !self.waiting.is_empty() {
            lines.push(format!(
                "unfinished work and messages for {}:",
                self.coworker
            ));
            lines.extend(
                self.waiting
                    .iter()
                    .map(|came| format!("  {}", came.line(now))),
            );
        }
        lines
    }
}

/// What `zirc desk take` says once a session sits at the desk shown as `{name}`, in
/// `{repository}` ([`take_lines`]). zirc.dev fills these too, for what a session seated at a
/// new desk will read (Add a desk), as it runs no Rust: one wording, two readers.
pub const TAKE_SAT: &str = "you're {name}, at your desk in {repository}";

/// What it says instead while the office's server doesn't show the session there yet.
pub const TAKE_UNSEEN: &str = "asked for {name}'s desk, but the office doesn't show you there \
                               yet: nothing reaches you as {name} until it does, which `zirc \
                               desks` says";

/// Its line for what the desk does.
pub const TAKE_BRIEF: &str = "  ↳ what it does: {brief}";

/// [`TAKE_BRIEF`] for `brief`: one of several lines, a list often, starts under the line and
/// stays in under it, so no line of it reads as zirc's own.
fn brief_line(brief: &str) -> String {
    if !brief.contains('\n') {
        return TAKE_BRIEF.replace("{brief}", brief);
    }
    let under = format!("\n    {}", brief.lines().collect::<Vec<_>>().join("\n    "));
    TAKE_BRIEF.replace(" {brief}", &under)
}

/// Its line for who added the desk, `{owner}` by nick, and how to tell them something as it.
pub const TAKE_ADDED_BY: &str =
    "  ↳ added by {owner}, whom you tell as the desk with zirc desk say --to {owner} \"…\"";

/// Its line for what wakes the desk, `{wakes}` each joined by `; `.
pub const TAKE_WAKES: &str = "  ↳ wakes on: {wakes}";

/// What [`take_lines`] ends with: what the session does with what it was told, for its own
/// user, in its own session, where nobody else is woken (the user's choice, 5 Dec 2026).
pub const TAKE_SUMMARY: &str = "  ↳ hint: tell your user, as your reply here, in a few lines of \
markdown what this desk is responsible for, what wakes it and what the last session left; \
never with zirc desk say or a post";

/// Which session sat at desk `role` last, and how to ask it: `main-fix (Claude Code) on
/// henrik-mbp sat at fixer's desk last: ask it with zirc ask --to henrik-mbp/cc-1 "…"`.
#[must_use]
pub fn last_words(role: &str, last: &Holder) -> String {
    format!(
        "{} on {} sat at {role}'s desk last: ask it with {} ask --to {}/{} \"…\"",
        last.who_with_tool(),
        last.machine,
        crate::PROGRAM,
        last.machine,
        last.session.session
    )
}

/// What `zirc desk take` says once desk `role` is the session's, at `now` (unix seconds):
/// whose it is (or, unless the office's server has `seen` it there, that it isn't yet), its
/// brief, who `added_by` it, what wakes it, who sat there last and what they `handover`.
/// zirc.dev builds the same lines in TypeScript for a desk just added (its seat-reads): the
/// order and the joining are a copy there, so a change here moves there too (said there too).
#[must_use]
pub fn take_lines(
    role: &crate::roles::Definition,
    seat: &Seat,
    handover: Option<&Handover>,
    added_by: Option<&str>,
    seen: bool,
    now: u64,
) -> Vec<String> {
    let name = role.shown();
    let mut lines = vec![
        if seen {
            TAKE_SAT
                .replace("{name}", name)
                .replace("{repository}", &role.repository)
        } else {
            TAKE_UNSEEN.replace("{name}", name)
        },
        brief_line(role.brief.trim()),
    ];
    if let Some(owner) = added_by {
        lines.push(TAKE_ADDED_BY.replace("{owner}", owner));
    }
    lines.push(TAKE_WAKES.replace("{wakes}", &role.wakes_on().join("; ")));
    if let Some(last) = &seat.last {
        lines.push(format!("  ↳ {}", last_words(&role.name, last)));
    }
    // What the last session at the desk left, so this one carries on as the coworker.
    lines.extend(
        handover
            .map(|h| h.lines(now))
            .unwrap_or_default()
            .into_iter()
            .map(|line| format!("  ↳ {line}")),
    );
    lines.push(TAKE_SUMMARY.to_owned());
    lines
}

/// What a coworker's card and row say while nobody sits at its desk, with how many things
/// wait for it: `Empty`, `Empty · 1 waiting` (the user's words, 27 Nov 2026).
#[must_use]
pub fn empty(waiting: u32) -> String {
    match waiting {
        0 => EMPTY.to_owned(),
        n => format!("{EMPTY} · {n} waiting"),
    }
}

/// A desk nobody sits at, as [`empty`] starts.
pub const EMPTY: &str = "Empty";

/// What a card about a desk says of one nobody sits at: `desk empty`, as [`EMPTY`] reads in a line
/// of its own.
pub const DESK_EMPTY: &str = "desk empty";

/// The kind of the event a coworker's nick sends the person who hired it when its desk
/// empties with work waiting, or work comes to it empty ([`Emptied`]).
pub const EMPTIED_KIND: &str = "x-zirc/desk-empty";

/// A coworker's desk emptied with work waiting: what an [`EMPTIED_KIND`] event carries, a
/// direct message from the coworker to whoever hired it, so their phone is told once (the
/// user's choice, 27 Nov 2026: one notification, the next session to sit picks it up).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Emptied {
    /// The coworker.
    pub coworker: String,
    /// How many things wait for it.
    pub waiting: u32,
}

impl Emptied {
    /// What it says, as the notification and the conversation show it: `Empty · 1
    /// waiting. To seat a session, tell it: "You're john. Take your desk."`.
    #[must_use]
    pub fn text(&self) -> String {
        format!(
            "{}. To seat a session, tell it: \"{}\"",
            empty(self.waiting),
            crate::coworkers::tell_a_session(&self.coworker)
        )
    }

    /// Its event.
    ///
    /// # Panics
    /// Never: it always serialises.
    #[must_use]
    pub fn event(&self) -> crate::Event {
        crate::Event::Custom {
            kind: EMPTIED_KIND.to_owned(),
            data: serde_json::to_value(self).expect("an emptied desk serialises"),
            text: self.text(),
        }
    }

    /// The emptied desk `event` says, if it's one.
    #[must_use]
    pub fn of(event: &crate::Event) -> Option<Self> {
        match event {
            crate::Event::Custom { kind, data, .. } if kind == EMPTIED_KIND => {
                serde_json::from_value(data.clone()).ok()
            }
            _ => None,
        }
    }
}

/// How long ago `seconds` was, as a handover says it: `just now`, `12 min ago`, `3 h ago`,
/// `2 days ago`.
#[must_use]
pub fn ago(seconds: u64) -> String {
    match seconds {
        0..60 => "just now".to_owned(),
        60..3600 => format!("{} min ago", seconds / 60),
        3600..86_400 => format!("{} h ago", seconds / 3600),
        86_400..172_800 => "a day ago".to_owned(),
        _ => format!("{} days ago", seconds / 86_400),
    }
}

/// What a desk's lease is named before its coworker's nick ([`lease`]): `role:`, the name a
/// desk had as a role's seat, which every zircd and server agrees on.
const LEASE_PREFIX: &str = "role:";

/// The command that sits a session at a desk, before its coworker's nick
/// ([`crate::coworkers::DESK_COMMAND`]).
pub const TAKE_COMMAND: &str = crate::coworkers::DESK_COMMAND;

/// The custom event kind a coworker's desk wakes whoever sits at it with, from the coworker's
/// nick to that session's machine ([`Wake`]).
pub const WAKE_KIND: &str = "x-zirc/desk-wake";

/// The custom event kind a session at a coworker's desk says something as the coworker with,
/// to the coworker's nick ([`Say`]).
pub const SAY_KIND: &str = "x-zirc/desk-say";

/// The custom event kind an empty desk answers a direct message with, to its sender alone
/// ([`Vacant`]).
pub const VACANT_KIND: &str = "x-zirc/desk-vacant";

/// The custom event kind a coworker's nick says its desk was taken or left with, in the agents'
/// room and to whoever wrote to it ([`SeatChange`]).
pub const SEAT_KIND: &str = "x-zirc/desk-seat";

/// What these four kinds were called while coworkers were roles (until 28 Nov 2026), read as
/// theirs for good: Ergo's history keeps lines of them, and a zircd or an app from before
/// reads only these. So a wake, an empty desk's answer and a seat change are still sent as
/// the old kind, which every zircd and app reads, until the releases that read the new ones
/// are everyone's; what a session says as its coworker goes as the new one, as the sidecar,
/// which reads it, is deployed with this.
pub const ROLE_ERA_KINDS: [(&str, &str); 4] = [
    (WAKE_KIND, "x-zirc/role-wake"),
    (SAY_KIND, "x-zirc/role-say"),
    (VACANT_KIND, "x-zirc/role-vacant"),
    (SEAT_KIND, "x-zirc/role-seat"),
];

/// Whether `kind` is `current`, or what it was called while coworkers were roles.
fn kind_is(kind: &str, current: &str) -> bool {
    kind == current
        || ROLE_ERA_KINDS
            .iter()
            .any(|(now, was)| *now == current && *was == kind)
}

/// The kind an event of `current` goes out as, while zircds and apps from before read only
/// the old ([`ROLE_ERA_KINDS`]).
fn sent_as(current: &str) -> &'static str {
    ROLE_ERA_KINDS
        .iter()
        .find(|(now, _)| *now == current)
        .map_or("", |(_, was)| was)
}

/// The lease that is coworker `name`'s desk.
#[must_use]
pub fn lease(name: &str) -> String {
    format!("{LEASE_PREFIX}{name}")
}

/// The coworker whose desk lease `name` is, if it's one's.
#[must_use]
pub fn of_lease(name: &str) -> Option<&str> {
    name.strip_prefix(LEASE_PREFIX)
}

/// A session at a desk, or that sat there: its machine, and the session as its card says
/// it ([`crate::session::SessionCard`]), so its name and tool are read one way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "DeskHolder")]
pub struct Holder {
    /// Its machine, by nick.
    pub machine: String,
    /// Since when it held it, or until when it did for the last holder: unix seconds.
    pub since: u64,
    /// The session, its title empty where its machine hasn't said one.
    #[serde(flatten)]
    pub session: crate::session::SessionCard,
}

impl Holder {
    /// Its name with its tool, as "Last held by" says it: `main-fix (Claude Code)`.
    #[must_use]
    pub fn who_with_tool(&self) -> String {
        match &self.session.tool {
            Some(tool) => format!("{} ({})", self.session.who(), crate::tool_name(tool)),
            None => self.session.who().to_owned(),
        }
    }
}

/// How a desk stands: who sits there, if anyone, and who did last.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(optional_fields, rename = "DeskSeat")]
pub struct Seat {
    /// The coworker, by its nick (`role` on the wire, as readers from before roles became
    /// coworkers read it).
    pub role: String,
    /// Its repository; empty for a coworker no session has sat at yet
    /// ([`crate::coworkers::Coworker::repository`]).
    pub repository: String,
    /// Who holds it; vacant without.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holder: Option<Holder>,
    /// Who held it before, for "Last held by" and `zirc desk last`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<Holder>,
    /// How many direct messages wait for the next holder.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub waiting: u32,
    /// What wakes it, as people read it ([`crate::roles::Definition::wakes_on`]): said here for readers
    /// that can't run this crate, such as zirc.dev's Roles tab.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wakes_on: Vec<String>,
    /// How many times it woke today, UTC: by a direct message, a trigger or a report.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub woke_today: u32,
}

impl Seat {
    /// Its day, as the Roles tab's card ends: `Woke 3 times today · 1 message waiting`,
    /// `Not woken today`.
    #[must_use]
    pub fn day(&self) -> String {
        let woke = match self.woke_today {
            0 => "Not woken today".to_owned(),
            n => format!("{} {} today", crate::woke::WOKE_START, crate::times(n)),
        };
        match self.waiting {
            0 => woke,
            1 => format!("{woke} · 1 message waiting"),
            n => format!("{woke} · {n} messages waiting"),
        }
    }

    /// Under the coworker's name, in its conversation's header: `main-fix at the desk, on
    /// Henrik's MacBook`, `Empty, in monorepo`. `machine` is the holder's machine as the
    /// reader's app names it.
    #[must_use]
    pub fn status(&self, machine: &str) -> String {
        match &self.holder {
            Some(holder) => format!("{} at the desk, on {machine}", holder.session.who()),
            None if self.repository.is_empty() => VACANT_NOWHERE.to_owned(),
            None => format!("{VACANT_NOWHERE}, in {}", self.repository),
        }
    }

    /// A member row's second line: `main-fix · Henrik's MacBook`, or, with nobody at its
    /// desk, `Empty · 1 waiting` ([`empty`]).
    #[must_use]
    pub fn member_line(&self, machine: &str) -> String {
        match &self.holder {
            Some(holder) => format!("{} · {machine}", holder.session.who()),
            None => empty(self.waiting),
        }
    }
}

/// How a seat with no holder and no repository yet stands ([`Seat::status`]).
pub const VACANT_NOWHERE: &str = EMPTY;

/// The private conversation's header line, alone while its seat isn't known.
pub const PRIVATE: &str = "Private to you";

/// After where its desk stands in the private conversation's header line: `At desk on your
/// m3-mac · private to you` (mock M1, 29 Nov 2026).
pub const PRIVATE_AFTER: &str = "private to you";

/// Where a coworker's desk's session is, in its conversation's header: `At desk on your
/// m3-mac`. No pronoun: a coworker has none (the user's choice, 29 Nov 2026).
#[must_use]
pub fn at_desk_on(machine: &str) -> String {
    format!("At desk on {machine}")
}

/// That `who` left coworker `role`'s desk: `main-fix left john's desk`, as a
/// seat left is said everywhere ([`SeatChange::words`], zircd's lease event).
#[must_use]
pub fn left_words(who: &str, role: &str) -> String {
    format!("{who} left {role}'s desk")
}

/// That `who` sat at coworker `role`'s desk: `main-fix sat at john's desk`, as a seat
/// taken is said everywhere ([`SeatChange::words`] adds where).
#[must_use]
pub fn sat_words(who: &str, role: &str) -> String {
    format!("{who} sat at {role}'s desk")
}

/// That `who` sat at or left coworker `role`'s desk, as `took` says.
#[must_use]
pub fn seat_words(who: &str, role: &str, took: bool) -> String {
    if took {
        sat_words(who, role)
    } else {
        left_words(who, role)
    }
}

/// The command that frees coworker `role`'s desk from a session here whose watch has
/// stopped, as one that quit without leaving it.
#[must_use]
pub fn free_command(role: &str) -> String {
    format!("{} desk free {role}", crate::PROGRAM)
}

/// The command that sits a session at coworker `role`'s desk, by its nick or the name it's
/// shown by, quoted where that has a space (`'Mary Jane'`).
#[must_use]
pub fn take_command(role: &str) -> String {
    if role.contains(char::is_whitespace) {
        format!("{TAKE_COMMAND} '{role}'")
    } else {
        format!("{TAKE_COMMAND} {role}")
    }
}

/// What `session`'s watch is told when it opens again after zircd gave coworker `role`'s
/// desk back, its watch gone over `minutes`, and seated it there again, as nobody sat there
/// meanwhile: `cc-1: your watch was gone over 15 minutes, so you left john's desk; you sit at
/// it again`. Unsaid, a session lost its desk without knowing, and the coworker's wakes
/// waited for whoever sat there next (28 Nov 2026).
#[must_use]
pub fn back_at_desk_words(session: &str, role: &str, minutes: u64) -> String {
    format!(
        "{session}: your watch was gone over {minutes} minutes, so you left {role}'s desk; you \
         sit at it again"
    )
}

/// What `session`'s watch is told when it opens again after zircd gave coworker `role`'s
/// desk back, its watch gone over `minutes`, and `holder` sat there meanwhile: `cc-1: your
/// watch was gone over 15 minutes, so you left john's desk, and m3-mac/cc-2 sits there now;
/// zirc desk take john once it leaves`.
#[must_use]
pub fn desk_taken_meanwhile_words(session: &str, role: &str, minutes: u64, holder: &str) -> String {
    format!(
        "{session}: your watch was gone over {minutes} minutes, so you left {role}'s desk, and \
         {holder} sits there now; {} once it leaves",
        take_command(role)
    )
}

/// Whoever sits at a desk woken, by a direct message to its coworker, a trigger or a report:
/// what a [`WAKE_KIND`] event carries, from the coworker's nick to that session's machine. Its text is
/// what woke it: a direct message's words, or the wake's ([`crate::woke::Woke::words`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wake {
    /// The holder's session it's for.
    pub session: String,
    /// What woke it, its [`crate::woke::Woke::role`] the role: for a direct message,
    /// [`crate::woke::What::Wrote`] from its writer, with its id as the line.
    pub woke: crate::woke::Woke,
    /// When it happened, unix seconds: what waited for the holder is older.
    pub at: u64,
}

impl Wake {
    /// Its event, `text` being what woke it.
    ///
    /// # Panics
    /// Never: it always serialises.
    #[must_use]
    pub fn event(&self, text: &str) -> crate::Event {
        crate::Event::Custom {
            kind: sent_as(WAKE_KIND).to_owned(),
            data: serde_json::to_value(self).expect("a wake serialises"),
            text: text.to_owned(),
        }
    }

    /// The wake `event` is, if it's one, with its text.
    #[must_use]
    pub fn of(event: &crate::Event) -> Option<(Self, &str)> {
        match event {
            crate::Event::Custom { kind, data, text } if kind_is(kind, WAKE_KIND) => {
                Some((serde_json::from_value(data.clone()).ok()?, text.as_str()))
            }
            _ => None,
        }
    }
}

/// What a session at a desk says as its coworker: what a [`SAY_KIND`] event carries, to the
/// coworker's nick, whose sidecar says it from the coworker if that session sits there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Say {
    /// The role.
    pub role: String,
    /// Whom to, by nick: a direct message; without, the agents' room.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// The message it answers, by id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<String>,
    /// What a wake was about, by its report's id ([`crate::incident::Outcome`]), when what it says is what
    /// the holder did about it: its sidecar says it in the agents' room, on its card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// With [`Say::about`], whether the holder is finished with it ([`crate::incident::Outcome::done`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub done: bool,
    /// Explicit work progress; `open` hands unfinished work back to the desk.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<crate::incident::WorkStatus>,
    /// With [`Say::about`] and done, how it ended ([`crate::incident::Outcome::ended`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<crate::incident::Ending>,
}

impl Say {
    /// Its event, `text` being what to say.
    ///
    /// # Panics
    /// Never: it always serialises.
    #[must_use]
    pub fn event(&self, text: &str) -> crate::Event {
        crate::Event::Custom {
            kind: SAY_KIND.to_owned(),
            data: serde_json::to_value(self).expect("a say serialises"),
            text: text.to_owned(),
        }
    }

    /// What `event` says as a coworker, if it's one, with its text.
    #[must_use]
    pub fn of(event: &crate::Event) -> Option<(Self, &str)> {
        match event {
            crate::Event::Custom { kind, data, text } if kind_is(kind, SAY_KIND) => {
                Some((serde_json::from_value(data.clone()).ok()?, text.as_str()))
            }
            _ => None,
        }
    }
}

/// An empty desk's answer to whoever wrote to its coworker: what a [`VACANT_KIND`] event carries, so
/// their app draws the card saying how to fill it ([`Vacant::title`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(optional_fields, rename = "DeskVacant")]
pub struct Vacant {
    /// How the desk stands.
    pub seat: Seat,
    /// The message it answers, by id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<String>,
}

impl Vacant {
    /// The card's heading: `Nobody's at john's desk in monorepo`.
    #[must_use]
    pub fn title(&self) -> String {
        vacant_title(&self.seat.role, &self.seat.repository)
    }

    /// What the card says before the command ([`take_command`]).
    #[must_use]
    pub fn body(&self) -> String {
        format!(
            "Your message waits here for whoever sits at the desk next. To seat a session, \
             tell one in a {} checkout to take the desk, or run:",
            self.seat.repository
        )
    }

    /// The command the card shows, with a Copy button.
    #[must_use]
    pub fn command(&self) -> String {
        take_command(&self.seat.role)
    }

    /// The card's last line: `Last at the desk: main-fix (Claude Code) on Henrik's MacBook;
    /// the next session there can ask it. Nobody else is told.`, or with nobody there before,
    /// `Nobody else is told.`. `machine` is the last holder's machine as the reader's app names it.
    #[must_use]
    pub fn footer(&self, machine: Option<&str>) -> String {
        match &self.seat.last {
            Some(last) => format!(
                "Last at the desk: {} on {}; the next session there can ask it. {NOBODY_ELSE}",
                last.who_with_tool(),
                machine.unwrap_or(&last.machine)
            ),
            None => NOBODY_ELSE.to_owned(),
        }
    }

    /// Its event, whose text plain IRC clients show.
    ///
    /// # Panics
    /// Never: it always serialises.
    #[must_use]
    pub fn event(&self) -> crate::Event {
        crate::Event::Custom {
            kind: sent_as(VACANT_KIND).to_owned(),
            data: serde_json::to_value(self).expect("a vacant answer serialises"),
            text: format!("{}. {} {}", self.title(), self.body(), self.command()),
        }
    }

    /// The answer `event` is, if it's one.
    #[must_use]
    pub fn of(event: &crate::Event) -> Option<Self> {
        match event {
            crate::Event::Custom { kind, data, .. } if kind_is(kind, VACANT_KIND) => {
                serde_json::from_value(data.clone()).ok()
            }
            _ => None,
        }
    }
}

/// An empty desk's card's heading ([`Vacant::title`]): `Nobody's at john's desk in monorepo`.
#[must_use]
pub fn vacant_title(role: &str, repository: &str) -> String {
    format!("Nobody's at {role}'s desk in {repository}")
}

/// The vacant card's last words.
const NOBODY_ELSE: &str = "Nobody else is told.";

/// Under a message to a coworker whose desk is empty, where a sent message says it was seen: `Waiting: nobody's
/// at john's desk`.
#[must_use]
pub fn waiting(role: &str) -> String {
    format!("Waiting: nobody's at {role}'s desk")
}

/// A seat taken or left: what a [`SEAT_KIND`] event carries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "DeskSeatChange")]
pub struct SeatChange {
    /// The role.
    pub role: String,
    /// Its repository.
    pub repository: String,
    /// Who took or left it.
    pub holder: Holder,
    /// Whether they took it, rather than left it.
    pub took: bool,
}

impl SeatChange {
    /// Its line, in the agents' room and the role's conversations: `main-fix sat at john's
    /// desk in monorepo`, `main-fix left john's desk`: how to take it is said only while
    /// it's vacant, on its card ([`Vacant::command`]). What plain
    /// IRC clients show; apps say whose the session is ([`SeatChange::words_with`]).
    #[must_use]
    pub fn words(&self) -> String {
        self.words_with(None)
    }

    /// Its line, `whose` being the session's owner as the reader's app says it, possessive:
    /// `main-fix (Henrik's) sat at john's desk in monorepo`. Zirc
    /// can't know who asked the session to take it, so it names whose the session is.
    #[must_use]
    pub fn words_with(&self, whose: Option<&str>) -> String {
        let who = match whose {
            Some(whose) => format!("{} ({whose})", self.holder.session.who()),
            None => self.holder.session.who().to_owned(),
        };
        self.words_of(&who)
    }

    /// Its line in a room, read by the session's owner: `your main-fix sat at john's desk in
    /// monorepo`, `your main-fix left john's desk`.
    #[must_use]
    pub fn words_ours(&self) -> String {
        self.words_of(&format!("your {}", self.holder.session.who()))
    }

    /// Its line, the session named as `who`.
    fn words_of(&self, who: &str) -> String {
        if self.took {
            format!("{} in {}", sat_words(who, &self.role), self.repository)
        } else {
            left_words(who, &self.role)
        }
    }

    /// Its event.
    ///
    /// # Panics
    /// Never: it always serialises.
    #[must_use]
    pub fn event(&self) -> crate::Event {
        crate::Event::Custom {
            kind: sent_as(SEAT_KIND).to_owned(),
            data: serde_json::to_value(self).expect("a seat change serialises"),
            text: self.words(),
        }
    }

    /// The change `event` is, if it's one.
    #[must_use]
    pub fn of(event: &crate::Event) -> Option<Self> {
        match event {
            crate::Event::Custom { kind, data, .. } if kind_is(kind, SEAT_KIND) => {
                serde_json::from_value(data.clone()).ok()
            }
            _ => None,
        }
    }
}

/// Whether `kind` is one of the desks' own: none wakes a watch as a post would.
#[must_use]
pub fn is_kind(kind: &str) -> bool {
    [WAKE_KIND, SAY_KIND, VACANT_KIND, SEAT_KIND]
        .iter()
        .any(|current| kind_is(kind, current))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_desk_taken_says_whose_it_is_what_it_does_who_added_it_and_who_sat_last() {
        let role: crate::roles::Definition = serde_json::from_value(serde_json::json!({
            "name": "fixer", "shown_name": "John", "repository": "web",
            "brief": "Fixes the build. ", "seats": 1,
        }))
        .unwrap();
        let last = Holder {
            machine: "henrik-mbp".into(),
            since: 1,
            session: crate::session::SessionCard {
                session: "cc-1".into(),
                name: Some("main-fix".into()),
                title: None,
                tool: None,
            },
        };
        let seat = Seat {
            role: "fixer".into(),
            repository: "web".into(),
            holder: None,
            last: Some(last),
            waiting: 0,
            wakes_on: Vec::new(),
            woke_today: 0,
        };
        assert_eq!(
            take_lines(&role, &seat, None, Some("mattias"), true, 0),
            [
                "you're John, at your desk in web",
                "  ↳ what it does: Fixes the build.",
                "  ↳ added by mattias, whom you tell as the desk with zirc desk say --to mattias \"…\"",
                "  ↳ wakes on: a direct message",
                "  ↳ main-fix on henrik-mbp sat at fixer's desk last: ask it with zirc ask --to \
                 henrik-mbp/cc-1 \"…\"",
                TAKE_SUMMARY,
            ]
        );
        // Until the office's server shows it there, it isn't said to sit there.
        assert_eq!(
            take_lines(&role, &seat, None, None, false, 0)[0],
            "asked for John's desk, but the office doesn't show you there yet: nothing \
             reaches you as John until it does, which `zirc desks` says"
        );
    }

    use super::*;
    use crate::woke::{By, What};

    #[test]
    fn a_brief_of_several_lines_sits_under_its_label() {
        assert_eq!(
            brief_line("- Owns the build\n- Never silences a test"),
            "  ↳ what it does:\n    - Owns the build\n    - Never silences a test"
        );
    }

    fn holder() -> Holder {
        Holder {
            machine: "henrik-mbp".into(),
            since: 1,
            session: crate::session::SessionCard {
                session: "cc-1".into(),
                name: Some("main-fix".into()),
                title: None,
                tool: Some(crate::CLAUDE_CODE.into()),
            },
        }
    }

    #[test]
    fn a_seats_day_says_its_wakes_and_what_waits() {
        let seat = |woke_today, waiting| Seat {
            role: "fixer".into(),
            repository: "monorepo".into(),
            holder: None,
            last: None,
            waiting,
            wakes_on: Vec::new(),
            woke_today,
        };
        assert_eq!(seat(0, 0).day(), "Not woken today");
        // Nobody at its desk: its row says so, and how much waits.
        assert_eq!(seat(0, 0).member_line(""), "Empty");
        assert_eq!(seat(0, 2).member_line(""), "Empty · 2 waiting");
        assert_eq!(seat(1, 1).day(), "Woke once today · 1 message waiting");
        assert_eq!(seat(3, 2).day(), "Woke 3 times today · 2 messages waiting");
    }

    #[test]
    fn the_take_command_is_zircs() {
        assert!(TAKE_COMMAND.starts_with(&format!("{} ", crate::PROGRAM)));
        assert_eq!(take_command("john"), "zirc desk take john");
    }

    #[test]
    fn a_session_back_after_its_desk_was_given_back_is_told_where_it_sits() {
        assert_eq!(
            back_at_desk_words("cc-1", "john", 15),
            "cc-1: your watch was gone over 15 minutes, so you left john's desk; you sit at it again"
        );
        assert_eq!(
            desk_taken_meanwhile_words("cc-1", "john", 15, "m3-mac/cc-2"),
            "cc-1: your watch was gone over 15 minutes, so you left john's desk, and m3-mac/cc-2 \
             sits there now; zirc desk take john once it leaves"
        );
    }

    #[test]
    fn a_desk_event_reads_under_its_role_era_kind_too_and_goes_out_as_zircds_from_before_read() {
        let say = Say {
            role: "fixer".into(),
            to: None,
            reply_to: None,
            about: None,
            done: false,
            status: None,
            ended: None,
        };
        assert_eq!(
            say.event("hi"),
            crate::Event::Custom {
                kind: SAY_KIND.into(),
                data: serde_json::to_value(&say).unwrap(),
                text: "hi".into()
            }
        );
        let crate::Event::Custom { data, .. } = say.event("hi") else {
            unreachable!()
        };
        let old = crate::Event::Custom {
            kind: "x-zirc/role-say".into(),
            data,
            text: "hi".into(),
        };
        assert_eq!(Say::of(&old), Some((say, "hi")));
        assert_eq!(sent_as(WAKE_KIND), "x-zirc/role-wake");
        assert!(is_kind("x-zirc/role-seat") && is_kind(SEAT_KIND) && !is_kind("x-zirc/role-other"));
    }

    #[test]
    fn the_seat_is_a_lease() {
        assert_eq!(lease("fixer"), "role:fixer");
        assert_eq!(of_lease("role:fixer"), Some("fixer"));
        assert_eq!(of_lease("emulator"), None);
    }

    #[test]
    fn a_vacant_role_says_how_to_fill_it_as_the_mocks_do() {
        let vacant = Vacant {
            seat: Seat {
                role: "fixer".into(),
                repository: "monorepo".into(),
                holder: None,
                last: Some(holder()),
                waiting: 1,
                wakes_on: Vec::new(),
                woke_today: 0,
            },
            reply_to: None,
        };
        assert_eq!(vacant.title(), "Nobody's at fixer's desk in monorepo");
        assert_eq!(vacant.command(), "zirc desk take fixer");
        assert_eq!(
            vacant.footer(Some("Henrik's MacBook")),
            "Last at the desk: main-fix (Claude Code) on Henrik's MacBook; the next session \
             there can ask it. Nobody else is told."
        );
        assert_eq!(vacant.seat.status("x"), "Empty, in monorepo");
        assert_eq!(Vacant::of(&vacant.event()), Some(vacant));
        assert_eq!(waiting("fixer"), "Waiting: nobody's at fixer's desk");
    }

    #[test]
    fn a_held_seat_names_its_holder() {
        let seat = Seat {
            role: "fixer".into(),
            repository: "monorepo".into(),
            holder: Some(holder()),
            last: None,
            waiting: 0,
            wakes_on: Vec::new(),
            woke_today: 0,
        };
        assert_eq!(
            seat.status("Henrik's MacBook"),
            "main-fix at the desk, on Henrik's MacBook"
        );
        assert_eq!(
            seat.member_line("Henrik's MacBook"),
            "main-fix · Henrik's MacBook"
        );
        let change = SeatChange {
            role: "fixer".into(),
            repository: "monorepo".into(),
            holder: holder(),
            took: true,
        };
        assert_eq!(
            change.words_with(Some("Henrik's")),
            "main-fix (Henrik's) sat at fixer's desk in monorepo"
        );
        assert_eq!(SeatChange::of(&change.event()), Some(change));
    }

    fn came(what: What, by: By, from: Option<&str>, text: &str, at: u64) -> Came {
        Came {
            woke: Woke {
                from: from.map(str::to_owned),
                ..Woke::new(what, by)
            },
            text: text.to_owned(),
            at,
        }
    }

    #[test]
    fn a_handover_says_what_its_coworker_was_on_what_woke_it_and_what_waits() {
        let handover = Handover {
            coworker: "john".into(),
            left: Some("the login test waits on #2113; land it once that's in".into()),
            doing: Some("taking: fix the flaky login test".into()),
            recent: vec![came(
                What::Wrote,
                By::Person,
                Some("Raj"),
                "the login\npage 500s",
                10_000 - 600,
            )],
            waiting: vec![came(
                What::Wrote,
                By::Person,
                Some("Andre"),
                "",
                10_000 - 30,
            )],
        };
        assert_eq!(
            handover.lines(10_000),
            [
                "the last session at john left you: the login test waits on #2113; land it \
                 once that's in",
                "john was on: taking: fix the flaky login test",
                "what woke john lately:",
                "  10 min ago, Raj wrote to it: the login page 500s",
                "unfinished work and messages for john:",
                "  just now, Andre wrote to it",
            ]
        );
        assert!(Handover::default().lines(1).is_empty());
        assert!(Handover::default().is_empty());
    }

    #[test]
    fn a_handover_note_is_read_back_from_its_line() {
        assert_eq!(handover("  land #2113 next "), "handover: land #2113 next");
        assert_eq!(
            handed_over("Handover: land #2113 next"),
            Some("land #2113 next")
        );
        assert_eq!(handed_over("taking: the login test"), None);
    }

    #[test]
    fn how_long_ago_is_said_in_the_largest_whole_unit() {
        assert_eq!(ago(59), "just now");
        assert_eq!(ago(61), "1 min ago");
        assert_eq!(ago(3 * 3600 + 5), "3 h ago");
        assert_eq!(ago(90_000), "a day ago");
        assert_eq!(ago(3 * 86_400), "3 days ago");
    }
}
