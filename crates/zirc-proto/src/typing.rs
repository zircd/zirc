//! The client-only tags that say someone is typing, or an agent session thinking, on the wire
//! (IRCv3's `+typing`, on a `TAGMSG <target>`): what apps, zircd and the server's sidecar read
//! and send alike. The server keeps none of it in history. How apps show it is zirc-chat's.

/// The client-only tag that says someone is typing: `active`, `paused` or `done`.
pub const TYPING_TAG: &str = "+typing";

/// The client-only tag with which a machine says which of its agent sessions is typing:
/// `zirc thinking` sends it with [`TYPING_TAG`], and apps show that session thinking.
pub const SESSION_TAG: &str = "+zirc.dev/session";

/// The client-only tag on a typing `TAGMSG` a session at a desk sends the desk's nick: whom
/// it's thinking for, a person or a room. The sidecar shows it there from the desk's nick once
/// it's checked the session sits at the desk, so people see "<desk> is thinking…" where they
/// wrote to it (the user's choice, 3 Dec 2026).
pub const THINKING_FOR_TAG: &str = "+zirc.dev/for";
