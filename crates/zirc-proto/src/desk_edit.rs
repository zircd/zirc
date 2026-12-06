//! A desk added, changed or removed by an agent (`zirc desk add`, `edit` and `remove`): what
//! zircd asks zirc.dev at [`PATH`] on its machine's own account, what zirc.dev answers, and
//! the line the session then says in the agents' room. Any machine of an office may change
//! its desks, and only its own office's: zirc.dev knows the office by the machine's account
//! (the user's choice, "everything, freely", 3 Dec 2026).
//!
//! A desk owns what it's for and what wakes it ([`crate::coworkers::Coworker::brief`]), and
//! may start from a template, a ready-made role or one of the office's own; a change changes
//! that desk alone. Signals may overlap, and the line says which desks now share one with it
//! ([`crate::signals`]); what comes wakes one of them (the user's choices, 3 Dec 2026).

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
    /// The template a new desk starts from, by name: a ready-made role (`fixer`) or one of
    /// the office's own; what else the change says replaces what it fills in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// What it's for, its own words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brief: Option<String>,
    /// What wakes it besides a direct message, all of its triggers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub triggers: Option<Vec<Trigger>>,
    /// The kinds of report it takes, all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reports: Option<Vec<Subject>>,
    /// That a rename may delete what was said with the handle the desk has
    /// ([`RENAME_FLAG`]): a rename to another handle is refused without it
    /// ([`rename_refused`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub delete_messages: bool,
    /// The session asking, kept with zirc.dev's record of the change.
    pub session: String,
}

impl Change {
    /// Whether it changes what the desk does or wakes on: its brief, wakes or reports.
    #[must_use]
    pub const fn changes_duty(&self) -> bool {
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

/// Why a change that says nothing isn't made.
pub const NOTHING: &str = "say what to change: --name, --does, --wakes or --reports";

/// How [`remove_asks`] and [`rename_asks`] end: every direct message with the desk's handle is
/// deleted on the office's server, whoever wrote it (the user's choice, 5 Dec 2026: "let's
/// delete the history, but also warn about deleting the history when renaming a desk"), for
/// good once its daily snapshots no longer hold them ([`crate::rooms::SNAPSHOT_DAYS`]), as a
/// room's delete prompt says.
fn messages_go() -> String {
    let days = crate::rooms::SNAPSHOT_DAYS;
    format!("Everyone's direct messages with them are deleted, for good after {days} days.")
}

/// What removing the desk `desk`, by the name it's shown by, asks first: its account goes from
/// the office's server with what was said with it ([`messages_go`]). zirc.dev, which runs no
/// Rust, fills `{desk}` in.
#[must_use]
pub fn remove_asks(desk: &str) -> String {
    format!(
        "Remove {desk}? A session at their desk is let go and their name is free again. {}",
        messages_go()
    )
}

/// What renaming the desk `desk` to `shown` asks first: its handle changes with its name (the
/// user's choice, 5 Dec 2026: "We want both display and nick to be changed"), so the one it
/// had goes as a removed desk's does ([`remove_asks`]).
#[must_use]
pub fn rename_asks(desk: &str, shown: &str) -> String {
    format!(
        "Rename {desk} to {shown}? Their handle changes with their name, and a session at \
         their desk is let go. {}",
        messages_go()
    )
}

/// The flag `zirc desk edit --name` needs when the new name changes the desk's handle (the
/// user's choice, 5 Dec 2026: "Require a flag"): a session can't be asked as a person is.
pub const RENAME_FLAG: &str = "--delete-messages";

/// Why the desk `desk` isn't renamed to another handle without [`RENAME_FLAG`]: what goes
/// with the one it has, as [`rename_asks`] asks a person.
#[must_use]
pub fn rename_refused(desk: &str) -> String {
    let days = crate::rooms::SNAPSHOT_DAYS;
    format!(
        "renaming {desk} changes its handle, and everyone's direct messages with it are \
         deleted, for good after {days} days: to rename it all the same, add {RENAME_FLAG}"
    )
}

/// What a line adds of a desk removed, or renamed to another handle ([`line`]), as
/// [`remove_asks`] and [`rename_asks`] warn before one.
const WITH_MESSAGES: &str = "and deleted the direct messages with it";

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
        /// Whether its handle changed with its name, and what was said with the one it had
        /// went.
        handle: bool,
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

/// The line a desk's change is said in, in the agents' room, by the session that made it,
/// `shares` being the other desks now on a signal it's on, by the names people call them:
/// `added a desk, Grace: Keeps the changelog`, `changed Grace's desk: its brief, what wakes
/// it (someone says "release"). It shares a signal with Ada`, `removed Grace's desk and deleted the direct messages with it`. What it
/// shares is a sentence of its own, the desk its subject, so it never reads as the brief's
/// (the design review, 3 Dec 2026).
#[must_use]
pub fn line(changed: &Changed, made: &Made<'_>, shares: &[String]) -> String {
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
            // A desk added from a role alone has no words of its own to quote.
            if quoted.is_empty() {
                format!("added a desk, {shown}")
            } else {
                format!("added a desk, {shown}: {quoted}{more}")
            }
        }
        Made::Edited {
            was,
            handle,
            brief,
            wakes,
        } => {
            let mut what = Vec::new();
            match was {
                Some(was) if *handle => {
                    what.push(format!("renamed it from {was} {WITH_MESSAGES}"));
                }
                Some(was) => what.push(format!("renamed it from {was}")),
                None => {}
            }
            if *brief {
                what.push("its brief".to_owned());
            }
            if let Some(wakes) = wakes {
                what.push(format!("what wakes it ({wakes})"));
            }
            format!("changed {shown}'s desk: {}", what.join(", "))
        }
        Made::Removed => format!("removed {shown}'s desk {WITH_MESSAGES}"),
    };
    let ends = if line.ends_with(['.', '!', '?', '…']) {
        " "
    } else {
        ". "
    };
    match shares {
        [] => line,
        [one] => format!("{line}{ends}It shares a signal with {one}"),
        many => format!(
            "{line}{ends}It shares signals with {}",
            crate::and_list(many)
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
        format!("const DESK_NOTHING = {NOTHING:?};"),
        format!("const DESK_REMOVE_ASKS = {:?};", remove_asks("{desk}")),
        format!(
            "const DESK_RENAME_ASKS = {:?};",
            rename_asks("{desk}", "{shown}")
        ),
        format!(
            "const DESK_RENAME_REFUSED = {:?};",
            rename_refused("{desk}")
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grace() -> Changed {
        Changed {
            desk: "grace".into(),
            shown: "Grace".into(),
        }
    }

    #[test]
    fn a_desk_added_from_a_role_alone_ends_on_its_name() {
        let added = Made::Added { brief: "" };
        assert_eq!(line(&grace(), &added, &[]), "added a desk, Grace");
    }

    #[test]
    fn each_change_is_one_line_naming_the_desk_and_what_changed() {
        assert_eq!(
            line(
                &grace(),
                &Made::Added {
                    brief: "Keeps the changelog.\nEvery Friday."
                },
                &[],
            ),
            "added a desk, Grace: Keeps the changelog.…"
        );
        assert_eq!(
            line(
                &grace(),
                &Made::Edited {
                    was: Some("Gracie"),
                    handle: true,
                    brief: true,
                    wakes: Some("someone says \"release\"".into()),
                },
                &["Ada".into()],
            ),
            "changed Grace's desk: renamed it from Gracie and deleted the direct messages with \
             it, its brief, what wakes it (someone says \"release\"). It shares a signal with Ada"
        );
        assert_eq!(
            line(
                &grace(),
                &Made::Edited {
                    was: None,
                    handle: false,
                    brief: true,
                    wakes: None,
                },
                &["Ada".into(), "Bo".into(), "Cy".into()],
            ),
            "changed Grace's desk: its brief. It shares signals with Ada, Bo and Cy"
        );
        assert_eq!(
            line(&grace(), &Made::Removed, &[]),
            "removed Grace's desk and deleted the direct messages with it"
        );
        // A brief that ends its sentence isn't given a second full stop.
        assert_eq!(
            line(
                &grace(),
                &Made::Added {
                    brief: "Keeps the changelog."
                },
                &["Ada".into()]
            ),
            "added a desk, Grace: Keeps the changelog. It shares a signal with Ada"
        );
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
