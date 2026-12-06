//! The line under a conversation's name in its header, decided once for every app.

use super::Chat;

/// What a conversation's header line is, for how an app draws it: an agent's at work after a
/// green dot, the rest muted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum HeaderLineKind {
    /// An agent session's ([`Chat::agent_header`]), or a coworker's whose session at its
    /// desk is, while it's at work.
    AgentAtWork,
    /// An agent session's, idle: when it was heard, and whose it is.
    Agent,
    /// A person who's away, in a direct message: `Away: lunch`; or an agent session away
    /// with messages waiting: `Not listening for 17 min · 1 message waiting`
    /// ([`Chat::not_listening`]), drawn in the warning colour.
    Away,
    /// A channel's people, threads and topic ([`Chat::channel_about`]).
    About,
    /// A conversation's topic alone, where there's nothing else to say.
    Topic,
}

/// The line under a conversation's name ([`Chat::header_line`]).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct HeaderLine {
    /// What it says.
    pub text: String,
    /// What it is.
    pub kind: HeaderLineKind,
}

/// How a face marks how it stands, in a conversation's header ([`Chat::header_mark`]) and on
/// a session's cards ([`Chat::session_mark`]), as its row in the office's list marks it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct HeaderMark {
    /// Its colour, by zirc-theme's name for it.
    pub tone: String,
    /// Whether it's a ring, not a dot.
    pub ring: bool,
}

impl Chat {
    /// The mark at the corner of the face in the header of the conversation `name`, decided
    /// once for every app (the design review, 5 Dec 2026): a desk's as its page says it
    /// ([`super::DeskPage::tone`], [`super::DeskPage::ring`]); a session's as its row in the
    /// office's list marks it, listed or not ([`Chat::session_row_presence`]); a session at a
    /// desk, its desk's. `None` for any other conversation.
    #[must_use]
    pub fn header_mark(&self, name: &str) -> Option<HeaderMark> {
        let Some((nick, session)) = super::agent(name) else {
            return self.desk_mark(name);
        };
        Some(self.session_mark(nick, session))
    }

    /// The mark on the face of the session `session` on the machine `nick`, wherever its face
    /// shows with one, its header and its cards alike: as its row in the office's list marks
    /// it, listed or not ([`Chat::session_row_presence`]), amber while a question of its waits
    /// on the person (the user's choice, 6 Dec 2026); at a desk, its desk's.
    #[must_use]
    pub fn session_mark(&self, nick: &str, session: &str) -> HeaderMark {
        let seated = self.desk_of(nick, session);
        seated
            .and_then(|desk| self.desk_mark(&desk))
            .unwrap_or_else(|| {
                let presence = self.session_row_presence(nick, session);
                HeaderMark {
                    tone: presence.tone().to_owned(),
                    ring: presence.ring(),
                }
            })
    }

    /// The desk `desk`'s mark, as its page says it ([`super::DeskPage::tone`],
    /// [`super::DeskPage::ring`]).
    fn desk_mark(&self, desk: &str) -> Option<HeaderMark> {
        let page = self.desk_page(desk, chrono::FixedOffset::east_opt(0)?)?;
        Some(HeaderMark {
            tone: page.tone,
            ring: page.ring,
        })
    }

    /// The one line under the name of the conversation `name` in its header, the first of
    /// these there is, in every app (the user's choice, 17 Nov 2026): an agent session's, what
    /// it's doing or when it was heard; that the person in a direct message is away, `Away: lunch`; a
    /// channel's people, threads and topic; its topic alone. `None` when there's none.
    #[must_use]
    pub fn header_line(&self, name: &str) -> Option<HeaderLine> {
        let line = |text: String, kind| Some(HeaderLine { text, kind });
        if let Some(header) = self.agent_header(name) {
            let not_listening = super::agent(name)
                .is_some_and(|(nick, session)| self.not_listening(nick, session).is_some());
            let kind = if header.active {
                HeaderLineKind::AgentAtWork
            } else if not_listening {
                HeaderLineKind::Away
            } else {
                HeaderLineKind::Agent
            };
            return line(header.line, kind);
        }
        if let Some(role) = self.role_header(name) {
            // A coworker whose session at its desk is at work says so as a session does,
            // after a green dot (mock FixerAfter, 27 Nov 2026).
            let at_work = self
                .holder_conversation(name)
                .and_then(|holder| self.agent_header(&holder))
                .is_some_and(|header| header.active);
            let kind = if at_work {
                HeaderLineKind::AgentAtWork
            } else {
                HeaderLineKind::Topic
            };
            return line(role, kind);
        }
        if !super::is_channel(name)
            && let Some(why) = self.away(name)
        {
            return line(super::away_title(why), HeaderLineKind::Away);
        }
        if let Some(about) = self.channel_about(name) {
            return line(about, HeaderLineKind::About);
        }
        let topic = self.conversation(name)?.topic.as_deref()?.trim();
        (!topic.is_empty()).then(|| HeaderLine {
            text: topic.to_owned(),
            kind: HeaderLineKind::Topic,
        })
    }
}
