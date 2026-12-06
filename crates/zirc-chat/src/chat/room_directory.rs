//! The office's room directory (the user's choice, 29 Nov 2026: the Rooms heading opens "every
//! room with what it's for, members, last activity, unread, New room"): the rooms the person's
//! in, in the sidebar's order, then the server's rooms they aren't in, to join, then the rooms
//! nothing was said in for [`QUIET_DAYS`], folded. Every word and count on it is said here, for
//! the web chat's page and any app that draws one.
//!
//! As the user chose it on 5 Dec 2026: no Unread column (a bold name and the signal square say
//! it, as the sidebar does, and no counts); each room's description under its name, the rooms
//! the person isn't in included (their topic as `LIST` said it); Zirc's own rooms tagged
//! ([`zirc_proto::own_room`]); quiet rooms folded, never archived; and a session's own room
//! left out, as it's under Sessions with its session.

use std::collections::BTreeMap;

use serde::Serialize;
use ts_rs::TS;

use super::org::roles_label;
use super::{Chat, ListOptions, ListRow, SidebarSection, ago_short, fold, members_label};

/// What heads the rooms the person's in.
pub const YOURS: &str = "Your rooms";
/// What heads the rooms the person isn't in.
pub const NOT_IN: &str = "Other rooms";
/// How many days of nothing said fold a room under [`quiet_heading`].
pub const QUIET_DAYS: i64 = 30;
/// What tags one of Zirc's own rooms ([`zirc_proto::own_room`]).
pub const ZIRCS: &str = "Zirc's";
/// Where a room's description would be, on a page with room for it, when it has none.
pub const NO_DESCRIPTION: &str = "No description";
/// Under the rooms, when a session's own room was left out of them.
pub const SESSION_ROOMS: &str = "Session rooms are under Sessions, with the session.";
/// What joins one of them.
pub const JOIN: &str = "Join";
/// The columns over the rooms: who's in each, when something was last said, what's unread.
pub const IN_IT: &str = "In it";
/// See [`IN_IT`].
pub const LAST_ACTIVITY: &str = "Last";

/// What heads `count` rooms nothing was said in for [`QUIET_DAYS`]: `Quiet for 30 days · 4`.
#[must_use]
pub fn quiet_heading(count: usize) -> String {
    format!("Quiet for {QUIET_DAYS} days · {count}")
}

/// What's known of the office's rooms beyond its conversations, each by folded name.
#[derive(Debug, Default)]
pub(super) struct Known {
    /// What each listed channel is for, its topic as `LIST` said it: the Rooms page's line
    /// under a room the person isn't in.
    pub(super) about: BTreeMap<String, String>,
    /// What the server keeps of each room it was asked about: what deleting one would
    /// delete ([`Chat::learn_room`]).
    pub(super) figures: BTreeMap<String, zirc_proto::rooms::Figures>,
}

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
    /// What a room's ⋯ is called, for a screen reader: [`super::MORE`].
    pub more: String,
    /// Over the rooms the person's in: [`YOURS`].
    pub yours_heading: String,
    /// The rooms the person's in, as the sidebar orders them.
    pub rooms: Vec<DirectoryRoom>,
    /// Over the rest, with how many: `Other rooms · 2`; `None` when there are none.
    pub others_heading: Option<String>,
    /// The rooms the person isn't in, as Browse rooms orders them ([`Chat::browse`]).
    pub others: Vec<DirectoryRoom>,
    /// Over the rooms nothing was said in for [`QUIET_DAYS`], with how many, which the page
    /// folds until it's pressed ([`quiet_heading`]); `None` when there are none.
    pub quiet_heading: Option<String>,
    /// Beside that heading while it's folded, their names: `login, drills, test`.
    pub quiet_names: Option<String>,
    /// Those rooms, the person's first: each still opens, joins or leaves as any other.
    pub quiet: Vec<DirectoryRoom>,
    /// [`NO_DESCRIPTION`], for a page with room to say so under a room with none.
    pub no_description: String,
    /// [`SESSION_ROOMS`], when a session's own room was left out; `None` otherwise.
    pub sessions_note: Option<String>,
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
    /// What it's for, its topic, as the room says it or, for one the person isn't in, as the
    /// server listed it; `None` where it has none.
    pub about: Option<String>,
    /// [`ZIRCS`], for one of Zirc's own rooms; `None` for a room people made.
    pub zircs: Option<String>,
    /// Who's in it: `3 members · 2 coworkers`; `None` where nobody is now.
    pub in_it: Option<String>,
    /// When something was last said in it, as every list says a time ([`ago_short`]): `5m`.
    pub last: Option<String>,
    /// Both in one line, where a row is a few lines and no table: `3 members · 5m`.
    pub line: Option<String>,
    /// Whether anything in it is unread: its name bold.
    pub unread: bool,
    /// [`JOIN`], for a room the person isn't in.
    pub join: Option<String>,
    /// Whether its ⋯ opens anything ([`Chat::room_edit`]): a room the person's in, or one
    /// they may delete.
    pub more: bool,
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

/// A room's name without its mark, which the page draws before it: `agents`.
fn title(name: &str) -> String {
    name.trim_start_matches('#').to_owned()
}

/// [`ZIRCS`], for one of Zirc's own rooms.
fn zircs(name: &str) -> Option<String> {
    zirc_proto::own_room(name).then(|| ZIRCS.to_owned())
}

impl Chat {
    /// Whether `name` is a session's own room, `#<machine>/<session>`: a channel under a
    /// machine's name, or under one a session of ours is known by. It's listed with its
    /// session, under Sessions, never among the rooms.
    #[must_use]
    pub fn is_session_room(&self, name: &str) -> bool {
        name.strip_prefix('#').is_some_and(|rest| {
            super::agent(rest).is_some_and(|(machine, _)| {
                self.is_machine(machine) || self.conversation(rest).is_some()
            })
        })
    }

    /// A room the person's in, `row` of the sidebar's, as the directory says it.
    fn directory_room(&self, row: ListRow) -> DirectoryRoom {
        let now = (self.clock)();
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
            zircs: zircs(&row.name),
            line: line(in_it.as_deref(), last.as_deref()),
            in_it,
            last,
            unread: row.unread,
            join: None,
            more: true,
            leave: Some(super::conversation_menu::LEAVE.to_owned()),
            leave_prompt: Some(self.leave_prompt(&row.name)),
            name: row.name,
        }
    }

    /// A room the person isn't in, `name` with `count` in it as the server listed it, as the
    /// directory says it.
    fn directory_other(&self, name: String, count: usize) -> DirectoryRoom {
        let in_it = (count > 0).then(|| members_label(count));
        let last = self
            .last_said(&name)
            .map(|at| ago_short(at, (self.clock)()));
        DirectoryRoom {
            title: title(&name),
            about: self.known_rooms.about.get(&fold(&name)).cloned(),
            zircs: zircs(&name),
            line: line(in_it.as_deref(), last.as_deref()),
            in_it,
            last,
            unread: false,
            join: Some(JOIN.to_owned()),
            more: self.room_delete(&name).is_some(),
            leave: None,
            leave_prompt: None,
            name,
        }
    }

    /// The office's room directory: see [`RoomDirectory`].
    #[must_use]
    pub fn room_directory(&self) -> RoomDirectory {
        let now = (self.clock)();
        // Nothing said for a month folds a room, but never one of Zirc's own, nor one
        // nothing is known to have been said in: a room made just now isn't quiet yet.
        let is_quiet = |name: &str| {
            !zirc_proto::own_room(name)
                && self
                    .last_said(name)
                    .is_some_and(|at| (now - at).num_days() >= QUIET_DAYS)
        };
        let mut sessions = false;
        let mut listed = |name: &str| {
            let session = self.is_session_room(name);
            sessions |= session;
            !session
        };
        let (mut rooms, mut quiet_rooms): (Vec<DirectoryRoom>, Vec<DirectoryRoom>) = self
            .sidebar_list(&ListOptions {
                tab: Some(SidebarSection::Channels),
            })
            .into_iter()
            .filter(|row| row.opens && row.joined && !row.direct && row.name.starts_with('#'))
            .filter(|row| listed(&row.name))
            .map(|row| self.directory_room(row))
            .partition(|room| !is_quiet(&room.name));
        let joined = |name: &str| {
            rooms
                .iter()
                .chain(&quiet_rooms)
                .any(|room| fold(&room.name) == fold(name))
        };
        let (mut others, mut quiet_others): (Vec<DirectoryRoom>, Vec<DirectoryRoom>) = self
            .browse()
            .into_iter()
            .filter(|(name, _)| !joined(name) && listed(name))
            .map(|(name, count)| self.directory_other(name, count))
            .partition(|room| !is_quiet(&room.name));
        // Too few to fold show where they'd be (the user's rule, 5 Dec 2026: "never hide fewer
        // than 4 items").
        if !zirc_proto::fold::folds(quiet_rooms.len() + quiet_others.len()) {
            rooms.append(&mut quiet_rooms);
            others.append(&mut quiet_others);
        }
        // The fold hides rooms without taking them away: the line counts them too.
        let quiet_yours = quiet_rooms.len();
        let quiet: Vec<DirectoryRoom> = quiet_rooms.into_iter().chain(quiet_others).collect();
        RoomDirectory {
            title: SidebarSection::Channels.label().to_owned(),
            line: format!(
                "{} · you're in {}",
                rooms_label(rooms.len() + others.len() + quiet.len()),
                rooms.len() + quiet_yours
            ),
            new_room: super::NEW_CHANNEL.to_owned(),
            room_heading: "Room".to_owned(),
            in_it_heading: IN_IT.to_owned(),
            last_heading: LAST_ACTIVITY.to_owned(),
            more: super::MORE.to_owned(),
            yours_heading: YOURS.to_owned(),
            others_heading: (!others.is_empty()).then(|| format!("{NOT_IN} · {}", others.len())),
            rooms,
            others,
            quiet_heading: (!quiet.is_empty()).then(|| quiet_heading(quiet.len())),
            quiet_names: (!quiet.is_empty()).then(|| {
                let names: Vec<&str> = quiet.iter().map(|room| room.title.as_str()).collect();
                names.join(", ")
            }),
            quiet,
            no_description: NO_DESCRIPTION.to_owned(),
            sessions_note: sessions.then(|| SESSION_ROOMS.to_owned()),
        }
    }
}
