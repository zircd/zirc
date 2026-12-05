//! A room opened from the Rooms page, to change it (the user's choice, 5 Dec 2026: a row's ⋯
//! opens it in place, a sheet on a phone): its name, its description, who it's for, Leave,
//! and for an owner Delete, which asks first in [`RoomDelete`]'s words. Every word, and who's
//! offered what, is said here; who may is the server's to decide ([`zirc_proto::rooms`]), and
//! what's left out here only spares a press it would refuse.
//!
//! - **Name**: shown, and fixed: a room's name never changes ([`NAME_KEPT`]), and one of
//!   Zirc's own rooms says whose it is ([`NAME_FIXED`]).
//! - **Description**: the room's topic, which anyone in it changes, through its server
//!   ([`Chat::room_change`]): Ergo itself lets only a room's ops.
//! - **Who it's for**: everyone in the office, or only who's added, an owner's to choose
//!   and never of Zirc's own rooms ([`RoomAudience`]). Nobody else is shown it: only an
//!   owner is told how a room stands ([`Chat::learn_room`]).
//! - **Leave**: as everywhere, asked first ([`Chat::leave_prompt`]).
//! - **Delete…**: an owner's, never of Zirc's own rooms. There's no archive: a room nobody
//!   speaks in folds on the page ([`super::room_directory`]), and this is the one way to
//!   tidy one away.

use chrono::{DateTime, Utc};
use serde::Serialize;
use ts_rs::TS;
use zirc_proto::role::Role;
use zirc_proto::rooms::{Change, Figures, SNAPSHOT_DAYS, may_set_audience};

use super::profile::day_when;
use super::{Chat, fold};

/// What the room's name is under.
pub const NAME: &str = "Name";
/// Why one of Zirc's own rooms keeps its name.
pub const NAME_FIXED: &str = "Zirc's room: its name is fixed";
/// That any other room keeps its name too.
pub const NAME_KEPT: &str = "A room keeps its name";
/// What who a room is for is under.
pub const AUDIENCE: &str = "Who it's for";
/// A room anyone in the office sees among the rooms and joins.
pub const EVERYONE: &str = "Everyone in the office";
/// Under [`EVERYONE`], chosen.
pub const EVERYONE_NOTE: &str = "Anyone in the office can see it and join.";
/// A room only who's added sees and joins.
pub const ONLY_ADDED: &str = "Only who's added";
/// Under [`ONLY_ADDED`], chosen: what it does, and how people are added today.
pub const ONLY_ADDED_NOTE: &str = "Nobody else can see it or join. Whoever's in it now stays. \
     To add someone, type /invite and their name in the room: they join from the note \
     they get, and their sessions can a few minutes later.";
/// Who chooses who a room is for.
pub const AUDIENCE_HINT: &str = "Owners choose this.";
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
    /// That its name is fixed: [`NAME_FIXED`] for one of Zirc's own rooms, [`NAME_KEPT`]
    /// for any other.
    pub name_fixed: String,
    /// [`DESCRIPTION`].
    pub about_label: String,
    /// Its description as it stands, empty with none.
    pub about: String,
    /// [`DESCRIPTION_HINT`].
    pub about_hint: String,
    /// Whether the person may change the description: anyone in the room.
    pub describes: bool,
    /// Who it's for, where the person may choose and the server has said how it stands;
    /// `None` elsewhere.
    pub audience: Option<RoomAudience>,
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

/// Who a room is for, as its opened room lets an owner choose ([`RoomEdit::audience`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RoomAudience {
    /// [`AUDIENCE`].
    pub label: String,
    /// The choices in order: everyone in the office, then only who's added.
    pub choices: Vec<RoomAudienceChoice>,
    /// [`AUDIENCE_HINT`].
    pub hint: String,
}

/// One of [`RoomAudience::choices`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RoomAudienceChoice {
    /// What it's called: [`EVERYONE`] or [`ONLY_ADDED`].
    pub label: String,
    /// What choosing it does, shown under the choices while it's the one chosen.
    pub note: String,
    /// What [`Chat::room_change`] takes for it: whether the room is only for who's added.
    pub only_added: bool,
    /// Whether the room stands so now.
    pub chosen: bool,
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
    /// Whether `typed` is the room's name, so the button may be pressed ([`typed`]).
    #[must_use]
    pub fn typed(&self, typed: &str) -> bool {
        self::typed(&self.word, typed)
    }
}

/// Whether `typed` is `word`, the name [`RoomDelete::word`] wants typed: as written, but for
/// its case, a leading `#` and the space around it.
#[must_use]
pub fn typed(word: &str, typed: &str) -> bool {
    typed
        .trim()
        .trim_start_matches('#')
        .eq_ignore_ascii_case(word)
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

    /// Whether the room `name`'s server tells us how it stands ([`Chat::learn_room`]): only
    /// who may delete it or choose who it's for, so nobody else need ask.
    #[must_use]
    pub fn learns_room(&self, name: &str) -> bool {
        zirc_proto::rooms::may_delete(self.role(), name) || may_set_audience(self.role(), name)
    }

    /// Takes in what `figures.name`'s server keeps of it, as its content API says
    /// ([`zirc_proto::rooms::PATH`]): what deleting it would delete, and who it's for.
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
            name_fixed: if zirc_proto::own_room(name) {
                NAME_FIXED
            } else {
                NAME_KEPT
            }
            .to_owned(),
            about_label: DESCRIPTION.to_owned(),
            about,
            about_hint: DESCRIPTION_HINT.to_owned(),
            describes: joined,
            audience: self.room_audience(name),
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

    /// Who the room `name` is for, for whoever may choose ([`may_set_audience`]) once the
    /// server has said how it stands ([`Chat::learn_room`]).
    fn room_audience(&self, name: &str) -> Option<RoomAudience> {
        if !may_set_audience(self.role(), name) {
            return None;
        }
        let only_added = self.known_rooms.figures.get(&fold(name))?.only_added;
        let choice = |label: &str, note: &str, added: bool| RoomAudienceChoice {
            label: label.to_owned(),
            note: note.to_owned(),
            only_added: added,
            chosen: added == only_added,
        };
        Some(RoomAudience {
            label: AUDIENCE.to_owned(),
            choices: vec![
                choice(EVERYONE, EVERYONE_NOTE, false),
                choice(ONLY_ADDED, ONLY_ADDED_NOTE, true),
            ],
            hint: AUDIENCE_HINT.to_owned(),
        })
    }

    /// What [`RoomEdit`]'s Save asks the room `name`'s server to change
    /// ([`zirc_proto::rooms::Change`]), given the description's field and the audience
    /// chosen: only what differs from how it stands and the person may change, and `None`
    /// when that's nothing. The description then comes back as the room's topic, for
    /// everyone; [`Chat::room_changed`] takes in the rest.
    #[must_use]
    pub fn room_change(&self, name: &str, about: &str, only_added: bool) -> Option<Change> {
        let edit = self.room_edit(name)?;
        let about = about.split_whitespace().collect::<Vec<_>>().join(" ");
        let change = Change {
            about: (edit.describes && about != edit.about).then_some(about),
            only_added: edit
                .audience
                .and_then(|audience| audience.choices.into_iter().find(|choice| choice.chosen))
                .filter(|chosen| chosen.only_added != only_added)
                .map(|_| only_added),
        };
        (change != Change::default()).then_some(change)
    }

    /// The server made `change` to the room `name`: who it's for is as it says now.
    pub fn room_changed(&mut self, name: &str, change: &Change) {
        if let (Some(only_added), Some(figures)) = (
            change.only_added,
            self.known_rooms.figures.get_mut(&fold(name)),
        ) {
            figures.only_added = only_added;
        }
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
