//! What agents do, said where people see it (the user's decisions, 23 and 24 Nov 2026):
//! each wake of a session's watch as one line ([`Woke`], [`KIND`]: `main-fix woke: build 612
//! failed on main`), and each overlap two sessions settled as one line in the agents' room
//! ([`Settled`], [`SETTLED_KIND`]), which the session that agreed says with `zirc settle`.
//! zircd says a wake for the session it woke, at info, so history keeps it, and where
//! [`Woke::chat`] says (the user's choices, 26 Nov 2026): a wake a chat's message caused, in
//! that chat alone, where apps draw it in among what's said; any other, in the room the
//! session's posts go to, where apps show it only in the session's own conversation. Either
//! way it's nothing unread, nothing pushed and wakes no one.
//!
//! Every word of both lines is decided here, and which of [`Tone`]'s colours a wake's edge
//! has; who is named, as people read them, is the apps' to say ([`Woke::words`]'s `who`).
//! A wake says what happened, never what anyone said: an app adds the words of the line
//! that woke it ([`Woke::line`]) only where its reader can read that line anyway.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::Event;
use crate::card::State;
use crate::state::Level;

/// The kind of a wake's event.
pub const KIND: &str = "x-zirc/woke";

/// The kind of a settled overlap's event.
pub const SETTLED_KIND: &str = "x-zirc/overlap-settled";

/// What a wake's line says the agent did, after its name and before why and what
/// ([`Woke::heading`]): `main-fix woke: …` (the user's choice, 25 Nov 2026: who, why, then
/// what).
pub const WOKE: &str = "woke";

/// [`WOKE`] as a line starts: `Woke 3 times today`, `Woke · asked by raj`.
pub const WOKE_START: &str = "Woke";

/// What a settled overlap's line is headed by.
pub const SETTLED_LABEL: &str = "Overlap settled";

/// What follows [`SETTLED_LABEL`] on a settled overlap's card, before the other session's
/// name: `Overlap settled with ios-office` (the user's choice, 5 Dec 2026, mock "Room rhythm",
/// A).
pub const SETTLED_WITH: &str = "with";

/// How many wake lines a conversation has, as its row says when they're all it has (the
/// user's choice, 26 Nov 2026): `1 wake`, `3 wakes`.
#[must_use]
pub fn wakes(n: usize) -> String {
    if n == 1 {
        "1 wake".to_owned()
    } else {
        format!("{n} wakes")
    }
}

/// Whether `event` is a wake's line: what a room keeps to Everything, never counts unread
/// and never pushes.
#[must_use]
pub fn is_woke(event: &Event) -> bool {
    matches!(event, Event::Custom { kind, .. } if kind == KIND)
}

/// Whether `kind` is one of these: neither wakes any session's watch.
#[must_use]
pub fn is_kind(kind: &str) -> bool {
    kind == KIND || kind == SETTLED_KIND
}

/// Whose doing a wake was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum By {
    /// CI, or how something in the repository stands.
    Ci,
    /// Another agent session.
    Agent,
    /// A person.
    Person,
    /// zirc itself, or one a newer zircd says that this reader doesn't know.
    #[serde(other)]
    Zirc,
}

/// What happened, that woke the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum What {
    /// CI said how a build, a landing or a deploy went ([`Woke::build`], [`Woke::state`]).
    Build,
    /// How something the team shares stands changed, such as the default branch broken.
    State,
    /// Someone wrote to it directly.
    Wrote,
    /// Someone named it in a channel.
    Mentioned,
    /// Someone replied to it in a channel.
    Replied,
    /// Another agent asked it something.
    Asked,
    /// Another agent answered what it asked.
    Answered,
    /// Another agent sent it a note.
    Noted,
    /// Someone reacted to what it said.
    Reacted,
    /// Its person answered its request.
    Decided,
    /// Another session is about to change its files.
    Intends,
    /// Another session is changing the same files.
    Overlap,
    /// Another's push changes the same lines as its work.
    Conflict,
    /// Changes to its files landed, or went onto its branch.
    Landed,
    /// Another session built on its branch.
    StackedOn,
    /// Another session committed to files it changes.
    Committed,
    /// A post in a topic it joined, or that names its files.
    Posted,
    /// Something was reported to the role it holds ([`crate::job_report`]).
    Reported,
    /// A tool zirc doesn't know posted to the role's address ([`crate::inbound`]): what it
    /// sent arrives as it was sent ([`Woke::excerpt`] begins it).
    Webhook,
    /// One a newer zircd says that this reader doesn't know.
    #[serde(other)]
    Other,
}

/// The colour of a wake line's edge, which each app's theme has a role for: the outcome
/// when CI said one, else whose doing it was (the user's choice, 24 Nov 2026).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tone {
    /// Red: a build failed, or the default branch broke.
    Failed,
    /// Green: a build passed, a branch landed, the default branch is fine again.
    Passed,
    /// Amber: a person wrote, replied, reacted or answered.
    Person,
    /// Purple: another agent asked, answered, or is changing the same files.
    Agent,
    /// Grey: anything else.
    Quiet,
}

impl Tone {
    /// Every tone.
    pub const ALL: [Self; 5] = [
        Self::Failed,
        Self::Passed,
        Self::Person,
        Self::Agent,
        Self::Quiet,
    ];

    /// The theme role its edge is drawn in, as `zirc-theme` names them.
    #[must_use]
    pub const fn role(self) -> &'static str {
        match self {
            Self::Failed => "error",
            Self::Passed => "ok",
            Self::Person => "warning",
            Self::Agent => "agent",
            Self::Quiet => "muted",
        }
    }
}

/// The chat whose message woke a session ([`Woke::chat`]), where its line is said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chat<'a> {
    /// A channel, as it's called on the server: `#general`.
    Channel(&'a str),
    /// The direct messages with someone, by their nick: the person who wrote.
    Direct(&'a str),
}

/// A session's watch woke: what an [`Event::Custom`] of [`KIND`] carries, from the session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Woke {
    /// What happened.
    pub what: What,
    /// Whose doing it was.
    pub by: By,
    /// Who: the nick it came from, a person's or a machine's. `None` for CI and zirc.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The agent session on [`Self::from`] it came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// The channel the line that woke it was said in, as it's called on the server; `None`
    /// for what was sent to it directly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
    /// That line's id on the server, for an app to add its words where its reader has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    /// For CI's line: the build's number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<String>,
    /// For CI's line, how it stands ([`crate::card::State`], as [`crate::ci::Data::state`]
    /// says it).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::lenient::known::deserialize"
    )]
    pub state: Option<State>,
    /// For how something the team shares stands, its level.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::lenient::known::deserialize"
    )]
    pub level: Option<Level>,
    /// The branch it's about: the one CI built or that landed, or the state's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// For CI's line, whether it's a landing's ([`crate::ci::LANDING_KIND`]): one that
    /// passed landed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub landing: bool,
    /// The wake's id ([`crate::activity::Wake::id`]), which joins the line to its record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wake: Option<String>,
    /// The role ([`crate::roles`]) the session was woken as, when it was: its line ends
    /// with it, `main-fix woke as fixer: master is broken`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// For a report: its id ([`crate::job_report::item_id`]) and what was reported, which
    /// its line says, as CI's build is. One of a kind this reader doesn't
    /// know is none, and the wake still wakes.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::lenient::known::deserialize"
    )]
    pub report: Option<Box<Reported>>,
    /// For a post from a tool zirc doesn't know, how what it sent begins
    /// ([`EXCERPT_MAX`] characters), which its line says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excerpt: Option<String>,
    /// For an overlap, the files both change; for a landing or a commit, the files it
    /// changed: the first [`PATHS_MAX`], which a card names (the user's choice, 1 Dec 2026:
    /// "the overlapping files", "which files a landing changed, and N more").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<String>,
    /// How many files in all, when there are more than [`Woke::paths`] holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paths_total: Option<usize>,
}

/// The most files a wake carries ([`Woke::paths`]).
pub const PATHS_MAX: usize = 10;

/// How many of a wake's files its card names before `and N more`.
pub const PATHS_SHOWN: usize = 2;

/// The most characters of an unknown tool's post a wake's line says.
pub const EXCERPT_MAX: usize = 120;

/// What a report's wake says of it ([`What::Reported`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Reported {
    /// Current desk work status, when carried by a durable item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<crate::incident::WorkStatus>,
    /// Its id ([`crate::job_report::item_id`]).
    pub id: String,
    /// What was reported.
    pub report: crate::job_report::JobReport,
}

/// What woke a coworker, as its profile and a folded run of its wakes count them: `CI 4 ·
/// Questions 2 · News 1` (the user's choice, 1 Dec 2026).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cause {
    /// A build or how a branch stands.
    Ci,
    /// Someone wrote to it, named it or asked it.
    Question,
    /// A session changing, or about to change, its files.
    Overlap,
    /// A landing that changed its files.
    Landing,
    /// Anything else: an answer, a note, a reaction, CI's or zirc's own word.
    News,
}

impl Cause {
    /// Its name in a count, singular: `CI`, `question`, `news`.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Ci => "CI",
            Self::Question => "question",
            Self::Overlap => "overlap",
            Self::Landing => "landing",
            Self::News => "news",
        }
    }
}

impl Woke {
    /// A wake by `what`, `by` someone, with nothing more said.
    #[must_use]
    pub fn new(what: What, by: By) -> Self {
        Self {
            what,
            by,
            from: None,
            session: None,
            channel: None,
            line: None,
            build: None,
            state: None,
            level: None,
            branch: None,
            landing: false,
            wake: None,
            role: None,
            report: None,
            excerpt: None,
            paths: Vec::new(),
            paths_total: None,
        }
    }

    /// It about `paths`: the first [`PATHS_MAX`], and how many in all when there are more.
    #[must_use]
    pub fn with_paths(self, paths: &[String]) -> Self {
        Self {
            paths: paths.iter().take(PATHS_MAX).cloned().collect(),
            paths_total: (paths.len() > PATHS_MAX).then_some(paths.len()),
            ..self
        }
    }

    /// Its files as a card names them: the first [`PATHS_SHOWN`], then `and 3 more`;
    /// `None` for a wake about no files.
    #[must_use]
    pub fn files_said(&self) -> Option<String> {
        let total = self.paths_total.unwrap_or(self.paths.len());
        let shown: Vec<&str> = self
            .paths
            .iter()
            .take(PATHS_SHOWN)
            .map(String::as_str)
            .collect();
        if shown.is_empty() {
            return None;
        }
        Some(match total.saturating_sub(shown.len()) {
            0 => match shown[..] {
                [one, two] => format!("{one} and {two}"),
                _ => shown.join(", "),
            },
            more => format!("{} and {more} more", shown.join(", ")),
        })
    }

    /// A wake for what a tool zirc doesn't know posted to a role's address, `text` as it
    /// was sent.
    #[must_use]
    pub fn webhook(text: &str) -> Self {
        Self {
            excerpt: Some(crate::clip_line(text, EXCERPT_MAX)),
            ..Self::new(What::Webhook, By::Zirc)
        }
    }

    /// A wake for `report`, to the holder of the job it's for.
    #[must_use]
    pub fn reported(report: &crate::job_report::JobReport) -> Self {
        Self {
            role: Some(report.role.clone()),
            build: report.build.clone(),
            report: Some(Box::new(Reported {
                status: None,
                id: report.id(),
                report: report.clone(),
            })),
            ..Self::new(What::Reported, By::Zirc)
        }
    }

    /// The wake `event` says, if it's one.
    #[must_use]
    pub fn of(event: &Event) -> Option<Self> {
        match event {
            Event::Custom { kind, data, .. } if kind == KIND => {
                serde_json::from_value(data.clone()).ok()
            }
            _ => None,
        }
    }

    /// The chat whose message woke it, which its line is said in and drawn in, alone (the
    /// user's choices, 26 Nov 2026): the channel a line that named it, replied to it or
    /// posted where it listens was said in, or a reaction to what it said was given in; a
    /// person's direct message, to it or to the role it holds, the chat with that person.
    /// `None` for what no chat caused, said in the room its posts go to: CI, wherever it
    /// spoke, and zirc itself, how something
    /// stands, a report, an overlap, another session's intent, commit or landing, a request
    /// answered, and what another agent sent it directly, a chat no person reads.
    #[must_use]
    pub fn chat(&self) -> Option<Chat<'_>> {
        // CI's word, or zirc's, is no chat's, wherever it was said.
        if matches!(self.by, By::Ci | By::Zirc) {
            return None;
        }
        match self.what {
            What::Mentioned | What::Replied | What::Posted | What::Reacted => {
                match self.channel.as_deref() {
                    Some(channel) if crate::names::is_channel(channel) => {
                        Some(Chat::Channel(channel))
                    }
                    _ => self.person_wrote(),
                }
            }
            What::Wrote => self.person_wrote(),
            _ => None,
        }
    }

    /// The chat with the person it came from directly, when a person it was.
    fn person_wrote(&self) -> Option<Chat<'_>> {
        (self.by == By::Person)
            .then_some(self.from.as_deref())
            .flatten()
            .map(Chat::Direct)
    }

    /// Whether its line, said in the conversation called `name`, is said in its own chat
    /// ([`Woke::chat`]), so drawn there in among what's said: a channel's, said in that
    /// channel, or one said to us directly. Else it's the session's, shown only in its own
    /// conversation, as an older zircd says every wake.
    #[must_use]
    pub fn in_its_chat(&self, name: &str) -> bool {
        match self.chat() {
            Some(Chat::Channel(channel)) => channel.eq_ignore_ascii_case(name),
            Some(Chat::Direct(_)) => !crate::names::is_channel(name),
            None => false,
        }
    }

    /// Its event, whose text plain IRC clients show: its words with no one named, so it
    /// names no session, branch or path for another's watch to wake on.
    ///
    /// # Panics
    /// Never: a wake always serialises.
    #[must_use]
    pub fn event(&self) -> Event {
        Event::Custom {
            kind: KIND.to_owned(),
            data: serde_json::to_value(self).expect("a wake serialises"),
            text: {
                let why = self.as_role(None);
                let what = Self {
                    branch: None,
                    ..self.clone()
                }
                .words(None);
                format!("{WOKE}{why}: {what}")
            },
        }
    }

    /// The colour of its edge.
    #[must_use]
    pub fn tone(&self) -> Tone {
        // An unknown tool's post is amber, as a person's words are (mock `PhoneOnCall`); a
        // report's, its level's: red for an error, as for a failed build, amber for a warning.
        if self.what == What::Webhook {
            return Tone::Person;
        }
        // A state's wake says its own level, below: fine again isn't red.
        if let Some(reported) = self.report.as_ref().filter(|_| self.what != What::State) {
            return match reported.report.kind.level() {
                crate::Level::Error => Tone::Failed,
                crate::Level::Warn => Tone::Person,
                crate::Level::Info | crate::Level::Debug => Tone::Quiet,
            };
        }
        match (self.by, self.state, self.level) {
            (By::Ci, Some(State::Failed), _) | (By::Ci, _, Some(Level::Broken)) => Tone::Failed,
            (By::Ci, Some(State::Passed), _) | (By::Ci, _, Some(Level::Ok)) => Tone::Passed,
            (By::Person, ..) => Tone::Person,
            (By::Agent, ..) => Tone::Agent,
            _ => Tone::Quiet,
        }
    }

    /// What kind of thing woke it, as its card's chip says in a coworker's own conversation
    /// (the user's choice, 1 Dec 2026: the kind labelled, not only a coloured bar):
    /// `QUESTION`, `NEWS`, `OVERLAP`, `LANDING`, `BUILD`.
    #[must_use]
    pub fn kind_label(&self) -> &'static str {
        if matches!(self.by, By::Ci | By::Zirc)
            && !matches!(self.what, What::Build | What::State | What::Landed)
        {
            return "NEWS";
        }
        match self.what {
            What::Build | What::State => "BUILD",
            What::Landed => "LANDING",
            What::Overlap | What::Conflict | What::Intends | What::Committed | What::StackedOn => {
                "OVERLAP"
            }
            What::Wrote | What::Mentioned | What::Replied | What::Asked => "QUESTION",
            What::Answered
            | What::Noted
            | What::Reacted
            | What::Decided
            | What::Posted
            | What::Reported
            | What::Webhook
            | What::Other => "NEWS",
        }
    }

    /// What woke it, as the chip in the head of the reply it led to says it after its
    /// mark, `who` the one it names, as this reader knows them (the user's choice, 1 Dec 2026:
    /// wakes feed the profile, a reply carries its cause): `CI · build 12582 failed on main`,
    /// `asked by Weronika`, `landing of main-fix`, `overlap with search-index`, `news from
    /// Zirc`.
    #[must_use]
    pub fn chip(&self, who: Option<&str>) -> String {
        let by = match self.by {
            By::Ci => "CI",
            By::Agent => "another session",
            By::Person => "someone",
            By::Zirc => crate::NAME,
        };
        match self.cause() {
            Cause::Ci => format!("CI · {}", self.words(who)),
            Cause::Landing => self.branch.as_deref().map_or_else(
                || "a landing".to_owned(),
                |branch| format!("landing of {branch}"),
            ),
            Cause::Overlap => format!("overlap with {}", who.unwrap_or(by)),
            Cause::Question => format!("asked by {}", who.unwrap_or(by)),
            Cause::News => format!("news from {}", who.unwrap_or(by)),
        }
    }

    /// Whether it's a thing to handle, which keeps its card in a coworker's own conversation:
    /// a tool's report, a webhook, a failed build or the default branch broken (the user's
    /// choice, 1 Dec 2026). A landing, a passed build, a warning or a flake is a chip on the
    /// reply, or a muted line, as a question is.
    #[must_use]
    pub fn to_handle(&self) -> bool {
        // CI's warning or flaky test is said, not handled (the design review, 2 Dec 2026):
        // a chip or a muted line, as a landing is.
        let ci_notice = self.report.as_ref().is_some_and(|reported| {
            matches!(
                reported.report.kind,
                crate::job_report::Subject::Warning | crate::job_report::Subject::Flaky
            )
        });
        (matches!(self.what, What::Webhook | What::Reported) && !ci_notice)
            || (self.cause() == Cause::Ci && self.tone() == Tone::Failed)
    }

    /// Which of the causes a profile and a folded run of wakes count it under
    /// ([`Woke::kind_label`]'s, in words).
    #[must_use]
    pub fn cause(&self) -> Cause {
        match self.kind_label() {
            "BUILD" => Cause::Ci,
            "LANDING" => Cause::Landing,
            "OVERLAP" => Cause::Overlap,
            "QUESTION" => Cause::Question,
            _ => Cause::News,
        }
    }

    /// What its card is about, by which its wakes about one thing fold into one card: a
    /// build or a state by its branch, a landing by its branch, an overlap by the other
    /// session, anything else by its own line or wake; `None` for one with neither, which is
    /// a card of its own.
    #[must_use]
    pub fn thing(&self) -> Option<String> {
        let branch = self.branch.as_deref().unwrap_or("");
        match self.kind_label() {
            "BUILD" => Some(format!("build:{branch}")),
            "LANDING" => Some(format!("landed:{branch}")),
            "OVERLAP" => Some(format!(
                "overlap:{}/{}",
                self.from.as_deref().unwrap_or(""),
                self.session.as_deref().unwrap_or("")
            )),
            kind => self
                .line
                .as_deref()
                .or(self.wake.as_deref())
                .map(|own| format!("{kind}:{own}")),
        }
    }

    /// What its line starts with, set in bold: the agent that woke, `agent` as the reader
    /// knows it, and why when a role was why: `main-fix woke:`, `ops-watch woke as oncall:`
    /// (the user's choices, 25 Nov 2026: who, why, then what; 26 Nov 2026: a role without
    /// "the"). When `agent` is the role already, as a session that holds one is called, the
    /// role isn't said twice: `oncall woke:`.
    #[must_use]
    pub fn heading(&self, agent: &str) -> String {
        format!("{agent} {WOKE}{}:", self.as_role(Some(agent)))
    }

    /// Why, after [`WOKE`], when a role was why: ` as fixer`, a space first; nothing
    /// without one, or when `agent` is the role.
    fn as_role(&self, agent: Option<&str>) -> String {
        match &self.role {
            Some(role) if !agent.is_some_and(|agent| role.eq_ignore_ascii_case(agent)) => {
                format!(" as {role}")
            }
            _ => String::new(),
        }
    }

    /// What its line says after its [`Woke::heading`]: what happened, and who did it,
    /// `who` being whoever did it as people read them (`Rajesh Iyer`, `replay-index`),
    /// which the reader's app knows: `CI landed its branch main-fix · build 613`, `Rajesh
    /// Iyer replied in #agents`. With no `who`, whose doing it was in a word: `a person`,
    /// `another session`. Never a report's id, which only the holder's own watch shows.
    #[must_use]
    pub fn words(&self, who: Option<&str>) -> String {
        let who = who.unwrap_or(match self.by {
            By::Ci => "CI",
            By::Agent => "another session",
            By::Person => "a person",
            By::Zirc => crate::NAME,
        });
        let place = self
            .channel
            .as_deref()
            .map(|channel| format!(" in {channel}"))
            .unwrap_or_default();
        let branch = self.branch.as_deref();
        // CI's or zirc's own word that isn't how a build went or how something stands.
        if matches!(self.by, By::Ci | By::Zirc)
            && !matches!(
                self.what,
                What::Build | What::State | What::Landed | What::Reported | What::Webhook
            )
        {
            return format!("{who} has news for it");
        }
        match self.what {
            What::Build => self.build_words(),
            // The default branch's, when no branch is known.
            What::State => crate::state::stands(
                branch.unwrap_or(crate::ci::DEFAULT_BRANCH_STATE),
                self.level,
            ),
            What::Wrote => format!("{who} wrote to it"),
            What::Mentioned => format!("{who} named it{place}"),
            What::Replied => format!("{who} replied{place}"),
            What::Asked => format!("{who} asked it"),
            What::Answered => format!("{who} answered"),
            What::Noted => format!("{who} sent it a note"),
            What::Reacted => format!("{who} reacted to what it said"),
            What::Decided => format!("{who} answered its request"),
            What::Intends => format!("{who} is about to change its files"),
            What::Overlap => format!("{who} is changing the same files"),
            What::Conflict => format!("{who} pushed changes to the same lines"),
            What::Landed => match branch {
                Some(branch) => format!("{branch} landed changes to its files"),
                None => "changes to its files landed".to_owned(),
            },
            What::StackedOn => format!("{who} built on its branch"),
            What::Committed => format!("{who} committed to its files"),
            What::Posted => format!("{who} posted{place}"),
            What::Reported => match self.report.as_deref() {
                Some(Reported { report, .. }) => match report.tool {
                    Some(_) => report.words(),
                    None => report.found(),
                },
                None => "something was reported".to_owned(),
            },
            What::Webhook => crate::inbound::webhook_words(self.excerpt.as_deref().unwrap_or("")),
            What::Other => "something concerned it".to_owned(),
        }
    }

    /// CI's line in words: `build 612 failed on main`, `CI landed main-fix · build 613`,
    /// `build 614 passed on main-fix`.
    fn build_words(&self) -> String {
        let build = self
            .build
            .as_deref()
            .map_or_else(|| "a build".to_owned(), |build| format!("build {build}"));
        let on = self
            .branch
            .as_deref()
            .map(|branch| format!(" on {branch}"))
            .unwrap_or_default();
        match (self.state, self.branch.as_deref()) {
            (Some(State::Passed), Some(branch)) if self.landing => {
                format!("CI landed its branch {branch} · {build}")
            }
            (Some(State::Passed), None) if self.landing => format!("CI landed {build}"),
            (Some(State::Passed), _) => format!("{build} passed{on}"),
            (Some(State::Failed), _) => format!("{build} failed{on}"),
            (Some(State::Cancelled), _) => format!("{build} was cancelled{on}"),
            (Some(State::Warning), _) => format!("{build}{on} needs a look"),
            (Some(State::Pending), _) => format!("{build}{on} is waiting"),
            (Some(State::Running), _) => format!("{build}{on} is running"),
            (Some(State::Info) | None, _) => format!("CI has news of {build}{on}"),
        }
    }
}

/// One side of a settled overlap: an agent session and the machine it runs on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Side {
    /// Its machine's nick.
    pub machine: String,
    /// The session's id.
    pub session: String,
    /// What it's called ([`crate::Message::name`]), when its machine says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl Side {
    /// It as its event's text names it, for plain clients: its name, else its id.
    #[must_use]
    pub fn label(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.session)
    }

    /// Whether it's `session` on `machine`.
    #[must_use]
    pub fn is(&self, machine: &str, session: &str) -> bool {
        self.machine.eq_ignore_ascii_case(machine) && self.session == session
    }
}

/// What two sessions agreed over files both change (the user's choices, 25 Nov 2026: theirs
/// to agree without asking; one taking the other's whole task over is their users').
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Agreed {
    /// Who lands first: the second updates onto the first.
    #[default]
    Order,
    /// The second leaves the files to the first, and takes its own changes out of them.
    Leaves,
    /// The second builds on the first's branch, and lands after it.
    BuildsOn,
}

impl Agreed {
    /// Whether it's only an order, as every settle was before there were others: left out of
    /// what's sent.
    #[must_use]
    pub fn is_order(&self) -> bool {
        *self == Self::Order
    }
}

/// Two sessions settled files both change: what an [`Event::Custom`] of [`SETTLED_KIND`]
/// carries, from the session that says so (`zirc settle`). Whatever they agreed
/// ([`Agreed`]), the first is the one whose changes land first and the second the one that
/// follows, so a reader from before there was more than an order reads it rightly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settled {
    /// The session whose changes land first: the one the files are left to, or whose branch
    /// is built on.
    pub first: Side,
    /// The one that updates onto them: the one that leaves the files, or builds on the
    /// first's branch.
    pub second: Side,
    /// The files both change, from the repository's root.
    pub paths: Vec<String>,
    /// Whether they change the same lines of them, so the second resolves a conflict;
    /// else different parts, which merge by themselves.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub same_lines: bool,
    /// What they agreed, when it's more than the order.
    #[serde(default, skip_serializing_if = "Agreed::is_order")]
    pub agreed: Agreed,
}

/// What two sessions on different lines of the same files are told: nothing to resolve.
pub const NO_CONFLICT: &str = "Different lines, no conflict.";

/// What two sessions agreed over files both change, `first` and `second` as people read
/// them: `Agreed: tls-rotation lands first; replay-metrics rebases onto it.` A settled
/// overlap's line ([`Settled::sentences`]) and the apps' overlap cards both say it.
#[must_use]
pub fn agreed_words(agreed: Agreed, first: &str, second: &str) -> String {
    match agreed {
        Agreed::Order => format!("Agreed: {first} lands first; {second} rebases onto it."),
        Agreed::Leaves => format!("Agreed: {second} leaves them to {first}."),
        Agreed::BuildsOn => format!("Agreed: {second} builds on {first}'s branch."),
    }
}

/// How many of a settled overlap's files its line names before `and N more`: few, as they're
/// part of one sentence. An event's paths listed one a line fold at zirc-chat's
/// `SHOWN_PATHS` instead, with words of their own; a change to how either says "more" is one
/// to make at both.
pub const SETTLED_PATHS: usize = 3;

impl Settled {
    /// The settled overlap `event` says, if it's one.
    #[must_use]
    pub fn of(event: &Event) -> Option<Self> {
        match event {
            Event::Custom { kind, data, .. } if kind == SETTLED_KIND => {
                serde_json::from_value(data.clone()).ok()
            }
            _ => None,
        }
    }

    /// Its event, whose text says it for plain clients and `zirc watch`.
    ///
    /// # Panics
    /// Never: it always serialises.
    #[must_use]
    pub fn event(&self) -> Event {
        let (first, second, files) = (self.first.label(), self.second.label(), self.files());
        // Short, as an event's words go in its line twice: once for plain clients.
        let text = match self.agreed {
            Agreed::Order => format!(
                "overlap settled: {first} lands first, {second} rebases onto it: {files} ({})",
                if self.same_lines {
                    "same lines"
                } else {
                    "different lines, no conflict"
                }
            ),
            Agreed::Leaves => format!("overlap settled: {second} leaves {files} to {first}"),
            Agreed::BuildsOn => {
                format!("overlap settled: {second} builds on {first}'s branch: {files}")
            }
        };
        Event::Custom {
            kind: SETTLED_KIND.to_owned(),
            data: serde_json::to_value(self).expect("a settled overlap serialises"),
            text,
        }
    }

    /// Whether it's between `a` and `b`, each a `(machine, session)`, either way round.
    #[must_use]
    pub fn between(&self, a: (&str, &str), b: (&str, &str)) -> bool {
        (self.first.is(a.0, a.1) && self.second.is(b.0, b.1))
            || (self.first.is(b.0, b.1) && self.second.is(a.0, a.1))
    }

    /// The files it names, `and N more` after the first [`SETTLED_PATHS`]: each a part of
    /// its own, for an app to set the paths in monospace.
    #[must_use]
    pub fn listed(&self) -> (Vec<&str>, Option<String>) {
        let shown: Vec<&str> = self
            .paths
            .iter()
            .take(SETTLED_PATHS)
            .map(String::as_str)
            .collect();
        let more = self.paths.len().saturating_sub(shown.len());
        (shown, (more > 0).then(|| format!("{more} more")))
    }

    /// Its line in parts, `first` and `second` being the two sessions as people read them:
    /// `tls-rotation and replay-metrics both change `, the files, `. Agreed: tls-rotation
    /// lands first; replay-metrics rebases onto it. `, and `Different lines, no conflict.`
    /// The second part is [`Self::files`]; apps set the names in bold and the files in
    /// monospace, and read no other meaning into where the parts are cut.
    #[must_use]
    pub fn sentences(&self, first: &str, second: &str) -> [String; 4] {
        let then = match self.agreed {
            Agreed::Order if self.same_lines => {
                format!("Same lines: {second} resolves the conflict.")
            }
            Agreed::Order => NO_CONFLICT.to_owned(),
            Agreed::Leaves => format!("{first} carries on there."),
            Agreed::BuildsOn => format!("{first} lands first."),
        };
        let agreed = format!(". {} ", agreed_words(self.agreed, first, second));
        [
            format!("{second} and {first} both change "),
            self.files(),
            agreed,
            then,
        ]
    }

    /// What was agreed, as its card says it in one line under its head (the user's choice,
    /// 5 Dec 2026, mock "Room rhythm", A), `first` and `second` as people read them:
    /// `dry-review lands first; states rebases onto it. Different lines, no conflict.`,
    /// `ios-office lands first; states builds on its branch.`
    #[must_use]
    pub fn agreed(&self, first: &str, second: &str) -> String {
        match self.agreed {
            Agreed::Order => format!(
                "{first} lands first; {second} rebases onto it. {}",
                if self.same_lines {
                    format!("Same lines: {second} resolves the conflict.")
                } else {
                    NO_CONFLICT.to_owned()
                }
            ),
            Agreed::Leaves => format!("{second} leaves them to {first}."),
            Agreed::BuildsOn => format!("{first} lands first; {second} builds on its branch."),
        }
    }

    /// Its files as one phrase: `a.rs`, `a.rs and b.rs`, `a.rs, b.rs, c.rs and 2 more`.
    #[must_use]
    pub fn files(&self) -> String {
        let (shown, more) = self.listed();
        let mut parts: Vec<String> = shown.into_iter().map(str::to_owned).collect();
        parts.extend(more);
        if parts.is_empty() {
            "the same files".to_owned()
        } else {
            crate::and_list(&parts)
        }
    }
}

/// What the button that puts a one-time note away says.
pub const GOT_IT: &str = "Got it";

/// One session's note to another, as a room says it in one muted line: `design-review sent
/// dry-review a note` (the user's choice, 2 Dec 2026: notes between sessions fold).
#[must_use]
pub fn note_sent(from: &str, to: &str) -> String {
    format!("{from} sent {to} a note")
}

/// A run of one session's notes to `n` others, as a room says it in one line that opens to
/// their names: `dry-review sent a note to 5 sessions`.
#[must_use]
pub fn notes_sent(from: &str, n: usize) -> String {
    format!("{from} sent a note to {n} sessions")
}

/// A one-time note's words ([`crate::onboarding::Note`]), shown once to each person under
/// their first wake or their first settled overlap: its title, set in bold, and what
/// follows it. For a wake, `agent` is the session it woke as the reader's app names it,
/// and `what` the wake's own words ([`Woke::words`]): `Build 612 failed on main, so Zirc
/// woke tls-rotation: …`.
#[must_use]
pub fn note_words(
    note: crate::onboarding::Note,
    agent: &str,
    what: &str,
) -> (&'static str, String) {
    match note {
        crate::onboarding::Note::FirstWake => {
            let mut what = what.to_owned();
            if let Some(first) = what.get(..1) {
                let upper = first.to_uppercase();
                what.replace_range(..1, &upper);
            }
            (
                "This is a wake.",
                format!(
                    "{what}, so {} woke {agent}: no polling, no terminal. From now on it \
                     happens by itself, and you hear what it did here.",
                    crate::NAME
                ),
            )
        }
        crate::onboarding::Note::FirstOverlap => (
            "Your first overlap.",
            format!(
                "{} saw two sessions about to change the same files, and they agreed an order \
                 before either pushed. You don't need to do anything: every overlap gets one \
                 line like the one above.",
                crate::NAME
            ),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_settled_cards_line_says_what_was_agreed() {
        let settled = |agreed, same_lines| Settled {
            first: side("a", "a"),
            second: side("b", "b"),
            paths: vec!["x.rs".into()],
            same_lines,
            agreed,
        };
        assert_eq!(
            settled(Agreed::Order, false).agreed("dry-review", "states"),
            "dry-review lands first; states rebases onto it. Different lines, no conflict."
        );
        assert_eq!(
            settled(Agreed::Order, true).agreed("dry-review", "states"),
            "dry-review lands first; states rebases onto it. Same lines: states resolves the conflict."
        );
        assert_eq!(
            settled(Agreed::BuildsOn, false).agreed("ios-office", "states"),
            "ios-office lands first; states builds on its branch."
        );
        assert_eq!(
            settled(Agreed::Leaves, false).agreed("ios-office", "states"),
            "states leaves them to ios-office."
        );
    }

    #[test]
    fn a_wakes_files_are_named_two_then_how_many_more() {
        let paths = |n: usize| (0..n).map(|at| format!("f{at}.rs")).collect::<Vec<_>>();
        let woke = |n| Woke::new(What::Overlap, By::Agent).with_paths(&paths(n));
        assert_eq!(woke(0).files_said(), None);
        assert_eq!(woke(2).files_said().as_deref(), Some("f0.rs and f1.rs"));
        assert_eq!(
            woke(5).files_said().as_deref(),
            Some("f0.rs, f1.rs and 3 more")
        );
        // Past the most it carries, it still counts them all.
        let many = woke(PATHS_MAX + 4);
        assert_eq!(many.paths.len(), PATHS_MAX);
        assert_eq!(
            many.files_said(),
            Some(format!("f0.rs, f1.rs and {} more", PATHS_MAX + 2))
        );
    }

    fn build(state: State, landing: bool) -> Woke {
        Woke {
            build: Some("612".into()),
            state: Some(state),
            branch: Some("main-fix".into()),
            landing,
            ..Woke::new(What::Build, By::Ci)
        }
    }

    #[test]
    fn a_wake_is_said_in_the_chat_whose_message_caused_it_and_any_other_in_the_room() {
        let said = |what, by, channel: Option<&str>| Woke {
            from: Some("rajesh".into()),
            channel: channel.map(str::to_owned),
            ..Woke::new(what, by)
        };
        let named = said(What::Mentioned, By::Person, Some("#general"));
        assert_eq!(named.chat(), Some(Chat::Channel("#general")));
        assert!(named.in_its_chat("#General"));
        assert!(!named.in_its_chat("#agents"));
        assert!(!named.in_its_chat("m3-mac/cc-1"));
        for what in [What::Replied, What::Posted, What::Reacted] {
            assert_eq!(
                said(what, By::Agent, Some("#agents")).chat(),
                Some(Chat::Channel("#agents"))
            );
        }
        // A reaction given in a direct conversation, and a person's direct message.
        assert_eq!(
            said(What::Reacted, By::Person, Some("m3-mac")).chat(),
            Some(Chat::Direct("rajesh"))
        );
        let wrote = said(What::Wrote, By::Person, None);
        assert_eq!(wrote.chat(), Some(Chat::Direct("rajesh")));
        assert!(wrote.in_its_chat("m3-mac/cc-1"));
        assert!(wrote.in_its_chat("fixer"));
        assert!(!wrote.in_its_chat("#agents"));
    }

    #[test]
    fn a_wake_no_chat_caused_is_said_in_the_room() {
        let said = |what, by, channel: Option<&str>| Woke {
            from: Some("rajesh".into()),
            channel: channel.map(str::to_owned),
            ..Woke::new(what, by)
        };
        // What no chat caused, CI's and zirc's word, and what another agent sent it directly.
        for woke in [
            build(State::Failed, true),
            said(What::Asked, By::Agent, None),
            said(What::Noted, By::Agent, None),
            said(What::Reacted, By::Agent, Some("m3-mac")),
            said(What::Mentioned, By::Ci, Some("#general")),
            said(What::Posted, By::Zirc, Some("#general")),
            said(What::Overlap, By::Agent, Some("#agents")),
            said(What::Intends, By::Agent, Some("#agents")),
            said(What::Committed, By::Agent, Some("#agents")),
            said(What::Decided, By::Person, Some("#decisions")),
            Woke::new(What::Reported, By::Zirc),
        ] {
            assert_eq!(woke.chat(), None, "{woke:?}");
            assert!(!woke.in_its_chat("#agents"));
        }
    }

    #[test]
    fn ci_says_how_the_build_went_and_colours_by_outcome() {
        let failed = build(State::Failed, true);
        assert_eq!(failed.words(None), "build 612 failed on main-fix");
        assert_eq!(failed.tone(), Tone::Failed);
        let landed = build(State::Passed, true);
        assert_eq!(
            landed.words(None),
            "CI landed its branch main-fix · build 612"
        );
        assert_eq!(landed.tone(), Tone::Passed);
        let passed = build(State::Passed, false);
        assert_eq!(passed.words(None), "build 612 passed on main-fix");
        assert_eq!(build(State::Running, true).tone(), Tone::Quiet);
        let named = Woke::new(What::Mentioned, By::Ci);
        assert_eq!(named.words(None), "CI has news for it");
        let broken = Woke {
            level: Some(Level::Broken),
            branch: Some("master".into()),
            ..Woke::new(What::State, By::Ci)
        };
        assert_eq!(broken.words(None), "the default branch is broken");
        assert_eq!(broken.tone(), Tone::Failed);
    }

    #[test]
    fn names_whoever_did_it_as_the_reader_knows_them() {
        let replied = Woke {
            from: Some("rajesh".into()),
            channel: Some("#agents".into()),
            ..Woke::new(What::Replied, By::Person)
        };
        assert_eq!(
            replied.words(Some("Rajesh Iyer")),
            "Rajesh Iyer replied in #agents"
        );
        assert_eq!(replied.tone(), Tone::Person);
        let asked = Woke::new(What::Asked, By::Agent);
        assert_eq!(asked.words(Some("replay-index")), "replay-index asked it");
        assert_eq!(asked.tone(), Tone::Agent);
    }

    #[test]
    fn its_event_reads_back_and_its_text_names_no_one() {
        let woke = Woke {
            from: Some("ada-mbp".into()),
            session: Some("cc-2".into()),
            branch: Some("login".into()),
            wake: Some("w1".into()),
            ..Woke::new(What::Landed, By::Agent)
        };
        let event = woke.event();
        assert_eq!(Woke::of(&event), Some(woke));
        let Event::Custom { text, .. } = &event else {
            panic!("a wake is a custom event");
        };
        assert_eq!(text, "woke: changes to its files landed");
        assert_eq!(Settled::of(&event), None);
    }

    #[test]
    fn a_newer_wake_still_reads() {
        let woke: Woke =
            serde_json::from_value(serde_json::json!({"what": "sang", "by": "choir", "later": 1}))
                .unwrap();
        assert_eq!((woke.what, woke.by), (What::Other, By::Zirc));
        // A state it doesn't know is none, and the rest still reads.
        let later: Woke = serde_json::from_value(
            serde_json::json!({"what": "build", "by": "ci", "state": "paused", "build": "7"}),
        )
        .unwrap();
        assert_eq!((later.state, later.build.as_deref()), (None, Some("7")));
        assert_eq!(woke.words(None), "Zirc has news for it");
        assert_eq!(woke.tone(), Tone::Quiet);
    }

    #[test]
    fn the_first_wakes_note_says_what_happened() {
        use crate::onboarding::Note;
        let (title, body) = note_words(
            Note::FirstWake,
            "tls-rotation",
            &build(State::Failed, false).words(None),
        );
        assert_eq!(title, "This is a wake.");
        assert!(
            body.starts_with("Build 612 failed on main-fix, so Zirc woke tls-rotation: no polling"),
            "{body}"
        );
        assert_eq!(
            note_words(Note::FirstOverlap, "", "").0,
            "Your first overlap."
        );
    }

    fn side(session: &str, name: &str) -> Side {
        Side {
            machine: "ada-mbp".into(),
            session: session.into(),
            name: Some(name.into()),
        }
    }

    #[test]
    fn a_settled_overlap_says_who_lands_first_and_whether_it_conflicts() {
        let mut settled = Settled {
            first: side("cc-1", "tls-rotation"),
            second: side("cc-2", "replay-metrics"),
            paths: vec!["server/src/config.rs".into()],
            same_lines: false,
            agreed: Agreed::Order,
        };
        let event = settled.event();
        assert_eq!(Settled::of(&event), Some(settled.clone()));
        let Event::Custom { text, .. } = &event else {
            panic!("a settled overlap is a custom event");
        };
        assert_eq!(
            text,
            "overlap settled: tls-rotation lands first, replay-metrics rebases onto it: \
             server/src/config.rs (different lines, no conflict)"
        );
        assert_eq!(
            settled.sentences("tls-rotation", "replay-metrics").concat(),
            "replay-metrics and tls-rotation both change server/src/config.rs. Agreed: \
             tls-rotation lands first; replay-metrics rebases onto it. Different lines, no \
             conflict."
        );
        assert!(settled.between(("ada-mbp", "cc-2"), ("ADA-MBP", "cc-1")));
        assert!(!settled.between(("ada-mbp", "cc-2"), ("bob-mbp", "cc-1")));
        settled.same_lines = true;
        settled.paths = ["a", "b", "c", "d", "e"].map(String::from).to_vec();
        assert_eq!(settled.files(), "a, b, c and 2 more");
        assert_eq!(
            settled.sentences("one", "two")[3],
            "Same lines: two resolves the conflict."
        );
    }

    #[test]
    fn a_report_says_what_was_reported_and_its_item() {
        let report = crate::job_report::JobReport {
            build: Some("612".into()),
            ..crate::job_report::JobReport::new(
                "fixer",
                crate::job_report::Subject::Warning,
                "unused import",
            )
        };
        let woke = Woke::reported(&report);
        // Who found what, then the build; never its id, which only the holder's own watch
        // shows (the user's choice, 25 Nov 2026).
        assert_eq!(
            woke.words(None),
            "CI found a new warning, unused import · build 612"
        );
        assert_eq!(woke.heading("main-fix"), "main-fix woke as fixer:");
        // Called by its role already, as a session that holds one is: said once.
        assert_eq!(woke.heading("fixer"), "fixer woke:");
        let Event::Custom { text, .. } = woke.event() else {
            panic!("a wake's event");
        };
        assert_eq!(
            text,
            "woke as fixer: CI found a new warning, unused import · build 612"
        );
        assert_eq!(Woke::of(&woke.event()), Some(woke));
    }

    #[test]
    fn what_was_agreed_beyond_an_order_is_said_and_left_out_when_its_only_that() {
        let side = |session: &str| Side {
            machine: "ada-mbp".into(),
            session: session.into(),
            name: None,
        };
        let mut settled = Settled {
            first: side("cc-1"),
            second: side("cc-2"),
            paths: vec!["a.rs".into()],
            same_lines: true,
            agreed: Agreed::Order,
        };
        assert!(
            serde_json::to_value(&settled)
                .unwrap()
                .get("agreed")
                .is_none()
        );
        settled.agreed = Agreed::Leaves;
        assert_eq!(
            settled.event().human_text(),
            "overlap settled: cc-2 leaves a.rs to cc-1"
        );
        assert_eq!(
            settled.sentences("one", "two").concat(),
            "two and one both change a.rs. Agreed: two leaves them to one. one carries on there."
        );
        assert_eq!(Settled::of(&settled.event()), Some(settled.clone()));
        settled.agreed = Agreed::BuildsOn;
        assert_eq!(
            settled.event().human_text(),
            "overlap settled: cc-2 builds on cc-1's branch: a.rs"
        );
        assert_eq!(
            settled.sentences("one", "two")[2..].concat(),
            ". Agreed: two builds on one's branch. one lands first."
        );
    }

    /// CI's warning or flaky test is said as a chip or a line, never a card to handle; a
    /// tool's error is (the design review, 2 Dec 2026).
    #[test]
    fn a_ci_warning_or_flake_is_no_thing_to_handle_and_an_error_is() {
        use crate::job_report::{JobReport, Subject};
        let woke = |kind| Woke::reported(&JobReport::new("fixer", kind, "k"));
        assert!(!woke(Subject::Warning).to_handle());
        assert!(!woke(Subject::Flaky).to_handle());
        assert!(woke(Subject::Error).to_handle());
    }
}
