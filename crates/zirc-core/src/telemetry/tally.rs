//! The day's `zirc` commands, counted where they run and sent as one event once the day is
//! over ([`Event::CommandsDaily`]), where each used to be an event of its own: 60,313 in a
//! week on 1 Dec 2026, 97% of them one Mac's own agents and scripts.
//!
//! Each command appends one short line, its name and who ran it, to the day's file in the
//! analytics directory, `commands-<day>.tally`. A file rather than zircd's memory over its
//! socket: commands run when zircd doesn't (`zirc login`, `zirc status`, the ones that say
//! how to start it), a count kept by zircd is lost when it restarts, as an update does, and
//! the count is taken before the command has connected to anything, so it costs it no
//! round trip. An append of one line, far shorter than a pipe's buffer, to a file opened
//! for appending is atomic, so any number of commands at once count without a lock.
//!
//! A day that's over is rolled up by whoever next looks, zircd before each send or the next
//! command: it takes the file by renaming it, so two that look at once don't both count it,
//! and queues the event at that day's last second. A command still running from before
//! midnight that counts itself after that starts the day's file again, which rolls up as a
//! second event for the day: the dashboards sum, so nothing is counted twice.

use std::collections::BTreeMap;
use std::path::Path;

use chrono::NaiveDate;
use serde_json::Value;
use zirc_proto::telemetry::{Caller, Client, CommandCounts, CommandsDaily, Event};

use super::{Telemetry, append};

/// The most a day's file holds, some 400,000 commands: past it they go uncounted.
const TALLY_MAX_BYTES: u64 = 8 * 1024 * 1024;

/// What a day's file is called after its day.
const SUFFIX: &str = ".tally";

/// What every day's file's name starts with, before its day.
const PREFIX: &str = "commands-";

/// The day it is, in UTC, as the controller's daily summary counts days.
fn today() -> NaiveDate {
    chrono::Utc::now().date_naive()
}

/// `value` as events say it, such as `agent`.
fn name(value: impl serde::Serialize) -> Option<String> {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
}

/// A day's file's lines, counted: each a command's name, a tab and who ran it. Anything
/// else is left out.
fn counted(text: &str) -> BTreeMap<String, CommandCounts> {
    let mut commands = BTreeMap::<String, CommandCounts>::new();
    for line in text.lines() {
        let Some((command, caller)) = line.split_once('\t') else {
            continue;
        };
        let Ok(caller) = serde_json::from_value::<Caller>(Value::String(caller.to_owned())) else {
            continue;
        };
        if !command.is_empty() {
            commands.entry(command.to_owned()).or_default().add(caller);
        }
    }
    commands
}

impl Telemetry {
    /// Counts one run of `command`, by its name only, by `caller`, in today's tally, and
    /// rolls up any earlier day's. Whether a day was rolled up, so there's something new to
    /// send. Never fails: a command that can't be counted isn't.
    #[must_use]
    pub fn count(&self, command: &str, caller: Caller) -> bool {
        self.count_on(today(), command, caller)
    }

    /// [`Telemetry::count`], on `day`.
    pub(super) fn count_on(&self, day: NaiveDate, command: &str, caller: Caller) -> bool {
        let Some(on) = &self.0 else { return false };
        if let Some(caller) = name(caller)
            && !command.is_empty()
            && !command.contains(['\t', '\n'])
        {
            let path = on.dir.join(format!("{PREFIX}{day}{SUFFIX}"));
            let _ = append(&path, &format!("{command}\t{caller}\n"), TALLY_MAX_BYTES);
        }
        self.roll_up_before(day)
    }

    /// Queues [`Event::CommandsDaily`] for each day before today that has a tally, and
    /// removes the tally.
    pub fn roll_up(&self) {
        self.roll_up_before(today());
    }

    /// [`Telemetry::roll_up`], of the days before `today`.
    pub(super) fn roll_up_before(&self, today: NaiveDate) -> bool {
        let Some(on) = &self.0 else { return false };
        let Ok(entries) = std::fs::read_dir(&on.dir) else {
            return false;
        };
        let mut rolled = false;
        for entry in entries.flatten() {
            let file = entry.file_name();
            let Some(day) = file
                .to_str()
                .and_then(|file| file.strip_prefix(PREFIX)?.strip_suffix(SUFFIX))
                .and_then(|day| day.parse::<NaiveDate>().ok())
                .filter(|day| *day < today)
            else {
                continue;
            };
            let Some(commands) = take(&entry.path()) else {
                continue;
            };
            if commands.is_empty() {
                continue;
            }
            let event = Event::CommandsDaily(CommandsDaily {
                day: day.to_string(),
                commands,
            });
            // The CLI's, whoever rolls it up: zircd counts no commands of its own.
            self.record_as(&event, Client::Cli, &format!("{day}T23:59:59.000Z"));
            rolled = true;
        }
        rolled
    }

    /// Forgets every day's tally, uncounted: analytics was turned off since they were kept.
    pub(super) fn drop_tallies(&self) {
        let Some(on) = &self.0 else { return };
        for entry in std::fs::read_dir(&on.dir).into_iter().flatten().flatten() {
            if entry
                .file_name()
                .to_str()
                .is_some_and(|file| file.starts_with(PREFIX))
            {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

/// Takes the tally at `path`, so nobody else rolls it up too, and counts it. `None` when
/// someone else took it first.
fn take(path: &Path) -> Option<BTreeMap<String, CommandCounts>> {
    let taken = path.with_extension(format!("rolling-{}", std::process::id()));
    std::fs::rename(path, &taken).ok()?;
    let text = std::fs::read_to_string(&taken).unwrap_or_default();
    let _ = std::fs::remove_file(&taken);
    Some(counted(&text))
}
