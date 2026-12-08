//! The Playbook page, as every app draws it (the user's choices, 5 Dec 2026, round 4 version
//! A): a summary, what needs a person, then two sections. "When something happens" holds the
//! team's hints, a row per moment ([`MOMENTS`]) in its family; "Before changing code" holds
//! its gotchas, a row per area of the code ([`area`]). Every phrase is decided here once
//! ([`WORDS`], [`MOMENTS`]); the office's server builds the page ([`page`]) from what it keeps
//! and serves it ([`PATH`]), so a lesson's words go from the office to the person's app and
//! nowhere else.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::counted;
use crate::gotchas::{self, Usage, Used};
use crate::hints::{Level, Quiet, Stored, When, kind};
use crate::suggestions::{self, Suggestion};

/// Where the office's server serves the page, on its content API.
pub const PATH: &str = "/playbook";

/// For how many days a lesson kept is new, until someone says the new ones look right.
pub const NEW_DAYS: u32 = 7;

/// Where a person says the new lessons look right, for the office.
pub const SEEN_PATH: &str = "/playbook/seen";

/// How many lines of one of Zirc's hints show under its heading before [`Words::more`].
pub const PREVIEW_LINES: u32 = 2;

/// How many lessons an opened area shows before the rest fold away ([`Area::more`]).
pub const FOLDED: usize = 3;

/// A family of moments, in the order the page lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(rename = "PlaybookFamily")]
pub enum Family {
    /// A session starting, or what its person does next.
    Starting,
    /// Other sessions' work meeting yours.
    Others,
    /// The session's own landing and builds.
    Landing,
    /// The default branch.
    Default,
    /// Something the session waits for.
    Waiting,
    /// What people and sessions say to it.
    Messages,
    /// A coworker's desk it sits at.
    Desk,
    /// Decisions, requests and reactions.
    Decisions,
}

impl Family {
    /// Its name, over its rows.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Starting => "Starting work",
            Self::Others => "Others' work",
            Self::Landing => "Your landing",
            Self::Default => "The default branch",
            Self::Waiting => "What you wait for",
            Self::Messages => "Messages",
            Self::Desk => "At a desk",
            Self::Decisions => "Decisions and reactions",
        }
    }
}

/// A moment a hint is for: its kind ([`crate::hints::kind`]), its family and its words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    /// The hint kind.
    pub kind: &'static str,
    /// Its family.
    pub family: Family,
    /// What happens, as its row says it.
    pub words: &'static str,
}

const fn moment(kind: &'static str, family: Family, words: &'static str) -> Moment {
    Moment {
        kind,
        family,
        words,
    }
}

/// Every moment a hint can be for, a kind each, in the page's order.
pub const MOMENTS: [Moment; 45] = [
    moment(
        kind::START,
        Family::Starting,
        "When a session starts its work",
    ),
    moment(
        kind::DESK_TAKEN,
        Family::Starting,
        "When a session sits at a desk",
    ),
    moment(
        kind::NEXT_PHONE,
        Family::Starting,
        "While its person's next step is the phone",
    ),
    moment(
        kind::NEXT_CI,
        Family::Starting,
        "While the office connects its CI",
    ),
    moment(
        kind::OVERLAP,
        Family::Others,
        "When someone else changes your files",
    ),
    moment(
        kind::OVERLAP_SAME_LINES,
        Family::Others,
        "When two worktrees change the same lines",
    ),
    moment(
        kind::CONFLICT_AHEAD,
        Family::Others,
        "When a push changes your lines",
    ),
    moment(
        kind::INTENT,
        Family::Others,
        "When a session is about to change your files",
    ),
    moment(
        kind::INTENT_ELSEWHERE,
        Family::Others,
        "When a session is about to change other parts of them",
    ),
    moment(
        kind::INTENT_SAME_LINES,
        Family::Others,
        "When a session is about to change your lines",
    ),
    moment(
        kind::PUSH,
        Family::Others,
        "When someone pushes under your files",
    ),
    moment(
        kind::PUSH_STACKED_ON,
        Family::Others,
        "When a branch built on yours is pushed",
    ),
    moment(
        kind::COMMIT,
        Family::Others,
        "When someone commits in your files",
    ),
    moment(
        kind::OVERLAPPING_LANDED,
        Family::Others,
        "When a branch changing your files lands",
    ),
    moment(kind::LANDED, Family::Landing, "When your landing lands"),
    moment(kind::FAILED, Family::Landing, "When your landing fails"),
    moment(
        kind::CONFLICTS,
        Family::Landing,
        "When your landing conflicts",
    ),
    moment(kind::TRIED, Family::Landing, "When your try passes"),
    moment(
        kind::BUILD_FAILED,
        Family::Landing,
        "When a build of your branch fails",
    ),
    moment(
        kind::BUILD_TEST,
        Family::Landing,
        "When your user sends a test failure",
    ),
    moment(
        kind::DEFAULT_BROKEN,
        Family::Default,
        "When the default branch is broken",
    ),
    moment(
        kind::DEFAULT_MOVED,
        Family::Default,
        "When the default branch moves under you",
    ),
    moment(
        kind::AWAITED,
        Family::Waiting,
        "When a landing you wait for lands",
    ),
    moment(
        kind::AWAITED_UNLANDED,
        Family::Waiting,
        "When a landing you wait for doesn't land",
    ),
    moment(
        kind::STATE_OK,
        Family::Waiting,
        "When a state you wait on is fine again",
    ),
    moment(
        kind::STATE_NOT_OK,
        Family::Waiting,
        "When a state you wait on breaks",
    ),
    moment(
        kind::DEPLOYED,
        Family::Waiting,
        "When a deploy you wait for is out",
    ),
    moment(
        kind::DEPLOY_FAILED,
        Family::Waiting,
        "When a deploy you wait for fails",
    ),
    moment(
        kind::DEPLOY_APPROVAL,
        Family::Waiting,
        "When a deploy waits for approval",
    ),
    moment(kind::POST, Family::Messages, "When a post names you"),
    moment(kind::DM, Family::Messages, "When your user writes to you"),
    moment(
        kind::QUERY,
        Family::Messages,
        "When another session asks you",
    ),
    moment(
        kind::ANSWER,
        Family::Messages,
        "When your question is answered",
    ),
    moment(
        kind::ANSWER_REFUSED,
        Family::Messages,
        "When your question is refused",
    ),
    moment(
        kind::COLLEAGUE_REPLY,
        Family::Messages,
        "When a colleague replies to you",
    ),
    moment(
        kind::NOTE,
        Family::Messages,
        "When a session leaves you a note",
    ),
    moment(
        kind::DESK_MESSAGE,
        Family::Desk,
        "When someone writes to your desk",
    ),
    moment(
        kind::DESK_WOKE,
        Family::Desk,
        "When what your desk wakes on happens",
    ),
    moment(
        kind::DECISION,
        Family::Decisions,
        "When a decision concerns you",
    ),
    moment(
        kind::DECISION_CLAIMED,
        Family::Decisions,
        "When a decision may not be its decider's",
    ),
    moment(
        kind::REQUEST_ANSWERED,
        Family::Decisions,
        "When your user answers your request",
    ),
    moment(
        kind::REACTION_ISSUE,
        Family::Decisions,
        "When your user reacts to an issue",
    ),
    moment(
        kind::REACTION_PERSON,
        Family::Decisions,
        "When your user reacts to a person's words",
    ),
    moment(
        kind::REACTION_AGENT,
        Family::Decisions,
        "When your user reacts to a session's post",
    ),
    moment(
        kind::REACTION_OTHER,
        Family::Decisions,
        "When your user reacts to anything else",
    ),
];

/// The moment of hint kind `kind`, if there is one.
#[must_use]
pub fn moment_of(kind: &str) -> Option<&'static Moment> {
    MOMENTS.iter().find(|moment| moment.kind == kind)
}

/// A level, as a hint says it on the page: `Act`, `Tell`, `Quiet`.
#[must_use]
pub fn level_words(level: Level) -> &'static str {
    match level {
        Level::Act => "Act",
        Level::Tell => "Tell",
        Level::Quiet => "Quiet",
    }
}

/// What a required hint says in place of its level.
pub const REQUIRED: &str = "Required";

/// Between words that go together on a line: `Act · Tell`.
const DOT: &str = " · ";

/// A hint's conditions in words, as its opened row says them: `when it names you`, `on
/// branches api-*`; nothing without any.
#[must_use]
pub fn when_words(when: &When) -> Option<String> {
    let parts: Vec<String> = [
        when.names_me.map(|yes| {
            (if yes {
                "when it names you"
            } else {
                "when it doesn't name you"
            })
            .to_owned()
        }),
        when.lockfile.map(|yes| {
            (if yes {
                "when every path is a lockfile"
            } else {
                "when a path isn't a lockfile"
            })
            .to_owned()
        }),
        when.branch
            .as_ref()
            .map(|branch| format!("on branches {branch}")),
        when.channel.as_ref().map(|channel| format!("in {channel}")),
        when.emoji.as_ref().map(|emoji| format!("for {emoji}")),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// The area of the code a gotcha is about: the directory all its paths share, at most two
/// segments, ending in `/`, such as `web/src/`; empty when they share none: the repository's
/// root, which a row names by its repository alone ([`Words::whole_repository`] in an office
/// with one).
#[must_use]
pub fn area(paths: &[String]) -> String {
    let dirs: Vec<Vec<&str>> = paths
        .iter()
        .map(|path| {
            let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
            // A path ending in `/` is a directory; else its last part may be a file, and only a
            // name with a dot is taken for one.
            let file = !path.ends_with('/') && parts.last().is_some_and(|last| last.contains('.'));
            parts[..parts.len() - usize::from(file)].to_vec()
        })
        .collect();
    let mut shared: Vec<&str> = dirs.first().cloned().unwrap_or_default();
    for dir in &dirs[1.min(dirs.len())..] {
        let same = shared.iter().zip(dir).take_while(|(a, b)| a == b).count();
        shared.truncate(same);
    }
    shared.truncate(2);
    if shared.is_empty() {
        String::new()
    } else {
        format!("{}/", shared.join("/"))
    }
}

/// How the page's rows are ordered.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(rename = "PlaybookSort")]
pub enum Sort {
    /// Newest use first.
    #[default]
    Last,
    /// Most uses first.
    Most,
}

/// The page's fixed words: what every app shows of it that no count or lesson decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "PlaybookWords", rename_all = "camelCase")]
pub struct Words {
    /// The page's title.
    pub title: &'static str,
    /// The line under it.
    pub about: &'static str,
    /// The link to how it works, after that line.
    pub how: &'static str,
    /// Over what waits for a person.
    pub needs: &'static str,
    /// The filter's prompt.
    pub filter: &'static str,
    /// The sorts, [`Sort::Last`]'s and [`Sort::Most`]'s.
    pub last_used: &'static str,
    /// See [`Words::last_used`].
    pub most_used: &'static str,
    /// The hints' section's title.
    pub hints: &'static str,
    /// Under it.
    pub hints_about: &'static str,
    /// Its button.
    pub add_hint: &'static str,
    /// While the team has no hint of its own.
    pub no_hints: &'static str,
    /// The gotchas' section's title.
    pub gotchas: &'static str,
    /// Under it.
    pub gotchas_about: &'static str,
    /// While the team has no gotcha.
    pub no_gotchas: &'static str,
    /// While the filter leaves a section nothing.
    pub no_match: &'static str,
    /// An item never used in the days counted.
    pub not_used: &'static str,
    /// The area of a gotcha about a repository's root, in an office with one repository.
    pub whole_repository: &'static str,
    /// Before whom an item reached.
    pub reached: &'static str,
    /// Folds an opened area's lessons back.
    pub fewer: &'static str,
    /// Opens a suggested lesson's list, from Needs you.
    pub review: &'static str,
    /// Shows the hints nobody used, from Needs you.
    pub show: &'static str,
    /// Keeps a suggested lesson, as a person's 👍 does.
    pub keep: &'static str,
    /// Mutes one, as a person's 👎 does.
    pub mute: &'static str,
    /// Edits a hint in place.
    pub edit: &'static str,
    /// Removes a hint.
    pub remove: &'static str,
    /// Retires a gotcha, as `zirc gotcha --retire` does.
    pub retire: &'static str,
    /// Saves an edited hint.
    pub save: &'static str,
    /// Leaves it as it was.
    pub cancel: &'static str,
    /// The line a removed hint leaves, with [`Words::undo`].
    pub removed: &'static str,
    /// The line a retired gotcha leaves.
    pub retired: &'static str,
    /// Brings a removed hint back.
    pub undo: &'static str,
    /// What a lesson kept lately says until someone says it looks right.
    pub new: &'static str,
    /// Says the new lessons look right, for the whole office, which clears [`Words::new`].
    pub looks_right: &'static str,
    /// The edit form's fields: the hint's words, level, whether it's required and its
    /// conditions.
    pub words_field: &'static str,
    /// See [`Words::words_field`].
    pub level_field: &'static str,
    /// See [`Words::words_field`].
    pub required_field: &'static str,
    /// See [`Words::words_field`].
    pub when_field: &'static str,
    /// Quiets a lesson for [`crate::hints::QUIET_DAYS`].
    pub quiet: &'static str,
    /// Ends a lesson's quiet.
    pub unquiet: &'static str,
    /// After how many of a row's lessons are quiet, in its head: `1 snoozed`.
    pub quieted: &'static str,
    /// Shows the rest of one of Zirc's hints' words, past [`PREVIEW_LINES`].
    pub more: &'static str,
    /// Folds them back.
    pub less: &'static str,
    /// The row of Zirc's own hints, at the foot of the hints' section.
    pub defaults: &'static str,
    /// Under it, opened.
    pub defaults_about: &'static str,
}

/// The page's fixed words.
pub const WORDS: Words = Words {
    title: "Playbook",
    about: "What your sessions hear at the right moment.",
    how: "How it works",
    needs: "Needs you",
    filter: "Filter by path, words or who",
    last_used: "Last used",
    most_used: "Most used",
    hints: "When something happens",
    hints_about: "What a session does at each moment. Where the team has no hint, Zirc's default holds.",
    add_hint: "Add a hint",
    no_hints: "None of your own yet: Zirc's defaults hold.",
    gotchas: "Before changing code",
    gotchas_about: "Lessons a session hears as it starts changing these paths.",
    no_gotchas: "None yet. A session keeps one with zirc gotcha.",
    no_match: "Nothing matches the filter.",
    not_used: "Not used yet",
    whole_repository: "whole repository",
    reached: "Reached",
    fewer: "Fewer lessons",
    review: "Review",
    show: "Show",
    keep: "Keep",
    mute: "Mute",
    edit: "Edit",
    remove: "Remove",
    retire: "Retire",
    save: "Save",
    cancel: "Cancel",
    removed: "Hint removed.",
    retired: "Gotcha retired.",
    undo: "Undo",
    new: "New",
    looks_right: "Looks right",
    words_field: "Words",
    level_field: "Level",
    required_field: "Required",
    when_field: "Condition",
    quiet: "Snooze for 30 days",
    unquiet: "Unsnooze",
    quieted: "snoozed",
    more: crate::fold::SHOW_MORE,
    less: crate::fold::SHOW_LESS,
    defaults: "Zirc's defaults",
    defaults_about: "What a session hears where the team has no hint of its own. Turn one off to hear nothing.",
};

/// One summary tile: a count and what it counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "PlaybookTile")]
pub struct Tile {
    /// The count.
    pub count: u64,
    /// What it counts: `hints for 4 moments`.
    pub words: String,
}

/// What a line of Needs you is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(rename = "PlaybookNeedKind")]
pub enum NeedKind {
    /// Suggested lessons waiting for a person's keep or mute.
    Suggested,
    /// The team's hints nobody used in the days counted.
    Unused,
    /// Lessons kept lately that nobody has said look right.
    New,
}

/// A suggested lesson, waiting for a person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "PlaybookSuggested")]
pub struct Suggested {
    /// Its id, which keeping or muting it names.
    pub id: String,
    /// The lesson proposed.
    pub text: String,
    /// The paths it's about.
    pub paths: Vec<String>,
}

/// One line of Needs you.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "PlaybookNeed")]
pub struct Need {
    /// What it's about.
    pub kind: NeedKind,
    /// What it says: `2 suggested lessons to keep or mute`.
    pub words: String,
    /// Its button: [`Words::review`] or [`Words::show`].
    pub action: String,
    /// The suggested lessons, for [`NeedKind::Suggested`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<Suggested>>")]
    pub suggested: Vec<Suggested>,
    /// A second button, [`Words::looks_right`] for [`NeedKind::New`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub confirm: Option<String>,
    /// The new lessons, by message id, for [`NeedKind::New`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub lessons: Vec<String>,
    /// The hints nobody used, by id, for [`NeedKind::Unused`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub hints: Vec<String>,
}

/// How often an item was used in the days counted, and whom it reached this week.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "PlaybookItemUses")]
pub struct Uses {
    /// How many times; 0 when never.
    pub count: u64,
    /// When last, in RFC 3339, which each app says as time ago.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last: Option<String>,
    /// How many sessions it reached in the last [`gotchas::REACHED_DAYS`].
    pub reached: u64,
    /// Their names: a coworker's nick, which an app shows as the coworker.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub names: Vec<String>,
    /// A gotcha's: what followed it in the days counted, as [`after_words`] says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub after: Option<String>,
}

impl Uses {
    fn of(used: Option<&Used>) -> Self {
        used.map_or(
            Self {
                count: 0,
                last: None,
                reached: 0,
                names: Vec::new(),
                after: None,
            },
            |used| Self {
                count: used.count,
                last: Some(used.last.clone()),
                reached: used.reached,
                names: used.names.clone(),
                after: None,
            },
        )
    }

    /// A gotcha's uses: [`Self::of`], with what followed it, `text` being its words.
    fn of_gotcha(used: Option<&Used>, text: &str) -> Self {
        Self {
            after: used.and_then(|used| after_words(used, gotchas::names_a_target(text))),
            ..Self::of(used)
        }
    }
}

/// What followed a gotcha in the days counted, beside its uses, which are over the same
/// days: `12 landings there`, and, for one that names a target, how many failed on it:
/// `, 2 failed on its target` or `, none failed on its target`. A target, not a test: a
/// gotcha may name one that only builds. `None` while no landing concerned it.
#[must_use]
pub fn after_words(used: &Used, names_target: bool) -> Option<String> {
    if used.after == 0 {
        return None;
    }
    let landings = if used.after == 1 {
        "1 landing there".to_owned()
    } else {
        format!("{} landings there", used.after)
    };
    Some(match (names_target, used.failed) {
        (false, 0) => landings,
        (true, 0) => format!("{landings}, none failed on its target"),
        (_, failed) => format!("{landings}, {failed} failed on its target"),
    })
}

/// One of the team's hints, in its moment's opened row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "PlaybookHint")]
pub struct HintItem {
    /// The hint as the server keeps it, which editing and removing it name.
    pub stored: Stored,
    /// Its level, or [`REQUIRED`]: `Act`.
    pub level: String,
    /// Its conditions in words ([`when_words`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub when: Option<String>,
    /// Its uses.
    pub uses: Uses,
    /// While it's quiet: `Snoozed until 4 Jan` ([`quiet_words`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub quiet: Option<String>,
}

/// A moment's row: what happens, and the team's hints for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "PlaybookMoment")]
pub struct MomentRow {
    /// Its hint kind, which an opened row shows.
    pub kind: String,
    /// What happens: `When the default branch is broken`.
    pub words: String,
    /// Its hints' levels: `Required · Tell`.
    pub levels: String,
    /// Whether one of them is required, which the levels' words show in the signal colour.
    pub required: bool,
    /// How often its hints were used, together.
    pub count: u64,
    /// How many of its hints are quiet, for its head: `1 snoozed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub quiet: Option<String>,
    /// Its hints.
    pub hints: Vec<HintItem>,
}

/// A family's moments, under its name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "PlaybookFamilyRows")]
pub struct FamilyRows {
    /// The family.
    pub family: Family,
    /// Its name.
    pub name: String,
    /// Its moments with a hint of the team's.
    pub moments: Vec<MomentRow>,
}

/// One lesson, in its area's opened row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "PlaybookLesson")]
pub struct Lesson {
    /// The gotcha, as the server lists it, which retiring it names.
    pub listed: gotchas::Listed,
    /// [`Words::new`] while it's new ([`NEW_DAYS`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub new: Option<String>,
    /// Its uses.
    pub uses: Uses,
    /// Its key ([`gotchas::Gotcha::key`]), which quieting it names.
    pub key: String,
    /// While it's quiet, as [`HintItem::quiet`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub quiet: Option<String>,
}

/// An area's row: where in the code, and its lessons.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "PlaybookArea")]
pub struct Area {
    /// The area: `web/src/`, after its repository's name when the office has more than one
    /// (`api · web/src/`).
    pub area: String,
    /// How many lessons: `14 lessons`.
    pub lessons_words: String,
    /// How often its lessons were used, together.
    pub count: u64,
    /// How many of its lessons are quiet, for its head, as [`MomentRow::quiet`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub quiet: Option<String>,
    /// Its lessons; those past [`FOLDED`] fold away.
    pub lessons: Vec<Lesson>,
    /// What unfolds the rest: `11 more lessons`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub more: Option<String>,
}

/// One of Zirc's own hints, in the defaults' opened row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "PlaybookDefaultHint")]
pub struct DefaultHint {
    /// Its id, which turning it on or off names ([`DEFAULT_PATH`]).
    pub id: String,
    /// Its heading: what happens, then its conditions in words ([`when_words`]), as
    /// `When others change your files · when every path is a lockfile`.
    pub heading: String,
    /// Its level: `Act`.
    pub level: String,
    /// What it says, under its heading, its first [`PREVIEW_LINES`] shown until
    /// [`Words::more`] opens the rest.
    pub text: String,
    /// Whether it's on for the office.
    pub on: bool,
}

/// A family's defaults, under its name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "PlaybookDefaultFamily")]
pub struct DefaultFamily {
    /// The family.
    pub family: Family,
    /// Its name.
    pub name: String,
    /// How many, and how many are off: `9 hints · 1 off`.
    pub count: String,
    /// Whether it starts opened: when a filter leaves it hints, which it opens to show.
    pub opened: bool,
    /// Its hints, in the moments' order.
    pub hints: Vec<DefaultHint>,
}

/// The row of Zirc's own hints, folded at the foot of the hints' section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "PlaybookDefaults")]
pub struct Defaults {
    /// Its words: [`Words::defaults`].
    pub words: String,
    /// How many, and how many are off: `45 hints · 2 off`.
    pub count: String,
    /// Its families, as the filter leaves them.
    pub families: Vec<DefaultFamily>,
}

/// The page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "PlaybookPage")]
pub struct Page {
    /// The summary tiles.
    pub summary: Vec<Tile>,
    /// What waits for a person; nothing when nothing does.
    pub needs: Vec<Need>,
    /// How the rows are ordered.
    pub sort: Sort,
    /// How many hints the hints' section says it holds, as `5 hints`.
    pub hints_count: String,
    /// The hints' families with a row.
    pub families: Vec<FamilyRows>,
    /// What the hints' section says when it has no row: [`Words::no_hints`], or
    /// [`Words::no_match`] when the filter left none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hints_empty: Option<String>,
    /// How many gotchas the gotchas' section says it holds, as `60 gotchas`.
    pub gotchas_count: String,
    /// The gotchas' areas.
    pub areas: Vec<Area>,
    /// What the gotchas' section says when it has no row, as [`Page::hints_empty`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub gotchas_empty: Option<String>,
    /// Over how many days uses are counted.
    pub days: u32,
    /// Zirc's own hints, the hints' section's last row; none when the filter leaves none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub defaults: Option<Defaults>,
}

/// What the page is built from: what the office's server keeps, and how the person asks for
/// it.
#[derive(Debug, Clone, Copy)]
pub struct Facts<'a> {
    /// The team's hints.
    pub hints: &'a [Stored],
    /// Its gotchas.
    pub gotchas: &'a [gotchas::Listed],
    /// How often each was used.
    pub usage: &'a Usage,
    /// Its suggestions, in any state: only those proposed wait for a person.
    pub suggestions: &'a [Suggestion],
    /// How the rows are ordered.
    pub sort: Sort,
    /// The filter: every word must be in an item's words, case ignored.
    pub filter: &'a str,
    /// [`NEW_DAYS`] ago, in RFC 3339 UTC: a lesson kept since is new.
    pub new_days_ago: &'a str,
    /// When someone last said the new lessons look right, in RFC 3339 UTC: a lesson kept
    /// before then isn't new.
    pub seen: Option<&'a str>,
    /// Zirc's own hints the office turned off, by id.
    pub off: &'a [String],
    /// The lessons quieted for a while.
    pub quiet: &'a [Quiet],
    /// Now, in seconds since 1970: a lesson's quiet ends then.
    pub now: u64,
}

/// [`Facts`] as JSON gives them, owned: what an app or a test that has them as JSON builds the
/// page from ([`Given::facts`]).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Given {
    /// The team's hints.
    #[serde(default)]
    pub hints: Vec<Stored>,
    /// Its gotchas.
    #[serde(default)]
    pub gotchas: Vec<gotchas::Listed>,
    /// How often each was used.
    #[serde(default)]
    pub usage: Usage,
    /// Its suggestions.
    #[serde(default)]
    pub suggestions: Vec<Suggestion>,
    /// How the rows are ordered.
    #[serde(default)]
    pub sort: Sort,
    /// The filter.
    #[serde(default)]
    pub filter: String,
    /// See [`Facts::new_days_ago`].
    #[serde(default)]
    pub new_days_ago: String,
    /// See [`Facts::seen`].
    #[serde(default)]
    pub seen: Option<String>,
    /// See [`Facts::off`].
    #[serde(default)]
    pub off: Vec<String>,
    /// See [`Facts::quiet`].
    #[serde(default)]
    pub quiet: Vec<Quiet>,
    /// See [`Facts::now`].
    #[serde(default)]
    pub now: u64,
}

impl Given {
    /// Them, as [`page`] takes them.
    #[must_use]
    pub fn facts(&self) -> Facts<'_> {
        Facts {
            hints: &self.hints,
            gotchas: &self.gotchas,
            usage: &self.usage,
            suggestions: &self.suggestions,
            sort: self.sort,
            filter: &self.filter,
            new_days_ago: &self.new_days_ago,
            seen: self.seen.as_deref(),
            off: &self.off,
            quiet: &self.quiet,
            now: self.now,
        }
    }
}

/// Whether every word of `filter` is in `words`, case ignored.
fn matches(filter: &str, words: &[&str]) -> bool {
    let haystack = words.join(" ").to_lowercase();
    filter
        .to_lowercase()
        .split_whitespace()
        .all(|word| haystack.contains(word))
}

/// The order `sort` puts two items' uses in: those used first, then newest or most used.
fn by(sort: Sort, a: &Uses, b: &Uses) -> std::cmp::Ordering {
    let newest = b.last.cmp(&a.last);
    match sort {
        Sort::Last => newest,
        Sort::Most => b.count.cmp(&a.count).then(newest),
    }
}

/// The page, from `facts`.
#[must_use]
pub fn page(facts: &Facts) -> Page {
    let Facts {
        hints,
        gotchas,
        usage,
        suggestions,
        sort,
        filter,
        ..
    } = *facts;
    let new = |listed: &gotchas::Listed| is_new(listed.gotcha.at.as_deref(), facts);
    let heard: u64 = usage
        .hints
        .values()
        .chain(usage.gotchas.values())
        .map(|u| u.count)
        .sum();
    let moments: BTreeSet<&str> = hints.iter().map(|h| h.hint.kind.as_str()).collect();
    let areas_all: BTreeSet<String> = gotchas.iter().map(|g| area(&g.gotcha.paths)).collect();
    let summary = vec![
        Tile {
            count: hints.len() as u64,
            words: format!(
                "{} for {}",
                if hints.len() == 1 { "hint" } else { "hints" },
                counted(moments.len(), "moment", "moments")
            ),
        },
        Tile {
            count: gotchas.len() as u64,
            words: format!(
                "{} in {} of the code",
                if gotchas.len() == 1 {
                    "gotcha"
                } else {
                    "gotchas"
                },
                counted(areas_all.len(), "area", "areas")
            ),
        },
        Tile {
            count: heard,
            words: format!(
                "{} a session heard one in the last {} days",
                if heard == 1 { "time" } else { "times" },
                usage.days
            ),
        },
    ];
    let empty = |rows: bool, none: bool, words: &str| {
        (!rows).then(|| if none { words } else { WORDS.no_match }.to_owned())
    };
    let quiet = |id: &str| {
        facts
            .quiet
            .iter()
            .find(|quiet| quiet.id == id && quiet.until > facts.now)
            .map(|quiet| quiet_words(quiet.until))
    };
    let families = families(hints, usage, sort, filter, &quiet);
    let areas = areas(gotchas, usage, sort, filter, &new, &quiet);
    let mut needs = needs(hints, usage, suggestions);
    let fresh: Vec<String> = gotchas
        .iter()
        .filter(|listed| new(listed))
        .filter_map(|listed| listed.gotcha.id.clone())
        .collect();
    if !fresh.is_empty() {
        needs.push(Need {
            kind: NeedKind::New,
            words: format!(
                "{} this week",
                counted(fresh.len(), "new lesson", "new lessons")
            ),
            action: WORDS.review.to_owned(),
            confirm: Some(WORDS.looks_right.to_owned()),
            suggested: Vec::new(),
            lessons: fresh,
            hints: Vec::new(),
        });
    }
    Page {
        summary,
        needs,
        sort,
        hints_count: counted(hints.len(), "hint", "hints"),
        hints_empty: empty(!families.is_empty(), hints.is_empty(), WORDS.no_hints),
        families,
        gotchas_count: counted(gotchas.len(), "gotcha", "gotchas"),
        gotchas_empty: empty(!areas.is_empty(), gotchas.is_empty(), WORDS.no_gotchas),
        areas,
        days: usage.days,
        defaults: defaults(facts.off, filter),
    }
}

/// `Snoozed until 4 Jan`: a lesson quiet `until` (seconds since 1970), by its day in UTC.
#[must_use]
pub fn quiet_words(until: u64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    // Howard Hinnant's days-to-civil, for the day and month of a day since 1970.
    let z = until / 86_400 + 719_468;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let name = usize::try_from(month - 1).map_or("", |at| MONTHS[at]);
    format!("Snoozed until {day} {name}")
}

/// Zirc's own hints, by family, each on unless `off` names it, as the filter leaves them.
fn defaults(off: &[String], filter: &str) -> Option<Defaults> {
    let all = crate::hints::defaults();
    let mut families: Vec<DefaultFamily> = Vec::new();
    for moment in &MOMENTS {
        for hint in all.iter().filter(|hint| hint.kind == moment.kind) {
            let when = when_words(&hint.when);
            let words = [
                moment.words,
                moment.kind,
                &hint.text,
                when.as_deref().unwrap_or_default(),
            ];
            if !matches(filter, &words) {
                continue;
            }
            let id = hint.id();
            let item = DefaultHint {
                on: !off.contains(&id),
                id,
                heading: match when {
                    Some(when) => format!("{}{DOT}{when}", moment.words),
                    None => moment.words.to_owned(),
                },
                level: level_words(hint.level).to_owned(),
                text: hint.text.clone(),
            };
            match families.last_mut() {
                Some(rows) if rows.family == moment.family => rows.hints.push(item),
                _ => families.push(DefaultFamily {
                    family: moment.family,
                    name: moment.family.name().to_owned(),
                    count: String::new(),
                    opened: !filter.trim().is_empty(),
                    hints: vec![item],
                }),
            }
        }
    }
    for family in &mut families {
        let off = family.hints.iter().filter(|hint| !hint.on).count();
        family.count = off_words(family.hints.len(), off);
    }
    let off = all.iter().filter(|hint| off.contains(&hint.id())).count();
    (!families.is_empty()).then(|| Defaults {
        words: WORDS.defaults.to_owned(),
        count: off_words(all.len(), off),
        families,
    })
}

/// `9 hints · 1 off`: how many hints, and how many of them are off.
fn off_words(hints: usize, off: usize) -> String {
    let count = counted(hints, "hint", "hints");
    if off == 0 {
        count
    } else {
        format!("{count}{DOT}{off} off")
    }
}

/// `1 snoozed`: how many of a row's lessons are quiet, for its head; none when none is.
fn quiet_count(quiet: usize) -> Option<String> {
    (quiet > 0).then(|| format!("{quiet} {}", WORDS.quieted))
}

fn needs(hints: &[Stored], usage: &Usage, suggestions: &[Suggestion]) -> Vec<Need> {
    let suggested: Vec<Suggested> = suggestions
        .iter()
        .filter(|s| s.state == suggestions::State::Proposed)
        .map(|s| Suggested {
            id: s.id.clone(),
            text: s.text.clone().unwrap_or_else(|| s.facts()),
            paths: s.paths.clone(),
        })
        .collect();
    let unused: Vec<String> = hints
        .iter()
        .filter(|h| !usage.hints.contains_key(&h.id))
        .map(|h| h.id.clone())
        .collect();
    let mut needs = Vec::new();
    if !suggested.is_empty() {
        needs.push(Need {
            kind: NeedKind::Suggested,
            words: format!(
                "{} to keep or mute",
                counted(suggested.len(), "suggested lesson", "suggested lessons")
            ),
            action: WORDS.review.to_owned(),
            confirm: None,
            suggested,
            lessons: Vec::new(),
            hints: Vec::new(),
        });
    }
    if !unused.is_empty() {
        needs.push(Need {
            kind: NeedKind::Unused,
            words: format!(
                "{} been used in {} days",
                if unused.len() == 1 {
                    "1 hint hasn't".to_owned()
                } else {
                    format!("{} hints haven't", unused.len())
                },
                usage.days
            ),
            action: WORDS.show.to_owned(),
            confirm: None,
            suggested: Vec::new(),
            lessons: Vec::new(),
            hints: unused,
        });
    }
    needs
}

fn families(
    hints: &[Stored],
    usage: &Usage,
    sort: Sort,
    filter: &str,
    quiet: &impl Fn(&str) -> Option<String>,
) -> Vec<FamilyRows> {
    let mut by_kind: BTreeMap<&str, Vec<HintItem>> = BTreeMap::new();
    for stored in hints {
        let moment = moment_of(&stored.hint.kind);
        let when = when_words(&stored.hint.when);
        let words = [
            moment.map_or("", |m| m.words),
            &stored.hint.kind,
            &stored.hint.text,
            when.as_deref().unwrap_or_default(),
            &stored.scope,
            &stored.by,
            stored.session.as_deref().unwrap_or_default(),
        ];
        if !matches(filter, &words) {
            continue;
        }
        by_kind
            .entry(stored.hint.kind.as_str())
            .or_default()
            .push(HintItem {
                level: if stored.hint.required {
                    REQUIRED
                } else {
                    level_words(stored.hint.level)
                }
                .to_owned(),
                when,
                uses: Uses::of(usage.hints.get(&stored.id)),
                quiet: quiet(&stored.id),
                stored: stored.clone(),
            });
    }
    let mut families: Vec<FamilyRows> = Vec::new();
    for moment in &MOMENTS {
        let Some(mut items) = by_kind.remove(moment.kind) else {
            continue;
        };
        items.sort_by(|a, b| by(sort, &a.uses, &b.uses));
        let mut levels: Vec<&str> = Vec::new();
        for item in &items {
            if !levels.contains(&item.level.as_str()) {
                levels.push(&item.level);
            }
        }
        let row = MomentRow {
            kind: moment.kind.to_owned(),
            words: moment.words.to_owned(),
            levels: levels.join(DOT),
            required: items.iter().any(|item| item.stored.hint.required),
            count: items.iter().map(|item| item.uses.count).sum(),
            quiet: quiet_count(items.iter().filter(|item| item.quiet.is_some()).count()),
            hints: items,
        };
        match families.last_mut() {
            Some(rows) if rows.family == moment.family => rows.moments.push(row),
            _ => families.push(FamilyRows {
                family: moment.family,
                name: moment.family.name().to_owned(),
                moments: vec![row],
            }),
        }
    }
    for rows in &mut families {
        rows.moments.sort_by(|a, b| {
            let newest =
                |row: &MomentRow| row.hints.iter().filter_map(|h| h.uses.last.clone()).max();
            match sort {
                Sort::Last => newest(b).cmp(&newest(a)),
                Sort::Most => b.count.cmp(&a.count).then(newest(b).cmp(&newest(a))),
            }
        });
    }
    families
}

/// Whether a lesson kept `at` is new: kept in the last [`NEW_DAYS`] and since someone last
/// said the new ones look right. Times are RFC 3339 UTC, compared to the second.
fn is_new(at: Option<&str>, facts: &Facts) -> bool {
    let second = |time: &str| time.get(..19).unwrap_or(time).to_owned();
    at.is_some_and(|at| {
        let at = second(at);
        at > second(facts.new_days_ago) && facts.seen.is_none_or(|seen| at > second(seen))
    })
}

fn areas(
    gotchas: &[gotchas::Listed],
    usage: &Usage,
    sort: Sort,
    filter: &str,
    new: &impl Fn(&gotchas::Listed) -> bool,
    quiet: &impl Fn(&str) -> Option<String>,
) -> Vec<Area> {
    let repositories: BTreeSet<&str> = gotchas.iter().map(|g| g.repository.as_str()).collect();
    let mut by_area: BTreeMap<String, Vec<Lesson>> = BTreeMap::new();
    for listed in gotchas {
        let place = area(&listed.gotcha.paths);
        let name = match (repositories.len() > 1, place.is_empty()) {
            (true, true) => listed.repository.clone(),
            (true, false) => format!("{}{DOT}{place}", listed.repository),
            (false, true) => WORDS.whole_repository.to_owned(),
            (false, false) => place,
        };
        let mut words: Vec<&str> = vec![
            &name,
            &listed.repository,
            &listed.gotcha.text,
            &listed.gotcha.who,
            &listed.short,
        ];
        words.extend(listed.gotcha.paths.iter().map(String::as_str));
        if !matches(filter, &words) {
            continue;
        }
        let used = listed
            .gotcha
            .id
            .as_ref()
            .and_then(|id| usage.gotchas.get(id));
        let key = listed.gotcha.key();
        by_area.entry(name).or_default().push(Lesson {
            new: new(listed).then(|| WORDS.new.to_owned()),
            quiet: quiet(&key),
            key,
            listed: listed.clone(),
            uses: Uses::of_gotcha(used, &listed.gotcha.text),
        });
    }
    let mut areas: Vec<Area> = by_area
        .into_iter()
        .map(|(area, mut lessons)| {
            lessons.sort_by(|a, b| {
                by(sort, &a.uses, &b.uses).then(b.listed.gotcha.at.cmp(&a.listed.gotcha.at))
            });
            let n = lessons.len();
            Area {
                area,
                lessons_words: counted(n, "lesson", "lessons"),
                count: lessons.iter().map(|l| l.uses.count).sum(),
                quiet: quiet_count(lessons.iter().filter(|l| l.quiet.is_some()).count()),
                more: (n > FOLDED).then(|| counted(n - FOLDED, "more lesson", "more lessons")),
                lessons,
            }
        })
        .collect();
    areas.sort_by(|a, b| {
        let newest = |area: &Area| {
            area.lessons
                .iter()
                .filter_map(|l| l.uses.last.clone())
                .max()
        };
        match sort {
            Sort::Last => newest(b).cmp(&newest(a)),
            Sort::Most => b.count.cmp(&a.count).then(newest(b).cmp(&newest(a))),
        }
    });
    areas
}

/// What `POST /playbook/suggestions/<id>` asks: to keep a suggested lesson or mute it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(rename = "PlaybookDecision")]
pub enum Decision {
    /// Keep it, as a person's [`suggestions::KEEP`] does.
    Keep,
    /// Mute it, as a person's [`suggestions::MUTE`] does.
    Mute,
}

/// Where a suggestion is kept or muted, `{id}` its id.
pub const SUGGESTION_PATH: &str = "/playbook/suggestions/{id}";

/// Where a gotcha is retired, `{id}` its message id.
pub const GOTCHA_PATH: &str = "/gotchas/{id}";

/// Where one of Zirc's own hints is turned on or off for the office, `{id}` its id: `PUT`
/// with `{"on": true}` or `false`.
pub const DEFAULT_PATH: &str = "/playbook/defaults/{id}";

/// Where a lesson is quieted for [`crate::hints::QUIET_DAYS`], `{id}` a hint's id or a gotcha's key
/// ([`gotchas::Gotcha::key`]): `PUT` quiets it, `DELETE` ends its quiet.
pub const QUIET_PATH: &str = "/playbook/quiet/{id}";

/// The TypeScript declarations of the page and its words.
///
/// # Panics
///
/// Never: the words serialize.
#[must_use]
pub fn typescript(config: &ts_rs::Config) -> Vec<String> {
    vec![
        Family::decl(config),
        Sort::decl(config),
        Words::decl(config),
        Tile::decl(config),
        NeedKind::decl(config),
        Suggested::decl(config),
        Need::decl(config),
        Uses::decl(config),
        HintItem::decl(config),
        MomentRow::decl(config),
        FamilyRows::decl(config),
        Lesson::decl(config),
        Area::decl(config),
        DefaultHint::decl(config),
        DefaultFamily::decl(config),
        Defaults::decl(config),
        Page::decl(config),
        Decision::decl(config),
        format!(
            "const PLAYBOOK_MOMENTS: readonly {{ kind: string, family: PlaybookFamily, words: string }}[] = {};",
            serde_json::to_string(
                &MOMENTS
                    .iter()
                    .map(|m| serde_json::json!({"kind": m.kind, "family": m.family, "words": m.words}))
                    .collect::<Vec<_>>()
            )
            .expect("the moments serialize")
        ),
        format!("const PLAYBOOK_PATH = {PATH:?};"),
        format!("const PLAYBOOK_FOLDED = {FOLDED};"),
        format!("const PLAYBOOK_PREVIEW_LINES = {PREVIEW_LINES};"),
        format!("const PLAYBOOK_SEEN_PATH = {SEEN_PATH:?};"),
        format!("const PLAYBOOK_SUGGESTION_PATH = {SUGGESTION_PATH:?};"),
        format!("const PLAYBOOK_GOTCHA_PATH = {GOTCHA_PATH:?};"),
        format!("const PLAYBOOK_DEFAULT_PATH = {DEFAULT_PATH:?};"),
        format!("const PLAYBOOK_QUIET_PATH = {QUIET_PATH:?};"),
        format!(
            "const PLAYBOOK_WORDS: PlaybookWords = {};",
            serde_json::to_string(&WORDS).expect("the words serialize")
        ),
    ]
}

#[cfg(test)]
mod tests;
