//! Reports: how work reaches a role (step 2, the user's choices of 24 Nov 2026). Something
//! that needs a role's holder, such as a new warning in CI's logs, a flaky test or a
//! container restarting, is said once as a typed report ([`JobReport`], an
//! [`Event::Custom`] of [`KIND`] in the organisation's `#ops`), by `zirc report <role>`, by CI
//! through zirc.dev (`ops/say.sh report`), or by the alert bridge.
//!
//! The tenant's sidecar keeps work by role, kind and key ([`item_id`]), through Open,
//! Working, Waiting and Done (the user's choice, 9 Dec 2026). Identical reports add nothing;
//! changed evidence and a new desk holder wake it. Older wakes use history's cooldown
//! ([`Subject::wakes_once_for`]). The job page combines unfinished work with recent wakes
//! and replies ([`WAKES_PATH`], [`RecentWakes`]).
//!
//! Every word a wake or a card says of a report is decided here ([`JobReport::words`]), so
//! no app or script types its own.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;

use crate::Event;

/// The kind of a report's event.
pub const KIND: &str = "x-zirc/report";

/// The sidecar's account endpoint for what woke a job's holders today ([`RecentWakes`]): `GET
/// /v1/roles/<role>/wakes`.
pub const WAKES_PATH: &str = "/v1/roles/{role}/wakes";

/// How far back [`WAKES_PATH`] reads, in seconds: a day.
pub const RECENT: u64 = 24 * 60 * 60;

/// The desk page lists unfinished work and recent completions.
pub const DESK_WORK: &str = "Work and recent completions";
/// Empty desk work and recent history.
pub const NO_DESK_WORK: &str = "No unfinished work or recent completions.";

/// The job CI's and the cluster's reports go to: the fixer job, as an organisation defines it
/// on zirc.dev, taken by whichever coworker holds it for the repository a report is about
/// ([`crate::coworkers::Staff::takers`]), whatever the coworker is named. `ops/lib.sh` has a
/// copy, as a shell script can't read this.
pub const FIXER: &str = "fixer";

/// The most characters a key keeps: a warning's whole line is its key, and a key rides an
/// IRC line beside the rest.
pub const KEY_MAX: usize = 300;

/// The most characters a summary, or details, keep.
pub const SUMMARY_MAX: usize = 300;

/// The most characters a build's name keeps.
pub const BUILD_MAX: usize = 32;

/// The most characters an app's or a release's name keeps.
pub const NAME_MAX: usize = 64;

/// CI, as a reporter ([`Subject::reporter`]): it reports warnings and flaky tests, and is
/// heard by anything it says ([`crate::ci::only_cis`]).
pub const CI_REPORTER: &str = "CI";

/// What a report is about. Kinds are added here; a sidecar older than a kind doesn't read its
/// reports, as it couldn't say what they are.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
#[ts(rename = "JobReportSubject")]
pub enum Subject {
    /// A new warning or deprecation notice in CI's logs: its key is the warning's line, as
    /// `ops/lib.sh`'s `warnings` prints it.
    Warning,
    /// A test that failed, then passed when run again: its key is the test.
    Flaky,
    /// A container that restarted, or a tenant's server that stays not ready: its key is
    /// the workload, `<namespace>/<name>`.
    Container,
    /// An error a tool such as Sentry caught ([`crate::inbound`]): its key is the tool's
    /// issue.
    Error,
    /// A new issue in a tracker, GitHub's or Linear's: its key is the issue.
    Issue,
    /// An incident, `PagerDuty`'s: its key is the incident.
    Incident,
    /// A pull request opened, updated, reopened or ready for review, GitHub's, from a person:
    /// its key is the pull request, so pushes while its item is open only count, and one after
    /// its holder said it's done wakes them again (the user's choice, 28 Nov 2026).
    PullRequest,
    /// A review, or a review's comment, on a pull request, GitHub's: its key is the pull
    /// request. No ready-made job takes it, as a reviewer's own review comes back as one (the
    /// user's choice, 28 Nov 2026): a job takes it only where its admin says so.
    Review,
    /// A dependency update or advisory: a pull request Dependabot or Renovate opened, or a
    /// Dependabot alert, GitHub's. Its key is the pull request or the alert.
    Dependency,
    /// How something a repository shares stands ([`crate::state::State`]), such as its
    /// default branch broken, when a job's trigger wakes its holder for it
    /// ([`JobReport::state`]): its key is the repository and the state's name, so the same
    /// thing fine again is the same item. Nobody reports one: a job takes it by its trigger.
    State,
    /// A post from a tool zirc doesn't know ([`crate::inbound::Tool::Other`]): its key is the
    /// post's first line, so the same alert again is the same item (the user's choices, 3 Dec
    /// 2026: "New kind: Alert", "Same first line", said in `#ops` as Sentry's are).
    Alert,
}

impl Subject {
    /// Every kind a job can be given to take and a report can be sent as: all but
    /// [`Self::State`], which a trigger makes.
    pub const ALL: [Self; 10] = [
        Self::Warning,
        Self::Flaky,
        Self::Container,
        Self::Error,
        Self::Issue,
        Self::Incident,
        Self::PullRequest,
        Self::Review,
        Self::Dependency,
        Self::Alert,
    ];

    /// How it's written: `warning`, `flaky`, `container`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Warning => "warning",
            Self::Flaky => "flaky",
            Self::Container => "container",
            Self::Error => "error",
            Self::Issue => "issue",
            Self::Incident => "incident",
            Self::PullRequest => "pull-request",
            Self::Review => "review",
            Self::Dependency => "dependency",
            Self::State => "state",
            Self::Alert => "alert",
        }
    }

    /// The kind `name` is, as [`Subject::as_str`] writes it.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == name)
    }

    /// What a wake or a card calls a new one: `new warning`, `flaky test`.
    #[must_use]
    pub const fn phrase(self) -> &'static str {
        match self {
            Self::Warning => "new warning",
            Self::Flaky => "flaky test",
            Self::Container => "container",
            Self::Error => "error",
            Self::Issue => "new issue",
            Self::Incident => "incident",
            Self::PullRequest => "pull request",
            Self::Review => "review",
            Self::Dependency => "dependency update",
            Self::State => "state",
            Self::Alert => "alert",
        }
    }

    /// What a role's form and card call the kind: `a new warning`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Warning => "a new warning",
            Self::Flaky => "a flaky test",
            // Never "tenant", the code's word for an office's server (the states audit, 1 Dec 2026).
            Self::Container => "a container restarting",
            Self::Error => "an error",
            Self::Issue => "a new issue",
            Self::Incident => "an incident",
            Self::PullRequest => "a pull request",
            Self::Review => "a review on a pull request",
            Self::Dependency => "a dependency update or advisory",
            Self::State => "a state changing",
            Self::Alert => "an alert from any other tool",
        }
    }

    /// What reports it to a role by itself, with nothing to connect, as a role's card names it
    /// among the tools posting to it: `CI` for a warning or a flaky test, `Alerts` (the alert
    /// bridge) for a container; none for a kind a tool reports ([`crate::inbound::Tool`]).
    #[must_use]
    pub const fn reporter(self) -> Option<&'static str> {
        match self {
            Self::Warning | Self::Flaky | Self::State => Some(CI_REPORTER),
            Self::Container => Some("Alerts"),
            Self::Error
            | Self::Issue
            | Self::Incident
            | Self::PullRequest
            | Self::Review
            | Self::Dependency
            | Self::Alert => None,
        }
    }

    /// Every [`Subject::reporter`], once each, in [`Subject::ALL`]'s order: `CI`, `Alerts`.
    #[must_use]
    pub fn reporters() -> Vec<&'static str> {
        let mut reporters = Vec::new();
        for reporter in Self::ALL.into_iter().filter_map(Self::reporter) {
            if !reporters.contains(&reporter) {
                reporters.push(reporter);
            }
        }
        reporters
    }

    /// Who finds one, as a wake says it: its [`Subject::reporter`], `CI` or `Alerts`, and
    /// zirc for a kind reported by hand.
    #[must_use]
    pub const fn found_by(self) -> &'static str {
        match self.reporter() {
            Some(reporter) => reporter,
            None => crate::NAME,
        }
    }

    /// What a report of this kind asks of whoever reads it (the user's table, 25 Nov 2026,
    /// settled through the coordinator): an error for a tool's error or incident, a warning
    /// for a flaky test, a new warning in CI or a container, info for a new issue, and for a
    /// pull request, a review or a dependency update likewise. A
    /// report's event says it whoever sends it ([`crate::Event::level`]), and its wake's
    /// tone follows it ([`crate::woke::Woke::tone`]). A state is an error as a broken one
    /// is, though its wake says its own level ([`crate::woke::Woke::level`]).
    #[must_use]
    pub const fn level(self) -> crate::Level {
        match self {
            Self::Error | Self::Incident | Self::State => crate::Level::Error,
            Self::Warning | Self::Flaky | Self::Container | Self::Alert => crate::Level::Warn,
            Self::Issue | Self::PullRequest | Self::Review | Self::Dependency => crate::Level::Info,
        }
    }

    /// Whether a report of this kind is said in `#ops`, where the sidecar hears it: all
    /// but a new issue, which goes to its role alone and its card in the agents' room (the
    /// user: "info for issues as long as they are not posted in #ops"), and what's info as an
    /// issue is: a pull request, a review, a dependency update.
    #[must_use]
    pub const fn in_ops(self) -> bool {
        !matches!(
            self,
            Self::Issue | Self::PullRequest | Self::Review | Self::Dependency
        )
    }

    /// How long a wake for one of this kind stands, in seconds: the same thing reported again
    /// within it wakes no one, and after it wakes the holder again. A warning's two hours, as
    /// nothing is broken yet; a flaky test's, a container's or an error's half an hour; an
    /// incident's a quarter of an hour, as someone was paged; an issue's, a review's or a
    /// dependency update's a working day, as it's to be read, not fixed at once; a pull
    /// request's half a day, as its author waits on it. (The reminders' times these were.)
    #[must_use]
    pub const fn wakes_once_for(self) -> u64 {
        match self {
            Self::Warning => 2 * 60 * 60,
            Self::Flaky | Self::Container | Self::Error | Self::State | Self::Alert => 30 * 60,
            Self::Incident => 15 * 60,
            Self::Issue | Self::Review | Self::Dependency => 8 * 60 * 60,
            Self::PullRequest => 4 * 60 * 60,
        }
    }

    /// Whether a report of something at `now` wakes its job's holder again, it having last
    /// woken them for it at `last`, if it did, in seconds since the Unix epoch: once
    /// [`Subject::wakes_once_for`] has passed. One the holder said it's done with since wakes
    /// them whenever it comes, as if it never had: its waker forgets the last wake then. The
    /// office's server wakes by it, and the apps' core makes a desk's wakes by it.
    #[must_use]
    pub const fn wakes_again(self, last: Option<u64>, now: u64) -> bool {
        match last {
            Some(last) => now >= last.saturating_add(self.wakes_once_for()),
            None => true,
        }
    }
}

/// A report to a role: what an [`Event::Custom`] of [`KIND`] carries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct JobReport {
    /// The job it's for, such as `fixer`: whoever holds that job takes it
    /// ([`crate::coworkers::Staff::takers`]). Named `role` since a role was its own job.
    pub role: String,
    /// The repository it's about, by name as zirc spells it, where its sender says one: the
    /// job's holder there takes it. Without, the repository its line was said for
    /// ([`crate::Message::repo`]), or none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub repository: Option<String>,
    /// What it's about.
    pub kind: Subject,
    /// What makes it the same as an earlier one: a warning's line, a test, a workload.
    pub key: String,
    /// What it says, in a line; the key when its sender says nothing more.
    pub summary: String,
    /// Where to read more, such as the build's log.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub link: Option<String>,
    /// More of what's known, such as a container's exit code and restarts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub details: Option<String>,
    /// The CI build it was seen in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub build: Option<String>,
    /// The tool that posted it to the role's address ([`crate::inbound`]), when one did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub tool: Option<crate::inbound::Tool>,
    /// What the tool calls it, as people know it there: `#412`, `ENG-12`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reference: Option<String>,
    /// Where it happened, as the tool names it: Sentry's project (`web`), `PagerDuty`'s
    /// service. This and the three below are only what the tool's own post says
    /// ([`crate::inbound`]), each left out where it doesn't, for a card's line of where and
    /// how often.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub app: Option<String>,
    /// How many times it has happened so far, where the tool counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub count: Option<u64>,
    /// When it first happened, in unix seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub first_seen: Option<u64>,
    /// The release it happened in, as the tool writes it: `0.1.75`, `web@0.1.75`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub release: Option<String>,
}

/// Why a report can't be sent.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    /// The role isn't a role's name ([`crate::names::role_problem`] says why).
    #[error("{0}")]
    Role(String),
    /// Its key is empty.
    #[error("a report needs a key: what makes it the same as an earlier one")]
    Key,
}

impl JobReport {
    /// A report to `role` of `kind` about `key`, its summary the key.
    #[must_use]
    pub fn new(role: &str, kind: Subject, key: &str) -> Self {
        Self {
            role: role.to_owned(),
            repository: None,
            kind,
            key: key.to_owned(),
            summary: String::new(),
            link: None,
            details: None,
            build: None,
            tool: None,
            reference: None,
            app: None,
            count: None,
            first_seen: None,
            release: None,
        }
        .tidied()
    }

    /// What job `role`'s holder is woken about when `state` changes, about `repository` or
    /// the one the state names: how it stands, why, and where to read more.
    #[must_use]
    pub fn state(role: &str, state: &crate::state::State, repository: Option<&str>) -> Self {
        let repo = repository.unwrap_or_else(|| state.repo.trim_start_matches('#'));
        Self {
            repository: Some(repo.to_owned()),
            summary: crate::state::stands(&state.name, Some(state.level)),
            details: state.why.clone(),
            link: state.link.clone(),
            ..Self::new(role, Subject::State, &format!("{repo}/{}", state.name))
        }
        .tidied()
    }

    /// Itself, each field on one line and cut to its length, and its summary its key when it
    /// has none.
    #[must_use]
    pub fn tidied(self) -> Self {
        let key = crate::clip_line(&self.key, KEY_MAX);
        let summary = match crate::clip_line(&self.summary, SUMMARY_MAX) {
            summary if summary.is_empty() => crate::clip_line(&key, SUMMARY_MAX),
            summary => summary,
        };
        let some = |text: Option<String>, most: usize| {
            text.map(|text| crate::clip_line(&text, most))
                .filter(|text| !text.is_empty())
        };
        Self {
            role: self.role.trim().to_lowercase(),
            repository: some(self.repository, SUMMARY_MAX),
            kind: self.kind,
            summary,
            link: some(self.link, SUMMARY_MAX),
            details: some(self.details, SUMMARY_MAX),
            build: some(self.build, BUILD_MAX),
            tool: self.tool,
            reference: some(self.reference, BUILD_MAX),
            app: some(self.app, NAME_MAX),
            count: self.count,
            first_seen: self.first_seen,
            release: some(self.release, NAME_MAX),
            key,
        }
    }

    /// Itself tidied ([`JobReport::tidied`]), if it may be sent.
    ///
    /// # Errors
    ///
    /// When its role or key isn't one: [`Refused`].
    pub fn checked(self) -> Result<Self, Refused> {
        let report = self.tidied();
        if let Some(problem) = crate::names::role_problem(&report.role) {
            return Err(Refused::Role(problem));
        }
        if report.key.is_empty() {
            return Err(Refused::Key);
        }
        Ok(report)
    }

    /// What makes it the same as another, wherever it's worked out ([`item_id`]).
    #[must_use]
    pub fn id(&self) -> String {
        item_id(&self.role, self.kind, &self.key)
    }

    /// What a wake or a card says of it: `new warning in build 612: unused import`, or a
    /// tool's, `Sentry: TypeError in web`.
    #[must_use]
    pub fn words(&self) -> String {
        if let Some(tool) = self.tool {
            return format!("{}: {}", tool.name(), self.summary);
        }
        // A state's summary is the whole of it: `the default branch is broken`.
        if self.kind == Subject::State {
            return self.summary.clone();
        }
        let build = self
            .build
            .as_ref()
            .map(|build| format!(" in build {build}"))
            .unwrap_or_default();
        format!("{}{build}: {}", self.kind.phrase(), self.summary)
    }

    /// What a wake says it was, after who woke and why, without its id, which only the
    /// holder's own watch shows: `CI found a flaky test, //a:b · build 612` (the user's
    /// choice, 25 Nov 2026).
    #[must_use]
    pub fn found(&self) -> String {
        let build = self
            .build
            .as_ref()
            .map(|build| format!(" · build {build}"))
            .unwrap_or_default();
        format!(
            "{} found {}, {}{build}",
            self.kind.found_by(),
            self.kind.label(),
            self.summary
        )
    }

    /// Its event, whose text plain IRC clients show: its words and its id. It
    /// names no session, so it wakes no watch by itself: the sidecar wakes the holder.
    ///
    /// # Panics
    /// Never: a report always serialises.
    #[must_use]
    pub fn event(&self) -> Event {
        let link = self
            .link
            .as_ref()
            .map(|link| format!(" {link}"))
            .unwrap_or_default();
        Event::Custom {
            kind: KIND.to_owned(),
            data: serde_json::to_value(self).expect("a report serialises"),
            text: format!(
                "report to {} [{}]: {}{link}",
                self.role,
                self.id(),
                self.words()
            ),
        }
    }

    /// What its job's holder is told of it: what was reported, its id, which `zirc desk say
    /// --about` takes, and where to read more. `flaky test in build 612: //a:b [3f2a1b9c]
    /// https://ci/612`.
    #[must_use]
    pub fn told(&self) -> String {
        let link = self
            .link
            .as_ref()
            .map(|link| format!(" {link}"))
            .unwrap_or_default();
        format!("{} [{}]{link}", self.words(), self.id())
    }

    /// The report `event` says, if it's one.
    #[must_use]
    pub fn of(event: &Event) -> Option<Self> {
        match event {
            Event::Custom { kind, data, .. } if kind == KIND => {
                serde_json::from_value::<Self>(data.clone())
                    .ok()
                    .map(Self::tidied)
            }
            _ => None,
        }
    }
}

/// The id of what's reported to `role` of `kind` about `key`: eight hex digits, the same
/// wherever it's worked out, so its wakes, its card and what its holder says of it
/// (`zirc desk say --about <id>`) name the one thing without asking the sidecar.
#[must_use]
pub fn item_id(role: &str, kind: Subject, key: &str) -> String {
    let mut hash = Sha256::new();
    for part in [role, kind.as_str(), key] {
        hash.update(part.as_bytes());
        hash.update([0]);
    }
    crate::hex(&hash.finalize()[..4])
}

/// The kinds, as a reader is told them: `warning, flaky or container`.
#[must_use]
pub fn kinds_said() -> String {
    let names: Vec<&str> = Subject::ALL.iter().map(|kind| kind.as_str()).collect();
    match names.split_last() {
        Some((last, [])) => (*last).to_owned(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
        None => String::new(),
    }
}

/// Whether `kind` is a report's: it wakes no watch by itself.
#[must_use]
pub fn is_kind(kind: &str) -> bool {
    kind == KIND
}

/// A wake about something reported to a job, as its job page shows it ([`RecentWakes`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RecentWake {
    /// The shared status label for durable work; absent in older servers' history.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub status: Option<String>,
    /// What was reported's id ([`item_id`]).
    pub id: String,
    /// What was reported.
    pub report: JobReport,
    /// What the page says of it ([`JobReport::words`]), so no app words its own.
    pub words: String,
    /// The coworker woken, by name.
    pub coworker: String,
    /// When, in unix seconds.
    #[ts(type = "number")]
    pub at: u64,
    /// What the coworker said it did about it, its latest line ([`crate::incident::Outcome`]),
    /// if it said one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub said: Option<String>,
    /// Whether it said that's done.
    #[serde(default)]
    pub done: bool,
}

/// What woke a job's holders in the last day ([`RECENT`]), newest first, as the sidecar serves
/// it at [`WAKES_PATH`], read from the organisation's history.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RecentWakes {
    /// The job.
    pub role: String,
    /// The wakes.
    pub wakes: Vec<RecentWake>,
}

/// These as TypeScript, for the web app's generated file.
#[must_use]
pub fn typescript(config: &ts_rs::Config) -> Vec<String> {
    vec![
        Subject::decl(config),
        JobReport::decl(config),
        RecentWake::decl(config),
        RecentWakes::decl(config),
        format!("const DESK_WORK = {DESK_WORK:?};"),
        format!("const NO_DESK_WORK = {NO_DESK_WORK:?};"),
        format!("const ROLE_WAKES_PATH = {WAKES_PATH:?};"),
        format!(
            "const JOB_REPORT_SUBJECTS: readonly {{ id: JobReportSubject; phrase: string; label: string; reporter: string | null }}[] = [{}];",
            Subject::ALL
                .iter()
                .map(|kind| format!(
                    "{{ id: {:?}, phrase: {:?}, label: {:?}, reporter: {} }}",
                    kind.as_str(),
                    kind.phrase(),
                    kind.label(),
                    kind.reporter()
                        .map_or_else(|| "null".to_owned(), |reporter| format!("{reporter:?}"))
                ))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    ]
}

/// The kind a report's taking is said as ([`Taken`]).
pub const TAKEN_KIND: &str = "x-zirc/report-taken";

/// Which desk the office's server woke for a report: said live, out of history, in the
/// report's room each time it wakes one, and again to whoever joins, as a meeting of lines
/// is ([`crate::woke::Met`]). With more than one seated desk on a signal, which one woke is
/// the server's turn to give, so an app's card for the report follows this, never its own
/// guess.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Taken {
    /// The id of the report's line, as its message's `msgid`.
    pub line: String,
    /// The report's own id ([`JobReport::id`]).
    pub report: String,
    /// The nick of the desk woken for it.
    pub desk: String,
}

impl Taken {
    /// The taking `event` says, when it says one.
    #[must_use]
    pub fn of(event: &Event) -> Option<Self> {
        match event {
            Event::Custom { kind, data, .. } if kind == TAKEN_KIND => {
                serde_json::from_value(data.clone()).ok()
            }
            _ => None,
        }
    }

    /// Its event, whose text names the desk for plain clients.
    ///
    /// # Panics
    /// Never: it always serialises.
    #[must_use]
    pub fn event(&self) -> Event {
        Event::Custom {
            kind: TAKEN_KIND.to_owned(),
            data: serde_json::to_value(self).expect("a taking serialises"),
            text: format!("{} took {}", self.desk, self.report),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn warning() -> JobReport {
        JobReport {
            build: Some("612".into()),
            link: Some("https://ci/612".into()),
            ..JobReport::new("fixer", Subject::Warning, "warning: unused import `N`")
        }
    }

    #[test]
    fn each_kind_asks_what_the_user_said_and_an_issue_stays_out_of_ops() {
        use crate::Level;
        let levels: Vec<(Subject, Level)> = Subject::ALL
            .iter()
            .map(|kind| (*kind, kind.level()))
            .collect();
        assert_eq!(
            levels,
            [
                (Subject::Warning, Level::Warn),
                (Subject::Flaky, Level::Warn),
                (Subject::Container, Level::Warn),
                (Subject::Error, Level::Error),
                (Subject::Issue, Level::Info),
                (Subject::Incident, Level::Error),
                (Subject::PullRequest, Level::Info),
                (Subject::Review, Level::Info),
                (Subject::Dependency, Level::Info),
                (Subject::Alert, Level::Warn),
            ]
        );
        assert!(!Subject::Issue.in_ops() && Subject::Error.in_ops() && Subject::Alert.in_ops());
        assert!(!Subject::PullRequest.in_ops() && !Subject::Dependency.in_ops());
        assert_eq!(Subject::named("pull-request"), Some(Subject::PullRequest));
        // Its event says it, whoever sends it.
        let report = JobReport::new("fixer", Subject::Flaky, "//a:b");
        assert_eq!(report.event().level(), Some(Level::Warn));
    }

    #[test]
    fn a_report_says_its_kind_build_and_summary() {
        assert_eq!(
            warning().words(),
            "new warning in build 612: warning: unused import `N`"
        );
    }

    #[test]
    fn a_report_reads_back_from_its_event() {
        let report = warning();
        assert_eq!(JobReport::of(&report.event()), Some(report));
    }

    #[test]
    fn where_and_how_often_ride_a_report_only_where_its_tool_said_them() {
        let said = JobReport {
            app: Some("web".into()),
            count: Some(3),
            first_seen: Some(1_795_000_000),
            release: Some("0.1.75".into()),
            ..warning()
        };
        let data = serde_json::to_value(&said).unwrap();
        assert_eq!(data["app"], "web");
        assert_eq!(data["count"], 3);
        assert_eq!(data["first_seen"], 1_795_000_000_u64);
        assert_eq!(data["release"], "0.1.75");
        assert_eq!(JobReport::of(&said.event()), Some(said));
        let unsaid = serde_json::to_value(warning()).unwrap();
        assert!(unsaid.get("app").is_none() && unsaid.get("count").is_none());
        assert!(unsaid.get("first_seen").is_none() && unsaid.get("release").is_none());
    }

    #[test]
    fn the_same_kind_and_key_is_the_same_item_wherever_its_id_is_worked_out() {
        let id = warning().id();
        assert_eq!(id.len(), 8);
        assert_eq!(
            id,
            item_id("fixer", Subject::Warning, "warning: unused import `N`")
        );
        assert_ne!(
            id,
            item_id("fixer", Subject::Flaky, "warning: unused import `N`")
        );
        assert_ne!(
            id,
            item_id("other", Subject::Warning, "warning: unused import `N`")
        );
    }

    #[test]
    fn a_kind_this_zirc_doesnt_know_isnt_read() {
        let event = Event::Custom {
            kind: KIND.into(),
            data: serde_json::json!({"role": "fixer", "kind": "disk-full", "key": "/data", "summary": ""}),
            text: String::new(),
        };
        assert_eq!(JobReport::of(&event), None);
        assert_eq!(Subject::named("flaky"), Some(Subject::Flaky));
    }

    #[test]
    fn a_report_is_one_line_cut_short_and_needs_a_role_and_key() {
        let long = "x ".repeat(400);
        let report = JobReport::new("Fixer", Subject::Flaky, &long);
        assert_eq!(report.role, "fixer");
        assert_eq!(report.key.chars().count(), KEY_MAX);
        assert!(report.key.ends_with('…'));
        assert_eq!(
            JobReport::new("", Subject::Flaky, "a").checked(),
            Err(Refused::Role(crate::names::role_problem("").unwrap()))
        );
        assert_eq!(
            JobReport::new("fixer", Subject::Flaky, " ").checked(),
            Err(Refused::Key)
        );
    }

    #[test]
    fn the_kinds_are_said_once() {
        assert_eq!(
            kinds_said(),
            "warning, flaky, container, error, issue, incident, pull-request, review, dependency or alert"
        );
    }

    #[test]
    fn a_wake_stands_for_its_kinds_time() {
        assert_eq!(Subject::Warning.wakes_once_for(), 2 * 3600);
        assert_eq!(Subject::Flaky.wakes_once_for(), 30 * 60);
    }

    #[test]
    fn the_holder_is_told_what_it_is_and_its_id() {
        let report = warning();
        assert_eq!(
            report.told(),
            format!(
                "new warning in build 612: warning: unused import `N` [{}] https://ci/612",
                report.id()
            )
        );
    }

    #[test]
    fn a_taking_reads_back_from_its_event() {
        let taken = Taken {
            line: "m1".into(),
            report: "fixer:flaky:t".into(),
            desk: "medic".into(),
        };
        assert_eq!(Taken::of(&taken.event()), Some(taken));
        assert_eq!(
            Taken::of(&Event::Text {
                body: "medic".into()
            }),
            None
        );
    }
}
