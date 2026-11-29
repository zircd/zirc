//! The `TAGMSG` an app sends a channel to ask its machines what they're working on, which
//! an office's server sends too, for the people on its pages.

use zirc_line::Line;

/// The client tag of a `TAGMSG` an app sends a channel on joining it, or on attaching to an
/// account that's always in it, asking each machine there to say what it's working on: a
/// working set goes as a `TAGMSG` (zirc-chat's `presence::working_line`), which no history keeps, and an app
/// attaching joins nothing, so nobody else would know to say it again.
pub const ASK_TAG: &str = "+zirc/presence";

const ASK: &str = "ask";

/// The `TAGMSG` asking `channel`'s machines what they're working on ([`ASK_TAG`]).
#[must_use]
pub fn ask(channel: &str) -> Line {
    let mut line = Line::new("TAGMSG", [channel]);
    line.tags = vec![(ASK_TAG.to_owned(), Some(ASK.to_owned()))];
    line
}

/// Whether `line` asks what machines are working on ([`ask`]).
#[must_use]
pub fn asks(line: &Line) -> bool {
    line.command == "TAGMSG" && line.tag(ASK_TAG) == Some(ASK)
}
