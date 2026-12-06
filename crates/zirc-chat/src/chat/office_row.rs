//! One row for a coworker and a session at no desk alike, wherever the office lists them (the
//! user's choice, 30 Nov 2026, layout C, "I'd prefer if they were drawn using the same
//! component"): line one the name, a coworker's job muted beside it; line two the time of the
//! last message or activity, then what it was, `14m · Closed the Sentry alert`, muted, or the
//! darker amber `Asked you · …` while it waits on the person. The last message is the newest
//! in the conversation with it, sent or received, for a desk, a session and a person alike
//! (the user's choice, 6 Dec 2026), and what line two no longer says is the row's
//! [`OfficeRow::detail`]; no column at the right, the ⋯
//! floating over the row's end. The face carries one dot for how it stands ([`RowPresence`]).
//! What a row says and how it stands is decided here once ([`OfficeRow`]), on
//! [`super::DeskCard::row`] and [`super::SessionRow::row`], for every app to draw alike.

use chrono::{DateTime, Utc};
use serde::Serialize;
use ts_rs::TS;

use super::Listening;

/// How long a session still counts as here after its last activity, its watch closed: 10
/// minutes (the user's word, 30 Nov 2026: "away if no watch or activity for 10 minutes").
pub const ACTIVE_SECS: i64 = 10 * 60;

/// Between line two's time and its words: `14m · Closed the Sentry alert`.
pub const SEPARATOR: &str = " · ";

/// How a row's session stands, as its mark says it (the user's choice, 30 Nov 2026, as they
/// changed it that day: asked the one mark that draws attention): here a solid green dot, away
/// a grey ring, offline a solid grey dot with the face dimmed, asked the amber.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum RowPresence {
    /// A watch of its is open, or it was active in the last [`ACTIVE_SECS`]: green.
    Here,
    /// No watch and no activity for [`ACTIVE_SECS`], its session still about: a grey ring.
    Away,
    /// Its session gone, or nobody at the desk: grey, the face dimmed.
    Offline,
    /// It asked the person something that waits: the darker amber.
    Asked,
}

impl RowPresence {
    /// How a session stands: `asked`, while one of its questions waits on the person; else by
    /// whether a watch of its is open (`listening`) and when it was last active, at `now`.
    /// None `listening` is no session at all.
    #[must_use]
    pub fn of(
        asked: bool,
        listening: Option<&Listening>,
        active: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Self {
        let recent = active.is_some_and(|at| (now - at).num_seconds() < ACTIVE_SECS);
        match listening {
            _ if asked => Self::Asked,
            Some(Listening::Online) => Self::Here,
            Some(Listening::Away { .. }) if recent => Self::Here,
            Some(Listening::Away { .. }) => Self::Away,
            Some(Listening::Ended { .. }) | None => Self::Offline,
        }
    }

    /// As a profile card's one dot says it ([`super::Presence`]): here while it's at its desk,
    /// asking or not; away; gone while its session is.
    #[must_use]
    pub fn presence(self) -> super::Presence {
        match self {
            Self::Here | Self::Asked => super::Presence::Here,
            Self::Away => super::Presence::Away,
            Self::Offline => super::Presence::Gone,
        }
    }

    /// Its mark's colour, by zirc-theme's name for it.
    #[must_use]
    pub fn tone(self) -> &'static str {
        match self {
            Self::Here => "presence-here",
            Self::Away => "presence-away",
            Self::Offline => "presence-gone",
            Self::Asked => "warning",
        }
    }

    /// Whether its mark is a ring, not a filled dot: away.
    #[must_use]
    pub fn ring(self) -> bool {
        self == Self::Away
    }

    /// Whether the face beside its mark is dimmed: offline.
    #[must_use]
    pub fn dimmed(self) -> bool {
        self == Self::Offline
    }

    /// How a person stands, by the same rule as a session (the user's, 30 Nov 2026): gone
    /// from the server (no `connected` machine or app of theirs) offline, said away (`away`)
    /// a ring, else here. A person asks nothing that waits, so never [`RowPresence::Asked`].
    #[must_use]
    pub fn of_person(connected: bool, away: bool) -> Self {
        match (connected, away) {
            (false, _) => Self::Offline,
            (true, true) => Self::Away,
            (true, false) => Self::Here,
        }
    }
}

/// A row for a coworker or a session at no desk, past its face and name: how it stands and
/// what line two says.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each bool is a style of its own: a ring, a dimmed face, asked's amber, a bold name"
)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct OfficeRow {
    /// How it stands: its dot.
    pub presence: RowPresence,
    /// Its mark's colour, by zirc-theme's name: [`RowPresence::tone`].
    pub tone: String,
    /// Whether its mark is a ring, not a filled dot: [`RowPresence::ring`].
    pub ring: bool,
    /// Whether its face is dimmed: offline.
    pub dimmed: bool,
    /// When its last message or activity was, as every list says a time: `14m`, `now`.
    /// `None` before anything's heard of it.
    pub when: Option<String>,
    /// What it was, or what it asked: `Closed the Sentry alert`, `Asked you · Close 3
    /// stale reports?`. Empty with nothing to say.
    pub words: String,
    /// Whether [`OfficeRow::words`] want the person: a question waiting on them, or an empty
    /// desk's `No session yet · Seat one`. The darker amber.
    pub asked: bool,
    /// Line two whole, for a screen reader or a line with no styles: `14m · Closed the
    /// Sentry alert`.
    pub line: String,
    /// What the row leaves unsaid while line two is a message: for a desk, who sits there
    /// and how they stand, `Codex on m3-mac · idle`; for a person, how they stand and their
    /// sessions, `Here · 2 sessions` (the user's choice, 6 Dec 2026: "The preview; seat on
    /// hover"). An app shows it where it has a hover, as the row's tooltip, and nowhere on
    /// the row itself; a profile says the same. `None` while line two says it already, or
    /// there's nothing more to say.
    pub detail: Option<String>,
    /// Whether its name is bold: anything in its conversation unread, as the sidebar says it
    /// ([`super::Chat::is_unread`], never while muted). Only its name: line two, its colour
    /// and its time stay as they are, and no count (the user's choice, 30 Nov 2026: "bold
    /// names only"), as every row of the office has it, a room's and a person's alike.
    pub bold: bool,
}

/// A row's line two whole, its time then its words, `14m · Closed the Sentry alert`, either
/// alone with no separator: one shape for every row of the sidebar, a coworker's, a session's
/// and a room's alike.
#[must_use]
pub fn line_two(when: Option<&str>, words: &str) -> String {
    [when, Some(words).filter(|words| !words.is_empty())]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(SEPARATOR)
}

/// `text` as a label says it aloud: its [`SEPARATOR`]s as commas, which a screen reader
/// pauses on, where it reads `·` as "middle dot" (the design review, 1 Dec 2026).
#[must_use]
pub fn spoken(text: &str) -> String {
    text.replace(SEPARATOR, ", ")
}

impl OfficeRow {
    /// A row standing as `presence`, last active at `active` (`now` being now), its line two
    /// saying `words`.
    #[must_use]
    pub fn new(
        presence: RowPresence,
        active: Option<DateTime<Utc>>,
        words: String,
        now: DateTime<Utc>,
    ) -> Self {
        let when = active.map(|at| super::profile::ago_short(at, now));
        let line = line_two(when.as_deref(), &words);
        Self {
            tone: presence.tone().to_owned(),
            ring: presence.ring(),
            dimmed: presence.dimmed(),
            asked: presence == RowPresence::Asked,
            presence,
            when,
            words,
            line,
            detail: None,
            bold: false,
        }
    }

    /// The row with `detail` said of it beside line two ([`OfficeRow::detail`]): nothing
    /// when line two's words are those already.
    #[must_use]
    pub fn with_detail(self, detail: String) -> Self {
        Self {
            detail: Some(detail).filter(|detail| !detail.is_empty() && *detail != self.words),
            ..self
        }
    }

    /// A row for a coworker nothing's heard of yet (the office's server not reached): offline,
    /// with nothing on line two.
    #[must_use]
    pub fn unheard() -> Self {
        let presence = RowPresence::Offline;
        Self {
            presence,
            tone: presence.tone().to_owned(),
            ring: false,
            dimmed: true,
            when: None,
            words: String::new(),
            asked: false,
            line: String::new(),
            detail: None,
            bold: false,
        }
    }
}
