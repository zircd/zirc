//! What zirc.dev's Office shows beside the conversation picked in its sidebar (boards K1 and
//! K4, the user's choice, 29 Nov 2026): the pick's context. For a room, what it's for, who's
//! in it now, what it heard today and who posts there; for a coworker, its page
//! ([`Chat::desk_page`]); for a session at no desk, its row; for a person, how they stand
//! and their sessions. Which of these a conversation is, and every word in them, is decided
//! here once, for every app that draws the Office as an app.

use chrono::FixedOffset;
use serde::Serialize;
use ts_rs::TS;

use super::face::Face;
use super::{Chat, DeskPage, EntryKind, OfficePerson, SessionPage, SessionRow, fold};

/// What opens the context beside the conversation, where it's a pane of its own (a phone's).
pub const DETAILS: &str = "Details";

/// What heads who's in a room now.
pub const HERE_NOW: &str = "Here now";

/// What heads what the office's room heard today, said in sentences ([`super::today_said`])
/// from the numbers the page brings.
pub const HEARD_TODAY: &str = "Today";

/// What heads who said something in a room lately.
pub const WHO_POSTS: &str = "Who posts here";

/// What heads a person's sessions.
pub const SESSIONS: &str = "Sessions";

/// The most faces a room's Here now shows before the rest are counted.
const FACES: usize = 8;

/// The most posters a room's Who posts here names.
const POSTERS: usize = 5;

/// What's beside the conversation picked ([`Chat::context`]).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(rename_all = "camelCase", tag = "kind")]
pub enum Context {
    /// A room's.
    Room {
        /// What it says.
        room: Box<RoomContext>,
    },
    /// A coworker's page.
    Coworker {
        /// Its nick, which Edit opens the page's form for.
        nick: String,
        /// What its page says.
        page: Box<DeskPage>,
    },
    /// A session's at no desk: its row on the Office.
    Desk {
        /// Its row.
        desk: Box<SessionRow>,
        /// What the column beside its conversation says ([`SessionPage`]).
        page: Box<SessionPage>,
    },
    /// A person's.
    Person {
        /// What it says.
        person: Box<PersonContext>,
    },
}

/// A room's context, top to bottom.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RoomContext {
    /// The room, `#agents`.
    pub name: String,
    /// Its name as the sidebar writes it: `# agents`.
    pub title: String,
    /// What it's for, which leads the column: its topic ([`Chat::channel_topic`]); `None`
    /// with none.
    pub about: Option<String>,
    /// What the conversation's header says under its name while this column is beside it:
    /// who and what's in it, `5 members · 4 coworkers` ([`Chat::channel_counts`]), its topic
    /// being the column's to say (the design review of 30 Nov 2026: the header says who and
    /// what, the column what it's for). `None` with none.
    pub header: Option<String>,
    /// [`HERE_NOW`] with how many: `Here now · 9`.
    pub here_heading: String,
    /// The faces of the people and coworkers here, the person's own among them.
    pub here: Vec<HereFace>,
    /// Whether every face of [`RoomContext::here`] is drawn round, a desk's as a person's:
    /// always, in this strip alone, where they overlap in one row (the user's choice, 6 Dec
    /// 2026). Everywhere else a person's face is round and a desk's or a session's square,
    /// so an app reads this, never decides it.
    pub here_round: bool,
    /// After them, as a last chip: how many more are here, people and sessions, `+26`;
    /// `None` when every face is shown.
    pub here_more: Option<String>,
    /// [`HEARD_TODAY`], over the sentences the page's numbers make ([`super::today_said`]), for the office's room alone
    /// ([`zirc_proto::AGENTS_CHANNEL`]), where CI and every session say how the day went;
    /// `None` for any other room.
    pub heard_today: Option<String>,
    /// [`WHO_POSTS`].
    pub posters_heading: String,
    /// Who said something in it lately, those who said most first, a few of them, each a
    /// chip: `CI`, `Lisa`, `ship`; none before anyone has.
    pub posters: Vec<String>,
    /// After them, as a last chip: how many more said something, `+4`; `None` when all are shown.
    pub posters_more: Option<String>,
}

/// A face in a room's Here now, with the name a screen reader says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct HereFace {
    /// Their nick.
    pub nick: String,
    /// Their name as shown.
    pub name: String,
    /// Their face.
    pub face: Face,
}

/// A person's context: their row on the Office, then their sessions at no desk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct PersonContext {
    /// Their row on the Office: face, name and how they stand, `Here · 2 sessions`.
    pub row: OfficePerson,
    /// Under their face and name, as a coworker's page has it ([`super::DeskPage`]'s
    /// `title_line`): `@bob · last seen Thu 11:50`, `@bob` while they're here (the user's
    /// choice, 4 Dec 2026).
    pub title_line: String,
    /// [`SESSIONS`], heading their sessions: `None` while they have none, when there's no
    /// such part (the design review, 4 Dec 2026: a person with no desk read "No sessions at
    /// a desk now").
    pub sessions_heading: Option<String>,
    /// Their sessions at no desk, as the Office lists them.
    pub sessions: Vec<SessionRow>,
}

impl Chat {
    /// What's beside the conversation `name` where it's picked in the Office's sidebar, times
    /// on a clock `offset` from UTC: a room's, a coworker's, a session's at no desk or a
    /// person's. `None` for anything else: the server's own conversation, a group.
    #[must_use]
    pub fn context(&self, name: &str, offset: FixedOffset) -> Option<Context> {
        if super::is_channel(name) {
            return self.room_context(name).map(|room| Context::Room {
                room: Box::new(room),
            });
        }
        if self.is_role(name) {
            return self.desk_page(name, offset).map(|page| Context::Coworker {
                nick: name.to_owned(),
                page: Box::new(page),
            });
        }
        let office = self.office(offset);
        let mut desks = office.sessions.into_iter().chain(office.sessions_folded);
        if super::conversation::agent(name).is_some() {
            return desks
                .find(|desk| fold(&desk.conversation) == fold(name))
                .map(|desk| Context::Desk {
                    page: Box::new(self.session_page(&desk, offset)),
                    desk: Box::new(desk),
                });
        }
        let row = office
            .people
            .into_iter()
            .chain(office.me)
            .find(|person| fold(&person.nick) == fold(name))?;
        let sessions: Vec<SessionRow> = desks
            .filter(|desk| {
                super::conversation::agent(&desk.conversation).is_some_and(|(machine, _)| {
                    self.machine_owner(machine)
                        .is_some_and(|owner| fold(owner) == fold(&row.nick))
                })
            })
            .collect();
        Some(Context::Person {
            person: Box::new(PersonContext {
                title_line: self.badge_handle(&row.nick, offset, (self.clock)()),
                row,
                sessions_heading: (!sessions.is_empty()).then(|| SESSIONS.to_owned()),
                sessions,
            }),
        })
    }

    /// The room `name`'s context: see [`RoomContext`]. `None` for a room not known.
    #[must_use]
    pub fn room_context(&self, name: &str) -> Option<RoomContext> {
        let conversation = self.conversation(name)?;
        let rows = self.people_rows(name);
        let mut here: Vec<HereFace> = rows
            .iter()
            .filter(|row| row.here && row.person.away.is_none())
            .map(|row| HereFace {
                nick: row.person.nick.clone(),
                name: row.person.name.clone(),
                face: self.face(&super::Avatar::Person {
                    nick: row.person.nick.clone(),
                }),
            })
            .collect();
        here.extend(
            self.coworker_members(name)
                .into_iter()
                .filter(|member| !member.vacant)
                .map(|member| HereFace {
                    nick: member.nick,
                    name: member.label,
                    face: member.face,
                }),
        );
        let sessions: usize = rows
            .iter()
            .flat_map(|row| &row.machines)
            .map(|machine| machine.sessions.len())
            .sum();
        let hidden = here.len().saturating_sub(FACES);
        here.truncate(FACES);
        let here_more = (hidden + sessions > 0).then(|| format!("+{}", hidden + sessions));
        let (posters, posters_more) = self.posters(&conversation.entries);
        Some(RoomContext {
            name: conversation.name.clone(),
            title: format!("# {}", name.trim_start_matches('#')),
            about: self.channel_topic(name),
            header: self.channel_counts(name),
            here_heading: format!("{HERE_NOW} · {}", here.len() + hidden + sessions),
            here,
            here_round: true,
            here_more,
            heard_today: (fold(name) == fold(zirc_proto::AGENTS_CHANNEL))
                .then(|| HEARD_TODAY.to_owned()),
            posters_heading: WHO_POSTS.to_owned(),
            posters,
            posters_more,
        })
    }

    /// Who said something in `entries`, those who said most first, by the names every row
    /// gives them (an app's label, a desk's name, a person's): the first few, and how many
    /// more. Sessions at no desk are named by the task each is on, a line apiece, so they're
    /// said last as one count, `3 sessions` (the user's choice, 6 Dec 2026).
    fn posters(&self, entries: &[super::Entry]) -> (Vec<String>, Option<String>) {
        let called = self.sessions_called();
        let mut said: Vec<(String, usize)> = Vec::new();
        let mut at_no_desk: Vec<(&str, &str)> = Vec::new();
        for entry in entries {
            let name = match &entry.kind {
                EntryKind::Zirc(message) => {
                    let label = super::view::app_label(&entry.from, Some(message));
                    let session = label.is_none()
                        && message.session != zirc_proto::NO_SESSION
                        && self.is_machine(&entry.from);
                    if session && self.desk_of(&entry.from, &message.session).is_none() {
                        let one = (entry.from.as_str(), message.session.as_str());
                        if !at_no_desk.contains(&one) {
                            at_no_desk.push(one);
                        }
                        continue;
                    }
                    label.or_else(|| {
                        session
                            .then(|| {
                                self.session_named(&called, &message.session, Some(&entry.from))
                            })
                            .flatten()
                    })
                }
                EntryKind::Message(_) | EntryKind::Action(_) | EntryKind::Notice(_) => None,
                _ => continue,
            };
            if entry.from.is_empty() {
                continue;
            }
            let name = name
                .or_else(|| self.app_of(&entry.from))
                .unwrap_or_else(|| self.shown_name(&entry.from));
            match said.iter_mut().find(|(known, _)| *known == name) {
                Some((_, count)) => *count += 1,
                None => said.push((name, 1)),
            }
        }
        // Most first; among equals, who spoke first.
        said.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        let more = said.len().saturating_sub(POSTERS);
        let mut names: Vec<String> = said
            .into_iter()
            .take(POSTERS)
            .map(|(name, _)| name)
            .collect();
        if !at_no_desk.is_empty() {
            names.push(zirc_proto::counted(at_no_desk.len(), "session", "sessions"));
        }
        (names, (more > 0).then(|| format!("+{more}")))
    }
}
