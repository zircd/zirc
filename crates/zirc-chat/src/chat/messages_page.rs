//! The phones' Messages tab (the user's choice, 28 Nov 2026, review board 4 "Messages:
//! people, then coworkers"): the person's conversations with people, then with coworkers.
//! Their sessions' conversations live on their desks in the Office, so the list leaves them
//! out and says where they are, with a link there; machines' own threads and zirc's own
//! messages leave it too.

use serde::Serialize;
use ts_rs::TS;

use super::SidebarSection;
use super::face::Face;
use super::sidebar::{ListKind, ListOptions, ListRow};
use super::{Chat, DirectKind};

/// What heads the conversations with people: the word every list heads people with.
pub const PEOPLE: &str = super::plain::PEOPLE_SECTION;

/// What says where the person's sessions' conversations went.
pub const ON_THEIR_DESKS: &str = "Your sessions' conversations are on their desks";

/// The link beside it, which opens the Office.
pub const TO_THE_OFFICE: &str = "Office ›";

/// The Messages tab, top to bottom ([`Chat::messages_page`]).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct MessagesPage {
    /// [`PEOPLE`].
    pub people_heading: String,
    /// A row per conversation with a person or a group, as the sidebar lists them.
    pub people: Vec<ListRow>,
    /// What heads the coworkers: [`super::office::COWORKERS`].
    pub coworkers_heading: String,
    /// A row per conversation with a coworker.
    pub coworkers: Vec<ListRow>,
    /// Under them, while any of the person's sessions has a conversation: where those went.
    pub desks: Option<DesksLink>,
}

/// The line saying the person's sessions' conversations are on their desks, which opens the
/// Office.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DesksLink {
    /// One of the sessions' faces, dimmed, as a hot desk's is.
    pub face: Option<Face>,
    /// [`ON_THEIR_DESKS`].
    pub text: String,
    /// [`TO_THE_OFFICE`], which opens the Office tab.
    pub link: String,
}

impl Chat {
    /// The Messages tab: see [`MessagesPage`].
    #[must_use]
    pub fn messages_page(&self) -> MessagesPage {
        let rows = self.sidebar_list(&ListOptions {
            tab: Some(SidebarSection::Direct),
        });
        let mut people = Vec::new();
        let mut coworkers = Vec::new();
        let mut sessions: Vec<ListRow> = Vec::new();
        for row in rows {
            if row.kind != ListKind::Conversation || !row.direct {
                continue;
            }
            if self.is_role(&row.name) {
                coworkers.push(row);
                continue;
            }
            match row.direct_kind {
                Some(DirectKind::Person | DirectKind::Group) if !self.is_app(&row.name) => {
                    people.push(row);
                }
                Some(DirectKind::Agent) => sessions.push(row),
                _ => {}
            }
        }
        let desks = sessions.first().map(|row| DesksLink {
            face: row.faces.first().cloned(),
            text: ON_THEIR_DESKS.to_owned(),
            link: TO_THE_OFFICE.to_owned(),
        });
        MessagesPage {
            people_heading: PEOPLE.to_owned(),
            people,
            coworkers_heading: super::office::COWORKERS.to_owned(),
            coworkers,
            desks,
        }
    }
}
