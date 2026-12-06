//! The sidebar's Sessions, sorted by what the person would do next (newcomer simplification
//! 7; the user's choices, 5 Dec 2026): those asking the person, every one, under
//! [`ASKING_YOU`]; then those with something unread in their conversation, or opened so this
//! visit, the newest [`NEW_SHOWN`], under [`NEW_SINCE`]; then one row for the rest, [`SessionsQuiet`], which
//! unfolds them in place (the user's choice, 5 Dec 2026, after it first opened the Sessions
//! page). Every app, phones too, draws these and nothing of its own.

use serde::Serialize;
use ts_rs::TS;

use super::Chat;
use super::office::SessionRow;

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

/// What a screen reader says of the quiet row while it's unfolded.
pub const EXPANDED: &str = "Expanded";

/// What a screen reader says of it while it's folded.
pub const COLLAPSED: &str = "Collapsed";

/// One of the sidebar's groups of sessions: a heading and its rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SessionGroup {
    /// What it is, for an app's ids: `asking`, `new` or `quiet`.
    pub key: String,
    /// What heads it: [`ASKING_YOU`], [`NEW_SINCE`], or [`NOTHING_NEW`] over the rest when
    /// they're too few to fold.
    pub heading: String,
    /// Its heading's colour, by zirc-theme's name: `warning` for those asking, `muted` else.
    pub tone: String,
    /// Its sessions, in the office's order, the newest first.
    pub rows: Vec<SessionRow>,
}

/// The one row the rest fold under: `12 more working quietly` over `Nothing new for you`,
/// with a chevron; pressed, it unfolds them under it, and folds them again.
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
    /// What a screen reader says of it: `12 more working quietly, Nothing new for you`.
    pub label: String,
    /// What a screen reader says of its state while unfolded: [`EXPANDED`].
    pub expanded: String,
    /// And while folded: [`COLLAPSED`].
    pub collapsed: String,
}

/// The sidebar's Sessions: its groups, the row the rest fold under, and the rest.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SidebarSessions {
    /// Those asking, then those new, then the rest when too few to fold, each group only while
    /// it has a row.
    pub groups: Vec<SessionGroup>,
    /// The row the rest fold under; `None` while none are.
    pub quiet: Option<SessionsQuiet>,
    /// The rest, in the office's order, listed under the quiet row while it's unfolded, and the
    /// one open beside the list while it's folded.
    pub hidden: Vec<SessionRow>,
}

impl SidebarSessions {
    /// The sidebar's pick of `rows`, the office's sessions at no desk in its order, those in
    /// `opened` (opened while unread, this visit) keeping their place among the new. Those
    /// unread take [`NEW_SHOWN`]'s places first, then those opened (the design review, 5 Dec
    /// 2026); the new are listed in the office's order.
    #[must_use]
    pub fn of<'a>(
        rows: impl IntoIterator<Item = &'a SessionRow>,
        opened: &std::collections::HashSet<String>,
    ) -> Self {
        let rows: Vec<&SessionRow> = rows.into_iter().collect();
        let unread = rows
            .iter()
            .filter(|row| row.question.is_none() && row.row.bold)
            .count();
        let mut opened_room = NEW_SHOWN.saturating_sub(unread);
        let mut unread_room = NEW_SHOWN;
        let mut asking = Vec::new();
        let mut new = Vec::new();
        let mut hidden = Vec::new();
        for row in rows {
            if row.question.is_some() {
                asking.push(row.clone());
                continue;
            }
            let room = if row.row.bold {
                &mut unread_room
            } else if opened.contains(&row.conversation) {
                &mut opened_room
            } else {
                hidden.push(row.clone());
                continue;
            };
            if *room > 0 {
                *room -= 1;
                new.push(row.clone());
            } else {
                hidden.push(row.clone());
            }
        }
        // Too few to fold show, never a row of their own (the user's rule, 5 Dec 2026: "never
        // hide fewer than 4 items"): the new among the new, the rest under what the quiet row
        // would have said of them, [`NOTHING_NEW`].
        let mut quiet_rows = Vec::new();
        if !zirc_proto::fold::folds(hidden.len()) {
            for row in hidden.drain(..) {
                if row.row.bold || opened.contains(&row.conversation) {
                    new.push(row);
                } else {
                    quiet_rows.push(row);
                }
            }
        }
        let groups: Vec<SessionGroup> = [
            ("asking", ASKING_YOU, "warning", asking),
            ("new", NEW_SINCE, "muted", new),
            ("quiet", NOTHING_NEW, "muted", quiet_rows),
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

impl Chat {
    /// The sidebar's pick of `rows`, those the person opened while unread this visit kept
    /// among the new ([`SidebarSessions::of`]).
    pub(super) fn sidebar_sessions<'a>(
        &self,
        rows: impl IntoIterator<Item = &'a SessionRow>,
    ) -> SidebarSessions {
        SidebarSessions::of(rows, &self.opened_unread)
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
        Some(Self {
            label: format!("{title}, {line}"),
            expanded: EXPANDED.to_owned(),
            collapsed: COLLAPSED.to_owned(),
            title,
            line,
            bold,
        })
    }
}
