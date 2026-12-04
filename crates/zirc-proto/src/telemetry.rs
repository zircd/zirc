//! The analytics events zirc's apps and servers send to `PostHog`, declared once. The
//! TypeScript types the website sends them with are generated from these (`bazel run
//! //crates/zirc-core:generated_types`, into `generated/telemetry`), so a client can
//! only send what's declared here, and adding a property is a visible change to this file:
//! it's also the privacy review.
//!
//! Nothing here may carry what people say or who or where they are: no message text, nicks,
//! account, channel or repository names, paths, hostnames or IP addresses. Organisations
//! and accounts appear only by their opaque ids. (`PostHog` itself sees the address events
//! are sent from.)
//!
//! An event serializes as `PostHog` takes it, `{"event": "command_run", "properties": {…}}`.
//! The apps add their [`Context`] to every event's properties.

use std::collections::BTreeMap;

use crate::login::LoginKind;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Which of zirc's programs sent an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "TelemetryClient")]
#[serde(rename_all = "snake_case")]
pub enum Client {
    /// The `zirc` command line.
    Cli,
    /// The per-machine daemon.
    Zircd,
    /// zirc for Mac.
    Desktop,
    /// The Android app.
    Android,
    /// The iOS app.
    Ios,
    /// The website and web client.
    Web,
}

/// The operating system an app runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "TelemetryOs")]
#[serde(rename_all = "snake_case")]
pub enum Os {
    /// macOS.
    Macos,
    /// Linux.
    Linux,
    /// Windows.
    Windows,
    /// Android.
    Android,
    /// iOS.
    Ios,
    /// Anything else.
    Other,
}

impl Os {
    /// The one this program was built for.
    #[must_use]
    pub fn current() -> Self {
        match std::env::consts::OS {
            "macos" => Self::Macos,
            "linux" => Self::Linux,
            "windows" => Self::Windows,
            "android" => Self::Android,
            "ios" => Self::Ios,
            _ => Self::Other,
        }
    }
}

/// What every app event says about the app that sent it, among its properties.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "TelemetryContext")]
pub struct Context {
    /// The app.
    pub client: Client,
    /// Its version, such as `0.1.14`.
    pub version: String,
    /// The operating system it runs on.
    pub os: Os,
    /// Whether it's a development build, a test's or a developer's, rather than a release:
    /// the dashboards leave these out.
    pub dev: bool,
    /// Whether it's an install of zirc's own CI, tests or team, marked so with
    /// `ZIRC_TELEMETRY_INTERNAL=1`: the dashboards leave these out too.
    #[serde(default)]
    pub internal: bool,
    /// The install's random id, added as its events are sent: the same as `distinct_id`
    /// until the install is linked to an account, and what tells one install of an account
    /// from another's after.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub install: Option<String>,
}

/// An analytics event. App events are sent with the install's random id as `distinct_id`,
/// or the account's opaque id once the install is linked to it; server events say which id
/// they're sent with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "TelemetryEvent")]
#[serde(tag = "event", content = "properties", rename_all = "snake_case")]
pub enum Event {
    /// An app started: the TUI, the desktop or a phone app opened, or zircd started.
    AppOpened(AppOpened),
    /// A `zirc` command ran. Sent by zirc before 0.1.76, one for every command; since then
    /// commands are counted where they run and sent as [`Event::CommandsDaily`]. Declared
    /// still, so the dashboards can chart the ones sent then.
    CommandRun(CommandRun),
    /// The `zirc` commands an install ran in a day, counted where they ran and sent once
    /// the day is over. No day without a command has one.
    CommandsDaily(CommandsDaily),
    /// Someone used one of the apps' features.
    FeatureUsed(FeatureUsed),
    /// Connecting to the server failed, the first time since it last worked.
    ConnectionFailed(ConnectionFailed),
    /// A newer release was found.
    UpdateOffered(UpdateOffered),
    /// A newer release was installed.
    UpdateInstalled(UpdateInstalled),
    /// The controller's daily summary of an organisation, sent with `organisation:<its id>`
    /// as `distinct_id`, the organisation as its group, and no person profile.
    OrgDaily(OrgDaily),
    /// Someone signed up on zirc.dev, sent by the server with the new account's opaque id as
    /// `distinct_id`.
    SignedUp(SignedUp),
    /// An organisation was created, sent by zirc.dev's server with its creator's account's
    /// opaque id as `distinct_id`, and the organisation as its group, whose properties say how
    /// its creator first came to zirc.dev: the referring site's domain and the campaign tags.
    OrganisationCreated(OrganisationCreated),
    /// An organisation's trial started, sent by zirc.dev's server as
    /// [`Event::OrganisationCreated`] is.
    TrialStarted(TrialStarted),
    /// The first message was posted in an organisation, sent by the controller as
    /// [`Event::OrgDaily`] is, at the time it was posted.
    FirstMessage(FirstMessage),
    /// Someone was invited to an organisation, sent by zirc.dev's server with the inviter's
    /// account's opaque id as `distinct_id`, and the organisation as its group.
    InviteSent(InviteSent),
    /// Someone joined an organisation by accepting an invite, sent by zirc.dev's server as
    /// [`Event::InviteSent`] is, for the account that joined.
    MemberJoined(MemberJoined),
    /// An agent said what it's about to change, with `zirc intend`: sent by zircd, with its
    /// organisation as its group.
    IntentPosted(IntentPosted),
    /// zircd told an agent that someone else is changing the files it's changing.
    OverlapNotified(OverlapNotified),
    /// zircd told an agent that someone's push changes the same lines it's changing.
    ConflictAheadNotified(ConflictAheadNotified),
    /// An organisation's owner opened Stripe's checkout to subscribe, sent by zirc.dev's
    /// server as [`Event::InviteSent`] is.
    CheckoutOpened(Billing),
    /// An organisation subscribed, sent from Stripe's webhook by zirc.dev's server with
    /// `organisation:<its id>` as `distinct_id`, the organisation as its group.
    SubscriptionStarted(Billing),
    /// An organisation's subscription ended, sent as [`Event::SubscriptionStarted`] is.
    SubscriptionCancelled(Billing),
    /// A login began: `zirc login`, or a person's app signing in, asked zirc.dev for a code.
    /// Sent by zirc.dev's server with `login:<a hash of the login's id>` as `distinct_id` (the
    /// id itself is the client's secret), and no person profile, so it and its
    /// [`Event::LoginEnded`] are one funnel.
    LoginStarted(LoginStarted),
    /// A login ended: let in, turned down, or left until it expired, sent as
    /// [`Event::LoginStarted`] is, at the time it ended.
    LoginEnded(LoginEnded),
    /// How an organisation's agents and people got on in a day, from its server's activity
    /// store, as its Insights page works it out: sent once a day by zirc.dev's server as
    /// [`Event::OrgDaily`] is (`organisation:<its id>`, its group, no person profile), at the
    /// day's start. Not for zirc's own organisations, nor tests'.
    OrgInsightsDaily(OrgInsightsDaily),
}

/// [`Event::AppOpened`]: the app is in the [`Context`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct AppOpened {}

/// [`Event::CommandRun`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct CommandRun {
    /// The command's name only, such as `watch` or `repo add`: never its arguments.
    pub command: String,
    /// Whether it ran with `--session`, as an agent's commands do.
    pub agent: bool,
}

/// The environment variable a script that runs `zirc` sets to `script`, [`Caller::Script`]'s
/// name, so its commands are counted as a script's and never as a person's or an agent's.
/// Shell can't read it from here, so `tools/bazel` and `ops/lib.sh` keep a copy each, which
/// `//ops:zirc_caller_test` compares with this.
pub const CALLER_ENV: &str = "ZIRC_CALLER";

/// Who ran a `zirc` command, as far as the command can tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "TelemetryCaller")]
#[serde(rename_all = "snake_case")]
pub enum Caller {
    /// Someone at a terminal.
    Person,
    /// An agent's session: the command had `--session`.
    Agent,
    /// A script or another program: it said so ([`CALLER_ENV`]), or the command had neither
    /// `--session` nor a terminal.
    Script,
}

impl Caller {
    /// Every caller, in the order [`CommandCounts`] counts them.
    pub const ALL: [Self; 3] = [Self::Person, Self::Agent, Self::Script];

    /// Its name, as events say it and as [`CommandCounts`] names its count: what a script
    /// sets [`CALLER_ENV`] to, for [`Caller::Script`].
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Agent => "agent",
            Self::Script => "script",
        }
    }

    /// The caller called `name`, if one is.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|caller| caller.name() == name)
    }

    /// Who ran a command: `said` is [`CALLER_ENV`]'s value, if it's set, `session` whether
    /// the command had `--session`, and `terminal` whether someone is at its terminal. A
    /// script that says it's one is one, whatever it passes: `tools/bazel` leases for a
    /// session, at a person's terminal.
    #[must_use]
    pub fn of(said: Option<&str>, session: bool, terminal: bool) -> Self {
        if said.is_some_and(|said| said.trim().eq_ignore_ascii_case(Self::Script.name())) {
            Self::Script
        } else if session {
            Self::Agent
        } else if terminal {
            Self::Person
        } else {
            Self::Script
        }
    }
}

/// How often one command ran in a day, by who ran it, for [`CommandsDaily`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "TelemetryCommandCounts")]
pub struct CommandCounts {
    /// Times a person ran it ([`Caller::Person`]).
    pub person: u32,
    /// Times an agent's session ran it ([`Caller::Agent`]).
    pub agent: u32,
    /// Times a script ran it ([`Caller::Script`]).
    pub script: u32,
}

impl CommandCounts {
    /// Counts one more run by `caller`.
    pub fn add(&mut self, caller: Caller) {
        let count = match caller {
            Caller::Person => &mut self.person,
            Caller::Agent => &mut self.agent,
            Caller::Script => &mut self.script,
        };
        *count = count.saturating_add(1);
    }
}

/// [`Event::CommandsDaily`]: counts only, never a command's arguments, paths or session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct CommandsDaily {
    /// The day counted, `YYYY-MM-DD` in UTC, which is also the day of the event's time.
    pub day: String,
    /// Each command that ran that day, by its name only, such as `watch` or `repo add`.
    pub commands: BTreeMap<String, CommandCounts>,
}

/// A feature of the apps, for [`Event::FeatureUsed`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Feature {
    /// A direct message, to one person or a group.
    Dm,
    /// A reaction to a message.
    Reaction,
    /// A file shared in a conversation.
    File,
    /// A search of the conversations.
    Search,
    /// A direct message with an agent session.
    AgentDm,
    /// Joining a channel or topic.
    TopicJoin,
}

/// [`Event::FeatureUsed`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct FeatureUsed {
    /// Which.
    pub feature: Feature,
}

/// Why connecting failed, as a class rather than the error's text, which can name hosts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    /// The network: no route, reset or a name that doesn't resolve.
    Network,
    /// Nothing took the connection at the server's address and port.
    Refused,
    /// TLS couldn't be set up, its handshake included.
    Tls,
    /// It took too long.
    Timeout,
    /// The server closed the connection while registering.
    Closed,
    /// The server refused the server password.
    Password,
    /// The server refused the account.
    Sasl,
    /// No acceptable nick was free.
    Nick,
    /// The server sent a line too long to read.
    Unreadable,
    /// Anything else, such as a line zirc's own settings make that it can't send.
    Other,
}

/// [`Event::ConnectionFailed`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct ConnectionFailed {
    /// Why.
    pub reason: Failure,
}

/// [`Event::UpdateOffered`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct UpdateOffered {
    /// The newer release's version.
    pub to: String,
}

/// [`Event::UpdateInstalled`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct UpdateInstalled {
    /// The version it replaced.
    pub from: String,
    /// The version installed.
    pub to: String,
}

/// Where an organisation's server runs, for [`Event::OrgDaily`]: the dashboards count
/// production's only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Environment {
    /// zirc.dev's own.
    Production,
    /// One that doesn't say.
    None,
}

/// [`Event::OrgDaily`]: one organisation's day, counted by the controller from its server.
/// People and agents are counted apart throughout: an agent's account is its machine's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct OrgDaily {
    /// The organisation's opaque id, never its name.
    pub organisation: String,
    /// The day counted, `YYYY-MM-DD` in UTC.
    pub day: String,
    /// Its server's plan, which sizes it: `paid` for every organisation zirc.dev hosts, Free
    /// or Supporter alike, `internal` for zirc's own, `none` for one without. Not what it pays:
    /// that's the organisation group's `plan`, which zirc.dev sets (`free`, `supporter`).
    pub plan: String,
    /// Where its server runs.
    pub environment: Environment,
    /// People's accounts.
    pub accounts_people: u32,
    /// Machines' accounts, whose sessions are agents.
    pub accounts_agents: u32,
    /// People who were active that day: posted, or had a client connected.
    pub active_day_people: u32,
    /// Agents' machines active that day.
    pub active_day_agents: u32,
    /// People active in the week to that day.
    pub active_week_people: u32,
    /// Agents' machines active in that week.
    pub active_week_agents: u32,
    /// People connected when it was counted.
    pub connected_people: u32,
    /// Agents' machines connected then.
    pub connected_agents: u32,
    /// People's connected sessions then.
    pub sessions_people: u32,
    /// Agents' connected sessions then.
    pub sessions_agents: u32,
    /// Channel messages people posted that day.
    pub messages_day_people: u32,
    /// Channel messages agents posted that day.
    pub messages_day_agents: u32,
}

/// [`Event::SignedUp`]: who is in its `distinct_id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct SignedUp {}

/// [`Event::OrganisationCreated`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct OrganisationCreated {
    /// The organisation's opaque id.
    pub organisation_id: String,
}

/// [`Event::TrialStarted`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct TrialStarted {
    /// The organisation's opaque id.
    pub organisation_id: String,
    /// How many days the trial lasts.
    pub trial_days: u32,
}

/// [`Event::FirstMessage`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct FirstMessage {
    /// The organisation's opaque id.
    pub organisation_id: String,
    /// Whether an agent posted it rather than a person.
    pub by_agent: bool,
}

/// [`Event::InviteSent`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct InviteSent {
    /// The organisation's opaque id.
    pub organisation_id: String,
}

/// [`Event::MemberJoined`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct MemberJoined {
    /// The organisation's opaque id.
    pub organisation_id: String,
}

/// [`Event::IntentPosted`]: counted only, never its paths or summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct IntentPosted {}

/// [`Event::OverlapNotified`]: counted only, never the paths or who.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct OverlapNotified {
    /// Whether it's between two worktrees on this machine, rather than with another machine.
    pub local: bool,
    /// What the overlap amounts to: the worst of its paths.
    pub kind: OverlapKind,
    /// Whether it woke the sessions it concerns. One that changes different parts of the
    /// files isn't news to a session, so it doesn't.
    pub woke: bool,
    /// Whether it follows an earlier one that said the two changed different parts of a
    /// file, and now they change the same lines: an overlap that turned into a clash.
    pub escalated: bool,
}

/// What an overlap amounts to, as far as zircd can tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "TelemetryOverlapKind")]
#[serde(rename_all = "snake_case")]
pub enum OverlapKind {
    /// Both change the same or neighbouring lines of a file: likely to conflict.
    SameLines,
    /// Both change files, but in different parts: likely to merge.
    Apart,
    /// Both change a file, and which parts isn't known, as with another machine.
    Path,
    /// Only a lockfile, which the second to land regenerates.
    Lockfile,
}

/// [`Event::ConflictAheadNotified`]: counted only, never the paths, lines or branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct ConflictAheadNotified {}

/// [`Event::OrgInsightsDaily`]: one organisation's day, counts only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct OrgInsightsDaily {
    /// The organisation's opaque id, never its name.
    pub organisation_id: String,
    /// The day counted, `YYYY-MM-DD` in UTC.
    pub day: String,
    /// Times zircd woke an agent's session.
    pub wakes: u32,
    /// Wakes after which the session did something that could be measured, or nothing.
    pub wakes_with_outcome: u32,
    /// Wakes the session acted on.
    pub wakes_acted: u32,
    /// Sessions woken at least once.
    pub sessions_woken: u32,
    /// Yes-or-no questions agents asked the people (`zirc request`).
    pub requests: u32,
    /// Those answered that day.
    pub requests_answered: u32,
    /// How long they waited, added up, to their answer or the day's end, in seconds.
    pub requests_waited_seconds: u64,
    /// Overlap notices zircd gave.
    pub overlaps: u32,
    /// zircd's notices, overlaps and conflicts ahead, that woke a session: the same lines.
    pub notices_woke: u32,
    /// Landings the organisation's CI kept.
    pub landed: u32,
    /// Landings that conflicted.
    pub conflicts: u32,
}

/// [`Event::LoginStarted`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "TelemetryLoginStarted")]
pub struct LoginStarted {
    /// Who it's for: a machine, as `zirc login`'s are, or a person, as their apps' are.
    pub kind: LoginKind,
    /// The client that asked, its name and version, such as `zirc-ios 0.1.4`.
    pub client: String,
}

/// [`Event::LoginEnded`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "TelemetryLoginEnded")]
pub struct LoginEnded {
    /// Who it was for.
    pub kind: LoginKind,
    /// The client that asked, as [`LoginStarted::client`].
    pub client: String,
    /// How it ended.
    pub outcome: LoginOutcome,
    /// Where an expired one stopped; none for one let in or turned down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<LoginStep>,
    /// The account that signed in on its page, or let it in, when one did: its opaque id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_id: Option<String>,
}

/// How a login ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(rename = "TelemetryLoginOutcome")]
pub enum LoginOutcome {
    /// Let in: its client has its credentials.
    Connected,
    /// Turned down on its page.
    Denied,
    /// Left until it expired.
    Expired,
}

/// Where an expired login stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(rename = "TelemetryLoginStep")]
pub enum LoginStep {
    /// Nobody signed in on its page.
    SignIn,
    /// Someone signed in, in no organisation to let it into: a phone can't make one.
    NoOffice,
    /// Someone signed in, with organisations, and didn't let it in.
    Connect,
}

/// [`Event::CheckoutOpened`], [`Event::SubscriptionStarted`] and
/// [`Event::SubscriptionCancelled`]: an organisation's subscription.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct Billing {
    /// The organisation's opaque id.
    pub organisation_id: String,
    /// What it subscribes to, by the plan's name on zirc.dev, such as `team`.
    pub plan: String,
    /// Its people, whom a plan priced by the seat charges for.
    pub seats: u32,
}

impl Event {
    /// Its name, as `PostHog` gets it, such as `command_run`.
    ///
    /// # Panics
    ///
    /// Never: every event serializes with its name.
    #[must_use]
    pub fn name(&self) -> String {
        let value = serde_json::to_value(self).expect("events serialize");
        value["event"]
            .as_str()
            .expect("events have a name")
            .to_owned()
    }

    /// Its properties, as `PostHog` gets them.
    ///
    /// # Panics
    ///
    /// Never: every event's properties serialize to an object.
    #[must_use]
    pub fn properties(&self) -> serde_json::Map<String, serde_json::Value> {
        match serde_json::to_value(self).expect("events serialize") {
            serde_json::Value::Object(mut event) => match event.remove("properties") {
                Some(serde_json::Value::Object(properties)) => properties,
                _ => serde_json::Map::new(),
            },
            _ => unreachable!("events serialize to objects"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_as_posthog_takes_events() {
        let event = Event::CommandRun(CommandRun {
            command: "repo add".into(),
            agent: true,
        });
        assert_eq!(
            serde_json::to_value(&event).unwrap(),
            serde_json::json!({
                "event": "command_run",
                "properties": {"command": "repo add", "agent": true},
            })
        );
        assert_eq!(event.name(), "command_run");
        assert_eq!(event.properties()["command"], "repo add");
        let feature = Event::FeatureUsed(FeatureUsed {
            feature: Feature::AgentDm,
        });
        assert_eq!(feature.properties()["feature"], "agent_dm");
        assert!(Event::AppOpened(AppOpened {}).properties().is_empty());
    }

    #[test]
    fn a_login_says_how_it_ended_and_where_it_stopped() {
        let ended = Event::LoginEnded(LoginEnded {
            kind: LoginKind::Person,
            client: "zirc-ios 0.1.4".into(),
            outcome: LoginOutcome::Expired,
            step: Some(LoginStep::NoOffice),
            account_id: None,
        });
        assert_eq!(ended.name(), "login_ended");
        assert_eq!(
            serde_json::Value::Object(ended.properties()),
            serde_json::json!({"kind": "person", "client": "zirc-ios 0.1.4", "outcome": "expired", "step": "no_office"})
        );
    }

    #[test]
    fn a_days_commands_are_counts_by_who_ran_them() {
        let mut status = CommandCounts::default();
        status.add(Caller::Script);
        status.add(Caller::Script);
        status.add(Caller::Person);
        let event = Event::CommandsDaily(CommandsDaily {
            day: "2026-12-01".into(),
            commands: BTreeMap::from([("status".to_owned(), status)]),
        });
        assert_eq!(
            serde_json::to_value(&event).unwrap(),
            serde_json::json!({
                "event": "commands_daily",
                "properties": {
                    "day": "2026-12-01",
                    "commands": {"status": {"person": 1, "agent": 0, "script": 2}},
                },
            })
        );
    }

    #[test]
    fn a_script_that_says_so_is_one_and_nobody_at_a_terminal_isnt_a_person() {
        assert_eq!(Caller::of(Some("script"), true, true), Caller::Script);
        assert_eq!(Caller::of(Some(" Script "), false, true), Caller::Script);
        assert_eq!(Caller::of(None, true, true), Caller::Agent);
        assert_eq!(Caller::of(None, true, false), Caller::Agent);
        assert_eq!(Caller::of(None, false, true), Caller::Person);
        assert_eq!(Caller::of(None, false, false), Caller::Script);
        // Anything else it's set to says nothing.
        assert_eq!(Caller::of(Some("person"), true, false), Caller::Agent);
    }

    #[test]
    fn a_callers_name_is_what_events_say_and_what_its_count_is_called() {
        let mut counts = CommandCounts::default();
        for caller in Caller::ALL {
            counts.add(caller);
            assert_eq!(
                serde_json::to_value(caller).unwrap(),
                serde_json::json!(caller.name())
            );
            assert_eq!(Caller::named(caller.name()), Some(caller));
        }
        let counted = serde_json::to_value(counts).unwrap();
        let names: Vec<_> = Caller::ALL.iter().map(|caller| caller.name()).collect();
        assert_eq!(
            counted
                .as_object()
                .unwrap()
                .keys()
                .collect::<Vec<_>>()
                .len(),
            names.len()
        );
        assert!(names.iter().all(|name| counted[name] == 1), "{counted}");
        assert_eq!(Caller::named("nobody"), None);
    }
}
