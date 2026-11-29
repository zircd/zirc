//! How an office stands: each signal the Office shows beside its rooms (the default branch,
//! builds, landings, deploys, overlaps, what's waiting for you, the office's server), named and
//! explained once, so zirc.dev's Office and the docs page that defines them ([`DOCS_PATH`]) say
//! the same. A signal shows only where the office has what sets it; one it lacks is a single
//! quiet row saying what to connect ([`Signal::missing`]).
//!
//! None of these is zirc's own: each is set by something any office can connect, which
//! [`Signal::needs`] names. Builds running isn't one: CI's step says a job only as it ends
//! ([`crate::ci::actions_step`]), so nothing says how many are running.

use serde::Serialize;

/// The docs page that defines every signal, each at its own anchor ([`Signal::id`]).
pub const DOCS_PATH: &str = "/docs/standing";

/// The docs page's title, and the Office column's heading.
pub const TITLE: &str = "How your office stands";

/// What a signal needs before an office has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Needs {
    /// Nothing: every office has it.
    Nothing,
    /// CI telling Zirc how its builds end ([`crate::ci::CONNECT_COMMAND`]).
    Ci,
    /// A deploy posting `kind: deploy` as it ends ([`crate::ci::DEPLOY_KIND`]).
    Deploy,
}

/// A signal of how the office stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Signal {
    /// Questions sessions and coworkers asked you, still open.
    Waiting,
    /// Whether a repository's default branch builds: the `master` state
    /// ([`crate::ci::DEFAULT_BRANCH_STATE`]).
    DefaultBranch,
    /// How CI's builds of branches ended.
    Builds,
    /// Changes that reached a default branch, and those a later one undid.
    Landings,
    /// What a deploy last said.
    Deploys,
    /// Sessions changing the same lines, and how that ended.
    Overlaps,
    /// Whether the office's server is open.
    Server,
}

impl Signal {
    /// Every signal, in the order the Office shows them.
    pub const ALL: [Self; 7] = [
        Self::Waiting,
        Self::DefaultBranch,
        Self::Builds,
        Self::Landings,
        Self::Deploys,
        Self::Overlaps,
        Self::Server,
    ];

    /// Its id, the anchor of its part of [`DOCS_PATH`].
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::DefaultBranch => "default-branch",
            Self::Builds => "builds",
            Self::Landings => "landings",
            Self::Deploys => "deploys",
            Self::Overlaps => "overlaps",
            Self::Server => "server",
        }
    }

    /// Its label. The default branch's is the generic one: where a repository's branch is
    /// known, the Office names it (`master`, `main`).
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Waiting => "Waiting for you",
            Self::DefaultBranch => "Default branch",
            Self::Builds => "Builds",
            Self::Landings => "Landed",
            Self::Deploys => "Production",
            Self::Overlaps => "Overlaps",
            Self::Server => "Office server",
        }
    }

    /// What it means, in one line.
    #[must_use]
    pub fn line(self) -> &'static str {
        match self {
            Self::Waiting => {
                "Questions your sessions and coworkers asked you that nobody has answered yet."
            }
            Self::DefaultBranch => {
                "Broken when a push build of the default branch fails; fine again when the job that failed passes."
            }
            Self::Builds => {
                "How CI's builds of your branches ended, and which branches' first build failed."
            }
            Self::Landings => {
                "Changes that reached the default branch, and how many a later change reverted."
            }
            Self::Deploys => "What your deploy last said: deployed, or failed.",
            Self::Overlaps => {
                "Sessions changing the same lines: settled when they landed one after the other, clashed when a landing conflicted."
            }
            Self::Server => {
                "Whether your office's server is open: where everyone's chat and every session's watch connect."
            }
        }
    }

    /// What the office connects to have it.
    #[must_use]
    pub fn needs(self) -> Needs {
        match self {
            Self::DefaultBranch | Self::Builds | Self::Landings => Needs::Ci,
            Self::Deploys => Needs::Deploy,
            Self::Waiting | Self::Overlaps | Self::Server => Needs::Nothing,
        }
    }

    /// The one quiet row the Office shows in its place while the office lacks what sets it.
    #[must_use]
    pub fn missing(self) -> Option<&'static str> {
        match self.needs() {
            Needs::Nothing => None,
            Needs::Ci => Some(CONNECT_CI),
            Needs::Deploy => Some(CONNECT_DEPLOY),
        }
    }
}

/// The quiet row in place of every signal CI sets, while the office has no CI.
pub const CONNECT_CI: &str = "Connect CI to see your default branch, builds and landings";

/// The quiet row in place of production, while no deploy has said anything.
pub const CONNECT_DEPLOY: &str = "Have your deploy tell Zirc to see production";

/// How many repositories an office has before anything names which one it's about (the user's
/// rule of 20 Nov 2026: repo labels only with more than one): zirc-chat's
/// `Chat::several_repositories` and zirc.dev's Office alike.
pub const REPOSITORIES_NAMED_FROM: usize = 2;

/// What the default branch's row says while no job of a push build of it is failing.
pub const FINE: &str = "Fine";

/// What it says while one is.
pub const BROKEN: &str = "Broken";

/// What the office server's row says while it's open.
pub const OPEN: &str = "Open";

/// The chip atop every page of an office on zirc.dev (board K1) while each signal it checked is
/// fine, before what it checked: `All fine · monorepo, server`.
pub const ALL_FINE: &str = "All fine";

/// The chip while one isn't, before what isn't: `Needs a look · monorepo`.
pub const NEEDS_A_LOOK: &str = "Needs a look";

/// How the chip names the office's server among what it checked.
pub const SERVER: &str = "server";

/// What a room heard today, as zirc.dev's Office says beside #agents and any app may: each
/// number's label, then the line under it, `{…}` filled in by whoever counts.
pub mod today {
    /// Wakes in the last day.
    pub const WAKES: &str = "Wakes";
    /// Under it, where zircd recorded what came of them.
    pub const ACTED: &str = "{acted} of {outcome} acted on";
    /// Under it, while none has an outcome yet.
    pub const NO_OUTCOME: &str = "none with an outcome yet";
    /// Under it, with no wakes.
    pub const NO_WAKES: &str = "no session was woken";
    /// Builds that failed their first try and landed after.
    pub const FIXED: &str = "CI failures fixed";
    /// Its number: `3 of 4`.
    pub const FIXED_OF: &str = "{fixed} of {failed}";
    /// Under it.
    pub const FIXED_UNDER: &str = "landed after a failed first try";
    /// Under it, while none failed.
    pub const NONE_FAILED: &str = "no first try failed";
    /// The median time from a failed build to its landing.
    pub const RED_TO_GREEN: &str = "Red to green";
    /// Under it.
    pub const RED_TO_GREEN_UNDER: &str = "median, from a failed build to its landing";
    /// Overlaps between sessions.
    pub const OVERLAPS: &str = "Overlaps";
    /// Under it: `45 settled · 16 conflicts`.
    pub const OVERLAPS_UNDER: &str = "{settled} settled · {conflicts}";
    /// One conflict, and many: `1 conflict`, `16 conflicts`.
    pub const CONFLICT: &str = "conflict";
    /// Many.
    pub const CONFLICTS: &str = "conflicts";
}

/// What the landings' row says of today: `12 today · 1 reverted` ([`landed_today`]).
pub const LANDED_TODAY: &str = "{landed} today · {reverted} reverted";

/// What the overlaps' row says of today: `4 settled · 1 clashed today` ([`overlaps_today`]).
pub const OVERLAPS_TODAY: &str = "{settled} settled · {clashed} clashed today";

/// [`LANDED_TODAY`] for `landed` landings, `reverted` of them reverted.
#[must_use]
pub fn landed_today(landed: u32, reverted: u32) -> String {
    LANDED_TODAY
        .replace("{landed}", &landed.to_string())
        .replace("{reverted}", &reverted.to_string())
}

/// [`OVERLAPS_TODAY`] for `settled` overlaps settled and `clashed` that clashed.
#[must_use]
pub fn overlaps_today(settled: u32, clashed: u32) -> String {
    OVERLAPS_TODAY
        .replace("{settled}", &settled.to_string())
        .replace("{clashed}", &clashed.to_string())
}

/// A signal as zirc.dev reads it.
#[derive(Serialize)]
struct Shown {
    id: &'static str,
    label: &'static str,
    line: &'static str,
    needs: Needs,
    missing: Option<&'static str>,
}

/// These as TypeScript, for the web app's generated file.
///
/// # Panics
///
/// Never: the signals serialize to JSON.
#[must_use]
pub fn typescript() -> Vec<String> {
    let shown: Vec<Shown> = Signal::ALL
        .iter()
        .map(|&s| Shown {
            id: s.id(),
            label: s.label(),
            line: s.line(),
            needs: s.needs(),
            missing: s.missing(),
        })
        .collect();
    vec![
        format!("const STANDING_DOCS_PATH = {DOCS_PATH:?};"),
        format!("const STANDING_TITLE = {TITLE:?};"),
        format!("const REPOSITORIES_NAMED_FROM = {REPOSITORIES_NAMED_FROM};"),
        format!("const STANDING_FINE = {FINE:?};"),
        format!("const STANDING_BROKEN = {BROKEN:?};"),
        format!("const STANDING_OPEN = {OPEN:?};"),
        format!(
            "const TODAY = {{ WAKES: {:?}, ACTED: {:?}, NO_OUTCOME: {:?}, NO_WAKES: {:?}, FIXED: {:?}, FIXED_OF: {:?}, FIXED_UNDER: {:?}, NONE_FAILED: {:?}, RED_TO_GREEN: {:?}, RED_TO_GREEN_UNDER: {:?}, OVERLAPS: {:?}, OVERLAPS_UNDER: {:?}, CONFLICT: {:?}, CONFLICTS: {:?} }} as const;",
            today::WAKES,
            today::ACTED,
            today::NO_OUTCOME,
            today::NO_WAKES,
            today::FIXED,
            today::FIXED_OF,
            today::FIXED_UNDER,
            today::NONE_FAILED,
            today::RED_TO_GREEN,
            today::RED_TO_GREEN_UNDER,
            today::OVERLAPS,
            today::OVERLAPS_UNDER,
            today::CONFLICT,
            today::CONFLICTS,
        ),
        format!("const STANDING_ALL_FINE = {ALL_FINE:?};"),
        format!("const STANDING_NEEDS_A_LOOK = {NEEDS_A_LOOK:?};"),
        format!("const STANDING_SERVER = {SERVER:?};"),
        format!("const STANDING_LANDED_TODAY = {LANDED_TODAY:?};"),
        format!("const STANDING_OVERLAPS_TODAY = {OVERLAPS_TODAY:?};"),
        format!(
            "const STANDING_SIGNALS: readonly {{ id: string; label: string; line: string; needs: \"nothing\" | \"ci\" | \"deploy\"; missing: string | null }}[] = {};",
            serde_json::to_string(&shown).expect("signals serialize")
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_signal_has_its_own_anchor_and_a_line_that_ends() {
        let mut ids: Vec<_> = Signal::ALL.iter().map(|s| s.id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), Signal::ALL.len());
        for s in Signal::ALL {
            assert!(s.line().ends_with('.'), "{s:?}");
            assert_eq!(s.missing().is_some(), s.needs() != Needs::Nothing, "{s:?}");
        }
    }

    #[test]
    fn todays_rows_say_their_counts() {
        assert_eq!(landed_today(12, 1), "12 today · 1 reverted");
        assert_eq!(overlaps_today(4, 0), "4 settled · 0 clashed today");
    }

    #[test]
    fn says_office_never_organisation() {
        for s in Signal::ALL {
            assert!(!s.line().contains("organisation"), "{s:?}");
        }
    }
}
