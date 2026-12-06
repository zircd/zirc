//! Who a row is from, as every app heads it: an avatar, a name line, and what a screen
//! reader says. A person shows as themselves; an agent session by its name, with its
//! owner's after it and a robot on the owner's photo; one of zirc's apps by its label.

use super::conversation::{Entry, EntryKind, fold};
use super::{Chat, SenderKind, ZIRC_LABEL, app_label, nick_degrees};

/// What a row's avatar shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Avatar {
    /// A person: their photo, or their initials.
    Person {
        /// Their nick, to find their photo and initials by.
        nick: String,
    },
    /// An agent: its owner's photo with a robot badge.
    Agent {
        /// The tool the agent runs in, such as `claude-code` or `codex`
        /// ([`zirc_proto::CLAUDE_CODE`]), for its badge; `None` for a generic one.
        tool: Option<String>,
        /// Its colour, a hue in degrees from 0 up to 359, the same every time for the same
        /// session ([`super::nick_degrees`]).
        hue: u16,
        /// Whose agent it is, by nick, for the photo.
        owner: String,
        /// The session's id, `cc-598aa1`; `None` for the machine itself.
        session: Option<String>,
    },
    /// One of zirc's apps, CI or Alerts: a glyph rather than a photo.
    App {
        /// What it draws, at most two letters: `CI`, `AL`.
        glyph: String,
        /// Its label, `ci`.
        label: String,
    },
}

/// What tags a session's own conversation in its header, after its title: `checkout · Henrik
/// Sandberg SESSION` (the user's choice, 27 Nov 2026: a person doesn't have an "agent"; the
/// name stays, as a session is an agent inside zirc).
pub const AGENT_TAG: &str = "SESSION";

/// Who a row is from, as its head shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Speaker {
    /// The avatar.
    pub avatar: Avatar,
    /// The name line: a person's name, an agent session's name, an app's label.
    pub name: String,
    /// What follows the name, muted: `mattias's Claude Code` for a session, `Fixer` for a
    /// coworker holding that job.
    pub detail: Option<String>,
    /// What a screen reader says of them: `zirc-chat, mattias's Claude Code`.
    pub label: String,
    /// Whether it's one of zirc's apps, named by the app's name, with no tag: its picture and
    /// name say it's a tool (the user's choice, 1 Dec 2026, "CI's card and the tools' pictures").
    pub is_app: bool,
    /// Whether it's an agent session that has ended, as its machine says
    /// ([`Chat::session_live`]): its name, the last title it had, is drawn dimmed (the
    /// user's choice, 6 Dec 2026). Never a desk, which outlives its sessions.
    pub gone: bool,
}

/// The avatar of the agent `entry` is from, when it's from one: what [`Chat::speaker`] gives
/// it, without needing a [`Chat`].
#[must_use]
pub fn agent_avatar(entry: &Entry) -> Option<Avatar> {
    let nick = entry.from.as_str();
    let owner = entry.owner.as_deref()?;
    if super::sender_kind(nick, Some(owner)) != SenderKind::Agent {
        return None;
    }
    let message = match &entry.kind {
        EntryKind::Zirc(message) => Some(message),
        _ => None,
    };
    let session = entry.agent_session().map(str::to_owned);
    Some(Avatar::Agent {
        tool: message.and_then(|message| message.tool.clone()),
        hue: nick_degrees(session.as_deref().unwrap_or(nick)),
        owner: owner.to_owned(),
        session,
    })
}

pub use zirc_rules::words::{YOU, machine_words, possessive, whose_tool};

/// A session's name line, the one place it's composed, session first (the user's choice): a
/// session as its name, `analytics`, with whose it is after it, muted, its tool by name
/// (`mattias's Claude Code`, the user's choice of 27 Nov 2026: a person doesn't have an
/// "agent"), or `mattias's session` where its tool is unknown ([`zirc_proto::tool_said`]);
/// with no session, as `mattias's session` alone. `owner` is as the owner
/// shows: their profile's name, or else their nick. (Internally a session is still an "agent":
/// [`SenderKind::Agent`], this function's name.)
#[must_use]
pub fn agent_name(
    session: Option<&str>,
    owner: &str,
    tool: Option<&str>,
) -> (String, Option<String>) {
    let whose = whose_tool(owner, tool);
    match session {
        Some(session) => (session.to_owned(), Some(whose)),
        None => (whose, None),
    }
}

/// What a screen reader says of a session, as [`agent_name`] shows it: `analytics, mattias's
/// Claude Code`, `analytics, your session`, or `mattias's session` with no session.
#[must_use]
pub fn agent_label(session: Option<&str>, owner: &str, tool: Option<&str>) -> String {
    let whose = whose_tool(owner, tool);
    match session {
        Some(session) => format!("{session}, {whose}"),
        None => whose,
    }
}

/// Who something was from, as plain text names them: by `nick`, whose machine it is
/// (`owner`, as its host said), and, for a zirc message, its `message`. An agent session by the
/// name `message` gives, or else as `session_name` says ([`Chat::session_label`], or its id with
/// no [`Chat`] to ask), the machine itself (or a plain line from it) by its name, the owner as
/// `owner_name` says ([`Chat::owner_name`], or their nick with no [`Chat`] to ask), an app by
/// its label, and a person as `owner_name` says too, as they show.
#[must_use]
pub fn sender_text(
    nick: &str,
    owner: Option<&str>,
    message: Option<&zirc_proto::Message>,
    owner_name: &dyn Fn(&str) -> String,
    session_name: &dyn Fn(&str) -> String,
) -> String {
    match super::sender_kind(nick, owner) {
        SenderKind::Integration => {
            app_name(&app_label(nick, message).unwrap_or_else(|| ZIRC_LABEL.to_owned()))
        }
        SenderKind::Agent => {
            let owner = owner_name(owner.unwrap_or(nick));
            let session = message
                .and_then(|message| agent_session(nick, message))
                .map(str::to_owned)
                .map(|session| session_name(&session));
            match session {
                Some(_) => agent_name(session.as_deref(), &owner, None).0,
                None => nick.to_owned(),
            }
        }
        SenderKind::Person => owner_name(nick),
    }
}

/// Which mark an agent's tool is drawn with, where its face has no character: one rule for
/// every app, each of which draws the mark its own way (the web chat's `TOOL_ICONS`, Android's
/// `ic_tool_*` drawables).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolMark {
    /// Claude Code's spark.
    ClaudeCode,
    /// Codex's prompt.
    Codex,
    /// A robot, for any other tool.
    Other,
}

/// The mark for an agent's tool, by zirc-proto's names for them.
#[must_use]
pub fn tool_mark(tool: Option<&str>) -> ToolMark {
    match tool {
        Some(zirc_proto::CLAUDE_CODE) => ToolMark::ClaudeCode,
        Some(zirc_proto::CODEX) => ToolMark::Codex,
        _ => ToolMark::Other,
    }
}

/// The agent session `message`, sent as `nick`, came from: its session's id, `cc-598aa1`.
/// None from the machine itself, or from one of zirc's apps, whatever session it names.
#[must_use]
pub fn agent_session<'a>(nick: &str, message: &'a zirc_proto::Message) -> Option<&'a str> {
    let session = message.session.as_str();
    (!session.is_empty()
        && session != zirc_proto::NO_SESSION
        && !session.eq_ignore_ascii_case(nick)
        && super::sender_kind(nick, None) != SenderKind::Integration)
        .then_some(session)
}

impl Chat {
    /// The machine `nick` as people read it ([`machine_words`]): `Henrik's mbp`, `your mbp`;
    /// its nick where nobody's machine it is.
    /// Someone coming or going, by `nick`, as people read them: a machine as its owner's
    /// ([`Chat::machine_said`]), anyone else by their shown name ([`Chat::shown_name`]).
    pub(super) fn member_name(&self, nick: &str) -> String {
        if let Some((owner, machine)) = self.whose(nick) {
            // The person's own as theirs, `your mbp`, as the sessions say yours (the design
            // review, 1 Dec 2026).
            let name = if fold(&owner) == fold(self.me()) {
                YOU.to_owned()
            } else {
                self.owner_name(&owner)
            };
            machine_words(&owner, &name, &machine)
        } else {
            self.shown_name(nick)
        }
    }

    pub(super) fn machine_said(&self, nick: &str) -> String {
        match self.whose(nick) {
            Some((owner, machine)) => machine_words(&owner, &self.owner_name(&owner), &machine),
            None => nick.to_owned(),
        }
    }
}

impl Chat {
    /// What a message's head calls whoever said something, [`Speaker::name`], by their
    /// `nick` and the agent `session` it came from, for where there's no message to ask,
    /// such as a search's match from the organisation's history: an agent session by its
    /// name, an app by its and a person as they show. Never a machine's nick.
    #[must_use]
    pub fn sender_name(&self, nick: &str, session: Option<&str>) -> String {
        match self.sender_kind(nick) {
            SenderKind::Integration => {
                app_name(&app_label(nick, None).unwrap_or_else(|| ZIRC_LABEL.to_owned()))
            }
            SenderKind::Agent => {
                let Some(session) = session else {
                    return nick.to_owned();
                };
                agent_name(
                    Some(&self.session_label(session)),
                    &self.owner_name(self.owner_of(nick)),
                    None,
                )
                .0
            }
            SenderKind::Person => self.shown_name(nick),
        }
    }

    /// What a row's avatar shows for whoever said something, by their `nick`, where there's
    /// no message to ask, as [`Chat::sender_name`] names them: an app's glyph in its square,
    /// an agent session's owner, a person themselves.
    #[must_use]
    pub fn sender_avatar(&self, nick: &str) -> Avatar {
        match self.sender_kind(nick) {
            SenderKind::Integration => {
                let label = app_label(nick, None).unwrap_or_else(|| ZIRC_LABEL.to_owned());
                Avatar::App {
                    glyph: app_glyph(&label),
                    label,
                }
            }
            SenderKind::Agent => Avatar::Person {
                nick: self.owner_of(nick).to_owned(),
            },
            SenderKind::Person => Avatar::Person {
                nick: nick.to_owned(),
            },
        }
    }

    /// Whose `nick` is: its owner's handle when it's a machine, as its host says
    /// ([`Chat::machine_owner`]); anyone else's nick is their own.
    #[must_use]
    pub fn owner_of<'a>(&'a self, nick: &'a str) -> &'a str {
        self.machine_owner(nick).unwrap_or(nick)
    }

    /// What to call `owner`, a person by nick, where something names them as an agent's
    /// owner (`Ada's agent`): as they show ([`Chat::shown_name`]), and us as [`YOU`], so our
    /// own read `your agent`. Every owner's name is this one.
    #[must_use]
    pub fn owner_name(&self, owner: &str) -> String {
        if owner.eq_ignore_ascii_case(self.me()) {
            YOU.to_owned()
        } else {
            self.shown_name(owner)
        }
    }
}

/// An app's name, as everything that shows it says it, from its `label`: a short one as the
/// letters it stands for, `CI`; a longer one as a word, `Alerts`, as all capitals read as
/// a tag; zirc's own, [`ZIRC_LABEL`], as zirc's name, [`zirc_proto::NAME`].
#[must_use]
pub fn app_name(label: &str) -> String {
    if label == ZIRC_LABEL {
        return zirc_proto::NAME.to_owned();
    }
    if label.chars().count() <= 3 {
        return label.to_uppercase();
    }
    zirc_proto::name_capitalised(label)
}

/// What an app with `label` draws in its square: the label's first two letters, `CI` or
/// `AL`, as a whole label such as `ALERTS` can't be read at an avatar's size; zirc's own,
/// [`ZIRC_LABEL`], its initial alone, `Z`.
pub(super) fn app_glyph(label: &str) -> String {
    if label == ZIRC_LABEL {
        return zirc_proto::NAME.chars().take(1).collect();
    }
    label.chars().take(2).collect::<String>().to_uppercase()
}

impl Chat {
    /// Who `entry` is from, as a row's head shows them. Where many are asked at once, work
    /// the sessions' names out once and ask [`Chat::speaker_in`].
    #[must_use]
    pub fn speaker(&self, entry: &Entry) -> Speaker {
        self.speaker_in(&self.sessions_called(), entry)
    }

    /// [`Chat::speaker`], among the sessions' names `called` worked out
    /// ([`Chat::sessions_called`]).
    #[must_use]
    pub fn speaker_in(&self, called: &super::Called, entry: &Entry) -> Speaker {
        let nick = entry.from.as_str();
        let message = match &entry.kind {
            EntryKind::Zirc(message) => Some(message),
            _ => None,
        };
        // Said at a coworker's desk: the coworker's line, as its own nick's are drawn, and
        // still once the session has left the desk (the user's choices, 27 Nov 2026).
        // A reader that knows no desk at all, as a phone taking a push has no roster, takes
        // the line's own word for it: its machine says a desk only while seated at one.
        let is_desk = |desk: &str| self.is_role(desk) || self.roles.is_empty();
        if let Some(desk) = message.and_then(|message| message.desk_of(is_desk)) {
            return self.person_speaker(desk);
        }
        // A machine as its host said when it spoke, though it's gone now.
        let kind = match (self.sender_kind(nick), &entry.owner) {
            (SenderKind::Person, Some(_)) => SenderKind::Agent,
            (kind, _) => kind,
        };
        match kind {
            SenderKind::Integration => {
                let label = app_label(nick, message).unwrap_or_else(|| ZIRC_LABEL.to_owned());
                Speaker {
                    avatar: Avatar::App {
                        glyph: app_glyph(&label),
                        label: label.clone(),
                    },
                    name: app_name(&label),
                    detail: None,
                    label: format!("{}, app", app_name(&label)),
                    is_app: true,
                    gone: false,
                }
            }
            SenderKind::Agent => {
                let owner = entry
                    .owner
                    .clone()
                    .unwrap_or_else(|| self.owner_of(nick).to_owned());
                let session = entry.agent_session().map(str::to_owned);
                let shown = self.owner_name(&owner);
                if session.is_none() {
                    // The machine itself, not one of its agents: its own name, with the
                    // agents' glyph, never "your agent".
                    let name = nick.to_owned();
                    return Speaker {
                        avatar: Self::agents_avatar(),
                        label: format!("{name}, {} machine", possessive(&shown)),
                        detail: Some(format!("{} machine", possessive(&shown))),
                        name,
                        is_app: false,
                        gone: false,
                    };
                }
                let tool = message
                    .and_then(|message| message.tool.clone())
                    .or_else(|| {
                        session
                            .as_deref()
                            .and_then(|session| self.presence.tool_of(nick, session))
                    });
                // Its one name, as its row in the office has it: its desk, its title, its task,
                // else whose it is; never the short name its line was stamped with, nor its id
                // (the user's choice, 6 Dec 2026, one name per actor).
                let session_name = session
                    .as_deref()
                    .map(|session| self.session_label_in(called, session, Some(nick)));
                let (name, detail) = agent_name(session_name.as_deref(), &shown, tool.as_deref());
                // Named by whose it is, `Your session 2`, it has that once: no detail saying
                // so again.
                let said_twice =
                    |whose: &String| name.to_lowercase().starts_with(&whose.to_lowercase());
                let (detail, label) = if detail.as_ref().is_some_and(said_twice) {
                    (None, name.clone())
                } else {
                    let label = agent_label(session_name.as_deref(), &shown, tool.as_deref());
                    (detail, label)
                };
                // Its face draws the tool its name says, the session's own where a line zircd
                // posts for it (an overlap) carries none, never another tool's robot.
                let avatar = match agent_avatar(entry) {
                    Some(Avatar::Agent {
                        hue,
                        owner,
                        session,
                        ..
                    }) => Avatar::Agent {
                        tool,
                        hue,
                        owner,
                        session,
                    },
                    other => other.unwrap_or(Avatar::Person { nick: owner }),
                };
                let gone = (session.as_deref())
                    .is_some_and(|session| self.session_live(nick, session) == Some(false));
                Speaker {
                    avatar,
                    name,
                    detail,
                    label,
                    is_app: false,
                    gone,
                }
            }
            SenderKind::Person => self.person_speaker(nick),
        }
    }

    /// Someone who speaks as themselves, a person or a desk, by `nick`: by its one name.
    pub(super) fn person_speaker(&self, nick: &str) -> Speaker {
        let name = if self.coworker_of(nick).is_some() {
            self.coworker_name(nick)
        } else {
            self.shown_name(nick)
        };
        // A desk's lines are headed by its one name, `Fixer · 19:20`, no role after it (the
        // user's choice, 1 Dec 2026); the session at it shows on its profile card.
        Speaker {
            avatar: Avatar::Person {
                nick: nick.to_owned(),
            },
            label: name.clone(),
            name,
            detail: None,
            is_app: false,
            gone: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_machine_is_its_owners_by_its_own_name() {
        assert_eq!(
            machine_words("henrik", "Henrik", "henrik-mbp"),
            "Henrik's mbp"
        );
        assert_eq!(machine_words("henrik", YOU, "henrik-mbp"), "your mbp");
        // A nick that isn't the owner's and a name is said whole.
        assert_eq!(machine_words("henrik", "Henrik", "ci-1"), "Henrik's ci-1");
        assert_eq!(
            machine_words("henrik", "Henrik", "henrik-"),
            "Henrik's henrik-"
        );
    }
}
