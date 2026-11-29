//! The Office as a badge board (the user's choices, 29 Nov 2026): on a wide screen the main pane
//! opens on the coworkers' staff badges with the hot desks as rows under them ([`Chat::office`]),
//! and a phone's bar is Office, Chats, Activity and You, the rooms and people having a tab of
//! their own ([`Chat::chats_page`], [`Chat::bar`]). Beside a room's or a person's conversation a
//! wide screen shows how the office stands ([`super::OfficeHealth::rows`]).

use serde::Serialize;
use ts_rs::TS;

use super::{Chat, ListOptions, ListRow, Office, SidebarSection, WideSidebar, badge_label};

/// The phone bar's tab for the rooms and the people: `Chats`.
pub const CHATS: &str = "Chats";

/// A tab of a phone's bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum BarTab {
    /// The badge board: coworkers, then hot desks.
    Office,
    /// The rooms, then the conversations with people ([`Chat::chats_page`]).
    Chats,
    /// Mentions, replies and reactions.
    Activity,
    /// The person's own page.
    You,
}

/// A tab of a phone's bar, its words and what it counts ([`Chat::bar`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct BarItem {
    /// Which it is.
    pub tab: BarTab,
    /// What it says: `Office`, `Chats`, `Activity`, `You`.
    pub title: String,
    /// What it counts: the Office its coworkers' and sessions' unread and the questions
    /// waiting for the person; Chats its rooms' and people's unread; Activity its unread rows.
    pub badge: u32,
    /// That count as drawn: `3`, `99+`; `None` for none.
    pub badge_label: Option<String>,
}

/// The Chats tab, top to bottom: the rooms, then the conversations with people and groups, as
/// the Channels and Messages tabs held them.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ChatsPage {
    /// The rooms, under their heading, as the sidebar lists them.
    pub rooms: Vec<ListRow>,
    /// What heads the people: `People`.
    pub people_heading: String,
    /// A row per conversation with a person or a group.
    pub people: Vec<ListRow>,
}

impl ChatsPage {
    /// The Chats tab from the lists `wide` already holds, so they aren't laid out twice.
    #[must_use]
    pub fn of(wide: &WideSidebar) -> Self {
        Self {
            rooms: wide.rooms.clone(),
            people_heading: wide.messages.people_heading.clone(),
            people: wide.messages.people.clone(),
        }
    }
}

impl Chat {
    /// The Chats tab: see [`ChatsPage`].
    #[must_use]
    pub fn chats_page(&self) -> ChatsPage {
        let messages = self.messages_page();
        ChatsPage {
            rooms: self.sidebar_list(&ListOptions {
                tab: Some(SidebarSection::Channels),
            }),
            people_heading: messages.people_heading,
            people: messages.people,
        }
    }

    /// A phone's bar, left to right (the user's choices, 29 Nov 2026): Office, Chats, Activity
    /// and You, each with what it counts, the Office's from `office` and Chats' from `chats`.
    #[must_use]
    pub fn bar(&self, office: &Office, chats: &ChatsPage) -> Vec<BarItem> {
        let chats_count: usize = chats
            .rooms
            .iter()
            .chain(&chats.people)
            .map(|row| row.badge as usize)
            .sum();
        let badges = self.badges();
        let questions = office.questions();
        // Every conversation's count is the Office's or Chats': what isn't a room's or a
        // person's is a coworker's or a session's.
        let office_count = (badges.total as usize).saturating_sub(chats_count) + questions;
        let item = |tab, title: &str, count: usize| BarItem {
            tab,
            title: title.to_owned(),
            badge: u32::try_from(count).unwrap_or(u32::MAX),
            badge_label: (count > 0).then(|| badge_label(count)),
        };
        vec![
            item(BarTab::Office, super::office::OFFICE, office_count),
            item(BarTab::Chats, CHATS, chats_count),
            item(
                BarTab::Activity,
                super::words::ACTIVITY,
                badges.activity as usize,
            ),
            item(BarTab::You, super::words::YOU_PAGE, 0),
        ]
    }
}
