//! What's waiting for the person's answer, in one place: the card every app pins at the top
//! of Messages, `WAITING FOR YOU · 2` ([`Chat::waiting_card`]). An outside reviewer running 14
//! agents found approvals scattered across conversations and the same thing asked twice, and
//! built a tracker of his own (22 Nov 2026).
//!
//! Two things wait (the user's choices, 24 Nov 2026):
//!
//! - an open request ([`zirc_proto::request`]) one of the person's own machines asked them in
//!   `#decisions`, as [`zirc_proto::request::waiting`] says: requests asking the same thing
//!   show once, and the answer goes to each;
//! - a question one of their own agents put to them directly (`zirc dm`): a conversation
//!   with an agent session whose newest line is the agent's and ends in a question mark. It
//!   leaves when they answer there, or the agent says something else.
//!
//! An item's buttons answer in place, as a reaction in `#decisions` does
//! ([`Chat::answer_waiting`]). An answer given isn't shown as taken: the item stays, saying
//! the answer was sent, until the requesting machine posts the request's card again as
//! answered. So nothing here reads as decided that a machine never heard.

use chrono::{DateTime, FixedOffset, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use zirc_proto::request::{self, Answer, Posted, Request, State};

use super::conversation::{Entry, EntryKind, agent};
use super::face::Face;
use super::list::SidebarSection;
use super::{Chat, Line};

/// What the card is called, said once for every app: its heading in capitals with the count
/// ([`WaitingCard::title`]), and the dashboard's panel as it is.
pub const WAITING_FOR_YOU: &str = "Waiting for you";

/// What an item's ⋯ button is called, over its menu ([`WaitingItem::menu`]).
pub const MORE_ANSWERS: &str = "More answers";

/// A request's line once answered yes or no, before the answer: `Answered yes`.
pub const ANSWERED: &str = "Answered";
/// Once a session took its own recommendation, nobody answering: `Taken as recommended: yes`.
pub const TAKEN_AS_RECOMMENDED: &str = "Taken as recommended";
/// Once the person asked to know more.
pub const ASKED_FOR_MORE: &str = "You asked for more";
/// Once the person left it to the session.
pub const LEFT_TO_IT: &str = "Left to the session";
/// While a yes to what can't be undone waits, before when it counts: `Yes counts at 14:05`.
pub const HELD: &str = "Yes counts at";
/// Once the session took it back unanswered.
pub const WITHDRAWN: &str = "Withdrawn";

/// A request as its line in a conversation draws it, a calm card (the design review's "observe
/// first", 30 Nov 2026): while it waits on the person, an amber `Asked you · 4m` mark; the
/// question whole; what yes and no do; a note, muted; once settled, how, muted, no amber. Its
/// one action opens the question ([`Chat::question`]), where Yes, No and the rest are: never
/// answered from the stream. Apps draw it in place of the line's card ([`super::Line::system`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct LineQuestion {
    /// The request's id: what [`Chat::question`] and [`Chat::answer_waiting`] take.
    pub key: String,
    /// While it waits on the person: `Asked you · 4m`, in the warning colour. `None` once it
    /// doesn't, or for a request put to someone else.
    pub asked: Option<String>,
    /// The question, whole.
    pub question: String,
    /// What each answer does, the recommended first ([`WaitingItem::does`]).
    pub does: Vec<WaitingDoes>,
    /// Under them, muted, while it waits on the person: that a yes can't be undone, that an
    /// answer was sent ([`WaitingItem::note`]).
    pub note: Option<String>,
    /// Once it doesn't wait: how it stood at last, muted: `Answered yes`, `Withdrawn`.
    pub settled: Option<String>,
}

impl LineQuestion {
    /// The question as the one card every app draws ([`super::EventCard`]): the asking fill
    /// and `Asked you · 4m` leading the question while it waits on the person, pressed to open
    /// it; what each answer does, its note muted; once settled, the soft fill, how it stood
    /// as its outcome.
    #[must_use]
    pub fn card(&self) -> super::EventCard {
        use super::event_card::{
            CardLine, CardLook, CardOutcome, CardPart, CardState, CardStyle, EventDoes,
        };
        let waiting = self.asked.is_some();
        let mut lines: Vec<CardLine> = self
            .does
            .iter()
            .map(|does| CardLine {
                glyph: None,
                parts: vec![
                    CardPart::new(&does.label, CardStyle::Strong),
                    CardPart::new(format!(" {}", does.text), CardStyle::Body),
                ],
            })
            .collect();
        lines.extend(self.note.iter().map(|note| CardLine {
            glyph: None,
            parts: vec![CardPart::new(note, CardStyle::Muted)],
        }));
        let label = [self.asked.as_deref(), Some(self.question.as_str())]
            .into_iter()
            .flatten()
            .chain(self.does.iter().map(|does| does.text.as_str()))
            .chain(self.note.as_deref())
            .chain(self.settled.as_deref())
            .collect::<Vec<_>>()
            .join(". ");
        super::EventCard {
            key: self.key.clone(),
            look: if waiting {
                CardLook::asking()
            } else {
                CardLook::soft()
            },
            state: self.asked.as_ref().map(|asked| CardState {
                mark: None,
                words: asked.clone(),
                tone: zirc_proto::woke::Tone::Person.role().to_owned(),
                aside: None,
            }),
            state_apart: true,
            lead: Some(self.question.clone()),
            lines,
            outcome: self.settled.as_ref().map(|settled| CardOutcome {
                speaker: None,
                state: None,
                text: settled.clone(),
            }),
            actions: Vec::new(),
            body: Vec::new(),
            more: None,
            progress: None,
            footer: Vec::new(),
            fold: None,
            opens: waiting.then(|| EventDoes::Question {
                key: self.key.clone(),
            }),
            label,
        }
    }
}

/// The card pinned at the top of Messages while something waits ([`Chat::waiting_card`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct WaitingCard {
    /// Its heading: `WAITING FOR YOU · 2`.
    pub title: String,
    /// What a screen reader calls it: `Waiting for you, 2`.
    pub label: String,
    /// What an item's ⋯ button is called, for a screen reader and its tooltip:
    /// [`MORE_ANSWERS`].
    pub more: String,
    /// What waits, the longest waiting first: never empty.
    pub items: Vec<WaitingItem>,
}

/// What an item of the card is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum WaitingKind {
    /// A yes or no an agent asked for (`zirc request`).
    Request,
    /// A question an agent put to the person directly (`zirc dm`).
    Question,
}

/// One thing waiting, as every app draws it: the agent's face and name, the question in
/// bold, what each answer does, a note, then its buttons in a row and a ⋯ menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct WaitingItem {
    /// What [`Chat::answer_waiting`] takes: a request's id, or the conversation of a question.
    pub key: String,
    /// What it is.
    pub kind: WaitingKind,
    /// The agent asking.
    pub face: Face,
    /// Who asks, small over the question: `tls-rotation`, or with the others asking the
    /// same, `tls-rotation · also asked by dispatcher`.
    pub agent: String,
    /// The question, in bold.
    pub question: String,
    /// What each answer does, the recommended first: `Yes` it's revoked, `No` it stays.
    /// Empty for a question.
    pub does: Vec<WaitingDoes>,
    /// A line under those, muted: that a yes can't be undone, when a held yes counts, that
    /// an answer was sent and isn't taken yet.
    pub note: Option<String>,
    /// Its buttons, in a row: Yes and No, Stop for a held yes, Reply for a question.
    pub buttons: Vec<WaitingButton>,
    /// What its ⋯ menu offers besides: Tell me more, Your call. Empty for a question.
    pub menu: Vec<WaitingButton>,
    /// The conversation pressing the item opens: `#decisions`, or the agent's.
    pub opens: String,
    /// The message there to open at ([`Chat::open_at`]), by the server's id.
    pub at: Option<String>,
}

/// What an answer does, as an item says under its question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct WaitingDoes {
    /// The answer, as its button says it: `Yes`.
    pub label: String,
    /// What it does.
    pub text: String,
}

/// What a button of an item does ([`Chat::answer_waiting`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum WaitingAction {
    /// Answers yes.
    Yes,
    /// Answers no.
    No,
    /// Asks the agent to say more, which it does under the request in `#decisions`.
    More,
    /// Leaves it to the agent.
    Yours,
    /// Stops a held yes before it counts: a no.
    Stop,
    /// Opens the agent's conversation to answer in: the app opens [`WaitingItem::opens`],
    /// and nothing is sent.
    Reply,
}

impl WaitingAction {
    /// What its button says.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Yes => "Yes",
            Self::No => "No",
            Self::More => "Tell me more",
            Self::Yours => "Your call",
            Self::Stop => "Stop",
            Self::Reply => "Reply",
        }
    }

    /// The answer it gives a request; none for [`Self::Reply`].
    fn answer(self) -> Option<Answer> {
        match self {
            Self::Yes => Some(Answer::Yes),
            Self::No | Self::Stop => Some(Answer::No),
            Self::More => Some(Answer::More),
            Self::Yours => Some(Answer::Yours),
            Self::Reply => None,
        }
    }
}

/// A button of an item, or an entry of its menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct WaitingButton {
    /// What it says: `Yes`.
    pub label: String,
    /// What pressing it does.
    pub action: WaitingAction,
    /// Whether it's the filled one: the answer the agent recommends, else yes.
    pub primary: bool,
    /// Whether the person gave this answer already and its machine hasn't taken it yet:
    /// drawn pressed.
    pub sent: bool,
}

impl WaitingButton {
    fn of(action: WaitingAction, primary: bool, sent: Option<Answer>) -> Self {
        Self {
            label: action.label().to_owned(),
            action,
            primary,
            sent: sent.is_some() && sent == action.answer(),
        }
    }
}

/// A waiting item with the session that asked it and when ([`Chat::waiting_asked`]).
pub(super) struct Asked {
    /// The asking session's machine, by its nick.
    pub(super) machine: String,
    /// The asking session's id.
    pub(super) session: String,
    /// When it asked.
    pub(super) at: DateTime<Utc>,
    /// The item, as Waiting for you draws it.
    pub(super) item: WaitingItem,
}

impl Chat {
    /// The card over the list while `tab` shows Messages, or both halves, its times on a
    /// clock `offset` from UTC, as [`Chat::lines`] has them: `None` while nothing waits, and
    /// over Channels, where no app draws it.
    #[must_use]
    pub fn waiting_card(
        &self,
        tab: Option<SidebarSection>,
        offset: FixedOffset,
    ) -> Option<WaitingCard> {
        if tab == Some(SidebarSection::Channels) {
            return None;
        }
        let items = self.waiting(offset);
        if items.is_empty() {
            return None;
        }
        Some(WaitingCard {
            title: format!("{} · {}", WAITING_FOR_YOU.to_uppercase(), items.len()),
            label: format!("{WAITING_FOR_YOU}, {}", items.len()),
            more: MORE_ANSWERS.to_owned(),
            items,
        })
    }

    /// `request` with the person it needs named as they show ([`Chat::shown_name`]), not by
    /// the handle their machine wrote into it: its card's note and its words read `Maya Chen
    /// answered yes …`, in every app, old requests too, as each carries whom it needs (`by`,
    /// whose account alone answers it).
    #[must_use]
    pub fn request_named(&self, request: Request) -> Request {
        Request {
            by: self.shown_name(&request.by),
            ..request
        }
    }

    /// What waits for the person's answer: their agents' open requests, then the questions
    /// their agents put to them directly, each the longest waiting first, times on a clock
    /// `offset` from UTC.
    #[must_use]
    pub fn waiting(&self, offset: FixedOffset) -> Vec<WaitingItem> {
        let _naming = self.naming();
        self.waiting_asked(offset)
            .into_iter()
            .map(|asked| asked.item)
            .collect()
    }

    /// [`Chat::waiting`], each with the session that asked and when: what the Office puts on
    /// the asking session's row ([`Chat::office`]).
    pub(super) fn waiting_asked(&self, offset: FixedOffset) -> Vec<Asked> {
        let mut asked: Vec<Asked> = request::waiting(self.requests_heard(), &self.me)
            .iter()
            .map(|waiting| {
                let entry = self
                    .conversation(request::CHANNEL)
                    .and_then(|c| c.entry(&waiting.msgid));
                Asked {
                    machine: entry.map(|e| e.from.clone()).unwrap_or_default(),
                    session: waiting.request.session.clone(),
                    at: entry.map_or_else(|| (self.clock)(), |e| e.time),
                    item: self.request_item(waiting, offset),
                }
            })
            .collect();
        asked.extend(self.questions());
        asked
    }

    /// The requests heard in `#decisions` from the person's own machines, oldest first: only
    /// what the server says one of their machines sent ([`Chat::ours`]), never a card
    /// anyone else posted in its likeness.
    fn requests_heard(&self) -> Vec<Posted> {
        let Some(decisions) = self.conversation(request::CHANNEL) else {
            return Vec::new();
        };
        decisions
            .entries
            .iter()
            .filter(|entry| self.ours(&entry.from))
            .filter_map(|entry| {
                let EntryKind::Zirc(message) = &entry.kind else {
                    return None;
                };
                Some(Posted {
                    msgid: entry.id.clone()?,
                    request: Request::of(&message.event)?,
                })
            })
            .collect()
    }

    /// The machine that asked the request whose first message is `msgid`.
    fn asker(&self, msgid: &str) -> Option<&str> {
        self.conversation(request::CHANNEL)?
            .entry(msgid)
            .map(|entry| entry.from.as_str())
    }

    /// The answer the person gave the request at `msgid` that its machine hasn't taken: their
    /// own reaction on it, while its card still says it's open.
    fn answer_sent(&self, msgid: &str) -> Option<Answer> {
        self.conversation(request::CHANNEL)?
            .reactions(msgid)
            .iter()
            .filter(|reaction| reaction.by(&self.me))
            .find_map(|reaction| request::answer_of(&reaction.emoji))
    }

    /// The request `request`, asked at `at`, as its line draws it ([`LineQuestion`]): as it
    /// stands now, its latest card heard, on a clock `offset` from UTC.
    pub(super) fn line_question(
        &self,
        request: &Request,
        at: DateTime<Utc>,
        offset: FixedOffset,
    ) -> LineQuestion {
        let now = self
            .requests_heard()
            .into_iter()
            .rev()
            .find(|posted| posted.request.id == request.id)
            .map_or_else(|| request.clone(), |posted| posted.request);
        let waiting = self
            .waiting(offset)
            .into_iter()
            .find(|item| item.key == now.id);
        LineQuestion {
            key: now.id.clone(),
            asked: waiting
                .as_ref()
                .map(|_| request::asked_you_when(&super::profile::ago_short(at, (self.clock)()))),
            question: now.question.clone(),
            does: does_of(&now),
            note: waiting.and_then(|item| item.note),
            settled: settled(&now.state, offset),
        }
    }

    /// The question waiting on the person whose key is `key`, as its asker's row opens it
    /// ([`super::OfficeQuestion`]): what a request's line opens ([`LineQuestion`]). `None`
    /// once it doesn't wait.
    #[must_use]
    pub fn question(&self, key: &str, offset: FixedOffset) -> Option<super::OfficeQuestion> {
        let office = self.office(offset);
        office
            .coworkers
            .into_iter()
            .filter_map(|card| card.question)
            .chain(
                office
                    .sessions
                    .into_iter()
                    .chain(office.sessions_folded)
                    .filter_map(|desk| desk.question),
            )
            .find(|question| question.item.key == key)
    }

    fn request_item(&self, waiting: &request::Waiting, offset: FixedOffset) -> WaitingItem {
        let asked = &waiting.request;
        let called = self.sessions_called();
        let machine = self.asker(&waiting.msgid).unwrap_or_default().to_owned();
        let row = self.session_row(&machine, &asked.session, machine.clone());
        let from = (!machine.is_empty()).then_some(machine.as_str());
        let mut agent = self.session_label_in(&called, &asked.session, from);
        if !waiting.also.is_empty() {
            let others: Vec<String> = waiting
                .also
                .iter()
                .map(|(other, _)| self.session_label_in(&called, &other.session, None))
                .collect();
            agent = format!("{agent} · also asked by {}", others.join(", "));
        }
        let no_first = asked.recommend == Some(Answer::No);
        // An answer sent counts as such only while the card says it's open: a held yes and a
        // "tell me more" are taken, and say so themselves.
        let sent = (asked.state == State::Open)
            .then(|| self.answer_sent(&waiting.msgid))
            .flatten();
        let irreversible =
            asked.irreversible || waiting.also.iter().any(|(other, _)| other.irreversible);
        let (note, buttons) = match &asked.state {
            State::Held { until, .. } => (
                Some(format!(
                    "Your yes counts at {} unless you stop it.",
                    clock(until, offset)
                )),
                vec![WaitingButton::of(WaitingAction::Stop, false, None)],
            ),
            state => {
                let note = match (state, sent) {
                    (State::Answered { .. }, _) => Some(format!(
                        "{ASKED_FOR_MORE}: {} answers in {}.",
                        self.session_label_in(&called, &asked.session, from),
                        request::CHANNEL
                    )),
                    (_, Some(answer)) => Some(format!(
                        "Your {} is sent: waiting for {machine} to take it.",
                        answer.said()
                    )),
                    (_, None) if irreversible => Some(format!(
                        "A yes can't be undone: it waits {}, which Stop ends.",
                        request::held_for()
                    )),
                    (State::Open, None) => self.recommends(waiting, offset),
                    _ => None,
                };
                let yes = WaitingButton::of(WaitingAction::Yes, !no_first, sent);
                let no = WaitingButton::of(WaitingAction::No, no_first, sent);
                (
                    note,
                    if no_first {
                        vec![no, yes]
                    } else {
                        vec![yes, no]
                    },
                )
            }
        };
        let mut menu = Vec::new();
        if matches!(asked.state, State::Open) {
            menu.push(WaitingButton::of(WaitingAction::More, false, sent));
        }
        if waiting.offers_yours() && !matches!(asked.state, State::Held { .. }) {
            menu.push(WaitingButton::of(WaitingAction::Yours, false, sent));
        }
        WaitingItem {
            key: asked.id.clone(),
            kind: WaitingKind::Request,
            // Whoever asks is drawn asking, here as on its desk; worked out here, as a
            // coworker's pose is read from this very list ([`Chat::role_pose`]).
            face: self
                .face_at_rest(&row.avatar)
                .posed(zirc_proto::characters::Pose::Asked),
            agent,
            question: asked.question.clone(),
            does: does_of(asked),
            note,
            buttons,
            menu,
            opens: request::CHANNEL.to_owned(),
            at: Some(waiting.msgid.clone()),
        }
    }

    /// The questions the person's own agents put to them directly and they haven't answered:
    /// each conversation with one of their agent sessions, still known to its machine, whose
    /// newest line is the agent's own words ending in a question mark. The longest waiting
    /// first.
    fn questions(&self) -> Vec<Asked> {
        let mut asked: Vec<Asked> = self
            .asked_directly()
            .map(|(conversation, nick, session, entry, question)| {
                let row = self.session_row(nick, session, nick.to_owned());
                let item = WaitingItem {
                    key: conversation.name.clone(),
                    kind: WaitingKind::Question,
                    face: self
                        .face_at_rest(&row.avatar)
                        .posed(zirc_proto::characters::Pose::Asked),
                    agent: row.label,
                    question,
                    does: Vec::new(),
                    note: None,
                    buttons: vec![WaitingButton::of(WaitingAction::Reply, true, None)],
                    menu: Vec::new(),
                    opens: conversation.name.clone(),
                    at: entry.id.clone(),
                };
                Asked {
                    machine: nick.to_owned(),
                    session: session.to_owned(),
                    at: entry.time,
                    item,
                }
            })
            .collect();
        asked.sort_by_key(|asked| asked.at);
        asked
    }

    /// The questions [`Chat::questions`] lists, unworded: each conversation with one of the
    /// person's agent sessions, still known to its machine, whose newest line is the agent's
    /// own question, with the agent's machine, its session, that line and the question.
    fn asked_directly(
        &self,
    ) -> impl Iterator<
        Item = (
            &super::conversation::Conversation,
            &str,
            &str,
            &Entry,
            String,
        ),
    > {
        self.conversations().iter().filter_map(|conversation| {
            let (nick, session) = agent(&conversation.name)?;
            if !self.ours(nick) || self.session_live(nick, session) == Some(false) {
                return None;
            }
            let entry = conversation
                .entries
                .iter()
                .rev()
                .find(|entry| conversation.lists(entry))?;
            if entry.from.eq_ignore_ascii_case(&self.me) {
                return None;
            }
            let question = asks(entry)?;
            Some((conversation, nick, session, entry, question))
        })
    }

    /// The ids of the requests waiting for the person ([`Chat::waiting`]'s requests), and how
    /// many questions their agents put to them directly wait besides, unworded: what
    /// Activity leaves out of its rest and counts ([`Chat::activity_unread`]).
    pub(super) fn waiting_ids(&self) -> (std::collections::HashSet<String>, usize) {
        let requests = request::waiting(self.requests_heard(), &self.me)
            .into_iter()
            .map(|waiting| waiting.request.id)
            .collect();
        (requests, self.asked_directly().count())
    }

    /// How the request `id` stands at last, as its line says it once it doesn't wait
    /// ([`settled`]): `Answered yes`, `Left to the session`. `None` while it's open, or
    /// for a request not heard here.
    pub(super) fn request_settled(&self, id: &str, offset: FixedOffset) -> Option<String> {
        let posted = self
            .requests_heard()
            .into_iter()
            .rev()
            .find(|posted| posted.request.id == id)?;
        settled(&posted.request.state, offset)
    }

    /// When an open request's recommendation is taken if the person doesn't answer
    /// ([`request::recommends`]): at [`request::taken_at`] once any of their apps has shown
    /// it, and before that a while after one does. None without a yes or no recommended.
    fn recommends(&self, waiting: &request::Waiting, offset: FixedOffset) -> Option<String> {
        let label = match waiting.request.recommend? {
            Answer::Yes => WaitingAction::Yes,
            Answer::No => WaitingAction::No,
            Answer::More | Answer::Yours => return None,
        }
        .label();
        let seen = waiting
            .msgids()
            .filter_map(|msgid| self.office.shown_requests.get(msgid))
            .min()
            .copied();
        let taken = seen.map(|seen| {
            let asked = self
                .conversation(request::CHANNEL)
                .and_then(|decisions| decisions.entry(&waiting.msgid))
                .map_or(seen, |entry| entry.time);
            let secs = |at: DateTime<Utc>| u64::try_from(at.timestamp()).unwrap_or_default();
            let taken = request::taken_at(secs(asked), secs(seen), request::WAIT_SECONDS);
            let taken = DateTime::from_timestamp(i64::try_from(taken).unwrap_or(i64::MAX), 0)
                .unwrap_or(seen);
            super::clock(taken.with_timezone(&offset).naive_local())
        });
        Some(request::recommends(label, taken.as_deref()))
    }

    /// The lines that say the person has the waiting item `key` in front of them, which an
    /// app calls each time it shows a question, wherever: a `TAGMSG` on each of its requests'
    /// messages in `#decisions` with [`request::SEEN_TAG`], once each. The asking machine
    /// takes a recommended request as recommended only after its owner has seen it and left
    /// it unanswered a while (the user's choice, 4 Dec 2026). Nothing for a key that isn't
    /// a request waiting for us, or once said.
    pub fn question_shown(&mut self, key: &str) -> Vec<Line> {
        let waiting = request::waiting(self.requests_heard(), &self.me);
        let Some(waiting) = waiting.iter().find(|waiting| waiting.request.id == key) else {
            return Vec::new();
        };
        let id = waiting.request.id.clone();
        let msgids: Vec<String> = waiting.msgids().map(str::to_owned).collect();
        let now = (self.clock)();
        msgids
            .into_iter()
            .filter(
                |msgid| match self.office.shown_requests.entry(msgid.clone()) {
                    std::collections::hash_map::Entry::Vacant(first) => {
                        first.insert(now);
                        true
                    }
                    std::collections::hash_map::Entry::Occupied(_) => false,
                },
            )
            .map(|msgid| {
                let mut line = Line::new("TAGMSG", [request::CHANNEL]);
                line.tags = vec![
                    (request::SEEN_TAG.to_owned(), Some(id.clone())),
                    (super::REPLY.to_owned(), Some(msgid)),
                ];
                line
            })
            .collect()
    }

    /// The lines that give the waiting item `key` the answer `action`: the answer's reaction
    /// on the request's message in `#decisions`, and on each other request asking the same,
    /// as reacting there by hand does. Its machine takes it from there, and the item leaves
    /// once the machine's card says so. Nothing for [`WaitingAction::Reply`], for an answer
    /// the item doesn't offer, one given already, or an item that no longer waits.
    #[must_use]
    pub fn answer_waiting(&self, key: &str, action: WaitingAction) -> Vec<Line> {
        let Some(answer) = action.answer() else {
            return Vec::new();
        };
        let waiting = request::waiting(self.requests_heard(), &self.me);
        let Some(waiting) = waiting.iter().find(|waiting| waiting.request.id == key) else {
            return Vec::new();
        };
        if answer == Answer::Yours && !waiting.offers_yours() {
            return Vec::new();
        }
        let emoji = answer.reaction();
        let given = |msgid: &str| {
            self.conversation(request::CHANNEL).is_some_and(|c| {
                c.reactions(msgid)
                    .iter()
                    .any(|r| r.by(&self.me) && request::answer_of(&r.emoji) == Some(answer))
            })
        };
        waiting
            .msgids()
            .filter(|msgid| !given(msgid))
            .flat_map(|msgid| self.react(request::CHANNEL, msgid, emoji))
            .collect()
    }
}

/// The question `entry` asks, when it's an agent's own words ending in a question mark: its
/// last paragraph that does, on one line, as the card shows it.
pub(super) fn asks(entry: &Entry) -> Option<String> {
    let text = match &entry.kind {
        EntryKind::Message(text) | EntryKind::Notice(text) => text.as_str(),
        EntryKind::Zirc(message) => match &message.event {
            zirc_proto::Event::Text { body } => body.as_str(),
            _ => return None,
        },
        _ => return None,
    };
    let text = super::strip_formatting(text);
    if !zirc_proto::asks(&text) {
        return None;
    }
    let text = text.trim_end();
    let last = text.rsplit("\n\n").next().unwrap_or(text);
    Some(last.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// What each answer to `asked` does, as its question says under it, the recommended first:
/// `Yes` it's revoked, `No` it stays.
fn does_of(asked: &Request) -> Vec<WaitingDoes> {
    let yes = WaitingDoes {
        label: WaitingAction::Yes.label().to_owned(),
        text: asked.yes.clone(),
    };
    let no = WaitingDoes {
        label: WaitingAction::No.label().to_owned(),
        text: asked.no.clone(),
    };
    if asked.recommend == Some(Answer::No) {
        vec![no, yes]
    } else {
        vec![yes, no]
    }
}

/// How a request that no longer waits stood at last, as its line says it, muted: `Answered
/// yes`, `Withdrawn`. `None` while it's open.
fn settled(state: &State, offset: FixedOffset) -> Option<String> {
    Some(match state {
        State::Open => return None,
        State::Held { until, .. } => format!("{HELD} {}", clock(until, offset)),
        State::Answered {
            answer: answer @ (Answer::Yes | Answer::No),
            recommended: true,
            ..
        } => format!("{TAKEN_AS_RECOMMENDED}: {}", answer.said()),
        State::Answered {
            answer: answer @ (Answer::Yes | Answer::No),
            ..
        } => format!("{ANSWERED} {}", answer.said()),
        State::Answered {
            answer: Answer::More,
            ..
        } => ASKED_FOR_MORE.to_owned(),
        State::Answered {
            answer: Answer::Yours,
            ..
        } => LEFT_TO_IT.to_owned(),
        State::Withdrawn { .. } => WITHDRAWN.to_owned(),
    })
}

/// An RFC 3339 time on the app's clock, `offset` from UTC, as every app writes a time
/// ([`super::clock`]): `14:32`. Anything else as it is.
fn clock(at: &str, offset: FixedOffset) -> String {
    DateTime::parse_from_rfc3339(at).map_or_else(
        |_| at.to_owned(),
        |at| super::clock(at.with_timezone(&offset).naive_local()),
    )
}
