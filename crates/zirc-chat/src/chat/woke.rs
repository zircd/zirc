//! What agents do, as every app draws it ([`zirc_proto::woke`]; the user's decisions, 23
//! and 24 Nov 2026): a wake as one line in the agent's own conversation, `main-fix woke: build 612
//! failed on main`, with an edge in its tone's colour; an overlap two agents settled as its
//! sender's card in the agents' room ([`Chat::settled_card`]); and, once for each person, a
//! note under their first of each that says what it is, put away with Got it in any of their
//! apps ([`zirc_proto::onboarding::Note`]). A wake and a note are a [`Callout`] on their
//! line: apps draw its shape ([`super::RowShape`]) and decide nothing about it.
//!
//! A wake's line names whoever did it as this reader knows them, and adds what they said
//! only when this reader has the line that woke it: nothing reaches anyone here that they
//! couldn't read already.

use std::collections::HashSet;

use serde::Serialize;
use ts_rs::TS;
use zirc_proto::onboarding::Note;
use zirc_proto::woke::{self, By, Settled, Side, What, Woke};
use zirc_proto::{Event, ci};

use super::conversation::{Entry, EntryKind};
use super::flat::RichSpan;
use super::rich::Span;
use super::{Chat, strip_formatting};

/// A settled overlap's card's mark, first on its head in the agents' tone: two arrows
/// passing.
pub const SETTLED_MARK: &str = "⇆";

/// A just-kept gotcha's card's mark, first on its head in the agents' tone: a pencil, as
/// something noted.
pub const LEARNT_MARK: &str = "✎";

/// The most of what someone said that a wake's line quotes, in characters.
pub const EXCERPT: usize = 80;

/// What a wake's line or a one-time note draws, as its row's shape says
/// ([`super::RowShape::Woke`], [`super::RowShape::Once`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct Callout {
    /// What it starts with, in bold: `main-fix woke:`, `Overlap settled`, `This is a wake.`
    pub label: String,
    /// What follows the label: words, with agents' names in bold and files in monospace.
    pub spans: Vec<RichSpan>,
    /// The theme role its edge, or its icon, is drawn in ([`zirc_proto::woke::Tone::role`]):
    /// `error`, `ok`, `warning`, `agent` or `muted`.
    pub tone: String,
    /// For a one-time note, what its button says: `Got it`.
    pub button: Option<String>,
    /// What its button does, for the app to hand back to the core: for a one-time note,
    /// which it is, as zirc.dev names it (`first_wake`), which [`Chat::see_note`] marks seen.
    pub action: Option<String>,
    /// A command to run, in a monospace box of its own with a Copy button
    /// ([`super::COPY`]), after its words: an empty desk's `zirc desk take fixer`.
    pub command: Option<String>,
    /// Words under [`Callout::command`]'s box, muted: who held the role last.
    pub footer: Option<String>,
    /// Whether its label heads its box, on a line of its own over its words (a settled
    /// overlap, getting started's prompt, a vacant role's card), decided here for every app;
    /// else it leads its words, in bold, as [`Callout::drawn`] has it (a wake, a one-time note).
    pub heads: bool,
}

impl Callout {
    /// It as one run of words to draw: its label in bold, a space, then what follows it.
    #[must_use]
    pub fn drawn(&self) -> Vec<RichSpan> {
        [bold(self.label.clone()), text(" ")]
            .into_iter()
            .chain(self.spans.iter().cloned())
            .collect()
    }

    /// What it says, whole, as one line: `main-fix woke: build 612 failed on main`.
    #[must_use]
    pub fn said(&self) -> String {
        let words: String = self.spans.iter().map(|span| span.text.as_str()).collect();
        [
            Some(format!("{} {words}", self.label)),
            self.command.clone(),
            self.footer.clone(),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ")
    }
}

/// What a line about a wake says first, before what woke it: `Woke · CI · new warning`.
pub const WOKE: &str = zirc_proto::woke::WOKE_START;

/// What a wake's card opens, its source (the user's choice, 1 Dec 2026): the line that
/// woke its coworker where it was said, or the build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct WakeOpens {
    /// What its link says, at the card's end: `Open in #agents`, `Build 12,506`.
    pub label: String,
    /// The conversation it opens, `#agents`; `None` for a build.
    pub conversation: Option<String>,
    /// The line there to show, by its id on the server.
    pub line: Option<String>,
    /// The build it opens, by number: `12506`.
    pub build: Option<String>,
}

pub(super) fn text(words: impl Into<String>) -> RichSpan {
    Span {
        text: words.into(),
        ..Span::default()
    }
    .into()
}

fn bold(words: impl Into<String>) -> RichSpan {
    Span {
        text: words.into(),
        bold: true,
        ..Span::default()
    }
    .into()
}

/// What `entry` says, when it's a wake's line.
#[must_use]
pub fn woke_of(entry: &Entry) -> Option<Woke> {
    match &entry.kind {
        EntryKind::Zirc(message) => Woke::of(&message.event),
        _ => None,
    }
}

/// What `entry` says, when it's a coworker's line on an incident
/// ([`zirc_proto::incident::Outcome`]), with the line.
#[must_use]
pub fn outcome_of(entry: &Entry) -> Option<(zirc_proto::incident::Outcome, String)> {
    match &entry.kind {
        EntryKind::Zirc(message) => zirc_proto::incident::Outcome::of(&message.event),
        _ => None,
    }
}

/// The paths and words of the gotcha `entry` says was just kept, when it's such a line.
#[must_use]
pub fn learnt_of(entry: &Entry) -> Option<(Vec<String>, String)> {
    match &entry.kind {
        EntryKind::Zirc(message) => zirc_proto::gotchas::learnt(&message.event),
        _ => None,
    }
}

/// What `entry` says, when it's a settled overlap's line.
#[must_use]
pub fn settled_of(entry: &Entry) -> Option<Settled> {
    match &entry.kind {
        EntryKind::Zirc(message) => Settled::of(&message.event),
        _ => None,
    }
}

/// The id a note goes by on zirc.dev: `first_wake`.
fn note_id(note: Note) -> String {
    match serde_json::to_value(note) {
        Ok(serde_json::Value::String(id)) => id,
        _ => String::new(),
    }
}

impl Chat {
    /// Whoever a wake was by, as we know them: a person by their name, `you` for us; an
    /// agent session by what it's called, its owner's first when it isn't ours. `None` for
    /// CI and zirc, and for someone the wake doesn't name.
    pub(super) fn woke_who(&self, woke: &Woke) -> Option<String> {
        let from = woke.from.as_deref()?;
        match woke.by {
            By::Person => Some(self.owner_name(from)),
            By::Agent => Some(self.side_name(from, woke.session.as_deref())),
            By::Ci | By::Zirc => None,
        }
    }

    /// The agent `session` on the machine `nick` as a line names it: what its row calls it,
    /// `drop the old replay path`, `Andre Williams's Claude Code`; the machine's agents as a
    /// whole, `Henrik Sandberg's agent`, with no session.
    fn side_name(&self, nick: &str, session: Option<&str>) -> String {
        let owner = self.whose(nick).map(|(owner, _)| owner);
        let theirs = owner
            .as_deref()
            .filter(|owner| !owner.eq_ignore_ascii_case(self.me()))
            .map(|owner| self.owner_name(owner));
        match (session, theirs) {
            // One name per actor, its row's (the user's choice, 6 Dec 2026): a session at no
            // desk with no title already says whose it is, `Andre Williams's Claude Code`, so
            // whose it is goes before no session's name.
            (Some(session), _) => self.session_label(session),
            (None, Some(owner)) => super::agent_name(None, &owner, None).0,
            (None, None) => super::agent_name(None, super::YOU, None).0,
        }
    }

    /// What the line that woke it adds to a wake's words, when we have that line: what
    /// someone said in a channel, its first line cut to [`EXCERPT`]; for CI's, the targets
    /// that failed. Nothing for what was sent directly, which is the line above it for
    /// whoever may read it.
    fn woke_detail(&self, woke: &Woke) -> Option<String> {
        let entry = self
            .conversation(woke.channel.as_deref()?)?
            .entries
            .iter()
            .rev()
            .find(|entry| entry.id.is_some() && entry.id == woke.line)?;
        match (&entry.kind, woke.what) {
            (EntryKind::Zirc(message), What::Build) => {
                let Event::Custom { data, .. } = &message.event else {
                    return None;
                };
                let failed: Vec<String> = ci::Data::of(data)
                    .failed
                    .into_iter()
                    .map(|failed| failed.target)
                    .collect();
                (!failed.is_empty()).then(|| zirc_proto::clip(&failed.join(", "), EXCERPT))
            }
            (kind, What::Mentioned | What::Replied | What::Posted) => {
                let said = match kind {
                    EntryKind::Message(said) | EntryKind::Notice(said) => said.as_str(),
                    EntryKind::Zirc(message) => match &message.event {
                        Event::Text { body } => body.as_str(),
                        _ => return None,
                    },
                    _ => return None,
                };
                let line = strip_formatting(said.lines().next()?.trim());
                (!line.is_empty()).then(|| zirc_proto::clip(&line, EXCERPT))
            }
            _ => None,
        }
    }

    /// A wake's words after its heading, as we read them in the conversation called
    /// `here`: `Rajesh Iyer replied in #agents: the old listener lingers 200 ms`. In the chat
    /// it was caused in, which it needn't name: `Rajesh Iyer replied: …`.
    #[must_use]
    pub fn woke_words(&self, woke: &Woke, here: &str) -> String {
        let named = if woke.in_its_chat(here) {
            &Woke {
                channel: None,
                ..woke.clone()
            }
        } else {
            woke
        };
        let words = named.words(self.woke_who(woke).as_deref());
        match self.woke_detail(woke) {
            Some(detail) => format!("{words}: {detail}"),
            None => words,
        }
    }

    /// The agent `session` on the machine `nick` as its wakes name it: a session that holds
    /// a role is called by it, as its row and header say, so a heading doesn't say it twice:
    /// `John woke:` (the user's choice, 26 Nov 2026), the coworker by the name it's shown by,
    /// never its nick (the journeys, 1 Dec 2026: "woke john").
    pub(super) fn woke_agent(&self, nick: &str, session: &str) -> String {
        self.role_held(nick, session).map_or_else(
            || self.side_name(nick, Some(session)),
            |role| self.coworker_name(&role),
        )
    }

    /// What a wake's line draws, said by the agent `session` on the machine `nick`, in the
    /// conversation called `here`: who woke, and why, in bold ([`Woke::heading`]), then what.
    #[must_use]
    pub fn woke_callout(&self, woke: &Woke, nick: &str, session: &str, here: &str) -> Callout {
        let agent = self.woke_agent(nick, session);
        Callout {
            label: woke.heading(&agent),
            spans: vec![text(self.woke_words(woke, here))],
            tone: woke.tone().role().to_owned(),
            button: None,
            action: None,
            command: None,
            footer: None,
            heads: false,
        }
    }

    /// What heads a wake's card in a coworker's own conversation, read in the conversation
    /// called `here`: its kind in its chip ([`Woke::kind_label`]), the thing itself as its
    /// title (the question's words, quoted, where the line that woke it is here to read; else
    /// what happened), under it who and where, or the files it's about, and what it opens.
    pub(super) fn wake_head(
        &self,
        woke: &Woke,
        here: &str,
    ) -> (zirc_proto::incident::Head, Option<WakeOpens>) {
        let named = if woke.in_its_chat(here) {
            &Woke {
                channel: None,
                ..woke.clone()
            }
        } else {
            woke
        };
        let words = zirc_proto::capitalised(&named.words(self.woke_who(woke).as_deref()));
        let detail = self.woke_detail(woke);
        let quoted = matches!(woke.kind_label(), "QUESTION") && detail.is_some();
        let (title, detail) = match (detail, woke.excerpt.as_deref()) {
            (Some(said), _) if quoted => (format!("\u{201c}{said}\u{201d}"), Some(words)),
            // A webhook from a tool zirc doesn't know, by what it sent.
            (_, Some(excerpt)) if woke.what == What::Webhook => (
                format!("\u{201c}{excerpt}\u{201d}"),
                Some(zirc_proto::inbound::WEBHOOK_FROM.to_owned()),
            ),
            (detail, _) => (words, detail),
        };
        // An overlap's or a landing's files under it: `lines.rs, preview.rs and 2 more`.
        let detail = woke.files_said().or(detail);
        let opens = match (&woke.build, &woke.channel, &woke.line) {
            (Some(build), ..) => Some(WakeOpens {
                label: format!("Build {build}"),
                conversation: None,
                line: None,
                build: Some(build.clone()),
            }),
            (None, Some(channel), line) if !woke.in_its_chat(here) => Some(WakeOpens {
                label: format!("Open in {channel}"),
                conversation: Some(channel.clone()),
                line: line.clone(),
                build: None,
            }),
            _ => None,
        };
        let head = zirc_proto::incident::Head {
            source: woke.kind_label().to_owned(),
            tone: woke.tone(),
            title: zirc_proto::clip(&title, zirc_proto::incident::TITLE_MAX),
            detail: detail
                .map(|detail| zirc_proto::clip(&detail, zirc_proto::incident::DETAIL_MAX)),
            reference: None,
            facts: zirc_proto::incident::Facts::default(),
        };
        (head, opens)
    }

    /// A settled overlap's side as its card names it: its row's name, as every line's
    /// ([`Chat::session_label_in`]); what its machine said it's called while we've heard
    /// nothing of the session ourselves, never its machine.
    fn settled_side(&self, called: &super::Called, side: &Side) -> String {
        match &side.name {
            Some(said) if !self.session_names.contains_key(&side.session) => said.clone(),
            _ => self.session_label_in(called, &side.session, Some(&side.machine)),
        }
    }

    /// A settled overlap as its sender's card, in the sender's run (the user's choices, 5
    /// Dec 2026, mock "Room rhythm", A, and 7 Dec 2026): `⇆ Overlap settled` in the agents'
    /// tone and `with` the other session, on the soft card ground; one line of what was
    /// agreed, the repository after it once the agents' room has heard more than one; then
    /// its files, listed while too few to fold ([`zirc_proto::fold::FOLD_AT_LEAST`]), else
    /// behind `6 files`, open as `opened` says of its key. `said_by` is who said it, `(machine,
    /// session)`; `called` names each side as every line does.
    pub(super) fn settled_card(
        &self,
        settled: &Settled,
        said_by: (&str, &str),
        key: &str,
        repo: Option<&str>,
        called: &super::Called,
        opened: &dyn Fn(&str) -> bool,
    ) -> super::EventCard {
        use super::event_card::{CardFold, CardLine, CardLook, CardPart, CardState, CardStyle};
        let other = if settled.first.is(said_by.0, said_by.1) {
            &settled.second
        } else {
            &settled.first
        };
        let name = |side: &Side| self.settled_side(called, side);
        let with = name(other);
        let mut agreed = settled.agreed(&name(&settled.first), &name(&settled.second));
        let several = self.presence.repositories(zirc_proto::AGENTS_CHANNEL) > 1;
        if let Some(repo) = repo.filter(|_| several) {
            agreed = format!("{agreed} In {repo}.");
        }
        let mut lines = vec![CardLine::of(vec![CardPart::new(
            agreed.clone(),
            CardStyle::Body,
        )])];
        let folds = zirc_proto::fold::folds(settled.paths.len());
        let fold = folds.then(|| {
            let key = format!("{key}:files");
            CardFold {
                lead: String::new(),
                label: super::more::hidden_words(settled.paths.len(), "file", "files"),
                open: opened(&key),
                key,
                items: settled.paths.clone(),
            }
        });
        if !folds {
            lines.extend(
                (settled.paths.iter())
                    .map(|path| CardLine::of(vec![CardPart::new(path.clone(), CardStyle::Mono)])),
            );
        }
        let label = format!(
            "{} {} {with}. {agreed} {}",
            woke::SETTLED_LABEL,
            woke::SETTLED_WITH,
            settled.files()
        );
        super::EventCard {
            key: key.to_owned(),
            look: CardLook::soft(),
            state: Some(CardState {
                mark: Some(SETTLED_MARK.to_owned()),
                words: woke::SETTLED_LABEL.to_owned(),
                tone: woke::Tone::Agent.role().to_owned(),
                aside: None,
            }),
            state_apart: false,
            lead: Some(format!("{} {with}", woke::SETTLED_WITH)),
            lines,
            fold,
            label,
            ..super::EventCard::default()
        }
    }

    /// A gotcha just kept as its sender's card, in the sender's run (the user's choice, 8
    /// Dec 2026: "a soft card"): `✎ Learnt` in the agents' tone on the soft card ground, the
    /// lesson, then its paths, listed while too few to fold
    /// ([`zirc_proto::fold::FOLD_AT_LEAST`]), else behind `6 paths`, open as `opened` says
    /// of its key.
    pub(super) fn learnt_card(
        paths: &[String],
        text: &str,
        key: &str,
        opened: &dyn Fn(&str) -> bool,
    ) -> super::EventCard {
        use super::event_card::{CardFold, CardLine, CardLook, CardPart, CardState, CardStyle};
        let mut lines = vec![CardLine::of(vec![CardPart::new(
            text.to_owned(),
            CardStyle::Body,
        )])];
        let folds = zirc_proto::fold::folds(paths.len());
        let fold = folds.then(|| {
            let key = format!("{key}:paths");
            CardFold {
                lead: String::new(),
                label: super::more::hidden_words(paths.len(), "path", "paths"),
                open: opened(&key),
                key,
                items: paths.to_vec(),
            }
        });
        if !folds {
            lines.extend(
                (paths.iter())
                    .map(|path| CardLine::of(vec![CardPart::new(path.clone(), CardStyle::Mono)])),
            );
        }
        let label = format!(
            "{}. {text} {}",
            zirc_proto::gotchas::LEARNT_LABEL,
            paths.join(", ")
        );
        super::EventCard {
            key: key.to_owned(),
            look: CardLook::soft(),
            state: Some(CardState {
                mark: Some(LEARNT_MARK.to_owned()),
                words: zirc_proto::gotchas::LEARNT_LABEL.to_owned(),
                tone: woke::Tone::Agent.role().to_owned(),
                aside: None,
            }),
            state_apart: false,
            lines,
            fold,
            label,
            ..super::EventCard::default()
        }
    }

    /// Whether a settled overlap names one of our own agents.
    #[must_use]
    pub fn settled_ours(&self, settled: &Settled) -> bool {
        self.ours(&settled.first.machine) || self.ours(&settled.second.machine)
    }

    /// Takes the one-time notes our person has seen, as zirc.dev says
    /// ([`zirc_proto::onboarding::NOTES_PATH`]): until an app says, none is shown, as one
    /// seen on another device would show again. Whether it changed what shows.
    pub fn set_notes_seen(&mut self, seen: impl IntoIterator<Item = Note>) -> bool {
        let seen: HashSet<Note> = seen
            .into_iter()
            .chain(self.notes_seen.iter().flatten().copied())
            .collect();
        let changed = self.notes_seen.as_ref() != Some(&seen);
        self.notes_seen = Some(seen);
        changed
    }

    /// Marks the note called `note` (`first_wake`) seen, as its Got it does: it's gone here
    /// at once. Returns the note for the app to tell zirc.dev (`POST`
    /// [`zirc_proto::onboarding::NOTES_PATH`]), so it's gone in the person's other apps
    /// too; `None` when it names no note or was seen already.
    pub fn see_note(&mut self, note: &str) -> Option<Note> {
        let note = Note::ALL
            .into_iter()
            .find(|known| note_id(*known) == note)?;
        self.notes_seen
            .get_or_insert_with(HashSet::new)
            .insert(note)
            .then_some(note)
    }

    /// Whether `note` is still to show: an app said which were seen, and it isn't one.
    #[must_use]
    pub fn note_unseen(&self, note: Note) -> bool {
        self.notes_seen
            .as_ref()
            .is_some_and(|seen| !seen.contains(&note))
    }

    /// The first-wake note over the first wake an agent's page lists, `why` it woke, of the
    /// agent `session` on the machine `nick`, when that's one of our own agents and we
    /// haven't seen the note (the user's choice, 3 Dec 2026: "Move it to the first wake
    /// listed", once wake lines went).
    #[must_use]
    pub fn first_wake_note(&self, nick: &str, session: &str, why: &str) -> Option<Callout> {
        if !self.ours(nick) || !self.note_unseen(Note::FirstWake) {
            return None;
        }
        Some(once(Note::FirstWake, &self.session_label(session), why))
    }

    /// The first-overlap note under `settled`, the newest settled overlap's line naming one
    /// of our agents, when we haven't seen the note.
    #[must_use]
    pub fn first_overlap_note(&self, settled: &Settled) -> Option<Callout> {
        (self.settled_ours(settled) && self.note_unseen(Note::FirstOverlap))
            .then(|| once(Note::FirstOverlap, "", ""))
    }
}

/// A one-time note's callout.
fn once(note: Note, agent: &str, what: &str) -> Callout {
    let (title, body) = woke::note_words(note, agent, what);
    // The agent's name in bold and kept whole on its line, as callouts name agents (design
    // review, 3 Dec 2026: "retry-banner" broke at its hyphen, unbolded).
    let spans = match body.split_once(agent).filter(|_| !agent.is_empty()) {
        Some((before, after)) => vec![
            text(before),
            bold(super::rich::kept_whole(agent)),
            text(after),
        ],
        None => vec![text(body)],
    };
    Callout {
        label: title.to_owned(),
        spans,
        tone: woke::Tone::Quiet.role().to_owned(),
        button: Some(woke::GOT_IT.to_owned()),
        action: Some(note_id(note)),
        command: None,
        footer: None,
        heads: false,
    }
}

#[cfg(test)]
mod tests {
    use zirc_proto::Message;

    use super::*;
    use crate::chat::RowShape;
    use crate::chat::lines::Line;
    use crate::chat::lines::tests::{at, chat, feed, named, utc, zirc};

    const AGENTS: &str = zirc_proto::AGENTS_CHANNEL;
    const OURS: &str = "me-mbp/cc-1";

    /// What woke our agent in [`woken_in`]: alice's reply in `room`.
    fn reply_in(room: &str) -> Woke {
        Woke {
            from: Some("alice".into()),
            channel: Some(room.into()),
            line: Some("p1".into()),
            ..Woke::new(What::Replied, By::Person)
        }
    }

    /// `chat()`, in the agents' room with our machine, where alice said something to our
    /// agent `checkout` (`cc-1`) in `room`, which woke it, said in `said_in` (where its chat
    /// is, as zircd says it now, or the agents' room, as an older zircd says every wake),
    /// and it answered in the agents' room.
    fn woken_in(room: &str, said_in: &str) -> Chat {
        let mut chat = chat();
        feed(&mut chat, &[":me!u@h JOIN #agents"]);
        let said = format!(":alice!u@h PRIVMSG {room} :the old listener lingers 200 ms");
        let answer = Event::Text {
            body: "binding port 0 instead".into(),
        };
        feed(
            &mut chat,
            &[
                &at("10:00:00", Some("p1"), &said),
                &at(
                    "10:00:01",
                    Some("w1"),
                    &ours(said_in, &reply_in(room).event()),
                ),
                &at("10:00:30", Some("a1"), &ours(AGENTS, &answer)),
            ],
        );
        chat
    }

    /// Alice's reply in the agents' room woke our agent, said there.
    fn woken() -> Chat {
        woken_in(AGENTS, AGENTS)
    }

    /// `event` from our agent `checkout` in `room`, as a line to feed.
    fn ours(room: &str, event: &Event) -> String {
        zirc("me-mbp", room, &named("cc-1", "checkout", event.clone()))
    }

    /// Adds `settled`, said by `session` on `nick`, to the agents' room: straight in, as
    /// its event is longer than the one line a fed message gets here.
    fn settle(chat: &mut Chat, time: &str, (nick, session): (&str, &str), settled: &Settled) {
        let at = chat.position(AGENTS).unwrap();
        let mut entry = chat.conversations[at].entries[0].clone();
        entry.time = format!("2026-10-30T{time}Z").parse().unwrap();
        entry.id = Some(format!("s{time}"));
        entry.from = nick.into();
        entry.kind = EntryKind::Zirc(Message::new(session, settled.event()));
        chat.conversations[at].entries.push(entry);
    }

    #[test]
    fn a_wakes_edge_is_its_outcome_or_whose_doing_it_was() {
        let chat = woken();
        let failed = Woke {
            build: Some("612".into()),
            state: Some(zirc_proto::card::State::Failed),
            ..Woke::new(What::Build, By::Ci)
        };
        let ours = |woke: &Woke| chat.woke_callout(woke, "me-mbp", "cc-1", OURS);
        assert_eq!(ours(&failed).tone, "error");
        assert_eq!(ours(&failed).said(), "Your session woke: build 612 failed");
        let as_fixer = Woke {
            role: Some("fixer".into()),
            ..failed
        };
        assert_eq!(
            ours(&as_fixer).said(),
            "Your session woke as fixer: build 612 failed"
        );
        let asked = Woke {
            from: Some("me-mbp".into()),
            session: Some("cc-1".into()),
            ..Woke::new(What::Asked, By::Agent)
        };
        assert_eq!(chat.woke_words(&asked, OURS), "Your session asked it");
        assert_eq!(ours(&asked).tone, "agent");
        let wrote = Woke {
            from: Some("me".into()),
            ..Woke::new(What::Wrote, By::Person)
        };
        assert_eq!(chat.woke_words(&wrote, OURS), "you wrote to it");
    }

    fn settled() -> Settled {
        let side = |machine: &str, session: &str, name: &str| Side {
            machine: machine.into(),
            session: session.into(),
            name: Some(name.into()),
        };
        Settled {
            first: side("bob-mbp", "cc-2", "tls-rotation"),
            second: side("me-mbp", "cc-1", "checkout"),
            paths: vec!["server/src/config.rs".into()],
            same_lines: false,
            agreed: zirc_proto::woke::Agreed::Order,
        }
    }

    #[test]
    fn a_settled_overlap_names_both_agents_and_is_in_each_ones_conversation() {
        let mut chat = woken();
        settle(&mut chat, "10:05:00", ("me-mbp", "cc-1"), &settled());
        for agent in [OURS, "bob-mbp/cc-2"] {
            let activity = chat.agent_activity(agent);
            let said = activity
                .iter()
                .filter(|line| settled_of(&line.entry).is_some());
            assert_eq!(said.count(), 1, "{agent}");
        }
    }

    #[test]
    fn the_first_wakes_note_shows_once_an_app_says_its_unseen_and_goes_with_got_it() {
        let mut chat = woken();
        assert_eq!(
            chat.first_wake_note("me-mbp", "cc-1", "Named in a post"),
            None
        );
        assert!(chat.set_notes_seen([Note::FirstOverlap]));
        // A teammate's agent's wake isn't our first.
        assert_eq!(
            chat.first_wake_note("bob-mbp", "cc-2", "Named in a post"),
            None
        );
        let note = chat
            .first_wake_note("me-mbp", "cc-1", "Named in a post")
            .expect("the note");
        assert!(
            note.said().starts_with(
                "This is a wake. Named in a post, so Zirc woke Your\u{a0}session: no polling"
            ),
            "{}",
            note.said()
        );
        // The agent's name in bold, kept whole (design review, 3 Dec 2026).
        let named: Vec<&str> = note
            .spans
            .iter()
            .filter(|span| span.bold)
            .map(|span| span.text.as_str())
            .collect();
        assert_eq!(named, ["Your\u{a0}session"]);
        assert_eq!(note.button.as_deref(), Some("Got it"));
        assert_eq!(
            chat.see_note(note.action.as_deref().unwrap()),
            Some(Note::FirstWake)
        );
        assert_eq!(
            chat.first_wake_note("me-mbp", "cc-1", "Named in a post"),
            None
        );
        assert_eq!(chat.see_note("first_wake"), None);
    }

    #[test]
    fn the_first_overlaps_note_is_for_one_that_names_our_agent() {
        let mut chat = woken();
        chat.set_notes_seen([]);
        let theirs = Settled {
            second: settled().first,
            first: Side {
                machine: "bob-mbp".into(),
                session: "cc-3".into(),
                name: None,
            },
            ..settled()
        };
        assert_eq!(chat.first_overlap_note(&theirs), None);
        let note = chat.first_overlap_note(&settled()).expect("the note");
        assert!(
            note.said()
                .starts_with("Your first overlap. Zirc saw two sessions")
        );
        assert_eq!(chat.see_note("first_overlap"), Some(Note::FirstOverlap));
        assert_eq!(chat.first_overlap_note(&settled()), None);
    }

    /// The lines of `lines` that carry a settled overlap's card.
    fn settled_cards(lines: &[Line]) -> Vec<&Line> {
        lines
            .iter()
            .filter(|line| {
                line.card.as_ref().is_some_and(|card| {
                    card.state
                        .as_ref()
                        .is_some_and(|state| state.mark.as_deref() == Some(SETTLED_MARK))
                })
            })
            .collect()
    }

    #[test]
    fn a_gotcha_just_kept_is_its_senders_soft_card_and_no_unread() {
        let mut chat = woken();
        let paths = vec!["web/src/".to_owned(), "ops/land.sh".to_owned()];
        let lesson = "A landing waits on the lease: take it first.";
        feed(
            &mut chat,
            &[&ours(
                AGENTS,
                &zirc_proto::gotchas::learnt_event(&paths, lesson),
            )],
        );
        let room = chat.lines(AGENTS, utc(), false);
        let card = room
            .iter()
            .filter_map(|line| line.card.as_ref())
            .find(|card| {
                (card.state.as_ref())
                    .is_some_and(|state| state.mark.as_deref() == Some(LEARNT_MARK))
            })
            .expect("the card");
        let state = card.state.as_ref().unwrap();
        assert_eq!(
            (state.words.as_str(), state.tone.as_str()),
            ("Learnt", "agent")
        );
        assert_eq!(card.look, crate::chat::event_card::CardLook::soft());
        // The lesson, then its two paths, listed: too few to fold.
        assert_eq!(card_words(card), [lesson, "web/src/", "ops/land.sh"]);
        assert_eq!(card.fold, None);
        let at = chat.position(AGENTS).unwrap();
        let said = chat.conversations[at].entries.last().unwrap();
        assert!(learnt_of(said).is_some() && !said.counts("someone-else"));
    }

    /// A card's lines, each as its words.
    fn card_words(card: &crate::chat::EventCard) -> Vec<String> {
        card.lines
            .iter()
            .map(|line| line.parts.iter().map(|part| part.text.as_str()).collect())
            .collect()
    }

    #[test]
    fn a_settled_overlap_is_its_senders_card_in_the_room_and_each_agents_conversation() {
        let mut chat = woken();
        settle(&mut chat, "10:05:00", ("me-mbp", "cc-1"), &settled());
        let room = chat.lines(AGENTS, utc(), false);
        let [line] = settled_cards(&room)[..] else {
            panic!("one settled overlap: {room:#?}");
        };
        // In its sender's run, under its face, as any card is (the user's choice, 5 Dec 2026).
        assert_eq!(line.shape, RowShape::System);
        assert!(line.speaker.is_some());
        assert_eq!(line.callout, None);
        let card = line.card.as_ref().unwrap();
        let state = card.state.as_ref().unwrap();
        assert_eq!(
            (
                state.words.as_str(),
                state.tone.as_str(),
                card.lead.as_deref()
            ),
            ("Overlap settled", "agent", Some("with tls-rotation"))
        );
        assert_eq!(card.look, crate::chat::event_card::CardLook::soft());
        // What was agreed, then its one file, listed: too few to fold.
        assert_eq!(
            card_words(card),
            [
                "tls-rotation lands first; Your session rebases onto it. Different lines, no conflict.",
                "server/src/config.rs",
            ]
        );
        assert_eq!(card.fold, None);
        for agent in [OURS, "bob-mbp/cc-2"] {
            let lines = chat.agent_lines(agent, utc());
            assert_eq!(settled_cards(&lines).len(), 1, "{agent}");
        }
    }

    #[test]
    fn a_settled_overlaps_many_files_fold_and_a_pairs_newer_card_stands_for_its_older() {
        let mut chat = woken();
        settle(&mut chat, "10:05:00", ("me-mbp", "cc-1"), &settled());
        let more = Settled {
            paths: (1..=6).map(|n| format!("src/f{n}.rs")).collect(),
            ..settled()
        };
        // The other side says it this time: the same pair.
        settle(&mut chat, "10:09:00", ("bob-mbp", "cc-2"), &more);
        let room = chat.lines(AGENTS, utc(), false);
        let [line] = settled_cards(&room)[..] else {
            panic!("one card for the pair: {room:#?}");
        };
        assert_eq!(line.id.as_deref(), Some("s10:09:00"), "the newest");
        let card = line.card.as_ref().unwrap();
        // Said by tls-rotation's side, so it's with ours.
        assert_eq!(card.lead.as_deref(), Some("with Your session"));
        assert_eq!(card_words(card).len(), 1, "the files fold: {card:#?}");
        let fold = card.fold.as_ref().expect("6 files fold");
        assert_eq!((fold.label.as_str(), fold.open), ("6 files", false));
        assert_eq!(fold.items.len(), 6);
        chat.toggle_more(&fold.key, false);
        let room = chat.lines(AGENTS, utc(), false);
        let card = settled_cards(&room)[0].card.as_ref().unwrap();
        assert!(card.fold.as_ref().unwrap().open);
    }

    #[test]
    fn another_persons_untitled_session_is_named_once() {
        let mut chat = woken();
        let post = Message::new(
            "cc-a",
            Event::Text {
                body: "on it".into(),
            },
        );
        // Alice's machine, as its host says.
        let mut line = crate::presence::line_from("alice-mbp", AGENTS, &post).unwrap();
        line.source = Some(format!(
            "alice-mbp!u@{}",
            zirc_proto::names::machine_host("alice")
        ));
        feed(&mut chat, &[&line.to_string()]);
        let profiles: zirc_proto::profile::Profiles =
            serde_json::from_str(r#"{"alice": {"name": "Alice", "avatar": null}}"#).unwrap();
        chat.take_profiles(&profiles, "https://zirc.dev/");
        let named = chat.side_name("alice-mbp", Some("cc-a"));
        assert_eq!(named, chat.session_label("cc-a"));
        assert_eq!(named.matches("Alice's").count(), 1, "{named}");
    }
}
