//! A room opened from the Rooms page, to change it (the user's choice, 5 Dec 2026: a row's ⋯
//! opens it in place, a sheet on a phone): its name, its description, Leave, and for an
//! owner Delete, which asks first in [`RoomDelete`]'s words. Every word, and who's
//! offered what, is said here; who may is the server's to decide ([`zirc_proto::rooms`]), and
//! what's left out here only spares a press it would refuse.
//!
//! - **Name**: shown, and fixed. One of Zirc's own rooms says why ([`NAME_FIXED`]).
//! - **Description**: the room's topic, which anyone in it changes ([`Chat::describe_room`]).
//! - **Leave**: as everywhere, asked first ([`Chat::leave_prompt`]).
//! - **Delete…**: an owner's, never of Zirc's own rooms. There's no archive: a room nobody
//!   speaks in folds on the page ([`super::room_directory`]), and this is the one way to
//!   tidy one away.

use chrono::{DateTime, Utc};
use serde::Serialize;
use ts_rs::TS;
use zirc_proto::role::Role;
use zirc_proto::rooms::{Figures, SNAPSHOT_DAYS};

use super::profile::day_when;
use super::{Chat, fold};

/// What the room's name is under.
pub const NAME: &str = "Name";
/// Why one of Zirc's own rooms keeps its name.
pub const NAME_FIXED: &str = "Zirc's room: its name is fixed";
/// What the room's description, its topic, is under.
pub const DESCRIPTION: &str = "Description";
/// Under the description's field.
pub const DESCRIPTION_HINT: &str =
    "Shown under its name here and atop the room. Anyone in it can change it.";
/// What opens [`RoomDelete`].
pub const DELETE: &str = "Delete…";
/// What deletes the room, once its name is typed.
pub const DELETE_BUTTON: &str = "Delete room and history";

/// A room opened to change it ([`Chat::room_edit`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RoomEdit {
    /// The room, `#support`: what each action here is asked of.
    pub name: String,
    /// Its name without the mark, which the page draws before it: `support`.
    pub title: String,
    /// [`NAME`].
    pub name_label: String,
    /// Why its name is fixed, for one of Zirc's own rooms: [`NAME_FIXED`].
    pub name_fixed: Option<String>,
    /// [`DESCRIPTION`].
    pub about_label: String,
    /// Its description as it stands, empty with none.
    pub about: String,
    /// [`DESCRIPTION_HINT`].
    pub about_hint: String,
    /// Whether the person may change the description: anyone in the room.
    pub describes: bool,
    /// What leaves it, for a room the person's in.
    pub leave: Option<String>,
    /// What to ask before leaving ([`Chat::leave_prompt`]).
    pub leave_prompt: Option<String>,
    /// [`DELETE`], where the person may delete it; `None` elsewhere.
    pub delete: Option<String>,
    /// What keeps the fields' changes.
    pub save: String,
    /// What closes it with nothing changed.
    pub cancel: String,
}

/// What's asked before a room is deleted ([`Chat::room_delete`]), top to bottom.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RoomDelete {
    /// The room, `#media-test`.
    pub name: String,
    /// `Delete #media-test and everything said in it?`
    pub ask: String,
    /// What goes, a line each: how much was said and when, who loses it, what stops.
    pub lines: Vec<String>,
    /// That it can't be undone, and how long the server's snapshots keep a copy.
    pub undone: String,
    /// Over the field the room's name is typed in: `Type media-test to delete it`.
    pub type_hint: String,
    /// What's to be typed, the room's name without its mark: [`RoomDelete::typed`] says
    /// whether it was.
    pub word: String,
    /// [`DELETE_BUTTON`], pressable once the name is typed.
    pub button: String,
    /// What closes it with the room kept.
    pub cancel: String,
}

impl RoomDelete {
    /// Whether `typed` is the room's name, so the button may be pressed: as written, but for
    /// its case, a leading `#` and the space around it.
    #[must_use]
    pub fn typed(&self, typed: &str) -> bool {
        typed
            .trim()
            .trim_start_matches('#')
            .eq_ignore_ascii_case(&self.word)
    }
}

/// How much was said in a room and when, as the first of [`RoomDelete::lines`] says it, on
/// the app's clock: `214 messages, 12 Oct – 2 Nov, and the files shared in them`.
fn said(figures: &Figures, now: DateTime<Utc>) -> String {
    let now = crate::clock::local(now).naive_local();
    let day = |at: i64| {
        DateTime::from_timestamp(at, 0)
            .map(|at| day_when(crate::clock::local(at).naive_local(), now))
    };
    let count = match figures.messages {
        0 => return "Nothing was said in it".to_owned(),
        1 => "1 message".to_owned(),
        n => format!("{n} messages"),
    };
    let when = match (figures.first.and_then(day), figures.last.and_then(day)) {
        (Some(first), Some(last)) if first == last => format!(", {first}"),
        (Some(first), Some(last)) => format!(", {first} – {last}"),
        (Some(only), None) | (None, Some(only)) => format!(", {only}"),
        (None, None) => String::new(),
    };
    format!("{count}{when}, and the files shared in them")
}

impl Chat {
    /// Our role in the organisation, as zirc.dev told the app ([`Chat::set_role`]).
    fn role(&self) -> Role {
        if self.owner {
            Role::Owner
        } else if self.admin {
            Role::Admin
        } else {
            Role::Member
        }
    }

    /// Takes in what `figures.name`'s server keeps of it, as its content API says
    /// ([`zirc_proto::rooms::PATH`]): what deleting it would delete.
    pub fn learn_room(&mut self, figures: Figures) {
        self.known_rooms
            .figures
            .insert(fold(&figures.name), figures);
    }

    /// The room `name` opened to change it: see [`RoomEdit`]. `None` for what's no room of
    /// the office's: a conversation with someone, a group, a session's own room.
    #[must_use]
    pub fn room_edit(&self, name: &str) -> Option<RoomEdit> {
        if !name.starts_with('#') || super::is_group(name) || self.is_session_room(name) {
            return None;
        }
        let room = self.conversation(name);
        let joined = room.is_some_and(|room| room.joined);
        let about = room
            .and_then(|room| room.topic.as_deref())
            .map(str::trim)
            .filter(|topic| !topic.is_empty())
            .map(str::to_owned)
            .or_else(|| self.known_rooms.about.get(&fold(name)).cloned())
            .unwrap_or_default();
        Some(RoomEdit {
            name: name.to_owned(),
            title: name.trim_start_matches('#').to_owned(),
            name_label: NAME.to_owned(),
            name_fixed: zirc_proto::own_room(name).then(|| NAME_FIXED.to_owned()),
            about_label: DESCRIPTION.to_owned(),
            about,
            about_hint: DESCRIPTION_HINT.to_owned(),
            describes: joined,
            leave: joined.then(|| super::conversation_menu::LEAVE.to_owned()),
            leave_prompt: joined.then(|| self.leave_prompt(name)),
            delete: zirc_proto::rooms::may_delete(self.role(), name).then(|| DELETE.to_owned()),
            save: super::words::SAVE.to_owned(),
            cancel: super::words::CANCEL.to_owned(),
        })
    }

    /// What to ask before deleting the room `name`, for whoever may ([`RoomEdit::delete`]):
    /// see [`RoomDelete`]. Its first line says how much goes once the server has told
    /// ([`Chat::learn_room`]), and only that everything does until then.
    #[must_use]
    pub fn room_delete(&self, name: &str) -> Option<RoomDelete> {
        if !zirc_proto::rooms::may_delete(self.role(), name) || self.room_edit(name).is_none() {
            return None;
        }
        let word = name.trim_start_matches('#').to_owned();
        let said = self.known_rooms.figures.get(&fold(name)).map_or_else(
            || "Everything said in it, and the files shared in it".to_owned(),
            |figures| said(figures, (self.clock)()),
        );
        Some(RoomDelete {
            name: name.to_owned(),
            ask: format!("Delete {name} and everything said in it?"),
            lines: vec![
                said,
                "For everyone: nobody can open it, and its name can't be used again".to_owned(),
                "Sessions told to watch it stop hearing it".to_owned(),
            ],
            undone: format!(
                "This can't be undone. The server's daily snapshots keep a copy for {SNAPSHOT_DAYS} days, then it's gone."
            ),
            type_hint: format!("Type {word} to delete it"),
            word,
            button: DELETE_BUTTON.to_owned(),
            cancel: super::words::CANCEL.to_owned(),
        })
    }

    /// Sets the room `name`'s description, its topic, to `about`, or to none when it's
    /// empty: what [`RoomEdit`]'s Save sends when the field changed. Nothing when it's as it
    /// was, or we aren't in the room.
    pub fn describe_room(&mut self, name: &str, about: &str) -> Vec<zirc_line::Line> {
        let about = about.trim();
        let Some(room) = self.conversation(name).filter(|room| room.joined) else {
            return Vec::new();
        };
        if room.topic.as_deref().map_or("", str::trim) == about {
            return Vec::new();
        }
        vec![zirc_line::Line::new(
            "TOPIC",
            [name.to_owned(), about.to_owned()],
        )]
    }

    /// The server deleted the room `name` with everything said in it
    /// ([`zirc_proto::rooms::Deleted`]): it's gone from every list here at once, without
    /// waiting to be put out of it.
    pub fn room_deleted(&mut self, name: &str) {
        self.known_rooms.figures.remove(&fold(name));
        self.known_rooms.about.remove(&fold(name));
        self.listed.retain(|(listed, _)| fold(listed) != fold(name));
        if let Some(at) = self.position(name) {
            // Not ours to leave any more: forgotten, as a room we'd left is when closed.
            self.conversations[at].joined = false;
            let _ = self.close(at);
        }
    }
}
