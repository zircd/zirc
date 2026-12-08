//! What goes in a person's Activity: what's aimed at them (the user's choice, 30 Nov 2026).
//! The tenant's pusher (zirc-sidecar) asks this of each line its server keeps, for each
//! person, and keeps what it says for [`zirc_proto::push::ACTIVITY_DAYS`]; the apps read
//! what it kept. An agent's question to them, answered or not; a channel message naming them,
//! CI's included, or answering one of theirs; a reaction to one of theirs, anywhere; and a
//! landing of theirs, CI's lines about it one item. A plain direct message only when it
//! came while no app of theirs was in front (the user's choice, 8 Dec 2026): otherwise the
//! sidebar says those. Unlike a push, whatever the person's notification levels and mutes,
//! which their apps keep and show Activity by.

use zirc_proto::Message;
use zirc_proto::ci::{Data, LANDING_KIND};
use zirc_proto::push::{ActivityKind, ActivityState};
use zirc_proto::request::Request;

use crate::body::{Body, kept, read};
use crate::names::is_group;
use crate::push::{Heard, names_me};

/// What a line is in a person's Activity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aimed {
    /// What it is.
    pub kind: ActivityKind,
    /// The item it is, when it isn't its own line's: `q:<request id>`, `l:<landing id>`.
    pub id: Option<String>,
    /// How it stands: a request's state, a landing's.
    pub state: Option<ActivityState>,
    /// A request's id.
    pub request: Option<String>,
    /// A reaction's emoji.
    pub emoji: Option<String>,
    /// The session that asked a question, or that named them or answered one of theirs:
    /// Activity names it by its title, never its machine's nick (newcomer simplification 4,
    /// the user's choice, 5 Dec 2026).
    pub session: Option<String>,
}

impl Aimed {
    fn of(kind: ActivityKind) -> Self {
        Self {
            kind,
            id: None,
            state: None,
            request: None,
            emoji: None,
            session: None,
        }
    }
}

/// What `heard`, said by someone else, is in the Activity of `me` (their nick); `None` when
/// it isn't aimed at them. `away` says no app of theirs is in front, when a direct message
/// is Activity too.
#[must_use]
pub fn aimed(me: &str, heard: &Heard<'_>, away: bool) -> Option<Aimed> {
    let name = heard.conversation;
    let direct = !zirc_proto::names::is_channel(name) || is_group(name);
    if heard.command == "TAGMSG" {
        let reacted = heard.reaction.filter(|_| heard.to_theirs)?;
        return Some(Aimed {
            emoji: Some(reacted.to_owned()),
            session: heard.session.map(str::to_owned),
            ..Aimed::of(ActivityKind::Reaction)
        });
    }
    if heard.command != "PRIVMSG" {
        return None;
    }
    let (message, words) = match read(heard.body) {
        Body::Ctcp => return None,
        Body::Text(text) | Body::Action(text) | Body::Unreadable(text) => (None, text),
        Body::Zirc(message) => {
            if let Some(aimed) = zirc_own(me, &message) {
                return aimed;
            }
            let (message, words) = kept(*message);
            (Some(message), words)
        }
    };
    let message = message.as_ref();
    if words.trim().is_empty() {
        return None;
    }
    if direct {
        // A session's own words to them alone, ending in a question mark, as Waiting for you
        // shows one; any other direct message is the sidebar's, and Activity's too when it
        // came while they were away: one item for the conversation, its newest.
        let agents =
            message.is_some_and(|message| matches!(message.event, zirc_proto::Event::Text { .. }));
        if agents && asks_in_words(&words) {
            return Some(Aimed {
                session: message.and_then(session_of),
                ..Aimed::of(ActivityKind::Question)
            });
        }
        return away.then(|| Aimed {
            id: Some(format!("d:{}", crate::names::fold(name))),
            session: message.and_then(session_of),
            ..Aimed::of(ActivityKind::Direct)
        });
    }
    let kind = if heard.to_theirs {
        ActivityKind::Reply
    } else if names_me(message, &words, me) {
        ActivityKind::Mention
    } else {
        return None;
    };
    Some(Aimed {
        session: message.and_then(session_of),
        ..Aimed::of(kind)
    })
}

/// The session `message` is from, when it says one.
fn session_of(message: &Message) -> Option<String> {
    Some(message.session.clone()).filter(|session| !session.is_empty())
}

/// The session the line whose body is `body` is from, when it's a zirc message that says
/// one: what an Activity item kept before items kept their session is named by (the user's
/// choice, 6 Dec 2026: never a machine's nick where a session spoke).
#[must_use]
pub fn session(body: &str) -> Option<String> {
    match read(body) {
        Body::Zirc(message) => session_of(&message),
        _ => None,
    }
}

/// The words an Activity item shows of the line whose body is `body`, at most
/// [`zirc_proto::push::ACTIVITY_TEXT`] characters: a request's question, a zirc message's
/// words or what it says for people, or the line's own words. For a reaction, those of the
/// message it reacts to.
#[must_use]
pub fn words(body: &str) -> String {
    let words = match read(body) {
        Body::Ctcp => String::new(),
        Body::Text(text) | Body::Action(text) | Body::Unreadable(text) => text,
        Body::Zirc(message) => {
            if let Some(asked) = Request::of(&message.event) {
                asked.question
            } else {
                let said = message.event.human_text();
                let (_, words) = kept(*message);
                if words.trim().is_empty() { said } else { words }
            }
        }
    };
    zirc_proto::push::activity_text(words.trim())
}

/// Whether `words`, a session's own, ask a question: they end in a question mark.
#[must_use]
pub fn asks_in_words(words: &str) -> bool {
    zirc_proto::asks(&crate::body::strip_formatting(words))
}

/// What a zirc message of zirc's own kinds is in `me`'s Activity: `Some(None)` for one that's
/// never in it (a wake's line, an outcome), `Some(Some(..))` for a question to them or a
/// landing whose line names them; `None` for a message read as words.
#[expect(
    clippy::option_option,
    reason = "never in Activity, in it as this, or not of zirc's own kinds: three answers"
)]
fn zirc_own(me: &str, message: &Message) -> Option<Option<Aimed>> {
    let event = &message.event;
    // A commit is an agent's work, which zircd says to its owner alone since 3 Dec 2026:
    // never in Activity, as a wake's line isn't.
    if zirc_proto::woke::is_woke(event)
        || zirc_proto::incident::Outcome::of(event).is_some()
        || matches!(event, zirc_proto::Event::Commit { .. })
    {
        return Some(None);
    }
    if let Some(asked) = Request::of(event) {
        return Some(asked.by.eq_ignore_ascii_case(me).then(|| question(asked)));
    }
    let landing = landing(message)?;
    let words = event.human_text();
    let state = landing.state().map(ActivityState::of_landing);
    let id = landing.landing?;
    Some(names_me(Some(message), &words, me).then(|| Aimed {
        id: Some(format!("l:{id}")),
        state,
        ..Aimed::of(ActivityKind::Landing)
    }))
}

fn question(asked: Request) -> Aimed {
    Aimed {
        id: Some(format!("q:{}", asked.id)),
        state: Some(ActivityState::of_request(&asked.state)),
        request: Some(asked.id),
        session: Some(asked.session),
        ..Aimed::of(ActivityKind::Question)
    }
}

/// What CI says of a landing, when `message` is that.
fn landing(message: &Message) -> Option<Data> {
    match &message.event {
        zirc_proto::Event::Custom { kind, data, .. } if kind == LANDING_KIND => {
            Some(Data::of(data))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
