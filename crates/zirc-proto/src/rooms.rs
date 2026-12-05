//! A room as its server keeps it, for the Rooms page's opened room (the user's choice, 5 Dec
//! 2026): what an owner is told before deleting one, and what the server's content API takes
//! to delete it. Who may is said once, here: the server reads it and decides, and every app
//! reads it only to spare a press that would be refused.
//!
//! - `GET` [`PATH`]`?name=#support`: the room's [`Figures`].
//! - `PUT` [`PATH`]`?name=#support`, a [`Change`]: its description, which anyone in the room
//!   may change, and who it's for, an owner's ([`may_set_audience`]).
//! - `DELETE` [`PATH`]`?name=#support`: the room and everything said in it, answered with a
//!   [`Deleted`]. Nothing brings it back but the server's snapshots, for [`SNAPSHOT_DAYS`].
//!
//! The figures and the deletion are an owner's alone, and every change a person's, never a
//! machine's. Deleting a room and choosing who it's for never touch one of Zirc's own rooms
//! ([`crate::own_room`]): see [`may_delete`]. A room's name never changes (the user's choice,
//! 5 Dec 2026): to rename one, a person deletes it and makes another.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::role::Role;

/// Where a room's [`Figures`] are asked for, and the room deleted, under the server's
/// content API: the room goes in `name`, as it's written, `#support`.
pub const PATH: &str = "/rooms";

/// How many days the server's daily snapshots keep a copy of what was deleted.
pub const SNAPSHOT_DAYS: u32 = 7;

/// Whether someone with `role` may delete `room` with everything said in it: owners alone,
/// and never one of Zirc's own rooms.
#[must_use]
pub fn may_delete(role: Role, room: &str) -> bool {
    role == Role::Owner && !crate::own_room(room)
}

/// Whether someone with `role` may choose who `room` is for: owners alone for now, as the
/// server doesn't record who made a room (the user's choice, 5 Dec 2026), and never for one
/// of Zirc's own rooms, which are everyone's.
#[must_use]
pub fn may_set_audience(role: Role, room: &str) -> bool {
    role == Role::Owner && !crate::own_room(room)
}

/// How long a room's description may be, in characters: well inside Ergo's own limit for a
/// topic (390 bytes), which is where it's kept.
pub const ABOUT_MAX: usize = 120;

/// What `PUT` [`PATH`] changes of a room: only what's given.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// Its description, on one line of at most [`ABOUT_MAX`] characters; empty for none.
    /// Anyone in the room may change it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// Whether it's only for who's added to it, rather than everyone in the office: see
    /// [`Figures::only_added`], and [`may_set_audience`] for who may say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only_added: Option<bool>,
}

impl Change {
    /// The description as it's kept: trimmed, on one line. `None` when none is given, and
    /// an error when it's too long.
    ///
    /// # Errors
    ///
    /// When it's longer than [`ABOUT_MAX`].
    pub fn about(&self) -> Result<Option<String>, String> {
        let Some(about) = &self.about else {
            return Ok(None);
        };
        let about = about.split_whitespace().collect::<Vec<_>>().join(" ");
        if about.chars().count() > ABOUT_MAX {
            return Err(format!("a description is at most {ABOUT_MAX} characters"));
        }
        Ok(Some(about))
    }
}

/// What the server keeps of a room, for whoever may delete it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Figures {
    /// The room, `#support`.
    pub name: String,
    /// How many messages its history keeps: what deleting it deletes.
    pub messages: u64,
    /// When the oldest of them was said, in seconds since 1970; `None` with no messages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<i64>,
    /// When the newest was said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<i64>,
    /// Whether the room is only for who's added to it: nobody else sees it among the
    /// office's rooms or joins it. Otherwise it's for everyone in the office.
    #[serde(
        default,
        rename = "onlyAdded",
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub only_added: bool,
}

/// What deleting a room did, as `DELETE` [`PATH`] answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Deleted {
    /// The room that's gone.
    pub name: String,
    /// How many of its messages the history no longer has.
    pub messages: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_owners_delete_a_room_and_never_one_of_zircs() {
        assert!(may_delete(Role::Owner, "#support"));
        for role in [Role::Admin, Role::Member] {
            assert!(!may_delete(role, "#support"));
        }
        for zircs in ["#agents", "#Decisions", "#general"] {
            assert!(!may_delete(Role::Owner, zircs), "{zircs}");
        }
    }

    #[test]
    fn only_owners_choose_who_a_room_is_for_and_never_for_zircs() {
        assert!(may_set_audience(Role::Owner, "#support"));
        assert!(!may_set_audience(Role::Admin, "#support"));
        assert!(!may_set_audience(Role::Owner, "#general"));
    }

    #[test]
    fn a_description_is_one_short_line() {
        let change = |about: &str| Change {
            about: Some(about.to_owned()),
            only_added: None,
        };
        assert_eq!(Change::default().about(), Ok(None));
        assert_eq!(
            change("  Customer questions,\n and who answers ").about(),
            Ok(Some("Customer questions, and who answers".to_owned()))
        );
        assert_eq!(change(" ").about(), Ok(Some(String::new())));
        assert!(change(&"x".repeat(ABOUT_MAX + 1)).about().is_err());
    }
}
