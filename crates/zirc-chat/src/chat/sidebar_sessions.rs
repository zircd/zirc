//! The sidebar's Sessions, sorted by what the person would do next (newcomer simplification
//! 7; the user's choices, 5 Dec 2026): those asking the person, every one, under
//! [`ASKING_YOU`]; then those with something unread in their conversation, the newest
//! [`NEW_SHOWN`], under [`NEW_SINCE`]; then one row for the rest, [`SessionsQuiet`], which
//! opens the Sessions page listing them all. Every app, phones too, draws these and nothing
//! of its own.

use serde::Serialize;
use ts_rs::TS;

use super::office::{HeadingOpens, SessionRow};

/// What heads the sessions waiting on the person's answer.
pub const ASKING_YOU: &str = "Asking you";

/// What heads the sessions with something unread in their conversation: what opening it
/// marks read, as a bold row says (the user's choice, 5 Dec 2026: "unread in its chat").
pub const NEW_SINCE: &str = "New since you looked";

/// How many of [`NEW_SINCE`]'s show before the rest fold (the user's choice, 5 Dec 2026).
/// Those asking are never held back.
pub const NEW_SHOWN: usize = 5;

/// The folded row's second line while nothing in it is new.
pub const NOTHING_NEW: &str = "Nothing new for you";

/// Its second line while something folded is new, beyond [`NEW_SHOWN`].
pub const MORE_NEW: &str = "More new since you looked";

/// One of the sidebar's groups of sessions: a heading and its rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SessionGroup {
    /// What it is, for an app's ids: `asking` or `new`.
    pub key: String,
    /// What heads it: [`ASKING_YOU`] or [`NEW_SINCE`].
    pub heading: String,
    /// Its heading's colour, by zirc-theme's name: `warning` for those asking, `muted` else.
    pub tone: String,
    /// Its sessions, in the office's order, the newest first.
    pub rows: Vec<SessionRow>,
}

/// The one row the rest fold under: `12 more working quietly` over `Nothing new for you`,
/// with a `›`; pressed, it opens what Sessions' heading opens, the page of them all.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SessionsQuiet {
    /// Its first line: `12 more working quietly`, `12 more` while some are away; with no
    /// group above it, `12 working quietly` or `12 sessions`.
    pub title: String,
    /// Its second line: [`NOTHING_NEW`], or [`MORE_NEW`] while one folded is unread.
    pub line: String,
    /// Whether one folded is unread, which bolds its title as a row's name.
    pub bold: bool,
    /// What it opens: [`HeadingOpens::Agents`].
    pub opens: HeadingOpens,
    /// What a screen reader says of it: `12 more working quietly, Nothing new for you`.
    pub label: String,
    /// What a screen reader hints it does: [`HeadingOpens::hint`].
    pub hint: String,
}

/// The sidebar's Sessions: its groups, the row the rest fold under, and the rest.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SidebarSessions {
    /// Those asking, then those new, each group only while it has a row.
    pub groups: Vec<SessionGroup>,
    /// The row the rest fold under; `None` while none are.
    pub quiet: Option<SessionsQuiet>,
    /// The rest, in the office's order: an app lists one of them only while it's open.
    pub hidden: Vec<SessionRow>,
}

impl SidebarSessions {
    /// The sidebar's pick of `rows`, the office's sessions at no desk in its order.
    #[must_use]
    pub fn of<'a>(rows: impl IntoIterator<Item = &'a SessionRow>) -> Self {
        let mut asking = Vec::new();
        let mut new = Vec::new();
        let mut hidden = Vec::new();
        for row in rows {
            if row.question.is_some() {
                asking.push(row.clone());
            } else if row.row.bold && new.len() < NEW_SHOWN {
                new.push(row.clone());
            } else {
                hidden.push(row.clone());
            }
        }
        let groups: Vec<SessionGroup> = [
            ("asking", ASKING_YOU, "warning", asking),
            ("new", NEW_SINCE, "muted", new),
        ]
        .into_iter()
        .filter(|(_, _, _, rows)| !rows.is_empty())
        .map(|(key, heading, tone, rows)| SessionGroup {
            key: key.to_owned(),
            heading: heading.to_owned(),
            tone: tone.to_owned(),
            rows,
        })
        .collect();
        let quiet = SessionsQuiet::of(&hidden, !groups.is_empty());
        Self {
            groups,
            quiet,
            hidden,
        }
    }

    /// Every session it shows, the groups' in order.
    pub fn shown(&self) -> impl Iterator<Item = &SessionRow> {
        self.groups.iter().flat_map(|group| &group.rows)
    }
}

impl SessionsQuiet {
    /// The row for `hidden`, under groups when `above`; `None` for none.
    fn of(hidden: &[SessionRow], above: bool) -> Option<Self> {
        let n = hidden.len();
        if n == 0 {
            return None;
        }
        let bold = hidden.iter().any(|row| row.row.bold);
        let working = !bold && hidden.iter().all(|row| row.online);
        let title = match (above, working) {
            (true, true) => format!("{n} more working quietly"),
            (false, true) => format!("{n} working quietly"),
            (true, false) => format!("{n} more"),
            (false, false) if n == 1 => "1 session".to_owned(),
            (false, false) => format!("{n} sessions"),
        };
        let line = if bold { MORE_NEW } else { NOTHING_NEW }.to_owned();
        let opens = HeadingOpens::Agents;
        Some(Self {
            label: format!("{title}, {line}"),
            hint: opens.hint().to_owned(),
            title,
            line,
            bold,
            opens,
        })
    }
}
