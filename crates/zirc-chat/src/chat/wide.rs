//! The sidebar at desktop width, the Mac's and the web chat's alike (the mocks W1 `WideMac` and
//! W2 `WideWeb`; the user's choice, 28 Nov 2026): one list where the phones have tabs. Atop it
//! the places, the Office and Activity, each with its count; then the rooms; then the phones'
//! Messages page (board 4, the user's choice, 28 Nov 2026): people, then coworkers, the
//! person's sessions' conversations being on their desks in the Office; You stays at its foot,
//! as it is. What's open beside the Office, a conversation or a question, is the app's.
//!
//! Mock M1 (the user's choices, 29 Nov 2026) makes the Mac's sidebar the whole office, with no
//! Office pane: the health chip under Jump to, the rooms, the people, the coworkers, the first
//! [`SIDEBAR_HOT_DESKS`] hot desks with the rest folded, then Activity. The phones' list (M2)
//! reads the same parts.

use serde::Serialize;
use ts_rs::TS;
use zirc_proto::ci::state_shown;

use zirc_proto::standing::{ALL_FINE, NEEDS_A_LOOK, SERVER};
use zirc_proto::state::{self, Level, State};

use super::conversation::EntryKind;
use super::{Chat, HotDesk, ListOptions, ListRow, MessagesPage, Office, SidebarSection};

/// How many hot desks the Mac's sidebar lists before folding the rest under
/// [`WideSidebar::hot_desks_more`] (mock M1, 29 Nov 2026).
pub const SIDEBAR_HOT_DESKS: usize = 4;

/// The heading of the sidebar's last part, over [`super::activity_page::WHAT_CHANGED`].
pub const ACTIVITY_HEADING: &str = super::words::ACTIVITY;

/// How the office stands, as the health chip's colour says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum HealthTone {
    /// Nothing's wrong: green.
    Fine,
    /// Something's worth a look (a warning, an overlap): amber.
    Warning,
    /// Something's broken (master, the server): red.
    Broken,
}

/// The health chip atop the sidebar, under Jump to (mock M1, the user's choices, 29 Nov 2026),
/// in zirc.dev's chip's words ([`zirc_proto::standing::ALL_FINE`]): fine, it names what it
/// checked; else what's wrong, red for broken, amber for a warning or an overlap, and a click
/// opens [`OfficeHealth::opens`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct OfficeHealth {
    /// Its colour.
    pub tone: HealthTone,
    /// Where there's room, the Mac's: `All fine · master, server · 7 working`, `Needs a
    /// look · master · 7 working`.
    pub line: String,
    /// On a phone: `All fine · 7 working`, `Needs a look · master · 7 working`.
    pub short: String,
    /// What a click opens: `#ops`, where states are said.
    pub opens: String,
    /// Over its rows, where it's a column of its own (the Mac's, beside a room's or a
    /// person's conversation): [`zirc_proto::standing::TITLE`].
    pub heading: String,
    /// What it checked, a row each (the user's choice, 29 Nov 2026: what the app knows, no
    /// new API): each state said in `#ops`, the office's server, the questions waiting for
    /// the person, the overlaps not yet settled, and who's working.
    pub rows: Vec<HealthRow>,
}

/// A row of the office's health column: what it checked, how it stands, and where a click
/// goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct HealthRow {
    /// What it is: `master`, `Office server`, `Waiting for you`, `Overlaps`, `Working`.
    pub label: String,
    /// How it stands: `Fine`, `Broken · build 431 fails`, `Open`, `2 questions`, `None`,
    /// `7 working`.
    pub text: String,
    /// Its dot's colour.
    pub tone: HealthTone,
    /// The conversation a click opens: `#ops` for a state, `#agents` for the overlaps;
    /// `None` for nothing to open.
    pub opens: Option<String>,
}

/// A health row's words for nothing to count.
pub const NONE: &str = "None";

/// A health row's words for a warning said in `#ops`.
pub const WARNING: &str = "Warning";

/// The health row's words for a server the app can't reach.
pub const UNREACHABLE: &str = "Can't be reached";

/// The sidebar's Activity part: its heading and its one row, which opens Activity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ActivityLink {
    /// [`ACTIVITY_HEADING`].
    pub heading: String,
    /// [`super::activity_page::WHAT_CHANGED`].
    pub title: String,
    /// Its unread rows at its end, `4`; `None` for none. No app draws it: the bell shows
    /// [`ActivityLink::unread`]'s dot; it goes once none reads it.
    pub count: Option<String>,
    /// Whether something in it waits unread, which the bell shows as a plain dot, never a
    /// number (the user's choice, 1 Dec 2026, as office tiles and rows).
    pub unread: bool,
    /// What a screen reader says of the bell: `What changed`, then `, unread` while
    /// something is, never how many.
    pub label: String,
}

impl ActivityLink {
    /// The bell for Activity with `unread` rows unread.
    #[must_use]
    pub fn of(unread: usize) -> Self {
        let title = super::activity_page::WHAT_CHANGED;
        Self {
            heading: ACTIVITY_HEADING.to_owned(),
            title: title.to_owned(),
            count: (unread > 0).then(|| unread.to_string()),
            unread: unread > 0,
            label: if unread > 0 {
                format!("{title}, {}", super::activity::UNREAD)
            } else {
                title.to_owned()
            },
        }
    }
}

/// What a place atop the wide sidebar opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum PlaceKind {
    /// The Office ([`Chat::office`]), what's opened beside it next to it.
    Office,
    /// Activity: mentions, replies and reactions ([`Chat::activity`]).
    Activity,
}

/// A place atop the wide sidebar: its words and its count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct Place {
    /// What it opens.
    pub kind: PlaceKind,
    /// `Office`, `Activity`.
    pub title: String,
    /// What it counts, at its end: the Office's sessions at work (`4 working`), Activity's
    /// unread rows (`3`); `None` for nothing to count.
    pub count: Option<String>,
}

/// The wide sidebar, top to bottom ([`Chat::wide_sidebar`]).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct WideSidebar {
    /// The Office, then Activity.
    pub places: Vec<Place>,
    /// The rooms, under their heading, as the sidebar lists them ([`Chat::sidebar_list`]).
    pub rooms: Vec<ListRow>,
    /// The phones' Messages page (board 4): people, then coworkers, and where the person's
    /// sessions' conversations went ([`Chat::messages_page`]).
    pub messages: MessagesPage,
    /// Under Jump to: how the office stands ([`Chat::office_health`]).
    pub health: OfficeHealth,
    /// Over the hot desks: `Hot desks · 7 working`.
    pub hot_desks_heading: String,
    /// The first [`SIDEBAR_HOT_DESKS`] of the office's hot desks, as it orders them.
    pub hot_desks: Vec<HotDesk>,
    /// Under them, what folds: `+ 3 more · 13 away`, which opens to show
    /// [`WideSidebar::hot_desks_rest`]; `None` when nothing does.
    pub hot_desks_more: Option<String>,
    /// The rest: the office's other hot desks, then those away.
    pub hot_desks_rest: Vec<HotDesk>,
    /// The sidebar's last part, over You.
    pub activity: ActivityLink,
    /// The room the window opens on while nothing's picked: the first of the rooms that
    /// matter, `#agents` ([`super::FIRST_ROOMS`]).
    pub first_room: String,
}

impl Chat {
    /// The sidebar at desktop width, top to bottom (the user's choice, 28 Nov 2026): the
    /// places, the rooms, then the people and the coworkers, from the `office` the app draws
    /// beside it ([`Chat::office`]), so it isn't laid out twice.
    #[must_use]
    pub fn wide_sidebar(&self, office: &Office) -> WideSidebar {
        let activity = self.activity_unread();
        WideSidebar {
            places: vec![
                Place {
                    kind: PlaceKind::Office,
                    title: super::office::OFFICE.to_owned(),
                    count: office.working.clone(),
                },
                Place {
                    kind: PlaceKind::Activity,
                    title: super::words::ACTIVITY.to_owned(),
                    count: (activity > 0).then(|| activity.to_string()),
                },
            ],
            rooms: self.sidebar_list(&ListOptions {
                tab: Some(SidebarSection::Channels),
            }),
            messages: self.messages_page(),
            health: self.office_health(office),
            hot_desks_heading: [
                Some(office.hot_desks_heading.clone()),
                office.hot_desks_count.clone(),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · "),
            hot_desks: office
                .hot_desks
                .iter()
                .take(SIDEBAR_HOT_DESKS)
                .cloned()
                .collect(),
            hot_desks_more: hot_desks_more(office),
            hot_desks_rest: office
                .hot_desks
                .iter()
                .skip(SIDEBAR_HOT_DESKS)
                .chain(&office.hot_desks_folded)
                .cloned()
                .collect(),
            first_room: super::FIRST_ROOMS[0].to_owned(),
            activity: ActivityLink::of(activity),
        }
    }

    /// How the office stands, for the health chip (the user's choices, 29 Nov 2026): the
    /// newest state of each name said in `#ops` ([`zirc_proto::state`]) that hasn't ended,
    /// the server, fine while connected, and the overlaps among sessions `office` lists that
    /// they haven't settled, each worth a look; then how many are working.
    #[must_use]
    pub fn office_health(&self, office: &Office) -> OfficeHealth {
        let now = (self.clock)().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let newest = self.newest_states();
        let mut fine = Vec::new();
        let mut wrong: Vec<(Level, String)> = Vec::new();
        for said in &newest {
            match said.level {
                _ if said.ended(&now) => fine.push(state_shown(&said.name).to_owned()),
                Level::Ok => fine.push(state_shown(&said.name).to_owned()),
                level => wrong.push((level, state_shown(&said.name).to_owned())),
            }
        }
        if self.is_connected() {
            fine.push(SERVER.to_owned());
        } else {
            wrong.push((Level::Broken, SERVER.to_owned()));
        }
        // An overlap its sessions settled needs nobody.
        match office.overlaps.iter().filter(|o| !o.settled).count() {
            0 => {}
            1 => wrong.push((Level::Warning, "1 overlap".to_owned())),
            n => wrong.push((Level::Warning, format!("{n} overlaps"))),
        }
        // The broken first.
        wrong.sort_by_key(|(level, _)| std::cmp::Reverse(*level));
        let working = office.working.clone();
        let joined = |parts: Vec<String>| {
            parts
                .into_iter()
                .chain(working.clone())
                .collect::<Vec<_>>()
                .join(" · ")
        };
        let (tone, line, short) = match wrong.first().map(|(level, _)| *level) {
            None => (
                HealthTone::Fine,
                joined(vec![ALL_FINE.to_owned(), fine.join(", ")]),
                joined(vec![ALL_FINE.to_owned()]),
            ),
            Some(level) => {
                let said = joined(vec![
                    NEEDS_A_LOOK.to_owned(),
                    wrong
                        .into_iter()
                        .map(|(_, words)| words)
                        .collect::<Vec<_>>()
                        .join(", "),
                ]);
                let tone = if level == Level::Broken {
                    HealthTone::Broken
                } else {
                    HealthTone::Warning
                };
                (tone, said.clone(), said)
            }
        };
        OfficeHealth {
            tone,
            line,
            short,
            opens: state::CHANNEL.to_owned(),
            heading: zirc_proto::standing::TITLE.to_owned(),
            rows: self.health_rows(office, &newest, &now),
        }
    }

    /// The newest state of each name said in `#ops`, whichever repository said it, by name.
    fn newest_states(&self) -> Vec<State> {
        let mut newest: Vec<State> = Vec::new();
        for entry in self
            .conversation(state::CHANNEL)
            .map(|c| c.entries.as_slice())
            .unwrap_or_default()
        {
            let EntryKind::Zirc(message) = &entry.kind else {
                continue;
            };
            let Some(said) = State::of(&message.event) else {
                continue;
            };
            newest.retain(|known| known.name != said.name);
            newest.push(said);
        }
        newest.sort_by(|a, b| a.name.cmp(&b.name));
        newest
    }

    /// The health column's rows: see [`OfficeHealth::rows`].
    fn health_rows(&self, office: &Office, states: &[State], now: &str) -> Vec<HealthRow> {
        use zirc_proto::standing::{BROKEN, FINE, OPEN, Signal};
        let ops = Some(state::CHANNEL.to_owned());
        let mut rows: Vec<HealthRow> = states
            .iter()
            .map(|said| {
                let (text, tone) = match said.level {
                    _ if said.ended(now) => (FINE, HealthTone::Fine),
                    Level::Ok => (FINE, HealthTone::Fine),
                    Level::Warning => (WARNING, HealthTone::Warning),
                    Level::Broken => (BROKEN, HealthTone::Broken),
                };
                let text = match (&said.why, tone) {
                    (Some(why), HealthTone::Warning | HealthTone::Broken) => {
                        format!("{text} · {why}")
                    }
                    _ => text.to_owned(),
                };
                HealthRow {
                    label: state_shown(&said.name).to_owned(),
                    text,
                    tone,
                    opens: ops.clone(),
                }
            })
            .collect();
        let connected = self.is_connected();
        rows.push(HealthRow {
            label: Signal::Server.label().to_owned(),
            text: if connected { OPEN } else { UNREACHABLE }.to_owned(),
            tone: if connected {
                HealthTone::Fine
            } else {
                HealthTone::Broken
            },
            opens: None,
        });
        let counted = |n: usize, one: &str, many: &str| match n {
            0 => NONE.to_owned(),
            1 => format!("1 {one}"),
            n => format!("{n} {many}"),
        };
        let questions = office.questions();
        rows.push(HealthRow {
            label: Signal::Waiting.label().to_owned(),
            text: counted(questions, "question", "questions"),
            tone: if questions > 0 {
                HealthTone::Warning
            } else {
                HealthTone::Fine
            },
            opens: None,
        });
        let open = office.overlaps.iter().filter(|o| !o.settled).count();
        rows.push(HealthRow {
            label: Signal::Overlaps.label().to_owned(),
            text: counted(open, "open", "open"),
            tone: if open > 0 {
                HealthTone::Warning
            } else {
                HealthTone::Fine
            },
            opens: (open > 0).then(|| zirc_proto::AGENTS_CHANNEL.to_owned()),
        });
        rows.push(HealthRow {
            label: super::office::WORKING.to_owned(),
            text: office.working.clone().unwrap_or_else(|| NONE.to_owned()),
            tone: HealthTone::Fine,
            opens: None,
        });
        rows
    }
}

/// What folds under the sidebar's hot desks: `+ 3 more · 13 away`, `+ 13 away`.
fn hot_desks_more(office: &Office) -> Option<String> {
    let more = office.hot_desks.len().saturating_sub(SIDEBAR_HOT_DESKS);
    let parts: Vec<String> = super::office::more_count(more, None)
        .into_iter()
        .chain(office.hot_desks_away.clone())
        .collect();
    (!parts.is_empty()).then(|| format!("+ {}", parts.join(" · ")))
}
