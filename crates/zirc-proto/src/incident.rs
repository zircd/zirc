//! Incidents: the wakes a coworker had about one thing, drawn as one card in its conversation
//! (the user's choice, 27 Nov 2026, mock `FixerAfter`): the same alert, the same warning or
//! flaky target in CI, or the same issue, however often it woke the coworker, as one card with where it
//! came from (`ALERTS`, `CI`), a short title and detail worked out of the tool's words, how
//! often and when, and what the coworker said it did about it.
//!
//! A coworker says what it did about a wake in one line tied to it ([`Outcome`]): `zirc desk
//! say --about <id>`, which its sidecar says from the coworker's nick in the agents' room;
//! with `--done`, that it's finished with it, so a wake about it after that is a card of its
//! own. Explicit progress states also update the desk's durable work item.
//!
//! Every word a card says is decided here; the apps draw the cards zirc-chat makes of them.

use serde::{Deserialize, Serialize};

use crate::Event;
use crate::job_report::Subject;
use crate::woke::{Tone, Woke};

/// The kind of an outcome's event.
pub const OUTCOME_KIND: &str = "x-zirc/outcome";

/// The most characters a card's title keeps.
pub const TITLE_MAX: usize = 60;

/// The most characters a card's detail keeps.
pub const DETAIL_MAX: usize = 100;

/// The most characters an outcome keeps: one line.
pub const OUTCOME_MAX: usize = 300;

/// The lifecycle of work kept at a desk, independently of whether its wake was delivered.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum WorkStatus {
    /// Unfinished work available to the desk's holder.
    #[default]
    Open,
    /// The holder is doing it.
    Working,
    /// The holder awaits an answer or a named result.
    Waiting,
    /// Nothing remains for this occurrence.
    Done,
}

impl WorkStatus {
    /// The same status label in commands, cards and handovers.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Working => "Working",
            Self::Waiting => "Waiting",
            Self::Done => "Done",
        }
    }
}

impl std::str::FromStr for WorkStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "open" => Ok(Self::Open),
            "working" => Ok(Self::Working),
            "waiting" => Ok(Self::Waiting),
            "done" => Ok(Self::Done),
            _ => Err("status must be open, working, waiting or done".into()),
        }
    }
}

/// How a desk's holder ended what was reported, said with `--landed`, `--handed` or
/// `--nothing` on `zirc desk say --about`: what a day's summary groups a desk's work by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case", tag = "how")]
pub enum Ending {
    /// Fixed by what landed in this build.
    Landed {
        /// The build it landed in, by number.
        build: String,
    },
    /// Another session or desk took it.
    Handed {
        /// Who took it: a session or a desk, as it's named.
        to: String,
    },
    /// It needed nothing done.
    Nothing,
}

impl Ending {
    /// How it reads wherever an ending is shown: `Landed · build 15819`.
    #[must_use]
    pub fn words(&self) -> String {
        match self {
            Self::Landed { build } => format!("Landed · build {build}"),
            Self::Handed { to } => format!("Handed to {to}"),
            Self::Nothing => "Needed nothing".to_owned(),
        }
    }
}

/// What a coworker said it did about an incident: what an [`Event::Custom`] of
/// [`OUTCOME_KIND`] carries, said from the coworker's nick, its text the line itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Outcome {
    /// The job whose item it's about, such as `fixer`.
    pub role: String,
    /// The incident's key ([`key`]): an item's id, as the wake's line showed it in brackets.
    pub about: String,
    /// Whether it's done: the coworker is finished with it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub done: bool,
    /// Explicit work progress; absent on older messages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<WorkStatus>,
    /// How it ended, when it's done and the holder said how.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<Ending>,
}

impl Outcome {
    /// Its event, `text` being the line.
    ///
    /// # Panics
    /// Never: an outcome always serialises.
    #[must_use]
    pub fn event(&self, text: &str) -> Event {
        Event::Custom {
            kind: OUTCOME_KIND.to_owned(),
            data: serde_json::to_value(self).expect("an outcome serialises"),
            text: crate::clip_line(&self.line(text), OUTCOME_MAX),
        }
    }

    /// Its line: how it ended, or else how it stands, then what its holder said of it, if
    /// anything: the data says it without words (`Landed · build 15819`).
    #[must_use]
    pub fn line(&self, text: &str) -> String {
        let lead = self
            .ended
            .as_ref()
            .map(Ending::words)
            .or_else(|| self.status.map(|status| status.label().to_owned()));
        match (lead, text.trim()) {
            // Said without words, zircd sends the data's own line as the words, for the
            // conversation it's said in and for plain IRC: it isn't said twice.
            (Some(lead), said) if said.is_empty() || said == lead => lead,
            (Some(lead), text) => format!("{lead} · {text}"),
            (None, text) => text.to_owned(),
        }
    }

    /// The outcome `event` says, if it's one, with its line.
    #[must_use]
    pub fn of(event: &Event) -> Option<(Self, String)> {
        match event {
            Event::Custom { kind, data, text } if kind == OUTCOME_KIND => {
                let outcome: Self = serde_json::from_value(data.clone()).ok()?;
                Some((outcome, text.clone()))
            }
            _ => None,
        }
    }
}

/// Whether `kind` is an outcome's: it wakes no watch, and a room keeps it to Everything.
#[must_use]
pub fn is_kind(kind: &str) -> bool {
    kind == OUTCOME_KIND
}

/// The incident `woke` is about, by key: what was reported's id
/// ([`crate::job_report::item_id`]), whatever reported it: an alert, a warning or a
/// flaky test in CI, a tool's error or issue. `None` for any other wake, such as a build's,
/// which stays a line of its own.
#[must_use]
pub fn key(woke: &Woke) -> Option<String> {
    woke.report.as_ref().map(|reported| reported.id.clone())
}

/// What a card heads an incident with, from its first wake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Head {
    /// Where it came from, as its chip says it: `ALERTS`, `CI`, `SENTRY`.
    pub source: String,
    /// The chip's colour.
    pub tone: Tone,
    /// What it is, short: `web pod is failing`.
    pub title: String,
    /// What the tool said, cut to its gist: `Build option android_platforms has changed,
    /// discarding analysis cache`.
    pub detail: Option<String>,
    /// What names it, short, in monospace: `web-7ff4…`, `#412`.
    pub reference: Option<String>,
    /// What its tool's report says of where it is and how often, for the card's lines.
    pub facts: Facts,
}

/// What a tool's report says of an incident beyond its words, each only where it says it:
/// where to open it, and where and how often it happened ([`crate::job_report::JobReport`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    /// The tool, as people name it: `Sentry`, or who found it: `CI`.
    pub tool: Option<String>,
    /// Its page there.
    pub link: Option<String>,
    /// Where it happened, as the tool names it: `web`.
    pub app: Option<String>,
    /// How many times it has happened, where the tool counts.
    pub count: Option<u64>,
    /// When it first happened, in unix seconds.
    pub first_seen: Option<u64>,
    /// The release it happened in: `0.1.75`.
    pub release: Option<String>,
}

/// What follows the tool's name in a link to its page: `Sentry ↗`.
pub const OPENS: &str = "\u{2197}";

/// How many of an incident's wake times its wakes line says, the latest.
pub const WAKES_SAID: usize = 5;

/// The state an incident's last line starts with once its coworker said it's done.
pub const FIXED: &str = "Fixed";

/// The mark before [`FIXED`].
pub const FIXED_MARK: &str = "\u{2713}";

/// The mark before the coworker's name while it's on it: `● Grace is on it`.
pub const ON_IT: &str = "\u{25cf}";

/// What a card heads `woke`'s incident with, `None` for a wake that's no incident ([`key`]).
#[must_use]
pub fn head(woke: &Woke) -> Option<Head> {
    let tone = woke.tone();
    let reported = woke.report.as_ref()?;
    let report = &reported.report;
    let source = report
        .tool
        .map_or_else(|| report.kind.found_by(), |tool| tool.name())
        .to_uppercase();
    let facts = Facts {
        tool: Some(
            report
                .tool
                .map_or_else(|| report.kind.found_by(), |tool| tool.name())
                .to_owned(),
        ),
        link: report.link.clone(),
        app: report.app.clone(),
        count: report.count,
        first_seen: report.first_seen,
        release: report.release.clone(),
    };
    let summary = gist(&report.summary);
    let details = report.details.as_deref().map(gist);
    let (title, detail, reference) = match report.kind {
        Subject::Container => {
            let name = report.key.rsplit('/').next().unwrap_or(&report.key);
            let (pod, reason) = report
                .summary
                .split_once("'s pod ")
                .and_then(|(_, rest)| rest.split_once(": "))
                .map_or((None, report.summary.as_str()), |(pod, reason)| {
                    (Some(short_pod(pod)), reason)
                });
            let title = match reason.trim() {
                "OOMKilled" => format!("{name} pod ran out of memory"),
                "NotReady" => format!("{name} isn't ready"),
                _ => format!("{name} pod is failing"),
            };
            (title, details.or_else(|| Some(gist(reason))), pod)
        }
        Subject::Warning => {
            let title = match &report.build {
                Some(build) => format!("New warning in build {build}"),
                None => "New warning".to_owned(),
            };
            (title, Some(summary), None)
        }
        Subject::Flaky => {
            let detail = report
                .build
                .as_ref()
                .map(|build| format!("In build {build}"));
            ("Flaky test".to_owned(), detail, Some(report.key.clone()))
        }
        Subject::Error
        | Subject::Issue
        | Subject::Incident
        | Subject::PullRequest
        | Subject::Review
        | Subject::Dependency => (summary, details, report.reference.clone()),
        // How it stands, and why: `The default branch is broken`, `//web:e2e fails`. An
        // unknown tool's alert: its first line, then the rest.
        Subject::State | Subject::Alert => (summary, details, None),
    };
    Some(Head {
        source,
        tone,
        title: crate::clip(&crate::capitalised(&title), TITLE_MAX),
        detail: detail
            .filter(|detail| !detail.is_empty())
            .map(|detail| crate::clip(&crate::capitalised(&detail), DETAIL_MAX)),
        reference,
        facts,
    })
}

/// `text` cut to its gist, as a card says what a tool said: a level's prefix (`WARNING:`),
/// web addresses and an aside naming one gone, a Bazel flag or label by its last name
/// (`--@@rules_android+//flags:android_platforms` → `android_platforms`) and a pod's
/// generated name shortened (`web-7ff48bd49f-qgfqb` → `web-7ff4…`), on one line.
#[must_use]
pub fn gist(text: &str) -> String {
    let mut text = crate::clip_line(text, usize::MAX);
    for prefix in ["warning:", "error:", "info:", "debug:", "notice:"] {
        if text
            .get(..prefix.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
        {
            text = text[prefix.len()..].trim_start().to_owned();
        }
    }
    // An aside that points somewhere, `(this can be expensive, see https://…)`, closed or cut.
    while let Some(open) = text.find('(') {
        let close = text[open..]
            .find(')')
            .map_or(text.len(), |at| open + at + 1);
        if !text[open..close].contains("://") {
            break;
        }
        text.replace_range(open..close, "");
    }
    let words: Vec<String> = text
        .split_whitespace()
        .filter(|word| !word.contains("://"))
        .map(|word| {
            let (core, tail) = split_punctuation(word);
            format!("{}{tail}", short_word(core))
        })
        .collect();
    words
        .join(" ")
        .replace(" .", ".")
        .replace(" ,", ",")
        .replace(" ;", ";")
        .trim_end_matches([',', ';', ':', ' '])
        .to_owned()
}

/// `word` and the punctuation it ends with, apart.
fn split_punctuation(word: &str) -> (&str, &str) {
    let core = word.trim_end_matches([',', ';', '.', ':', ')']);
    (core, &word[core.len()..])
}

/// A Bazel flag or label by its last name, a pod's name shortened, anything else as it is.
fn short_word(word: &str) -> String {
    if word.contains("//") && word.starts_with("--") {
        let name = word.rsplit([':', '/']).next().unwrap_or(word);
        return name.to_owned();
    }
    short_pod(word)
}

/// A pod's name as a card shows it: its workload's name and the first four of its
/// replica set's hash, `web-7ff4…`; any other name as it is.
#[must_use]
pub fn short_pod(name: &str) -> String {
    let parts: Vec<&str> = name.rsplitn(3, '-').collect();
    if let [suffix, hash, base] = parts[..]
        && suffix.len() == 5
        && (8..=10).contains(&hash.len())
        && [suffix, hash].iter().all(|part| {
            part.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
        && hash.bytes().any(|b| b.is_ascii_digit())
        && !base.is_empty()
    {
        return format!("{base}-{}…", &hash[..4]);
    }
    name.to_owned()
}

/// One wake of an incident, or a quiet repeat of it, as its card keeps it for showing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// When, in milliseconds since 1970.
    pub at_ms: i64,
    /// The wake's words whole, as its line said them.
    pub words: String,
}

/// One incident: its wakes about one thing, and what its coworker said of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incident {
    /// Its key ([`key`]).
    pub key: String,
    /// What heads its card, from its first wake.
    pub head: Head,
    /// Its wakes, oldest first.
    pub seen: Vec<Seen>,
    /// Whether its coworker said it's done.
    pub done: bool,
    /// The coworker's latest word on it, and when.
    pub outcome: Option<(i64, String)>,
    /// When its coworker next spoke after it, for a wake that's no report: a question it
    /// answered, a build it saw (the user's choice, 1 Dec 2026: "→ answered 15:40"). Its
    /// next wake about the same thing is a card of its own.
    pub answered: Option<i64>,
    /// Whether its coworker's next words answer it ([`Incidents::spoke`]): a wake its
    /// reader keys ([`Incidents::woke_as`]), never a report's, which its coworker answers
    /// `--about`.
    pub answers: bool,
}

impl Incident {
    /// When its first wake was.
    #[must_use]
    pub fn first_ms(&self) -> i64 {
        self.seen.first().map_or(0, |seen| seen.at_ms)
    }

    /// Its card's link to the tool's page, its words and address: `Sentry ↗` (the user's
    /// choice, 1 Dec 2026: the source opens from the head, and names the tool, so no tag).
    #[must_use]
    pub fn link(&self) -> Option<(String, String)> {
        let facts = &self.head.facts;
        Some((
            format!("{} {OPENS}", facts.tool.as_deref()?),
            facts.link.clone()?,
        ))
    }

    /// Where and how often it happened, in a person's words, `clock` saying a time: `Web ·
    /// 3 times since 19:31 · in 0.1.75`; `None` where its tool said none of it.
    #[must_use]
    pub fn place(&self, clock: impl Fn(i64) -> String) -> Option<String> {
        let facts = &self.head.facts;
        let since = facts.first_seen.and_then(|at| {
            i64::try_from(at)
                .ok()
                .map(|at| clock(at.saturating_mul(1000)))
        });
        let often = match (facts.count, since) {
            (Some(n), Some(since)) => Some(format!(
                "{} since {since}",
                crate::times(u32::try_from(n).unwrap_or(u32::MAX))
            )),
            (Some(n), None) => Some(crate::times(u32::try_from(n).unwrap_or(u32::MAX))),
            (None, Some(since)) => Some(format!("since {since}")),
            (None, None) => None,
        };
        let parts: Vec<String> = [
            facts.app.as_deref().map(crate::capitalised),
            often,
            facts
                .release
                .as_ref()
                .map(|release| format!("in {release}")),
        ]
        .into_iter()
        .flatten()
        .collect();
        (!parts.is_empty()).then(|| parts.join(" \u{b7} "))
    }

    /// Its wakes in one muted line where there was more than one, `who` its coworker:
    /// `Woke Grace 3 times · 19:31 · 19:38 · 19:44` (the user's choice, 1 Dec 2026: always
    /// shown, none extra for one); the last [`WAKES_SAID`] times where there were more.
    #[must_use]
    pub fn wakes_line(&self, who: &str, clock: impl Fn(i64) -> String) -> Option<String> {
        (self.seen.len() > 1).then(|| {
            let n = u32::try_from(self.seen.len()).unwrap_or(u32::MAX);
            let skip = self.seen.len().saturating_sub(WAKES_SAID);
            let times: Vec<String> = self
                .seen
                .iter()
                .skip(skip)
                .map(|seen| clock(seen.at_ms))
                .collect();
            format!(
                "{} {} {} \u{b7} {}",
                crate::woke::WOKE_START,
                crate::capitalised(who),
                crate::times(n),
                times.join(" \u{b7} ")
            )
        })
    }

    /// How its last line starts, by how it stands: its mark, its words and its tone, `who`
    /// its coworker: `✓` `Fixed` once it said it's done, `●` `Grace is on it` once it said
    /// anything else (the user's choice, 1 Dec 2026: state first); `None` before. The mark
    /// apart, so an app draws it at the line's size (the iPhone, 2 Dec 2026).
    #[must_use]
    pub fn state(&self, who: &str) -> Option<(&'static str, String, crate::woke::Tone)> {
        self.outcome.as_ref()?;
        Some(if self.done {
            (FIXED_MARK, FIXED.to_owned(), crate::woke::Tone::Passed)
        } else {
            (
                ON_IT,
                format!("{} is on it", crate::capitalised(who)),
                crate::woke::Tone::Person,
            )
        })
    }
}

/// A conversation's incidents as they're read in, in time order.
#[derive(Debug, Clone, Default)]
pub struct Incidents {
    /// Every incident, by its first wake.
    pub all: Vec<Incident>,
}

impl Incidents {
    /// The incident `key` names.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Incident> {
        self.all.iter().find(|incident| incident.key == key)
    }

    fn get_mut(&mut self, key: &str) -> Option<&mut Incident> {
        self.all.iter_mut().find(|incident| incident.key == key)
    }

    /// Takes in `woke`, said at `at_ms` in `words`: it opens an incident or adds to the one
    /// its coworker isn't done with, or is none's. The key of the incident it went to, when
    /// it went to one: its line is then the card's.
    pub fn woke(&mut self, at_ms: i64, woke: &Woke, words: &str) -> Option<String> {
        let key = key(woke)?;
        let head = head(woke)?;
        Some(self.woke_as(at_ms, key, head, words, false))
    }

    /// Takes in a wake said at `at_ms` in `words`, about what `key` names and headed by
    /// `head` should it open a card: as [`Incidents::woke`] does, for a wake its reader keys
    /// itself, such as a question in a coworker's own conversation, which its coworker's next
    /// words answer when `answers`. The key it went to.
    pub fn woke_as(
        &mut self,
        at_ms: i64,
        key: String,
        head: Head,
        words: &str,
        answers: bool,
    ) -> String {
        let seen = Seen {
            at_ms,
            words: words.to_owned(),
        };
        if let Some(incident) = self
            .get_mut(&key)
            .filter(|incident| !incident.done && incident.answered.is_none())
        {
            incident.seen.push(seen);
        } else {
            // One its coworker was done with, or answered, come again, is one of its own.
            self.all.push(Incident {
                key: key.clone(),
                head,
                seen: vec![seen],
                done: false,
                outcome: None,
                answered: None,
                answers,
            });
        }
        key
    }

    /// Its coworker spoke at `at_ms`: every card still waiting on it, its wakes before then,
    /// is answered then.
    pub fn spoke(&mut self, at_ms: i64) {
        for incident in &mut self.all {
            let before = incident.seen.last().is_some_and(|seen| seen.at_ms <= at_ms);
            if incident.answers
                && before
                && !incident.done
                && incident.outcome.is_none()
                && incident.answered.is_none()
            {
                incident.answered = Some(at_ms);
            }
        }
    }

    /// Takes in `outcome`, the line `text` said at `at_ms`: the latest incident it's about
    /// has it, and is done when it says so. Whether one did.
    pub fn outcome(&mut self, at_ms: i64, outcome: &Outcome, text: &str) -> bool {
        let Some(incident) = self
            .all
            .iter_mut()
            .rev()
            .find(|incident| incident.key == outcome.about)
        else {
            return false;
        };
        incident.outcome = Some((at_ms, text.to_owned()));
        incident.done |= outcome.done;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::State;
    use crate::job_report::JobReport;
    use crate::woke::{By, What};

    fn pod() -> JobReport {
        JobReport {
            summary: "web/web's pod web-7ff48bd49f-qgfqb: Error".into(),
            ..JobReport::new("fixer", Subject::Container, "web/web")
        }
    }

    fn warning() -> JobReport {
        JobReport {
            build: Some("10819".into()),
            ..JobReport::new(
                "fixer",
                Subject::Warning,
                "WARNING: Build option --@@rules_android+//flags:android_platforms has changed, discarding analysis cache (this can be expensive, see https://bazel.build/advance",
            )
        }
    }

    #[test]
    fn a_state_is_headed_by_how_it_stands_and_why_and_is_one_item_broken_or_fine() {
        let state = |level, why: Option<&str>| crate::state::State {
            repo: "#monorepo".into(),
            name: crate::ci::DEFAULT_BRANCH_STATE.into(),
            level,
            why: why.map(str::to_owned),
            owner: None,
            link: None,
            until: None,
        };
        let broken = state(
            crate::state::Level::Broken,
            Some("//web:e2e fails since build 1008"),
        );
        let report = JobReport::state("fixer", &broken, None);
        let woke = Woke {
            level: Some(broken.level),
            report: Some(Box::new(crate::woke::Reported {
                status: None,
                id: report.id(),
                report: report.clone(),
            })),
            ..Woke::new(What::State, By::Ci)
        };
        let head = head(&woke).unwrap();
        assert_eq!(head.source, "CI");
        let stands = |level| crate::state::stands(crate::ci::DEFAULT_BRANCH_STATE, Some(level));
        assert_eq!(
            head.title,
            crate::capitalised(&stands(crate::state::Level::Broken))
        );
        assert_eq!(
            head.detail.as_deref(),
            Some("//web:e2e fails since build 1008")
        );
        assert_eq!(head.tone, Tone::Failed);
        let fine = JobReport::state(
            "fixer",
            &state(crate::state::Level::Ok, None),
            Some("monorepo"),
        );
        assert_eq!(fine.id(), report.id());
        assert_eq!(fine.words(), stands(crate::state::Level::Ok));
        // Nobody reports one: no job's form, and no `zirc report`, offers it.
        assert!(!Subject::ALL.contains(&Subject::State));
    }

    /// A wake its reader keys folds into the card about the same thing until its coworker
    /// next speaks; after that, the same thing again is a card of its own (the user's choice,
    /// 1 Dec 2026).
    #[test]
    fn a_keyed_wake_folds_until_its_coworker_speaks() {
        let head = || Head {
            source: "BUILD".into(),
            tone: Tone::Failed,
            title: "master fails".into(),
            detail: None,
            reference: None,
            facts: Facts::default(),
        };
        let mut incidents = Incidents::default();
        incidents.woke_as(1, "build:master".into(), head(), "one", true);
        incidents.woke_as(2, "build:master".into(), head(), "two", true);
        assert_eq!(incidents.all.len(), 1);
        incidents.spoke(3);
        assert_eq!(incidents.all[0].answered, Some(3));
        incidents.woke_as(4, "build:master".into(), head(), "three", true);
        assert_eq!(incidents.all.len(), 2);
        // A report's card waits for its coworker's word about it.
        incidents.woke_as(5, "item".into(), head(), "four", false);
        incidents.spoke(6);
        assert_eq!(incidents.all[2].answered, None);
    }

    #[test]
    fn a_pod_alert_is_headed_by_its_workload_and_short_pod() {
        let head = head(&Woke::reported(&pod())).unwrap();
        assert_eq!(head.source, "ALERTS");
        assert_eq!(head.title, "Web pod is failing");
        assert_eq!(head.reference.as_deref(), Some("web-7ff4…"));
        assert_eq!(head.detail.as_deref(), Some("Error"));
    }

    #[test]
    fn a_long_bazel_warning_is_cut_to_its_gist() {
        let head = head(&Woke::reported(&warning())).unwrap();
        assert_eq!(head.source, "CI");
        assert_eq!(head.title, "New warning in build 10819");
        assert_eq!(
            head.detail.as_deref(),
            Some("Build option android_platforms has changed, discarding analysis cache")
        );
    }

    #[test]
    fn gist_keeps_ordinary_words_and_names() {
        assert_eq!(gist("unused import `N`"), "unused import `N`");
        assert_eq!(gist("see https://a.b/c for more."), "see for more.");
        assert_eq!(gist("cache (see https://x.y/z)."), "cache.");
        assert_eq!(short_pod("ergo-0"), "ergo-0");
        assert_eq!(short_pod("my-app-5d4f8b7c9d-x2k9p"), "my-app-5d4f…");
    }

    #[test]
    fn wakes_about_one_thing_are_one_incident_counted_with_one_time() {
        let mut incidents = Incidents::default();
        let item = pod();
        let words = Woke::reported(&item).words(None);
        let at = |minutes: i64| minutes * 60_000;
        assert!(
            incidents
                .woke(at(0), &Woke::reported(&item), &words)
                .is_some()
        );
        let other = warning();
        incidents.woke(at(1), &Woke::reported(&other), "w");
        for minute in [3, 5, 8] {
            incidents.woke(at(minute), &Woke::reported(&item), &words);
        }
        assert_eq!(incidents.all.len(), 2);
        let incident = incidents.get(&item.id()).unwrap();
        assert_eq!(incident.seen.len(), 4);
        assert_eq!(incident.first_ms(), 0);
        let clock = |ms: i64| format!("20:{:02}", 33 + ms / 60_000);
        assert_eq!(
            incident.wakes_line("fixer", clock).as_deref(),
            Some("Woke Fixer 4 times \u{b7} 20:33 \u{b7} 20:36 \u{b7} 20:38 \u{b7} 20:41")
        );
        assert_eq!(
            incidents
                .get(&other.id())
                .unwrap()
                .wakes_line("fixer", clock),
            None
        );
    }

    #[test]
    fn an_outcome_s_data_is_its_line_and_leads_what_is_said() {
        let plain = Outcome {
            role: "fixer".into(),
            about: "484a8244".into(),
            done: true,
            status: None,
            ended: None,
        };
        let landed = Outcome {
            ended: Some(Ending::Landed {
                build: "15819".into(),
            }),
            ..plain.clone()
        };
        let ended = |_: Option<Ending>| plain.clone();
        // The data is the line when nothing's said with it, and leads what is.
        assert_eq!(landed.line(""), "Landed · build 15819");
        assert_eq!(landed.line("Landed · build 15819"), "Landed · build 15819");
        assert_eq!(
            landed.line("with its test"),
            "Landed · build 15819 · with its test"
        );
        let working = Outcome {
            done: false,
            status: Some(WorkStatus::Working),
            ..ended(None)
        };
        assert_eq!(working.line(" "), "Working");
        assert_eq!(ended(None).line("as before"), "as before");
    }

    #[test]
    fn an_outcome_says_how_it_ended_and_one_without_reads_as_before() {
        let ended = |ended| Outcome {
            role: "fixer".into(),
            about: "484a8244".into(),
            done: true,
            status: None,
            ended,
        };
        let landed = ended(Some(Ending::Landed {
            build: "15819".into(),
        }));
        let Event::Custom { data, .. } = landed.event("The tooltip fix landed") else {
            panic!("an outcome is a custom event");
        };
        assert_eq!(data["ended"]["how"], "landed");
        assert_eq!(data["ended"]["build"], "15819");
        let (read, _) = Outcome::of(&landed.event("The tooltip fix landed")).unwrap();
        assert_eq!(read, landed);
        // One said before endings were: no `ended` at all.
        let old = serde_json::json!({"role": "fixer", "about": "484a8244", "done": true});
        assert_eq!(serde_json::from_value::<Outcome>(old).unwrap(), ended(None));
        let Event::Custom { data, .. } = ended(None).event("x") else {
            panic!("an outcome is a custom event");
        };
        assert!(data.get("ended").is_none());
        let words = |ending: Ending| ending.words();
        assert_eq!(
            words(Ending::Landed {
                build: "15819".into()
            }),
            "Landed · build 15819"
        );
        assert_eq!(
            words(Ending::Handed {
                to: "oncall".into()
            }),
            "Handed to oncall"
        );
        assert_eq!(words(Ending::Nothing), "Needed nothing");
    }

    #[test]
    fn an_outcome_goes_on_its_incident_and_one_after_done_is_new() {
        let mut incidents = Incidents::default();
        let item = warning();
        incidents.woke(0, &Woke::reported(&item), "w");
        let outcome = Outcome {
            status: None,
            ended: None,
            role: "fixer".into(),
            about: item.id(),
            done: true,
        };
        let (read, text) = Outcome::of(&outcome.event("Not a failure.")).unwrap();
        assert!(incidents.outcome(5, &read, &text));
        let incident = incidents.get(&item.id()).unwrap();
        assert_eq!(incident.outcome, Some((5, "Not a failure.".into())));
        assert!(incident.done);
        assert!(!incidents.outcome(
            6,
            &Outcome {
                about: "nope".into(),
                ..outcome
            },
            "x"
        ));
        incidents.woke(7, &Woke::reported(&item), "again");
        assert_eq!(incidents.all.len(), 2);
        assert!(!incidents.all[1].done);
    }

    #[test]
    fn only_a_report_is_an_incident() {
        let build = Woke {
            build: Some("612".into()),
            state: Some(State::Failed),
            ..Woke::new(What::Build, By::Ci)
        };
        assert_eq!(key(&build), None);
        assert_eq!(key(&Woke::new(What::Wrote, By::Person)), None);
    }

    /// A Sentry error's card's lines, as the user chose them (1 Dec 2026): the tool's page
    /// from the head, where and how often in a person's words, the wakes in one line, and
    /// the state first.
    fn sentry_incident() -> Incident {
        let head = Head {
            source: "SENTRY".into(),
            tone: Tone::Failed,
            title: "Unreachable code".into(),
            detail: None,
            reference: None,
            facts: Facts {
                tool: Some("Sentry".into()),
                link: Some("https://sentry.io/i/1".into()),
                app: Some("web chat".into()),
                count: Some(3),
                first_seen: Some(60),
                release: Some("0.1.75".into()),
            },
        };
        let mut incidents = Incidents::default();
        for at in [60_000, 120_000, 180_000] {
            incidents.woke_as(at, "sentry:1".into(), head.clone(), "woke", false);
        }
        incidents.all.remove(0)
    }

    #[test]
    fn a_sentry_cards_lines_say_where_how_often_and_how_it_stands() {
        let clock = |ms: i64| format!("t{}", ms / 1000);
        let mut incident = sentry_incident();
        assert_eq!(
            incident.link(),
            Some(("Sentry \u{2197}".into(), "https://sentry.io/i/1".into()))
        );
        assert_eq!(
            incident.place(clock).as_deref(),
            Some("Web chat \u{b7} 3 times since t60 \u{b7} in 0.1.75")
        );
        assert_eq!(
            incident.wakes_line("Grace", clock).as_deref(),
            Some("Woke Grace 3 times \u{b7} t60 \u{b7} t120 \u{b7} t180")
        );
        assert_eq!(incident.state("grace"), None);
        incident.outcome = Some((200_000, "Looking".into()));
        assert_eq!(
            incident.state("grace"),
            Some((ON_IT, "Grace is on it".into(), Tone::Person))
        );
        incident.done = true;
        assert_eq!(
            incident
                .state("grace")
                .map(|(mark, words, _)| (mark, words)),
            Some((FIXED_MARK, FIXED.to_owned()))
        );
    }
}
