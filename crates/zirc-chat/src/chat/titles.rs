//! What conversations are called, and making groups.

use serde::Serialize;
use ts_rs::TS;

use super::{
    Chat, DirectKind, Kind, Line, SenderKind, agent, agent_name, fold, group, is_channel, is_group,
    machine_label, sender_kind,
};

/// What a press on a conversation's header title opens, in every app (the user's choice, 20
/// Nov 2026): its people, someone's card, or nothing ([`Chat::title_opens`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(rename_all = "camelCase", tag = "kind")]
pub enum TitleOpens {
    /// The people in it: a channel's, a group's.
    People,
    /// `nick`'s card: a person's in a direct message, or with `session` an agent session's
    /// on that machine.
    Card {
        /// Whose card: the person, or the agent's machine.
        nick: String,
        /// The agent session's id, for its own card.
        session: Option<String>,
    },
    /// Nothing: the server's conversation, or our machine's thread, whose sessions are at its
    /// top.
    Nothing,
}

/// What fills the window while nothing's joined and only the server's own conversation is
/// there: no conversation's header and no composer, which would say the server's host.
/// Ready to send as it is: web reads it as JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct NothingJoined {
    /// "You're not in any room yet".
    pub title: &'static str,
    /// What to do about it.
    pub body: &'static str,
    /// Its button, which takes the person to joining one.
    pub action: &'static str,
}

/// What every app says while nothing's joined.
pub const NOTHING_JOINED: NothingJoined = NothingJoined {
    title: "You're not in any room yet",
    body: "Join one to start talking with your team.",
    action: "Join a room",
};

/// What the server's own conversation is called where every app lists it, at the top of the
/// sidebar: what the server and its services said, and where raw IRC lines are typed (the
/// user's choice, 16 Nov 2026).
pub const SERVER_TITLE: &str = "Server";

impl Chat {
    /// What to show in place of a conversation while none is open (the server's own is
    /// selected but not open as the Server channel, [`Chat::show_server`]) and no channel is
    /// joined: [`NOTHING_JOINED`]'s card. With a channel joined, [`Chat::pick_a_conversation`].
    #[must_use]
    pub fn nothing_joined(&self) -> Option<NothingJoined> {
        (self.none_open() && !self.any_joined()).then_some(NOTHING_JOINED)
    }

    /// What to show in place of a conversation while none is open but a channel is joined:
    /// [`super::PICK_A_CONVERSATION`] (the user's choice, 17 Nov 2026). With none joined,
    /// [`Chat::nothing_joined`].
    #[must_use]
    pub fn pick_a_conversation(&self) -> Option<&'static str> {
        (self.none_open() && self.any_joined()).then_some(super::PICK_A_CONVERSATION)
    }

    /// Whether no conversation is open: the server's own is selected, but not as the Server
    /// channel.
    pub(super) fn none_open(&self) -> bool {
        self.selected().kind == Kind::Server && !self.server_shown
    }

    /// Whether any channel is joined.
    fn any_joined(&self) -> bool {
        self.conversations
            .iter()
            .any(|c| c.kind == Kind::Channel && c.joined)
    }

    /// Whether the conversation called `name` is the server's own: the Server channel.
    #[must_use]
    pub fn is_server(&self, name: &str) -> bool {
        self.conversation(name)
            .is_some_and(|conversation| conversation.kind == Kind::Server)
    }

    /// The conversation called `name` as every app shows it in its list: a channel as named,
    /// a person by the name they show as, `Carol Danvers`, as their messages are headed
    /// ([`Chat::shown_name`]), one of our machines as its owner and its own name,
    /// `mattias · mbp`; one of our agent sessions as its row calls it, `checkout`, and a
    /// teammate's by that and whose, `checkout · Henrik Sandberg`, unless that says whose
    /// already, `Henrik's session` ([`Chat::session_called`]): never its id.
    #[must_use]
    pub fn title(&self, name: &str) -> String {
        if self.is_server(name) {
            return SERVER_TITLE.to_owned();
        }
        let machine = |nick: &str| match self.machine(nick) {
            Some((owner, machine)) => machine_label(&owner, &machine),
            None => nick.to_owned(),
        };
        match agent(name) {
            // An agent session by what it goes by: ours alone, `checkout`, as its AGENT tag
            // and our list say it's ours; a teammate's with whose, `checkout · Henrik Sandberg`.
            Some((nick, session)) => {
                let owner = self
                    .machine(nick)
                    .map_or_else(|| self.owner_of(nick).to_owned(), |(owner, _)| owner);
                let called = self.session_called(nick, session);
                if owner.eq_ignore_ascii_case(&self.me) {
                    return called;
                }
                // Whose, unless its name says so already, `Henrik's session` (the design
                // review, 6 Dec 2026): as its profile card's title.
                let owner = self.owner_name(&owner);
                let tool = self.session_tools.get(session).map(String::as_str);
                if super::agent_card::says_again(&called, &super::whose_tool(&owner, tool)) {
                    called
                } else {
                    format!("{called} · {owner}")
                }
            }
            None if is_group(name) => self.group_title(name),
            None if is_channel(name) => name.to_owned(),
            // One of zirc's own, by the name its messages are headed with: zirc, CI.
            None if sender_kind(name, None) == SenderKind::Integration => {
                self.sender_name(name, None)
            }
            None if self.machine(name).is_some() => machine(name),
            None => self.shown_name(name),
        }
    }

    /// An intro's first line: `This is the start of #design.` for a channel, `This is the start
    /// of your conversation with Ada Lovelace.` for anyone or a group.
    fn conversation_start(&self, name: &str) -> String {
        if is_channel(name) && !is_group(name) {
            format!("This is the start of {}.", self.short_title(name))
        } else {
            format!(
                "This is the start of your conversation with {}.",
                self.short_title(name)
            )
        }
    }

    /// What a conversation says before anything's been said in it, one quiet line in the
    /// middle of the page (the user's choice, 4 Dec 2026, over layout A's face and name):
    /// `This is the start of #design.` and its topic, if it has one, as a second line; a
    /// direct message, a person's or a coworker's, `This is the start of your conversation
    /// with Henrik.` `None` wherever [`Chat::has_intro`] says there's none.
    #[must_use]
    pub fn intro(&self, name: &str) -> Option<Vec<String>> {
        if !self.has_intro(name) {
            return None;
        }
        let mut lines = vec![self.conversation_start(name)];
        lines.extend(
            self.conversation(name)
                .and_then(|conversation| conversation.topic.as_deref())
                .map(str::trim)
                .filter(|topic| !topic.is_empty())
                .map(str::to_owned),
        );
        Some(lines)
    }

    /// Whether the conversation called `name` opens on its intro ([`Chat::intro`]): before
    /// anything's been said in it, only while it's empty (the user's choice, 4 Dec 2026: "Only
    /// in an empty DM"). Never once something has been said, while its history is on its way,
    /// nor for the server's own conversation. A coworker's starts before any conversation
    /// with it is held, and while it holds only its desk taken or left, which it doesn't draw,
    /// where [`Chat::no_messages`] would say "No messages yet".
    #[must_use]
    pub fn has_intro(&self, name: &str) -> bool {
        // A coworker's is one conversation per desk, which shows what its seated session
        // says in the rooms too (the user's choice, 4 Dec 2026): any of that is said there.
        if self.is_role(name) && self.role_said(name) {
            return false;
        }
        let Some(conversation) = self.conversation(name) else {
            return self.is_role(name);
        };
        // The server's own conversation is its notices, not anyone's to start; and while its
        // history is on its way, what it holds isn't all there is yet. A coworker's desk taken
        // or left isn't said in its own conversation (its header says it), so a new one whose
        // desk a session took still opens on its intro (the user's choice, 4 Dec 2026).
        let said = conversation
            .entries
            .iter()
            .any(|entry| !conversation.own_seat_change(entry));
        !(said || conversation.kind == Kind::Server || self.history_coming(name))
    }

    /// What a conversation that shows none of its `lines` says, one muted line in the middle
    /// of the page, where it has no [`Chat::intro`] (the user's choices, 3 Dec 2026: "Just a
    /// quiet line", and wherever nothing is shown): [`super::sidebar::NO_MESSAGES`], as its
    /// row says. Nothing shown is no line, or each folded into another that isn't there
    /// ([`super::lines::Line::folded_in`]): what it holds hidden (wake lines, a desk's seat
    /// in its own conversation, a blocked sender's) never makes a line. So a conversation
    /// holding only what it doesn't show is never a blank page. Apps draw it whenever it's
    /// said, in place of the lines. `None` while its
    /// history is on its way, or before it's asked for (offline, and not known to go back no
    /// further), as what it holds isn't all there is yet; and for an agent session's, which
    /// says what it will show ([`Chat::agent_empty`]), and the server's own.
    #[must_use]
    pub fn no_messages(&self, name: &str, lines: &[super::lines::Line]) -> Option<&'static str> {
        let held = self.conversation(name);
        let known = held.map_or_else(|| self.is_role(name), |c| c.kind != Kind::Server);
        let asked = self.link.is_some() || held.is_some_and(|c| c.beginning);
        let shown = lines.iter().any(|line| line.folded_in.is_none());
        (!shown
            && known
            && asked
            && agent(name).is_none()
            && !self.history_coming(name)
            && !self.has_intro(name))
        .then_some(super::sidebar::NO_MESSAGES)
    }

    /// What an open conversation's header says under its name, where a phone has two lines:
    /// for a session, whose it is and its tool, as its messages are headed ([`agent_name`]),
    /// `Henrik Sandberg's Claude Code` or `your session`; `None` for any other conversation.
    #[must_use]
    pub fn subtitle(&self, name: &str) -> Option<String> {
        let (nick, session) = agent(name)?;
        let owner = self
            .machine(nick)
            .map_or_else(|| self.owner_of(nick).to_owned(), |(owner, _)| owner);
        let tool = self.presence.tool_of(nick, session);
        agent_name(Some(session), &self.owner_name(&owner), tool.as_deref()).1
    }

    /// Whether the header of the conversation called `name` carries the AGENT tag: any agent
    /// session's, a teammate's too (the user's choice, 20 Nov 2026).
    #[must_use]
    pub fn shows_agent_tag(&self, name: &str) -> bool {
        agent(name).is_some()
    }

    /// What a press on the conversation `name`'s header title opens: a channel's or a group's
    /// people, a person's card, an agent session's card, or for the server's conversation and
    /// a machine's thread nothing. Every app reads it, none deciding by the conversation's
    /// kind.
    #[must_use]
    pub fn title_opens(&self, name: &str) -> TitleOpens {
        match self.direct_kind(name) {
            None if self.is_server(name) => TitleOpens::Nothing,
            None | Some(DirectKind::Group) => TitleOpens::People,
            Some(DirectKind::Agent) => {
                agent(name).map_or(TitleOpens::Nothing, |(nick, session)| TitleOpens::Card {
                    nick: nick.to_owned(),
                    session: Some(session.to_owned()),
                })
            }
            Some(DirectKind::Machine) => TitleOpens::Nothing,
            Some(DirectKind::Person) => TitleOpens::Card {
                nick: name.to_owned(),
                session: None,
            },
        }
    }

    /// What every app's header calls the conversation called `name`: its short title
    /// ([`Chat::short_title`]), an agent session by what it goes by (the user's choice, 20 Nov
    /// 2026).
    #[must_use]
    pub fn header_title(&self, name: &str) -> String {
        self.short_title(name)
    }

    /// The conversation called `name` as a composer names it, `Message <short title>`: a
    /// channel as named, an agent session as its row calls it ([`Chat::session_called`]), a group
    /// by who's in it, a machine as its owner and
    /// its own name, a coworker by the name it's shown by, `John`, and a person by the name they
    /// show as. Every
    /// app's composer says this.
    #[must_use]
    pub fn short_title(&self, name: &str) -> String {
        if self.is_server(name) {
            return SERVER_TITLE.to_owned();
        }
        if self.is_role(name) {
            return self.coworker_name(name);
        }
        match agent(name) {
            Some((nick, session)) => self.session_called(nick, session),
            None if is_group(name) => self.group_title(name),
            None if is_channel(name) => name.to_owned(),
            None if sender_kind(name, None) == SenderKind::Integration => {
                self.sender_name(name, None)
            }
            None => match self.machine(name) {
                Some((owner, machine)) => machine_label(&owner, &machine),
                None => self.shown_name(name),
            },
        }
    }

    /// A group as it's shown: who else is in it, by name, or who we're letting in while
    /// they haven't joined yet.
    pub(super) fn group_title(&self, name: &str) -> String {
        let mut others: Vec<String> = self
            .conversation(name)
            .into_iter()
            .flat_map(|c| c.members.values().map(|member| member.nick.clone()))
            .chain(self.invited.get(&fold(name)).into_iter().flatten().cloned())
            .filter(|nick| !nick.eq_ignore_ascii_case(&self.me))
            .collect();
        others.sort_by_key(|nick| fold(nick));
        others.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        if others.is_empty() {
            "just you".to_owned()
        } else {
            others.join(", ")
        }
    }

    /// Makes a group direct message with `members`, shown once we've joined it ([`group`]).
    /// Returns what to send. Machines are left out, saying why: they never join, and their
    /// agents hear only their owner. Someone never seen here is let in all the same, saying
    /// they'll join once they're on.
    pub fn create_group(&mut self, members: &[String]) -> Vec<Line> {
        let members = self.group_members(members);
        if members.is_empty() {
            self.note("a group needs someone else in it: /group <nick> <nick>…".into());
            return Vec::new();
        }
        self.made += 1;
        let now = (self.clock)().timestamp_nanos_opt().unwrap_or_default();
        let name = group::new_name(self.made ^ now.cast_unsigned());
        self.invited.insert(fold(&name), members.clone());
        self.making.insert(fold(&name), members);
        self.join(&[name])
    }

    /// Who of `members` a group can have, saying why the others can't: not us, nor
    /// machines, which never join a channel by invitation and whose agents hear only their
    /// owner. Someone never seen here is kept, with a word that they'll join once they're on.
    pub(super) fn group_members(&mut self, members: &[String]) -> Vec<String> {
        let mut kept = Vec::new();
        for member in members {
            if member.eq_ignore_ascii_case(&self.me) {
                continue;
            }
            if self.is_machine(member) {
                self.note(format!(
                    "{member} is a machine: it never joins a group, and its agents hear only \
                     its owner. Add its owner, or message its agents in their conversation"
                ));
                continue;
            }
            let seen = self.realname(member).is_some()
                || self
                    .conversations
                    .iter()
                    .any(|c| c.has_member(member) || c.is(member));
            if !seen {
                self.note(format!(
                    "{member} isn't anywhere you are: they'll join once they're on, if that's \
                     someone's account"
                ));
            }
            kept.push(member.clone());
        }
        kept
    }

    /// Lets `members` into the group `name` and invites them. Only who made it can.
    pub fn add_to_group(&mut self, name: &str, members: &[String]) -> Vec<Line> {
        let members = self.group_members(members);
        self.invited
            .entry(fold(name))
            .or_default()
            .extend(members.iter().cloned());
        group::add(name, &members)
    }
}
