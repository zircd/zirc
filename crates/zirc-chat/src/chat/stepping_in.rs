//! Stepping in: the menu a working row of the Office opens, with its ⋯ (the user's choices,
//! 28 Nov 2026: zirc leans on watching what agents do and stepping in). A coworker at its
//! desk or a session at a hot desk offers Message, Pause (Resume while paused) and Open the
//! conversation. Only the session's own person pauses it, as its machine's zircd takes a
//! pause from no one else ([`zirc_proto::pause`]); a session with no watch open can't hear
//! one, so Pause is offered greyed, saying so. Every word and rule is here; apps only draw.

use serde::Serialize;
use ts_rs::TS;
use zirc_proto::pause::Pause;
use zirc_proto::{Level, Message};

use super::face::Face;
use super::office::DeskState;
use super::{Chat, Line, Listening, agent_channel, conversation, fold};

/// What a row's ⋯ says to a screen reader: `Step in with John`.
#[must_use]
pub fn menu_label(name: &str) -> String {
    format!("Step in with {name}")
}

/// Under Message: when the message reaches it.
pub const MESSAGE_UNDER: &str = "It hears it on its watch, between steps";

/// Under Edit, on a coworker's menu.
pub const EDIT_UNDER: &str = "Its name, picture and role, on zirc.dev";

/// Under Remove…, on a coworker's menu.
pub const REMOVE_UNDER: &str = "Removes the desk, on zirc.dev";

/// The menu's Pause.
pub const PAUSE: &str = "Pause";

/// Under Pause.
pub const PAUSE_UNDER: &str = "Stops at a safe point and waits for you";

/// Under Pause, greyed, while no watch of the session's is open.
pub const NOT_WATCHING: &str = "Not watching zirc now, so it can't hear a pause";

/// The menu's Resume, in place of Pause while the session is paused.
pub const RESUME: &str = "Resume";

/// Under Resume.
pub const RESUME_UNDER: &str = "Carries on where it stopped";

/// What an item of a [`DeskMenu`] does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum DeskAction {
    /// Opens [`DeskMenuItem::opens`] to write to it.
    Message,
    /// Pauses the session ([`Chat::pause_desk`]).
    Pause,
    /// Resumes it.
    Resume,
    /// Copies [`DeskMenuItem::copies`]: a hot desk's session id.
    Copy,
    /// Opens the coworker [`DeskMenuItem::opens`] names where its name, character and job are
    /// changed: zirc.dev's.
    Edit,
    /// Opens where the coworker [`DeskMenuItem::opens`] names is removed:
    /// zirc.dev's.
    Remove,
}

impl DeskAction {
    /// Its line icon's name, which each app draws from its own set as it does an office
    /// page's (row menu A, the user's choice of 2 Dec 2026: plain line icons, no tiles).
    #[must_use]
    pub const fn icon(self) -> &'static str {
        match self {
            Self::Message => "message",
            Self::Pause => "pause",
            Self::Resume => "play",
            Self::Copy => "copy",
            Self::Edit => "edit",
            Self::Remove => "remove",
        }
    }
}

/// An item of a [`DeskMenu`]: its words, the line under them, and whether it can be pressed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DeskMenuItem {
    /// What it does.
    pub action: DeskAction,
    /// Its words: `Message John`, `Pause`.
    pub title: String,
    /// Under them, muted: [`MESSAGE_UNDER`], [`PAUSE_UNDER`].
    pub under: String,
    /// Whether it can be pressed: Pause isn't while no watch is open.
    pub enabled: bool,
    /// The conversation Message opens, the coworker's own; the coworker Edit and Remove are
    /// for, by nick.
    pub opens: Option<String>,
    /// What Copy copies: the session's id, `cc-1a2b3c`.
    pub copies: Option<String>,
    /// Its words' colour, by zirc-theme's name, where it isn't the ink: `error` for Remove…,
    /// which can't be undone; Pause is an ordinary action, as only a question draws attention
    /// (the user's rule, 30 Nov 2026). Every app reads it, rather than deciding by the action
    /// (the DRY review of 30 Nov 2026).
    pub tone: Option<String>,
    /// Its line icon's name ([`DeskAction::icon`]).
    pub icon: String,
    /// At its end, in mono: what Copy copies, the session's id (row menu A), where the line
    /// under it would say it again.
    pub aside: Option<String>,
    /// Whether a rule goes above it: before Edit, so Edit and Remove… stand apart.
    pub rule_before: bool,
}

/// The menu a working row's ⋯ opens ([`Chat::desk_menu`]), as a sheet: the row's face, name
/// and what it's doing, then its items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DeskMenu {
    /// The row it's for: a coworker's nick, or a hot desk's conversation.
    pub key: String,
    /// Its face, as on its row.
    pub face: Face,
    /// Its name: `John`, `checkout-form`.
    pub name: String,
    /// Beside the name, muted: `Fixer · Henrik's Claude Code`, `Yours · Codex`.
    pub under: String,
    /// What it's doing, or `Paused by you`, in its desk's colour.
    pub doing: String,
    /// How its desk stands.
    pub desk: DeskState,
    /// [`DeskMenu::doing`]'s colour, by zirc-theme's name ([`DeskState::tone`]).
    pub tone: String,
    /// Message, Pause or Resume (for its own person only), and Open, in that order.
    pub items: Vec<DeskMenuItem>,
}

impl DeskMenu {
    /// How its items are drawn (row menu A, the user's choice of 2 Dec 2026), decided here for
    /// every app: each its line icon, Copy's id at its end in mono rather than under it, and a
    /// rule above Edit.
    fn laid_out(mut self) -> Self {
        for item in &mut self.items {
            item.action.icon().clone_into(&mut item.icon);
            item.rule_before = item.action == DeskAction::Edit;
            if item.action == DeskAction::Copy {
                item.aside = item.copies.clone();
                item.under.clear();
            }
        }
        self
    }
}

/// The session a row stands for: its machine and id.
pub(super) struct Seated {
    pub(super) machine: String,
    pub(super) session: String,
    /// Its tool, as its desk's seat says it.
    tool: Option<String>,
}

impl Chat {
    /// The session the row `key` stands for: the one at coworker `key`'s desk, or the hot
    /// desk whose conversation is `key`. `None` for an empty desk or no such row.
    pub(super) fn seated(&self, key: &str) -> Option<Seated> {
        if self.coworker_nicks().contains(&fold(key)) {
            let holder = self.role_seat(key)?.holder?;
            return Some(Seated {
                machine: holder.machine,
                tool: holder.session.tool,
                session: holder.session.session,
            });
        }
        let (machine, session) = conversation::agent(key)?;
        Some(Seated {
            machine: machine.to_owned(),
            session: session.to_owned(),
            tool: None,
        })
    }

    /// Whether the agent session `session` on the machine `nick` is paused, as its machine
    /// says ([`zirc_proto::session::Live::paused`]).
    #[must_use]
    pub fn paused(&self, nick: &str, session: &str) -> bool {
        self.live_of(nick)
            .is_some_and(|live| live.paused.contains_key(session))
    }

    /// What a paused session's row says, in place of what it's doing: `Paused by you`, or
    /// `Paused by Henrik` on someone else's. `None` while it isn't paused.
    pub(super) fn paused_words(&self, nick: &str, session: &str) -> Option<String> {
        if !self.paused(nick, session) {
            return None;
        }
        let by = self
            .machine_owner(nick)
            .map_or_else(|| fold(nick), |owner| self.owner_name(owner));
        Some(zirc_proto::pause::paused_by(&by))
    }

    /// Whether the machine `nick` is ours, as the server says whose it is: only its owner
    /// pauses its sessions.
    fn ours_to_pause(&self, nick: &str) -> bool {
        self.machine_owner(nick)
            .is_some_and(|owner| owner.eq_ignore_ascii_case(self.me()))
    }

    /// The menu row `key` opens with its ⋯: a coworker's, by nick, at its desk or not, or a hot
    /// desk's, by conversation. `None` for no such row. Each thing once (the design review of
    /// 30 Nov 2026, and the user's choice that day: the same menus in every app): a row opens
    /// its conversation itself, so a hot desk's menu is Pause or Resume and its id to copy, and a
    /// coworker's Message, Pause or Resume while a session of the person's sits there, then Edit
    /// and Remove, which zirc.dev does.
    #[must_use]
    pub fn desk_menu(&self, key: &str) -> Option<DeskMenu> {
        self.menu_of(key).map(DeskMenu::laid_out)
    }

    /// [`Chat::desk_menu`]'s items, before [`DeskMenu::laid_out`].
    fn menu_of(&self, key: &str) -> Option<DeskMenu> {
        if self.coworker_nicks().contains(&fold(key)) {
            return self.coworker_menu(key);
        }
        let Seated {
            machine, session, ..
        } = self.seated(key)?;
        let conversation = agent_channel(&machine, &session);
        let office = self.office(chrono::FixedOffset::east_opt(0)?);
        let desk = office
            .hot_desks
            .iter()
            .chain(&office.hot_desks_folded)
            .find(|desk| desk.conversation == conversation)?;
        // As its row stands: a question it asked the person makes it amber there, so its menu's
        // head is too (the design review, 2 Dec 2026: the menu read green beside an amber row);
        // a pause hides the question from the row, so it does here.
        let state = match (self.paused(&machine, &session), desk.row.asked, desk.online) {
            (true, _, _) => DeskState::Paused,
            (false, true, _) => DeskState::Asked,
            (false, false, true) => DeskState::Working,
            (false, false, false) => DeskState::Idle,
        };
        let items = self
            .pause_item(&machine, &session)
            .into_iter()
            .chain([DeskMenuItem {
                action: DeskAction::Copy,
                title: super::COPY_SESSION_ID.to_owned(),
                under: session.clone(),
                enabled: true,
                opens: None,
                copies: Some(session.clone()),
                tone: None,
                icon: String::new(),
                aside: None,
                rule_before: false,
            }])
            .collect();
        Some(DeskMenu {
            key: key.to_owned(),
            face: desk.face.clone(),
            name: desk.name.clone(),
            under: desk.whose.clone(),
            doing: desk.doing.clone().unwrap_or_default(),
            tone: state.tone().to_owned(),
            desk: state,
            items,
        })
    }

    /// Coworker `nick`'s menu ([`Chat::desk_menu`]).
    fn coworker_menu(&self, nick: &str) -> Option<DeskMenu> {
        let office = self.office(chrono::FixedOffset::east_opt(0)?);
        let card = office
            .coworkers
            .iter()
            .find(|card| card.nick == fold(nick))?;
        let seated = self.seated(nick);
        let whose = seated
            .as_ref()
            .map(|s| self.whose_session(&s.machine, &s.session, s.tool.as_deref()));
        // At the line's start, as a sentence's: `Your Claude Code` where it has no job (the
        // design review, 2 Dec 2026), as a hot desk's `Yours · Claude Code`.
        let under = zirc_proto::capitalised(
            &[card.job.clone(), whose]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · "),
        );
        let zirc_dev = |action, title: String, under: &str| DeskMenuItem {
            action,
            title,
            under: under.to_owned(),
            enabled: true,
            opens: Some(card.nick.clone()),
            copies: None,
            tone: (action == DeskAction::Remove).then(|| "error".to_owned()),
            icon: String::new(),
            aside: None,
            rule_before: false,
        };
        let items = [DeskMenuItem {
            action: DeskAction::Message,
            title: format!("Message {}", card.name),
            under: MESSAGE_UNDER.to_owned(),
            enabled: true,
            opens: Some(card.nick.clone()),
            copies: None,
            tone: None,
            icon: String::new(),
            aside: None,
            rule_before: false,
        }]
        .into_iter()
        .chain(
            seated
                .as_ref()
                .and_then(|s| self.pause_item(&s.machine, &s.session)),
        )
        .chain([
            zirc_dev(DeskAction::Edit, super::office::EDIT.to_owned(), EDIT_UNDER),
            zirc_dev(
                DeskAction::Remove,
                format!("{}…", super::office::REMOVE),
                REMOVE_UNDER,
            ),
        ])
        .collect();
        Some(DeskMenu {
            key: card.nick.clone(),
            face: card.face.clone(),
            name: card.name.clone(),
            under,
            doing: card.state.clone(),
            tone: card.desk.tone().to_owned(),
            desk: card.desk,
            items,
        })
    }

    /// Pause, or Resume while paused, for the session `session` on `machine`, where it's the
    /// person's own to pause; greyed while no watch of its is open to hear it.
    fn pause_item(&self, machine: &str, session: &str) -> Option<DeskMenuItem> {
        if !self.ours_to_pause(machine) {
            return None;
        }
        let watching = self.listening(machine, session) == Some(Listening::Online);
        Some(if self.paused(machine, session) {
            DeskMenuItem {
                action: DeskAction::Resume,
                title: RESUME.to_owned(),
                under: RESUME_UNDER.to_owned(),
                enabled: true,
                opens: None,
                copies: None,
                tone: None,
                icon: String::new(),
                aside: None,
                rule_before: false,
            }
        } else {
            DeskMenuItem {
                action: DeskAction::Pause,
                title: PAUSE.to_owned(),
                under: if watching { PAUSE_UNDER } else { NOT_WATCHING }.to_owned(),
                enabled: watching,
                opens: None,
                copies: None,
                tone: None,
                icon: String::new(),
                aside: None,
                rule_before: false,
            }
        })
    }

    /// Whose session `session` on `machine` is and its tool, `seated` as its desk says, as
    /// a coworker's page says it: `Henrik's Claude Code`, `your Codex`.
    fn whose_session(&self, machine: &str, session: &str, seated: Option<&str>) -> String {
        let owner = self
            .machine_owner(machine)
            .map_or_else(|| fold(machine), |owner| self.owner_name(owner));
        let tool = self
            .session_tools
            .get(session)
            .map(String::as_str)
            .or(seated);
        super::speaker::whose_tool(&owner, tool)
    }

    /// The lines that pause the session the row `key` stands for, or resume it when `paused`
    /// is false: an `x-zirc/pause` to its machine's nick, which its zircd takes only from
    /// the machine's owner. None for a row that isn't ours to pause.
    #[must_use]
    pub fn pause_desk(&self, key: &str, paused: bool) -> Vec<Line> {
        let Some(Seated {
            machine, session, ..
        }) = self.seated(key)
        else {
            return Vec::new();
        };
        if !self.ours_to_pause(&machine) {
            return Vec::new();
        }
        // Debug, as its machine's live list is, so apps show no line for it: what it did
        // shows on the session's row.
        let message = Message {
            level: Some(Level::Debug),
            ..Message::new("", Pause { session, paused }.event())
        };
        let Ok(body) = zirc_proto::encode(&message) else {
            return Vec::new();
        };
        vec![Line::new("PRIVMSG", [machine, body])]
    }
}
