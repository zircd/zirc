//! A room as its server keeps it, for the Rooms page's opened room (the user's choice, 5 Dec
//! 2026): what an owner is told before deleting one, and what the server's content API takes
//! to delete it. Who may is said once, here: the server reads it and decides, and every app
//! reads it only to spare a press that would be refused.
//!
//! - `GET` [`PATH`]`?name=#support`: the room's [`Figures`].
//! - `DELETE` [`PATH`]`?name=#support`: the room and everything said in it, answered with a
//!   [`Deleted`]. Nothing brings it back but the server's snapshots, for [`SNAPSHOT_DAYS`].
//!
//! Both are an owner's alone, a person asking and never a machine, and neither touches one of
//! Zirc's own rooms ([`crate::own_room`]): see [`may_delete`].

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
}
