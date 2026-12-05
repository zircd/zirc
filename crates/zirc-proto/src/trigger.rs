//! What wakes something on its own, said once for whatever it wakes: a state ([`crate::state`])
//! being said, a time coming round (`every`), words someone says (`said`), a person's
//! reaction to a message (`reaction`), or a landing that changes some paths (`landed`).
//! A role ([`crate::roles`]) wakes its holder on them. What
//! a trigger is, the rules it keeps ([`Trigger::check`]), whether something that happened
//! matches it ([`Trigger::matches`]), when a time comes round ([`Schedule`], [`came_round`])
//! and how people read it ([`Trigger::words`]) are all here, so the sidecar, zirc.dev and
//! the apps never decide them twice.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::state::Level;

/// What wakes a role's holder on its own ([`crate::roles`]), each trigger one of: a state
/// ([`crate::state`]) being said, a time coming round (`every`), words someone says
/// (`said`), a person's reaction to a message (`reaction`), a landing that changes some
/// paths (`landed`), or a landing that fails there by its own fault (`failed`).
///
/// ```toml
/// state = "master"
/// level = "broken"
///
/// every = "7d"          # at least [`MIN_EVERY`]
/// day = "mon"           # with 7d alone; Thursdays without it
/// at = "09:00"          # UTC, when `every` is whole days; midnight without it
///
/// said = "refund"       # a person or an integration says it, as words of its own
///
/// reaction = "🐛"        # a person's, on a message
///
/// landed = ["server", "MODULE.bazel"]   # files, or everything under a directory
///
/// failed = ["web"]      # a landing's target failed there; "." for anywhere
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
// A field it doesn't know is refused, not ignored: a newer kind of trigger read without it
// would wake on more than it says. A listing leaves such a trigger out instead
// (`Definition::triggers`, read by `crate::lenient`), and so one with a level it doesn't know.
#[serde(deny_unknown_fields)]
#[ts(optional_fields)]
pub struct Trigger {
    /// The state's name, such as `master`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// The level that wakes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<Level>,
    /// Words that wake it when a person or an integration says them, whatever their case, as
    /// words of their own: `refund` isn't in `refunded`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    /// The reaction that wakes it when a person gives it to a message, such as `🐛`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reaction: Option<String>,
    /// Paths a landing changes to wake it: a file, or a directory for everything under
    /// it; `.` for any landing. As CI says what a landing changed ([`crate::ci::Data`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub landed: Vec<String>,
    /// Where a landing failing by its own fault wakes it ([`crate::ci::OWN_FAULTS`]): a
    /// failed target's package is one of these or under one; `.` for any such landing, a
    /// failure that names no target among them. Never a try.
    // Optional to TypeScript, as JSON leaves it out when empty: `landed` came first and every
    // reader writes it, `failed` none need to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub failed: Vec<String>,
    /// How often it wakes by itself, such as `1d` ([`seconds`]): at every whole multiple
    /// of it since 1 January 1970 UTC, so `1d` is each midnight and `6h` is 0, 6, 12 and 18.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub every: Option<String>,
    /// The time of day it wakes at, `HH:MM` in UTC, when `every` is whole days.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// The day of the week it wakes on, `mon` to `sun`, when `every` is `7d`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day: Option<String>,
    /// What to do when it wakes, in the words of whoever set it: what the holder is told
    /// after what woke it ([`Trigger::told`]). A schedule says it, as nothing else does
    /// (the user's choice for the job editor, 1 Dec 2026), any other may: required of one
    /// added or changed ([`Trigger::check_change`]), not of one set before it was asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instruction: Option<String>,
}

/// What a trigger is, by which of its fields it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerKind {
    /// `state`.
    State,
    /// `every`.
    Every,
    /// `said`.
    Said,
    /// `reaction`.
    Reaction,
    /// `landed`.
    Landed,
    /// `failed`.
    Failed,
}

/// The longest `said` is, in characters.
pub const MAX_SAID: usize = 80;

/// The longest an `instruction` is, in characters.
pub const MAX_INSTRUCTION: usize = 400;

/// Why a schedule added or changed without words is refused: what zirc.dev's editor says.
pub const SAY_WHAT_TO_DO: &str = "A schedule says what to do when it comes round: give it words.";

/// The most paths `landed` or `failed` names.
pub const MAX_LANDED: usize = 16;

impl TriggerKind {
    /// Every kind, in the order zirc.dev's form offers them.
    pub const ALL: [Self; 6] = [
        Self::Landed,
        Self::Failed,
        Self::Said,
        Self::Reaction,
        Self::State,
        Self::Every,
    ];

    /// What zirc.dev's Add a role form offers it as, before its fields are filled in: `someone
    /// says…`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::State => "a state changes…",
            Self::Every => "on a schedule…",
            Self::Said => "someone says…",
            Self::Reaction => "a reaction…",
            Self::Landed => "a landing changes…",
            Self::Failed => "a landing fails in…",
        }
    }

    /// The field of a trigger that makes it this kind, as a file writes it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::State => "state",
            Self::Every => "every",
            Self::Said => "said",
            Self::Reaction => "reaction",
            Self::Landed => "landed",
            Self::Failed => "failed",
        }
    }
}

/// Whether a landing that changed `changed` wakes a trigger on `paths`: a changed
/// file is one of them or under one; `.` is any landing. A changed path ending in `/` is a
/// directory CI named in place of the many files it changed there: anything in it may have.
#[must_use]
pub fn landed_under(paths: &[String], changed: &[String]) -> bool {
    let under = |path: &str, dir: &str| {
        path.strip_prefix(dir)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/') || dir.ends_with('/'))
    };
    paths.iter().any(|path| {
        let path = path.trim_end_matches('/');
        path == "."
            || changed.iter().any(|c| {
                under(c.trim_end_matches('/'), path) || (c.ends_with('/') && under(path, c))
            })
    })
}

/// The shortest `every` may be, in seconds: a role isn't a clock.
pub const MIN_EVERY: u64 = 300;

/// How long after its time an `every` may still wake, in seconds, as when the
/// server was restarting then: later, that time is passed over.
pub const EVERY_GRACE: u64 = 3600;

/// The days `day` may name, Monday first.
pub const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

/// A day, in seconds.
pub const DAY: u64 = 86_400;

/// When a trigger's `every` comes round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Schedule {
    /// How often, in seconds.
    pub every: u64,
    /// How long after each whole multiple of `every` since 1970, in seconds: its `at`, and
    /// its `day`.
    pub offset: u64,
}

impl Schedule {
    /// The time it last came round, at or before `now` (unix seconds); none before the first.
    #[must_use]
    pub fn last(&self, now: u64) -> Option<u64> {
        let since = now.checked_sub(self.offset)?;
        Some(since - since % self.every + self.offset)
    }

    /// The time it next comes round, after `now`.
    #[must_use]
    pub fn next(&self, now: u64) -> u64 {
        self.last(now).map_or(self.offset, |last| last + self.every)
    }
}

impl Trigger {
    /// Which kind it is.
    ///
    /// # Errors
    ///
    /// When it has none, or more than one, of the fields that say.
    pub fn kind(&self) -> Result<TriggerKind, String> {
        let has = [
            (self.state.is_some(), TriggerKind::State),
            (self.every.is_some(), TriggerKind::Every),
            (self.said.is_some(), TriggerKind::Said),
            (self.reaction.is_some(), TriggerKind::Reaction),
            (!self.landed.is_empty(), TriggerKind::Landed),
            (!self.failed.is_empty(), TriggerKind::Failed),
        ];
        let mut kinds = has.iter().filter(|(has, _)| *has).map(|(_, kind)| *kind);
        match (kinds.next(), kinds.next()) {
            (Some(kind), None) => Ok(kind),
            _ => Err(
                "a trigger has one of state, every, said, reaction, landed and failed".to_owned(),
            ),
        }
    }

    /// When it comes round, if it's one that does (`every`).
    ///
    /// # Errors
    ///
    /// What's wrong with its `every`, `at` or `day`.
    pub fn schedule(&self) -> Result<Option<Schedule>, String> {
        let Some(every) = &self.every else {
            return Ok(None);
        };
        let every = seconds(every)?;
        if every < MIN_EVERY {
            return Err(format!("every is at least {MIN_EVERY}s"));
        }
        let mut offset = 0;
        if let Some(at) = &self.at {
            let bad = || format!("at {at:?} isn't a time of day like 09:00");
            if every % DAY != 0 {
                return Err("at needs an every of whole days".to_owned());
            }
            let (hours, minutes) = at.split_once(':').ok_or_else(bad)?;
            let part = |text: &str, below: u64| {
                (text.len() == 2)
                    .then(|| text.parse::<u64>().ok())
                    .flatten()
                    .filter(|n| *n < below)
            };
            offset +=
                part(hours, 24).ok_or_else(bad)? * 3600 + part(minutes, 60).ok_or_else(bad)? * 60;
        }
        if let Some(day) = &self.day {
            if every != 7 * DAY {
                return Err("day needs an every of 7d".to_owned());
            }
            let index = DAYS
                .iter()
                .position(|d| d == day)
                .ok_or_else(|| format!("day {day:?} is none of {}", DAYS.join(", ")))?;
            // 1 January 1970 was a Thursday.
            offset += (index as u64 + 7 - 3) % 7 * DAY;
        }
        Ok(Some(Schedule { every, offset }))
    }
}

/// How many seconds `text` says, as every length of time is written ([`crate::duration`]),
/// such as `30m`: what a trigger's `every` takes.
///
/// # Errors
///
/// When it isn't one, or is 0.
pub fn seconds(text: &str) -> Result<u64, String> {
    crate::duration(text)
        .filter(|seconds| *seconds > 0)
        .ok_or_else(|| format!("{text:?} isn't a time like 90s, 30m, 2h, 2d or 1w"))
}

/// Something that happened, which a trigger may wake on. A time coming round is
/// [`came_round`]'s, as it happens without anyone saying so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Happened<'a> {
    /// The state `name` was said to be at `level`.
    State {
        /// The state, such as `master`.
        name: &'a str,
        /// How it stands.
        level: Level,
    },
    /// A person or an integration said `text`.
    Said {
        /// What they said.
        text: &'a str,
    },
    /// A person reacted with `reaction`.
    Reaction {
        /// The reaction, such as `🐛`.
        reaction: &'a str,
    },
    /// A landing changed `changed`, as CI says it ([`crate::ci::Data`]).
    Landed {
        /// The paths it changed.
        changed: &'a [String],
    },
    /// A landing failed by its own fault ([`crate::ci::OWN_FAULTS`]), in the packages of
    /// the targets that failed ([`failed_packages`]): none when CI named no target.
    Failed {
        /// The failed targets' packages, from the repository's root.
        packages: &'a [String],
    },
}

/// The packages of Bazel targets, `web` for `//web:e2e`, the root as `.`; a name that isn't
/// a label is left out.
#[must_use]
pub fn failed_packages<'a>(targets: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    targets
        .into_iter()
        .filter_map(|target| {
            let package = target.strip_prefix("//")?;
            let package = package.split_once(':').map_or(package, |(p, _)| p);
            Some(if package.is_empty() { "." } else { package }.to_owned())
        })
        .collect()
}

/// Whether `id` stands in `said` as a word of its own, not inside a longer name: `fix-flaky-7`
/// names `flaky-7`, and `flaky-17` doesn't.
#[must_use]
pub fn names_whole(said: &str, id: &str) -> bool {
    let apart = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    said.match_indices(id).any(|(at, _)| {
        apart(said[..at].chars().next_back()) && apart(said[at + id.len()..].chars().next())
    })
}

/// Whether a time `schedule` comes round on, last dealt with at `dealt`, has come round
/// again by `now`: the time to note as dealt with, and whether to act on it, which a time
/// more than [`EVERY_GRACE`] ago isn't, as when the server was away then: passed over, never
/// made up for. `None` when nothing has come round since.
#[must_use]
pub fn came_round(schedule: Schedule, dealt: Option<u64>, now: u64) -> Option<(u64, bool)> {
    let at = schedule.last(now)?;
    if dealt.is_some_and(|dealt| dealt >= at) {
        return None;
    }
    Some((at, now - at <= EVERY_GRACE))
}

impl Trigger {
    /// The rules a trigger keeps that need nothing but itself: one kind, with only what its
    /// kind has, each field as it may be. Its kind.
    ///
    /// # Errors
    ///
    /// What's wrong, in words for whoever wrote it.
    pub fn check(&self) -> Result<TriggerKind, String> {
        let kind = self.kind()?;
        let word = kind.word();
        if let Some(instruction) = &self.instruction
            && (instruction.trim().is_empty() || instruction.chars().count() > MAX_INSTRUCTION)
        {
            return Err(format!(
                "what to do is some words, {MAX_INSTRUCTION} characters at most"
            ));
        }
        self.schedule().map_err(|e| format!("a trigger: {e}"))?;
        if kind != TriggerKind::Every && (self.at.is_some() || self.day.is_some()) {
            return Err(format!(
                "the trigger on {word} has at or day, which only every has"
            ));
        }
        if kind != TriggerKind::State && self.level.is_some() {
            return Err(format!(
                "a trigger with {word} has a level, which only a state has"
            ));
        }
        match kind {
            TriggerKind::State => {
                let state = self.state.as_deref().unwrap_or_default();
                if let Some(why) = crate::state::check_name(state) {
                    return Err(why.to_owned());
                }
                if self.level.is_none() {
                    return Err(format!("the trigger on {state:?} needs a level"));
                }
            }
            TriggerKind::Said => {
                let said = self.said.as_deref().unwrap_or_default();
                if said.trim().is_empty() || said.chars().count() > MAX_SAID || said.contains('\n')
                {
                    return Err(format!(
                        "said is some words on a line, {MAX_SAID} characters at most"
                    ));
                }
            }
            TriggerKind::Reaction => {
                let reaction = self.reaction.as_deref().unwrap_or_default();
                if reaction.is_empty() || reaction.chars().count() > 8 || reaction.contains(' ') {
                    return Err(format!("reaction {reaction:?} isn't one reaction"));
                }
                if ["👍", "👎"].contains(&reaction) {
                    return Err("👍 and 👎 answer an approval: choose another reaction".to_owned());
                }
            }
            TriggerKind::Landed | TriggerKind::Failed => {
                let paths = if kind == TriggerKind::Landed {
                    &self.landed
                } else {
                    &self.failed
                };
                if paths.len() > MAX_LANDED {
                    return Err(format!("{word} names more than {MAX_LANDED} paths"));
                }
                if let Some(bad) = paths.iter().find(|p| {
                    p.is_empty()
                        || p.starts_with('/')
                        || p.contains(['*', '\n'])
                        || p.contains("..")
                }) {
                    return Err(format!(
                        "{word} names {bad:?}, which isn't a file or directory from the \
                         repository's root (no patterns: a directory is everything under it)"
                    ));
                }
            }
            TriggerKind::Every => {}
        }
        Ok(kind)
    }

    /// Whether `happened` is what it wakes on. A time coming round is [`came_round`]'s.
    #[must_use]
    pub fn matches(&self, happened: &Happened<'_>) -> bool {
        match *happened {
            Happened::State { name, level } => {
                self.state.as_deref() == Some(name) && self.level == Some(level)
            }
            Happened::Said { text } => self
                .said
                .as_deref()
                .is_some_and(|said| names_whole(&text.to_lowercase(), &said.to_lowercase())),
            Happened::Reaction { reaction } => self.reaction.as_deref() == Some(reaction),
            Happened::Landed { changed } => {
                !self.landed.is_empty() && landed_under(&self.landed, changed)
            }
            Happened::Failed { packages } => {
                !self.failed.is_empty()
                    && (self.failed.iter().any(|p| p.trim_end_matches('/') == ".")
                        || landed_under(&self.failed, packages))
            }
        }
    }

    /// What its holder is told when it wakes: what woke it, then what to do where it says,
    /// `every day at 09:00 UTC: post the day's notes in #agents`. The wake's record and
    /// line say this.
    #[must_use]
    pub fn told(&self) -> String {
        match self.instruction.as_deref().map(str::trim) {
            Some(instruction) if !instruction.is_empty() => {
                format!("{}: {instruction}", self.words())
            }
            _ => self.words(),
        }
    }

    /// The rule [`Trigger::check`] can't keep alone: a schedule added or changed says what
    /// to do, where `before` are the triggers its job had. One set before it was asked, kept
    /// as it was, keeps waking with what the job does.
    ///
    /// # Errors
    ///
    /// [`SAY_WHAT_TO_DO`], for a schedule new or changed without words.
    pub fn check_change(&self, before: &[Trigger]) -> Result<(), String> {
        if self.every.is_some() && self.instruction.is_none() && !before.contains(self) {
            return Err(SAY_WHAT_TO_DO.to_owned());
        }
        Ok(())
    }

    /// What it wakes on, as people read it after "Wakes on" or "Starts when": `master is
    /// broken`, `someone says "refund"`, `someone reacts 🐛`, `a landing changes server/`,
    /// `every day at 09:00 UTC`. [`WORDS`] filled in.
    #[must_use]
    pub fn words(&self) -> String {
        let Ok(kind) = self.kind() else {
            return String::new();
        };
        let template = WORDS
            .iter()
            .find(|(word, _)| *word == kind.word())
            .map_or("", |(_, template)| *template);
        let every = self
            .every
            .as_deref()
            .map(duration_words)
            .unwrap_or_default();
        let every = every
            .strip_prefix("a ")
            .or_else(|| every.strip_prefix("an "))
            .unwrap_or(&every);
        let mut words = template
            .replace(
                "{state}",
                &crate::ci::state_in_sentence(self.state.as_deref().unwrap_or_default()),
            )
            .replace("{level}", self.level.map_or("", Level::word))
            .replace("{said}", self.said.as_deref().unwrap_or_default())
            .replace("{reaction}", self.reaction.as_deref().unwrap_or_default())
            .replace("{landed}", &paths_words(&self.landed))
            .replace("{failed}", &paths_words(&self.failed))
            .replace("{every}", every);
        if let Some(day) = &self.day {
            words += &EVERY_DAY.replace("{day}", day_name(day));
        }
        if let Some(at) = &self.at {
            words += &EVERY_AT.replace("{at}", at);
        }
        words
    }
}

/// How each kind of trigger is said ([`Trigger::words`]), by its word ([`TriggerKind::word`]),
/// `{field}` standing for its field's value: said here once, and to readers that can't run
/// this crate as TypeScript ([`typescript`]).
pub const WORDS: [(&str, &str); 6] = [
    ("state", "{state} is {level}"),
    ("every", "every {every}"),
    ("said", "someone says \"{said}\""),
    ("reaction", "someone reacts {reaction}"),
    ("landed", "a landing changes {landed}"),
    ("failed", "a landing fails in {failed}"),
];

/// What an `every` with a `day` adds to its words.
pub const EVERY_DAY: &str = " on {day}";

/// What an `every` with an `at` adds to its words.
pub const EVERY_AT: &str = " at {at} UTC";

/// Each unit a length of time is written in ([`crate::duration`]), with its name.
pub const UNITS: [(char, &str); 5] = [
    ('s', "second"),
    ('m', "minute"),
    ('h', "hour"),
    ('d', "day"),
    ('w', "week"),
];

/// The days [`DAYS`] name, in full.
pub const DAY_NAMES: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// A duration as a trigger writes one (`15m`, `1d`), in words: `15 minutes`, `a day`; as
/// written when it isn't one.
#[must_use]
pub fn duration_words(text: &str) -> String {
    let text = text.trim();
    let Some(unit) = text.chars().last() else {
        return String::new();
    };
    let count = &text[..text.len() - unit.len_utf8()];
    let Some((_, name)) = UNITS.iter().find(|(u, _)| *u == unit) else {
        return text.to_owned();
    };
    if count.is_empty() || !count.bytes().all(|b| b.is_ascii_digit()) {
        return text.to_owned();
    }
    // Whole weeks of days are said as weeks: `7d` is a week, `14d` 2 weeks (the design
    // review, 1 Dec 2026: "every 7 days on Monday"). zirc.dev's trigger-words.ts says the same.
    if *name == "day"
        && let Ok(days) = count.parse::<u64>()
        && days > 0
        && days % 7 == 0
    {
        return duration_words(&format!("{}w", days / 7));
    }
    if count == "1" {
        let article = if unit == 'h' { "an" } else { "a" };
        format!("{article} {name}")
    } else {
        format!("{count} {name}s")
    }
}

/// The day `day` names ([`DAYS`]) in full: `Monday` for `mon`; as written when it's none.
fn day_name(day: &str) -> &str {
    DAYS.iter()
        .position(|d| *d == day)
        .map_or(day, |i| DAY_NAMES[i])
}

/// How a trigger's path `.`, anywhere in the repository, reads in its words: `a landing fails in
/// the repository`, never `in .` (Test Maintainer's, 5 Dec 2026).
pub const ANYWHERE: &str = "the repository";

/// A trigger's paths as its words list them: `web, crates`, with `.` as [`ANYWHERE`].
/// zirc.dev's trigger-words.ts reads them so too (a copy: change both).
fn paths_words(paths: &[String]) -> String {
    paths
        .iter()
        .map(|path| {
            if path.trim_end_matches('/') == "." {
                ANYWHERE
            } else {
                path.as_str()
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The TypeScript readers that can't run this crate say triggers with: [`Trigger`], and
/// [`WORDS`] with what fills them.
#[must_use]
pub fn typescript(config: &ts_rs::Config) -> Vec<String> {
    let json = |value: serde_json::Value| value.to_string();
    vec![
        Trigger::decl(config),
        Level::decl(config),
        format!(
            "const TRIGGER_WORDS: Record<string, string> = {};",
            json(
                WORDS
                    .iter()
                    .map(|(k, v)| (k.to_string(), serde_json::Value::from(*v)))
                    .collect::<serde_json::Map<_, _>>()
                    .into()
            )
        ),
        format!("const TRIGGER_EVERY_DAY = {EVERY_DAY:?};"),
        format!("const TRIGGER_ANYWHERE = {ANYWHERE:?};"),
        format!("const TRIGGER_EVERY_AT = {EVERY_AT:?};"),
        format!(
            "const DURATION_UNITS: Record<string, string> = {};",
            json(
                UNITS
                    .iter()
                    .map(|(k, v)| (k.to_string(), serde_json::Value::from(*v)))
                    .collect::<serde_json::Map<_, _>>()
                    .into()
            )
        ),
        format!(
            "const TRIGGER_KINDS: readonly {{ kind: \"state\" | \"every\" | \"said\" | \"reaction\" | \"landed\" | \"failed\"; label: string }}[] = {};",
            json(
                TriggerKind::ALL
                    .iter()
                    .map(|k| serde_json::json!({"kind": k.word(), "label": k.label()}))
                    .collect::<Vec<_>>()
                    .into()
            )
        ),
        format!(
            "const STATE_LEVELS: readonly StateLevel[] = {};",
            json(
                Level::ALL
                    .iter()
                    .map(|l| l.word())
                    .collect::<Vec<_>>()
                    .into()
            )
        ),
        format!("const TRIGGER_DAYS = {};", json(DAYS.into())),
        format!("const DAY_NAMES = {};", json(DAY_NAMES.into())),
    ]
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_schedule_added_or_changed_says_what_to_do_and_one_set_before_keeps_on() {
        use super::{SAY_WHAT_TO_DO, Trigger};
        let daily = Trigger {
            state: None,
            level: None,
            said: None,
            reaction: None,
            landed: Vec::new(),
            failed: Vec::new(),
            every: Some("1d".into()),
            at: Some("09:00".into()),
            day: None,
            instruction: None,
        };
        // Added without words: refused; with them, told after what woke it.
        assert_eq!(daily.check_change(&[]), Err(SAY_WHAT_TO_DO.to_owned()));
        let told = Trigger {
            instruction: Some("Post the day's notes in #agents.".into()),
            ..daily.clone()
        };
        assert_eq!(told.check_change(&[]), Ok(()));
        assert_eq!(told.check(), Ok(super::TriggerKind::Every));
        assert_eq!(
            told.told(),
            format!("{}: Post the day's notes in #agents.", daily.words())
        );
        // Set before it was asked and kept as it was: it keeps waking, told what woke it.
        assert_eq!(daily.check_change(std::slice::from_ref(&daily)), Ok(()));
        assert_eq!(daily.told(), daily.words());
        // Changed, its time moved: it says what to do now.
        let moved = Trigger {
            at: Some("10:00".into()),
            ..daily.clone()
        };
        assert_eq!(
            moved.check_change(std::slice::from_ref(&daily)),
            Err(SAY_WHAT_TO_DO.to_owned())
        );
        // Any other trigger may say it, and needn't.
        let broken = Trigger {
            state: Some(crate::ci::DEFAULT_BRANCH_STATE.into()),
            level: Some(crate::state::Level::Broken),
            every: None,
            at: None,
            ..daily.clone()
        };
        assert_eq!(broken.check_change(&[]), Ok(()));
        // Blank words are none.
        let blank = Trigger {
            instruction: Some("  ".into()),
            ..daily
        };
        assert!(blank.check().is_err());
    }

    #[test]
    fn the_default_branch_reads_as_one_phrase_wherever_it_wakes_a_role() {
        // A trigger's words and a fixer's own (crate::coworkers::DEFAULT_BRANCH_BREAKING) are
        // one phrase, as both show on a job's page (the design review, 1 Dec 2026).
        let broken = trigger(
            serde_json::json!({"state": crate::ci::DEFAULT_BRANCH_STATE, "level": "broken"}),
        );
        assert_eq!(broken.words(), crate::coworkers::DEFAULT_BRANCH_BREAKING);
    }

    use super::*;

    fn trigger(toml_like: serde_json::Value) -> Trigger {
        serde_json::from_value(toml_like).unwrap()
    }

    #[test]
    fn matches_what_happened_of_its_kind() {
        let broken = trigger(serde_json::json!({"state": "master", "level": "broken"}));
        assert!(broken.matches(&Happened::State {
            name: "master",
            level: Level::Broken
        }));
        assert!(!broken.matches(&Happened::State {
            name: "master",
            level: Level::Ok
        }));
        let said = trigger(serde_json::json!({"said": "Refund"}));
        assert!(said.matches(&Happened::Said {
            text: "a refund please"
        }));
        assert!(!said.matches(&Happened::Said { text: "refunded" }));
        let landed = trigger(serde_json::json!({"landed": ["server"]}));
        let changed = ["server/src/main.rs".to_owned()];
        assert!(landed.matches(&Happened::Landed { changed: &changed }));
        assert!(!broken.matches(&Happened::Landed { changed: &changed }));
        let bug = trigger(serde_json::json!({"reaction": "🐛"}));
        assert!(bug.matches(&Happened::Reaction { reaction: "🐛" }));
    }

    #[test]
    fn a_failed_landing_wakes_where_its_targets_failed_or_anywhere_with_a_dot() {
        // `.` alone hears a failure that names no target.
        let web = trigger(serde_json::json!({"failed": ["web"]}));
        let anywhere = trigger(serde_json::json!({"failed": ["."]}));
        // Not a package under oss/: the public tree's export rewrites its labels.
        let packages = failed_packages(["//web:e2e", "//deploy/ci:test", "not a label"]);
        assert_eq!(packages, ["web", "deploy/ci"]);
        assert_eq!(failed_packages(["//:lint"]), ["."]);
        assert!(web.matches(&Happened::Failed {
            packages: &packages
        }));
        assert!(!web.matches(&Happened::Failed {
            packages: &["webapp".to_owned()]
        }));
        assert!(!web.matches(&Happened::Failed { packages: &[] }));
        assert!(anywhere.matches(&Happened::Failed { packages: &[] }));
        let landed = trigger(serde_json::json!({"landed": ["web"]}));
        assert!(!landed.matches(&Happened::Failed {
            packages: &packages
        }));
        assert!(!web.matches(&Happened::Landed {
            changed: &["web/src/a.ts".to_owned()]
        }));
        assert_eq!(web.check(), Ok(TriggerKind::Failed));
        assert!(
            trigger(serde_json::json!({"failed": ["/web"]}))
                .check()
                .is_err()
        );
    }

    #[test]
    fn whole_weeks_of_days_are_said_as_weeks() {
        let words = |json| trigger(json).words();
        // Whole weeks of days, as weeks; anything else, as days.
        assert_eq!(duration_words("14d"), "2 weeks");
        assert_eq!(duration_words("7d"), "a week");
        assert_eq!(duration_words("10d"), "10 days");
        assert_eq!(words(serde_json::json!({"every": "1d"})), "every day");
    }

    #[test]
    fn says_what_it_wakes_on() {
        let words = |json| trigger(json).words();
        assert_eq!(
            words(serde_json::json!({"state": "master", "level": "broken"})),
            "the default branch is broken"
        );
        assert_eq!(
            words(serde_json::json!({"every": "1d", "at": "09:00"})),
            "every day at 09:00 UTC"
        );
        assert_eq!(
            words(serde_json::json!({"every": "7d", "day": "mon"})),
            "every week on Monday"
        );
        assert_eq!(
            words(serde_json::json!({"landed": ["server/"]})),
            "a landing changes server/"
        );
        assert_eq!(
            words(serde_json::json!({"failed": ["web", "oss/crates"]})),
            "a landing fails in web, oss/crates"
        );
        assert_eq!(
            words(serde_json::json!({"failed": ["."]})),
            "a landing fails in the repository"
        );
        assert_eq!(
            words(serde_json::json!({"said": "refund"})),
            "someone says \"refund\""
        );
        assert_eq!(duration_words("2h"), "2 hours");
        assert_eq!(duration_words("1h"), "an hour");
        assert_eq!(duration_words("soon"), "soon");
    }

    #[test]
    fn a_time_comes_round_once_and_not_after_its_grace() {
        let daily = Schedule {
            every: DAY,
            offset: 9 * 3600,
        };
        let nine = 20_773 * DAY + 9 * 3600;
        assert_eq!(came_round(daily, None, nine + 60), Some((nine, true)));
        assert_eq!(came_round(daily, Some(nine), nine + 60), None);
        assert_eq!(
            came_round(daily, None, nine + EVERY_GRACE + 1),
            Some((nine, false))
        );
    }
}
