//! A coworker's work, on its page (the user's choice, 30 Nov 2026: "the right hand sidebar
//! basically just repeats what's in the chat in the 'recent' section", answered "Its work"):
//! what its session at the desk took on and how each ended, as its own lines and CI's say,
//! newest first. Never why it woke, which its conversation says. Where nothing is heard, it
//! says so rather than guess.

use zirc_proto::{Event, ci};

use super::{Chat, EntryKind};

/// What heads a coworker's work on its page.
pub const WORK: &str = "Work";
/// A task still under way.
pub const IN_PROGRESS: &str = "In progress";
/// A task its session said it finished.
pub const DONE_WORDS: &str = "Done";
/// A task its session said it dropped.
pub const DROPPED_WORDS: &str = "Dropped";
/// With nobody at its desk, what its work part says in place of rows.
pub const NO_WORK_EMPTY_DESK: &str = "Nobody at its desk, so no work is heard.";
/// With a session at its desk that took nothing on yet that this app heard.
pub const NO_WORK_HEARD: &str =
    "Nothing it took on is heard yet: its session says each task as it takes it.";

/// How many tasks a coworker's work part lists.
const ROWS: usize = 6;

/// A task a coworker took on, and how it ended.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct WorkRow {
    /// What it took on: `the flaky checkout wait`.
    pub task: String,
    /// How it stands: [`IN_PROGRESS`], [`DONE_WORDS`], [`DROPPED_WORDS`], `Landed · build
    /// 11686`, `Build 11686 failed`.
    pub state: String,
    /// The colour its state is said in, by zirc-theme's name: `ok` done or landed, `warning`
    /// failed, `signal` under way, `muted` dropped.
    pub tone: String,
    /// The build its landing was, to open: CI's page for it.
    pub link: Option<String>,
}

impl Chat {
    /// Coworker `nick`'s work, as its page lists it, newest first: each task its session at
    /// the desk took on (`taking: …`), ended by its `done:` or `dropped:`, or by CI's word on
    /// the landing it queued. With none, what's missing, in words.
    pub(super) fn coworker_work(&self, nick: &str) -> (Vec<WorkRow>, Option<String>) {
        let Some(holder) = self.holder_conversation(nick) else {
            return (Vec::new(), Some(NO_WORK_EMPTY_DESK.to_owned()));
        };
        let mut rows: Vec<WorkRow> = Vec::new();
        for activity in self.agent_activity(&holder) {
            let EntryKind::Zirc(message) = &activity.entry.kind else {
                continue;
            };
            match &message.event {
                Event::Text { body } => {
                    if let Some(task) = zirc_proto::taken(body) {
                        rows.push(WorkRow {
                            task: zirc_proto::clip_line(task, zirc_proto::desk::SHOWN),
                            state: IN_PROGRESS.to_owned(),
                            tone: "signal".to_owned(),
                            link: None,
                        });
                    } else if zirc_proto::says_finished(body)
                        && let Some(last) = rows.last_mut()
                        && last.tone == "signal"
                    {
                        let done = zirc_proto::says_done(body);
                        if done { DONE_WORDS } else { DROPPED_WORDS }.clone_into(&mut last.state);
                        if done { "ok" } else { "muted" }.clone_into(&mut last.tone);
                    }
                }
                Event::Custom { kind, data, .. } if kind == ci::LANDING_KIND => {
                    let data = ci::Data::of(data);
                    let (Some(state), Some(build)) = (data.state(), data.build.clone()) else {
                        continue;
                    };
                    let (words, tone) = match state {
                        zirc_proto::card::State::Passed => {
                            (format!("Landed · build {build}"), "ok")
                        }
                        zirc_proto::card::State::Failed => {
                            (format!("Build {build} failed"), "warning")
                        }
                        zirc_proto::card::State::Pending | zirc_proto::card::State::Running => {
                            (format!("Build {build} running"), "signal")
                        }
                        _ => continue,
                    };
                    // The task it was for: the newest one still open, else what CI says it is.
                    let open = rows
                        .iter_mut()
                        .rev()
                        .find(|row| row.tone != "muted" && row.tone != "ok");
                    let row = if let Some(row) = open {
                        row
                    } else {
                        let Some(subject) = data.subject.as_deref() else {
                            continue;
                        };
                        rows.push(WorkRow {
                            task: zirc_proto::clip_line(subject, zirc_proto::desk::SHOWN),
                            state: String::new(),
                            tone: String::new(),
                            link: None,
                        });
                        rows.last_mut().expect("just pushed")
                    };
                    row.state = words;
                    tone.clone_into(&mut row.tone);
                    row.link.clone_from(&data.url);
                }
                _ => {}
            }
        }
        rows.reverse();
        rows.truncate(ROWS);
        let empty = rows.is_empty().then(|| NO_WORK_HEARD.to_owned());
        (rows, empty)
    }
}
