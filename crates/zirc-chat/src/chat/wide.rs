//! The sidebar at desktop width, the Mac's and the web chat's alike (the mocks W1 `WideMac` and
//! W2 `WideWeb`; the user's choice, 28 Nov 2026): one list where the phones have tabs. Atop it
//! the places, the Office and Activity, each with its count; then the rooms; then the phones'
//! Messages page (board 4, the user's choice, 28 Nov 2026): people, then coworkers, the
//! person's sessions' conversations being on their desks in the Office; You stays at its foot,
//! as it is. What's open beside the Office, a conversation or a question, is the app's.

use serde::Serialize;
use ts_rs::TS;

use super::{Chat, ListOptions, ListRow, MessagesPage, Office, SidebarSection};

/// What a place atop the wide sidebar opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum PlaceKind {
    /// The Office ([`Chat::office`]), what's opened beside it next to it.
    Office,
    /// Activity: mentions, replies and reactions ([`Chat::activity`]).
    Activity,
}

/// A place atop the wide sidebar: its words and its count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct Place {
    /// What it opens.
    pub kind: PlaceKind,
    /// `Office`, `Activity`.
    pub title: String,
    /// What it counts, at its end: the Office's sessions at work (`4 working`), Activity's
    /// unread rows (`3`); `None` for nothing to count.
    pub count: Option<String>,
}

/// The wide sidebar, top to bottom ([`Chat::wide_sidebar`]).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct WideSidebar {
    /// The Office, then Activity.
    pub places: Vec<Place>,
    /// The rooms, under their heading, as the sidebar lists them ([`Chat::sidebar_list`]).
    pub rooms: Vec<ListRow>,
    /// The phones' Messages page (board 4): people, then coworkers, and where the person's
    /// sessions' conversations went ([`Chat::messages_page`]).
    pub messages: MessagesPage,
}

impl Chat {
    /// The sidebar at desktop width, top to bottom (the user's choice, 28 Nov 2026): the
    /// places, the rooms, then the people and the coworkers, from the `office` the app draws
    /// beside it ([`Chat::office`]), so it isn't laid out twice.
    #[must_use]
    pub fn wide_sidebar(&self, office: &Office) -> WideSidebar {
        let activity = self.activity_unread();
        WideSidebar {
            places: vec![
                Place {
                    kind: PlaceKind::Office,
                    title: super::office::OFFICE.to_owned(),
                    count: office.working.clone(),
                },
                Place {
                    kind: PlaceKind::Activity,
                    title: super::words::ACTIVITY.to_owned(),
                    count: (activity > 0).then(|| activity.to_string()),
                },
            ],
            rooms: self.sidebar_list(&ListOptions {
                tab: Some(SidebarSection::Channels),
            }),
            messages: self.messages_page(),
        }
    }
}
