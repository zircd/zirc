//! What reaches a person's phone while its app is closed, and why: the tenant's pusher
//! (zirc-sidecar) asks this of each line its server keeps, for each person with a phone, so
//! it pushes by the rules every app's Activity and notifications go by. What's aimed at the
//! person, as Activity lists it: a channel message naming them or answering one of theirs,
//! and a reaction to one of theirs; and, as the sidebar says them, a direct message, and
//! anything said where they asked to hear everything; and an agent's open question to them,
//! which waits on their answer, as a mention does. Each by how much that conversation
//! notifies on their phone ([`NotifySettings`]), which the phone tells the pusher.

use zirc_proto::Message;
use zirc_proto::push::Why;

use crate::body::{Body, kept, read};
use crate::names::is_group;
use crate::notify::{Level, NotifySettings};

/// The `IRCv3` client tag a reaction travels in, with its emoji.
pub const REACT: &str = "+draft/react";
/// The `IRCv3` client tag naming the message a line answers or reacts to, by the server's id.
pub const REPLY: &str = "+draft/reply";

/// One line the server kept, as the pusher heard it, for one person.
#[derive(Debug, Clone)]
pub struct Heard<'a> {
    /// The conversation as the person names it: the channel, or the other's nick.
    pub conversation: &'a str,
    /// The line's command: `PRIVMSG`, `NOTICE` or `TAGMSG`.
    pub command: &'a str,
    /// Its body, for a `PRIVMSG` or `NOTICE`.
    pub body: &'a str,
    /// Its value of `+draft/react`, for a reaction.
    pub reaction: Option<&'a str>,
    /// Whether what it answers or reacts to (`+draft/reply`) was the person's.
    pub to_theirs: bool,
    /// The agent session a `TAGMSG` is from, as its machine says it
    /// ([`zirc_proto::typing::SESSION_TAG`]): which of a machine's sessions reacted.
    pub session: Option<&'a str>,
}

impl<'a> Heard<'a> {
    /// The line `line` in `conversation`: `to_theirs` says whether the message its
    /// `+draft/reply` names was the person's.
    #[must_use]
    pub fn of(line: &'a zirc_line::Line, conversation: &'a str, to_theirs: bool) -> Self {
        Self {
            conversation,
            command: line.command.as_str(),
            body: line.params.get(1).map_or("", String::as_str),
            reaction: line.tag(REACT).filter(|emoji| !emoji.is_empty()),
            to_theirs: to_theirs && line.tag(REPLY).is_some_and(|id| !id.is_empty()),
            session: line
                .tag(zirc_proto::typing::SESSION_TAG)
                .filter(|session| !session.is_empty()),
        }
    }
}

/// Why `heard` is pushed to `me` (their nick), with `settings` their phone's and `now` in
/// seconds since the Unix epoch; `None` when it isn't. Never what `me` said themselves: the
/// pusher leaves those out before asking.
#[must_use]
pub fn why(settings: &NotifySettings, now: i64, me: &str, heard: &Heard<'_>) -> Option<Why> {
    let name = heard.conversation;
    let direct = !zirc_proto::names::is_channel(name) || is_group(name);
    if heard.command == "TAGMSG" {
        // A reaction to what they said, anywhere, unless they asked to hear nothing there.
        let wanted = heard.reaction.is_some()
            && heard.to_theirs
            && !settings.is_muted(name, now)
            && settings.level(name) != Level::Nothing;
        return wanted.then_some(Why::Reaction);
    }
    // A notice is the server's or a bot's, never a person's words to them.
    if heard.command != "PRIVMSG" {
        return None;
    }
    // As a conversation keeps it (zirc-chat's entries): its zirc message, if it is one, and
    // the words it says.
    let (message, words) = match read(heard.body) {
        Body::Ctcp => return None,
        Body::Text(text) | Body::Action(text) => (None, text),
        Body::Unreadable(_) => (None, String::new()),
        Body::Zirc(message) => {
            let (message, words) = kept(*message);
            (Some(message), words)
        }
    };
    let message = message.as_ref();
    // A wake's line, or a commit, is for whoever opens the agent's conversation: never
    // pushed, whatever the room's level, though zircd says a commit to its owner alone
    // (since 3 Dec 2026, the user's choice: commits to the owner's conversation).
    if message.is_some_and(|message| {
        zirc_proto::woke::is_woke(&message.event)
            || zirc_proto::incident::Outcome::of(&message.event).is_some()
            || matches!(message.event, zirc_proto::Event::Commit { .. })
    }) {
        return None;
    }
    if asks(message, me) {
        return settings
            .notifies(name, direct, true, now)
            .then_some(Why::Question);
    }
    if words.trim().is_empty() {
        return None;
    }
    if direct {
        return settings
            .notifies(name, true, false, now)
            .then_some(Why::Direct);
    }
    // Aimed at them: as a mention, through a mute and a level of Nothing.
    let why = if heard.to_theirs {
        Some(Why::Reply)
    } else if names_me(message, &words, me) {
        Some(Why::Mention)
    } else {
        None
    };
    match why {
        Some(why) => settings.notifies(name, false, true, now).then_some(why),
        None => settings
            .notifies(name, false, false, now)
            .then_some(Why::All),
    }
}

/// Whether a line saying `words`, the zirc message `message` if it is one, names `me` as said
/// to them, as Activity and the phones count a mention: [`crate::names::names_person`],
/// unless it only says back what someone decided ([`zirc_proto::Event::says_a_choice`]),
/// which names them for the record.
#[must_use]
pub fn names_me(message: Option<&Message>, words: &str, me: &str) -> bool {
    let record = message.is_some_and(|message| message.event.says_a_choice());
    !record && crate::names::names_person(words, me)
}

/// Whether `message`, a line's zirc message if it is one, is an agent's question to `me`
/// still waiting on an answer.
#[must_use]
pub fn asks(message: Option<&Message>, me: &str) -> bool {
    message.is_some_and(|message| {
        zirc_proto::request::Request::of(&message.event).is_some_and(|asked| {
            asked.state == zirc_proto::request::State::Open && asked.by.eq_ignore_ascii_case(me)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notify::Muted;

    const NOW: i64 = 1_800_000_000;

    fn said<'a>(conversation: &'a str, body: &'a str) -> Heard<'a> {
        Heard {
            conversation,
            command: "PRIVMSG",
            body,
            reaction: None,
            session: None,
            to_theirs: false,
        }
    }

    fn settings(levels: &[(&str, Level)], muted: &[&str]) -> NotifySettings {
        NotifySettings {
            levels: levels.iter().map(|(n, l)| ((*n).to_owned(), *l)).collect(),
            muted: muted
                .iter()
                .map(|n| ((*n).to_owned(), Muted::Off))
                .collect(),
        }
    }

    #[test]
    fn pushes_what_activity_lists_and_direct_messages() {
        let none = NotifySettings::default();
        assert_eq!(
            why(&none, NOW, "ada", &said("#api", "ada: look?")),
            Some(Why::Mention)
        );
        assert_eq!(why(&none, NOW, "ada", &said("#api", "adam: look?")), None);
        assert_eq!(
            why(&none, NOW, "ada", &said("bob", "hi")),
            Some(Why::Direct)
        );
        let reply = Heard {
            to_theirs: true,
            ..said("#api", "agreed")
        };
        assert_eq!(why(&none, NOW, "ada", &reply), Some(Why::Reply));
        let reaction = Heard {
            command: "TAGMSG",
            body: "",
            reaction: Some("👍"),
            to_theirs: true,
            conversation: "#api",
            session: None,
        };
        assert_eq!(why(&none, NOW, "ada", &reaction), Some(Why::Reaction));
        let to_someone_else = Heard {
            to_theirs: false,
            ..reaction.clone()
        };
        assert_eq!(why(&none, NOW, "ada", &to_someone_else), None);
        let notice = Heard {
            command: "NOTICE",
            ..said("#api", "ada: deploy done")
        };
        assert_eq!(why(&none, NOW, "ada", &notice), None);
    }

    #[test]
    fn never_pushes_a_wakes_line() {
        use zirc_proto::woke::{By, What, Woke};
        let all = settings(&[("#agents", Level::All)], &[]);
        let woke = Woke::new(What::Asked, By::Agent).event();
        let body = zirc_proto::encode(&zirc_proto::Message::new("cc-1", woke)).unwrap();
        assert_eq!(why(&all, NOW, "ada", &said("#agents", &body)), None);
        assert_eq!(
            why(&all, NOW, "ada", &said("#agents", "taking: the login page")),
            Some(Why::All)
        );
    }

    #[test]
    fn keeps_to_each_conversations_level_and_mute() {
        let all = settings(&[("#api", Level::All)], &[]);
        assert_eq!(
            why(&all, NOW, "ada", &said("#api", "deploying")),
            Some(Why::All)
        );
        let quiet = settings(
            &[("#api", Level::Nothing), ("bob", Level::Nothing)],
            &["#web"],
        );
        assert_eq!(
            why(&quiet, NOW, "ada", &said("#api", "ada: still named")),
            Some(Why::Mention),
            "naming them gets through a level of Nothing"
        );
        assert_eq!(
            why(&quiet, NOW, "ada", &said("#web", "ada: and a mute")),
            Some(Why::Mention)
        );
        assert_eq!(why(&quiet, NOW, "ada", &said("bob", "hi")), None);
        let reaction = Heard {
            command: "TAGMSG",
            body: "",
            reaction: Some("👍"),
            to_theirs: true,
            conversation: "#web",
            session: None,
        };
        assert_eq!(why(&quiet, NOW, "ada", &reaction), None);
        let for_an_hour = NotifySettings {
            muted: [("bob".to_owned(), Muted::Time { at: NOW + 60 })].into(),
            ..NotifySettings::default()
        };
        assert_eq!(why(&for_an_hour, NOW, "ada", &said("bob", "hi")), None);
        assert_eq!(
            why(&for_an_hour, NOW + 61, "ada", &said("bob", "hi")),
            Some(Why::Direct)
        );
    }

    /// An agent's open question to `by`, as zirc request posts it.
    fn question(by: &str) -> String {
        let asked = zirc_proto::request::Request::open(
            "ada-mbp/1",
            "cc-1",
            by,
            "Drop the old sessions table?",
            "migration 0042 drops it",
            "keeps writing both",
        );
        zirc_proto::encode_up_to(&zirc_proto::Message::new("cc-1", asked.event()), 4096).unwrap()
    }

    #[test]
    fn an_agents_question_to_them_gets_through_as_a_mention_does() {
        let quiet = settings(&[("#api", Level::Nothing)], &["#web"]);
        assert_eq!(
            why(&quiet, NOW, "ada", &said("#api", &question("ada"))),
            Some(Why::Question)
        );
        assert_eq!(
            why(&quiet, NOW, "ada", &said("#web", &question("ADA"))),
            Some(Why::Question),
            "through a mute, whatever the case of their nick"
        );
        assert_eq!(
            why(&quiet, NOW, "ada", &said("#api", &question("bob"))),
            None
        );
    }

    #[test]
    fn what_they_decided_said_back_isnt_pushed_again() {
        let asked = zirc_proto::request::Request::open(
            "ada-mbp/1",
            "cc-1",
            "ada",
            "Run the Mac smoke test?",
            "it runs once",
            "it doesn't",
        );
        let taken = zirc_proto::request::Request {
            state: zirc_proto::request::State::Answered {
                answer: zirc_proto::request::Answer::Yes,
                emoji: String::new(),
                at: "2026-11-18T18:57:15Z".into(),
                recommended: true,
            },
            ..asked
        };
        let body = zirc_proto::encode_up_to(&zirc_proto::Message::new("cc-1", taken.event()), 4096)
            .unwrap();
        assert!(body.contains("ada can still"), "it names them: {body}");
        assert_eq!(
            why(
                &NotifySettings::default(),
                NOW,
                "ada",
                &said("#decisions", &body)
            ),
            None
        );
    }

    #[test]
    fn reads_a_zirc_posts_words() {
        let post = zirc_proto::encode(&zirc_proto::Message::new(
            "cc-1",
            zirc_proto::Event::Text {
                body: "done: ada's login fix".into(),
            },
        ))
        .unwrap();
        assert_eq!(
            why(&NotifySettings::default(), NOW, "ada", &said("#api", &post)),
            Some(Why::Mention)
        );
    }
}
