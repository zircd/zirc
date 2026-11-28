//! Labels the web chat typed until 20 Nov 2026, said once here so every app says them
//! alike: what a screen reader calls a part of the page, what a sign-in says while it
//! waits, a public room's notes. [`super::Words`] hands them over; the functions take what
//! goes in them.

/// While what's drawn next isn't here yet.
pub const LOADING: &str = "Loading…";

/// While a sign-in finishes.
pub const SIGNING_IN: &str = "Signing in…";

/// The button that connects with the server and nick typed in.
pub const CONNECT: &str = "Connect";

/// The title over a sign-in to zirc.dev with no organisation.
pub const NO_ORGANISATION: &str = "No organisation yet";

/// Under [`NO_ORGANISATION`], before [`CREATE_OR_JOIN`] (a link to zirc.dev's
/// organisations) and [`THEN_COME_BACK`].
pub const NO_ORGANISATION_NOTE: &str = "You're not in an organisation on zirc.dev yet.";

/// [`NO_ORGANISATION_NOTE`]'s link.
pub const CREATE_OR_JOIN: &str = "Create or join one";

/// What follows [`CREATE_OR_JOIN`].
pub const THEN_COME_BACK: &str = ", then come back.";

/// Why a card's button can't be pressed.
pub const CARD_NEEDS_MEMBER: &str = "Only a member signed in to the organisation can press it.";

/// Why something that needs the server can't be done now.
pub const NOT_CONNECTED: &str = "Not connected.";

/// What a screen reader calls the line over the first unread message, and the bar that
/// jumps to it.
pub const NEW_MESSAGES: &str = "New messages";

/// What a screen reader calls the line of who's typing.
pub const TYPING: &str = "Typing";

/// What shuts the people list.
pub const CLOSE_PEOPLE: &str = "Close people";

/// What shuts a person's card.
pub const CLOSE_PROFILE: &str = "Close profile";

/// What a screen reader calls a card's list of what others change too.
pub const BOTH_CHANGING: &str = "Also being changed by others";

/// What a screen reader calls a message's hover bar.
pub const MESSAGE_ACTIONS: &str = "Message actions";

/// What a screen reader calls a card's buttons.
pub const CARD_ACTIONS: &str = "Card actions";

/// What a copy button says once it has copied.
pub const COPIED: &str = "Copied";

/// What a screen reader calls the picture or file shown large.
pub const VIEWER: &str = "Viewer";

/// What shuts [`VIEWER`].
pub const CLOSE_VIEWER: &str = "Close viewer";

/// What opens what [`VIEWER`] shows in a tab of its own.
pub const OPEN_IN_NEW_TAB: &str = "Open in a new tab";

/// What signs in: the one button on the phones' first screen and in the desktop's Account, which opens zirc.dev's sign-in, where the person picks how (a code
/// by email, Google or GitHub), so no app names one way.
pub const SIGN_IN: &str = "Sign in";

/// What a screen reader calls the composer's reply line.
pub const REPLYING: &str = "Replying";

/// What a screen reader calls the composer's completions.
pub const SUGGESTIONS: &str = "Suggestions";

/// The emoji picker, and the button that opens it.
pub const EMOJI: &str = "Emoji";

/// What a screen reader calls the search field.
pub const SEARCH_MESSAGES: &str = "Search messages";

/// What a screen reader calls a search's filters.
pub const FILTERS: &str = "Filters";

/// What a screen reader calls the list of conversations.
pub const CONVERSATIONS: &str = "Conversations";

/// What a screen reader calls the sidebar's tabs.
pub const SIDEBAR: &str = "Sidebar";

/// What a screen reader calls the list of messages.
pub const MESSAGES: &str = "Messages";

/// When a file's upload fails.
pub const UPLOAD_FAILED: &str = "The upload didn't go through.";

/// When zirc.dev's web app can't be reached.
pub const WEB_APP_UNREACHABLE: &str = "The web app couldn't be reached.";

/// A message's menu item that opens the emoji to react with: `React…`.
pub const REACT_PROMPT: &str = "React…";

/// What shows the organisations signed out of on this device, `count` of them: `Signed out
/// here (2)`.
#[must_use]
pub fn signed_out_here(count: usize) -> String {
    format!("Signed out here ({count})")
}

/// What closes something with Esc, said beside it.
pub const ESC_CLOSES: &str = "Esc closes";

/// Where something opens, on its button: `Open in #web`, `Open in Zed`.
#[must_use]
pub fn open_in_label(place: &str) -> String {
    format!("Open in {place}")
}

/// What signs in to `place`: `Sign in to Zirc`, `Sign in to zirc.dev`.
#[must_use]
pub fn sign_in_to(place: &str) -> String {
    format!("{SIGN_IN} to {place}")
}

/// A sign-in's title: `Sign in to Zirc`.
#[must_use]
pub fn sign_in_to_zirc() -> String {
    sign_in_to(zirc_proto::NAME)
}

/// The button that signs in in the browser: `Sign in with zirc.dev`.
pub const SIGN_IN_WITH_ZIRC_DEV: &str = "Sign in with zirc.dev";

/// A label with the keys that do it too, as a tooltip says it: `Jump to (⌘K)` (the
/// user's choice, 20 Nov 2026: the core's label, then the shortcut).
#[must_use]
pub fn with_shortcut(label: &str, keys: &str) -> String {
    format!("{label} ({keys})")
}

/// When someone was last active, `since` as the core says how long ago: `last active 3m
/// ago`.
#[must_use]
pub fn last_active(since: &str) -> String {
    format!("last active {since}")
}

/// What a screen reader says of a conversation's muted mark.
pub const MUTED: &str = "muted";

/// A phone's message menu's item after Copy text, which selects its words to copy a part.
pub const SELECT_TEXT: &str = "Select text";

/// The composer's attach menu, picking a photo.
pub const PHOTO: &str = "Photo";

/// The composer's attach menu, picking a file.
pub const FILE: &str = "File";

/// What opens an agent session's card from its row's menu.
pub const CARD: &str = "Card";

/// What forgets the server a sign-in was set to.
pub const STOP_USING_SERVER: &str = "Stop using this server";

/// What the organisation's tile does when pressed.
pub const SWITCH_ORGANISATION: &str = "Switch organisation";

/// What a screen reader says of the tile while another organisation mentions the person.
pub const MENTIONS_ELSEWHERE: &str = "Mentions in another organisation";

/// The menu bar's item that shows the `number`th organisation: `Show organisation 2`.
#[must_use]
pub fn show_organisation(number: u32) -> String {
    format!("Show organisation {number}")
}

/// What a screen reader calls what shows `name`'s machines: `Dana's machines`.
#[must_use]
pub fn machines_of(name: &str) -> String {
    format!("{name}'s machines")
}

/// What a screen reader says of a badge of `count`: `3 unread`.
#[must_use]
pub fn unread_label(count: u32) -> String {
    format!("{count} {}", super::super::UNREAD)
}

/// What a computer's keys for Jump to, search here and search everywhere are, as every app's
/// hint beside them says them.
pub mod keys {
    /// Jump to.
    pub const JUMP_TO: &str = "⌘K";
    /// Search in the conversation shown.
    pub const SEARCH: &str = "⌘F";
    /// Search everywhere.
    pub const SEARCH_EVERYWHERE: &str = "⌘⇧F";
}

/// The desktop's status line while connected: `mattias on irc.zirc.dev`.
#[must_use]
pub fn signed_in_on(me: &str, host: &str) -> String {
    format!("{me} on {host}")
}

/// What the desktop's shortcuts do, as its ⌘/ list says them.
pub mod shortcuts {
    /// ⌥↑.
    pub const PREVIOUS_CONVERSATION: &str = "Previous conversation";
    /// ⌥↓.
    pub const NEXT_CONVERSATION: &str = "Next conversation";
    /// ⌥⇧↑.
    pub const PREVIOUS_UNREAD: &str = "Previous unread conversation";
    /// ⌥⇧↓.
    pub const NEXT_UNREAD: &str = "Next unread conversation";
    /// Esc.
    pub const MARK_READ: &str = "Mark this conversation read";
    /// ⇧Esc.
    pub const MARK_ALL_READ: &str = "Mark everything read";
    /// ⌘⇧I.
    pub const TOGGLE_DETAILS: &str = "Show or hide details";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_functions_say_what_goes_in_them() {
        assert_eq!(open_in_label("#web"), "Open in #web");
        assert_eq!(sign_in_to_zirc(), "Sign in to Zirc");
        assert_eq!(with_shortcut(super::super::JUMP_TO, "⌘K"), "Jump to (⌘K)");
    }
}
