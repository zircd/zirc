//! Tools that reach a role themselves (step 3, the user's choices of 25 Nov 2026): each role
//! has a secret webhook address ([`crate::roles::INBOUND_PATH`]), answered by the
//! organisation's own server, so what a tool posts never passes zirc.dev.
//!
//! What the known tools post ([`Tool`]: Sentry's errors, GitHub's and Linear's new issues,
//! `PagerDuty`'s incidents) becomes a typed report ([`crate::job_report`]), keyed by its
//! upstream issue, so 40 events wake the role once. Anything else arrives as a plain message
//! to the role, as it was sent ([`crate::woke::What::Webhook`]).
//!
//! zirc.dev makes each role's secret and keeps it, and gives the server its digest with the
//! roles; rotating it there stops the old one at once. The server says when it last heard
//! each tool, per role ([`Heard`], [`HEARD_PATH`]).
//!
//! Every word apps and zirc.dev show of a tool is here.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::Event;
use crate::card::{self, Card};
use crate::job_report::{JobReport, Subject};

/// The sidecar's account endpoint for when a role last heard each tool ([`Heard`]): `GET
/// /v1/roles/<role>/heard`.
pub const HEARD_PATH: &str = "/v1/roles/{role}/heard";

/// The most a tool may post at once, in bytes: a Sentry error's event, with its stack, is the
/// largest of the known tools'. More is answered 413.
pub const MAX_BODY: usize = 1024 * 1024;

/// The most characters of an unknown tool's post that reach the role.
pub const MAX_MESSAGE: usize = 2000;

/// How many posts a role takes a minute, beyond which it's answered 429.
pub const A_MINUTE: u32 = 120;

/// How a tool signs what it posts to a role's address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[ts(rename = "InboundSigns")]
pub enum Signs {
    /// With a secret of its own, which the admin pastes when connecting it: Sentry's client
    /// secret, Linear's and `PagerDuty`'s signing secrets.
    Own,
    /// With the address's own secret, which its webhook is set up with: GitHub's.
    Address,
}

impl Signs {
    /// How it's written: `own`, `address`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Own => "own",
            Self::Address => "address",
        }
    }
}

/// GitHub's event for an issue opened, reopened or closed, as its `X-GitHub-Event` header
/// names it; and so the four after it.
pub const GITHUB_ISSUES: &str = "issues";
/// A pull request opened, pushed to, reopened, made ready or closed.
pub const GITHUB_PULL_REQUEST: &str = "pull_request";
/// A review of a pull request submitted.
pub const GITHUB_REVIEW: &str = "pull_request_review";
/// A comment in a pull request's review.
pub const GITHUB_REVIEW_COMMENT: &str = "pull_request_review_comment";
/// A Dependabot alert raised, reopened, fixed or dismissed.
pub const GITHUB_ALERT: &str = "dependabot_alert";

/// The events of GitHub's a job's address takes, each by the name GitHub posts it under, which
/// the office's server reads (zirc-sidecar's inbound senders), and as GitHub's webhook settings
/// list it to tick, which zirc.dev's connect steps say.
pub const GITHUB_EVENTS: [(&str, &str); 5] = [
    (GITHUB_ISSUES, "Issues"),
    (GITHUB_PULL_REQUEST, "Pull requests"),
    (GITHUB_REVIEW, "Pull request reviews"),
    (GITHUB_REVIEW_COMMENT, "Pull request review comments"),
    (GITHUB_ALERT, "Dependabot alerts"),
];

/// A tool that posts to a role's address.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS, JsonSchema,
)]
#[serde(rename_all = "lowercase")]
#[ts(rename = "InboundTool")]
pub enum Tool {
    /// Sentry: its issue and error alerts.
    Sentry,
    /// GitHub: a repository's [`GITHUB_EVENTS`].
    Github,
    /// Linear: its Issue webhooks.
    Linear,
    /// `PagerDuty`: its v3 incident webhooks.
    Pagerduty,
    /// Any other tool: what it posts is an alert ([`Subject::Alert`]), keyed by its first line.
    Other,
}

impl Tool {
    /// Every tool, in the order zirc.dev shows them.
    pub const ALL: [Self; 5] = [
        Self::Sentry,
        Self::Github,
        Self::Linear,
        Self::Pagerduty,
        Self::Other,
    ];

    /// How it's written: `sentry`, `github`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sentry => "sentry",
            Self::Github => "github",
            Self::Linear => "linear",
            Self::Pagerduty => "pagerduty",
            Self::Other => "other",
        }
    }

    /// Whether its being heard is the organisation's, whichever role's address it posted
    /// to, so every role shows it heard once one did, a new role too (the user's choice, 26 Nov
    /// 2026: "if github is working, i want it green even for a new role"): each known tool.
    /// Any tool's post is only ever its role's, so it stays per role.
    #[must_use]
    pub const fn org_wide(self) -> bool {
        !matches!(self, Self::Other)
    }

    /// Its name, as people read it: `Sentry`, `GitHub`, `Any tool`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Sentry => "Sentry",
            Self::Github => "GitHub",
            Self::Linear => "Linear",
            Self::Pagerduty => "PagerDuty",
            Self::Other => "Any tool",
        }
    }

    /// What it sends a role, under its name on zirc.dev's "Connect a tool": `errors`.
    #[must_use]
    pub const fn sends(self) -> &'static str {
        match self {
            Self::Sentry => "errors",
            Self::Github => "issues and pull requests",
            Self::Linear => "new issues",
            Self::Pagerduty => "incidents",
            Self::Other => "alerts",
        }
    }

    /// The kinds of report what it posts becomes, the one it's mostly connected for first;
    /// an alert for a tool zirc doesn't know. A job takes from a tool of more than one only the
    /// kinds it takes (the sidecar's `inbound`), so the reviewer and upkeep can share
    /// GitHub's webhook.
    #[must_use]
    pub const fn subjects(self) -> &'static [Subject] {
        match self {
            Self::Sentry => &[Subject::Error],
            Self::Github => &[
                Subject::Issue,
                Subject::PullRequest,
                Subject::Review,
                Subject::Dependency,
            ],
            Self::Linear => &[Subject::Issue],
            Self::Pagerduty => &[Subject::Incident],
            Self::Other => &[Subject::Alert],
        }
    }

    /// How it signs its posts: with its own secret for [`crate::roles::SIGNED_BY_OWN`]'s,
    /// with the address's for GitHub, and not at all for a tool zirc doesn't know.
    #[must_use]
    pub fn signs(self) -> Option<Signs> {
        if crate::roles::SIGNED_BY_OWN.contains(&self) {
            Some(Signs::Own)
        } else if self == Self::Github {
            Some(Signs::Address)
        } else {
            None
        }
    }

    /// What a role it posts to wakes on, as its card's "Wakes on" says: `a Sentry error`.
    #[must_use]
    pub const fn wakes_on(self) -> &'static str {
        match self {
            Self::Sentry => "a Sentry error",
            Self::Github => "a GitHub issue or pull request",
            Self::Linear => "a new Linear issue",
            Self::Pagerduty => "a PagerDuty incident",
            Self::Other => "a post from any tool",
        }
    }

    /// What a job that takes `subject` from it wakes on: `a GitHub pull request`; its
    /// [`Tool::wakes_on`] for a tool that sends one kind.
    #[must_use]
    pub const fn wakes_on_for(self, subject: Subject) -> &'static str {
        match (self, subject) {
            (Self::Github, Subject::Issue) => "a new GitHub issue",
            (Self::Github, Subject::PullRequest) => "a GitHub pull request",
            (Self::Github, Subject::Review) => "a review on GitHub",
            (Self::Github, Subject::Dependency) => "a Dependabot or Renovate update",
            _ => self.wakes_on(),
        }
    }

    /// The link to what was reported, where it was: `Open in Sentry`.
    #[must_use]
    pub fn open_in(self) -> String {
        format!("Open in {}", self.name())
    }

    /// What reported something of `kind`, as a card heads it: `Sentry`, `GitHub issue #412`,
    /// `GitHub pull request #57`, `PagerDuty incident #3`, with the tool's own `reference`
    /// for it.
    #[must_use]
    pub fn source(self, kind: Subject, reference: Option<&str>) -> String {
        // Sentry's reference is its own short id, said nowhere else; an update's summary says
        // which pull request or alert it is.
        let thing = match (self, kind) {
            (Self::Github | Self::Linear | Self::Pagerduty, Subject::Issue) => Some("issue"),
            (Self::Github | Self::Linear | Self::Pagerduty, Subject::Incident) => Some("incident"),
            (
                Self::Github | Self::Linear | Self::Pagerduty,
                Subject::PullRequest | Subject::Review,
            ) => Some("pull request"),
            (Self::Sentry | Self::Other, _)
            | (
                _,
                Subject::Dependency
                | Subject::Warning
                | Subject::Flaky
                | Subject::Container
                | Subject::Error
                | Subject::State
                | Subject::Alert,
            ) => None,
        };
        match (thing, reference) {
            (Some(thing), Some(reference)) => format!("{} {thing} {reference}", self.name()),
            _ => self.name().to_owned(),
        }
    }

    /// The tool `name` is, as [`Tool::as_str`] writes it.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.as_str() == name)
    }
}

/// When a role last heard a tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "InboundHeardTool", optional_fields)]
pub struct HeardTool {
    /// The tool.
    pub tool: Tool,
    /// When it last posted, a test aside, in unix seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number")]
    pub last: Option<u64>,
    /// When it last posted a test, which wakes no one: GitHub's ping, `PagerDuty`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number")]
    pub last_test: Option<u64>,
    /// How many times it posted today, UTC, tests aside.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub today: u32,
    /// The day [`HeardTool::today`] counts, in days since 1970, UTC.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    #[ts(type = "number")]
    pub day: u64,
    /// What zirc.dev's Connect a tool says of it, as the server answers ([`HeardTool::as_of`]):
    /// its words around the time it was last heard, which the page says as its reader reads
    /// times.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<HeardSaid>,
    /// Whether it was heard lately, as the server answers ([`HeardTool::as_of`]), by a post or
    /// a test: at any role's address for a tool heard org-wide ([`Tool::org_wide`]), else at
    /// this role's. None from a server older than it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard: Option<HeardState>,
    /// Its last post, where the server refused it and has heard none from it since: when and
    /// why, never a word it sent. None from a server older than it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<HeardRefused>,
    /// When it last reported something no desk takes, in unix seconds, where nothing it
    /// reported since woke one (the user's choice, 8 Dec 2026: a tool with no desk says so on
    /// its own row). None from a server older than it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number")]
    pub no_desk: Option<u64>,
}

/// A tool's post the server refused, at the role's address with its secret right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "InboundHeardRefused")]
pub struct HeardRefused {
    /// When, in unix seconds.
    #[ts(type = "number")]
    pub at: u64,
    /// Why.
    pub why: Refusal,
}

/// Why the server refused a tool's post.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[ts(rename = "InboundRefusal")]
pub enum Refusal {
    /// Signed with another secret than the server has for it, or unsigned where it has one.
    Signature,
    /// Not what its tool sends.
    Unreadable,
}

impl Refusal {
    /// Why, and what to do about it, after "Refused a post from `tool`" and when: `: its
    /// secret doesn't match. Clear the webhook's Secret in GitHub.`
    #[must_use]
    pub fn words(self, tool: Tool) -> String {
        let name = tool.name();
        match (self, tool.signs()) {
            (Self::Signature, Some(Signs::Address)) => {
                format!(": its secret doesn't match. Clear the webhook's Secret in {name}.")
            }
            (Self::Signature, _) => {
                format!(": its signing secret doesn't match. Paste {name}'s again.")
            }
            (Self::Unreadable, _) => ": your server couldn't read it.".to_owned(),
        }
    }
}

/// What Connect a tool says of a tool heard: `lead`, then when (`at`, as the page says a time),
/// then `tail`: "✓ Heard from Sentry" · 1 min ago · " · 3 today"; "✓ Heard a test from Sentry"
/// · 1 min ago · ". oncall wasn't woken by it.".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "InboundHeardSaid")]
pub struct HeardSaid {
    /// Before the time.
    pub lead: String,
    /// The time, in unix seconds.
    #[ts(type = "number")]
    pub at: u64,
    /// After the time.
    pub tail: String,
}

/// How long a sender counts as heard after it last posted, in seconds: three days (the user's
/// choice, 26 Nov 2026), after which its dot fades, so a one-off test, or a tool or CI no
/// longer connected, doesn't stay green.
pub const HEARD_FOR: u64 = 3 * 86_400;

/// Whether a sender was heard lately: a tool at a role's address, or what reports to roles by
/// itself ([`HeardReporter`]), as zirc.dev's Roles tab, a role's own page and Connect a tool
/// show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[ts(rename = "InboundHeardState")]
pub enum HeardState {
    /// Within [`HEARD_FOR`].
    Heard,
    /// Once, but not within [`HEARD_FOR`].
    Quiet,
    /// Never.
    Never,
}

impl HeardState {
    /// Every state.
    pub const ALL: [Self; 3] = [Self::Heard, Self::Quiet, Self::Never];

    /// A sender last heard at `last` (unix seconds), at `now`.
    #[must_use]
    pub fn of(last: Option<u64>, now: u64) -> Self {
        match last {
            None => Self::Never,
            Some(last) if now.saturating_sub(last) < HEARD_FOR => Self::Heard,
            Some(_) => Self::Quiet,
        }
    }

    /// How it's written: `heard`, `quiet`, `never`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Heard => "heard",
            Self::Quiet => "quiet",
            Self::Never => "never",
        }
    }

    /// It in a word after the sender's name: `heard`, `not heard lately`, `not heard yet`.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Heard => "heard",
            Self::Quiet => "not heard lately",
            Self::Never => "not heard yet",
        }
    }
}

/// When the organisation's server last heard something that reports to roles by itself
/// ([`Subject::reporter`]: CI, the alert bridge), which is connected once for the whole
/// organisation, so every role that takes its kinds shows the same: as the server answers
/// zirc.dev ([`crate::roles::StandingShown::reporters`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "InboundHeardReporter", optional_fields)]
pub struct HeardReporter {
    /// It, as [`Subject::reporter`] names it: `CI`, `Alerts`.
    pub reporter: String,
    /// When it last said anything, in unix seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number")]
    pub last: Option<u64>,
    /// Whether that's lately.
    pub heard: HeardState,
}

impl HeardReporter {
    /// `reporter`, last heard at `last`, at `now`.
    #[must_use]
    pub fn new(reporter: &str, last: Option<u64>, now: u64) -> Self {
        Self {
            reporter: reporter.to_owned(),
            last,
            heard: HeardState::of(last, now),
        }
    }
}

impl HeardTool {
    /// `tool`, not heard yet.
    #[must_use]
    pub const fn new(tool: Tool) -> Self {
        Self {
            tool,
            last: None,
            last_test: None,
            today: 0,
            day: 0,
            said: None,
            heard: None,
            refused: None,
            no_desk: None,
        }
    }

    /// It, whose post just heard, at `now` (unix seconds), was a report: one a desk took, or
    /// one no desk takes. Whether that began a stretch of reports no desk takes, the first
    /// since one was taken: what the office's owners are told of, once a stretch
    /// ([`no_desk_told`]).
    pub const fn reported(&mut self, now: u64, taken: bool) -> bool {
        let began = !taken && self.no_desk.is_none();
        self.no_desk = if taken { None } else { Some(now) };
        began
    }

    /// It as the server answers at `now` (unix seconds) for role `role`: today's count only
    /// while it's today's, whether it was heard lately ([`HeardState`]), and what Connect a
    /// tool says of it. What it heard last says it: a test, which woke no one, or a post, with
    /// today's count; "Last heard" once that's past [`HEARD_FOR`]. A post refused since says
    /// that instead, and why ([`Refusal::words`]).
    #[must_use]
    pub fn as_of(&self, role: &str, now: u64) -> Self {
        let today = if self.day == now / 86_400 {
            self.today
        } else {
            0
        };
        let name = self.tool.name();
        let heard = HeardState::of(self.last.max(self.last_test), now);
        let lead = if heard == HeardState::Heard {
            "✓ Heard"
        } else {
            "Last heard"
        };
        let said = match (self.refused, self.last, self.last_test) {
            (Some(refused), _, _) => Some(HeardSaid {
                lead: format!("Refused a post from {name}"),
                at: refused.at,
                tail: refused.why.words(self.tool),
            }),
            (None, last, Some(test)) if last.is_none_or(|last| test >= last) => Some(HeardSaid {
                lead: format!("{lead} a test from {name}"),
                at: test,
                tail: format!(". {role} wasn't woken by it."),
            }),
            (None, Some(last), _) => Some(HeardSaid {
                lead: format!("{lead} from {name}"),
                at: last,
                tail: if today > 0 {
                    format!(" · {today} today")
                } else {
                    String::new()
                },
            }),
            _ => None,
        };
        Self {
            today,
            said,
            heard: Some(heard),
            ..self.clone()
        }
    }

    /// It, having refused a post at `now` (unix seconds) for `why`.
    pub const fn refused(&mut self, now: u64, why: Refusal) {
        self.refused = Some(HeardRefused { at: now, why });
    }

    /// It, having heard a post at `now` (unix seconds), a test or not: what was refused before
    /// it is past.
    pub fn heard(&mut self, now: u64, test: bool) {
        self.refused = None;
        if test {
            self.last_test = Some(now);
            return;
        }
        let day = now / 86_400;
        if self.day != day {
            self.day = day;
            self.today = 0;
        }
        self.today = self.today.saturating_add(1);
        self.last = Some(now);
    }
}

/// Which tools a role has heard from and when, as the server answers at [`HEARD_PATH`]: one
/// for each tool heard, at its address or, for one heard org-wide ([`Tool::org_wide`]), at any
/// role's (then with no times of its own, nor [`HeardTool::said`]), in [`Tool::ALL`]'s order.
/// A tool never heard isn't listed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "InboundHeard")]
pub struct Heard {
    /// The role.
    pub role: String,
    /// The tools.
    pub tools: Vec<HeardTool>,
}

/// What a post from a tool zirc doesn't know is: `A webhook from an unknown tool`.
pub const WEBHOOK_FROM: &str = "A webhook from an unknown tool";

/// What a wake says of a post from a tool zirc doesn't know, which began `excerpt`.
#[must_use]
pub fn webhook_words(excerpt: &str) -> String {
    format!("{WEBHOOK_FROM}, as it was sent: “{excerpt}”")
}

/// What a role's card in the agents' room heads a tool's report with: `Sentry · woke
/// on-call`, `GitHub issue #412 · desk empty`.
#[must_use]
pub fn card_head(report: &JobReport, held: bool) -> String {
    let source = report
        .tool
        .unwrap_or(Tool::Other)
        .source(report.kind, report.reference.as_deref());
    if held {
        format!("{source} · woke {}", report.role)
    } else {
        format!("{source} · {}", crate::desk::DESK_EMPTY)
    }
}

/// What a vacant role's card labels the command that sits a session at its desk with.
pub const TAKE_IT: &str = "Take the desk";

/// The card a role's nick says in the agents' room when a tool's `report` wakes it, or
/// waits for its next holder: what was reported, by which tool, and where to open it.
#[must_use]
pub fn card(report: &JobReport, held: bool) -> Card {
    let tool = report.tool.unwrap_or(Tool::Other);
    let mut note = vec![card_head(report, held)];
    note.extend(report.details.clone());
    let mut fields = Vec::new();
    if !held {
        note.push(format!(
            "waiting for whoever sits at {}'s desk",
            report.role
        ));
        fields.push(card::Field {
            label: TAKE_IT.to_owned(),
            value: format!("`{} {}`", crate::desk::TAKE_COMMAND, report.role),
        });
    }
    let links = report
        .link
        .iter()
        .filter(|link| link.starts_with("https://"))
        .map(|link| card::Link {
            label: tool.open_in(),
            url: link.clone(),
        })
        .collect();
    Card {
        id: format!("report/{}", report.id()),
        title: crate::clip_line(&report.summary, 80),
        // Its title as the tool said it: a state's word after it ("failed") would misread.
        state: card::State::Info,
        about: None,
        fields,
        links,
        actions: Vec::new(),
        steps: Vec::new(),
        note: Some(crate::clip_line(&note.join(" · "), card::MAX_NOTE)),
        image: None,
    }
}

/// The event a role's nick says its card with ([`card`]): a report's, whose text says it for
/// plain clients, so it wakes no watch, and the sidecar takes it for no report, as it reads
/// only `#ops`'s.
///
/// # Panics
/// Never: a report and a card always serialise.
#[must_use]
pub fn card_event(report: &JobReport, held: bool) -> Event {
    let mut data = serde_json::to_value(report).expect("a report serialises");
    data[card::KEY] = serde_json::to_value(card(report, held)).expect("a card serialises");
    Event::Custom {
        kind: crate::job_report::KIND.to_owned(),
        data,
        text: format!("{}: {}", card_head(report, held), report.summary),
    }
}

/// These as TypeScript, for the web app's generated file.
#[must_use]
pub fn typescript(config: &ts_rs::Config) -> Vec<String> {
    vec![
        Tool::decl(config),
        Signs::decl(config),
        HeardTool::decl(config),
        HeardSaid::decl(config),
        HeardRefused::decl(config),
        Refusal::decl(config),
        HeardState::decl(config),
        HeardReporter::decl(config),
        Heard::decl(config),
        format!("const INBOUND_HEARD_PATH = {HEARD_PATH:?};"),
        format!(
            "const GITHUB_EVENT_LABELS: readonly string[] = {:?};",
            GITHUB_EVENTS.map(|(_, label)| label)
        ),
        format!(
            "const INBOUND_HEARD_WORDS: Record<InboundHeardState, string> = {{ {} }};",
            HeardState::ALL
                .iter()
                .map(|state| format!("{}: {:?}", state.as_str(), state.words()))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        format!(
            "const INBOUND_TOOLS: readonly {{ id: InboundTool; name: string; sends: string; wakesOn: string; openIn: string; subjects: readonly JobReportSubject[]; wakesOnFor: Partial<Record<JobReportSubject, string>>; signs: InboundSigns | null }}[] = [{}];",
            Tool::ALL
                .iter()
                .map(|tool| format!(
                    "{{ id: {:?}, name: {:?}, sends: {:?}, wakesOn: {:?}, openIn: {:?}, subjects: [{}], wakesOnFor: {{ {} }}, signs: {} }}",
                    tool.as_str(),
                    tool.name(),
                    tool.sends(),
                    tool.wakes_on(),
                    tool.open_in(),
                    tool.subjects()
                        .iter()
                        .map(|s| format!("{:?}", s.as_str()))
                        .collect::<Vec<_>>()
                        .join(", "),
                    tool.subjects()
                        .iter()
                        .map(|s| format!("{:?}: {:?}", s.as_str(), tool.wakes_on_for(*s)))
                        .collect::<Vec<_>>()
                        .join(", "),
                    tool.signs().map_or_else(|| "null".to_owned(), |s| format!("{:?}", s.as_str()))
                ))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    ]
}

/// What zirc's own account ([`crate::names::SYSTEM`]) tells the office's owners when `tool`
/// begins reporting what no desk takes (the user's choices, 9 Dec 2026: once a stretch
/// ([`HeardTool::reported`]), to the owners, naming the tool with a link): `office` is where
/// the office's pages are on zirc.dev ([`crate::coworkers::Given::office`]), whose Integrations
/// page picks the desks it wakes. Without it, the page is named alone.
#[must_use]
pub fn no_desk_told(tool: Tool, office: Option<&str>) -> String {
    let page = crate::profile::OFFICE_PAGES
        .iter()
        .find(|page| page.id == crate::profile::INTEGRATIONS);
    // A tool it doesn't know is "A tool": its name, "Any tool", would say every tool did.
    let who = if tool == Tool::Other {
        "A tool"
    } else {
        tool.name()
    };
    let said = format!("{who} sent a report and no desk wakes for it, so nobody heard.");
    match (page, office) {
        (Some(page), Some(office)) => format!(
            "{said} Pick a desk for it on {}: {}{}",
            page.title,
            office.trim_end_matches('/'),
            page.path
        ),
        (Some(page), None) => format!(
            "{said} Pick a desk for it on {}, in your office's menu.",
            page.title
        ),
        (None, _) => said,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sentry() -> JobReport {
        JobReport {
            tool: Some(Tool::Sentry),
            summary: "TypeError in web, reading 'slug' of undefined".into(),
            details: Some("web/src/app/orgs/[slug]/page.tsx:41".into()),
            link: Some("https://zirc.sentry.io/issues/7/".into()),
            ..JobReport::new("oncall", Subject::Error, "sentry:7")
        }
    }

    #[test]
    fn a_tools_wake_names_the_tool() {
        let woke = crate::woke::Woke::reported(&sentry());
        assert_eq!(woke.tone(), crate::woke::Tone::Failed);
        assert_eq!(
            woke.words(None),
            "Sentry: TypeError in web, reading 'slug' of undefined"
        );
    }

    #[test]
    fn an_unknown_tools_post_is_said_as_it_was_sent() {
        let woke = crate::woke::Woke::webhook("backup job nightly-db\nfinished with warnings");
        assert_eq!(woke.tone(), crate::woke::Tone::Person);
        assert_eq!(
            woke.words(None),
            "A webhook from an unknown tool, as it was sent: “backup job nightly-db finished with warnings”"
        );
        let back = crate::woke::Woke::of(&woke.event()).unwrap();
        assert_eq!(back, woke);
    }

    #[test]
    fn a_card_names_the_tool_and_opens_it_there() {
        let held = card(&sentry(), true);
        held.validate().unwrap();
        assert_eq!(held.title, "TypeError in web, reading 'slug' of undefined");
        assert_eq!(
            held.note.as_deref(),
            Some("Sentry · woke oncall · web/src/app/orgs/[slug]/page.tsx:41")
        );
        assert_eq!(held.links[0].label, "Open in Sentry");
        let issue = JobReport {
            tool: Some(Tool::Github),
            reference: Some("#412".into()),
            summary: "Reconnect drops history on iPad after sleep".into(),
            details: Some("opened by a customer".into()),
            ..JobReport::new("triage", Subject::Issue, "github:zircd/monorepo#412")
        };
        let vacant = card(&issue, false);
        vacant.validate().unwrap();
        assert_eq!(
            vacant.note.as_deref(),
            Some(
                "GitHub issue #412 · desk empty · opened by a customer · waiting for whoever sits at triage's desk"
            )
        );
        assert!(vacant.links.is_empty());
        assert_eq!(vacant.fields[0].value, "`zirc desk take triage`");
        // The card's event reads back as its report, and isn't a wake.
        let event = card_event(&issue, false);
        assert_eq!(JobReport::of(&event), Some(issue));
    }

    #[test]
    fn a_tool_is_counted_by_the_day_and_a_test_apart() {
        let mut heard = HeardTool::new(Tool::Sentry);
        heard.heard(86_400 + 5, false);
        heard.heard(86_400 + 6, false);
        heard.heard(86_400 + 7, true);
        assert_eq!(
            (heard.today, heard.last, heard.last_test),
            (2, Some(86_406), Some(86_407))
        );
        heard.heard(2 * 86_400, false);
        assert_eq!(heard.today, 1);
    }

    #[test]
    fn connect_a_tool_says_what_it_heard_last_and_todays_count_only_today() {
        let mut heard = HeardTool::new(Tool::Sentry);
        heard.heard(86_400 + 5, false);
        heard.heard(86_400 + 6, false);
        let said = heard.as_of("oncall", 86_400 + 60).said.unwrap();
        assert_eq!(
            (said.lead.as_str(), said.at, said.tail.as_str()),
            ("✓ Heard from Sentry", 86_406, " · 2 today")
        );
        let tomorrow = heard.as_of("oncall", 2 * 86_400);
        assert_eq!(
            (tomorrow.today, tomorrow.said.unwrap().tail),
            (0, String::new())
        );
        heard.heard(86_400 + 70, true);
        let said = heard.as_of("oncall", 86_400 + 80).said.unwrap();
        assert_eq!(
            (said.lead.as_str(), said.tail.as_str()),
            ("✓ Heard a test from Sentry", ". oncall wasn't woken by it.")
        );
        assert_eq!(HeardTool::new(Tool::Linear).as_of("oncall", 0).said, None);
    }

    #[test]
    fn a_sender_heard_fades_after_three_days_and_says_so() {
        assert_eq!(HeardState::of(None, 10), HeardState::Never);
        assert_eq!(
            HeardState::of(Some(10), 10 + HEARD_FOR - 1),
            HeardState::Heard
        );
        assert_eq!(HeardState::of(Some(10), 10 + HEARD_FOR), HeardState::Quiet);
        let mut heard = HeardTool::new(Tool::Github);
        heard.heard(1_000, true);
        assert_eq!(heard.as_of("oncall", 1_060).heard, Some(HeardState::Heard));
        let later = heard.as_of("oncall", 1_000 + HEARD_FOR);
        assert_eq!(later.heard, Some(HeardState::Quiet));
        assert_eq!(later.said.unwrap().lead, "Last heard a test from GitHub");
        assert_eq!(
            HeardTool::new(Tool::Linear).as_of("oncall", 0).heard,
            Some(HeardState::Never)
        );
        let ci = HeardReporter::new("CI", Some(5), 5 + HEARD_FOR);
        assert_eq!(
            (ci.heard, ci.heard.words()),
            (HeardState::Quiet, "not heard lately")
        );
    }

    #[test]
    fn a_post_refused_is_said_with_what_to_do_until_one_is_heard() {
        let mut github = HeardTool::new(Tool::Github);
        github.heard(100, true);
        github.refused(200, Refusal::Signature);
        let shown = github.as_of("oncall", 260);
        let said = shown.said.unwrap();
        assert_eq!(said.lead, "Refused a post from GitHub");
        assert_eq!(said.at, 200);
        assert_eq!(
            said.tail,
            ": its secret doesn't match. Clear the webhook's Secret in GitHub."
        );
        assert_eq!(shown.heard, Some(HeardState::Heard));
        github.heard(300, true);
        assert_eq!(github.refused, None);
        assert_eq!(
            github.as_of("oncall", 360).said.unwrap().lead,
            "✓ Heard a test from GitHub"
        );
        assert_eq!(
            Refusal::Signature.words(Tool::Linear),
            ": its signing secret doesn't match. Paste Linear's again."
        );
    }

    #[test]
    fn every_tool_says_itself_once() {
        for tool in Tool::ALL {
            assert_eq!(Tool::named(tool.as_str()), Some(tool));
        }
        assert_eq!(
            Tool::Pagerduty.source(Subject::Incident, Some("#3")),
            "PagerDuty incident #3"
        );
        assert_eq!(Tool::Sentry.source(Subject::Error, Some("WEB-7")), "Sentry");
        assert_eq!(
            Tool::Github.source(Subject::PullRequest, Some("#57")),
            "GitHub pull request #57"
        );
        assert_eq!(
            Tool::Github.source(Subject::Issue, Some("#412")),
            "GitHub issue #412"
        );
        assert_eq!(
            Tool::Github.source(Subject::Dependency, Some("#58")),
            "GitHub"
        );
        assert_eq!(
            Tool::Github.wakes_on_for(Subject::PullRequest),
            "a GitHub pull request"
        );
        assert_eq!(Tool::Sentry.wakes_on_for(Subject::Error), "a Sentry error");
    }

    #[test]
    fn reports_no_desk_takes_begin_a_stretch_once_until_one_is_taken() {
        let mut heard = HeardTool::new(Tool::Github);
        assert!(heard.reported(10, false));
        assert!(!heard.reported(20, false));
        assert!(!heard.reported(30, true));
        assert!(heard.reported(40, false));
    }

    #[test]
    fn the_owners_are_told_the_tool_and_where_to_pick_its_desk() {
        let page = crate::profile::OFFICE_PAGES
            .iter()
            .find(|page| page.id == crate::profile::INTEGRATIONS)
            .unwrap();
        let told = no_desk_told(Tool::Github, Some("https://zirc.dev/office/acme/"));
        assert!(told.starts_with(Tool::Github.name()), "{told}");
        assert!(
            told.ends_with(&format!(": https://zirc.dev/office/acme{}", page.path)),
            "{told}"
        );
        // A tool it doesn't know is one tool, never "any".
        assert!(
            no_desk_told(Tool::Other, None).starts_with("A tool sent"),
            "{}",
            no_desk_told(Tool::Other, None)
        );
        // From a zirc.dev that doesn't say where the office is: the page by its name alone.
        let unlinked = no_desk_told(Tool::Github, None);
        assert!(
            unlinked.contains(page.title) && !unlinked.contains("https://"),
            "{unlinked}"
        );
    }
}
