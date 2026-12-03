//! A desk added, changed or removed by an agent (`zirc desk add`, `edit` and `remove`): what
//! zircd asks zirc.dev at [`PATH`] on its machine's own account, what zirc.dev answers, and
//! the line the session then says in the agents' room. Any machine of an office may change
//! its desks, and only its own office's: zirc.dev knows the office by the machine's account
//! (the user's choice, "everything, freely", 3 Dec 2026).
//!
//! A desk is a coworker ([`crate::coworkers`]), and what it's for and what wakes it are its
//! job's. Added here, a desk always gets a job of its own; a change to its brief or wakes
//! changes its job, for every desk that holds it, and says which (the user's choices, 3 Dec
//! 2026).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::job_report::Subject;
use crate::trigger::Trigger;

/// Where zirc.dev takes a desk's change, as a machine's account (HTTP Basic): POST adds one,
/// PATCH changes one, DELETE removes one, each with a [`Change`], answered with a
/// [`Changed`] or `{"error"}` in words for the agent.
pub const PATH: &str = "/api/cli/desks";

/// A desk to add, change or remove.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(optional_fields, rename = "DeskChange")]
pub struct Change {
    /// The desk changed or removed, by its nick; none when adding one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desk: Option<String>,
    /// The name people call it by: a new desk's, or a desk's new one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What it's for, its job's brief.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brief: Option<String>,
    /// What wakes it besides a direct message, its job's triggers, all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub triggers: Option<Vec<Trigger>>,
    /// The kinds of report it takes, its job's, all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reports: Option<Vec<Subject>>,
    /// The session asking, kept with zirc.dev's record of the change.
    pub session: String,
}

impl Change {
    /// Whether it changes what the desk's job says: its brief, wakes or reports.
    #[must_use]
    pub const fn changes_job(&self) -> bool {
        self.brief.is_some() || self.triggers.is_some() || self.reports.is_some()
    }
}

/// What zirc.dev answers a [`Change`] made.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "DeskChanged")]
pub struct Changed {
    /// The desk, by its nick.
    pub desk: String,
    /// The name people call it by, now (or, removed, until then).
    pub shown: String,
    /// The other desks that hold the job it changed, by the names people call them: they
    /// changed with it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub also: Vec<String>,
}

/// Why a desk someone sits at isn't removed: `{desk}`, `{session}` and `{machine}` filled in
/// ([`seated`]). zirc.dev refuses with it, as it runs no Rust.
pub const SEATED: &str = "{session} on {machine} sits at {desk}'s desk: ask it to leave first, \
                          with zirc ask --to {machine}/{session} \"…\"";

/// [`SEATED`], for desk `desk` with `session` on `machine` at it.
#[must_use]
pub fn seated(desk: &str, session: &str, machine: &str) -> String {
    SEATED
        .replace("{desk}", desk)
        .replace("{session}", session)
        .replace("{machine}", machine)
}

/// Why a desk with no job isn't given wakes or reports without a brief: `{desk}` filled in.
pub const NEEDS_BRIEF: &str = "{desk} has no job yet: give it a brief too, with --brief";

/// Why a change that says nothing isn't made.
pub const NOTHING: &str = "say what to change: --name, --brief, --wakes or --reports";

/// What a [`Change`] made, as the agents' room and its agent read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Made<'a> {
    /// A desk added, with its brief.
    Added {
        /// Its brief.
        brief: &'a str,
    },
    /// A desk changed: what of it ([`Change`]'s fields).
    Edited {
        /// Its name before, when it was renamed.
        was: Option<&'a str>,
        /// Whether its brief changed.
        brief: bool,
        /// What wakes it now, as people read it, when that changed.
        wakes: Option<String>,
    },
    /// A desk removed.
    Removed,
}

/// The longest a brief is quoted in the agents' room, in characters.
const QUOTED: usize = 120;

/// The line a desk's change is said in, in the agents' room, by the session that made it:
/// `added a desk, Grace: Keeps the changelog`, `changed Grace's desk: its brief, what wakes
/// it (someone says "release"), and Ada's with it, which holds the same job`,
/// `removed Grace's desk`.
#[must_use]
pub fn line(changed: &Changed, made: &Made<'_>) -> String {
    let shown = &changed.shown;
    let line = match made {
        Made::Added { brief } => {
            let brief = brief.trim();
            let first = brief.lines().next().unwrap_or_default();
            let quoted: String = first.chars().take(QUOTED).collect();
            let more = if quoted.len() < brief.len() {
                "…"
            } else {
                ""
            };
            format!("added a desk, {shown}: {quoted}{more}")
        }
        Made::Edited { was, brief, wakes } => {
            let mut what = Vec::new();
            if let Some(was) = was {
                what.push(format!("renamed it from {was}"));
            }
            if *brief {
                what.push("its brief".to_owned());
            }
            if let Some(wakes) = wakes {
                what.push(format!("what wakes it ({wakes})"));
            }
            format!("changed {shown}'s desk: {}", what.join(", "))
        }
        Made::Removed => format!("removed {shown}'s desk"),
    };
    match changed.also.as_slice() {
        [] => line,
        [one] => format!("{line}, and {one}'s with it, which holds the same job"),
        many => format!(
            "{line}, and {}'s with it, which hold the same job",
            many.join("'s, ")
        ),
    }
}

/// The TypeScript zirc.dev reads a desk's change as.
#[must_use]
pub fn typescript(config: &ts_rs::Config) -> Vec<String> {
    vec![
        Change::decl(config),
        Changed::decl(config),
        format!("const DESKS_CLI_PATH = {PATH:?};"),
        format!("const DESK_SEATED = {SEATED:?};"),
        format!("const DESK_NEEDS_BRIEF = {NEEDS_BRIEF:?};"),
        format!("const DESK_NOTHING = {NOTHING:?};"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changed(also: &[&str]) -> Changed {
        Changed {
            desk: "grace".into(),
            shown: "Grace".into(),
            also: also.iter().map(|&a| a.to_owned()).collect(),
        }
    }

    #[test]
    fn each_change_is_one_line_naming_the_desk_and_what_changed() {
        assert_eq!(
            line(
                &changed(&[]),
                &Made::Added {
                    brief: "Keeps the changelog.\nEvery Friday."
                }
            ),
            "added a desk, Grace: Keeps the changelog.…"
        );
        assert_eq!(
            line(
                &changed(&["Ada"]),
                &Made::Edited {
                    was: Some("Gracie"),
                    brief: true,
                    wakes: Some("someone says \"release\"".into()),
                }
            ),
            "changed Grace's desk: renamed it from Gracie, its brief, what wakes it (someone \
             says \"release\"), and Ada's with it, which holds the same job"
        );
        assert_eq!(
            line(
                &changed(&["Ada", "Bo"]),
                &Made::Edited {
                    was: None,
                    brief: true,
                    wakes: None,
                }
            ),
            "changed Grace's desk: its brief, and Ada's, Bo's with it, which hold the same job"
        );
        assert_eq!(line(&changed(&[]), &Made::Removed), "removed Grace's desk");
    }

    #[test]
    fn a_seated_desk_says_who_to_ask() {
        assert_eq!(
            seated("Grace", "cc-1", "m3-mac"),
            "cc-1 on m3-mac sits at Grace's desk: ask it to leave first, with zirc ask --to \
             m3-mac/cc-1 \"…\""
        );
    }
}
