//! The agents' room as every app draws it (the user's choices, 7 Dec 2026, "#agents rows"):
//! two rows for each piece of work, that it started and how it ended, in the row rule every
//! conversation has. The steps in between never make a row here: a push, what a session is
//! about to change, a landing still running, a try, and a branch's card's update said
//! further down, which the card says already. A deploy is said on its landing's line,
//! `· deployed web`. zircd still hears every one of them, for overlaps and wakes, and a
//! desk's or a session's own conversation still shows its own ([`Chat::agent_lines`]).

use std::collections::{HashMap, HashSet};

use super::branch::BranchState;
use super::lines::{Line, RowShape};
use super::{Chat, Icon, fold};

/// What a session taking a task on did, as the room says it under the session's head and as
/// the room's row quotes it: `Started Rotate the certificates` (the user's word, 7 Dec 2026).
/// Elsewhere it reads on from the session's name, `is taking` ([`super::view::event_parts`]).
pub(super) const STARTED: &str = "Started";

/// `task` as a start says it after [`STARTED`] under a head that reads `title`: nothing when
/// the session is titled by the task's own words, which the head has said (the user's
/// choice, 7 Dec 2026: `→ Started` alone, never the task twice).
pub(super) fn task_said<'t>(title: &str, task: &'t str) -> &'t str {
    if fold(title.trim()) == fold(task.trim()) {
        ""
    } else {
        task
    }
}

/// What the room's layout heard that [`settle`] goes by, each by its line's key.
#[derive(Default)]
pub(super) struct Heard {
    /// The landings on their way, which end in a row of their own or in none: one still
    /// running, and a try, which is its session's alone.
    pub passing: HashSet<String>,
    /// The apps each deploy's line says it put in production: `web`.
    pub deploys: HashMap<String, String>,
}

/// Whether `line` is a step on the way, which the room doesn't draw.
fn passes(line: &Line, heard: &Heard) -> bool {
    if heard.passing.contains(&line.key) {
        return true;
    }
    if let Some(card) = &line.branch {
        return matches!(card.state, BranchState::Pushed | BranchState::Landing);
    }
    line.system
        .as_ref()
        .is_some_and(|system| matches!(system.icon, Icon::Intent | Icon::Push))
}

/// Whether `line` carries on `before`'s run once the lines between them are gone: the same
/// sender's, the same day, neither a card, which heads a row of its own.
fn joins(before: &Line, line: &Line) -> bool {
    let session = |line: &Line| {
        line.speaker
            .as_ref()
            .and_then(|speaker| speaker.session.clone())
    };
    line.day.is_none()
        && before.speaker.is_some()
        && line.speaker.is_some()
        && before.callout.is_none()
        && line.callout.is_none()
        && line.card.is_none()
        && fold(&before.from) == fold(&line.from)
        && session(before) == session(line)
}

/// What becomes of a card's update said at `here`, which points at the line keyed `card`:
/// whether it goes. A deploy goes onto its landing's line; a branch's card's other updates
/// are the card's to say; one whose card went goes with it. One whose card isn't a
/// branch's, an alert's say, stays as it is.
fn update_goes(
    kept: &mut [Line],
    at: &HashMap<String, usize>,
    here: usize,
    card: &str,
    heard: &Heard,
) -> bool {
    let Some(target) = at.get(card).copied().filter(|target| *target != here) else {
        return false;
    };
    let apps = heard.deploys.get(&kept[here].key).cloned();
    let landing = &mut kept[target];
    if landing.key.is_empty() {
        return true;
    }
    let Some(branch) = landing.branch.as_mut() else {
        return false;
    };
    if let Some(apps) = apps {
        branch.deployed(&apps);
    }
    true
}

/// `lines` as the agents' room draws them: the steps on the way gone ([`passes`]), each
/// deploy said on the line of the landing it's of, a session's start under its own head,
/// and each sender's lines one run again where only such steps stood between them.
pub(super) fn settle(mut lines: Vec<Line>, heard: &Heard) -> Vec<Line> {
    let at: HashMap<String, usize> = lines
        .iter()
        .enumerate()
        .map(|(at, line)| (line.key.clone(), at))
        .collect();
    // What followed a step follows what stood before it.
    let mut moved: HashSet<String> = HashSet::new();
    let mut after_gone = false;
    for here in 0..lines.len() {
        let card = lines[here]
            .system
            .as_ref()
            .and_then(|system| system.points_to.clone());
        let gone = match card {
            Some(card) => update_goes(&mut lines, &at, here, &card, heard),
            None => passes(&lines[here], heard),
        };
        if gone {
            // Its key emptied marks it gone, for [`super::branch::settle`].
            lines[here].key = String::new();
        } else if after_gone {
            moved.insert(lines[here].key.clone());
        }
        after_gone = gone;
    }
    let mut lines = super::branch::settle(lines.into_iter().map(Some).collect());
    for here in 0..lines.len() {
        // A start is a row under its session's own head, `→ Started Rotate the
        // certificates`, never the one quiet line it is elsewhere.
        let line = &mut lines[here];
        let title = line.speaker.as_ref().map_or("", |it| it.name.as_str());
        if let Some(system) = line.system.as_mut()
            && system.icon == Icon::Taking
            && system.brief.take().is_some()
        {
            STARTED.clone_into(&mut system.verb);
            system.lead = format!("{} {STARTED}", system.glyph);
            if task_said(title, &system.details).is_empty() {
                system.details.clear();
                system.details_links.clear();
            }
            lines[here].shape = RowShape::of(&lines[here]);
        }
        // A landed line is CI's, in CI's run.
        let landed = lines[here]
            .branch
            .as_ref()
            .is_some_and(|card| card.quiet.is_some());
        if here > 0 && (landed || moved.contains(&lines[here].key)) {
            lines[here].continues = joins(&lines[here - 1], &lines[here]);
        }
    }
    lines
}

impl Chat {
    /// Whether `name` is the agents' room.
    #[must_use]
    pub fn is_agents_room(name: &str) -> bool {
        fold(name) == zirc_proto::AGENTS_CHANNEL
    }
}
