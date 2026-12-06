//! The office: the organisation's coworkers at their desks and everyone's sessions at no
//! desk, as every app's Office tab draws it (the user's choices, 27 Nov 2026: a fifth tab,
//! first; a card per coworker with its character, job and one state line; everyone's
//! sessions at no desk under them, each with whose it is). A question an agent asked the
//! person shows on its asker's row, and a tap opens it ([`OfficeQuestion`]); nothing waits
//! pinned atop the Office (the user's choices, 28 Nov 2026: zirc leans on watching what
//! agents do and stepping in, not on answering them). A coworker's own page and the sheet
//! of an empty desk are here too. Every word and rule is here; apps only draw.
//!
//! What the server keeps of its coworkers, their shown names, jobs and who hired them,
//! comes from its content API ([`zirc_proto::roles::PATH`]), which an app reads and hands
//! in ([`Chat::learn_standing`]); what a desk hands over, its recent wakes and what waits,
//! likewise ([`Chat::learn_handover`]). Where a server says neither, the office is the
//! roles its lines name, by nick.

use std::collections::HashMap;

use chrono::{DateTime, FixedOffset, Utc};
use serde::Serialize;
use ts_rs::TS;
use zirc_proto::coworkers::{Coworker, JobKind, Staff};
use zirc_proto::desk::{Came, Handover, Seat};
use zirc_proto::roles::{Look, Standing};

use super::face::Face;
use super::waiting::{Asked, MORE_ANSWERS, WaitingAction, WaitingItem};
use super::words::NONE_YET;
use super::you_page::CopyLine;
use super::{Chat, RowPresence, conversation::fold, profile};
use zirc_proto::characters::Pose;

/// The Office tab's name, in the tab bar.
pub const OFFICE: &str = "Office";

/// What heads the coworkers' cards (zirc-proto's, as zirc.dev names its tab so).
pub const COWORKERS: &str = zirc_proto::coworkers::COWORKERS;

/// A coworker's state while a session sits at its desk with nothing in progress (the user's
/// choice, 27 Nov 2026).
pub const AT_DESK_IDLE: &str = "At desk, idle";

/// A coworker's state while one of its questions waits for the person.
pub const ASKED_YOU: &str = zirc_proto::home::ASKED_YOU;

/// What opens the asking session's conversation, on an opened question.
pub const OPEN: &str = "Open";

/// What the wide office's health row that names what's being worked on is called (`super::wide`).
pub const WORKING: &str = "Working";

/// An office with no coworkers yet, in place of their cards (the user's choice, 27 Nov 2026).
pub const NO_COWORKERS: &str = zirc_proto::home::NO_COWORKERS;

/// The button under [`NO_COWORKERS`], which opens zirc.dev's page that adds one.
pub const HIRE: &str = zirc_proto::home::ADD_FIRST;

/// What heads what lately came for a coworker, on its page.
pub const RECENT: &str = "Recent";

/// What hides the conversation beside a coworker's page, where there's room for both (the
/// Mac's, as zirc.dev's board C: the user's choice, 29 Nov 2026).
pub const HIDE_CONVERSATION: &str = "Hide conversation";

/// What shows it again.
pub const SHOW_CONVERSATION: &str = "Show conversation";

/// What heads what a coworker's desk has under way, on its page: its branches with changes,
/// then what it landed today. The office's whole tree of it goes by the same name
/// ([`super::repo_tree::TITLE`]; the user's words, 1 Dec 2026: "In-flight work", and of this
/// heading, which said "Work in flight", "Yes, rename it").
pub const IN_FLIGHT: &str = "In-flight work";

/// A landing of the day, beside what it was, in [`DeskPage::in_flight`].
pub const LANDED: &str = "landed";

/// How many files a branch is changing: `1 file changing`, `4 files changing`.
#[must_use]
pub fn files_changing(n: usize) -> String {
    if n == 1 {
        "1 file changing".to_owned()
    } else {
        format!("{n} files changing")
    }
}

/// What heads a coworker's counts for the day, on its page.
pub const TODAY: &str = "Today";

/// What heads what wakes a coworker, on its page: zirc-proto's, as zirc.dev's job pages say it.
pub const WAKES_ON: &str = zirc_proto::coworkers::WAKES_ON;

/// What heads the office's people, first on the Office (the user's choice, 28 Nov 2026:
/// people, then coworkers, then sessions), as Messages heads them.
pub const PEOPLE: &str = super::plain::PEOPLE_SECTION;

/// A person's line on the Office while they're here themselves.
pub const HERE: &str = "Here";

/// A person's line on the Office while they're gone from the server, only their machines
/// there: never "away", which is what they say themselves (the design review, 1 Dec 2026).
pub const OFFLINE: &str = "Offline";

/// A coworker's wakes of the day as a sentence, with the link that says what a wake is
/// (newcomer simplification 3, the user's choice, 5 Dec 2026): `Woke 16 times today`.
fn woke_line(n: u32) -> TodayLine {
    let text = match n {
        0 => "Not woken yet today".to_owned(),
        1 => "Woke once today".to_owned(),
        n => format!("Woke {n} times today"),
    };
    TodayLine {
        text,
        explain: Some(zirc_proto::glossary::WHATS_A_WAKE.to_owned()),
    }
}

/// The person's questions a coworker has waiting, as a sentence: `No questions waiting for
/// you`, `1 question waiting for you`.
fn asked_line(n: u32) -> TodayLine {
    let text = match n {
        0 => "No questions waiting for you".to_owned(),
        1 => "1 question waiting for you".to_owned(),
        n => format!("{n} questions waiting for you"),
    };
    TodayLine {
        text,
        explain: None,
    }
}

/// zirc-proto's six words, [`zirc_proto::glossary::WAKE`] marked, as a desk's page shows them
/// under its wake line's link.
fn wake_glossary() -> Glossary {
    Glossary {
        title: zirc_proto::glossary::title(),
        terms: zirc_proto::glossary::terms()
            .into_iter()
            .map(|term| GlossaryTerm {
                marked: term.word == zirc_proto::glossary::WAKE,
                word: term.word.to_owned(),
                line: term.line,
            })
            .collect(),
    }
}

/// A desk's page's row for what it does: its own words, as zirc.dev's desk page heads them
/// (the user's choice, 5 Dec 2026: a role is only a template, so no row says "Role").
pub const JOB: &str = zirc_proto::coworkers::WHAT_IT_DOES;

/// A coworker's page's row for its desk.
pub const DESK: &str = "Desk";

/// A coworker's page's row for who added it.
pub const ADDED_BY: &str = zirc_proto::coworkers::ADDED_BY;

/// A coworker's job, on its page, while it has none: what such a coworker does, as the brief
/// of the role it amounts to says it (zirc-proto's `coworkers::NO_JOB_BRIEF`).
pub const NO_JOB: &str = zirc_proto::coworkers::NO_JOB_BRIEF;

/// What an empty desk's row offers in its ⋯'s place, which opens its sheet.
pub const SEAT: &str = "Take a desk";

/// A coworker's page's button that opens its page on zirc.dev to edit it.
pub const EDIT: &str = "Edit";

/// A coworker's page's button that opens its page on zirc.dev, where it's removed.
pub const REMOVE: &str = "Remove";

/// How many of the office's rows are on something, beside its name: `4 working`.
#[must_use]
pub fn working(n: usize) -> Option<String> {
    (n > 0).then(|| format!("{n} working"))
}

/// What copies the sentence that seats a session.
pub const COPY: &str = "Copy";

/// Where zirc.dev adds a coworker to the organisation `{org}`, under its address: under
/// zirc-proto's `OFFICE_PAGE_PATH`, which a test checks, as a `const` can't be built from another.
pub const HIRE_PAGE_PATH: &str = "/office/{org}/add";

/// zirc.dev's page at `web` that hires a coworker into the organisation `org`.
#[must_use]
pub fn hire_page(web: &str, org: &str) -> String {
    format!(
        "{}{}",
        web.trim_end_matches('/'),
        HIRE_PAGE_PATH.replace("{org}", org)
    )
}

/// zirc.dev's page at `web` for coworker `nick` of the organisation `org`, at its form for
/// its name: what its Edit opens ([`DeskPage::edit`]).
#[must_use]
pub fn coworker_web_page(web: &str, org: &str, nick: &str) -> String {
    format!(
        "{}{}",
        web.trim_end_matches('/'),
        zirc_proto::coworkers::COWORKER_NAME_PATH
            .replace("{org}", org)
            .replace("{name}", &fold(nick))
    )
}

/// How a coworker's desk stands, which its state line's colour and its card's frame say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum DeskState {
    /// A session sits there and is on something.
    Working,
    /// A session sits there and one of its questions waits for the person.
    Asked,
    /// A session sits there with nothing in progress.
    Idle,
    /// Nobody sits there: what comes for it waits.
    Empty,
}

impl Office {
    /// How many questions its rows' sessions asked the person, folded or not.
    #[must_use]
    pub fn questions(&self) -> usize {
        self.coworkers
            .iter()
            .filter(|c| c.question.is_some())
            .count()
            + self
                .sessions
                .iter()
                .chain(&self.sessions_folded)
                .filter(|d| d.question.is_some())
                .count()
    }
}

impl DeskState {
    /// Every state a desk can be in, for a page that draws a badge without the core (zirc.dev
    /// before the office's connection answers, the home page's hero): [`Self::tone`],
    /// [`Self::ring`] and [`Self::presence`] of each, as `DESK_MARKS`, so it reads this one rule.
    pub const ALL: [Self; 4] = [Self::Working, Self::Asked, Self::Idle, Self::Empty];

    /// Its colour, by zirc-theme's name for it, for a badge's strip and a row's dot: `ok`
    /// while a session sits there, working or idle, so the badge's strip matches its row's
    /// green while its watch runs (the user, 2 Dec 2026: "I think the
    /// expectation is that it's green when the desk is watching"); `warning` while it asked
    /// the person something; `muted` while nobody sits there, an empty desk's ring
    /// too: a question is the only mark that draws attention (the user's revision, 30 Nov).
    #[must_use]
    pub const fn tone(self) -> &'static str {
        match self {
            Self::Working | Self::Idle => "ok",
            Self::Asked => "warning",
            Self::Empty => "muted",
        }
    }

    /// How its desk's row and badge mark it where nothing more is known of its session
    /// ([`super::RowPresence`]): here while a session sits there, working or idle (the user,
    /// 3 Dec 2026: "green when at desk, and idle"), asking while it asked,
    /// gone while nobody sits there. A card the core makes knows more ([`DeskCard::mark`]).
    #[must_use]
    pub const fn presence(self) -> super::RowPresence {
        match self {
            Self::Working | Self::Idle => super::RowPresence::Here,
            Self::Asked => super::RowPresence::Asked,
            Self::Empty => super::RowPresence::Offline,
        }
    }

    /// The pose its character is drawn in ([`zirc_proto::characters::Pose`]): a still for each.
    #[must_use]
    pub const fn pose(self) -> Pose {
        match self {
            Self::Working => Pose::Working,
            Self::Asked => Pose::Asked,
            Self::Idle => Pose::Idle,
            Self::Empty => Pose::Empty,
        }
    }

    /// Whether its mark is a ring, not a dot: while nobody sits at the desk.
    #[must_use]
    pub const fn ring(self) -> bool {
        matches!(self, Self::Empty)
    }

    /// Whether the person should look: it asked them something, drawn in the warning colour.
    /// An empty desk with work waiting doesn't: its line says so, muted.
    #[must_use]
    pub const fn wants_you(self) -> bool {
        matches!(self, Self::Asked)
    }
}

/// The Office tab, top to bottom ([`Chat::office`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct Office {
    /// The office's name, atop every badge: `Home`, the organisation's ([`Chat::org_title`]),
    /// or [`OFFICE`] before it's known.
    pub name: String,
    /// Beside the office's name in its header: how many of its rows are on something,
    /// `4 working` ([`working`]). `None` while none are.
    pub working: Option<String>,
    /// What heads the office's people, above its coworkers: [`PEOPLE`].
    pub people_heading: String,
    /// A row per other person in the office (in `#agents`), those here, then those away, by
    /// name: never the person themself, who's in the sidebar's foot already (the user's
    /// choice, 30 Nov 2026), so a new office's People is its invite alone.
    pub people: Vec<OfficePerson>,
    /// The person themself, as the sidebar's foot draws them: their face, name and how they
    /// stand; `Connecting…` until connected and listed ([`crate::connection::CONNECTING`]).
    /// Always there: an `Option` for the apps that read it so.
    pub me: Option<OfficePerson>,
    /// Whether People shows its ghost row to ask someone in: nobody else is in the office
    /// (the user's choice, 30 Nov 2026). An app draws it where the person may invite.
    pub invite: bool,
    /// Beside People's heading while nobody else is in the office, [`NONE_YET`]: what an app
    /// says where it can't draw [`Office::invite`]'s row, as a self-hosted server has no invite
    /// page (the design review, 1 Dec 2026).
    pub people_none: Option<String>,
    /// What a coworker's badge says it is, beside the office's name:
    /// [`zirc_proto::coworkers::DESK`].
    pub desk: String,
    /// What no desk's badge says it is: [`zirc_proto::coworkers::SESSION_BADGE`].
    pub session_badge: String,
    /// What heads the cards: [`COWORKERS`].
    pub coworkers_heading: String,
    /// Beside it: `3 of 4 taken`. `None` with no coworkers.
    pub count: Option<String>,
    /// A card each, in the order they were hired.
    pub coworkers: Vec<DeskCard>,
    /// In place of the cards once the office's server has answered with none: `None` before
    /// it has, when [`Office::reaching`] says how that stands.
    pub no_coworkers: Option<NoCoworkers>,
    /// Beside the coworkers' heading in place of [`Office::count`] while there are none,
    /// [`NONE_YET`] (the user's choice, 30 Nov 2026), its plus adding one: whenever
    /// [`Office::no_coworkers`] is said.
    pub coworkers_none: Option<String>,
    /// Under the Desks heading, what a desk is, [`DESKS_ABOUT`], while the office is new to
    /// the person: as long as [`Office::intro`] is said.
    pub desks_about: Option<String>,
    /// Under the Sessions heading meanwhile, what a session at no desk is, [`SESSIONS_ABOUT`].
    pub sessions_about: Option<String>,
    /// The card atop the desks page meanwhile ([`OfficeIntro`]): once the office's server
    /// has said who sits where, until a session sits at a desk or the person presses Got it.
    pub intro: Option<OfficeIntro>,
    /// While the office's server hasn't been heard yet, in place of its coworkers' cards and
    /// of [`Office::no_coworkers`]: that the app is connecting, or that the server can't be
    /// reached. `None` once it has answered, and whenever coworkers are known.
    pub reaching: Option<Reaching>,
    /// What heads the sessions with no name of their own on the board, after the badges:
    /// [`UNNAMED`] (the user's word, 1 Dec 2026), where the Unnamed row opens.
    pub sessions_heading: String,
    /// Beside it: how many are online, folded or not, `3 working`. `None` while none are.
    pub sessions_count: Option<String>,
    /// Beside the sessions' heading in place of [`Office::sessions_count`] while there are
    /// none at all, [`NONE_YET`] (the user's choice, 30 Nov 2026).
    pub sessions_none: Option<String>,
    /// The newest of everyone's sessions at no desk, by the time each row shows, and any
    /// asking the person ([`zirc_proto::sessions::sessions`]).
    pub sessions: Vec<SessionRow>,
    /// The line the rest fold under, `29 more`, which opens to show them; `None` while none
    /// are.
    pub sessions_fold: Option<String>,
    /// The rest, in the same order, shown once [`Office::sessions_fold`] is opened.
    pub sessions_folded: Vec<SessionRow>,
    /// Beside the people's heading: how many are here, `2 here`. `None` while nobody is.
    pub people_count: Option<String>,
    /// The sessions a sidebar lists, by what the person would do next (newcomer
    /// simplification 7, the user's choices, 5 Dec 2026): those asking them, then those new
    /// since they looked, each group only while it has a row ([`super::SidebarSessions`]).
    pub sessions_groups: Vec<super::SessionGroup>,
    /// Under them, the one row the rest fold under, which unfolds them: `12 more working
    /// quietly · Nothing new for you`. `None` when every one is shown.
    pub sessions_quiet: Option<super::SessionsQuiet>,
    /// The rest, in the office's order, listed while [`Office::sessions_quiet`] is unfolded.
    pub sessions_hidden: Vec<SessionRow>,
    /// What each part says beside its heading while it's folded ([`SectionFold`]).
    pub folds: OfficeFolds,
    /// The sidebar's parts, top to bottom ([`OFFICE_PARTS`]): the agents, the people, the
    /// rooms. Sessions are none of them: their sessions are on the board.
    pub parts: Vec<OfficePart>,
    /// The "+" at the end of each part's heading ([`PartAdd::all`]).
    pub adds: Vec<PartAdd>,
    /// What heads the agents: [`AGENTS`]. Beside it, [`Office::count`], the named ones only.
    pub agents_heading: String,
    /// What the Agents heading's › opens ([`HeadingOpens::Agents`]): every agent at no desk
    /// on a page of its own (the user's choice, 2 Dec 2026).
    pub agents_page: AgentsPage,
    /// Under the named agents, the row for the sessions with no name of their own; `None`
    /// while none is working and none asked ([`UnnamedRow::of`]).
    pub unnamed: Option<UnnamedRow>,
}

/// What a part of a sidebar's heading says and does (the user's choices, 30 Nov and 1 Dec
/// 2026): its count, that something in it asked the person, which an app draws in the
/// warning colour, both still said while it's folded; and what its heading opens, which
/// takes its whole row's tap, with a `›` after its name, in every app.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SectionFold {
    /// As beside the heading while it's open: `3 of 4 taken`, `2 here`, `5 working`; for
    /// the rooms, how many have something unread, `2 unread`. `None` with nothing to count.
    pub count: Option<String>,
    /// [`SectionFold::count`] short, for where it doesn't fit beside the heading: `3 of 4`
    /// for `3 of 4 taken`; the same where it has no shorter form (`2 here`). An app shows
    /// the long one where it fits and this where it doesn't, never one cut mid-word.
    pub short: Option<String>,
    /// `asked you`, while a row in it waits on the person's answer, never how many. `None`
    /// while none does.
    pub asked: Option<String>,
    /// What its heading opens; `None` for a heading that opens nothing. An app that can't
    /// open it (People, signed out of zirc.dev) draws the heading plain.
    pub opens: Option<HeadingOpens>,
    /// What a screen reader says of the heading, its button: `Coworkers, 3 of 4 taken`.
    pub label: String,
    /// What a screen reader hints it does: `Opens the board`. `None` when it opens nothing.
    pub hint: Option<String>,
}

/// What a sidebar part's heading opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum HeadingOpens {
    /// The badge board: Desks'.
    Board,
    /// A page of just the agents at no desk: Agents' (the iPhone and the Mac, 2 Dec 2026).
    Agents,
    /// The office's people: People's, zirc.dev's People page.
    People,
    /// Every room: Rooms'.
    Rooms,
}

impl HeadingOpens {
    /// What a screen reader hints a heading that opens it does: `Opens the board`.
    #[must_use]
    pub fn hint(self) -> &'static str {
        match self {
            Self::Board => "Opens the board",
            Self::Agents => "Opens the agents",
            Self::People => "Opens the people",
            Self::Rooms => "Opens the rooms",
        }
    }
}

/// The office's sessions as [`Chat::office_sessions`] draws them: those shown, the line the rest
/// fold under, the rest, the Agents page's order, and those named by whose they are.
type SessionRowLists = (
    Vec<SessionRow>,
    Option<String>,
    Vec<SessionRow>,
    Vec<zirc_proto::sessions::PageRow>,
    std::collections::HashSet<String>,
);

/// The page of every agent at no desk, as AGENTS › opens it on every app (the user's choice,
/// 2 Dec 2026, mock a): no badges and no desks, one list in [`zirc_proto::sessions::
/// agents_page`]'s order, which is the sidebar's part unfolded.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct AgentsPage {
    /// Its title: `Agents`.
    pub title: String,
    /// Beside the title: `4 working · asked you`; `None yet` with none at all.
    pub count: Option<String>,
    /// Every one, asking first, then by recency, those away past the grace period last and
    /// [`SessionRow::look`] faded. Each row is three lines: [`SessionRow::name`] (bold),
    /// [`SessionRow::doing`] (the question in amber while one waits), then [`SessionRow::whose`]
    /// muted, [`SessionRow::active`] at the right.
    pub rows: Vec<SessionRow>,
    /// With none: [`zirc_proto::sessions::AGENTS_NONE`].
    pub none: Option<String>,
    /// Under it, muted: how one comes to show, [`zirc_proto::sessions::AGENTS_NONE_HOW`],
    /// its command in backticks.
    pub none_how: Option<String>,
}

impl AgentsPage {
    /// The page of the sessions `desks`, in `page`'s order, its count as the sidebar's
    /// part's `fold` says it.
    fn of<'a>(
        page: &[zirc_proto::sessions::PageRow],
        desks: impl Iterator<Item = &'a SessionRow>,
        fold: &SectionFold,
        named: &std::collections::HashSet<String>,
    ) -> Self {
        let by_key: HashMap<&str, &SessionRow> = desks
            .map(|desk| (desk.conversation.as_str(), desk))
            .collect();
        let rows: Vec<SessionRow> = page
            .iter()
            .filter_map(|row| {
                let desk = by_key.get(row.key.as_str())?;
                let mut desk = (*desk).clone();
                // Its name says whose it is already: no line saying it again.
                if named.contains(&desk.conversation) {
                    desk.whose.clear();
                }
                // Away, muted or faded: its dot grey, as every away row's, whatever it last did
                // (the design review, 2 Dec 2026: the faded row's dot was green).
                if row.look == zirc_proto::sessions::AgentLook::Plain {
                    return Some(SessionRow {
                        look: row.look,
                        ..desk
                    });
                }
                let away = super::RowPresence::Away;
                Some(SessionRow {
                    look: row.look,
                    tone: "muted".to_owned(),
                    row: super::OfficeRow {
                        presence: away,
                        tone: away.tone().to_owned(),
                        ring: away.ring(),
                        dimmed: away.dimmed(),
                        ..desk.row.clone()
                    },
                    ..desk
                })
            })
            .collect();
        let empty = rows.is_empty();
        let count = [fold.count.clone(), fold.asked.clone()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" \u{b7} ");
        Self {
            title: zirc_proto::sessions::HEADING.to_owned(),
            count: if empty {
                Some(NONE_YET.to_owned())
            } else {
                (!count.is_empty()).then_some(count)
            },
            rows,
            none: empty.then(|| zirc_proto::sessions::AGENTS_NONE.to_owned()),
            none_how: empty.then(|| zirc_proto::sessions::AGENTS_NONE_HOW.to_owned()),
        }
    }
}

impl SectionFold {
    /// The heading `heading`, saying `count` and `asked`, that opens `opens`.
    #[must_use]
    pub fn of(
        heading: &str,
        opens: Option<HeadingOpens>,
        count: Option<String>,
        asked: Option<String>,
    ) -> Self {
        let label = [Some(heading), count.as_deref(), asked.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(", ");
        Self {
            short: count.clone(),
            count,
            asked,
            opens,
            label,
            hint: opens.map(|opens| opens.hint().to_owned()),
        }
    }
}

/// The Office's parts' summaries while folded; the rooms' is [`super::RoomTabs::fold`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct OfficeFolds {
    /// The coworkers'.
    pub coworkers: SectionFold,
    /// The people's.
    pub people: SectionFold,
    /// The sessions'.
    pub sessions: SectionFold,
}

impl OfficeFolds {
    /// Each part's heading, saying `counts` (the coworkers', the people's, the sessions'),
    /// with how many coworkers and sessions asked the person.
    fn of(counts: [Option<String>; 3], coworkers_asked: usize, desks_asked: usize) -> Self {
        let [coworkers, people, sessions] = counts;
        Self {
            coworkers: SectionFold::of(
                AGENTS,
                Some(HeadingOpens::Board),
                coworkers,
                asked_you_count(coworkers_asked),
            ),
            people: SectionFold::of(PEOPLE, Some(HeadingOpens::People), people, None),
            sessions: SectionFold::of(
                AGENTS_AT_NO_DESK,
                Some(HeadingOpens::Agents),
                sessions,
                asked_you_count(desks_asked),
            ),
        }
    }
}

/// What heads the named agents atop the sidebar (the user's choice, 1 Dec 2026: one AGENTS
/// section, above People and Rooms).
pub const AGENTS: &str = zirc_proto::coworkers::COWORKERS;

/// What the row for the sessions with no name of their own says, under the named agents.
pub const UNNAMED: &str = "Unnamed sessions";

/// What heads the agent sessions at no desk, the sidebar's AGENTS and the board's part
/// ([`zirc_proto::sessions::HEADING`]).
pub const AGENTS_AT_NO_DESK: &str = zirc_proto::sessions::HEADING;

/// What a screen reader calls those sessions on that row: [`UNNAMED`], as it reads.
pub const UNNAMED_AGENTS: &str = UNNAMED;

/// What a screen reader hints the Unnamed row does: it opens their list, the board's UNNAMED part.
pub const OPENS_THE_LIST: &str = "Opens the list";

/// A part of the office's sidebar, in the order [`Office::parts`] gives every app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum OfficePart {
    /// The desks: each named one ([`Office::coworkers`]).
    Desks,
    /// The agent sessions at no desk, a row each with its own face: the busiest few, any that
    /// asked the person, those new since they looked, then one row for the rest
    /// ([`Office::sessions_groups`]).
    Agents,
    /// The people.
    People,
    /// The rooms ([`super::RoomTabs`]).
    Rooms,
}

/// What a part's heading's "+" opens: each app its own sheet or page for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize, TS)]
pub enum AddOpens {
    /// Add a desk: the app's Add sheet, or zirc.dev's add page.
    AddDesk,
    /// Invite someone into the office, where the app can: a self-hosted server has no invite
    /// page, so an app that can't open one draws no "+" there.
    Invite,
    /// A new room.
    NewRoom,
}

impl AddOpens {
    /// zirc.dev's page at `web` it opens for the office `org`, where an app has no sheet of
    /// its own for it: Add a desk's page, or the People page's invite. `None` for a new room,
    /// which every app makes itself.
    #[must_use]
    pub fn page(self, web: &str, org: &str) -> Option<String> {
        match self {
            Self::AddDesk => Some(hire_page(web, org)),
            Self::Invite => Some(format!(
                "{}{}",
                web.trim_end_matches('/'),
                zirc_proto::profile::office_invite_path(org)
            )),
            Self::NewRoom => None,
        }
    }
}

/// The "+" at the end of a part's heading, which every app draws from here (the user's choice,
/// 2 Dec 2026, said by Lisa: the Desks heading has one, as Rooms and the phones' headings do).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct PartAdd {
    /// The part whose heading has it.
    pub part: OfficePart,
    /// What a screen reader and a tooltip call it: `Add a desk`.
    pub label: String,
    /// What it opens.
    pub opens: AddOpens,
}

impl PartAdd {
    /// Each part's "+", in [`OFFICE_PARTS`]' order: Add a desk, Invite someone and New room;
    /// none for the agents, who come as their sessions start.
    #[must_use]
    pub fn all() -> Vec<Self> {
        OFFICE_PARTS
            .iter()
            .filter_map(|&part| {
                let (label, opens) = match part {
                    OfficePart::Desks => (zirc_proto::home::ADD_FIRST, AddOpens::AddDesk),
                    // An agent comes when a session starts: nothing to add here.
                    OfficePart::Agents => return None,
                    OfficePart::People => (super::words::INVITE_SOMEONE, AddOpens::Invite),
                    OfficePart::Rooms => (super::words::NEW_CHANNEL, AddOpens::NewRoom),
                };
                Some(Self {
                    part,
                    label: label.to_owned(),
                    opens,
                })
            })
            .collect()
    }
}

/// The sidebar's parts, top to bottom (the user's choices, 1 and 2 Dec 2026): the desks, the
/// agents at none, then the people and the rooms.
pub const OFFICE_PARTS: [OfficePart; 4] = [
    OfficePart::Desks,
    OfficePart::Agents,
    OfficePart::People,
    OfficePart::Rooms,
];

/// The row under the named agents for the sessions with no name of their own (the user's
/// choice, 1 Dec 2026): a stack mark, no face; `3 working · <the busiest's title>`, or, while
/// one of them asked the person, amber, `Asked you · <question>`. It opens their list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct UnnamedRow {
    /// Its name: [`UNNAMED`].
    pub title: String,
    /// Its line two: `3 working · Rotating the TLS certificates`, or `Asked you · Revoke …?`.
    pub line: String,
    /// Its line two's colour, by zirc-theme's name: `warning` while one asked, `muted` else.
    pub tone: String,
    /// Whether one of them asked the person something that waits.
    pub asked: bool,
    /// Whether its name is bold: something new in one of their conversations. Never a count.
    pub bold: bool,
    /// What a screen reader says of it: `Unnamed sessions, 3 working`, or `Unnamed sessions, one
    /// asked you: Revoke …?`.
    pub label: String,
    /// What a screen reader hints it does: [`OPENS_THE_LIST`].
    pub hint: String,
}

impl UnnamedRow {
    /// The row for the office's unnamed sessions, `shown` then `folded`, as it orders them,
    /// the busiest first; `None` while none is working and none asked. It reads them where
    /// they are, never copying one: the office is made on every change (its speed budget,
    /// chat/tests/perf.rs).
    #[must_use]
    pub fn of(shown: &[SessionRow], folded: &[SessionRow]) -> Option<Self> {
        let desks = || shown.iter().chain(folded);
        let asked = desks().find(|desk| desk.question.is_some());
        let busiest = desks().find(|desk| desk.online);
        if asked.is_none() && busiest.is_none() {
            return None;
        }
        let bold = desks().any(|desk| desk.row.bold);
        let (line, label) = if let Some(desk) = asked {
            let question = desk
                .question
                .as_ref()
                .map(|question| question.item.question.clone())
                .unwrap_or_default();
            (
                desk.row.words.clone(),
                format!("{UNNAMED_AGENTS}, one asked you: {question}"),
            )
        } else {
            let working = working(desks().filter(|desk| desk.online).count()).unwrap_or_default();
            let line = [Some(working.clone()), busiest.map(|desk| desk.name.clone())]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ");
            (line, format!("{UNNAMED_AGENTS}, {working}"))
        };
        Some(Self {
            title: UNNAMED.to_owned(),
            line,
            tone: if asked.is_some() { "warning" } else { "muted" }.to_owned(),
            asked: asked.is_some(),
            bold,
            label,
            hint: OPENS_THE_LIST.to_owned(),
        })
    }
}

/// What a folded part says while rows in it wait on the person: `asked you`, never how many
/// (the design review, 1 Dec 2026: the user's no-counts rule, as the bell's dot); none for
/// none.
#[must_use]
pub fn asked_you_count(n: usize) -> Option<String> {
    (n > 0).then(|| ASKED_YOU.to_lowercase())
}

/// `n more`, what opens the rows a sidebar's part holds back, of what where it says, as one
/// and as many (`1 more room`, `2 more rooms`); none for none.
#[must_use]
pub fn more_count(n: usize, what: Option<(&str, &str)>) -> Option<String> {
    (n > 0).then(|| match what {
        Some((one, _)) if n == 1 => format!("1 more {one}"),
        Some((_, many)) => format!("{n} more {many}"),
        None => format!("{n} more"),
    })
}

/// A person's row on the Office: their face, their name, and whether they're here with how
/// many sessions they have at work. A tap opens a conversation with them; the person's own
/// row opens nothing.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each bool is a style of its own: here, a ring, a dimmed face, a bold name"
)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct OfficePerson {
    /// Their nick, whose card a tap opens.
    pub nick: String,
    /// Their name as shown: `Henrik`.
    pub name: String,
    /// After it, muted, for the person themself: `you` ([`super::YOU`]).
    pub you: Option<String>,
    /// Their face.
    pub face: Face,
    /// Whether they're here themselves, not only their machines, and not said away.
    pub here: bool,
    /// How they stand, their mark ([`RowPresence::of_person`]): here, away or offline, by
    /// the rule a session's row stands by.
    pub presence: RowPresence,
    /// Their mark's colour, by zirc-theme's name: [`RowPresence::tone`].
    pub tone: String,
    /// Whether their mark is a ring, not a filled dot: away ([`RowPresence::ring`]).
    pub ring: bool,
    /// Whether their face is dimmed: offline ([`RowPresence::dimmed`]).
    pub dimmed: bool,
    /// Under their name: `Here · 2 sessions`, `Away: lunch · 1 session`, `Away`.
    pub line: String,
    /// How they stand alone, without their sessions: `Here`, `Away: lunch`, `Away`; what
    /// leads the column beside your conversation with them, after what the page says of them.
    pub standing: String,
    /// At the end of a one-line row (the user's choice, 30 Nov 2026), how many sessions they
    /// have at work, `6 sessions`; `None` with none. Never how they stand, which their mark
    /// says (the user's choice, 1 Dec 2026: "away" is the ring alone) and [`OfficePerson::label`]
    /// says in words.
    pub state: Option<String>,
    /// The row in words, for a screen reader and a tooltip: their name, how they stand and how
    /// many sessions they have at work, `Ana, Away: lunch`, `Raj, Offline, 1 session`.
    pub label: String,
    /// Whether their name is bold: anything in your conversation with them unread
    /// ([`super::OfficeRow::bold`]'s rule). Never for the person themself.
    pub bold: bool,
    /// Their row as a desk's and a session's is ([`super::OfficeRow`]), once you and they
    /// have said something to each other: line two the newest message, sent or received,
    /// with its time, and [`OfficePerson::line`] its detail (the user's choice, 6 Dec 2026).
    /// `None` before, and for the person themself: then the row is one line, as it was, its
    /// name on the same edge as a two-line row's: its smaller face sits centred in the
    /// list's face column (zirc-theme's `AvatarSizes`).
    pub row: Option<super::OfficeRow>,
}

/// Something a coworker's desk has under way, a row of [`DeskPage::in_flight`]: a branch
/// it's changing, `office-apps` · `4 files changing`, or what it landed today, `Sessions
/// slide…` · `landed`, each toned as it stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct FlightRow {
    /// What it is: a branch's name, or what a landing was.
    pub name: String,
    /// Whether [`FlightRow::name`] is a branch's, drawn in mono.
    pub mono: bool,
    /// How it stands, muted after it.
    pub state: String,
    /// Its dot's tone, by zirc-theme's name for it: `ok` once landed, `signal` while under way.
    pub tone: String,
}

/// One line of a coworker's day, on its page: `Woke 16 times today`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct TodayLine {
    /// The sentence.
    pub text: String,
    /// After it, a link that shows [`DeskPage::glossary`]: `what's a wake?`.
    pub explain: Option<String>,
}

/// zirc's few words, each with its line ([`zirc_proto::glossary`]), as a card shows them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct Glossary {
    /// What heads the card: `Zirc in six words`.
    pub title: String,
    /// The words, in the order people meet them.
    pub terms: Vec<GlossaryTerm>,
}

/// One of a [`Glossary`]'s words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct GlossaryTerm {
    /// The word, bold: `Wake`.
    pub word: String,
    /// After it: what it is.
    pub line: String,
    /// Whether it's the word the link asked about, highlighted.
    pub marked: bool,
}

/// Where an office not heard yet stands ([`Office::reaching`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum ReachingState {
    /// Connecting, or connected and waiting for the server to say who's there.
    Connecting,
    /// A connection was lost or refused before the office was heard.
    Unreachable,
}

/// What an office shows before its server has been heard, in place of its coworkers: quiet
/// while connecting, plain when the server can't be reached. Never that it has no coworkers,
/// which only the server's answer says, and no way to add one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct Reaching {
    /// Which of the two.
    pub state: ReachingState,
    /// Its line: [`CONNECTING_OFFICE`], [`OFFICE_UNREACHABLE`].
    pub line: String,
    /// Under it, what to do, when it can't be reached: [`OFFICE_UNREACHABLE_UNDER`].
    pub under: Option<String>,
}

/// What an office says in place of its coworkers while the app is connecting to its server.
pub const CONNECTING_OFFICE: &str = "Connecting to your office…";
/// What it says when its server can't be reached.
pub const OFFICE_UNREACHABLE: &str = "Can't reach the office's server.";
/// Under [`OFFICE_UNREACHABLE`]: what to do.
pub const OFFICE_UNREACHABLE_UNDER: &str = "Zirc keeps trying. Check your connection; if it stays down, its admin can see how the server stands in Settings.";

/// What an office with no coworkers shows in place of their cards.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct NoCoworkers {
    /// [`NO_COWORKERS`].
    pub line: String,
    /// The button that opens zirc.dev's hire page ([`hire_page`]): [`HIRE`].
    pub hire: String,
}

/// Under the Desks heading while the office is new to the person ([`Office::desks_about`]).
pub const DESKS_ABOUT: &str = "Standing jobs. A session sits at each one.";
/// Under the Sessions heading meanwhile ([`Office::sessions_about`]).
pub const SESSIONS_ABOUT: &str = "Claude Code and Codex doing one-off work.";
/// What heads the intro card on the desks page ([`OfficeIntro`]).
pub const INTRO_TITLE: &str = "How this office works";
/// Its paragraphs: what a desk is, in the glossary's words ([`zirc_proto::glossary::DESK`]),
/// then what a session at none is.
#[must_use]
pub fn intro_lines() -> Vec<String> {
    let desk = zirc_proto::glossary::line(zirc_proto::glossary::DESK).unwrap_or_default();
    vec![
        format!(
            "A desk is {desk}. You seat a Claude Code or Codex session at it, and it wakes when \
             its job needs it, for example when a build fails."
        ),
        "Sessions not at a desk are listed under Sessions. They're doing one-off work.".to_owned(),
    ]
}
/// The intro's button that puts it and the about lines away ([`Chat::set_intro_done`]).
pub const GOT_IT: &str = "Got it";
/// An empty desk's line two: `No session yet · Seat one`, or `No session yet · 2 waiting`.
pub const NO_SESSION_YET: &str = "No session yet";
/// After [`NO_SESSION_YET`] while nothing waits for the desk.
pub const SEAT_ONE: &str = "Seat one";

/// An empty desk's line two ([`NO_SESSION_YET`]): what waits for it, else [`SEAT_ONE`].
#[must_use]
pub fn no_session_yet(waiting: u32) -> String {
    match waiting {
        0 => format!("{NO_SESSION_YET}{}{SEAT_ONE}", super::office_row::SEPARATOR),
        n => format!(
            "{NO_SESSION_YET}{}{n} waiting",
            super::office_row::SEPARATOR
        ),
    }
}

/// How a seated desk's session stands, at the end of its line two: `working`, `idle`,
/// `away`, `offline`.
#[must_use]
pub fn seat_stands(desk: DeskState, presence: RowPresence) -> &'static str {
    match presence {
        RowPresence::Offline => "offline",
        RowPresence::Away => "away",
        RowPresence::Here | RowPresence::Asked if desk == DeskState::Working => "working",
        RowPresence::Here | RowPresence::Asked => "idle",
    }
}

/// The card atop the desks page that says what a desk is and what a session is (the user's
/// choice, 5 Dec 2026, newcomer simplification 1), drawn by the web and the Mac: shown, with
/// [`Office::desks_about`] and [`Office::sessions_about`], until a session sits at a desk or
/// the person presses [`OfficeIntro::got_it`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct OfficeIntro {
    /// [`INTRO_TITLE`].
    pub title: String,
    /// [`intro_lines`], a paragraph each.
    pub lines: Vec<String>,
    /// [`GOT_IT`]: puts it away ([`Chat::set_intro_done`]).
    pub got_it: String,
    /// What the Desks heading's "+" does, `Add a desk` ([`AddOpens::AddDesk`]).
    pub add: String,
}

impl OfficeIntro {
    fn new() -> Self {
        Self {
            title: INTRO_TITLE.to_owned(),
            lines: intro_lines(),
            got_it: GOT_IT.to_owned(),
            add: zirc_proto::home::ADD_FIRST.to_owned(),
        }
    }
}

/// A coworker's card in the office, drawn as its office badge (the user's choice, 27 Nov 2026):
/// clipped on, [`Office::name`] and [`Office::desk`] across the top, its character on its
/// colour, its name large, its job in small capitals, [`DeskCard::handle`] and a strip of
/// its state at the bottom, toned by [`DeskCard::desk`]: green working, amber asked or
/// empty, an empty desk's badge edged amber with its character faded, plain idle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DeskCard {
    /// Its nick, `john`: what its page and its conversation are found by.
    pub nick: String,
    /// The name it's shown by: `John`, or its job's, `Fixer`, while it has none of its own
    /// ([`Coworker::badge_name`]).
    pub name: String,
    /// Under the job, in mono: `@john · joined 27 Nov` ([`zirc_proto::coworkers::badge_handle`]).
    pub handle: String,
    /// Its character on its colour: the full figure on a card, dimmed while its desk is
    /// empty.
    pub face: Face,
    /// Its one state line: `Fixing build 431`, `Asked you · Land John's checkout fix?`,
    /// `At desk, idle`, `Empty · 1 waiting`. Empty while [`DeskCard::unheard`].
    pub state: String,
    /// How its desk stands.
    pub desk: DeskState,
    /// Its strip's colour, by zirc-theme's name ([`DeskState::tone`]): green while it works,
    /// amber while it asked, muted else.
    pub tone: String,
    /// Its dot's colour, by zirc-theme's name: its row's presence, as the sidebar's row draws
    /// it ([`super::RowPresence::tone`]): green while a seated session's watch runs, idle or
    /// working (the user's choice, 3 Dec 2026, "Green everywhere", replacing 1 Dec's grey for
    /// one at its desk and listening); amber while it asked; else as its session stands;
    /// `muted` while unheard.
    pub mark: String,
    /// Whether its dot is a ring, not filled: away ([`super::RowPresence::ring`]).
    pub mark_ring: bool,
    /// Whether its edge is drawn as an empty desk's ([`DeskState::ring`]): nobody sits there.
    pub ring: bool,
    /// Whether it's drawn from what the app's host knows of the office's staff, before the
    /// office's server has said who's there (the user's choice, 30 Nov 2026: "Badges from
    /// zirc.dev, greyed"): its name, job and picture, greyed, with no state, no desk's mark and
    /// no menu until the server answers. Nothing is said of its desk meanwhile.
    pub unheard: bool,
    /// What its session asked the person, which a tap on the card opens in place of its
    /// page: `None` while nothing waits ([`DeskState::Asked`] while something does).
    pub question: Option<OfficeQuestion>,
    /// What a screen reader says of the card: `John, Fixer, Fixing build 431`.
    pub label: String,
    /// What its ⋯ says, which opens the menu to step in ([`Chat::desk_menu`]): `Step in
    /// with John`. `None` for an empty desk, which has no ⋯.
    pub menu: Option<String>,
    /// In the ⋯'s place on an empty desk's row, the button that opens its sheet
    /// ([`Chat::empty_desk`]): [`SEAT`]. `None` while a session sits there.
    pub seat: Option<String>,
    /// After its name on a phone's list (mock M2): its job and how long since its
    /// conversation last heard something, `Fixer · 2h`.
    pub byline: String,
    /// Under it there: what its conversation last said, as Messages previews it; `None`
    /// before anything has.
    pub said: Option<String>,
    /// Its row wherever the office lists it, a coworker and a session alike: how it stands and
    /// line two ([`super::OfficeRow`]), which for a desk is the newest message in your
    /// conversation with it and its time; before any, who sits there, `Codex on m3-mac ·
    /// working` ([`seat_stands`]), which is its [`super::OfficeRow::detail`] after; at an
    /// empty desk, [`no_session_yet`].
    pub row: super::OfficeRow,
}

/// A session at no desk, in the office, drawn as a temporary badge: as a coworker's, but
/// dashed, [`Office::session_badge`] atop it, its tool's mark on its colour, its name in
/// mono, [`SessionRow::whose`] under it and [`SessionRow::doing`] in the strip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SessionRow {
    /// Its conversation, `henrik-mbp/cc-1`, which a tap opens.
    pub conversation: String,
    /// What it's called: its session's title, `Rotate the TLS certificates`, as its tool
    /// shows it, else the task it's on ([`Chat::agent_title`]); with neither, whose it is and
    /// its tool, `Henrik's Claude Code` (the user's choice, 30 Nov 2026); its id, `cc-1a2b3c`,
    /// only while whose it is isn't known either. Never the short name its watch made up (the
    /// user's choice, 29 Nov 2026: "title only").
    pub name: String,
    /// [`SessionRow::name`] as a row draws it: [`SessionRow::name_cut`] cut to the room
    /// there is, then this whole, its number, ` 2`, so numbered look-alikes never read the
    /// same however narrow (the design review, 6 Dec 2026: `Henrik Sandberg's ses… 2`).
    /// Empty for a name with no number.
    pub name_kept: String,
    /// [`SessionRow::name`] before [`SessionRow::name_kept`]: what a row may cut.
    pub name_cut: String,
    /// Whose it is and its tool: `Henrik's · Claude Code`, `Yours · Codex`. On
    /// [`AgentsPage::rows`], empty where its name says it already, `Your Claude Code` for a
    /// session with no title or task (the design review, 2 Dec 2026: "Your session" twice).
    pub whose: String,
    /// Its second line, the first of: what it asked the person, `Asked you · Revoke last
    /// month's TLS certificate?`, while [`SessionRow::question`] waits; what it's on now, its
    /// intent or what it took on, `Fixing build 11,482`; what it last wrote
    /// ([`SessionRow::said`]) (the user's choices, 29 Nov 2026, and the design review's, 30 Nov).
    /// Never its title, which is its name. `None` while there's none of these.
    pub doing: Option<String>,
    /// What it asked the person, which a tap opens in place of its conversation, its strip
    /// drawn in the warning colour: `None` while nothing waits.
    pub question: Option<OfficeQuestion>,
    /// What a screen reader says of the badge: `Rotate the TLS certificates, an agent at no
    /// desk, Henrik's · Claude Code, Rebased onto master, landing now`.
    pub label: String,
    /// Its tool's mark on its colour, without its owner's small face ([`Chat::face`]): whose it is
    /// is [`SessionRow::whose`].
    pub face: Face,
    /// Whether a watch of its is open.
    pub online: bool,
    /// Its dot's colour, by zirc-theme's name for it, as a coworker's [`DeskState::tone`]:
    /// `warning` while its question waits, `ok` while its watch is open, `muted` while away.
    pub tone: String,
    /// What its ⋯ says, which opens the menu to step in ([`Chat::desk_menu`]): `Step in
    /// with Rotate the TLS certificates`.
    pub menu: String,
    /// What it last wrote, in any room or conversation the person reads, its first line:
    /// `Rebased onto master, landing now` ([`Chat::last_words`]). [`SessionRow::doing`] says it
    /// unless a question comes first; a view that wants it alone reads it here.
    pub said: Option<String>,
    /// Its row wherever the office lists it, a coworker and a session alike: how it stands and
    /// line two ([`super::OfficeRow`]).
    pub row: super::OfficeRow,
    /// Whether [`SessionRow::name`] is its bare id, which is drawn in mono; a title is prose.
    pub mono: bool,
    /// How long since it last wrote or took something on, short, as a Messages row's time:
    /// `now`, `4m`, `3h`, `2d` ([`super::profile::ago_short`]); at the row's right, before its
    /// dot (the user's choice, 29 Nov 2026). `None` while it has done neither.
    pub active: Option<String>,
    /// How it's drawn on [`AgentsPage::rows`]: muted while away within
    /// [`zirc_proto::sessions::AWAY_GRACE_SECS`], faded at the list's end after; plain
    /// everywhere else (the design review, 2 Dec 2026: the look is the core's, never worked
    /// out in an app).
    pub look: zirc_proto::sessions::AgentLook,
}

/// What no desk's row takes beside what [`zirc_proto::sessions`] reads of it
/// ([`Chat::session_read`]).
struct DeskRead<'a> {
    /// Its face, its tool's mark on its colour.
    face: Face,
    /// What it asked the person, while it waits.
    asking: Option<&'a Asked>,
    /// [`SessionRow::said`].
    said: Option<String>,
    /// [`SessionRow::mono`].
    mono: bool,
    /// When it was last active, in seconds since the epoch.
    active: Option<u64>,
    /// How it stands, its row's dot.
    presence: super::RowPresence,
    /// Whether it's named by whose it is and its tool, having no title or task: line two
    /// doesn't say that again.
    named_whose: bool,
    /// The newest line in your conversation with it, from either side, and when
    /// ([`Chat::preview`]): its row's line two while it hasn't asked you anything.
    chat: Option<super::preview::Preview>,
}

/// A question an agent asked the person, opened from its asker's row on the Office, as a
/// sheet (the user's choices, 28 Nov 2026): the asker, when it asked, the question, what yes
/// and no do and its note, a note when the session has kept working since, then its answers,
/// its ⋯ menu and Open. The Office's rows have no answers of their own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct OfficeQuestion {
    /// What waits, as Waiting for you has it: its key answers it ([`Chat::answer_waiting`]);
    /// its face, question, what each answer does, its note, its buttons and its ⋯ menu are
    /// drawn as they are. A question put directly has no buttons here: [`OfficeQuestion::open`]
    /// opens its conversation to answer in.
    pub item: WaitingItem,
    /// The asker, as its row names it: `Luca`, `tls-rotation`.
    pub name: String,
    /// Whether [`OfficeQuestion::name`] is set in mono, as a session's is.
    pub mono: bool,
    /// Beside the name, muted: the coworker's job, `Reviewer`, or whose the session is and
    /// its tool, `Yours · Claude Code`; empty where it would repeat the name.
    pub under: String,
    /// Under the name, in the warning colour: `Asked you · 25m`, as its line in a conversation
    /// says it ([`zirc_proto::request::asked_you_when`]).
    pub asked: String,
    /// Over the answers, while the session has kept working since it asked (pushed, said a
    /// new task): `It has kept working since asking: 2 pushes, now on Rotate the staging
    /// certificates. If you answered in the session, it'll take this back.`
    pub kept_working: Option<String>,
    /// What the ⋯ button is called: [`MORE_ANSWERS`].
    pub more: String,
    /// The button that opens the asking session's conversation: [`OPEN`].
    pub open: String,
    /// That conversation: the coworker's, `john`, for a session at its desk; else the
    /// session's own, `henrik-mbp/cc-1`.
    pub opens: String,
}

/// A row of a coworker's page's About part: [`JOB`], [`DESK`] or [`ADDED_BY`] and what it
/// says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct AboutRow {
    /// Its label, muted: `Job`.
    pub label: String,
    /// What it says.
    pub text: String,
}

/// A role's brief as its Role row draws it (the user's choice, 2 Dec 2026, "Format + fold",
/// of Tess's one long paragraph): its structure drawn, its first lines shown, and the rest
/// under [`RoleBrief::more`]. No app parses or counts its lines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RoleBrief {
    /// What [`Chat::toggle_more`] takes to fold or unfold it.
    pub key: String,
    /// What shows: its paragraphs, numbered steps as a list, commands and Bazel targets in
    /// mono; its first block or two while folded ([`brief_folded`]).
    pub blocks: Vec<super::RichBlock>,
    /// Under them, what unfolds the rest, `5 more lines`, or folds it again,
    /// [`super::SHOW_LESS`]; `None` for one that fits.
    pub more: Option<String>,
    /// Whether it shows whole.
    pub open: bool,
}

/// `brief` with its Bazel targets marked as code, `//web:journeys`, so they draw in mono as
/// the commands in backticks do.
fn brief_marked(brief: &str) -> String {
    // Inside a code span already, a target is left as it is (the design review, 2 Dec 2026:
    // `bazel run //ops:journeys` lost its mono around the target).
    let mut in_code = false;
    brief
        .split_inclusive(char::is_whitespace)
        .map(|word| {
            let bare = word.trim_end();
            let core = bare.trim_end_matches([',', '.', ';', ')']);
            let marked =
                if !in_code && core.starts_with("//") && core.len() > 2 && !bare.contains('`') {
                    let tail = &word[core.len()..];
                    format!("`{core}`{tail}")
                } else {
                    word.to_owned()
                };
            if word.matches('`').count() % 2 == 1 {
                in_code = !in_code;
            }
            marked
        })
        .collect()
}

/// A role's brief folded: its first block, and the next too while the first is a short
/// line, `Each day, on the default branch:`, so it says what the role is for in a few lines
/// on a phone as on a computer (the design review, 2 Dec 2026: three source lines were six
/// on a phone), and how many lines it hides. `None` when that's all of it, or it hides too
/// few to fold ([`zirc_proto::fold::FOLD_AT_LEAST`]).
fn brief_folded(blocks: &[super::rich::Block]) -> Option<(Vec<super::rich::Block>, usize)> {
    let short = |block: &super::rich::Block| {
        matches!(block, super::rich::Block::Paragraph(spans)
            if spans.iter().map(|span| span.text.chars().count()).sum::<usize>() < BRIEF_SHORT)
    };
    let shown = if blocks.first().is_some_and(short) {
        2
    } else {
        1
    };
    let hidden: usize = blocks.iter().skip(shown).map(super::more::lines).sum();
    super::more::folds(hidden).then(|| (blocks[..shown].to_vec(), hidden))
}

/// How many characters a brief's first block may have and still be followed by the next
/// while folded: a heading line, not a paragraph.
const BRIEF_SHORT: usize = 60;

impl Chat {
    /// Coworker `nick`'s role's brief, folded as the person left it ([`RoleBrief`]): `None`
    /// for a ready-made role, whose words are one line, and before its brief is known.
    pub(super) fn role_brief(&self, nick: &str) -> Option<RoleBrief> {
        let brief = if let Some(own) = self.coworker_own_brief(nick) {
            own
        } else {
            let (_, None, Some(brief)) = self.coworker_first_job(nick)? else {
                return None;
            };
            brief
        };
        let key = format!("brief:{}", fold(nick));
        let blocks = super::rich::rich(&brief_marked(brief));
        let open = self.opened(&key);
        let (shown, more) = match brief_folded(&blocks) {
            None => (blocks, None),
            Some((start, hidden)) => {
                let words = super::more::hidden_words(hidden, "more line", "more lines");
                let more = Some(super::more::toggle_words(open, words));
                (if open { blocks } else { start }, more)
            }
        };
        Some(RoleBrief {
            key,
            blocks: shown.into_iter().map(super::RichBlock::from).collect(),
            more,
            open,
        })
    }
}

/// Something that came for a coworker, on its page or its empty desk's sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct CameRow {
    /// When, in mono: `09:12`, `Thu 18:30`.
    pub at: String,
    /// What: `CI woke it: build 431 failed`.
    pub text: String,
}

/// A part of a sentence, set in mono where it names something to type or find: a
/// repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct OfficeSpan {
    /// Its words.
    pub text: String,
    /// Whether they're set in mono.
    pub mono: bool,
}

/// A coworker's own page ([`Chat::desk_page`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DeskPage {
    /// Its nick, `john`.
    pub nick: String,
    /// Atop the page, as atop its badge: the office's name, `Home`.
    pub office: String,
    /// Beside it, the word its badge says: [`zirc_proto::coworkers::DESK`].
    pub badge: String,
    /// The name it's shown by, large: `John`.
    pub name: String,
    /// Its nick as it's written to and when it was hired, in mono under the name, as its
    /// badge says it: `@john · joined 27 Nov`.
    pub handle: String,
    /// Its character on its colour, filling the page's top.
    pub face: Face,
    /// How its desk stands.
    pub desk: DeskState,
    /// Its mark's colour on the face in its conversation's header, as its row's and its
    /// badge's ([`DeskCard::tone`]). The page itself has no status line: no dot, no task and
    /// no last wake under its buttons (the user's choice, 6 Dec 2026, "Drop both lines").
    pub tone: String,
    /// Whether that mark is a ring, not a dot ([`DeskCard::ring`]).
    pub ring: bool,
    /// Its Message button, which opens its conversation (the user's choice, 29 Nov 2026): in a
    /// panel beside the profile on a wide screen, across on a phone: `Message John`.
    pub message: String,
    /// What the button that opens this beside its conversation is called, where it's an icon
    /// (the phones' ⓘ, mock M3): `About John`.
    pub about_label: String,
    /// Under its name (the phones' sheet, mock M4): `@john · joined 27 Nov`, no role (the
    /// user's choice, 3 Dec 2026).
    pub title_line: String,
    /// Job, Desk and Added by.
    pub about: Vec<AboutRow>,
    /// What it does, its own words else its role's, as the What it does row draws it in place
    /// of its one line: `None` for a ready-made role's with no words of its own, which is that
    /// line ([`RoleBrief`]).
    pub brief: Option<RoleBrief>,
    /// What heads its job beside its conversation (mock M1): [`JOB`].
    pub job_heading: String,
    /// What it does in one line, its own words' first, else its job's: `Owns a broken default
    /// branch and failures nobody else owns.`, or [`NO_JOB`].
    pub job_line: String,
    /// What wakes it in one line, as its server says each: `the default branch is broken · a flaky test`.
    /// `None` before its server says.
    pub wakes_on_line: Option<String>,
    /// What heads its desk: [`DESK`].
    pub desk_heading: String,
    /// Its desk: `Claude Code on your m3-mac · since 08:23`, `Empty · 1 waiting`.
    pub desk_line: String,
    /// The button that opens its page on zirc.dev to edit it ([`coworker_web_page`]):
    /// [`EDIT`].
    pub edit: String,
    /// The button that opens its page on zirc.dev, where it's removed: [`REMOVE`], in the
    /// danger colour.
    pub remove: String,
    /// What heads what its desk has under way: [`IN_FLIGHT`].
    pub in_flight_heading: String,
    /// Its seated session's branches with changes, then what it landed today; empty while
    /// nothing is, when apps leave the card out.
    pub in_flight: Vec<FlightRow>,
    /// What heads its day: [`TODAY`].
    pub today_heading: String,
    /// Its day, as its server counts it, a sentence each: wakes, then questions to the person
    /// waiting.
    pub today: Vec<TodayLine>,
    /// What a [`TodayLine::explain`] link shows.
    pub glossary: Glossary,
    /// What heads what wakes it: [`WAKES_ON`].
    pub wakes_on_heading: String,
    /// What wakes it, a line each as its server says them; empty before its server says.
    pub wakes_on: Vec<String>,
    /// What heads what came lately: [`RECENT`].
    pub recent_heading: String,
    /// What woke it lately, newest first.
    pub recent: Vec<CameRow>,
    /// What heads its work: [`super::WORK`].
    pub work_heading: String,
    /// What its session at the desk took on and how each ended, newest first
    /// ([`Chat::coworker_work`]): the column says this, never its wakes again.
    pub work: Vec<super::WorkRow>,
    /// With no work heard, what's missing, in place of rows.
    pub work_empty: Option<String>,
}

/// What a screen reader says of a session's row: its name and what it is, whose it is unless
/// its name says so (`named_whose`), then line two, each part once.
fn session_label(
    badge: &zirc_proto::sessions::Badge,
    named_whose: bool,
    row: &super::OfficeRow,
) -> String {
    desk_label(
        &format!("{}, {}", badge.name, zirc_proto::sessions::LABEL),
        (!named_whose).then_some(badge.whose.as_str()),
        row,
    )
}

/// What a screen reader says of a coworker's or a session's row: `head`, then `whose` unless
/// line two says it already, then line two whole (its time and words), each part once.
fn desk_label(head: &str, whose: Option<&str>, row: &super::OfficeRow) -> String {
    let mut parts: Vec<&str> = vec![head];
    for part in [whose.filter(|w| *w != row.words), Some(row.line.as_str())]
        .into_iter()
        .flatten()
    {
        if !part.is_empty() && !parts.contains(&part) {
            parts.push(part);
        }
    }
    super::office_row::spoken(&parts.join(", "))
}

/// The sheet an empty desk opens ([`Chat::empty_desk`]): three steps on the person's computer
/// that seat a session there, the first ticked when one of their machines runs zirc.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct EmptyDesk {
    /// The coworker's nick, whose conversation Message opens.
    pub nick: String,
    /// Its character, dimmed.
    pub face: Face,
    /// `Seat a session at Julien`.
    pub title: String,
    /// Under it, muted: `Triage · last session ended Thu 18:30`.
    pub under: String,
    /// Over what waits: `1 waiting for Julien`. `None` while nothing does.
    pub waiting_heading: Option<String>,
    /// What waits, oldest first.
    pub waiting: Vec<CameRow>,
    /// Over the steps: [`SEAT_STEPS`].
    pub steps_heading: String,
    /// The steps, in order, each numbered by the app from 1 until done.
    pub steps: Vec<SeatStep>,
    /// Under the steps, live while the sheet is open: [`SEAT_WAITING`]. The sheet closes by
    /// itself once a session sits down, as [`Chat::empty_desk`] is then `None`.
    pub wait: String,
    /// Its Message button: `Message Julien`.
    pub message: String,
    /// What closes the sheet: [`CLOSE_SHEET`].
    pub close: String,
    /// Under the buttons, muted: that it closes by itself, and that a message waits too.
    pub foot: String,
}

/// One of an [`EmptyDesk`]'s steps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SeatStep {
    /// Whether it's done already, ticked: zirc running on one of the person's machines.
    pub done: bool,
    /// What to do: `Open Claude Code or Codex in` `web` (mono).
    pub text: Vec<OfficeSpan>,
    /// Under it, muted, before [`SeatStep::link`]: `Another computer?`.
    pub under: Option<String>,
    /// A link under it, which leaves the app: [`INSTALL_STEPS`].
    pub link: Option<String>,
    /// Where [`SeatStep::link`] goes: [`INSTALL_STEPS_URL`].
    pub url: Option<String>,
    /// The sentence to say and its Copy button.
    pub say: Option<CopyLine>,
}

/// Over an empty desk's steps.
pub const SEAT_STEPS: &str = "Three steps on your computer:";

/// Under an empty desk's steps while no session has sat down.
pub const SEAT_WAITING: &str = "Waiting for a session to sit down…";

/// The link to how zirc is installed, under an empty desk's first step.
pub const INSTALL_STEPS: &str = "Install steps";

/// Where [`INSTALL_STEPS`] goes: getting started's install step, in zirc.dev's docs.
pub const INSTALL_STEPS_URL: &str = "https://zirc.dev/docs/getting-started#2-install-zirc";

/// What closes the empty desk's sheet, which closes by itself once a session sits down.
pub const CLOSE_SHEET: &str = "Close";

/// What the office knows of the coworkers beyond their lines: the server's staff and seats,
/// what each desk hands over, and which questions its person was shown.
#[derive(Debug, Clone, Default)]
pub(super) struct Known {
    /// Whether the office's desks changed since its standing was read
    /// ([`zirc_proto::coworkers::CHANGED_KIND`]), for the app to read it again.
    stale: bool,
    /// The staff, as the server last said it, or as the app's host knows it until then
    /// ([`Chat::learn_host_staff`]).
    staff: Option<Staff>,
    /// Whether the app's host said what it knows of the staff: with no coworkers, the office
    /// has none, before its server says.
    host_said: bool,
    /// Whether [`Known::staff`] is the host's, not yet the server's.
    from_host: bool,
    /// Each coworker's handover, by nick.
    handovers: HashMap<String, Handover>,
    /// When the person was first shown each request's message, by its id: as this app said
    /// ([`Chat::question_shown`]), so each is said once, or as another of their apps did.
    pub(super) shown_requests: HashMap<String, DateTime<Utc>>,
}

impl Chat {
    /// Whether the office's desks changed since the app last read its standing: heard live,
    /// never from history, as connecting reads it anyway. The app reads it again
    /// [`zirc_proto::coworkers::RELOAD_AFTER_MS`] after this first says so, as it does when it
    /// connects, then takes it ([`Chat::take_office_stale`]). Anyone may say it: it only has
    /// the office read again.
    #[must_use]
    pub fn office_stale(&self) -> bool {
        self.office.stale
    }

    /// Whether the office is to be read again ([`Chat::office_stale`]), no longer once said.
    pub fn take_office_stale(&mut self) -> bool {
        std::mem::take(&mut self.office.stale)
    }

    /// Takes in `message`, if it says the office's desks changed, heard live rather than
    /// from `history` ([`Chat::office_stale`]).
    pub(super) fn heard_desks_changed(&mut self, message: &zirc_proto::Message, history: bool) {
        if !history && zirc_proto::coworkers::says_changed(message) {
            self.office.stale = true;
        }
    }

    /// Takes in how the organisation's coworkers stand, as its server's content API says
    /// ([`zirc_proto::roles::PATH`]): who they are, what they look like and their seats,
    /// which hold until a line of a coworker's says otherwise.
    pub fn learn_standing(&mut self, standing: Standing) {
        let now = (self.clock)();
        for coworker in &standing.staff.coworkers {
            let nick = fold(&coworker.name);
            self.roles.insert(nick.clone());
            // What its server's metadata says wins: it's said as it changes.
            self.role_looks.entry(nick).or_insert_with(|| Look {
                picture: coworker.picture.clone(),
                hue: coworker.hue,
            });
        }
        for seat in standing.seats {
            let nick = fold(&seat.role);
            self.roles.insert(nick.clone());
            let known = self.role_seats.entry(nick).or_insert((now, seat.clone()));
            if known.0 <= now {
                *known = (now, seat);
            }
        }
        if !standing.staff.coworkers.is_empty() {
            self.office.staff = Some(standing.staff);
            self.office.from_host = false;
            self.reports_to_coworkers();
        }
    }

    /// Takes in the office's staff as the app's host knows it, zirc.dev's own record of
    /// whom it hired, before the office's server has said: its coworkers are drawn at once,
    /// [`DeskCard::unheard`], so an office of four never reads as one of none while the
    /// app connects (the user's choice, 30 Nov 2026: "Badges from zirc.dev, greyed"). What
    /// the server says, once it does, wins.
    pub fn learn_host_staff(&mut self, staff: Staff) {
        self.office.host_said = true;
        if staff.coworkers.is_empty() {
            return;
        }
        // The server has said already: a coworker the host has added since, which the server
        // hasn't yet, joins its staff, so one just added shows at once by its name and face
        // (the states' pictures, 1 Dec 2026: a bare nick until a reload).
        if let Some(known) = self.office.staff.as_mut() {
            for coworker in staff.coworkers {
                let nick = fold(&coworker.name);
                if known.coworker(&nick).is_some() {
                    continue;
                }
                self.roles.insert(nick.clone());
                self.role_looks.entry(nick).or_insert_with(|| Look {
                    picture: coworker.picture.clone(),
                    hue: coworker.hue,
                });
                known.coworkers.push(coworker);
            }
            return;
        }
        for coworker in &staff.coworkers {
            let nick = fold(&coworker.name);
            self.roles.insert(nick.clone());
            self.role_looks.entry(nick).or_insert_with(|| Look {
                picture: coworker.picture.clone(),
                hue: coworker.hue,
            });
        }
        self.office.staff = Some(staff);
        self.office.from_host = true;
        self.reports_to_coworkers();
    }

    /// The nick of the desk that takes `report`: a role seated under the report's own name, as
    /// a desk's seat says it, else of the desks on its signal ([`Staff::on_report`], as the
    /// office's server picks), one with a session at it, working in the repository it's about
    /// before others, else the first of them.
    pub(super) fn taker_of(&self, report: &zirc_proto::job_report::JobReport) -> Option<String> {
        let job = &report.role;
        if self
            .role_seat(job)
            .is_some_and(|seat| seat.holder.is_some())
        {
            return Some(fold(job));
        }
        let on = self
            .office
            .staff
            .as_ref()?
            .on_report(job, report.kind, report.tool);
        let seated = |desk: &&Coworker| {
            self.role_seat(&desk.name)
                .is_some_and(|seat| seat.holder.is_some())
        };
        let here =
            |desk: &&Coworker| report.repository.is_some() && desk.repository == report.repository;
        on.iter()
            .find(|desk| seated(desk) && here(desk))
            .or_else(|| on.iter().find(|desk| seated(desk)))
            .or_else(|| on.first())
            .map(|desk| desk.name.clone())
    }

    /// Whether the coworkers drawn are the host's, before the office's server has said who's
    /// there ([`DeskCard::unheard`]).
    fn staff_unheard(&self) -> bool {
        self.office.from_host && !self.office_answered()
    }

    /// Whether the office's server has said who's there: the end of a `WHO`, or, for an
    /// office that joins no room, its rooms listed, as nobody will be said to be anywhere.
    /// What was heard then holds while a connection is lost.
    fn office_answered(&self) -> bool {
        self.office_heard
            || (self.listed_once
                && !self
                    .conversations
                    .iter()
                    .any(|conversation| conversation.kind == super::Kind::Channel))
    }

    /// Takes in what coworker `handover.coworker`'s desk hands over, as its server's content
    /// API says ([`zirc_proto::desk::HANDOVER_PATH`]).
    pub fn learn_handover(&mut self, handover: Handover) {
        self.office
            .handovers
            .insert(fold(&handover.coworker), handover);
    }

    /// The coworkers the office has, by nick, in the order they were hired: the server's
    /// staff where it said one, else every role its lines name.
    #[must_use]
    pub fn coworker_nicks(&self) -> Vec<String> {
        match &self.office.staff {
            Some(staff) => staff.coworkers.iter().map(|c| fold(&c.name)).collect(),
            None => self.roles.iter().cloned().collect(),
        }
    }

    pub(super) fn coworker_of(&self, nick: &str) -> Option<&Coworker> {
        self.office.staff.as_ref()?.coworker(&fold(nick))
    }

    /// What coworker `nick`'s badge, its row and every conversation's header call it: its
    /// staff's badge name (its job's, while it has no name of its own), else
    /// [`Chat::coworker_name`]. One name everywhere a coworker shows.
    pub(super) fn badge_name_of(&self, nick: &str) -> String {
        self.coworker_of(nick)
            .map_or_else(|| self.coworker_name(nick), Coworker::badge_name)
    }

    /// The name coworker `nick` is shown by: `John`, from the office's staff, else as its
    /// server names it on IRC (its badge's name, METADATA `display-name`, for an app that asks
    /// no content API, as the web chat), else its nick.
    pub(super) fn coworker_name(&self, nick: &str) -> String {
        self.coworker_of(nick).map_or_else(
            || self.said_name(nick).unwrap_or_else(|| fold(nick)),
            // Its one name: its own, or its role's title while it has none.
            Coworker::badge_name,
        )
    }

    /// Each desk of the office by its nick, with the one name it's shown by
    /// ([`Chat::coworker_name`]): what a phone keeps between runs, as a push comes with no
    /// roster and still names a desk as the office does ([`Chat::learn_desk_names`]).
    #[must_use]
    pub fn desk_names(&self) -> Vec<(String, String)> {
        let staff = self.office.staff.iter();
        staff
            .flat_map(|staff| &staff.coworkers)
            .map(|coworker| (fold(&coworker.name), self.coworker_name(&coworker.name)))
            .collect()
    }

    /// Coworker `nick`'s job as people read it ([`Staff::job_title`]): `Fixer`, or a job of
    /// the office's own by the name it was given.
    pub(super) fn coworker_job(&self, nick: &str) -> Option<String> {
        let job = self.coworker_of(nick)?.jobs.first()?;
        self.office.staff.as_ref().map(|staff| staff.job_title(job))
    }

    /// What's known of coworker `nick`'s first job: its name, the ready-made job it is, if
    /// one, and what it does as the office defined it, where the staff holds its definition.
    /// The host's staff names each coworker's jobs but none of their definitions (zirc.dev's
    /// office layout), so before the server has said, a ready-made job still reads from its
    /// name, and an office's own by its name alone, never as no job (the design review, 1 Dec
    /// 2026: "No job yet" under "Fixer · @john").
    fn coworker_first_job(&self, nick: &str) -> Option<(&str, Option<JobKind>, Option<&str>)> {
        let name = self.coworker_of(nick)?.jobs.first()?;
        let brief = self
            .office
            .staff
            .as_ref()
            .and_then(|staff| staff.job(name))
            .map(|job| job.brief.as_str());
        Some((name, JobKind::of_name(name), brief))
    }

    /// What desk `nick` does in its own words ([`Coworker::brief`]), which win over its
    /// role's ([`zirc_proto::coworkers::Staff::duty`]); `None` for a desk with none, or a
    /// blank one.
    fn coworker_own_brief(&self, nick: &str) -> Option<&str> {
        self.coworker_of(nick)?
            .brief
            .as_deref()
            .filter(|brief| !brief.trim().is_empty())
    }

    /// What coworker `nick` does and what wakes it, on its page: its own words where it has
    /// them, else its job's.
    fn coworker_job_words(&self, nick: &str) -> String {
        if let Some(own) = self.coworker_own_brief(nick) {
            return own.to_owned();
        }
        match self.coworker_first_job(nick) {
            None => NO_JOB.to_owned(),
            Some((_, Some(kind), _)) => format!(
                "{} {} {}.",
                kind.line(),
                zirc_proto::coworkers::WAKES_ON,
                kind.wakes()
            ),
            Some((_, None, Some(brief))) => brief.to_owned(),
            Some((_, None, None)) => self.coworker_job(nick).unwrap_or_default(),
        }
    }

    /// What desk `nick` does in one line, beside its conversation (mock M1): the first line of
    /// its own words, else of its job's, `Owns a broken default branch and failures nobody else
    /// owns.`, with no role's name before it (the user's choice, 5 Dec 2026: a role is only a
    /// template); what wakes it is a part of its own there ([`DeskPage::wakes_on_line`]).
    fn coworker_job_line(&self, nick: &str) -> String {
        let does = if let Some(own) = self.coworker_own_brief(nick) {
            Some(own)
        } else {
            let Some((_, kind, brief)) = self.coworker_first_job(nick) else {
                return NO_JOB.to_owned();
            };
            kind.map(JobKind::line).or(brief)
        };
        // Its first line as read, not as typed ([`zirc_proto::coworkers::brief_line`]).
        match does.map(zirc_proto::coworkers::brief_line) {
            Some(line) if !line.is_empty() => line,
            _ => self.coworker_job(nick).unwrap_or_default(),
        }
    }

    /// What the session at coworker `nick`'s desk is on, in words: its live intent or
    /// what it's taking on, else what the desk last handed over while it's seated.
    pub(super) fn coworker_doing(&self, seat: &Seat, now: DateTime<Utc>) -> Option<String> {
        let holder = seat.holder.as_ref()?;
        self.doing_words(&holder.machine, &holder.session.session, now)
    }

    /// What session `session` on `machine` is on, in words: its live intent's task or
    /// summary, or what it's taking on. `None` with nothing in progress.
    pub(super) fn doing_words(
        &self,
        machine: &str,
        session: &str,
        now: DateTime<Utc>,
    ) -> Option<String> {
        let doing = self.doing_now(machine, session, now);
        if doing.active {
            let said = doing.task.unwrap_or_else(|| {
                doing
                    .lead
                    .split_once(' ')
                    .map_or(doing.lead.clone(), |(_, words)| words.to_owned())
            });
            // One line, a badge's strip: zircd's own intent said short.
            return zirc_proto::short_intent(&said, doing.auto).or(Some(said));
        }
        None
    }

    /// What of `asked` the session at the desk `seat` asked, the longest waiting first.
    fn seat_asked<'a>(seat: &Seat, asked: &'a [Asked]) -> Option<&'a Asked> {
        let holder = seat.holder.as_ref()?;
        asked_by(asked, &holder.machine, &holder.session.session)
    }

    /// What the opened question of `asked` says at `now`, its asker named `name` (in mono
    /// with `mono`), `under` beside it.
    fn office_question(
        &self,
        asked: &Asked,
        name: String,
        mono: bool,
        under: String,
        now: DateTime<Utc>,
    ) -> OfficeQuestion {
        let mut item = asked.item.clone();
        // Open does what Reply did: there's one way to the conversation.
        item.buttons.retain(|b| b.action != WaitingAction::Reply);
        // Never the name twice, as `Your session` under `Your session` (the design review, 1 Dec
        // 2026): nothing under it then.
        let under = if under == name { String::new() } else { under };
        OfficeQuestion {
            item,
            name,
            mono,
            under,
            asked: zirc_proto::request::asked_you_when(&super::profile::ago_short(asked.at, now)),
            kept_working: self.kept_working(&asked.machine, &asked.session, asked.at, now),
            more: MORE_ANSWERS.to_owned(),
            open: OPEN.to_owned(),
            // At a desk, the coworker's conversation: one per desk (the user's choice, 4 Dec
            // 2026), never its session's room beside it.
            opens: {
                let room = super::agent_channel(&asked.machine, &asked.session);
                self.folds_into_role(&room).unwrap_or(room)
            },
        }
    }

    /// Whether session `session` on `machine` has kept working since it asked at `since`,
    /// and in what words ([`zirc_proto::request::kept_working`]): it pushed since, or said a
    /// task it hadn't before (an intent unlike its last, or `taking:`). `None` while it
    /// hasn't, as a session waiting on its answer doesn't.
    fn kept_working(
        &self,
        machine: &str,
        session: &str,
        since: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Option<String> {
        let mut pushes = std::collections::HashSet::new();
        let mut intent_before: Option<(DateTime<Utc>, &str)> = None;
        let mut intents_after: Vec<&str> = Vec::new();
        for entry in self.conversations.iter().flat_map(|c| &c.entries) {
            let super::conversation::EntryKind::Zirc(message) = &entry.kind else {
                continue;
            };
            if message.session != session || !entry.from.eq_ignore_ascii_case(machine) {
                continue;
            }
            match &message.event {
                zirc_proto::Event::Push { head, branch, .. } if entry.time >= since => {
                    // Said in more than one channel, it's one push.
                    pushes.insert((branch.as_str(), head.as_str()));
                }
                zirc_proto::Event::Intent { summary, .. } if entry.time < since => {
                    if intent_before.is_none_or(|(at, _)| at <= entry.time) {
                        intent_before = Some((entry.time, summary.as_str()));
                    }
                }
                zirc_proto::Event::Intent { summary, .. } => intents_after.push(summary.as_str()),
                _ => {}
            }
        }
        let before = intent_before.map(|(_, summary)| summary);
        let new_intent = intents_after.iter().any(|summary| Some(*summary) != before);
        // A claim is known to the second.
        let new_claim = self
            .claim(machine, session)
            .is_some_and(|(_, at)| at.timestamp() >= since.timestamp());
        if pushes.is_empty() && !new_intent && !new_claim {
            return None;
        }
        let now_on = self.doing_words(machine, session, now);
        Some(zirc_proto::request::kept_working(
            pushes.len(),
            now_on.as_deref(),
        ))
    }

    /// The pose coworker `nick`'s face is drawn in: how its desk stands now, and at rest before
    /// the server has said who's there, as its card says nothing of its desk then.
    pub(super) fn role_pose(&self, nick: &str) -> Pose {
        if self.staff_unheard() {
            return Pose::Idle;
        }
        // An empty desk says so without the list of who's asking, which is made from every
        // request heard: a face is drawn in many rows.
        if self
            .role_seat(nick)
            .is_none_or(|seat| seat.holder.is_none())
        {
            return DeskState::Empty.pose();
        }
        let asked = self.waiting_asked(chrono::Offset::fix(&Utc));
        self.desk_state(nick, &asked, (self.clock)()).0.pose()
    }

    /// How coworker `nick`'s desk stands at `now`, its state line, and what of `asked` its
    /// session asked the person.
    fn desk_state<'a>(
        &self,
        nick: &str,
        asked: &'a [Asked],
        now: DateTime<Utc>,
    ) -> (DeskState, String, Option<&'a Asked>) {
        let seat = self.role_seat(nick);
        match seat.as_ref().filter(|seat| seat.holder.is_some()) {
            None => (
                DeskState::Empty,
                zirc_proto::desk::empty(seat.map_or(0, |seat| seat.waiting)),
                None,
            ),
            Some(seat) => match Self::seat_asked(seat, asked) {
                Some(asked) => (
                    DeskState::Asked,
                    zirc_proto::request::asked_you(&asked.item.question),
                    Some(asked),
                ),
                None => match self.coworker_doing(seat, now) {
                    Some(doing) => (DeskState::Working, doing, None),
                    None => (DeskState::Idle, AT_DESK_IDLE.to_owned(), None),
                },
            },
        }
    }

    /// The line a profile shows under a name, the same on a badge and a direct message's
    /// panel ([`Chat::context`]), days on a clock `offset` from UTC: a coworker's, the day it
    /// was hired, `@john · joined 27 Nov`; a person's, when they were last seen while they
    /// aren't here, `@bob · last seen Thu 11:50` (the user's choice, 4 Dec 2026), else `@bob`.
    pub(super) fn badge_handle(
        &self,
        nick: &str,
        offset: FixedOffset,
        now: DateTime<Utc>,
    ) -> String {
        if !self.is_role(nick) {
            let wall = |at: DateTime<Utc>| at.with_timezone(&offset).naive_local();
            let seen = self
                .last_seen(nick)
                .map(|at| profile::list_when(wall(at), wall(now)));
            return profile::person_handle(&fold(nick), seen.as_deref());
        }
        let hired = self.hired_day(nick, offset, now);
        zirc_proto::coworkers::badge_handle(&fold(nick), hired.as_deref())
    }

    /// The day coworker `nick` was hired, as each app words a day on a clock `offset` from
    /// UTC: `27 Nov`. `None` while it's unknown.
    pub(super) fn hired_day(
        &self,
        nick: &str,
        offset: FixedOffset,
        now: DateTime<Utc>,
    ) -> Option<String> {
        self.coworker_of(nick)
            .and_then(|c| c.hired)
            .and_then(|at| DateTime::from_timestamp(i64::try_from(at).ok()?, 0))
            .map(|at| {
                profile::day_when(
                    at.with_timezone(&offset).naive_local(),
                    now.with_timezone(&offset).naive_local(),
                )
            })
    }

    /// A coworker's dot, its row's and its badge's: green while its seated session's watch runs,
    /// idle said in words only (the user's choice, 3 Dec 2026, "Green everywhere", over 1 Dec's
    /// grey ring for one at its desk and listening); amber while it asked; empty and gone as
    /// its session stands. Seated, its dot follows its session's watch, as every session's
    /// does: a session keeps its seat a while after its watch goes, but it's no longer here
    /// (the user's choice, 5 Dec 2026: "seated is different from presence"). Green, too,
    /// while its machine hasn't said how its watch stands.
    fn coworker_presence(
        &self,
        desk: DeskState,
        asked: bool,
        holder: Option<&super::stepping_in::Seated>,
        active: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> super::RowPresence {
        let listening = holder.and_then(|seated| self.listening(&seated.machine, &seated.session));
        match (desk, &listening) {
            (DeskState::Working | DeskState::Idle, None) if !asked => desk.presence(),
            _ => super::RowPresence::of(asked, listening.as_ref(), active, now),
        }
    }

    pub(super) fn desk_card(
        &self,
        nick: &str,
        asked: &[Asked],
        wakes: &dyn Fn(&str) -> super::coworker_row::Shown,
        offset: FixedOffset,
        now: DateTime<Utc>,
    ) -> DeskCard {
        let name = self.badge_name_of(nick);
        let unheard = self.staff_unheard();
        let (desk, state, asked) = self.desk_state(nick, asked, now);
        // Before the server has said who's there, nothing is said of its desk.
        let (state, asked) = if unheard {
            (String::new(), None)
        } else {
            (state, asked)
        };
        let question =
            asked.map(|asked| self.office_question(asked, name.clone(), false, String::new(), now));
        let direct = self.direct_row_heard(
            fold(nick),
            &|nick, session| self.heard(nick, session),
            wakes,
        );
        let byline = direct.when.unwrap_or_default();
        let row = if unheard {
            super::OfficeRow::unheard()
        } else {
            let holder = self.seated(nick);
            let active = holder.as_ref().and_then(|seated| {
                let at = self.last_active(&seated.machine, &seated.session, None)?;
                DateTime::from_timestamp(i64::try_from(at).ok()?, 0)
            });
            let presence =
                self.coworker_presence(desk, question.is_some(), holder.as_ref(), active, now);
            // Line two: while it asked you, that, in amber; at an empty desk, `No session
            // yet · Seat one`, in amber too (the user's choice, 5 Dec 2026, newcomer
            // simplification 1); else the newest message in your conversation with it, sent
            // or received, with its time, as every other row (the user's choice, 6 Dec 2026).
            // Who sits there and how they stand, `Codex on m3-mac · working`, is line two
            // only until there's a message, and the row's detail from then on.
            let seat = self.role_seat(nick);
            let waiting = seat.as_ref().map_or(0, |seat| seat.waiting);
            let sitting = seat
                .and_then(|seat| seat.holder)
                .map(|sitting| self.seat_said(&sitting, desk, presence));
            let row = match (question.is_some(), &sitting) {
                (true, _) => super::OfficeRow::new(presence, active, state.clone(), now),
                (false, Some(sitting)) => {
                    let names = self.row_names(nick);
                    match self.newest_preview(names.iter().map(String::as_str)) {
                        Some(said) => {
                            super::OfficeRow::new(presence, Some(said.at), said.text, now)
                        }
                        None => super::OfficeRow::new(presence, None, sitting.clone(), now),
                    }
                }
                (false, None) => super::OfficeRow {
                    asked: true,
                    ..super::OfficeRow::new(presence, None, no_session_yet(waiting), now)
                },
            };
            match sitting {
                Some(sitting) => row.with_detail(sitting),
                None => row,
            }
        };
        // Bold while its conversation, which Message opens, has anything unread: the
        // coworker's, by its nick.
        let row = super::OfficeRow {
            bold: self.is_unread(nick),
            ..row
        };
        // What a screen reader says: its name, then line two whole, which an app reads no
        // more of (the iPhone's review, 1 Dec 2026: line two was read twice).
        let label = desk_label(&name, None, &row);
        let mark = if unheard {
            "muted"
        } else {
            row.presence.tone()
        }
        .to_owned();
        let mark_ring = row.presence.ring() && !unheard;
        DeskCard {
            row,
            // Every heard coworker has its menu, an empty desk's too: Message, Edit, Remove.
            menu: (!unheard).then(|| super::stepping_in::menu_label(&name)),
            seat: (!unheard && desk == DeskState::Empty).then(|| SEAT.to_owned()),
            nick: fold(nick),
            name,
            handle: self.badge_handle(nick, offset, now),
            face: self.role_face_in(nick, if unheard { Pose::Idle } else { desk.pose() }),
            state,
            tone: if unheard { "muted" } else { desk.tone() }.to_owned(),
            // Its dot is its row's presence (the user's rule, 30 Nov 2026): green while a
            // session there listens or was just active, a grey ring away, solid grey with
            // nobody there, amber while it asked.
            mark,
            mark_ring,
            ring: desk.ring() && !unheard,
            unheard,
            desk,
            question,
            label,
            byline,
            said: direct.preview,
        }
    }

    /// Everyone's agent sessions their machines name, online or away, and any other asking
    /// the person, that sit at no coworker's desk, split as [`zirc_proto::sessions::sessions`] decides: those in the
    /// office, online first, then by name; the line the rest fold under; and the rest.
    fn office_sessions(&self, asked: &[Asked]) -> SessionRowLists {
        let now = (self.clock)();
        // Every session its machine names, and any other asking the person: its question
        // is on its row, so it has one.
        let mut sessions = self.named_sessions();
        for asked in asked {
            let named = sessions.iter().any(|(nick, session)| {
                zirc_proto::session::same(nick, session, &asked.machine, &asked.session)
            });
            if !named && !asked.machine.is_empty() {
                sessions.push((asked.machine.clone(), asked.session.clone()));
            }
        }
        // Each desk as read, by its key, for its row once the rule has placed it.
        let mut read: HashMap<String, DeskRead> = HashMap::new();
        let words = self.last_words();
        let called = self.sessions_called();
        let seen: Vec<zirc_proto::sessions::Seen> = sessions
            .into_iter()
            .filter(|(nick, session)| self.desk_of(nick, session).is_none())
            .map(|(nick, session)| {
                let said = self.said_of(&words, &nick, &session);
                let (seen, desk) = self.session_read(&called, &nick, &session, asked, said);
                read.insert(seen.key.clone(), desk);
                seen
            })
            .collect();
        let desks = zirc_proto::sessions::sessions(&zirc_proto::sessions::Facts {
            seen,
            now: u64::try_from(now.timestamp()).unwrap_or_default(),
        });
        let drawn = |badges: Vec<zirc_proto::sessions::Badge>| -> Vec<SessionRow> {
            badges
                .into_iter()
                .filter_map(|badge| {
                    let desk = read.get(&badge.key)?;
                    let question = desk.asking.map(|asked| {
                        self.office_question(
                            asked,
                            badge.name.clone(),
                            desk.mono,
                            badge.whose.clone(),
                            now,
                        )
                    });
                    let tone = if question.is_some() {
                        "warning"
                    } else if badge.online {
                        "ok"
                    } else {
                        "muted"
                    };
                    let at = desk
                        .active
                        .and_then(|at| DateTime::from_timestamp(i64::try_from(at).ok()?, 0));
                    let active = at.map(|at| super::profile::ago_short(at, now));
                    let row = self.session_row_of(desk, &badge, at, now);
                    // Its number kept whole past what a narrow row cuts.
                    let kept = (called.kept(&badge.key))
                        .filter(|kept| badge.name.ends_with(kept))
                        .unwrap_or_default();
                    let cut = &badge.name[..badge.name.len() - kept.len()];
                    Some(SessionRow {
                        label: session_label(&badge, desk.named_whose, &row),
                        row,
                        question,
                        said: desk.said.clone(),
                        mono: desk.mono,
                        active,
                        tone: tone.to_owned(),
                        menu: super::stepping_in::menu_label(&badge.name),
                        face: desk.face.clone(),
                        name_kept: kept.to_owned(),
                        name_cut: cut.to_owned(),
                        conversation: badge.key,
                        name: badge.name,
                        whose: badge.whose,
                        doing: badge.doing,
                        online: badge.online,
                        look: zirc_proto::sessions::AgentLook::Plain,
                    })
                })
                .collect()
        };
        let (shown, folded) = (drawn(desks.shown), drawn(desks.folded));
        let named = read
            .iter()
            .filter(|(_, desk)| desk.named_whose)
            .map(|(key, _)| key.clone())
            .collect();
        (shown, desks.more, folded, desks.page, named)
    }

    /// A session's row, `badge` being its badge, `at` when it was last active: line two the
    /// newest line in your conversation with it, with its time, as a coworker's (the user's
    /// choice, 30 Nov 2026: "Latest in its chat"), its room posts not counted; while it asked
    /// you, that, in amber. With nothing said there yet: what it's on, else whose it is and its
    /// tool, `Henrik's · Claude Code`, unless its name says that already. Bold while unread.
    fn session_row_of(
        &self,
        desk: &DeskRead<'_>,
        badge: &zirc_proto::sessions::Badge,
        at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> super::OfficeRow {
        let row = match &desk.chat {
            Some(chat) if desk.asking.is_none() => {
                super::OfficeRow::new(desk.presence, Some(chat.at), chat.text.clone(), now)
            }
            _ => super::OfficeRow::new(
                desk.presence,
                at,
                badge
                    .doing
                    .clone()
                    .filter(|doing| !doing.is_empty())
                    .or_else(|| (!desk.named_whose).then(|| badge.whose.clone()))
                    .unwrap_or_default(),
                now,
            ),
        };
        super::OfficeRow {
            bold: self.is_unread(&badge.key),
            ..row
        }
    }

    /// The first line of what the session `session` on `nick` last wrote, among `words`
    /// ([`Chat::last_words`]), with when: `None` while it's said nothing with words.
    fn said_of(
        &self,
        words: &HashMap<(String, String), (DateTime<Utc>, &str)>,
        nick: &str,
        session: &str,
    ) -> Option<(DateTime<Utc>, String)> {
        let (at, body) = words.get(&(fold(nick), session.to_owned()))?;
        let line = self.first_line(body);
        (!line.is_empty()).then_some((*at, line))
    }

    /// How the session `session` on the machine `nick` stands, as its row in the office's list
    /// marks it, whether or not it's listed ([`Chat::session_read`]): what its header's face
    /// marks too ([`Chat::header_mark`]).
    pub(super) fn session_row_presence(&self, nick: &str, session: &str) -> super::RowPresence {
        let asked = self.waiting_asked(chrono::Offset::fix(&Utc));
        let said = self.said_of(&self.last_words(), nick, session);
        let (_, desk) = self.session_read(&self.sessions_called(), nick, session, &asked, said);
        desk.presence
    }

    /// The session `session` on the machine `nick` at no desk, as [`zirc_proto::sessions`]
    /// reads it, and what its row takes beside: its second line the first of its question to
    /// the person among `asked` and its last words (`said`), never its title, which
    /// names it (the user's choices, 29 Nov 2026).
    fn session_read<'a>(
        &self,
        called: &super::Called,
        nick: &str,
        session: &str,
        asked: &'a [Asked],
        said: Option<(DateTime<Utc>, String)>,
    ) -> (zirc_proto::sessions::Seen, DeskRead<'a>) {
        let (online, away_since) = match self.listening(nick, session) {
            Some(super::Listening::Online) => (true, None),
            Some(super::Listening::Away { since, .. }) => {
                (false, u64::try_from(since.timestamp()).ok())
            }
            Some(super::Listening::Ended { .. }) | None => (false, None),
        };
        let owner = self.whose(nick).map(|(owner, _)| self.owner_name(&owner));
        let mine = owner.as_deref() == Some(super::speaker::YOU);
        let tool = self.session_tools.get(session);
        // What it's on, worked out once: its row's words and its face's pose read it.
        let now_on = self.doing_words(nick, session, (self.clock)());
        // As every line and chip calls it ([`Chat::sessions_called`]): its title, else its task,
        // else whose it is, numbered where two would read the same; its bare id only while
        // whose it is isn't known.
        let untitled = self.agent_title(nick, session) == session && now_on.is_none();
        let named_whose = untitled && owner.is_some();
        let name = if owner.is_some() || !untitled {
            called.of(self, nick, session)
        } else {
            session.to_owned()
        };
        let mono = name == session;
        let asking = asked_by(asked, nick, session);
        // Line two's words, the first that holds (the design review's rules, 30 Nov 2026): what
        // it asked, what it's on now (its intent or what it took on), what it last
        // said. Never its name again: an untitled session is named by its task.
        let pose = if asking.is_some() {
            Pose::Asked
        } else if now_on.is_some() {
            Pose::Working
        } else {
            Pose::Idle
        };
        let doing = asking
            .map(|asked| zirc_proto::request::asked_you(&asked.item.question))
            .or_else(|| now_on.filter(|doing| *doing != name))
            .or_else(|| said.as_ref().map(|(_, words)| words.clone()));
        let avatar = self.session_avatar(nick, session);
        // Never after its watch closed: what it did is from before (the design review, 2 Dec
        // 2026: an agent away 40 minutes said "now").
        let active = self
            .last_active(nick, session, said.as_ref().map(|(at, _)| *at))
            .map(|at| {
                away_since
                    .filter(|_| !online)
                    .map_or(at, |since| at.min(since))
            });
        let chat = self.preview(&super::agent_channel(nick, session));
        // What it's ordered by is the time its row shows ([`Chat::session_row_of`]): the newest
        // line in your conversation with it, unless it asks you; else when it was last active.
        let shows = match &chat {
            Some(chat) if asking.is_none() => u64::try_from(chat.at.timestamp()).ok(),
            _ => active,
        };
        let seen = zirc_proto::sessions::Seen {
            key: super::agent_channel(nick, session),
            name,
            owner: owner.filter(|_| !mine),
            mine,
            tool: tool.map(|t| zirc_proto::tool_name(t)),
            doing,
            online,
            away_since,
            asking: asking.is_some(),
            active: shows,
        };
        let presence = super::RowPresence::of(
            asking.is_some(),
            self.listening(nick, session).as_ref(),
            active.and_then(|at| DateTime::from_timestamp(i64::try_from(at).ok()?, 0)),
            (self.clock)(),
        );
        // Its face says how it stands, as a coworker's (the user's choice, 1 Dec 2026): asking,
        // on something, or at rest (`pose`, above). Never asleep: a session is never
        // empty.
        let desk = DeskRead {
            face: self.face(&avatar).posed(pose),
            asking,
            said: said.map(|(_, words)| words),
            mono,
            active,
            presence,
            named_whose,
            chat,
        };
        (seen, desk)
    }

    /// What the session `session` on the machine `nick` is drawn as while it sits at no
    /// desk: its tool's mark on its colour ([`Chat::face`]).
    fn session_avatar(&self, nick: &str, session: &str) -> super::Avatar {
        super::Avatar::Agent {
            tool: self.session_tools.get(session).cloned(),
            hue: super::nick_degrees(session),
            owner: self
                .whose(nick)
                .map_or_else(|| nick.to_owned(), |(owner, _)| owner),
            session: Some(session.to_owned()),
        }
    }

    /// The face of the session `session` on the machine `nick`, wherever a list draws it:
    /// its coworker's while it sits at a desk, else its session's
    /// ([`Chat::session_avatar`]).
    pub(super) fn session_face(&self, nick: &str, session: &str) -> Face {
        match self.desk_of(nick, session) {
            Some(desk) => self.face(&super::Avatar::Person { nick: desk }),
            None => self.face(&self.session_avatar(nick, session)),
        }
    }

    /// When session `session` on machine `nick` last said or took on something, as its row
    /// has it, its last words anywhere at `wrote`, in seconds since the epoch: what the
    /// sessions are ordered by, and what their time says.
    fn last_active(&self, nick: &str, session: &str, wrote: Option<DateTime<Utc>>) -> Option<u64> {
        self.last_said(&super::agent_channel(nick, session))
            .max(wrote)
            .max(self.claim(nick, session).map(|(_, at)| at))
            .and_then(|at| u64::try_from(at.timestamp()).ok())
    }

    /// The office's name atop its badges: the organisation's, or [`OFFICE`] before it's
    /// known.
    fn office_name(&self) -> String {
        Some(self.org_title())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| OFFICE.to_owned())
    }

    /// How many times the office's server has said it kept new firsts since this connection
    /// began: a page showing what's been reached looks again each time it rises.
    #[must_use]
    pub fn firsts_heard(&self) -> u32 {
        self.firsts_heard
    }

    /// The Office tab, times on a clock `offset` from UTC: see [`Office`].
    #[must_use]
    pub fn office(&self, offset: FixedOffset) -> Office {
        let _naming = self.naming();
        let now = (self.clock)();
        let asked = self.waiting_asked(offset);
        // Made once, for every card that previews no message.
        let wakes = std::cell::OnceCell::new();
        let wakes = |name: &str| wakes.get_or_init(|| self.wakes_shown_all()).of(self, name);
        let coworkers: Vec<DeskCard> = self
            .coworker_nicks()
            .iter()
            .map(|nick| self.desk_card(nick, &asked, &wakes, offset, now))
            .collect();
        let (sessions, sessions_fold, sessions_folded, page, named) = self.office_sessions(&asked);
        let seated = coworkers
            .iter()
            .filter(|c| c.desk != DeskState::Empty)
            .count();
        // On something: a coworker working, or a session online that doesn't ask.
        // Every one, folded or not: a session folded by time may still be at work.
        let online_desks = sessions
            .iter()
            .chain(&sessions_folded)
            .filter(|d| d.online)
            .count();
        let busy = coworkers
            .iter()
            .filter(|c| c.desk == DeskState::Working)
            .count()
            + sessions
                .iter()
                .chain(&sessions_folded)
                .filter(|d| d.online && d.question.is_none())
                .count();
        let (mine, people): (Vec<OfficePerson>, Vec<OfficePerson>) = self
            .office_people()
            .into_iter()
            .partition(|person| person.you.is_some());
        let me = Some(self.office_me(mine));
        // Others here, as the list is others alone.
        let here = people.iter().filter(|person| person.here).count();
        let people_count = (here > 0).then(|| format!("{here} here"));
        // Who's at a desk only once the server has said: before, its count is unknown.
        let seated_of = (!coworkers.is_empty() && !self.staff_unheard())
            .then(|| format!("{seated} of {}", coworkers.len()));
        let count = seated_of.as_ref().map(|of| format!("{of} taken"));
        let sessions_count = working(online_desks);
        let sidebar = self.sidebar_sessions(sessions.iter().chain(&sessions_folded));
        let mut folds = OfficeFolds::of(
            [count.clone(), people_count.clone(), sessions_count.clone()],
            coworkers.iter().filter(|c| c.question.is_some()).count(),
            sessions
                .iter()
                .chain(&sessions_folded)
                .filter(|d| d.question.is_some())
                .count(),
        );
        // Where `3 of 4 taken` doesn't fit beside the heading, `3 of 4` (the design review,
        // 1 Dec 2026: the Mac's narrow sidebar cut it mid-word).
        folds.coworkers.short = seated_of;
        // New to the person: nobody sits at a desk yet, as the server says, and they haven't
        // said Got it.
        let intro =
            (!self.intro_done && seated == 0 && self.office_answered() && !self.staff_unheard())
                .then(OfficeIntro::new);
        let reaching = self.office_reaching(!coworkers.is_empty());
        let no_coworkers = self.no_coworkers(coworkers.is_empty());
        let agents_page = AgentsPage::of(
            &page,
            sessions.iter().chain(&sessions_folded),
            &folds.sessions,
            &named,
        );
        Office {
            name: self.office_name(),
            working: working(busy),
            people_heading: PEOPLE.to_owned(),
            invite: people.is_empty(),
            people_none: people.is_empty().then(|| NONE_YET.to_owned()),
            people,
            me,
            people_count,
            sessions_none: (sidebar.groups.is_empty() && sidebar.quiet.is_none())
                .then(|| NONE_YET.to_owned()),
            sessions_groups: sidebar.groups,
            sessions_quiet: sidebar.quiet,
            sessions_hidden: sidebar.hidden,
            folds,
            sessions_count,
            desk: zirc_proto::coworkers::DESK.to_owned(),
            session_badge: zirc_proto::coworkers::SESSION_BADGE.to_owned(),
            coworkers_heading: COWORKERS.to_owned(),
            count,
            coworkers_none: no_coworkers.as_ref().map(|_| NONE_YET.to_owned()),
            no_coworkers,
            reaching,
            desks_about: intro.as_ref().map(|_| DESKS_ABOUT.to_owned()),
            sessions_about: intro.as_ref().map(|_| SESSIONS_ABOUT.to_owned()),
            intro,
            coworkers,
            sessions_heading: AGENTS_AT_NO_DESK.to_owned(),
            parts: OFFICE_PARTS.to_vec(),
            adds: PartAdd::all(),
            agents_heading: AGENTS.to_owned(),
            agents_page,
            unnamed: UnnamedRow::of(&sessions, &sessions_folded),
            sessions,
            sessions_fold,
            sessions_folded,
        }
    }

    /// What stands in for the cards once the office's server has answered with `none`, or
    /// the host said it has none: `None` before, and while there are coworkers.
    fn no_coworkers(&self, none: bool) -> Option<NoCoworkers> {
        (none && (self.office_answered() || self.office.host_said)).then(|| NoCoworkers {
            line: NO_COWORKERS.to_owned(),
            hire: HIRE.to_owned(),
        })
    }

    /// How reaching the office stands until its server has answered who's there: that its
    /// server can't be reached, once a connection was lost or refused; while connecting, that
    /// it's connecting, only where nothing else stands in for its coworkers (`shown`: the
    /// host's staff, greyed) and the host didn't say it has none. `None` once the server has
    /// answered ([`Chat::office_answered`]).
    fn office_reaching(&self, shown: bool) -> Option<Reaching> {
        if self.office_answered() {
            return None;
        }
        if !self.office_unreached && (shown || self.office.host_said) {
            return None;
        }
        Some(if self.office_unreached {
            Reaching {
                state: ReachingState::Unreachable,
                line: OFFICE_UNREACHABLE.to_owned(),
                under: Some(OFFICE_UNREACHABLE_UNDER.to_owned()),
            }
        } else {
            Reaching {
                state: ReachingState::Connecting,
                line: CONNECTING_OFFICE.to_owned(),
                under: None,
            }
        })
    }

    /// What the session at the desk `seat` has under way, as [`DeskPage::in_flight`]
    /// lists it: each branch it changes files on, in any room it's heard in, then what it
    /// landed today on a clock `offset` from UTC.
    fn in_flight(&self, seat: &Seat, offset: FixedOffset, now: DateTime<Utc>) -> Vec<FlightRow> {
        let Some(holder) = seat.holder.as_ref() else {
            return Vec::new();
        };
        let ours = |nick: &str, session: Option<&str>| {
            nick.eq_ignore_ascii_case(&holder.machine)
                && session.is_some_and(|s| s.eq_ignore_ascii_case(&holder.session.session))
        };
        let rooms: Vec<&str> = self
            .conversations()
            .iter()
            .filter(|c| c.joined && c.name.starts_with('#'))
            .map(|c| c.name.as_str())
            .collect();
        let mut branches: Vec<(String, usize)> = Vec::new();
        for member in rooms.iter().flat_map(|room| self.presence.members(room)) {
            if !ours(&member.nick, member.session.as_deref()) {
                continue;
            }
            let Some(branch) = member.branch.or(member.name) else {
                continue;
            };
            match branches.iter_mut().find(|(known, _)| *known == branch) {
                Some((_, files)) => *files = (*files).max(member.paths.len()),
                None => branches.push((branch, member.paths.len())),
            }
        }
        let today = now.with_timezone(&offset).date_naive();
        let mut landed: Vec<(u64, String)> = Vec::new();
        for landing in rooms.iter().flat_map(|room| self.presence.landings(room)) {
            let on_day = DateTime::from_timestamp(i64::try_from(landing.at).unwrap_or_default(), 0)
                .is_some_and(|at| at.with_timezone(&offset).date_naive() == today);
            if !on_day || !ours(&landing.nick, Some(&landing.session)) {
                continue;
            }
            let Some(what) = landing.subjects.last() else {
                continue;
            };
            let what = zirc_proto::clip_line(what, zirc_proto::desk::SHOWN);
            if !landed.iter().any(|(_, known)| *known == what) {
                landed.push((landing.at, what));
            }
        }
        landed.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        branches
            .into_iter()
            .map(|(name, files)| FlightRow {
                name,
                mono: true,
                state: files_changing(files),
                tone: "signal".to_owned(),
            })
            .chain(landed.into_iter().map(|(_, name)| FlightRow {
                name,
                mono: false,
                state: LANDED.to_owned(),
                tone: "ok".to_owned(),
            }))
            .collect()
    }

    /// The office's people, as [`Office::people`] lists them: those in `#agents`, which
    /// everyone joins; before the person has, those in any room they're in, once each; and
    /// anyone else they have a conversation with, as someone outside their rooms who wrote to
    /// them (the user's choice, 30 Nov 2026) or is connected (4 Dec 2026). Their machines are
    /// theirs, not people; nor are coworkers, agents' sessions, apps, zirc's own integrations
    /// or those blocked.
    fn office_people(&self) -> Vec<OfficePerson> {
        // Who's a person, for a room's members and conversation partners alike: never zirc's
        // own integrations (CI, alerts), which say things but aren't people (the design
        // review of 30 Nov 2026).
        let a_person = |p: &super::Person| {
            p.app.is_none()
                && !self.is_role(&p.nick)
                && !zirc_proto::names::RESERVED_INTEGRATION_NICKS
                    .iter()
                    .any(|own| own.eq_ignore_ascii_case(&p.nick))
        };
        // While the connection's down, the rooms the person was in, as last seen, as the
        // sidebar keeps them ([`Chat::is_in`]): never an office emptied to its invite row (the
        // journeys, 1 Dec 2026).
        let in_agents = self.is_in(zirc_proto::AGENTS_CHANNEL);
        let rooms: Vec<&str> = if in_agents {
            vec![zirc_proto::AGENTS_CHANNEL]
        } else {
            self.conversations()
                .iter()
                .filter(|c| c.name.starts_with('#') && self.is_in(&c.name))
                .map(|c| c.name.as_str())
                .collect()
        };
        let mut seen = std::collections::HashSet::new();
        let mut people: Vec<OfficePerson> = rooms
            .into_iter()
            .flat_map(|room| {
                // The people list's rows without their sessions' rows, which the Office
                // only counts: made for every refresh, so kept cheap.
                let people = self.people(room).into_iter().filter(a_person).collect();
                super::people::rows(
                    people,
                    &self.me,
                    |nick| self.away(nick).map(str::to_owned),
                    |nick| self.shown_name(nick),
                )
            })
            .chain(self.conversation_partners().filter(a_person).map(|person| {
                // Here as a room we're in says, or as the server answered on opening the
                // conversation (WHOIS): it tells nothing else of anyone else.
                let here = self.conversations().iter().any(|c| {
                    (c.kind == super::Kind::Channel
                        && self.is_in(&c.name)
                        && c.has_member(&person.nick))
                        || (c.kind == super::Kind::Query
                            && c.is(&person.nick)
                            && self.heard_online(&c.name))
                });
                super::PersonRow {
                    person,
                    here,
                    machines: Vec::new(),
                }
            }))
            .filter(|row| seen.insert(fold(&row.person.nick)))
            .map(|row| {
                let at_work: usize = row
                    .machines
                    .iter()
                    .filter_map(|m| self.live_of(&m.person.nick))
                    .map(|live| live.sessions.len())
                    .sum();
                let person = row.person;
                // The person themself is gone from the server while their connection's down,
                // whatever was last heard (the journeys, 1 Dec 2026: a green dot offline).
                let connected = row.here && (!person.me || self.is_connected());
                let standing = match (&person.away, connected) {
                    (Some(why), _) => profile::away_title(why),
                    (None, true) => HERE.to_owned(),
                    (None, false) => OFFLINE.to_owned(),
                };
                let sessions = (at_work > 0).then(|| super::list::sessions(at_work));
                let at_work = sessions.as_deref().unwrap_or_default();
                let line = super::office_row::line_two(Some(&standing), at_work);
                let label = [Some(&person.name), Some(&standing), sessions.as_ref()]
                    .into_iter()
                    .flatten()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join(", ");
                let here = connected && person.away.is_none();
                let presence = RowPresence::of_person(connected, person.away.is_some());
                let (bold, row) = self.person_said(&person, presence, &line);
                OfficePerson {
                    row,
                    presence,
                    tone: presence.tone().to_owned(),
                    ring: presence.ring(),
                    dimmed: presence.dimmed(),
                    line,
                    standing,
                    state: sessions,
                    label,
                    you: person.me.then(|| super::YOU.to_owned()),
                    face: self.face(&super::Avatar::Person {
                        nick: person.nick.clone(),
                    }),
                    here,
                    bold,
                    name: person.name,
                    nick: person.nick,
                }
            })
            .collect();
        people.sort_by_key(|person| {
            (
                person.you.is_none(),
                !person.here,
                person.name.to_lowercase(),
            )
        });
        people
    }

    /// Whether `person`'s name is bold ([`OfficePerson::bold`]), and their row once
    /// something's said with them ([`OfficePerson::row`]): the newest message in the
    /// conversation with them, sent or received, `line` its detail. Neither for the person
    /// themself.
    fn person_said(
        &self,
        person: &super::Person,
        presence: RowPresence,
        line: &str,
    ) -> (bool, Option<super::OfficeRow>) {
        if person.me {
            return (false, None);
        }
        let bold = self.is_unread(&person.nick);
        let row = self.preview(&person.nick).map(|said| super::OfficeRow {
            bold,
            ..super::OfficeRow::new(presence, Some(said.at), said.text, (self.clock)())
                .with_detail(line.to_owned())
        });
        (bold, row)
    }

    /// The person themself, as the server lists them once connected, from `mine`, their own
    /// row among the people; until then, and while reconnecting, "Connecting…" (the user's
    /// choice, 1 Dec 2026 evening).
    fn office_me(&self, mine: Vec<OfficePerson>) -> OfficePerson {
        mine.into_iter()
            .next()
            .filter(|_| self.is_connected())
            .unwrap_or_else(|| self.me_connecting())
    }

    /// The person themself before the server says how they stand: [`crate::connection::CONNECTING`],
    /// their mark grey, as no one's presence is known yet.
    fn me_connecting(&self) -> OfficePerson {
        let presence = RowPresence::Offline;
        let me = self.me().to_owned();
        let name = self.shown_name(&me);
        let standing = crate::connection::CONNECTING.to_owned();
        OfficePerson {
            presence,
            tone: presence.tone().to_owned(),
            ring: presence.ring(),
            dimmed: false,
            line: standing.clone(),
            label: format!("{name}, {standing}"),
            standing,
            state: None,
            you: Some(super::YOU.to_owned()),
            face: self.face(&super::Avatar::Person { nick: me.clone() }),
            here: false,
            bold: false,
            row: None,
            name,
            nick: me,
        }
    }

    /// Those who wrote to the person in a conversation of their own, or whom the server said
    /// is connected when the person opened one (the user's choice, 4 Dec 2026), as people:
    /// never a machine, an agent's session, the person themself or someone blocked. A
    /// conversation opened with someone offline is no one yet, as a coworker just added is
    /// until the office's staff says so (zirc.dev's coworkers.spec: Ada, added, was picked as
    /// a person). Nor is a handle a desk once had ([`Staff::was_desk`]) anyone for what it
    /// wrote as that desk, which its server deletes (the user's choice, 5 Dec 2026): only
    /// someone connected under it now is.
    fn conversation_partners(&self) -> impl Iterator<Item = super::Person> + '_ {
        let was_desk = |nick: &str| {
            self.office
                .staff
                .as_ref()
                .is_some_and(|staff| staff.was_desk(nick))
        };
        self.conversations()
            .iter()
            .filter(move |c| {
                c.kind == super::Kind::Query
                    && (self.heard_online(&c.name)
                        || (!was_desk(&c.name)
                            && c.entries
                                .iter()
                                .any(|e| e.is_said() && e.from.eq_ignore_ascii_case(&c.name))))
                    && c.standing != super::Attendance::Left
                    && !c.name.eq_ignore_ascii_case(&self.me)
                    && super::agent(&c.name).is_none()
                    && self.machine_owner(&c.name).is_none()
                    && !self.is_blocked(&c.name)
            })
            .map(|c| super::Person {
                nick: c.name.clone(),
                name: self.shown_name(&c.name),
                machine: None,
                op: false,
                me: false,
                away: self.away(&c.name).map(str::to_owned),
                app: self.app_of(&c.name),
            })
    }

    /// `came` as a row: when, on a clock `offset` from UTC, and what.
    fn came_row(&self, came: &Came, offset: FixedOffset, now: DateTime<Utc>) -> CameRow {
        let at =
            DateTime::from_timestamp(i64::try_from(came.at).unwrap_or_default(), 0).unwrap_or(now);
        let who = came.woke.from.as_deref().map(|from| self.shown_name(from));
        let what = came.woke.words(who.as_deref());
        let text = zirc_proto::clip_line(&came.text, zirc_proto::desk::SHOWN);
        CameRow {
            at: when(at, now, offset),
            text: if text.is_empty() {
                what
            } else {
                format!("{what}: {text}")
            },
        }
    }

    /// Coworker `nick`'s own page, times on a clock `offset` from UTC: `None` for no
    /// coworker of the office.
    #[must_use]
    pub fn desk_page(&self, nick: &str, offset: FixedOffset) -> Option<DeskPage> {
        if !self.coworker_nicks().contains(&fold(nick)) {
            return None;
        }
        let now = (self.clock)();
        let waiting = self.waiting_asked(offset);
        let card = self.desk_card(nick, &waiting, &|name| self.wakes_shown(name), offset, now);
        let seat = self.role_seat(nick);
        let handover = self.office.handovers.get(&fold(nick));
        // Its wakes as they're heard, live: the server's count of today is as it was when the
        // page asked, and its lines since are added to it (the user, 30 Nov 2026: "I've woken
        // it twice, it still says 1").
        let heard = self.wakes_heard_since(nick, now, offset).len();
        let heard = u32::try_from(heard).unwrap_or(u32::MAX);
        let stands = (card.desk, card.row.presence);
        let desk_line = self.desk_words(nick, seat.as_ref(), stands, offset, now);
        let about = self.coworker_about(nick, desk_line.clone());
        let brief = self.role_brief(nick);
        let recent = handover
            .map(|h| {
                h.recent
                    .iter()
                    .rev()
                    .map(|came| self.came_row(came, offset, now))
                    .collect()
            })
            .unwrap_or_default();
        // A question of its waiting on the person, in the day's count (the journeys, 1 Dec
        // 2026).
        let asked = u32::from(
            seat.as_ref()
                .is_some_and(|seat| Self::seat_asked(seat, &waiting).is_some()),
        );
        // Every wake of today, as its Recent wakes lists them, once the server has said them:
        // the seat's count leaves out what zircd wakes it for itself (named, lines meeting).
        let counted_today = seat.as_ref().map_or(0, |seat| seat.woke_today) + heard;
        let woke_today = self
            .wakes_today(nick, offset, now)
            .map_or(counted_today, |listed| listed.max(counted_today));
        let today = vec![woke_line(woke_today), asked_line(asked)];
        let in_flight = seat
            .as_ref()
            .map(|seat| self.in_flight(seat, offset, now))
            .unwrap_or_default();
        let wakes_on = seat.map(|seat| seat.wakes_on).unwrap_or_default();
        let (work, work_empty) = self.coworker_work(nick);
        // No role after its name anywhere, here as on rows and badges (the user's choice,
        // 3 Dec 2026, add-desk decision 3): its Job row says what it does.
        Some(DeskPage {
            about_label: format!("About {}", card.name),
            title_line: card.handle.clone(),
            job_heading: JOB.to_owned(),
            job_line: self.coworker_job_line(nick),
            wakes_on_line: (!wakes_on.is_empty()).then(|| wakes_on.join(" · ")),
            desk_heading: DESK.to_owned(),
            desk_line,
            edit: EDIT.to_owned(),
            remove: REMOVE.to_owned(),
            nick: card.nick,
            office: self.office_name(),
            badge: zirc_proto::coworkers::DESK.to_owned(),
            handle: card.handle,
            message: format!("Message {}", card.name),
            name: card.name,
            face: card.face,
            desk: card.desk,
            tone: card.tone,
            ring: card.ring,
            about,
            brief,
            in_flight_heading: IN_FLIGHT.to_owned(),
            in_flight,
            today_heading: TODAY.to_owned(),
            glossary: wake_glossary(),
            today,
            wakes_on_heading: WAKES_ON.to_owned(),
            wakes_on,
            recent_heading: RECENT.to_owned(),
            recent,
            work_heading: super::WORK.to_owned(),
            work,
            work_empty,
        })
    }

    /// Coworker `nick`'s wakes its lines have said today, on a clock `offset` from UTC, since
    /// its server last said how its seat stands (whose count of today's wakes they add to), or
    /// all of today's while it hasn't: each as what came for it, oldest first.
    fn wakes_heard_since(&self, nick: &str, now: DateTime<Utc>, offset: FixedOffset) -> Vec<Came> {
        let since = self.role_seats.get(&fold(nick)).map(|(at, _)| *at);
        let today = now.with_timezone(&offset).date_naive();
        self.role_wakes(nick)
            .into_iter()
            .filter(|entry| {
                entry.time.with_timezone(&offset).date_naive() == today
                    && since.is_none_or(|since| entry.time >= since)
            })
            .filter_map(|entry| {
                let woke = super::woke::woke_of(entry)?;
                Some(Came {
                    woke,
                    text: String::new(),
                    at: u64::try_from(entry.time.timestamp()).unwrap_or_default(),
                })
            })
            .collect()
    }

    /// What coworker `nick`'s page says about it, a row each: its job, its desk as
    /// `desk_line` says, and who added it, once known.
    fn coworker_about(&self, nick: &str, desk_line: String) -> Vec<AboutRow> {
        let mut about = vec![
            AboutRow {
                label: JOB.to_owned(),
                text: self.coworker_job_words(nick),
            },
            AboutRow {
                label: DESK.to_owned(),
                text: desk_line,
            },
        ];
        if let Some(by) = self.coworker_of(nick).and_then(|c| c.added_by.as_deref()) {
            about.push(AboutRow {
                label: ADDED_BY.to_owned(),
                text: self.shown_name(by),
            });
        }
        about
    }

    /// Whether the office works in more than one repository: its desks' or `#agents`' lines
    /// name two or more. Only then does a desk say which it's in (the user's rule, 20 Nov
    /// 2026, kept for the Office on 28 Nov: repo labels only with more than one repo).
    #[must_use]
    pub fn several_repositories(&self) -> bool {
        let desks: std::collections::BTreeSet<String> = self
            .role_seats
            .values()
            .map(|(_, seat)| fold(&seat.repository))
            .chain(
                self.office
                    .staff
                    .iter()
                    .flat_map(|staff| &staff.coworkers)
                    .filter_map(|c| c.repository.as_deref().map(fold)),
            )
            .filter(|repository| !repository.is_empty())
            .collect();
        let named = zirc_proto::standing::REPOSITORIES_NAMED_FROM;
        desks.len() >= named || self.presence.repositories(zirc_proto::AGENTS_CHANNEL) >= named
    }

    /// Coworker `nick`'s desk, on its page: who sits there and how they stand, as its row's
    /// detail says it ([`Chat::seat_said`], `stands` being the desk's state and its row's
    /// presence), then since when, `Claude Code on Henrik's mbp · idle · since 08:02`; or
    /// `Empty · 1 waiting`; with the repository it's in, `…, in web`, only while the office
    /// has several ([`Chat::several_repositories`]). A phone, with no hover, says the detail
    /// here (the design review, 6 Dec 2026).
    fn desk_words(
        &self,
        nick: &str,
        seat: Option<&Seat>,
        (desk, presence): (DeskState, RowPresence),
        offset: FixedOffset,
        now: DateTime<Utc>,
    ) -> String {
        let repository = seat
            .map(|seat| seat.repository.clone())
            .filter(|repository| !repository.is_empty())
            .or_else(|| self.coworker_of(nick)?.repository.clone());
        let Some(holder) = seat.and_then(|seat| seat.holder.as_ref()) else {
            let empty = zirc_proto::desk::empty(seat.map_or(0, |seat| seat.waiting));
            return match repository {
                Some(repository) if self.several_repositories() => {
                    format!("{empty} · in {repository}")
                }
                Some(_) => empty,
                None => format!("{empty} · no session has sat here yet"),
            };
        };
        let repository = repository.filter(|_| self.several_repositories());
        let place = repository.map(|r| format!(", in {r}")).unwrap_or_default();
        let since = DateTime::from_timestamp(i64::try_from(holder.since).unwrap_or_default(), 0)
            .filter(|_| holder.since > 0)
            .map(|at| format!(" · since {}", when(at, now, offset)))
            .unwrap_or_default();
        format!("{}{place}{since}", self.seat_said(holder, desk, presence))
    }

    /// Who sits at a desk and how they stand, one phrase wherever it's said: a row's line
    /// two before any message, its [`super::OfficeRow::detail`] after, and the Desk row of
    /// the desk's page: `Claude Code on Henrik's mbp · idle` ([`seat_stands`]).
    fn seat_said(
        &self,
        holder: &zirc_proto::desk::Holder,
        desk: DeskState,
        presence: RowPresence,
    ) -> String {
        [
            self.holder_said(holder).as_str(),
            seat_stands(desk, presence),
        ]
        .join(super::office_row::SEPARATOR)
    }

    /// Who sits at a desk, its tool on its machine: `Claude Code on Henrik's mbp`.
    fn holder_said(&self, holder: &zirc_proto::desk::Holder) -> String {
        let tool = holder
            .session
            .tool
            .as_deref()
            .map_or_else(|| holder.session.who().to_owned(), zirc_proto::tool_name);
        format!("{tool} on {}", self.machine_said(&holder.machine))
    }

    /// Whether the person said they know how the office works ([`Office::intro`]'s Got it).
    #[must_use]
    pub fn intro_done(&self) -> bool {
        self.intro_done
    }

    /// The person pressed [`Office::intro`]'s Got it, or an app gives what it kept: puts the
    /// intro and the about lines away, or shows them again.
    pub fn set_intro_done(&mut self, done: bool) {
        self.intro_done = done;
    }

    /// The sheet coworker `nick`'s empty desk opens, times on a clock `offset` from UTC:
    /// `None` while a session sits there, or for no coworker of the office.
    #[must_use]
    pub fn empty_desk(&self, nick: &str, offset: FixedOffset) -> Option<EmptyDesk> {
        if !self.coworker_nicks().contains(&fold(nick)) {
            return None;
        }
        let seat = self.role_seat(nick);
        if seat.as_ref().is_some_and(|seat| seat.holder.is_some()) {
            return None;
        }
        let now = (self.clock)();
        let name = self.coworker_name(nick);
        let handover = self.office.handovers.get(&fold(nick));
        let waiting: Vec<CameRow> = handover
            .map(|h| {
                h.waiting
                    .iter()
                    .map(|came| self.came_row(came, offset, now))
                    .collect()
            })
            .unwrap_or_default();
        let count = seat
            .as_ref()
            .map_or(0, |seat| usize::try_from(seat.waiting).unwrap_or_default())
            .max(waiting.len());
        let last = seat
            .as_ref()
            .and_then(|seat| seat.last.as_ref())
            .and_then(|last| DateTime::from_timestamp(i64::try_from(last.since).ok()?, 0))
            .map_or_else(
                || "no session has sat here yet".to_owned(),
                |at| format!("last session ended {}", when(at, now, offset)),
            );
        let under = match self.coworker_job(nick) {
            Some(job) => format!("{job} · {last}"),
            None => zirc_proto::capitalised(&last),
        };
        let repository = seat
            .as_ref()
            .map(|seat| seat.repository.clone())
            .filter(|repository| !repository.is_empty())
            .or_else(|| self.coworker_of(nick)?.repository.clone());
        Some(EmptyDesk {
            nick: fold(nick),
            face: self.role_face(nick),
            title: format!("Seat a session at {name}"),
            under,
            waiting_heading: (count > 0).then(|| format!("{count} waiting for {name}")),
            waiting,
            steps_heading: SEAT_STEPS.to_owned(),
            steps: self.seat_steps(&name, repository),
            wait: SEAT_WAITING.to_owned(),
            message: format!("Message {name}"),
            close: CLOSE_SHEET.to_owned(),
            foot: format!(
                "This closes by itself once {name} is seated. Messages you send now wait for it there."
            ),
        })
    }

    /// An empty desk's three steps ([`EmptyDesk::steps`]) for the coworker shown as `name`,
    /// working in `repository`: zirc running, ticked while one of our machines is online; a
    /// session opened in the repository; the sentence to say.
    fn seat_steps(&self, name: &str, repository: Option<String>) -> Vec<SeatStep> {
        let open = "Open Claude Code or Codex in ";
        let open = match repository {
            Some(repository) => vec![
                OfficeSpan {
                    text: open.to_owned(),
                    mono: false,
                },
                OfficeSpan {
                    text: repository,
                    mono: true,
                },
            ],
            None => vec![OfficeSpan {
                text: format!("{open}the repository {name} is to work in"),
                mono: false,
            }],
        };
        let text = |text: String| vec![OfficeSpan { text, mono: false }];
        let machines = self.our_machines();
        let running = if machines.is_empty() {
            SeatStep {
                done: false,
                text: text("Install Zirc and run zircd on your computer".to_owned()),
                under: None,
                link: Some(INSTALL_STEPS.to_owned()),
                url: Some(INSTALL_STEPS_URL.to_owned()),
                say: None,
            }
        } else {
            SeatStep {
                done: true,
                text: text(machines.iter().enumerate().fold(
                    "Zirc is running on ".to_owned(),
                    |mut said, (at, machine)| {
                        said.push_str(zirc_proto::joiner(at, machines.len()));
                        said.push_str(machine);
                        said
                    },
                )),
                under: Some("Another computer?".to_owned()),
                link: Some(INSTALL_STEPS.to_owned()),
                url: Some(INSTALL_STEPS_URL.to_owned()),
                say: None,
            }
        };
        let step = |text| SeatStep {
            done: false,
            text,
            under: None,
            link: None,
            url: None,
            say: None,
        };
        vec![
            running,
            step(open),
            SeatStep {
                say: Some(CopyLine {
                    text: zirc_proto::coworkers::tell_a_session(name),
                    copy: COPY.to_owned(),
                }),
                ..step(text("Tell it:".to_owned()))
            },
        ]
    }
}

/// `at` on a clock `offset` from UTC, as a card says it beside `now`: `09:12` today, `Thu
/// 18:30` before.
pub(super) fn when(at: DateTime<Utc>, now: DateTime<Utc>, offset: FixedOffset) -> String {
    profile::card_time(
        at.with_timezone(&offset).naive_local(),
        now.with_timezone(&offset).naive_local(),
    )
}

/// What of `asked` session `session` on `machine` asked, the longest waiting first.
fn asked_by<'a>(asked: &'a [Asked], machine: &str, session: &str) -> Option<&'a Asked> {
    asked
        .iter()
        .find(|asked| zirc_proto::session::same(&asked.machine, &asked.session, machine, session))
}
