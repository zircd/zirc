//! The rooms along the top of zirc.dev's Office (board E5, the user's choice, 28 Nov 2026): the
//! rooms that matter as tabs, `#agents` first, then `#ops`, `#general` and `#gotchas` where the
//! person's in them, each with its count; the rest of the rooms they're in under [`ALL_ROOMS`],
//! a menu, in the sidebar's order. The room open is marked. Pressing one opens it
//! ([`Chat::open`]), in the live room under the tabs.

use serde::Serialize;
use ts_rs::TS;

use super::{Chat, ListOptions, ListRow, SidebarSection, fold};

/// What opens the rest of the rooms, beside the tabs.
pub const ALL_ROOMS: &str = "All rooms";

/// What `1 more room` and `2 more rooms` count, after their number.
pub const MORE_ROOMS: (&str, &str) = ("room", "rooms");

/// The rooms that are tabs, in this order, where the person's in them.
pub const FIRST_ROOMS: [&str; 4] = ["#agents", "#ops", "#general", "#gotchas"];

/// The Office's rooms ([`Chat::room_tabs`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RoomTabs {
    /// What heads them where they're a list, as zirc.dev's Office's sidebar has them: `Rooms`,
    /// the sidebar's word for them ([`SidebarSection::label`]).
    pub heading: String,
    /// The tabs, [`FIRST_ROOMS`]'s order.
    pub tabs: Vec<RoomTab>,
    /// What opens the rest: [`ALL_ROOMS`].
    pub all: String,
    /// The rest of the rooms the person's in, as the sidebar lists them.
    pub rest: Vec<RoomTab>,
    /// The rooms a sidebar lists (the user's choice, 30 Nov 2026: a few rows, then how many
    /// more): [`RoomTabs::tabs`], then any of the rest with something unread, which never
    /// hides.
    pub shown: Vec<RoomTab>,
    /// Under them, what opens the others: `2 more rooms`. `None` when every room is shown.
    pub more: Option<String>,
    /// The others: the rest with nothing unread.
    pub hidden: Vec<RoomTab>,
    /// Beside the heading while the person is in no room at all, [`super::words::NONE_YET`], as
    /// People, Coworkers and Sessions say theirs ([`super::Office::people_none`]): what an
    /// app shows, never a test of its own (the design review, 1 Dec 2026).
    pub none: Option<String>,
    /// What the rooms' heading says beside it while they're folded: how many have something
    /// unread, `2 unread`; never that one asked, as no room asks.
    pub fold: super::SectionFold,
}

/// What a room's row is, in its label after its name: `web, room, …`.
pub const ROOM: &str = "room";

/// A room among the Office's tabs, or under [`RoomTabs::all`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RoomTab {
    /// The room, `#agents`: what pressing it opens.
    pub name: String,
    /// What it says: `# agents`, as the mock writes a room's name on a tab.
    pub title: String,
    /// Whether anything in it is unread: its name bold.
    pub unread: bool,
    /// Whether it's the room open.
    pub shown: bool,
    /// When its newest line was, as every list says a time: `4m`. `None` before anything's
    /// said in it.
    pub when: Option<String>,
    /// Its newest line, its sender named: `Raj: master is red` ([`Chat::preview`]).
    pub words: String,
    /// Line two whole, muted under its name, as a coworker's and a session's row has it (the
    /// user's choice, 30 Nov 2026, one row shape for the sidebar): `4m · Raj: master is red`
    /// ([`super::line_two`]).
    pub line: String,
    /// What a screen reader says of the row: its name without the `#`, which one says
    /// "number", that it's a room, then line two, `web, room, 4m · Raj: master is red` (the
    /// iPhone's review, 1 Dec 2026).
    pub label: String,
}

impl Chat {
    /// The Office's rooms: the ones that matter as tabs, the rest of those the person's in
    /// under [`ALL_ROOMS`].
    #[must_use]
    pub fn room_tabs(&self) -> RoomTabs {
        let shown = fold(&self.selected().name);
        let rooms: Vec<ListRow> = self
            .sidebar_list(&ListOptions {
                tab: Some(SidebarSection::Channels),
            })
            .into_iter()
            .filter(|row| row.opens && row.joined && !row.direct && row.name.starts_with('#'))
            .collect();
        let now = (self.clock)();
        let tab = |row: &ListRow| {
            let latest = self.preview(&row.name);
            let when = latest
                .as_ref()
                .map(|latest| super::ago_short(latest.at, now));
            let words = latest.map(|latest| latest.text).unwrap_or_default();
            let line = super::line_two(when.as_deref(), &words);
            let label = [
                row.name.trim_start_matches('#'),
                ROOM,
                &super::office_row::spoken(&line),
            ]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
            RoomTab {
                label,
                name: row.name.clone(),
                title: format!("# {}", row.name.trim_start_matches('#')),
                unread: row.unread,
                shown: fold(&row.name) == shown,
                line,
                when,
                words,
            }
        };
        let first = |row: &ListRow| {
            FIRST_ROOMS
                .iter()
                .position(|first| fold(first) == fold(&row.name))
        };
        let mut tabs: Vec<(usize, RoomTab)> = rooms
            .iter()
            .filter_map(|row| Some((first(row)?, tab(row))))
            .collect();
        tabs.sort_by_key(|(at, _)| *at);
        let tabs: Vec<RoomTab> = tabs.into_iter().map(|(_, tab)| tab).collect();
        let rest: Vec<RoomTab> = rooms
            .iter()
            .filter(|row| first(row).is_none())
            .map(tab)
            .collect();
        let (mut pinned, mut hidden): (Vec<RoomTab>, Vec<RoomTab>) =
            rest.iter().cloned().partition(|room| room.unread);
        // Too few to fold show (the user's rule, 5 Dec 2026: "never hide fewer than 4 items").
        if !zirc_proto::fold::folds(hidden.len()) {
            pinned.clone_from(&rest);
            hidden.clear();
        }
        let unread = tabs.iter().chain(&rest).filter(|room| room.unread).count();
        RoomTabs {
            heading: SidebarSection::Channels.label().to_owned(),
            shown: tabs.iter().cloned().chain(pinned).collect(),
            more: super::office::more_count(hidden.len(), Some(MORE_ROOMS)),
            none: (tabs.is_empty() && rest.is_empty()).then(|| super::words::NONE_YET.to_owned()),
            hidden,
            fold: super::SectionFold::of(
                SidebarSection::Channels.label(),
                Some(super::HeadingOpens::Rooms),
                (unread > 0).then(|| format!("{unread} unread")),
                None,
            ),
            tabs,
            all: ALL_ROOMS.to_owned(),
            rest,
        }
    }
}
