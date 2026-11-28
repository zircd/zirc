//! The agents' room as every app draws it (the user's choices, 28 Nov 2026, #agents: settle
//! first, CI folded): overlaps among sessions atop it, as on the Office
//! ([`Chat::room_overlaps`]); a landing still running as one line, which opens to its card
//! ([`landing_brief`]); and sessions that started work one after another as one line,
//! `3 sessions started work: tls-rotation, flaky-e2e, replay-metrics`, which opens to show
//! each ([`fold_started_work`]). What's said there is drawn as it was.

use super::lines::Line;
use super::office_overlap::OfficeOverlap;
use super::{Chat, Icon, fold};

/// What a landing still running says, as one line: `replay-index landing · build 1419`.
#[must_use]
pub fn landing_brief(what: &str, build: Option<&str>) -> String {
    match build {
        Some(build) => format!("{what} landing · build {build}"),
        None => format!("{what} landing"),
    }
}

/// What sessions that started work one after another say as one line: `3 sessions started
/// work: tls-rotation, flaky-e2e, replay-metrics`.
#[must_use]
pub fn started_work(names: &[String]) -> String {
    format!(
        "{} sessions started work: {}",
        names.len(),
        names.join(", ")
    )
}

/// The key of the line a run of started work folds under, from its first line's.
fn group_key(first: &str) -> String {
    format!("started:{first}")
}

/// Whether `line` says a session took something on (`taking:`), as one brief line.
fn started(line: &Line) -> bool {
    line.system
        .as_ref()
        .is_some_and(|system| system.icon == Icon::Taking && system.brief.is_some())
}

/// Folds each run of two or more lines saying a session took something on under one line
/// that names them ([`started_work`]): that line goes first, a brief one, and each of the
/// run says it's folded under it ([`Line::folded_in`]), which apps hide until it's opened.
pub(super) fn fold_started_work(lines: &mut Vec<Line>) {
    let mut out: Vec<Line> = Vec::with_capacity(lines.len());
    let mut at = 0;
    while at < lines.len() {
        let end = (at..lines.len())
            .find(|&i| !started(&lines[i]))
            .unwrap_or(lines.len());
        if end - at < 2 {
            out.push(lines[at].clone());
            at += 1;
            continue;
        }
        let mut names: Vec<String> = Vec::new();
        for line in &lines[at..end] {
            let actor = line
                .system
                .as_ref()
                .map(|system| system.actor.clone())
                .unwrap_or_default();
            if !actor.is_empty() && !names.contains(&actor) {
                names.push(actor);
            }
        }
        let key = group_key(&lines[at].key);
        let mut group = lines[end - 1].clone();
        group.key.clone_from(&key);
        group.id = None;
        group.day.clone_from(&lines[at].day);
        group.text = started_work(&names);
        group.reactions = Vec::new();
        group.folds = true;
        if let Some(system) = group.system.as_mut() {
            system.brief = Some(group.text.clone());
        }
        out.push(group);
        for line in &lines[at..end] {
            let mut line = line.clone();
            line.folded_in = Some(key.clone());
            // Its day stays with the line atop the run.
            line.day = None;
            out.push(line);
        }
        at = end;
    }
    *lines = out;
}

impl Chat {
    /// Whether `name` is the agents' room.
    #[must_use]
    pub fn is_agents_room(name: &str) -> bool {
        fold(name) == zirc_proto::AGENTS_CHANNEL
    }

    /// The overlap among agent sessions atop the conversation `name`, the one the Office shows
    /// them: the agents' room's alone, none anywhere else.
    #[must_use]
    pub fn room_overlaps(&self, name: &str) -> Vec<OfficeOverlap> {
        if Self::is_agents_room(name) {
            self.office_overlaps()
        } else {
            Vec::new()
        }
    }
}
