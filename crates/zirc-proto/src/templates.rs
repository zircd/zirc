//! What a new desk may start from (the user's choices, 3 Dec 2026): a desk owns what it does
//! and what wakes it, and a ready-made template ([`JobKind`]) only fills them in. Each template's
//! words are bullets, a line each, some with a tick box that adds or drops its one line, and it
//! wakes on its kind's reports ([`JobKind::reports`]) and its triggers ([`triggers`]).
//!
//! Said once here, so zirc.dev's Add a desk, `zirc desk add --from` and the apps start a desk
//! alike: zirc.dev reads them as `DESK_TEMPLATES`.

use crate::coworkers::{Job, JobKind};
use crate::signals::default_branch_broken;
use crate::trigger::Trigger;

/// A tick box on one line of a template: what it says, and whether it starts ticked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tick {
    /// What the box says beside it.
    pub label: &'static str,
    /// Whether it starts ticked.
    pub on: bool,
}

/// One line of a template's words, as a brief keeps it (`- ` starts a bullet, `**…**` is bold),
/// and its tick box, if it has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    /// The line, as a brief keeps it.
    pub text: &'static str,
    /// Its tick box, if it has one.
    pub tick: Option<Tick>,
}

const fn line(text: &'static str) -> Line {
    Line { text, tick: None }
}

const fn tick(label: &'static str, text: &'static str, on: bool) -> Line {
    Line {
        text,
        tick: Some(Tick { label, on }),
    }
}

const MAY: &str = "May do without asking";
const ASK_AUTHOR: Line =
    line("- If it can't fix something, it asks the person whose landing caused it, in #ops");

/// What a template's tick boxes are, above them.
#[must_use]
pub const fn ticks(kind: JobKind) -> &'static str {
    match kind {
        JobKind::Triage => "Does with each issue",
        JobKind::Reviewer => "Looks for",
        JobKind::Support => "Does with each request",
        _ => MAY,
    }
}

const FIXER: &[Line] = &[
    line("- Owns a broken default branch and failures nobody else owns, one at a time"),
    tick(
        "Fix it on a branch and land it the usual way",
        "- Fixes each on a branch and lands it the usual way",
        true,
    ),
    tick(
        "Revert the landing that broke the default branch",
        "- Reverts the landing that broke the default branch when that's quicker than a fix",
        false,
    ),
    line("- **Never** silences a test"),
    ASK_AUTHOR,
    // Whoever added it hears of each item as it's taken on and as it ends (the user's
    // choice, 30 Nov 2026).
    line(
        "- Keeps whoever added it up to date in their chat: a line when it takes an item on, and one when it's fixed or handed on",
    ),
];
const ONCALL: &[Line] = &[
    line("- Owns errors and incidents in production"),
    tick(
        "Fix it on a branch and land it the usual way",
        "- For each one, finds the cause, fixes it on a branch and lands it the usual way",
        true,
    ),
    tick(
        "Roll back a deploy",
        "- May roll back a deploy, and says so in #ops when it does",
        false,
    ),
    ASK_AUTHOR,
];
const TRIAGE: &[Line] = &[
    line("- Reads each new issue as it comes in"),
    tick("Label it", "- Labels it", true),
    tick(
        "Find a likely owner and ask them",
        "- Finds a likely owner from who changed that code last, and asks them",
        true,
    ),
    tick(
        "Close a duplicate",
        "- Closes a duplicate, saying which issue it repeats",
        false,
    ),
    line("- **Never** fixes an issue itself: it hands each one on"),
];
const REVIEWER: &[Line] = &[
    line(
        "- Reviews each GitHub pull request before it merges, and again when it's pushed to after its last review",
    ),
    tick(
        "Bugs, and what the change breaks elsewhere",
        "- Looks for bugs, and what the change breaks elsewhere",
        true,
    ),
    tick(
        "Tests that don't test what they say",
        "- Looks for tests that don't test what they say",
        true,
    ),
    tick("Code said twice", "- Looks for code said twice", false),
    tick(
        "Secrets and unsafe input",
        "- Looks for secrets and unsafe input",
        false,
    ),
    line("- Answers the author on the pull request with what it found, or that it found nothing"),
    line("- **Never** changes their branch itself"),
];
const RELEASE: &[Line] = &[
    line("- Cuts a release when someone asks it to"),
    line("- Checks the build passed on what it releases, and says what's in it"),
    tick(
        "Write the release notes from what landed",
        "- Writes the release notes from what landed",
        true,
    ),
    tick(
        "Tag the release and let CI build it",
        "- Tags the release and lets CI build it",
        true,
    ),
    line("- **Never** publishes: a person does"),
];
const MANAGER: &[Line] = &[
    line("- Takes work handed to it in a message"),
    line(
        "- Runs a standing team: one session per area of the code, each named for its area, such as \"Core\", \"App: iPhone\" or \"Releases\", and keeps it as small as the work allows",
    ),
    line(
        "- Hands each piece to the session that owns its files, with the files and a done-when; two pieces in the same files go to one owner, in order",
    ),
    line(
        "- Sends something people see in more than one place to the area that holds the shared rule first, then to each place that shows it, then to whoever checks how it looks",
    ),
    tick(
        "Start a session for an area nobody owns, or a one-off",
        "- Starts a session only for an area nobody owns, or for a one-off with its own end, such as a test or an investigation, and renames a session when its area changes",
        true,
    ),
    line("- Archives a session once its work lands, on its person's yes"),
    line(
        "- Steps in when one goes quiet or two meet on the same lines, and checks each piece's diff, not only its owner's report",
    ),
    line(
        "- Before anyone builds something people will see, asks its person the open choices, its pick first",
    ),
    line("- Once a day, says what moved and what needs a person"),
];
const UPKEEP: &[Line] = &[
    line("- Once a week, on Monday, checks dependencies and security advisories for updates"),
    line(
        "- Groups them into batches and runs the tests on each, taking each Dependabot or Renovate update into the next batch",
    ),
    tick(
        "Land the updates whose tests pass, the usual way",
        "- Lands the batches whose tests pass, the usual way",
        true,
    ),
    line("- Says which updates need a person, and why"),
    line("- **Never** silences a test or a warning to make an update pass"),
];
const SUPPORT: &[Line] = &[
    line("- Reads each support request posted to its address"),
    tick(
        "Try to reproduce the bug, and say how it went",
        "- Tries to reproduce the bug, and says how it went",
        true,
    ),
    tick(
        "File an issue for a bug it reproduces",
        "- Files an issue for a bug it reproduces, without the customer's name or address",
        false,
    ),
    tick(
        "Draft a reply for a person to send",
        "- Drafts a reply on the request's card for whoever reads it to send",
        true,
    ),
    line("- **Never** writes to the customer: a person sends every reply"),
];

/// A template's words, a line at a time.
#[must_use]
pub const fn lines(kind: JobKind) -> &'static [Line] {
    match kind {
        JobKind::Fixer => FIXER,
        JobKind::Oncall => ONCALL,
        JobKind::Triage => TRIAGE,
        JobKind::Reviewer => REVIEWER,
        JobKind::Release => RELEASE,
        JobKind::Manager => MANAGER,
        JobKind::Upkeep => UPKEEP,
        JobKind::Support => SUPPORT,
    }
}

/// A schedule every `every`, at 09:00 UTC, on `day` if given, saying what to do, as every
/// schedule must ([`Trigger::check_change`]).
fn schedule(every: &str, day: Option<&str>, instruction: &str) -> Trigger {
    Trigger {
        state: None,
        level: None,
        said: None,
        reaction: None,
        landed: Vec::new(),
        failed: Vec::new(),
        every: Some(every.to_owned()),
        at: Some("09:00".to_owned()),
        day: day.map(str::to_owned),
        instruction: Some(instruction.to_owned()),
    }
}

/// What wakes a template besides its reports: the default branch broken, or a schedule.
#[must_use]
pub fn triggers(kind: JobKind) -> Vec<Trigger> {
    match kind {
        JobKind::Fixer => vec![default_branch_broken()],
        JobKind::Manager => vec![schedule(
            "1d",
            None,
            "Say what moved since the last note and what needs a person.",
        )],
        JobKind::Upkeep => vec![schedule(
            "7d",
            Some("mon"),
            "Check for updates, batch them and run the tests, as your brief says.",
        )],
        _ => Vec::new(),
    }
}

/// A template's words with its tick boxes as they start, a line each.
#[must_use]
pub fn brief(kind: JobKind) -> String {
    lines(kind)
        .iter()
        .filter(|line| line.tick.is_none_or(|tick| tick.on))
        .map(|line| line.text)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The ready-made job `kind` is as its template starts: what a desk added from it with no words
/// of its own does.
#[must_use]
pub fn job(kind: JobKind) -> Job {
    Job {
        name: kind.as_str().to_owned(),
        shown_name: None,
        brief: brief(kind),
        triggers: triggers(kind),
        reports: kind.reports().to_vec(),
    }
}

/// `trigger` as zirc.dev's `Trigger` type has it: with `landed`, which JSON leaves out when
/// it's empty but the type requires.
fn typed(trigger: &Trigger) -> serde_json::Value {
    let mut value = serde_json::json!(trigger);
    if let Some(fields) = value.as_object_mut() {
        fields
            .entry("landed")
            .or_insert_with(|| serde_json::json!([]));
    }
    value
}

/// The TypeScript zirc.dev reads the templates as: `DESK_TEMPLATES`, each with its name, what
/// its tick boxes are, its lines, reports and triggers.
#[must_use]
pub fn typescript() -> Vec<String> {
    let templates: Vec<serde_json::Value> = JobKind::ALL
        .into_iter()
        .map(|kind| {
            let lines: Vec<serde_json::Value> = lines(kind)
                .iter()
                .map(|line| match line.tick {
                    Some(tick) => serde_json::json!({ "text": line.text, "tick": { "label": tick.label, "on": tick.on } }),
                    None => serde_json::json!({ "text": line.text }),
                })
                .collect();
            serde_json::json!({
                "name": kind.as_str(),
                "ticks": ticks(kind),
                "lines": lines,
                "reports": kind.reports(),
                "triggers": triggers(kind).iter().map(typed).collect::<Vec<_>>(),
            })
        })
        .collect();
    vec![format!(
        "const DESK_TEMPLATES: readonly {{ name: JobKind; ticks: string; lines: readonly {{ text: string; tick?: {{ label: string; on: boolean }} }}[]; reports: readonly JobReportSubject[]; triggers: readonly Trigger[] }}[] = {};",
        serde_json::Value::Array(templates)
    )]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_template_is_bullets_its_server_takes_however_it_is_ticked() {
        for kind in JobKind::ALL {
            let boxes: Vec<usize> = lines(kind)
                .iter()
                .enumerate()
                .filter_map(|(i, line)| line.tick.map(|_| i))
                .collect();
            for mask in 0..1_u32 << boxes.len() {
                let words: Vec<&str> = lines(kind)
                    .iter()
                    .enumerate()
                    .filter(|(i, line)| {
                        line.tick.is_none()
                            || boxes
                                .iter()
                                .position(|b| b == i)
                                .is_some_and(|bit| mask & (1 << bit) != 0)
                    })
                    .map(|(_, line)| line.text)
                    .collect();
                assert!(words.iter().all(|w| w.starts_with("- ")), "{kind:?}");
                let made = Job {
                    brief: words.join("\n"),
                    ..job(kind)
                };
                assert_eq!(made.check(), Ok(()), "{kind:?} {mask}");
            }
        }
    }

    #[test]
    fn a_ready_made_job_starts_as_its_boxes_do() {
        let fixer = job(JobKind::Fixer);
        assert_eq!(fixer.name, "fixer");
        assert!(fixer.brief.starts_with("- Owns a broken default branch"));
        assert!(fixer.brief.contains("- Fixes each on a branch"));
        assert!(!fixer.brief.contains("Reverts the landing"));
        assert_eq!(fixer.triggers, [default_branch_broken()]);
        assert_eq!(job(JobKind::Upkeep).triggers[0].day.as_deref(), Some("mon"));
    }
}
