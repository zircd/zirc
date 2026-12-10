//! What's reported to jobs ([`zirc_proto::job_report`]): the reports said in `#ops`, read
//! from Ergo's history as it's written, by Ergo's own row id from the last one read, as the
//! activity store does ([`crate::activity`]), and what tools post straight to a job
//! ([`crate::inbound`]). Each wakes the job's holder once a kind's time for each thing
//! reported ([`crate::coworkers::Brain::reported`]).
//!
//! Nothing of it is kept here: the wakes are direct messages from the coworker's nick to the
//! holder's machine ([`zirc_proto::desk::Wake`]), which Ergo keeps. On start the last wakes
//! are read back from the history ([`standing`]), and the reports said meanwhile read again,
//! so a restart neither wakes anyone twice nor misses what came. Durable report work is kept by the coworkers module, independently of this recent
//! history and its delivery deduplication. What woke a job's
//! holders lately, and what they said back, is read from the history too ([`recent`]).

use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, params};
use tracing::warn;
use zirc_proto::job_report::{JobReport, RECENT, RecentWake, RecentWakes, Subject};

use crate::coworkers::Coworkers;
use crate::exporter::{self, Opened, PRIVMSG};

/// The file an older sidecar kept its open items in, beside the history, which [`follow`]
/// deletes on start: nothing reads it since 29 Nov 2026.
const OLD_ITEMS: &str = "zirc_items.json";

/// How often [`follow`] reads what's new in `#ops`.
pub const EVERY: Duration = Duration::from_secs(15);

/// How many history rows one read takes.
const BATCH: i64 = 1_000;

/// A second, in Ergo's history's nanoseconds.
const SECOND: i64 = 1_000_000_000;

/// The longest any kind's wake stands ([`Subject::wakes_once_for`]): how far back the wakes
/// are read on start.
#[must_use]
pub fn longest() -> u64 {
    Subject::ALL
        .into_iter()
        .map(Subject::wakes_once_for)
        .max()
        .unwrap_or_default()
}

/// A wake about something reported, as the history keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Woken {
    /// Its history row: what came after it has a later one.
    pub row: i64,
    /// When, in unix seconds.
    pub at: u64,
    /// The coworker woken, by name.
    pub coworker: String,
    /// What was reported.
    pub report: JobReport,
}

fn nanos(seconds: u64) -> i64 {
    i64::try_from(seconds)
        .unwrap_or(i64::MAX)
        .saturating_mul(SECOND)
}

fn seconds(nanos: i64) -> u64 {
    u64::try_from(nanos / SECOND).unwrap_or_default()
}

/// Every wake about something reported since `since` (unix seconds), oldest first, from the
/// history open at `connection`: the direct messages a coworker's nick sent with a
/// [`zirc_proto::desk::Wake`] that carries a report.
///
/// # Errors
///
/// When the history can't be read.
fn wakes_in(connection: &Connection, since: u64) -> rusqlite::Result<Vec<Woken>> {
    // A direct message is kept once for each of its two accounts: read once.
    let mut statement = connection.prepare_cached(
        "SELECT h.id, min(c.nanotime), h.data FROM conversations c \
         JOIN history h ON h.id = c.history_id \
         WHERE c.nanotime >= ?1 GROUP BY h.id ORDER BY h.id",
    )?;
    let rows = statement
        .query_map(params![nanos(since)], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, Vec<u8>>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(row, nanotime, data)| {
            let said = exporter::said(&data).filter(|said| said.kind == PRIVMSG)?;
            let message = zirc_proto::decode(&said.text).ok()??;
            let (wake, _) = zirc_proto::desk::Wake::of(&message.event)?;
            let coworker = wake.woke.role.clone()?;
            // Only the coworker's own nick wakes its holder.
            if !said
                .account()
                .is_some_and(|a| a.eq_ignore_ascii_case(&coworker))
            {
                return None;
            }
            let report = wake.woke.report?.report;
            Some(Woken {
                row,
                at: seconds(nanotime),
                coworker,
                report,
            })
        })
        .collect())
}

/// What a coworker said it did about a wake, as the history keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Answered {
    /// Its history row.
    row: i64,
    /// What it said.
    outcome: zirc_proto::incident::Outcome,
    /// Its line.
    text: String,
}

/// What a coworker said about what woke it since `since` (unix seconds), oldest first: each
/// [`zirc_proto::incident::Outcome`] its own nick said in the agents' room, with its line.
fn outcomes_in(connection: &Connection, since: u64) -> rusqlite::Result<Vec<Answered>> {
    let mut statement = connection.prepare_cached(
        "SELECT h.id, h.data FROM sequence s JOIN history h ON h.id = s.history_id \
         WHERE s.nanotime >= ?1 AND lower(s.target) = ?2 ORDER BY h.id",
    )?;
    let rows = statement
        .query_map(params![nanos(since), zirc_proto::AGENTS_CHANNEL], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, Vec<u8>>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(row, data)| {
            let said = exporter::said(&data).filter(|said| said.kind == PRIVMSG)?;
            let message = zirc_proto::decode(&said.text).ok()??;
            let (outcome, text) = zirc_proto::incident::Outcome::of(&message.event)?;
            said.account()
                .is_some_and(|a| a.eq_ignore_ascii_case(&outcome.role))
                .then_some(Answered { row, outcome, text })
        })
        .collect())
}

/// What woke job `job`'s holders in the [`RECENT`] day before `now` (unix seconds), newest
/// first, each with what its coworker said of it after, from the history at `history`.
///
/// # Errors
///
/// When the history can't be read.
pub fn recent(history: &Path, job: &str, now: u64) -> rusqlite::Result<RecentWakes> {
    let since = now.saturating_sub(RECENT);
    let (woken, outcomes) = match exporter::open_history(history)? {
        Opened::Open(connection) => (
            wakes_in(&connection, since)?,
            outcomes_in(&connection, since)?,
        ),
        Opened::Missing | Opened::Unknown(_) => (Vec::new(), Vec::new()),
    };
    let wakes = woken
        .into_iter()
        .rev()
        .filter(|woken| woken.report.role == job)
        .map(|woken| {
            let id = woken.report.id();
            let after = || {
                outcomes
                    .iter()
                    .filter(|said| said.row > woken.row && said.outcome.about == id)
            };
            RecentWake {
                status: after()
                    .next_back()
                    .and_then(|said| said.outcome.status.map(|status| status.label().to_owned())),
                words: woken.report.words(),
                said: after().next_back().map(|said| said.text.clone()),
                done: after().any(|said| said.outcome.done),
                id,
                report: woken.report,
                coworker: woken.coworker,
                at: woken.at,
            }
        })
        .collect();
    Ok(RecentWakes {
        role: job.to_owned(),
        wakes,
    })
}

/// The history row before the first said at or after `since` (unix seconds), to read `#ops`
/// after; the last row when there's none since.
fn row_before(connection: &Connection, since: u64) -> rusqlite::Result<i64> {
    connection.query_row(
        "SELECT coalesce((SELECT min(history_id) - 1 FROM sequence WHERE nanotime >= ?1), \
         (SELECT max(id) FROM history), 0)",
        params![nanos(since)],
        |row| row.get(0),
    )
}

/// Where [`follow`] has read to.
#[derive(Debug, Default)]
struct Reading {
    /// The last history row read; `None` until the wakes before it were read back.
    row: Option<i64>,
    /// The row a read stopped before, as Ergo was still writing it: passed over if it's
    /// still there next time.
    unplaced: Option<i64>,
}

/// The wakes since `since` (unix seconds) that still stand, by what was reported's id: each
/// with when it was, less those its coworker said it's done with after.
fn standing(connection: &Connection, since: u64) -> rusqlite::Result<Vec<(String, u64)>> {
    let outcomes = outcomes_in(connection, since)?;
    Ok(wakes_in(connection, since)?
        .into_iter()
        .filter_map(|woken| {
            let id = woken.report.id();
            let done = outcomes
                .iter()
                .any(|said| said.row > woken.row && said.outcome.done && said.outcome.about == id);
            (!done).then_some((id, woken.at))
        })
        .collect())
}

/// What a read found: the wakes that still stand, by id with when, and the reports said, each
/// with when and its line's id.
type Found = (Vec<(String, u64)>, Vec<(JobReport, u64, String)>);

/// What a read of the history at `history` found: on the first, the wakes that still stand
/// from the longest a wake stands before `now` ([`standing`]), and the reports said since;
/// after, the reports said after the last row read, up to one Ergo is still writing. Each
/// report with when it was said.
fn read(history: &Path, reading: &mut Reading, now: u64) -> rusqlite::Result<Found> {
    let Opened::Open(connection) = exporter::open_history(history)? else {
        return Ok((Vec::new(), Vec::new()));
    };
    let mut woken = Vec::new();
    let mut row = if let Some(row) = reading.row {
        row
    } else {
        let since = now.saturating_sub(longest());
        woken = standing(&connection, since)?;
        row_before(&connection, since)?
    };
    let mut reports = Vec::new();
    loop {
        let after = exporter::messages_after(
            &connection,
            row,
            &[zirc_proto::state::CHANNEL],
            BATCH,
            reading.unplaced,
        )?;
        for each in after.heard {
            if let Some(mut report) = JobReport::of(&each.message.event) {
                // One that names no repository is about the one its line was said for.
                if report.repository.is_none() {
                    report.repository.clone_from(&each.message.repo);
                }
                reports.push((report, each.at, each.msgid));
            }
        }
        if let Some(last) = after.last {
            row = last;
        }
        if after.unplaced.is_some() || after.last.is_none() {
            reading.unplaced = after.unplaced;
            reading.row = Some(row);
            return Ok((woken, reports));
        }
    }
}

/// Follows what's reported in `#ops` in the history at `history` until the process ends:
/// every [`EVERY`], each new report goes to its job's holder through `coworkers`, which wakes
/// them once a kind's time. A report older than its kind's time, read back on start, wakes no
/// one: it would have by now.
pub async fn follow(history: PathBuf, coworkers: Coworkers) {
    // The open items an older sidecar kept beside the history, read by nothing now.
    let _ = std::fs::remove_file(history.with_file_name(OLD_ITEMS));
    let mut reading = Reading::default();
    loop {
        let now = crate::now();
        let found = {
            let history = history.clone();
            tokio::task::spawn_blocking(move || {
                read(&history, &mut reading, now).map(|found| (reading, found))
            })
            .await
        };
        reading = match found {
            Ok(Ok((read, (woken, reports)))) => {
                for (id, at) in woken {
                    coworkers.woke_about(&id, at);
                }
                for (report, at, line) in reports {
                    let Ok(report) = report.checked() else {
                        continue;
                    };
                    if !report.kind.wakes_again(Some(at), now) {
                        coworkers.reported(&report, Some(&line));
                    }
                }
                read
            }
            Ok(Err(error)) => {
                warn!(%error, "couldn't read the history for jobs' reports");
                Reading::default()
            }
            Err(error) => {
                warn!(%error, "reading the history for jobs' reports didn't finish");
                Reading::default()
            }
        };
        tokio::time::sleep(EVERY).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trim::testing::{add, add_direct, add_message, history};
    use zirc_proto::Message;
    use zirc_proto::woke::Woke;

    fn flaky(test: &str) -> JobReport {
        JobReport {
            build: Some("612".into()),
            ..JobReport::new("fixer", Subject::Flaky, test)
        }
    }

    /// As Ergo keeps it: a body longer than a line was sent as a multiline message.
    fn said(message: &Message) -> String {
        zirc_proto::encode_up_to(message, usize::MAX).unwrap()
    }

    /// Coworker `ada`'s nick waking its holder on `henrik-mbp` about `report` at `at` seconds.
    fn woke(path: &Path, msgid: &str, at: u64, report: &JobReport) {
        let wake = zirc_proto::desk::Wake {
            session: "cc-1".into(),
            woke: Woke {
                role: Some("ada".into()),
                ..Woke::reported(report)
            },
            at,
        };
        let message = Message::new("ada", wake.event(&report.told()));
        add_direct(path, msgid, nanos(at), "ada", "henrik-mbp", &said(&message));
    }

    #[test]
    fn the_wakes_about_reports_are_read_back_from_the_direct_messages() {
        let dir = tempfile::tempdir().unwrap();
        let path = history(dir.path());
        woke(&path, "w1", 100, &flaky("//a:b"));
        // Another's nick saying it is no wake of ada's.
        let forged = zirc_proto::desk::Wake {
            session: "cc-1".into(),
            woke: Woke {
                role: Some("ada".into()),
                ..Woke::reported(&flaky("//c:d"))
            },
            at: 200,
        };
        let message = Message::new("mallory", forged.event("x"));
        add_direct(
            &path,
            "w2",
            nanos(200),
            "mallory",
            "henrik-mbp",
            &said(&message),
        );
        let Opened::Open(connection) = exporter::open_history(&path).unwrap() else {
            panic!("a history");
        };
        let woken = wakes_in(&connection, 50).unwrap();
        assert_eq!(woken.len(), 1, "each direct message once, ada's alone");
        assert_eq!((woken[0].at, woken[0].coworker.as_str()), (100, "ada"));
        assert_eq!(woken[0].report.key, "//a:b");
        assert!(wakes_in(&connection, 101).unwrap().is_empty());
    }

    #[test]
    fn recent_wakes_say_what_the_coworker_said_back_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        let path = history(dir.path());
        let now = 10 * RECENT;
        let (old, first, second) = (flaky("//old"), flaky("//a:b"), flaky("//c:d"));
        woke(&path, "w0", now - RECENT - 1, &old);
        woke(&path, "w1", now - 60, &first);
        woke(&path, "w2", now - 30, &second);
        let outcome = |done| zirc_proto::incident::Outcome {
            status: None,
            ended: None,
            role: "ada".into(),
            about: first.id(),
            done,
        };
        for (msgid, account, done, text) in [
            ("o1", "ada", false, "looking"),
            ("o2", "mallory", true, "not ada's"),
            ("o3", "ada", true, "fixed in 613"),
        ] {
            let message = Message::new(account, outcome(done).event(text));
            add(
                &path,
                msgid,
                "#agents",
                nanos(now - 10),
                account,
                &said(&message),
            );
        }
        let read = recent(&path, "fixer", now).unwrap();
        let keys: Vec<&str> = read.wakes.iter().map(|w| w.report.key.as_str()).collect();
        assert_eq!(keys, ["//c:d", "//a:b"]);
        assert_eq!(read.wakes[0].said, None);
        assert_eq!(read.wakes[1].said.as_deref(), Some("fixed in 613"));
        assert!(read.wakes[1].done);
        assert_eq!(read.wakes[1].coworker, "ada");
        assert!(recent(&path, "oncall", now).unwrap().wakes.is_empty());
    }

    /// CI reporting `test` flaky in `channel` at `at` seconds.
    fn reported(path: &Path, msgid: &str, channel: &str, at: u64, test: &str) {
        let message = Message::new("zirc-ci", flaky(test).event());
        add(path, msgid, channel, nanos(at), "zirc-ci", &said(&message));
    }

    /// Coworker `ada` saying it's done with `report` at `at` seconds.
    fn done_with(path: &Path, msgid: &str, at: u64, report: &JobReport) {
        let done = zirc_proto::incident::Outcome {
            status: None,
            ended: None,
            role: "ada".into(),
            about: report.id(),
            done: true,
        };
        let message = Message::new("ada", done.event("fixed"));
        add(path, msgid, "#agents", nanos(at), "ada", &said(&message));
    }

    #[test]
    fn ops_is_read_from_the_longest_wake_back_then_as_its_written() {
        let dir = tempfile::tempdir().unwrap();
        let path = history(dir.path());
        let now = 10 * longest();
        reported(&path, "r0", "#ops", now - longest() - 1, "//old");
        woke(&path, "w1", now - 100, &flaky("//a:b"));
        // One its coworker said it's done with stands no more.
        woke(&path, "w2", now - 90, &flaky("//done"));
        done_with(&path, "o1", now - 80, &flaky("//done"));
        reported(&path, "r1", "#ops", now - 50, "//a:b");
        reported(&path, "r2", "#general", now - 40, "//elsewhere");
        let mut reading = Reading::default();
        let (woken, reports) = read(&path, &mut reading, now).unwrap();
        assert_eq!(woken, [(flaky("//a:b").id(), now - 100)]);
        let keys: Vec<&str> = reports.iter().map(|(r, _, _)| r.key.as_str()).collect();
        assert_eq!(keys, ["//a:b"], "#ops's since the longest wake, alone");
        // Each with its line's id, which says who took it.
        assert_eq!(reports[0].2, "r1");
        // Then only what's new, up to a row Ergo is still writing.
        let unplaced = add_message(&path, "m", "ada", "half written");
        reported(&path, "r3", "#ops", now, "//e:f");
        let (woken, reports) = read(&path, &mut reading, now).unwrap();
        assert!(woken.is_empty() && reports.is_empty());
        assert_eq!(reading.unplaced, Some(unplaced));
        let (_, reports) = read(&path, &mut reading, now).unwrap();
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].0.key, "//e:f");
    }
}
