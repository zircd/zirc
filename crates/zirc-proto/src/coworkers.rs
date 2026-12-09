//! Coworkers and jobs: what a role ([`crate::roles`]) splits into (the user's choices, 26 and
//! 27 Nov 2026). A [`Coworker`] is a named agent with a desk: the name it's shown by, `John`,
//! and the nick made from it, `john` ([`crate::names::nick_for`]), its picture and colour, and
//! the repository it works in. A [`Job`] is what a
//! coworker does and what wakes it: a brief, triggers and the kinds of report it takes.
//! A coworker holds jobs by name, and may hold none: it's then woken by a direct message
//! alone, and still gets what every session does, such as being told of an overlap.
//!
//! A job has no repository: it's defined once in an organisation and taken on in any, by
//! any number of coworkers, each in the repository it works in. The product offers a coworker
//! [`JOBS_OFFERED`] job; the data allows more, so offering more is no migration.
//!
//! Since 3 Dec 2026 a desk owns what it does and what wakes it (the user's choices): its own
//! words, triggers and kinds of report ([`Coworker::brief`] and beside it), a job being only
//! the template a desk may start from. A desk with no words of its own yet does what its first
//! job says ([`Staff::duty`]). Signals may overlap: what comes may go to every desk on it
//! ([`Staff::on_report`], [`Staff::on_trigger`]), and the server wakes the least busy of them.
//!
//! An organisation's coworkers and jobs together are its [`Staff`]. To a reader that knows
//! roles, a staff is the roles it amounts to ([`Staff::roles`]): a role for each coworker that
//! has a repository, named as the coworker and doing what its job says.
//!
//! A server keeps its organisation's staff itself: zirc.dev gives it whole ([`Given`], `PUT`
//! [`ACCOUNTS_PATH`]), and the server sets a coworker's repository when a session first sits
//! at its desk ([`Sitting`], [`DESK_PATH`]), saying the staff back with it filled in
//! ([`crate::roles::Standing::staff`]). A coworker's desk is the seat a role had, held as a
//! role's is ([`crate::desk::lease`] of its name), so a server and a machine of either age
//! agree who sits there.
//!
//! The jobs zirc.dev offers ready-made are [`JobKind`]s: what each says of itself, here so every app says it alike. What a ready-made job asks before it's added
//! is still zirc.dev's (`web/src/lib/job-templates.ts`).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use std::collections::BTreeSet;

use crate::inbound::Tool;
use crate::job_report::Subject;
use crate::roles::{self, Address, Definition};
use crate::trigger::Trigger;

/// The most coworkers an organisation has: as many as it had roles.
pub const MAX_COWORKERS: usize = roles::MAX_ROLES;

/// The most jobs an organisation has.
pub const MAX_JOBS: usize = roles::MAX_ROLES;

/// How many jobs the product gives one coworker (the user's choice, 27 Nov 2026: "One only for
/// now"). [`Staff::check`] allows more.
pub const JOBS_OFFERED: usize = 1;

/// Where zirc.dev gives a server its organisation's staff, whole ([`Given`], `PUT`), on the
/// sidecar's accounts API, which only zirc.dev reaches. How it stands is read where roles'
/// is ([`roles::ACCOUNTS_PATH`], `GET`), which says the staff too.
pub const ACCOUNTS_PATH: &str = "/v1/staff";

/// Where a session's machine says it sits at a coworker's desk for the first time
/// ([`Sitting`], `POST`), under the server's content API: answered with the role the coworker
/// amounts to now ([`Staff::role_of`]), or refused in words when it works elsewhere
/// ([`works_elsewhere`]).
pub const DESK_PATH: &str = "/coworkers/{name}/desk";

/// The command that sits a session at a coworker's desk, before the coworker's name: `zirc
/// desk take`.
pub const DESK_COMMAND: &str = "zirc desk take";

/// What the office's server says in [`crate::AGENTS_CHANNEL`], from one of its desks' nicks,
/// whenever its desks are added, changed or removed: every app reads the office's standing
/// again ([`crate::roles::PATH`]), as it does when it connects, so a new desk shows on every
/// app at once, with no app asking from time to time (the user's rule, 5 Dec 2026: lookups
/// are event-based).
pub const CHANGED_KIND: &str = "x-zirc/desks-changed";

/// How long an app waits after hearing [`CHANGED_KIND`] before it reads the office again, in
/// milliseconds: a burst of changes, as several desks edited at once, reads it once.
pub const RELOAD_AFTER_MS: u64 = 2_000;

/// The line [`CHANGED_KIND`] is, below what any app lists: `desks changed` for a plain IRC
/// client.
#[must_use]
pub fn changed() -> crate::Message {
    crate::Message {
        level: Some(crate::Level::Debug),
        ..crate::Message::new(
            crate::NO_SESSION,
            crate::Event::Custom {
                kind: CHANGED_KIND.to_owned(),
                data: serde_json::Value::Null,
                text: "desks changed".to_owned(),
            },
        )
    }
}

/// Whether `message` says the office's desks changed ([`CHANGED_KIND`]).
#[must_use]
pub fn says_changed(message: &crate::Message) -> bool {
    matches!(&message.event, crate::Event::Custom { kind, .. } if kind == CHANGED_KIND)
}

/// What a person tells a session to sit it at a coworker's desk, `{name}` the name it's shown
/// by ([`Coworker::shown`]): what the agent guide teaches ([`tell_a_session`]). Provisional: the sentence isn't the
/// user's own yet.
pub const TELL_A_SESSION: &str = "You're {name}. Take your desk.";

/// What a person tells a session to sit it at the desk of the coworker shown as `name`:
/// `You're John. Take your desk.`
#[must_use]
pub fn tell_a_session(name: &str) -> String {
    TELL_A_SESSION.replace("{name}", name)
}

/// What a person tells their first session, from zirc.dev's landing page: [`TELL_A_SESSION`],
/// and a hello in #agents (`zirc desk say` says it there), which the page shows as it arrives,
/// then lets them into the office (the user's choice, 28 Nov 2026).
pub const TELL_A_SESSION_HELLO: &str = "You're {name}. Take your desk and say hi.";

/// The command that sits a session at coworker `name`'s desk.
#[must_use]
pub fn desk_command(name: &str) -> String {
    format!("{DESK_COMMAND} {name}")
}

/// Why a session in another checkout can't sit at coworker `name`'s desk, which works in
/// `repository`.
#[must_use]
pub fn works_elsewhere(name: &str, repository: &str) -> String {
    format!("{name} works in {repository}: run this in a checkout of it")
}

/// What a session says to sit at a coworker's desk for the first time ([`DESK_PATH`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Sitting {
    /// The repository of the checkout the session is in, by name as zirc spells it: the
    /// coworker's from now on, if it had none.
    pub repository: String,
}

/// An organisation's staff as zirc.dev gives it to its server: whole each time, with each
/// job's address and a version that changes whenever any of it does.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "StaffGiven")]
pub struct Given {
    /// The coworkers and jobs. A coworker zirc.dev gives no repository keeps the one the
    /// server set when a session first sat at its desk.
    pub staff: Staff,
    /// Each job's webhook address ([`roles::INBOUND_PATH`]), its [`Address::role`] the job's
    /// name: a tool posts to the job, whoever holds it, so it isn't set up again when the job
    /// moves. Never said back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub addresses: Vec<Address>,
    /// Where the office's pages are on zirc.dev (`https://zirc.dev/office/acme`), where what
    /// the server tells people links to. None from a zirc.dev older than it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub office: Option<String>,
    /// What it's at: anything that changes when it does, a new secret too.
    pub version: String,
}

impl Given {
    /// The rules it keeps: the staff's and each address's.
    ///
    /// # Errors
    ///
    /// What's wrong, in words for whoever changed it.
    pub fn check(&self) -> Result<(), String> {
        self.staff.check()?;
        self.addresses.iter().try_for_each(|address| {
            address
                .check()
                .map_err(|why| format!("{}: {why}", address.role))
        })
    }
}

/// What a coworker with no job does, as the brief of the role it amounts to
/// ([`Staff::roles`]), which a role can't be without.
pub const NO_JOB_BRIEF: &str = "Nothing yet: does what it's asked in a direct message.";

/// A job zirc.dev offers ready-made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(rename = "JobKind")]
pub enum JobKind {
    /// Owns a broken default branch and the failures nobody else owns.
    Fixer,
    /// Owns errors and incidents in production.
    Oncall,
    /// Reads each new issue and hands it on.
    Triage,
    /// Reviews landings.
    Reviewer,
    /// Cuts and checks releases.
    Release,
    /// Runs a standing team of sessions, one per area of the code, and hands each piece to its owner.
    Manager,
    /// Keeps dependencies and security advisories up to date.
    Upkeep,
    /// Reads support requests and drafts replies for a person to send.
    Support,
}

impl JobKind {
    /// Every kind, in the order they're offered: the fixer first, as the usual start (the
    /// user's choice, 26 Nov 2026), then the three the launch set added (28 Nov 2026).
    pub const ALL: [Self; 8] = [
        Self::Fixer,
        Self::Oncall,
        Self::Triage,
        Self::Reviewer,
        Self::Release,
        Self::Manager,
        Self::Upkeep,
        Self::Support,
    ];

    /// How it's written, and the name a job of this kind is given: `fixer`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fixer => "fixer",
            Self::Oncall => "oncall",
            Self::Triage => "triage",
            Self::Reviewer => "reviewer",
            Self::Release => "release",
            Self::Manager => "manager",
            Self::Upkeep => "upkeep",
            Self::Support => "support",
        }
    }

    /// The kind a job named `name` is, if it's named as one.
    #[must_use]
    pub fn of_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == name)
    }

    /// What people call it: `On-call`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fixer => "Fixer",
            Self::Oncall => "On-call",
            Self::Triage => "Triage",
            Self::Reviewer => "Reviewer",
            Self::Release => "Release",
            Self::Manager => "Manager",
            Self::Upkeep => "Upkeep",
            Self::Support => "Support",
        }
    }

    /// What it does, in a line.
    #[must_use]
    pub const fn line(self) -> &'static str {
        match self {
            Self::Fixer => {
                "Owns a broken default branch and failures nobody else owns. Never silences a test."
            }
            Self::Oncall => {
                "Owns errors and incidents in production: finds the cause, fixes it or says who should."
            }
            Self::Triage => "Reads each new issue, labels it, finds a likely owner and asks them.",
            Self::Reviewer => {
                "Reviews each pull request before it merges and answers its author on it; best run in another vendor's tool."
            }
            Self::Release => "Cuts and checks releases when you ask, and keeps their notes.",
            Self::Manager => {
                "Runs a standing team of sessions, one per area of the code: hands each piece to its owner, checks the pieces fit and says each day what moved and what needs you."
            }
            Self::Upkeep => {
                "Keeps dependencies and security advisories up to date, a batch at a time, and says which need you."
            }
            Self::Support => {
                "Reads each support request, reproduces the bug, files an issue and drafts a reply for you to send. Never writes to the customer."
            }
        }
    }

    /// The kinds of report it takes as it's offered, before its questions change them.
    #[must_use]
    pub const fn reports(self) -> &'static [Subject] {
        match self {
            Self::Fixer => &[Subject::Flaky, Subject::Warning],
            Self::Oncall => &[Subject::Error, Subject::Incident],
            Self::Triage => &[Subject::Issue],
            // GitHub's pull requests before they merge (the user's choice, 28 Nov 2026), and
            // Dependabot's and Renovate's for upkeep, which the reviewer leaves to it.
            Self::Reviewer => &[Subject::PullRequest],
            Self::Upkeep => &[Subject::Dependency],
            Self::Release | Self::Manager | Self::Support => &[],
        }
    }

    /// The tools it's woken by, any one of which makes it useful: those that send what it
    /// takes ([`tools_of`]), or any tool for Support, whose requests are plain messages until
    /// email at a job's address is built; none for a kind CI wakes.
    #[must_use]
    pub fn tools(self) -> Vec<Tool> {
        match self {
            Self::Support => vec![Tool::Other],
            _ => tools_of(self.reports()),
        }
    }

    /// What wakes it that no report is, said first.
    const fn wakes_first(self) -> Option<&'static str> {
        match self {
            // The default branch, never `master`, which is one repository's name for it (the
            // design review's banned words, 1 Dec 2026).
            Self::Fixer => Some(DEFAULT_BRANCH_BREAKING),
            Self::Release => Some("a message, or a schedule"),
            Self::Manager => Some("a message, an issue handed to it, once a day for its note"),
            Self::Upkeep => Some("a weekly schedule"),
            Self::Oncall | Self::Triage | Self::Reviewer | Self::Support => None,
        }
    }

    /// What wakes it, in a line: its tools' own words where it has tools, else its reports'.
    #[must_use]
    pub fn wakes(self) -> String {
        let tools = self.tools();
        let reported: Vec<&str> = if tools.is_empty() {
            self.reports()
                .iter()
                .map(|subject| subject.label())
                .collect()
        } else {
            // A tool that sends more than one kind (GitHub) is said by the kinds taken from it.
            tools
                .iter()
                .flat_map(|tool| {
                    let taken: Vec<&str> = tool
                        .subjects()
                        .iter()
                        .filter(|subject| self.reports().contains(subject))
                        .map(|subject| tool.wakes_on_for(*subject))
                        .collect();
                    if tool.subjects().len() > 1 && !taken.is_empty() {
                        taken
                    } else {
                        vec![tool.wakes_on()]
                    }
                })
                .collect()
        };
        self.wakes_first()
            .into_iter()
            .chain(reported)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Whether what takes the kinds `reports` takes a report of `kind` that `tool` posted: any
/// from a tool that sends one kind; from one that sends more, as GitHub does, only the kinds
/// it takes, or for what takes none of them, the tool's first (GitHub's issues)
/// ([`Job::takes_from`]).
#[must_use]
pub fn takes_from(reports: &[Subject], tool: Tool, kind: Subject) -> bool {
    let sent = tool.subjects();
    if sent.len() <= 1 {
        return true;
    }
    if sent.iter().any(|one| reports.contains(one)) {
        reports.contains(&kind)
    } else {
        sent.first() == Some(&kind)
    }
}

/// The tools that send reports of the kinds `reports` names, in the order zirc.dev shows tools.
#[must_use]
pub fn tools_of(reports: &[Subject]) -> Vec<Tool> {
    Tool::ALL
        .into_iter()
        .filter(|tool| {
            tool.subjects()
                .iter()
                .any(|subject| reports.contains(subject))
        })
        .collect()
}

/// A job as people read it by its name alone, where it has no shown name of its own: a
/// ready-made job's label (`Fixer`, `On-call`), any other its handle read back as a name, as a
/// name's spaces became a handle's underscores: underscores and hyphens as spaces, then a
/// capital (`release_notes` and `release-notes` read `Release notes`). zirc.dev's `coworker-words.ts` (`jobLabel`)
/// says the same, as zirc.dev runs no Rust: change the two together.
#[must_use]
pub fn job_title_of(name: &str) -> String {
    if let Some(kind) = JobKind::of_name(name) {
        return kind.label().to_owned();
    }
    let spaced = name.replace(['_', '-'], " ");
    let mut chars = spaced.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// What a coworker does, and what wakes whoever holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "Job")]
pub struct Job {
    /// Its name, unique among the organisation's jobs, which coworkers hold it by: `fixer`.
    /// Its handle: people read [`Job::title`].
    pub name: String,
    /// The name people read it by, as whoever made it typed it: `Release notes`. None for
    /// one made before jobs had one, which reads as [`job_title_of`] its name says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub shown_name: Option<String>,
    /// What it does, given to whoever holds it.
    pub brief: String,
    /// What wakes its holder, besides a direct message. A trigger this reader can't read is
    /// left out ([`crate::lenient`]).
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        with = "crate::lenient::known_ones"
    )]
    #[ts(as = "Vec<Trigger>")]
    #[schemars(with = "Vec<Trigger>")]
    pub triggers: Vec<Trigger>,
    /// The kinds of report it takes. A kind this reader doesn't know is left out
    /// ([`crate::lenient`]).
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        with = "crate::lenient::known_ones"
    )]
    #[ts(as = "Vec<Subject>")]
    #[schemars(with = "Vec<Subject>")]
    pub reports: Vec<Subject>,
}

impl Job {
    /// The name people read it by: its own shown name, else as [`job_title_of`] its name.
    #[must_use]
    pub fn title(&self) -> String {
        self.shown_name
            .clone()
            .unwrap_or_else(|| job_title_of(&self.name))
    }

    /// The ready-made kind it's named as, if any.
    #[must_use]
    pub fn kind(&self) -> Option<JobKind> {
        JobKind::of_name(&self.name)
    }

    /// The tools that send what it takes: each whose reports are of a kind it takes. What an
    /// organisation is offered to connect for it (the user's choice, 27 Nov 2026: only what
    /// jobs need).
    #[must_use]
    pub fn tools(&self) -> Vec<Tool> {
        tools_of(&self.reports)
    }

    /// Whether it takes a report of `kind` that `tool` posted to its address: any from a tool
    /// that sends one kind; from one that sends more, as GitHub does, only the kinds it takes,
    /// or for a job that takes none of them, the tool's first (GitHub's issues), as before the
    /// tool sent more. So a reviewer and an upkeep job can share one webhook, each taking its
    /// own: pull requests, or Dependabot's and Renovate's (the user's choice, 28 Nov 2026).
    #[must_use]
    pub fn takes_from(&self, tool: Tool, kind: Subject) -> bool {
        takes_from(&self.reports, tool, kind)
    }

    /// The rules a job keeps that need nothing but itself.
    ///
    /// # Errors
    ///
    /// What's wrong, in words for whoever wrote it.
    pub fn check(&self) -> Result<(), String> {
        if let Some(why) = crate::names::job_problem(&self.name) {
            return Err(why);
        }
        if let Some(why) = self
            .shown_name
            .as_deref()
            .and_then(crate::names::shown_name_problem)
        {
            return Err(why);
        }
        if self.brief.trim().is_empty() || self.brief.chars().count() > roles::MAX_BRIEF {
            return Err(format!(
                "what a role does is some words, {} characters at most",
                roles::MAX_BRIEF
            ));
        }
        if self.triggers.len() > roles::MAX_TRIGGERS {
            return Err(format!(
                "a role wakes on at most {} things",
                roles::MAX_TRIGGERS
            ));
        }
        self.triggers
            .iter()
            .try_for_each(|trigger| trigger.check().map(drop))
    }
}

/// What heads an office's coworkers: the Office tab's cards in the apps, and zirc.dev's tab.
pub const COWORKERS: &str = "Desks";

/// A coworker's page's row for who added it, in the apps and on zirc.dev.
pub const ADDED_BY: &str = "Added by";

/// What heads a desk's own words, given to whoever sits at it: on its page and in the forms
/// that add or edit one.
pub const WHAT_IT_DOES: &str = "What it does";

/// What comes before what wakes a job (a ready-made job's [`JobKind::wakes`], a role's
/// triggers'): `Wakes on master breaking, a flaky test`.
pub const WAKES_ON: &str = "Wakes on";

/// What wakes a desk with no role, after [`WAKES_ON`]: what it's asked in a direct message,
/// as [`NO_JOB_BRIEF`] says (`Wakes on a direct message`).
pub const NO_ROLE_WAKES: &str = "a direct message";

/// What a desk's badge says it is, beside its office's name, `ZIRC … DESK` (the user's choices:
/// a desk's card is its office badge, clipped on, 27 Nov 2026; Desk, not Staff, 1 Dec 2026).
pub const DESK: &str = "Desk";

/// What the badge of a session at no desk says it is, beside its office's name (an agent: the
/// user's choice, 2 Dec 2026, when the old word for it left what people read).
pub const SESSION_BADGE: &str = "Session";

/// What a badge says under the job, `{nick}` the coworker's and `{hired}` the day it was
/// hired, as each app words a day (`27 Nov`, `27 Nov 2025` before this year): `@john · joined
/// 27 Nov`.
pub const BADGE_HANDLE: &str = "@{nick} · joined {hired}";

/// What a badge says under coworker `nick`'s job: [`BADGE_HANDLE`] with the day `hired`, as
/// the app words it, or `@john` alone while it's unknown.
#[must_use]
pub fn badge_handle(nick: &str, hired: Option<&str>) -> String {
    match hired {
        Some(hired) => BADGE_HANDLE
            .replace("{nick}", nick)
            .replace("{hired}", hired),
        None => format!("@{nick}"),
    }
}

/// When a coworker was hired, the day `hired` as the app words it, as its badge says it
/// after its nick ([`BADGE_HANDLE`]): `joined 27 Nov`.
#[must_use]
pub fn joined(hired: &str) -> String {
    BADGE_HANDLE
        .split_once(" · ")
        .map_or(BADGE_HANDLE, |(_, joined)| joined)
        .replace("{hired}", hired)
}

/// What a desk's page on zirc.dev offers beside what the desk does: its words and what wakes it
/// replaced by a template's, a ready-made one or one of the office's own (the user's choice,
/// 5 Dec 2026: a role is only a template, offered where a desk is started or started again).
pub const START_FROM_TEMPLATE: &str = "Start from a template…";

/// Where a coworker's Edit opens, under zirc.dev's address: coworker `{name}`'s page in the
/// organisation `{org}`, at its form for its name (`#name`). Under [`crate::profile::OFFICE_PAGE_PATH`],
/// which a test checks, as a `const` can't be built from another.
pub const COWORKER_NAME_PATH: &str = "/office/{org}/coworkers/{name}#name";

/// A desk's seats when nothing says: one.
const fn one_seat() -> u8 {
    1
}

/// Whether a desk has the one seat it has when nothing says, which isn't written.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if passes a reference"
)]
const fn is_one_seat(seats: &u8) -> bool {
    *seats == 1
}

/// A named agent with a desk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "Coworker")]
pub struct Coworker {
    /// Its nick on the server, `john`: unique in the organisation, made from the name it's
    /// shown by when it was hired ([`Staff::nick_for`]), and kept when that changes, as what
    /// it said is said by it. What every reader keys it by.
    pub name: String,
    /// The name it's shown by, as whoever hired it typed it: `John`. None for one hired
    /// before coworkers had one, which is shown by its nick ([`Coworker::shown`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub shown_name: Option<String>,
    /// The jobs it holds, by name: none, or as the product offers, [`JOBS_OFFERED`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub jobs: Vec<String>,
    /// The repository it works in, by name as zirc spells it: set when a session first sits
    /// at its desk, from the checkout that session is in. None until then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub repository: Option<String>,
    /// Its picture, one of [`crate::characters::CHARACTERS`] (or, picked before them, one of
    /// [`crate::AGENT_AVATARS`]' bots); without one, the bot its name tells.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub picture: Option<String>,
    /// Its colour, a hue in degrees under 360, one of [`roles::HUES`] as zirc.dev offers
    /// them; without one, its name's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hue: Option<u16>,
    /// The account of the member who added it, who may change or remove it as an admin may
    /// (the user's choice, 27 Nov 2026). None for one that was a role before members could.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub added_by: Option<String>,
    /// When it was hired, unix seconds, as zirc.dev keeps it: what its badge's `joined 27 Nov`
    /// says. None for one zirc.dev hasn't said it of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hired: Option<u64>,
    /// How many sessions may sit at it at once (the user's choice, 1 Dec 2026: one by default;
    /// a second is refused unless the desk allows more). Its row is one row however many sit
    /// there, `2 working · <the busiest's line>`.
    #[serde(default = "one_seat", skip_serializing_if = "is_one_seat")]
    #[ts(optional, as = "Option<u8>")]
    pub seats: u8,
    /// What it does, its own words (the user's choice, 3 Dec 2026: a desk owns what it does
    /// and what wakes it; roles are templates). None for one that still does what its job
    /// says ([`Staff::duty`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub brief: Option<String>,
    /// What wakes it besides a direct message, its own: as [`Job::triggers`].
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        with = "crate::lenient::known_ones"
    )]
    #[ts(as = "Option<Vec<Trigger>>", optional)]
    #[schemars(with = "Vec<Trigger>")]
    pub triggers: Vec<Trigger>,
    /// The kinds of report it takes, its own: as [`Job::reports`].
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        with = "crate::lenient::known_ones"
    )]
    #[ts(as = "Option<Vec<Subject>>", optional)]
    #[schemars(with = "Vec<Subject>")]
    pub reports: Vec<Subject>,
    /// The template it started from, by name ([`Job::name`]), where it started from one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub template: Option<String>,
}

/// What a desk does and what wakes it ([`Staff::duty`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Duty<'a> {
    /// What it does.
    pub brief: &'a str,
    /// What wakes it besides a direct message.
    pub triggers: &'a [Trigger],
    /// The kinds of report it takes.
    pub reports: &'a [Subject],
}

impl Duty<'_> {
    /// Whether it takes a report of `kind` that `tool` posted ([`takes_from`]), or that
    /// none did, as CI's and `zirc report`'s.
    #[must_use]
    pub fn takes(&self, kind: Subject, tool: Option<Tool>) -> bool {
        self.reports.contains(&kind) && tool.is_none_or(|tool| takes_from(self.reports, tool, kind))
    }
}

impl Coworker {
    /// The name it's shown by: `John`, or its nick for one with none.
    #[must_use]
    pub fn shown(&self) -> &str {
        self.own_name().unwrap_or(&self.name)
    }

    /// Its shown name, where it has one that says something: a blank one, as an old record
    /// or a test's staff may hold, is none (the design review, 1 Dec 2026: an unheard
    /// coworker's row read only ", Fixer").
    fn own_name(&self) -> Option<&str> {
        self.shown_name
            .as_deref()
            .filter(|shown| !shown.trim().is_empty())
    }

    /// Its first job as people read it by its name alone ([`job_title_of`]); where the
    /// staff is known, [`Staff::job_title`] reads the job's own shown name too. None with
    /// none.
    #[must_use]
    pub fn job_title(&self) -> Option<String> {
        self.jobs.first().map(|job| job_title_of(job))
    }

    /// Whether it has a name of its own: not so for one with no shown name, as those that
    /// were roles came over (nick `fixer`, job Fixer), nor for one shown by its job's title.
    /// A badge without one says its job once, as its name ([`Coworker::badge_name`]) (the user's choice, 28 Nov
    /// 2026). zirc.dev's `coworker-words.ts` (`isNamed`) says the same, as zirc.dev runs
    /// no Rust: change the two together.
    #[must_use]
    pub fn named(&self) -> bool {
        self.own_name().is_some_and(|shown| {
            self.job_title()
                .is_none_or(|title| !same_name(shown, &title))
        })
    }

    /// The name its badge shows large: its shown name, or its job's title while it has no
    /// name of its own ([`Coworker::named`]), or its nick with no job either.
    #[must_use]
    pub fn badge_name(&self) -> String {
        if self.named() {
            self.shown().to_owned()
        } else {
            self.job_title().unwrap_or_else(|| self.shown().to_owned())
        }
    }

    /// What a line of text calls it: its one name, `John`, or `Fixer` while it has no name of
    /// its own (the user's choice, 1 Dec 2026: one name on screen, never `John · Fixer`). What
    /// `zirc desks` lists it by.
    #[must_use]
    pub fn title(&self) -> String {
        self.badge_name()
    }

    /// The rules a coworker keeps that need nothing but itself.
    ///
    /// # Errors
    ///
    /// What's wrong, in words for whoever added it.
    pub fn check(&self) -> Result<(), String> {
        if let Some(why) = crate::names::coworker_problem(&self.name) {
            return Err(why);
        }
        if let Some(why) = self
            .shown_name
            .as_deref()
            .and_then(crate::names::shown_name_problem)
        {
            return Err(why);
        }
        if self
            .repository
            .as_deref()
            .is_some_and(|repository| repository.trim().is_empty())
        {
            return Err("a desk's repository has a name".to_owned());
        }
        if let Some(picture) = &self.picture
            && !crate::characters::is_picture(picture)
        {
            return Err(format!("{picture} isn't a picture a desk can have"));
        }
        if self.hue.is_some_and(|hue| hue >= 360) {
            return Err("a desk's colour is a hue under 360 degrees".to_owned());
        }
        if self
            .brief
            .as_deref()
            .is_some_and(|brief| brief.chars().count() > roles::MAX_BRIEF)
        {
            return Err(format!(
                "what a desk does is {} characters at most",
                roles::MAX_BRIEF
            ));
        }
        if self.triggers.len() > roles::MAX_TRIGGERS {
            return Err(format!(
                "a desk wakes on at most {} things",
                roles::MAX_TRIGGERS
            ));
        }
        self.triggers
            .iter()
            .try_for_each(|trigger| trigger.check().map(drop))
    }
}

/// An organisation's coworkers and the jobs they hold.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "Staff")]
pub struct Staff {
    /// Every coworker, in the order they were added.
    #[serde(default)]
    pub coworkers: Vec<Coworker>,
    /// Every job, held or not.
    #[serde(default)]
    pub jobs: Vec<Job>,
    /// The handles desks once had and nobody has now, lowercased: a desk removed, or the
    /// handle one given another had; never a name a person, a machine or a desk has taken
    /// since, nor a name a desk was only shown by (the user's choice, 5 Dec 2026: "we need a
    /// way of removing the users when the desk change name", "let's delete the history").
    /// The office's server deletes every direct message kept with one, and no app lists
    /// one as a person for what it wrote ([`Staff::was_desk`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub former: Vec<String>,
}

impl Staff {
    /// Whether `nick` is a handle a desk once had and none has now ([`Staff::former`]): never
    /// a person, whatever it once said to anyone.
    #[must_use]
    pub fn was_desk(&self, nick: &str) -> bool {
        self.coworker(nick).is_none()
            && self.former.iter().any(|was| was.eq_ignore_ascii_case(nick))
    }

    /// The picture Add a desk preselects (the user's choice, 1 Dec 2026): the first character
    /// no desk of the office has, as its badges deal them ([`crate::characters::of_coworkers`]),
    /// or the first of all where every one is taken.
    #[must_use]
    pub fn free_picture(&self) -> &'static str {
        let taken = crate::characters::of_coworkers(
            self.coworkers
                .iter()
                .map(|c| (c.name.as_str(), c.picture.as_deref())),
        );
        crate::characters::dealt()
            .find(|character| !taken.iter().any(|(_, held)| held == character))
            .unwrap_or(crate::characters::CHARACTERS[0].0)
    }

    /// Job `name` as people read it: its own shown name where the staff holds it, else as
    /// [`job_title_of`] its name.
    #[must_use]
    pub fn job_title(&self, name: &str) -> String {
        self.job(name)
            .map_or_else(|| job_title_of(name), Job::title)
    }

    /// The rules a change to the staff keeps that `self` alone can't show, `before` being
    /// the staff it replaces: each job's triggers against what it had ([`Trigger::check_change`]).
    ///
    /// # Errors
    ///
    /// What's wrong, in words for whoever changed it.
    pub fn check_change(&self, before: Option<&Staff>) -> Result<(), String> {
        for coworker in &self.coworkers {
            let had = before
                .and_then(|staff| Some(staff.duty(staff.coworker(&coworker.name)?).triggers))
                .unwrap_or_default();
            for trigger in &coworker.triggers {
                trigger.check_change(had)?;
            }
        }
        for job in &self.jobs {
            let had = before
                .and_then(|staff| staff.job(&job.name))
                .map_or(&[][..], |job| job.triggers.as_slice());
            for trigger in &job.triggers {
                trigger.check_change(had)?;
            }
        }
        Ok(())
    }

    /// The job named `name`.
    #[must_use]
    pub fn job(&self, name: &str) -> Option<&Job> {
        self.jobs.iter().find(|job| job.name == name)
    }

    /// The coworkers that hold job `name`.
    pub fn holders<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Coworker> {
        self.coworkers
            .iter()
            .filter(move |coworker| coworker.jobs.iter().any(|job| job == name))
    }

    /// The coworker that takes what comes for job `name` about `repository`: the one that
    /// holds it there, the first added if several do (the user's choice, 27 Nov 2026: one
    /// holder, by repository). Who has been idle longest among several is the server's to
    /// say, as it knows.
    #[must_use]
    pub fn takes<'a>(&'a self, name: &'a str, repository: &str) -> Option<&'a Coworker> {
        self.holders(name)
            .find(|coworker| coworker.repository.as_deref() == Some(repository))
    }

    /// The coworkers that may take what comes for job `name`: those that hold it, in
    /// `repository` when what came is about one, and every holder when it's about none, as a
    /// time coming round is. Which of several takes it is the server's to say: the one
    /// longest idle (the user's choice, 27 Nov 2026).
    pub fn takers<'a>(
        &'a self,
        name: &'a str,
        repository: Option<&'a str>,
    ) -> impl Iterator<Item = &'a Coworker> {
        self.holders(name).filter(move |coworker| {
            repository.is_none_or(|repository| coworker.repository.as_deref() == Some(repository))
        })
    }

    /// The coworker named `name`.
    #[must_use]
    pub fn coworker(&self, name: &str) -> Option<&Coworker> {
        self.coworkers.iter().find(|coworker| coworker.name == name)
    }

    /// The coworker a person means by `said` ([`Staff::meant`]), if it's one alone.
    #[must_use]
    pub fn called(&self, said: &str) -> Option<&Coworker> {
        self.meant(said).ok()
    }

    /// The coworker a person or a session means by `said`, whatever its case: the one whose
    /// nick it is, else the one shown by it (`John`, as a person says the sentence
    /// [`TELL_A_SESSION`] and a session runs [`DESK_COMMAND`] with it), else the one holding
    /// the job it names, by the job's name or as people call it (`fixer`, `On-call`). An
    /// agent told "take the fixer's desk" finds John so (the user's ask, 30 Nov 2026).
    ///
    /// # Errors
    ///
    /// In words for whoever said it: no desk is called so, naming each by its one name
    /// ([`Coworker::title`]). A desk is meant by its name or its nick alone (the user's choice,
    /// 1 Dec 2026), never by a role two desks may share.
    pub fn meant(&self, said: &str) -> Result<&Coworker, String> {
        let said = said.trim();
        if let Some(coworker) = self.coworker(said).or_else(|| {
            self.coworkers.iter().find(|coworker| {
                same_name(coworker.shown(), said) || same_name(&coworker.name, said)
            })
        }) {
            return Ok(coworker);
        }
        // A desk with no name of its own goes by its role's title, which is its one name.
        self.coworkers
            .iter()
            .find(|coworker| same_name(&coworker.badge_name(), said))
            .ok_or_else(|| no_coworker(said, &self.coworkers))
    }

    /// Whom what's reported for `said` goes to ([`crate::job_report::JobReport::role`]): the
    /// job named so, by its name or as people call it, whose kind of report goes to the desks
    /// that take it ([`Staff::on_report`]); else the desk meant by it ([`Staff::meant`]), by
    /// its nick, so `zirc report John` reaches John.
    ///
    /// # Errors
    ///
    /// Why it reaches nobody: no job is named so, nor desk meant.
    pub fn job_meant(&self, said: &str) -> Result<String, String> {
        let said = said.trim();
        if let Some(job) = self.jobs.iter().find(|job| names_job(&job.name, said)) {
            return Ok(job.name.clone());
        }
        // A desk takes what's reported for it itself ([`Staff::on_report`]).
        Ok(self.meant(said)?.name.clone())
    }

    /// The nick a coworker shown as `shown` is hired with ([`crate::names::nick_for`]): free
    /// among its coworkers and those `taken` says (the office's members and machines).
    ///
    /// # Errors
    ///
    /// Why it can't be hired so: a name it can't have, or one another coworker is shown by.
    pub fn nick_for(&self, shown: &str, taken: impl Fn(&str) -> bool) -> Result<String, String> {
        if let Some(other) = self
            .coworkers
            .iter()
            .find(|coworker| same_name(coworker.shown(), shown))
        {
            return Err(format!(
                "There's a desk called {} already: choose another name.",
                other.shown()
            ));
        }
        crate::names::nick_for(shown, |nick| taken(nick) || self.coworker(nick).is_some())
    }

    /// What `coworker` does and what wakes it: its own ([`Coworker::brief`],
    /// [`Coworker::triggers`], [`Coworker::reports`]) once it has words of its own or holds no
    /// job, else what its first job says, as before desks owned theirs; with neither,
    /// [`NO_JOB_BRIEF`] and nothing but a direct message.
    #[must_use]
    pub fn duty<'a>(&'a self, coworker: &'a Coworker) -> Duty<'a> {
        let job = coworker
            .jobs
            .first()
            .filter(|_| coworker.brief.is_none())
            .and_then(|name| self.job(name));
        match job {
            Some(job) => Duty {
                brief: &job.brief,
                triggers: &job.triggers,
                reports: &job.reports,
            },
            None => Duty {
                brief: coworker
                    .brief
                    .as_deref()
                    .filter(|brief| !brief.trim().is_empty())
                    .unwrap_or(NO_JOB_BRIEF),
                triggers: &coworker.triggers,
                reports: &coworker.reports,
            },
        }
    }

    /// The desks a report for `role` of `kind`, posted by `tool` or by none, may go to, one
    /// of which takes it (the user's choice, 3 Dec 2026: signals may overlap, and what comes
    /// wakes the least busy desk on it): the desk `role` names by its nick, as `zirc report
    /// John` does; else every desk that takes that kind ([`Duty::takes`]); else, as a report
    /// for a job no desk took on by itself, the desks holding the job `role` names.
    #[must_use]
    pub fn on_report<'a>(
        &'a self,
        role: &'a str,
        kind: Subject,
        tool: Option<Tool>,
    ) -> Vec<&'a Coworker> {
        if let Some(desk) = self.coworker(role) {
            return vec![desk];
        }
        let taking: Vec<&Coworker> = self
            .coworkers
            .iter()
            .filter(|desk| self.duty(desk).takes(kind, tool))
            .collect();
        if taking.is_empty() {
            self.holders(role).collect()
        } else {
            taking
        }
    }

    /// The desks `role` names: the desk whose nick it is, else those holding the job it
    /// names, as an address made for a job still says.
    #[must_use]
    pub fn named_by<'a>(&'a self, role: &'a str) -> Vec<&'a Coworker> {
        match self.coworker(role) {
            Some(desk) => vec![desk],
            None => self.holders(role).collect(),
        }
    }

    /// The desks with a trigger that `happened` matches, one of which it wakes, each with the
    /// first such trigger.
    #[must_use]
    pub fn on_trigger(
        &self,
        happened: &crate::trigger::Happened<'_>,
    ) -> Vec<(&Coworker, &Trigger)> {
        self.coworkers
            .iter()
            .filter_map(|desk| {
                let trigger = self
                    .duty(desk)
                    .triggers
                    .iter()
                    .find(|t| t.matches(happened))?;
                Some((desk, trigger))
            })
            .collect()
    }

    /// Each schedule a desk wakes on, once however many desks have it, with those desks, one
    /// of which it wakes when it comes round, in the order desks were added.
    #[must_use]
    pub fn schedules(&self) -> Vec<(&Trigger, Vec<&Coworker>)> {
        let mut schedules: Vec<(&Trigger, Vec<&Coworker>)> = Vec::new();
        for desk in &self.coworkers {
            for trigger in self.duty(desk).triggers {
                if trigger.schedule().ok().flatten().is_none() {
                    continue;
                }
                match schedules.iter_mut().find(|(t, _)| *t == trigger) {
                    Some((_, desks)) => desks.push(desk),
                    None => schedules.push((trigger, vec![desk])),
                }
            }
        }
        schedules
    }

    /// The role `coworker` amounts to, for a reader that knows roles: named as it is, doing
    /// what its first job says, or [`NO_JOB_BRIEF`] with no job, in its repository, which is
    /// empty until a session has sat at its desk.
    #[must_use]
    pub fn role_of(&self, coworker: &Coworker) -> Definition {
        let duty = self.duty(coworker);
        Definition {
            name: coworker.name.clone(),
            shown_name: coworker.shown_name.clone(),
            repository: coworker.repository.clone().unwrap_or_default(),
            brief: duty.brief.to_owned(),
            triggers: duty.triggers.to_vec(),
            seats: roles::SEATS,
            reports: duty.reports.to_vec(),
            picture: coworker.picture.clone(),
            hue: coworker.hue,
        }
    }

    /// Every coworker as the role it amounts to ([`Staff::role_of`]), one nobody has sat at
    /// too: what a server says to readers that know roles.
    #[must_use]
    pub fn desks(&self) -> Vec<Definition> {
        self.coworkers
            .iter()
            .map(|coworker| self.role_of(coworker))
            .collect()
    }

    /// The tools its jobs need, each once, in the order zirc.dev shows tools: those a held
    /// job takes reports from. CI is every organisation's and isn't one of them.
    #[must_use]
    pub fn tools(&self) -> Vec<Tool> {
        let needed: BTreeSet<Tool> = self
            .coworkers
            .iter()
            .flat_map(|desk| tools_of(self.duty(desk).reports))
            .collect();
        Tool::ALL
            .into_iter()
            .filter(|tool| needed.contains(tool))
            .collect()
    }

    /// The rules a staff keeps: each coworker's and job's own, no name twice, and no coworker
    /// holding a job there isn't.
    ///
    /// # Errors
    ///
    /// What's wrong, in words for whoever changed it.
    pub fn check(&self) -> Result<(), String> {
        if self.coworkers.len() > MAX_COWORKERS {
            return Err(format!("an office has at most {MAX_COWORKERS} desks"));
        }
        if self.jobs.len() > MAX_JOBS {
            return Err(format!("an office has at most {MAX_JOBS} roles"));
        }
        let mut jobs = BTreeSet::new();
        for job in &self.jobs {
            job.check()?;
            if !jobs.insert(job.name.as_str()) {
                return Err(format!("there are two roles named {}", job.name));
            }
        }
        let mut names = BTreeSet::new();
        let mut shown = BTreeSet::new();
        for coworker in &self.coworkers {
            coworker.check()?;
            if !names.insert(coworker.name.as_str()) {
                return Err(format!("there are two desks named {}", coworker.name));
            }
            if !shown.insert(coworker.shown().trim().to_lowercase()) {
                return Err(format!("there are two desks called {}", coworker.shown()));
            }
            if let Some(missing) = coworker
                .jobs
                .iter()
                .find(|job| !jobs.contains(job.as_str()))
            {
                return Err(format!(
                    "{} holds {missing}, which isn't one of the office's roles",
                    coworker.name
                ));
            }
        }
        Ok(())
    }

    /// The roles it amounts to, for a server that keeps roles: one for each coworker that has
    /// a repository, named as the coworker, doing what its first job says, or
    /// [`NO_JOB_BRIEF`] with no job. A coworker no session has sat at yet has no repository,
    /// and so no role.
    #[must_use]
    pub fn roles(&self) -> Vec<Definition> {
        self.coworkers
            .iter()
            .filter(|coworker| coworker.repository.is_some())
            .map(|coworker| self.role_of(coworker))
            .collect()
    }
}

/// Why there's no coworker `said`: what [`Staff::meant`] refuses, naming who there is.
fn no_coworker(said: &str, coworkers: &[Coworker]) -> String {
    // Each desk by its one name (the user's choice, 1 Dec 2026: "Fixer", never "John Fixer").
    let titles: Vec<String> = coworkers.iter().map(Coworker::title).collect();
    no_agent(said, &titles)
}

/// Why there's no agent `said`, naming who there is by `names` (`John · Fixer`): what the
/// CLI, zircd and zirc.dev say alike.
#[must_use]
pub fn no_agent(said: &str, names: &[String]) -> String {
    if names.is_empty() {
        return format!("there's no desk {said}: your office adds desks on zirc.dev");
    }
    format!("there's no desk {said}: they're {}", names.join(", "))
}

/// Whether `said` names job `job`, by its name or as people call a ready-made one (`On-call`).
fn names_job(job: &str, said: &str) -> bool {
    same_name(job, said) || JobKind::of_name(job).is_some_and(|kind| same_name(kind.label(), said))
}

/// Whether `a` and `b` are one name to a person: alike but for case and the spaces around.
fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// What wakes a fixer that no report is: its repository's default branch breaking, never
/// `master`, which is one repository's name for it (the design review, 1 Dec 2026).
pub const DEFAULT_BRANCH_BREAKING: &str = "the default branch is broken";

/// What a desk does in one line, as read: its words' first line that says anything, without a
/// bullet's `- ` or bold's `**`, which a desk's words are written in (`- **Never** silences a
/// test`). The desk's line beside its conversation in every app, and each template's line in
/// zirc.dev's Start from a template; [`BRIEF_LINE_TS`] is the same rule for zirc.dev.
#[must_use]
pub fn brief_line(brief: &str) -> String {
    let line = brief
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    line.strip_prefix("- ").unwrap_or(line).replace("**", "")
}

/// [`brief_line`] in TypeScript, as `briefLine`: change the two together. Both are tested on the
/// same lines, here (`a_desks_line_is_its_first_as_read`) and in zirc.dev's `desk-said.test.ts`.
const BRIEF_LINE_TS: &str = r#"function briefLine(brief: string): string { const line = brief.split("\n").map((l) => l.trim()).find((l) => l !== "") ?? ""; return (line.startsWith("- ") ? line.slice(2) : line).replaceAll("**", ""); }"#;

/// The TypeScript the web app reads coworkers and jobs as.
#[must_use]
pub fn typescript(config: &ts_rs::Config) -> Vec<String> {
    vec![
        JobKind::decl(config),
        Job::decl(config),
        Coworker::decl(config),
        Staff::decl(config),
        Given::decl(config),
        format!("const STAFF_ACCOUNTS_PATH = {ACCOUNTS_PATH:?};"),
        format!("const JOBS_OFFERED = {JOBS_OFFERED};"),
        format!("const MAX_COWORKERS = {MAX_COWORKERS};"),
        format!("const DESK_COMMAND = {DESK_COMMAND:?};"),
        format!("const TELL_A_SESSION = {TELL_A_SESSION:?};"),
        format!("const TELL_A_SESSION_HELLO = {TELL_A_SESSION_HELLO:?};"),
        format!("const BADGE_DESK = {DESK:?};"),
        format!("const COWORKERS_TITLE = {COWORKERS:?};"),
        format!("const ADDED_BY = {ADDED_BY:?};"),
        format!("const WHAT_IT_DOES = {WHAT_IT_DOES:?};"),
        format!("const WAKES_ON = {WAKES_ON:?};"),
        format!("const DEFAULT_BRANCH_BREAKING = {DEFAULT_BRANCH_BREAKING:?};"),
        format!("const DESK_EMPTY = {:?};", crate::desk::EMPTY),
        format!("const TAKE_SAT = {:?};", crate::desk::TAKE_SAT),
        format!("const TAKE_UNSEEN = {:?};", crate::desk::TAKE_UNSEEN),
        format!("const TAKE_BRIEF = {:?};", crate::desk::TAKE_BRIEF),
        format!("const TAKE_ADDED_BY = {:?};", crate::desk::TAKE_ADDED_BY),
        format!("const TAKE_WAKES = {:?};", crate::desk::TAKE_WAKES),
        format!("const BADGE_SESSION = {SESSION_BADGE:?};"),
        format!("const BADGE_HANDLE = {BADGE_HANDLE:?};"),
        format!("const START_FROM_TEMPLATE = {START_FROM_TEMPLATE:?};"),
        format!("const NO_ROLE_WAKES = {NO_ROLE_WAKES:?};"),
        format!("const NO_JOB_BRIEF = {NO_JOB_BRIEF:?};"),
        BRIEF_LINE_TS.to_owned(),
        format!("const COWORKER_NAME_PATH = {COWORKER_NAME_PATH:?};"),
        format!(
            "const JOB_KINDS: readonly {{ id: JobKind; label: string; line: string; wakes: string; tools: readonly InboundTool[] }}[] = [{}];",
            JobKind::ALL
                .map(|kind| format!(
                    "{{ id: {:?}, label: {:?}, line: {:?}, wakes: {:?}, tools: [{}] }}",
                    kind.as_str(),
                    kind.label(),
                    kind.line(),
                    kind.wakes(),
                    kind.tools()
                        .iter()
                        .map(|tool| format!("{:?}", tool.as_str()))
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
                .join(", ")
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_desks_line_is_its_first_as_read() {
        for (brief, line) in [
            (
                "- **Never** silences a test\n- Fixes it",
                "Never silences a test",
            ),
            (
                "\n\n  You make tests fail.\n\nMore.",
                "You make tests fail.",
            ),
            ("-not a bullet", "-not a bullet"),
            ("", ""),
        ] {
            assert_eq!(brief_line(brief), line, "{brief:?}");
        }
    }

    #[test]
    fn a_job_reads_by_its_shown_name_else_its_kind_else_its_handle_with_a_capital() {
        let mut job = Job {
            name: "release-notes".into(),
            shown_name: None,
            brief: "Writes them.".into(),
            triggers: Vec::new(),
            reports: Vec::new(),
        };
        assert_eq!(job.title(), "Release notes");
        assert_eq!(job_title_of("release_notes"), "Release notes");
        assert_eq!(job_title_of("fixer"), JobKind::Fixer.label());
        job.shown_name = Some("Release notes".into());
        assert_eq!(job.title(), "Release notes");
        let staff = Staff {
            former: Vec::new(),
            coworkers: Vec::new(),
            jobs: vec![job.clone()],
        };
        assert_eq!(staff.job_title("release-notes"), "Release notes");
        // A job the staff doesn't hold reads by its name.
        assert_eq!(staff.job_title("upkeep"), job_title_of("upkeep"));
        // Its shown name is held to a coworker's rules.
        job.shown_name = Some(" ".into());
        assert!(job.check().is_err());
    }

    fn coworker(name: &str, job: Option<&str>, repository: Option<&str>) -> Coworker {
        Coworker {
            brief: None,
            triggers: Vec::new(),
            reports: Vec::new(),
            template: None,
            name: name.to_owned(),
            shown_name: None,
            jobs: job.into_iter().map(str::to_owned).collect(),
            repository: repository.map(str::to_owned),
            picture: None,
            hue: None,
            added_by: None,
            hired: None,
            seats: 1,
        }
    }

    fn job(name: &str, reports: &[Subject]) -> Job {
        Job {
            name: name.to_owned(),
            shown_name: None,
            brief: format!("Does what {name} does."),
            triggers: Vec::new(),
            reports: reports.to_vec(),
        }
    }

    #[test]
    fn two_coworkers_hold_one_job_each_in_its_own_repository() {
        let staff = Staff {
            former: Vec::new(),
            coworkers: vec![
                coworker("ada", Some("fixer"), Some("web")),
                coworker("grace", Some("fixer"), Some("api")),
                coworker("linus", None, Some("web")),
                coworker("hedy", Some("fixer"), None),
            ],
            jobs: vec![job("fixer", &[Subject::Flaky])],
        };
        staff.check().unwrap();
        assert_eq!(staff.takes("fixer", "api").unwrap().name, "grace");
        assert_eq!(staff.takes("fixer", "web").unwrap().name, "ada");
        assert!(staff.takes("fixer", "docs").is_none());
        // Each with a repository is a role of its own name; the one with no job says so, and
        // the one nobody sat at yet isn't one.
        let roles = staff.roles();
        let names: Vec<&str> = roles.iter().map(|role| role.name.as_str()).collect();
        assert_eq!(names, ["ada", "grace", "linus"]);
        assert_eq!(roles[0].brief, roles[1].brief);
        assert_eq!(roles[1].repository, "api");
        assert_eq!(roles[2].brief, NO_JOB_BRIEF);
        for role in &roles {
            role.check().unwrap();
        }
    }

    #[test]
    fn what_comes_for_a_job_is_for_its_holders_in_that_repository_or_all_of_them() {
        let staff = Staff {
            former: Vec::new(),
            coworkers: vec![
                coworker("ada", Some("fixer"), Some("web")),
                coworker("grace", Some("fixer"), Some("api")),
                coworker("hedy", Some("fixer"), None),
                coworker("linus", None, Some("web")),
            ],
            jobs: vec![job("fixer", &[])],
        };
        let names = |repository| -> Vec<&str> {
            staff
                .takers("fixer", repository)
                .map(|coworker| coworker.name.as_str())
                .collect()
        };
        assert_eq!(names(Some("web")), ["ada"]);
        assert_eq!(names(Some("docs")), [] as [&str; 0]);
        assert_eq!(names(None), ["ada", "grace", "hedy"]);
        // One nobody has sat at is a desk with no repository yet, and no role.
        let desks = staff.desks();
        assert_eq!(desks.len(), 4);
        assert_eq!(desks[2].repository, "");
        assert_eq!(staff.roles().len(), 3);
        assert_eq!(tell_a_session("John"), "You're John. Take your desk.");
        assert_eq!(desk_command("ada"), "zirc desk take ada");
    }

    #[test]
    fn a_staff_needs_only_the_tools_its_held_jobs_take_reports_from() {
        let mut staff = Staff {
            former: Vec::new(),
            coworkers: vec![coworker("ada", None, None)],
            jobs: vec![job("oncall", &[Subject::Error]), job("fixer", &[])],
        };
        // Nobody holds a job: no tool, though one is defined.
        assert_eq!(staff.tools(), []);
        staff.coworkers[0].jobs = vec!["oncall".to_owned()];
        assert_eq!(staff.tools(), [Tool::Sentry]);
        staff.jobs[0].reports.push(Subject::Incident);
        assert_eq!(staff.tools(), [Tool::Sentry, Tool::Pagerduty]);
    }

    #[test]
    fn a_staff_refuses_a_name_twice_and_a_job_that_isnt_there() {
        let twice = Staff {
            former: Vec::new(),
            coworkers: vec![coworker("ada", None, None), coworker("ada", None, None)],
            jobs: Vec::new(),
        };
        assert_eq!(twice.check().unwrap_err(), "there are two desks named ada");
        let missing = Staff {
            former: Vec::new(),
            coworkers: vec![coworker("ada", Some("fixer"), None)],
            jobs: Vec::new(),
        };
        assert_eq!(
            missing.check().unwrap_err(),
            "ada holds fixer, which isn't one of the office's roles"
        );
        let unnamed = Staff {
            former: Vec::new(),
            coworkers: vec![coworker("Ada Lovelace", None, None)],
            jobs: Vec::new(),
        };
        assert!(unnamed.check().unwrap_err().starts_with("Name a desk"));
        let pictured = Coworker {
            picture: Some("unicorn".to_owned()),
            ..coworker("ada", None, None)
        };
        assert_eq!(
            pictured.check().unwrap_err(),
            "unicorn isn't a picture a desk can have"
        );
    }

    #[test]
    fn every_ready_made_job_is_named_as_a_job_may_be() {
        for kind in JobKind::ALL {
            assert_eq!(JobKind::of_name(kind.as_str()), Some(kind));
            assert!(
                crate::names::job_problem(kind.as_str()).is_none(),
                "{kind:?}"
            );
            assert!(!kind.wakes().is_empty() && !kind.line().is_empty());
        }
        assert_eq!(JobKind::ALL[0], JobKind::Fixer);
        assert_eq!(
            JobKind::Oncall.wakes(),
            "a Sentry error, a PagerDuty incident"
        );
        assert_eq!(
            JobKind::Fixer.wakes(),
            "the default branch is broken, a flaky test, a new warning"
        );
        assert_eq!(JobKind::Triage.tools(), [Tool::Github, Tool::Linear]);
        assert_eq!(
            JobKind::Manager.wakes(),
            "a message, an issue handed to it, once a day for its note"
        );
        assert_eq!(JobKind::Support.tools(), [Tool::Other]);
        assert_eq!(JobKind::Support.wakes(), "a post from any tool");
    }

    #[test]
    fn the_reviewer_and_upkeep_wake_on_what_github_sends_them() {
        assert_eq!(JobKind::Reviewer.wakes(), "a GitHub pull request");
        assert_eq!(JobKind::Reviewer.tools(), [Tool::Github]);
        assert_eq!(
            JobKind::Upkeep.wakes(),
            "a weekly schedule, a Dependabot or Renovate update"
        );
    }

    #[test]
    fn a_coworker_is_shown_by_its_name_and_found_by_it_or_its_nick() {
        let john = Coworker {
            shown_name: Some("John".to_owned()),
            ..coworker("john", None, None)
        };
        let mut staff = Staff {
            former: Vec::new(),
            coworkers: vec![john, coworker("ada", None, None)],
            jobs: Vec::new(),
        };
        staff.check().unwrap();
        assert_eq!(staff.coworkers[0].shown(), "John");
        assert_eq!(staff.coworkers[1].shown(), "ada");
        for said in ["john", "John", " JOHN "] {
            assert_eq!(staff.called(said).unwrap().name, "john", "{said}");
        }
        assert!(staff.called("grace").is_none());
        // A second John is refused; another whose nick would be john gets the next.
        assert_eq!(
            staff.nick_for("john", |_| false).unwrap_err(),
            "There's a desk called John already: choose another name."
        );
        assert_eq!(staff.nick_for("Jöhn", |_| false).as_deref(), Ok("john2"));
        assert_eq!(
            staff
                .nick_for("Mary Jane", |nick| nick == "mary_jane")
                .as_deref(),
            Ok("mary_jane2")
        );
        // Shown names are one per office whatever their case, as nicks are.
        staff.coworkers[1].shown_name = Some("JOHN".to_owned());
        assert_eq!(
            staff.check().unwrap_err(),
            "there are two desks called JOHN"
        );
        staff.coworkers[1].shown_name = Some("李明".to_owned());
        assert!(staff.check().unwrap_err().contains("letters from a to z"));
        // The role a coworker amounts to is shown by its name too.
        staff.coworkers[1].shown_name = None;
        assert_eq!(
            staff.role_of(&staff.coworkers[0]).shown_name.as_deref(),
            Some("John")
        );
    }

    /// The office as it stood on 30 Nov 2026: three early coworkers whose nicks are their jobs.
    fn early_office() -> Staff {
        let named = |nick: &str, shown: &str, job: &str| Coworker {
            shown_name: Some(shown.to_owned()),
            ..coworker(nick, Some(job), Some("monorepo"))
        };
        Staff {
            former: Vec::new(),
            coworkers: vec![
                named("fixer", "John", "fixer"),
                named("oncall", "Grace", "oncall"),
                named("lisa", "Lisa", "manager"),
            ],
            jobs: vec![job("fixer", &[]), job("oncall", &[]), job("manager", &[])],
        }
    }

    #[test]
    fn a_desk_is_meant_by_its_one_name_or_its_nick() {
        let staff = early_office();
        for (said, nick) in [
            ("John", "fixer"),
            ("john", "fixer"),
            ("fixer", "fixer"),
            ("Fixer", "fixer"),
            ("GRACE", "oncall"),
            ("oncall", "oncall"),
            ("Lisa", "lisa"),
        ] {
            assert_eq!(
                staff.meant(said).map(|c| c.name.as_str()),
                Ok(nick),
                "{said}"
            );
        }
        assert_eq!(
            staff.meant("triage").unwrap_err(),
            "there's no desk triage: they're John, Grace, Lisa"
        );
        assert_eq!(
            Staff::default().meant("john").unwrap_err(),
            "there's no desk john: your office adds desks on zirc.dev"
        );
        // Never by a role, which two desks may share (the user's choice, 1 Dec 2026).
        assert!(staff.meant("manager").is_err());
        // Its title is its one name: its own, its role's title unnamed, else its nick.
        assert_eq!(staff.coworkers[0].title(), "John");
        assert_eq!(coworker("fixer", Some("fixer"), None).title(), "Fixer");
        assert_eq!(coworker("ada", None, None).title(), "ada");
    }

    #[test]
    fn a_role_two_desks_hold_names_neither_and_a_report_goes_to_a_role() {
        let mut staff = early_office();
        staff.coworkers.push(Coworker {
            shown_name: Some("Ada".to_owned()),
            ..coworker("ada", Some("oncall"), None)
        });
        assert_eq!(
            staff.meant("On-call").unwrap_err(),
            "there's no desk On-call: they're John, Grace, Lisa, Ada"
        );
        // A nick comes before a job of the same name.
        assert_eq!(staff.meant("oncall").unwrap().name, "oncall");
        // A report goes to a job said as such, else to the desk meant, by its nick, which
        // takes it itself (desks own their signals since 3 Dec 2026), a desk with no role too.
        assert_eq!(staff.job_meant("On-call"), Ok("oncall".to_owned()));
        assert_eq!(staff.job_meant("Lisa"), Ok("lisa".to_owned()));
        staff.coworkers.push(coworker("idle", None, None));
        assert_eq!(staff.job_meant("idle"), Ok("idle".to_owned()));
        assert!(staff.job_meant("nobody").is_err());
    }

    #[test]
    fn an_unnamed_coworkers_badge_says_its_job_once() {
        // One that was a role came over with no shown name, its nick its job's.
        let fixer = coworker("fixer", Some("fixer"), None);
        assert!(!fixer.named());
        assert_eq!(fixer.badge_name(), "Fixer");
        // Shown by its job's title, whatever the case, it's as unnamed.
        let shown_fixer = Coworker {
            shown_name: Some("FIXER".to_owned()),
            ..fixer.clone()
        };
        assert!(!shown_fixer.named());
        assert_eq!(shown_fixer.badge_name(), "Fixer");
        // A job of the office's own is its title, as it's named.
        let own = coworker("docs", Some("Docs"), None);
        assert_eq!(own.badge_name(), "Docs");
        // With no job either, its nick.
        assert_eq!(coworker("ada", None, None).badge_name(), "ada");
    }

    #[test]
    fn a_named_coworkers_badge_says_its_name_alone() {
        let john = Coworker {
            shown_name: Some("John".to_owned()),
            ..coworker("fixer", Some("fixer"), None)
        };
        assert!(john.named());
        assert_eq!(john.badge_name(), "John");
        let jobless = Coworker {
            shown_name: Some("Ada".to_owned()),
            ..coworker("ada", None, None)
        };
        assert!(jobless.named());
        assert_eq!(jobless.badge_name(), "Ada");
    }

    #[test]
    fn a_badge_says_its_coworkers_handle_and_the_day_it_was_hired() {
        assert_eq!(
            badge_handle("john", Some("27 Nov")),
            "@john · joined 27 Nov"
        );
        assert_eq!(badge_handle("john", None), "@john");
        let hired: Coworker =
            serde_json::from_str(r#"{"name": "john", "hired": 1795800000}"#).unwrap();
        assert_eq!(hired.hired, Some(1_795_800_000));
        let before: Coworker = serde_json::from_str(r#"{"name": "john"}"#).unwrap();
        assert_eq!(before.hired, None);
        assert!(!serde_json::to_string(&before).unwrap().contains("hired"));
    }

    /// Add a desk preselects the first picture no desk has, and a desk says one seat unless
    /// it allows more, never writing the one (the user's choices, 1 Dec 2026).
    #[test]
    fn add_a_desk_preselects_a_free_picture_and_a_desk_has_one_seat() {
        let mut staff = Staff::default();
        assert_eq!(staff.free_picture(), crate::characters::CHARACTERS[0].0);
        let mut first = coworker("john", Some("fixer"), None);
        first.picture = Some(crate::characters::CHARACTERS[0].0.to_owned());
        staff.coworkers.push(first);
        assert_eq!(staff.free_picture(), crate::characters::CHARACTERS[1].0);
        let read: Coworker = serde_json::from_str(r#"{"name":"ada"}"#).unwrap();
        assert_eq!(read.seats, 1);
        assert!(!serde_json::to_string(&read).unwrap().contains("seats"));
    }

    #[test]
    fn a_desk_with_words_of_its_own_does_what_they_say_not_its_role() {
        let flaky = Trigger {
            said: Some("flaky".into()),
            ..serde_json::from_str("{}").unwrap()
        };
        let own = Coworker {
            brief: Some("Keeps the tests honest.".into()),
            triggers: vec![flaky.clone()],
            reports: vec![Subject::Flaky],
            ..coworker("noor", Some("fixer"), None)
        };
        let staff = Staff {
            former: Vec::new(),
            coworkers: vec![
                own,
                coworker("john", Some("fixer"), None),
                coworker("idle", None, None),
            ],
            jobs: vec![job("fixer", &[Subject::Flaky, Subject::Warning])],
        };
        let duty = |name| staff.duty(staff.coworker(name).unwrap());
        assert_eq!(duty("noor").brief, "Keeps the tests honest.");
        assert_eq!(duty("noor").triggers, [flaky]);
        // Until it has words of its own, a desk does what its role says.
        assert_eq!(duty("john").brief, "Does what fixer does.");
        assert_eq!(duty("idle").brief, NO_JOB_BRIEF);
        // Signals overlap: a flaky test may go to either; a warning, to john alone.
        let names = |desks: Vec<&Coworker>| -> Vec<String> {
            desks.iter().map(|d| d.name.clone()).collect()
        };
        assert_eq!(
            names(staff.on_report("fixer", Subject::Flaky, None)),
            ["noor", "john"]
        );
        assert_eq!(
            names(staff.on_report("fixer", Subject::Warning, None)),
            ["john"]
        );
        // A report for a desk is that desk's, whatever it takes.
        assert_eq!(
            names(staff.on_report("idle", Subject::Error, None)),
            ["idle"]
        );
        // For a kind no desk takes, the desks holding the job it was for.
        assert_eq!(
            names(staff.on_report("fixer", Subject::Error, None)),
            ["noor", "john"]
        );
    }

    #[test]
    fn a_schedule_two_desks_have_is_one_schedule() {
        let weekly: Trigger = serde_json::from_value(serde_json::json!({
            "every": "7d", "instruction": "post the notes"
        }))
        .unwrap();
        let desk = |name: &str| Coworker {
            brief: Some("Writes notes.".into()),
            triggers: vec![weekly.clone()],
            ..coworker(name, None, None)
        };
        let staff = Staff {
            former: Vec::new(),
            coworkers: vec![desk("ada"), desk("bo")],
            jobs: Vec::new(),
        };
        let schedules = staff.schedules();
        assert_eq!(schedules.len(), 1);
        assert_eq!(schedules[0].0, &weekly);
        assert_eq!(schedules[0].1.len(), 2);
    }
}
