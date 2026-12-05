//! What's typed on a message field: words to send, or a `/command`. Every zirc app reads
//! what's typed with [`parse`] and carries it out with zirc-chat's `Chat::run`, so a command
//! reads and does the same everywhere, and says the same back ([`said`]); what `Chat::run`
//! leaves to the app (`/react` or `/reply` with nothing after it) the app carries out, or
//! refuses with [`said::refused`].

use crate::chat::is_channel;

/// One line of input, understood.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Words for the conversation shown. `//text` sends `/text`.
    Say(String),
    /// `/me waves`: an action in the conversation shown.
    Me(String),
    /// `/join #a,#b`: join channels, and show the first.
    Join(Vec<String>),
    /// `/part [#channel] [reason]`: leave the channel shown, or the one named, once
    /// confirmed.
    Part {
        /// The channel, when named.
        channel: Option<String>,
        /// Why, if said.
        reason: Option<String>,
    },
    /// `/msg nick text`: a private message, or a message to another channel.
    Msg {
        /// The nick or channel.
        target: String,
        /// What to say.
        text: String,
    },
    /// `/query nick`: show the conversation with someone, without saying anything yet.
    /// `/query machine/session` is one with an agent session on our own machine.
    Query(String),
    /// `/group nick…`: make a group direct message with these people.
    Group(Vec<String>),
    /// `/invite nick…`: let people into the group shown, as its maker, or invite them to
    /// the room shown, which its server lets a room's ops do.
    Invite(Vec<String>),
    /// `/close`: stop showing the conversation shown, leaving it if it's a channel.
    Close,
    /// `/topic [text]`: show or set the topic of the channel shown.
    Topic(Option<String>),
    /// `/nick name`: change nick.
    Nick(String),
    /// `/away [message]`: say we're away, and why, or with nothing that we're back.
    Away(Option<String>),
    /// `/whois nick`: show who someone is and what they're doing.
    Whois(String),
    /// `/react [emoji]`: react to the message picked, or the newest, with the
    /// emoji named, or one picked from a picker.
    React(Option<String>),
    /// `/reply [text]`: answer the message picked, or the newest, with `text`,
    /// or with nothing, start a reply to it that the next line sends.
    Reply(Option<String>),
}

impl Command {
    /// The feature it uses, for analytics, if it's one that's counted.
    #[must_use]
    pub fn feature(&self) -> Option<zirc_proto::telemetry::Feature> {
        use zirc_proto::telemetry::Feature;
        let dm = |target: &str| {
            if target.contains('/') {
                Feature::AgentDm
            } else {
                Feature::Dm
            }
        };
        match self {
            Self::Join(_) => Some(Feature::TopicJoin),
            Self::Msg { target, .. } | Self::Query(target) if !is_channel(target) => {
                Some(dm(target))
            }
            Self::Group(_) => Some(Feature::Dm),
            Self::React(_) => Some(Feature::Reaction),
            _ => None,
        }
    }
}

/// What a command says back when it can't do what was asked, the same in every app.
pub mod said {
    use super::Command;

    /// What's typed where nobody can be written to: the server's own conversation.
    pub const NOT_A_CONVERSATION: &str = "this isn't a conversation: /join a room or /msg someone";
    /// What's typed in the Server channel that isn't an IRC line, such as nothing but tags.
    pub const NOT_A_LINE: &str =
        "the Server room sends IRC lines as they are: PRIVMSG NickServ :HELP";
    /// What's typed where nobody reads it, when the conversation says nothing of its own.
    pub const TAKES_NO_MESSAGES: &str = "this conversation takes no messages";
    /// What's typed in a channel we aren't in.
    pub const JOIN_FIRST: &str = "join a room first";
    /// `/invite` outside a room or a group.
    pub const NOT_A_GROUP: &str = "/invite adds people to the room or group you're in";
    /// `/invite` alone.
    pub const INVITE_NEEDS: &str = "/invite needs a nick";
    /// `/part` alone outside a channel.
    pub const PART_NEEDS: &str = "/part from a room, or name one";
    /// `/topic` alone in a channel with none.
    pub const NO_TOPIC: &str = "no topic";
    /// `/topic text` outside a channel.
    pub const TOPIC_FOR_CHANNELS: &str = "/topic is for rooms";
    /// `/react` with nothing said yet.
    pub const NOTHING_TO_REACT: &str = "nothing here to react to yet";
    /// `/reply` with nothing said yet.
    pub const NOTHING_TO_REPLY: &str = "nothing here to reply to yet";
    /// `/react` alone, in an app with no picker.
    pub const REACT_NEEDS: &str = "/react needs an emoji";
    /// `/reply` alone, in an app that doesn't start a reply from it.
    pub const REPLY_NEEDS: &str = "/reply needs what to say";

    /// `/react <typed>` when no emoji is called that.
    #[must_use]
    pub fn no_emoji(typed: &str) -> String {
        format!("no emoji called {typed}")
    }

    /// What an app says of `command`, one `Chat::run` left to it and it doesn't carry out:
    /// what it needs, for `/react` and `/reply` alone.
    #[must_use]
    pub fn refused(command: &Command) -> String {
        match command {
            Command::Reply(None) => REPLY_NEEDS.to_owned(),
            _ => REACT_NEEDS.to_owned(),
        }
    }
}

/// Why a `/command` couldn't be read, in words for the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// No command has this name.
    Unknown(String),
    /// The command needs more, and what: `/msg needs a nick and a message`.
    Needs(String),
}

impl std::fmt::Display for Unread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unknown(name) => write!(f, "no command /{name}"),
            Self::Needs(what) => f.write_str(what),
        }
    }
}

impl std::error::Error for Unread {}

impl From<&str> for Unread {
    fn from(what: &str) -> Self {
        Self::Needs(what.to_owned())
    }
}

/// Reads one line of input.
///
/// # Errors
///
/// When it's a command that's unknown or missing what it needs.
pub fn parse(input: &str) -> Result<Command, Unread> {
    let Some(command) = input.strip_prefix('/') else {
        return Ok(Command::Say(input.to_owned()));
    };
    if command.starts_with('/') {
        return Ok(Command::Say(command.to_owned()));
    }
    let (name, rest) = command.split_once(' ').unwrap_or((command, ""));
    let rest = rest.trim();
    let some = |text: &str| (!text.is_empty()).then(|| text.to_owned());
    let needs = |what: &str| Unread::Needs(format!("/{name} needs {what}"));
    let words = || rest.split_whitespace().map(str::to_owned).collect();
    let nick = || {
        rest.split_whitespace()
            .next()
            .map(str::to_owned)
            .ok_or_else(|| needs("a nick"))
    };
    match name.to_ascii_lowercase().as_str() {
        "me" => Ok(Command::Me(rest.to_owned())),
        "back" => Ok(Command::Away(None)),
        "join" | "j" => {
            let channels: Vec<String> = rest
                .split([',', ' '])
                .filter(|c| !c.is_empty())
                .map(|c| {
                    if is_channel(c) {
                        c.to_owned()
                    } else {
                        format!("#{c}")
                    }
                })
                .collect();
            if channels.is_empty() {
                Err(needs("a room"))
            } else {
                Ok(Command::Join(channels))
            }
        }
        "part" | "leave" => {
            let (channel, reason) = match rest.split_once(' ') {
                Some((first, reason)) if is_channel(first) => (some(first), some(reason.trim())),
                None if is_channel(rest) => (some(rest), None),
                _ => (None, some(rest)),
            };
            Ok(Command::Part { channel, reason })
        }
        "msg" | "m" => match rest.split_once(' ') {
            Some((target, text)) if !text.trim().is_empty() => Ok(Command::Msg {
                target: target.to_owned(),
                text: text.trim_start().to_owned(),
            }),
            _ => Err(needs("a nick and a message")),
        },
        "query" | "q" => nick().map(Command::Query),
        "group" => nick().map(|_| Command::Group(words())),
        "invite" => Ok(Command::Invite(words())),
        "close" | "wc" => Ok(Command::Close),
        "topic" => Ok(Command::Topic(some(rest))),
        "nick" => nick().map(Command::Nick),
        // words-guard: the command's name, not words for a person
        "away" => Ok(Command::Away(some(rest))),
        "whois" | "wi" => nick().map(Command::Whois),
        "react" => Ok(Command::React(some(rest))),
        "reply" | "r" => Ok(Command::Reply(some(rest))),
        _ => Err(Unread::Unknown(name.to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goes_away_and_comes_back() {
        assert_eq!(
            parse("/away in a meeting"),
            Ok(Command::Away(Some("in a meeting".into())))
        );
        assert_eq!(parse("/away"), Ok(Command::Away(None)));
        assert_eq!(parse("/back"), Ok(Command::Away(None)));
    }

    #[test]
    fn says_words_and_escaped_slashes() {
        assert_eq!(parse("hi there"), Ok(Command::Say("hi there".into())));
        assert_eq!(parse("//etc/hosts"), Ok(Command::Say("/etc/hosts".into())));
    }

    #[test]
    fn reads_commands() {
        assert_eq!(parse("/me waves"), Ok(Command::Me("waves".into())));
        assert_eq!(
            parse("/join api,#web"),
            Ok(Command::Join(vec!["#api".into(), "#web".into()]))
        );
        assert_eq!(
            parse("/part #api done for today"),
            Ok(Command::Part {
                channel: Some("#api".into()),
                reason: Some("done for today".into())
            })
        );
        assert_eq!(
            parse("/part bye"),
            Ok(Command::Part {
                channel: None,
                reason: Some("bye".into())
            })
        );
        assert_eq!(
            parse("/MSG bob  hello there"),
            Ok(Command::Msg {
                target: "bob".into(),
                text: "hello there".into()
            })
        );
        assert_eq!(
            parse("/group bob carol"),
            Ok(Command::Group(vec!["bob".into(), "carol".into()]))
        );
        assert_eq!(
            parse("/invite dave"),
            Ok(Command::Invite(vec!["dave".into()]))
        );
        assert_eq!(parse("/group"), Err("/group needs a nick".into()));
        assert_eq!(
            parse("/react tada"),
            Ok(Command::React(Some("tada".into())))
        );
        assert_eq!(parse("/react"), Ok(Command::React(None)));
        assert_eq!(
            parse("/reply  on it "),
            Ok(Command::Reply(Some("on it".into())))
        );
        assert_eq!(parse("/r"), Ok(Command::Reply(None)));
        assert_eq!(parse("/invite"), Ok(Command::Invite(Vec::new())));
        assert_eq!(parse("/group"), Err("/group needs a nick".into()));
    }

    #[test]
    fn explains_what_is_missing() {
        assert_eq!(
            parse("/msg bob"),
            Err("/msg needs a nick and a message".into())
        );
        assert_eq!(parse("/join"), Err("/join needs a room".into()));
        assert_eq!(
            parse("/frobnicate"),
            Err(Unread::Unknown("frobnicate".into()))
        );
        assert_eq!(
            parse("/quote PING x").unwrap_err().to_string(),
            "no command /quote"
        );
    }

    #[test]
    fn counts_the_features_analytics_counts() {
        use zirc_proto::telemetry::Feature;
        let feature = |input| parse(input).unwrap().feature();
        assert_eq!(feature("/msg bob hi"), Some(Feature::Dm));
        assert_eq!(feature("/query mattias-mbp/cc-1"), Some(Feature::AgentDm));
        assert_eq!(feature("/group bob carol"), Some(Feature::Dm));
        assert_eq!(feature("/react tada"), Some(Feature::Reaction));
        assert_eq!(feature("/join #zirc"), Some(Feature::TopicJoin));
        assert_eq!(feature("/msg #zirc hi"), None);
        assert_eq!(feature("hello"), None);
    }
}
