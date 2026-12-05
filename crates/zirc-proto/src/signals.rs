//! The signals an office's desks wake on, as Add a desk and a desk's page list them (the
//! user's choices, 3 Dec 2026): a direct message, always; the default branch broken; each
//! kind of report a tool or zirc sends; then the triggers and schedules desks have of their
//! own. Each with its words once, where it comes from, and the desks on it: signals may
//! overlap, and what comes wakes the least busy of them ([`crate::coworkers::Staff::on_report`]).
//!
//! Worked out here, where the staff is, so zirc.dev and the apps list them alike: an office's
//! server says them with its standing ([`crate::roles::StandingShown::signals`]).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::coworkers::{Coworker, DEFAULT_BRANCH_BREAKING, Staff};
use crate::inbound::Tool;
use crate::job_report::{CI_REPORTER, Subject};
use crate::state::Level;
use crate::trigger::Trigger;

/// The row every desk has and nobody switches: what [`Signal::fixed`] says.
pub const ALWAYS: &str = "A direct message, always";

/// A signal an office's desks may wake on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "DeskSignal")]
pub struct Signal {
    /// What it is, as people read it: `A flaky test`.
    pub words: String,
    /// Where it comes from, as people call it: `CI`, `Sentry`, `GitHub or Linear`; none for a
    /// desk's own trigger, said in the office.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub from: Option<String>,
    /// Whether every desk is on it and none switches it: a direct message.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub fixed: bool,
    /// The kind of report it is, which a desk on it takes ([`Coworker::reports`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub report: Option<Subject>,
    /// The trigger it is, which a desk on it has ([`Coworker::triggers`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub trigger: Option<Trigger>,
    /// The desks on it, by nick, in the order they were added; every desk for
    /// [`Signal::fixed`].
    pub desks: Vec<String>,
}

/// The trigger a desk wakes on the default branch broken with, as the ready-made fixer has.
#[must_use]
pub fn default_branch_broken() -> Trigger {
    Trigger {
        state: Some(crate::ci::DEFAULT_BRANCH_STATE.to_owned()),
        level: Some(Level::Broken),
        said: None,
        reaction: None,
        landed: Vec::new(),
        failed: Vec::new(),
        every: None,
        at: None,
        day: None,
        instruction: None,
    }
}

/// `text` with its first letter a capital, as a row starts.
fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// Where reports of `kind` come from: zirc's own reporter, or the tools that send it.
fn from_of(kind: Subject) -> String {
    if let Some(reporter) = kind.reporter() {
        return reporter.to_owned();
    }
    let tools: Vec<&str> = Tool::ALL
        .into_iter()
        .filter(|tool| tool.subjects().contains(&kind))
        .map(Tool::name)
        .collect();
    tools.join(" or ")
}

/// Every signal `staff`'s desks may wake on, in the order Add a desk lists them: a direct
/// message; the default branch broken; each kind of report; then each other trigger a desk
/// has, once however many have it.
#[must_use]
pub fn of(staff: &Staff) -> Vec<Signal> {
    let names = |desks: Vec<&Coworker>| desks.into_iter().map(|d| d.name.clone()).collect();
    let on_trigger = |trigger: &Trigger| {
        names(
            staff
                .coworkers
                .iter()
                .filter(|desk| staff.duty(desk).triggers.contains(trigger))
                .collect(),
        )
    };
    let branch = default_branch_broken();
    let mut signals = vec![
        Signal {
            words: ALWAYS.to_owned(),
            from: None,
            fixed: true,
            report: None,
            trigger: None,
            desks: names(staff.coworkers.iter().collect()),
        },
        Signal {
            words: capital(DEFAULT_BRANCH_BREAKING),
            from: Some(CI_REPORTER.to_owned()),
            fixed: false,
            report: None,
            desks: on_trigger(&branch),
            trigger: Some(branch.clone()),
        },
    ];
    signals.extend(Subject::ALL.into_iter().map(|kind| {
        Signal {
            words: capital(kind.label()),
            from: Some(from_of(kind)),
            fixed: false,
            report: Some(kind),
            trigger: None,
            desks: names(
                staff
                    .coworkers
                    .iter()
                    .filter(|desk| staff.duty(desk).reports.contains(&kind))
                    .collect(),
            ),
        }
    }));
    let mut own: Vec<&Trigger> = Vec::new();
    for desk in &staff.coworkers {
        for trigger in staff.duty(desk).triggers {
            if *trigger != branch && !own.contains(&trigger) {
                own.push(trigger);
            }
        }
    }
    signals.extend(own.into_iter().map(|trigger| Signal {
        words: capital(&trigger.words()),
        from: None,
        fixed: false,
        report: None,
        desks: on_trigger(trigger),
        trigger: Some(trigger.clone()),
    }));
    signals
}

/// The TypeScript zirc.dev reads signals as.
#[must_use]
pub fn typescript(config: &ts_rs::Config) -> Vec<String> {
    vec![
        Signal::decl(config),
        format!("const SIGNAL_ALWAYS = {ALWAYS:?};"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_office_lists_each_signal_once_with_every_desk_on_it() {
        let desk = |name: &str, reports: Vec<Subject>, triggers: Vec<Trigger>| Coworker {
            brief: Some("Does things.".into()),
            reports,
            triggers,
            ..serde_json::from_value(serde_json::json!({ "name": name })).unwrap()
        };
        let weekly: Trigger =
            serde_json::from_value(serde_json::json!({"every": "7d", "instruction": "notes"}))
                .unwrap();
        let staff = Staff {
            former: Vec::new(),
            coworkers: vec![
                desk("john", vec![Subject::Flaky], vec![default_branch_broken()]),
                desk(
                    "noor",
                    vec![Subject::Flaky, Subject::Issue],
                    vec![weekly.clone()],
                ),
                desk("lisa", Vec::new(), vec![weekly.clone()]),
            ],
            jobs: Vec::new(),
        };
        let signals = of(&staff);
        let row = |words: &str| signals.iter().find(|s| s.words == words).unwrap();
        assert_eq!(signals[0].words, "A direct message, always");
        assert_eq!(signals[0].desks, ["john", "noor", "lisa"]);
        assert_eq!(row("The default branch is broken").desks, ["john"]);
        assert_eq!(row("A flaky test").desks, ["john", "noor"]);
        assert_eq!(row("A flaky test").from.as_deref(), Some("CI"));
        assert_eq!(row("A new issue").from.as_deref(), Some("GitHub or Linear"));
        assert!(row("An error").desks.is_empty());
        // A schedule two desks have is one row, after the office's own signals.
        assert_eq!(row("Every week").desks, ["noor", "lisa"]);
        assert_eq!(signals.last().unwrap().trigger, Some(weekly));
    }
}
