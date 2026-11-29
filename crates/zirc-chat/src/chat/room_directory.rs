//! The office's room directory (the user's choice, 29 Nov 2026: the Rooms heading opens "every
//! room with what it's for, members, last activity, unread, New room"): the rooms the person's
//! in, in the sidebar's order, then the server's rooms they aren't in, to join. Every word and
//! count on it is said here, for the web chat's page and any app that draws one.

use serde::Serialize;
use ts_rs::TS;

use super::org::roles_label;
use super::{Chat, ListOptions, ListRow, SidebarSection, ago_short, fold, members_label};

/// What heads the rooms the person isn't in.
pub const NOT_IN: &str = "Rooms you're not in";
/// What joins one of them.
pub const JOIN: &str = "Join";
/// The columns over the rooms: who's in each, when something was last said, what's unread.
pub const IN_IT: &str = "In it";
/// See [`IN_IT`].
pub const LAST_ACTIVITY: &str = "Last activity";
/// See [`IN_IT`].
pub const UNREAD: &str = "Unread";

/// The room directory ([`Chat::room_directory`]), top to bottom.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RoomDirectory {
    /// Its title, the sidebar's word for its rooms: `Rooms`.
    pub title: String,
    /// Beside it, how many there are and how many the person's in: `6 rooms · you're in 4`.
    pub line: String,
    /// What makes a room: [`super::NEW_CHANNEL`].
    pub new_room: String,
    /// The column over each room's name: `Room`.
    pub room_heading: String,
    /// [`IN_IT`].
    pub in_it_heading: String,
    /// [`LAST_ACTIVITY`].
    pub last_heading: String,
    /// [`UNREAD`].
    pub unread_heading: String,
    /// What a room's ⋯ is called, for a screen reader: [`super::MORE`].
    pub more: String,
    /// The rooms the person's in, as the sidebar orders them.
    pub rooms: Vec<DirectoryRoom>,
    /// Over the rest, with how many: `Rooms you're not in · 2`; `None` when there are none.
    pub others_heading: Option<String>,
    /// The rooms the person isn't in, as Browse rooms orders them ([`Chat::browse`]).
    pub others: Vec<DirectoryRoom>,
}

/// A room in the directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DirectoryRoom {
    /// The room, `#agents`: what its row opens ([`Chat::open`]), joining it where the
    /// person isn't in it.
    pub name: String,
    /// Its name without the mark, which the page draws before it: `agents`.
    pub title: String,
    /// What it's for, its topic; `None` where it has none, or the person isn't in it.
    pub about: Option<String>,
    /// Who's in it: `3 members · 2 coworkers`; `None` where nobody is now.
    pub in_it: Option<String>,
    /// When something was last said in it, as every list says a time ([`ago_short`]): `5m`.
    pub last: Option<String>,
    /// Both in one line, where a row is a few lines and no table: `3 members · 5m`.
    pub line: Option<String>,
    /// Whether anything in it is unread: its name bold.
    pub unread: bool,
    /// Its count, as the sidebar's badge says it (`3`, `99+`); `None` with nothing new.
    pub badge: Option<String>,
    /// [`JOIN`], for a room the person isn't in.
    pub join: Option<String>,
    /// What leaves it, for a room the person's in: [`super::conversation_menu::LEAVE`], asked first in
    /// [`DirectoryRoom::leave_prompt`]'s words.
    pub leave: Option<String>,
    /// What to ask before leaving ([`Chat::leave_prompt`]).
    pub leave_prompt: Option<String>,
}

/// `count` rooms: `1 room`, `6 rooms`.
fn rooms_label(count: usize) -> String {
    match count {
        1 => "1 room".to_owned(),
        n => format!("{n} rooms"),
    }
}

/// Who's in a room and when it last heard something, in one line.
fn line(in_it: Option<&str>, last: Option<&str>) -> Option<String> {
    let parts: Vec<&str> = [in_it, last].into_iter().flatten().collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

impl Chat {
    /// The office's room directory: see [`RoomDirectory`].
    #[must_use]
    pub fn room_directory(&self) -> RoomDirectory {
        let now = (self.clock)();
        let title = |name: &str| name.trim_start_matches('#').to_owned();
        let rooms: Vec<DirectoryRoom> = self
            .sidebar_list(&ListOptions {
                tab: Some(SidebarSection::Channels),
            })
            .into_iter()
            .filter(|row| row.opens && row.joined && !row.direct && row.name.starts_with('#'))
            .map(|row: ListRow| {
                let members = self.member_count(&row.name);
                let coworkers = self.coworker_members(&row.name).len();
                let in_it: Vec<String> = [
                    (members > 0).then(|| members_label(members)),
                    (coworkers > 0).then(|| roles_label(coworkers)),
                ]
                .into_iter()
                .flatten()
                .collect();
                let in_it = (!in_it.is_empty()).then(|| in_it.join(" · "));
                let last = self.last_said(&row.name).map(|at| ago_short(at, now));
                DirectoryRoom {
                    title: title(&row.name),
                    about: self
                        .conversation(&row.name)
                        .and_then(|room| room.topic.as_deref())
                        .map(str::trim)
                        .filter(|topic| !topic.is_empty())
                        .map(str::to_owned),
                    line: line(in_it.as_deref(), last.as_deref()),
                    in_it,
                    last,
                    unread: row.unread,
                    badge: row.badge_label,
                    join: None,
                    leave: Some(super::conversation_menu::LEAVE.to_owned()),
                    leave_prompt: Some(self.leave_prompt(&row.name)),
                    name: row.name,
                }
            })
            .collect();
        let others: Vec<DirectoryRoom> = self
            .browse()
            .into_iter()
            .filter(|(name, _)| !rooms.iter().any(|room| fold(&room.name) == fold(name)))
            .map(|(name, count)| {
                let in_it = (count > 0).then(|| members_label(count));
                let last = self.last_said(&name).map(|at| ago_short(at, now));
                DirectoryRoom {
                    title: title(&name),
                    about: None,
                    line: line(in_it.as_deref(), last.as_deref()),
                    in_it,
                    last,
                    unread: false,
                    badge: None,
                    join: Some(JOIN.to_owned()),
                    leave: None,
                    leave_prompt: None,
                    name,
                }
            })
            .collect();
        RoomDirectory {
            title: SidebarSection::Channels.label().to_owned(),
            line: format!(
                "{} · you're in {}",
                rooms_label(rooms.len() + others.len()),
                rooms.len()
            ),
            new_room: super::NEW_CHANNEL.to_owned(),
            room_heading: "Room".to_owned(),
            in_it_heading: IN_IT.to_owned(),
            last_heading: LAST_ACTIVITY.to_owned(),
            unread_heading: UNREAD.to_owned(),
            more: super::MORE.to_owned(),
            others_heading: (!others.is_empty()).then(|| format!("{NOT_IN} · {}", others.len())),
            rooms,
            others,
        }
    }
}
