//! The repo tree (the user's choices, 1 Dec 2026: "visualise in real-time the planned and
//! executed changes to repos based on messages in e.g. #agents", "more of a tree so we can see
//! something like a commit graph"): the default branch as a trunk, newest at the top, and every
//! branch not landed yet forking from the commit it's built on, so how far behind it is and
//! what it's stacked on is drawn. A commit is its session's face, the words beside it say what
//! the change is, and the rest is on its card.
//!
//! Nothing is kept for it: it's read from what the rooms the person is in already hold. CI's
//! landings are the trunk and say what's being built ([`zirc_proto::ci`]), working sets say
//! each branch and what it's built on ([`crate::presence::Built`]), commits and pushes say what
//! a branch holds and what it's stacked on, and intents and `taking:` say what's only planned.
//! Every word, and where each row and line sits, is said here: an app draws it and decides
//! nothing. Several repositories heard in one room share the one tree for now.
//!
//! The trunk shows its newest commits and those a branch forks from, the rest folded, so the
//! page is of what's in flight and a branch's line is short. A branch built on a commit older
//! than any heard to land has nothing to fork from: it's listed under the tree, apart.

use std::collections::{BTreeSet, HashMap};

use chrono::{DateTime, Utc};
use serde::Serialize;
use ts_rs::TS;
use zirc_proto::{Event, card::State, ci};

use super::forge::{branch_link, commit_link};
use super::{Chat, EntryKind, Face, Line, agent_channel, ago_short, fold};

/// What the tree is called, atop its page and wherever a menu lists it: what a coworker's page
/// heads its own branches by, the same thing for one desk ([`super::office::IN_FLIGHT`]).
pub const TITLE: &str = super::office::IN_FLIGHT;
/// What heads the branches built on a commit older than any the tree has heard land: listed
/// under the tree, where it has no commit to fork them from.
pub const FAR_BEHIND: &str = "Far behind";
/// With nothing landed and no branch heard, what the page says in the tree's place.
pub const NOTHING_HEARD: &str =
    "Nothing heard yet: branches show here as sessions change, commit and land.";
/// The trunk's last row while this app has heard no landing.
pub const NOTHING_LANDED: &str = "No landing heard yet";
/// The trunk's last row where it goes on before what this app has read.
pub const EARLIER: &str = "Earlier commits";
/// A session's task with nothing changed for it yet.
pub const PLANNED: &str = "planned";
/// A branch with changes and no commit of its own.
pub const UNCOMMITTED: &str = "uncommitted";
/// A branch CI is building.
pub const IN_CI: &str = "in CI";
/// A branch CI is building, a test of which has failed already.
pub const FAILING: &str = "failing in CI";
/// A branch whose last build failed, with nothing committed to it since.
pub const FAILED: &str = "failed";
/// A branch with commits of its own that its machine hasn't pushed.
pub const COMMITTED: &str = "committed";
/// A branch its machine pushed, which CI isn't building.
pub const PUSHED: &str = "pushed";
/// A commit a branch still holds that's on the trunk already.
pub const LANDED: &str = "landed";
/// What opens a session's conversation, on its card.
pub const CONVERSATION: &str = "Conversation";
/// What opens a branch's page at its forge.
pub const BRANCH: &str = "Branch";

/// How many characters of a change's subject its row says.
const WHAT_SHOWN: usize = 56;
/// The fewest of the trunk's newest commits shown, where it has that many.
const TRUNK_LEAST: usize = 3;
/// How far down the trunk a branch may fork and still sit above its head: one that forks
/// deeper sits just above the commit it forks from, the commits between folded.
const FRESH: usize = 8;
/// How many landings behind a branch is far behind, its line the warning's colour.
const FAR: usize = 30;
/// How far back the rooms are read for the trunk before the tree stops asking for more.
const SPAN_HOURS: i64 = 3;
/// How long a task taken on with nothing changed for it counts as planned: one nobody ended
/// with a `done:` or a `dropped:` isn't still to come a day later.
const PLANNED_HOURS: u64 = 3;

/// The repo tree ([`Chat::repo_tree`]), top to bottom.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RepoTree {
    /// Its title: [`TITLE`].
    pub title: String,
    /// Beside it, what's in it: `4 branches · 2 in CI · 1 planned`; `None` with none.
    pub line: Option<String>,
    /// What it says in the rows' place while there are none: [`NOTHING_HEARD`].
    pub empty: Option<String>,
    /// How many columns of branches it has, beside the trunk's.
    pub columns: u32,
    /// Its rows, each a commit, a branch or a fold of the trunk.
    pub rows: Vec<TreeRow>,
    /// The branches' lines, each from its top row down its column and into the trunk.
    pub lines: Vec<TreeLine>,
    /// What heads [`RepoTree::behind`], with how many: `Far behind · 2`; `None` with none.
    pub behind_heading: Option<String>,
    /// The branches built on a commit older than any the tree has heard land, under the
    /// tree: each a row with its card and no line, as there's no commit to fork it from.
    pub behind: Vec<TreeRow>,
    /// Whether the rooms' older history is worth reading for it ([`Chat::older`]): the trunk
    /// is short of what its branches fork from, and the rooms have more. Never while a page of
    /// it is on its way, so an app asks for one page at a time.
    pub more: bool,
}

/// How a row's node is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(rename_all = "lowercase")]
pub enum TreeMark {
    /// Its session's face.
    Face,
    /// A plain dot: a commit or a branch no session is known for.
    Dot,
    /// A small dot: a commit a branch still holds that has landed already.
    Copy,
    /// No node: a stretch of the trunk folded into one row.
    Fold,
}

/// A row of the tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct TreeRow {
    /// What names it among the rows, the same while it stands.
    pub key: String,
    /// The column its node is in: 0 is the trunk.
    pub column: u32,
    /// The column its words start after: its own, or the last a line passes this row in, so
    /// no words cross a line.
    pub indent: u32,
    /// How its node is drawn.
    pub mark: TreeMark,
    /// Its session's face, for [`TreeMark::Face`].
    pub face: Option<Face>,
    /// How far along it is, a word in a chip before its words (the user's word, 2 Dec 2026: "I
    /// struggle to tell the status of each commit, if in CI, if pushed, or e.g. uncommitted
    /// local work"). `None` for a commit of the trunk, which landed, and for a fold.
    pub status: Option<TreeStatus>,
    /// Whether its node's outline is dashed: nothing of it is committed yet.
    pub dashed: bool,
    /// What the change is, in a few words: `Every wake is a card`. Empty where the status and
    /// the state say it all.
    pub what: String,
    /// What's known beside that, muted after its words: `12 files · 2 behind`, `build 12567`,
    /// `5m`.
    pub state: String,
    /// Whether it's the trunk's head, its words drawn stronger.
    pub head: bool,
    /// The row in words, for a screen reader.
    pub label: String,
    /// Which of [`RepoTree::lines`] is its branch's, drawn stronger while the row is picked.
    pub line: Option<u32>,
    /// What's shown beside it while it's picked. `None` for a fold.
    pub card: Option<TreeCard>,
}

/// A branch's line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct TreeLine {
    /// The column it runs down.
    pub column: u32,
    /// The row of its topmost node, counting [`RepoTree::rows`] from 0.
    pub from: u32,
    /// The trunk's row it joins.
    pub to: u32,
    /// Whether it's dashed: nothing on it is committed yet.
    pub dashed: bool,
    /// Its colour, by zirc-theme's name: `warning` for a branch far behind. `None` for the
    /// lines' own.
    pub tone: Option<String>,
}

/// What a picked row shows beside it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct TreeCard {
    /// The change, whole: its commit's subject, or the task.
    pub title: String,
    /// Under it, muted: whose it is and its branch, `dry-review · dry-wake-cards`.
    pub sub: String,
    /// Each thing known of it, a label and what it says.
    pub facts: Vec<TreeFact>,
    /// Where it leads.
    pub links: Vec<TreeLink>,
}

/// One thing a card says: `Built on` · `abd21529e5b2, 5 behind`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct TreeFact {
    /// What it's about.
    pub label: String,
    /// What it says.
    pub value: String,
}

/// A link on a card: to a page, or to a conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct TreeLink {
    /// What it says: `Build 12567`, [`CONVERSATION`].
    pub label: String,
    /// The page it opens: a build's, a commit's, a branch's.
    pub href: Option<String>,
    /// The conversation it opens ([`Chat::open`]), where it's no page.
    pub opens: Option<String>,
}

/// How far along a row's work is, as its chip says it: `planned` and `uncommitted` and
/// `committed` while it's on one machine alone, hollow; `pushed`, `in CI`, `failing in CI`,
/// `failed` and `landed` once others can see it, filled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct TreeStatus {
    /// The word: [`PLANNED`], [`UNCOMMITTED`], [`COMMITTED`], [`PUSHED`], [`IN_CI`],
    /// [`FAILING`], [`FAILED`], [`LANDED`].
    pub words: String,
    /// Its colour, by zirc-theme's name: `faint` planned, `muted` uncommitted, `text`
    /// committed or pushed, `signal` in CI, `error` failing or failed, `ok` landed.
    pub tone: String,
    /// Whether its chip is filled: the work has left its machine. Hollow while it's local.
    pub filled: bool,
}

/// A landing CI said passed: a commit of the trunk.
struct Landed {
    commit: String,
    subject: String,
    machine: Option<String>,
    session: Option<String>,
    branch: Option<String>,
    build: Option<String>,
    url: Option<String>,
    repo: Option<String>,
    at: DateTime<Utc>,
}

/// A build as CI last said it stands.
struct Build {
    number: String,
    branch: Option<String>,
    url: Option<String>,
    state: Option<State>,
    under_way: bool,
    failed: Vec<String>,
    cause: Option<String>,
    tried: bool,
    at: DateTime<Utc>,
}

/// What a machine's commits and pushes said of one of its branches.
#[derive(Default)]
struct Said {
    /// The subjects of its commits, oldest first, each once.
    subjects: Vec<String>,
    head: Option<String>,
    pushed: bool,
    /// The branch it's stacked on, as its last push said.
    on: Option<String>,
    repo: Option<String>,
    last: Option<DateTime<Utc>>,
}

impl Said {
    /// Takes in a commit or a push of the branch, said at `at`.
    fn note(&mut self, subjects: &[String], head: &str, repo: Option<&String>, at: DateTime<Utc>) {
        for subject in subjects {
            if !self.subjects.contains(subject) {
                self.subjects.push(subject.clone());
            }
        }
        self.head = Some(head.to_owned());
        if let Some(repo) = repo {
            self.repo = Some(repo.clone());
        }
        self.last = self.last.max(Some(at));
    }
}

/// What the rooms' lines say: the trunk, newest first, each branch's latest build, and what
/// each machine said of each branch.
struct Heard {
    trunk: Vec<Landed>,
    builds: HashMap<String, Build>,
    said: HashMap<(String, String), Said>,
}

/// A branch a machine is changing, as its working sets say.
struct Branch {
    nick: String,
    session: Option<String>,
    name: String,
    base: Option<String>,
    changed: usize,
    uncommitted: usize,
}

/// A group's line as it's placed, before the trunk's rows are all known.
struct Placed {
    column: u32,
    /// The row of its topmost node.
    from: usize,
    /// The trunk's commit it forks from, counting from its head.
    fork: Option<usize>,
    dashed: bool,
    tone: Option<String>,
}

/// A branch and what's stacked on it, or one planned task: the rows of one column.
struct Group {
    /// The trunk's commit it forks from, counting from its head: `None` for before what's
    /// heard.
    fork: Option<usize>,
    /// What orders it among those that fork from the same commit.
    order: (u8, String),
    rows: Vec<TreeRow>,
    dashed: bool,
    tone: Option<String>,
    /// Whether it's built on a commit older than any heard to land: listed apart, under the
    /// tree ([`RepoTree::behind`]).
    apart: bool,
}

/// `text` as a row says it: its first line, clipped.
fn shown(text: &str) -> String {
    zirc_proto::clip_line(text, WHAT_SHOWN)
}

/// The first seven digits of a commit's id, as people say one.
fn short(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}

/// `count` as a column or a row's number.
fn number(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// Whether the commit CI landed as `landed`, its subject clipped as CI says it, is the commit
/// a branch says as `subject`.
fn same_subject(landed: &str, subject: &str) -> bool {
    let said = landed.trim_end_matches(['…', ' ']);
    !said.is_empty() && subject.starts_with(said)
}

/// `n` of the trunk's commits folded into a row: `1 more commit`, `275 more commits`.
fn more_commits(n: usize) -> String {
    match n {
        1 => "1 more commit".to_owned(),
        n => format!("{n} more commits"),
    }
}

/// `n` things of a kind, for the tree's line: `1 branch`, `4 branches`.
fn counted(n: usize, one: &str, many: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

/// When something landed, in a card's words: `just now`, `12m ago`.
fn landed_ago(at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    match ago_short(at, now).as_str() {
        "now" => "just now".to_owned(),
        span => format!("{span} ago"),
    }
}

fn fact(label: &str, value: impl Into<String>) -> TreeFact {
    TreeFact {
        label: label.to_owned(),
        value: value.into(),
    }
}

fn page(label: String, href: String) -> TreeLink {
    TreeLink {
        label,
        href: Some(href),
        opens: None,
    }
}

/// The row a stretch of the trunk folds into, saying `words`.
fn fold_row(key: String, words: String) -> TreeRow {
    TreeRow {
        key,
        column: 0,
        indent: 0,
        mark: TreeMark::Fold,
        face: None,
        status: None,
        dashed: false,
        what: String::new(),
        label: words.clone(),
        state: words,
        head: false,
        line: None,
        card: None,
    }
}

/// A status: its word, its colour and whether its chip is filled.
fn status(words: &str, tone: &str, filled: bool) -> TreeStatus {
    TreeStatus {
        words: words.to_owned(),
        tone: tone.to_owned(),
        filled,
    }
}

impl Heard {
    /// The trunk's commit that the commit a branch says as `subject` landed as, if it has.
    fn landed_as(&self, subject: &str) -> Option<&Landed> {
        self.trunk
            .iter()
            .find(|landed| same_subject(&landed.subject, subject))
    }
}

/// Takes in what CI said of a landing at `at`: a commit of the trunk once it passed, and how
/// its build stands now.
fn heard_landing(
    data: &ci::Data,
    at: DateTime<Utc>,
    trunk: &mut Vec<Landed>,
    builds: &mut HashMap<String, Build>,
) {
    let Some(number) = data.build.clone() else {
        return;
    };
    let state = data.state();
    if state == Some(State::Passed)
        && !data.tried
        && let Some(commit) = data.commit.clone()
        && !trunk.iter().any(|landed| landed.commit == commit)
    {
        trunk.push(Landed {
            commit,
            subject: data.subject.clone().unwrap_or_default(),
            machine: data.machine.clone(),
            session: data.session.clone(),
            branch: data.branch.clone(),
            build: Some(number.clone()),
            url: data.url.clone(),
            repo: data.repo.clone(),
            at,
        });
    }
    if builds.get(&number).is_none_or(|known| known.at <= at) {
        builds.insert(
            number.clone(),
            Build {
                number,
                branch: data.branch.clone(),
                url: data.url.clone(),
                state,
                under_way: data.under_way(),
                failed: data.failed.iter().map(|f| f.target.clone()).collect(),
                cause: data.cause.clone(),
                tried: data.tried,
                at,
            },
        );
    }
}

/// Each branch's latest build, of `builds` by their numbers.
fn latest_builds(builds: HashMap<String, Build>) -> HashMap<String, Build> {
    let mut latest: HashMap<String, Build> = HashMap::new();
    for build in builds.into_values() {
        let Some(branch) = build.branch.clone() else {
            continue;
        };
        if latest.get(&branch).is_none_or(|known| known.at <= build.at) {
            latest.insert(branch, build);
        }
    }
    latest
}

/// How a branch stands, worked out once for its row and its card.
struct Stands<'a> {
    said: Option<&'a Said>,
    /// Its commits' subjects that haven't landed, oldest first.
    own: Vec<&'a String>,
    /// Whether any of it is committed.
    committed: bool,
    /// The build to say of it: one under way, or one that failed since its last commit.
    build: Option<&'a Build>,
    /// Whether a test of its build under way has failed already.
    failing: bool,
    /// Where its stack forks from the trunk, counting from its head.
    fork: Option<usize>,
    /// How far behind the trunk's head that is, in words: `None` at the head, or with
    /// nothing to go by.
    behind: Option<String>,
    /// Whether that's far behind ([`FAR`]).
    far: bool,
}

impl<'a> Stands<'a> {
    fn of(branch: &Branch, heard: &'a Heard, fork: Option<usize>) -> Self {
        let said = heard.said.get(&(fold(&branch.nick), branch.name.clone()));
        let own: Vec<&String> = said
            .map_or(&[][..], |s| s.subjects.as_slice())
            .iter()
            .filter(|subject| heard.landed_as(subject).is_none())
            .collect();
        let last = said.and_then(|s| s.last);
        // A build that failed is said until the branch is committed to again.
        let build = heard.builds.get(&branch.name).filter(|build| {
            build.under_way
                || (build.state == Some(State::Failed) && last.is_none_or(|last| last <= build.at))
        });
        let based = branch.base.is_some();
        Self {
            committed: !own.is_empty() || branch.changed > branch.uncommitted,
            failing: build.is_some_and(|build| build.under_way && !build.failed.is_empty()),
            behind: match fork {
                Some(0) => None,
                Some(n) => Some(format!("{n} behind")),
                None if based && !heard.trunk.is_empty() => {
                    Some(format!("over {} behind", heard.trunk.len()))
                }
                None => None,
            },
            far: match fork {
                Some(behind) => behind >= FAR,
                None => based && heard.trunk.len() >= FAR,
            },
            said,
            own,
            build,
            fork,
        }
    }

    /// Whether its machine pushed it.
    fn pushed(&self) -> bool {
        self.said.is_some_and(|said| said.pushed)
    }

    /// Its row's status, and what's known beside it: its build while CI has one, else how
    /// many files it changes, then what of them is uncommitted on a branch with commits, and
    /// how far behind it is. `build 12567 · 2 behind`, `12 files · 3 uncommitted · 2 behind`.
    fn state(&self, branch: &Branch) -> (TreeStatus, String) {
        let chip = match self.build {
            Some(_) if self.failing => status(FAILING, "error", true),
            Some(build) if build.under_way => status(IN_CI, "signal", true),
            Some(_) => status(FAILED, "error", true),
            None if !self.committed => status(UNCOMMITTED, "muted", false),
            None if self.pushed() => status(PUSHED, "text", true),
            None => status(COMMITTED, "text", false),
        };
        let lead = match self.build {
            Some(build) => format!("build {}", build.number),
            None => super::describe::files(branch.changed),
        };
        let loose = (self.committed && self.build.is_none() && branch.uncommitted > 0)
            .then(|| format!("{} uncommitted", branch.uncommitted));
        let state = [Some(lead), loose, self.behind.clone()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
        (chip, state)
    }

    /// What its card says of it: `on` the branch it's stacked on, `carries` those on it.
    fn facts(&self, branch: &Branch, on: Option<&str>, carries: &[&str]) -> Vec<TreeFact> {
        let mut facts = vec![fact(
            "State",
            match self.build {
                Some(build) if build.under_way && build.tried => {
                    format!("A try in CI, build {}", build.number)
                }
                Some(build) if build.under_way => format!("In CI, build {}", build.number),
                Some(build) => match build.cause.as_deref() {
                    Some(cause) => format!("Build {} failed: {cause}", build.number),
                    None => format!("Build {} failed", build.number),
                },
                None if !self.committed => "Nothing committed yet".to_owned(),
                None if self.pushed() => "Pushed, not in CI".to_owned(),
                None => "Committed, not pushed".to_owned(),
            },
        )];
        if let Some(build) = self.build.filter(|build| !build.failed.is_empty()) {
            facts.push(fact(
                "CI says",
                format!("{} failed", build.failed.join(", ")),
            ));
        }
        if let Some(base) = &branch.base {
            let stands = match (self.fork, &self.behind) {
                (Some(0), _) => "up to date".to_owned(),
                (_, Some(behind)) => behind.clone(),
                _ => "before what's heard".to_owned(),
            };
            facts.push(fact("Built on", format!("{}, {stands}", short(base))));
        }
        facts.push(fact(
            "Changes",
            match branch.uncommitted {
                0 => super::describe::files(branch.changed),
                n => format!(
                    "{}, {n} uncommitted",
                    super::describe::files(branch.changed)
                ),
            },
        ));
        if let Some(on) = on {
            facts.push(fact("Stacked on", on));
        }
        if !carries.is_empty() {
            facts.push(fact("Carries", carries.join(", ")));
        }
        facts
    }

    /// Where its card leads: its build, its branch and head at the forge once it's pushed,
    /// and the `conversation` with its session.
    fn links(&self, branch: &Branch, conversation: Option<&str>) -> Vec<TreeLink> {
        let mut links = Vec::new();
        if let Some(build) = self.build
            && let Some(url) = &build.url
        {
            links.push(page(format!("Build {}", build.number), url.clone()));
        }
        let repo = self.said.and_then(|said| said.repo.as_deref());
        if let Some(repo) = repo.filter(|_| self.pushed()) {
            links.push(page(BRANCH.to_owned(), branch_link(repo, &branch.name)));
            if let Some(head) = self.said.and_then(|said| said.head.as_deref()) {
                links.push(page(
                    format!("Commit {}", short(head)),
                    commit_link(repo, head),
                ));
            }
        }
        if let Some(conversation) = conversation {
            links.push(TreeLink {
                label: CONVERSATION.to_owned(),
                href: None,
                opens: Some(conversation.to_owned()),
            });
        }
        links
    }

    /// A row for each commit the branch still holds that has landed, under its own, keyed
    /// under `key`.
    fn copies(
        &self,
        key: &str,
        branch: &Branch,
        heard: &Heard,
        now: DateTime<Utc>,
    ) -> Vec<TreeRow> {
        let subjects = self.said.map_or(&[][..], |said| said.subjects.as_slice());
        subjects
            .iter()
            .filter_map(|subject| Some((subject, heard.landed_as(subject)?)))
            .map(|(subject, landed)| {
                let state = format!("as {}", short(&landed.commit));
                let mut links = Vec::new();
                if let Some(repo) = &landed.repo {
                    links.push(page(
                        format!("Commit {}", short(&landed.commit)),
                        commit_link(repo, &landed.commit),
                    ));
                }
                if let (Some(build), Some(url)) = (&landed.build, &landed.url) {
                    links.push(page(format!("Build {build}"), url.clone()));
                }
                TreeRow {
                    key: format!("{key}/{}", short(&landed.commit)),
                    column: 0,
                    indent: 0,
                    mark: TreeMark::Copy,
                    face: None,
                    status: Some(status(LANDED, "ok", true)),
                    dashed: false,
                    what: String::new(),
                    label: format!("{LANDED} {state}"),
                    state,
                    head: false,
                    line: None,
                    card: Some(TreeCard {
                        title: subject.clone(),
                        sub: format!("a copy on {} of a commit that landed", branch.name),
                        facts: vec![
                            fact("Landed", landed_ago(landed.at, now)),
                            fact("Means", "a rebase drops it from the branch"),
                        ],
                        links,
                    }),
                }
            })
            .collect()
    }
}

impl Chat {
    /// The repo tree, as the rooms the person is in say it now: see [`RepoTree`].
    #[must_use]
    pub fn repo_tree(&self) -> RepoTree {
        let now = (self.clock)();
        let heard = self.tree_heard();
        let mut groups = self.tree_branches(&heard, now);
        groups.extend(self.tree_planned(&heard, now));
        groups.sort_by(|a, b| {
            let depth = |group: &Group| group.fork.unwrap_or(usize::MAX);
            (depth(a), &a.order).cmp(&(depth(b), &b.order))
        });
        let branches = groups.iter().filter(|group| group.order.0 == 1).count();
        let planned = groups.len() - branches;
        let building = groups
            .iter()
            .flat_map(|group| &group.rows)
            .filter(|row| {
                row.status
                    .as_ref()
                    .is_some_and(|status| status.words == IN_CI || status.words == FAILING)
            })
            .count();
        let line: Vec<String> = [
            (branches > 0).then(|| counted(branches, "branch", "branches")),
            (building > 0).then(|| format!("{building} {IN_CI}")),
            (planned > 0).then(|| format!("{planned} {PLANNED}")),
        ]
        .into_iter()
        .flatten()
        .collect();
        let older = self.tree_rooms().any(|room| self.has_older(room));
        let coming = self.tree_rooms().any(|room| self.history_coming(room));
        let unplaced = groups.iter().any(|group| group.fork.is_none());
        // What's built on a commit older than any heard to land has nothing to fork from: its
        // rows are listed under the tree.
        let (apart, groups): (Vec<Group>, Vec<Group>) =
            groups.into_iter().partition(|group| group.apart);
        let behind: Vec<TreeRow> = apart.into_iter().flat_map(|group| group.rows).collect();
        let (rows, lines) = self.tree_laid_out(&heard.trunk, groups, older, now);
        let since = self
            .tree_entries()
            .map(|entry| entry.time)
            .min()
            .unwrap_or(now);
        RepoTree {
            title: TITLE.to_owned(),
            line: (!line.is_empty()).then(|| line.join(" · ")),
            empty: rows.is_empty().then(|| NOTHING_HEARD.to_owned()),
            columns: lines.iter().map(|line| line.column).max().unwrap_or(0),
            behind_heading: (!behind.is_empty())
                .then(|| format!("{FAR_BEHIND} · {}", behind.len())),
            behind,
            rows,
            lines,
            more: older
                && !coming
                && (unplaced || heard.trunk.len() < TRUNK_LEAST)
                && now - since < chrono::Duration::hours(SPAN_HOURS),
        }
    }

    /// The rooms the tree reads: those the person is in.
    fn tree_rooms(&self) -> impl Iterator<Item = &str> {
        self.conversations()
            .iter()
            .filter(|c| c.joined && c.name.starts_with('#'))
            .map(|c| c.name.as_str())
    }

    /// Asks for the page of history before what the rooms the tree reads hold
    /// ([`Chat::older`]), while the tree says it's worth reading ([`RepoTree::more`]): only of
    /// rooms a machine or CI has said something in. The lines to send.
    pub fn repo_tree_older(&mut self) -> Vec<Line> {
        if !self.repo_tree().more {
            return Vec::new();
        }
        let rooms: Vec<String> = self
            .conversations()
            .iter()
            .filter(|c| c.joined && c.name.starts_with('#'))
            .filter(|c| {
                c.entries
                    .iter()
                    .any(|entry| matches!(entry.kind, EntryKind::Zirc(_)))
            })
            .map(|c| c.name.clone())
            .collect();
        rooms.iter().filter_map(|room| self.older(room)).collect()
    }

    /// Every line those rooms hold.
    fn tree_entries(&self) -> impl Iterator<Item = &super::Entry> {
        self.conversations()
            .iter()
            .filter(|c| c.joined && c.name.starts_with('#'))
            .flat_map(|c| &c.entries)
    }

    /// What the rooms' lines say of the trunk, the builds and the branches. A landing is CI's
    /// word alone: only an integration's nick is believed
    /// ([`zirc_proto::names::is_integration_nick`]).
    fn tree_heard(&self) -> Heard {
        let mut trunk: Vec<Landed> = Vec::new();
        let mut builds: HashMap<String, Build> = HashMap::new();
        let mut said: HashMap<(String, String), Said> = HashMap::new();
        for entry in self.tree_entries() {
            let EntryKind::Zirc(message) = &entry.kind else {
                continue;
            };
            let from = fold(&entry.from);
            match &message.event {
                Event::Commit {
                    branch,
                    sha,
                    subject,
                    repo,
                    ..
                } => said.entry((from, branch.clone())).or_default().note(
                    std::slice::from_ref(subject),
                    sha,
                    repo.as_ref(),
                    entry.time,
                ),
                Event::Push {
                    branch,
                    head,
                    subjects,
                    repo,
                    on,
                    ..
                } => {
                    let known = said.entry((from, branch.clone())).or_default();
                    known.note(subjects, head, repo.as_ref(), entry.time);
                    known.pushed = true;
                    known.on.clone_from(on);
                }
                Event::Custom { kind, data, .. }
                    if kind == ci::LANDING_KIND
                        && zirc_proto::names::is_integration_nick(&from) =>
                {
                    heard_landing(&ci::Data::of(data), entry.time, &mut trunk, &mut builds);
                }
                _ => {}
            }
        }
        // Newest first: of two said in the same instant, the one heard later.
        trunk.reverse();
        trunk.sort_by_key(|landed| std::cmp::Reverse(landed.at));
        Heard {
            trunk,
            builds: latest_builds(builds),
            said,
        }
    }

    /// Who the session `session` on the machine `nick` is on a card, its face, and the
    /// conversation with it: its coworker's while it sits at a desk.
    fn tree_session(&self, nick: &str, session: &str) -> (String, Face, String) {
        let face = self.session_face(nick, session);
        match self.desk_of(nick, session) {
            Some(desk) => (self.coworker_name(&desk), face, desk),
            None => (
                self.agent_title(nick, session),
                face,
                agent_channel(nick, session),
            ),
        }
    }

    /// The branches the machines are changing, as their working sets say: each worktree's
    /// with what it's built on, and those of machines that don't say that.
    fn tree_changing(&self) -> Vec<Branch> {
        let rooms: Vec<&str> = self.tree_rooms().collect();
        let mut branches: Vec<Branch> = Vec::new();
        for built in rooms.iter().flat_map(|room| self.presence.built(room)) {
            let Some(name) = built.branch else {
                continue;
            };
            let known = branches
                .iter()
                .any(|b| b.nick == built.nick && b.name == name);
            if built.changed.is_empty() || known {
                continue;
            }
            branches.push(Branch {
                nick: built.nick,
                session: built.session,
                name,
                base: Some(built.base),
                changed: built.changed.len(),
                uncommitted: 0,
            });
        }
        for member in rooms.iter().flat_map(|room| self.presence.members(room)) {
            let Some(name) = member.branch else {
                continue;
            };
            let files = member.paths.len();
            match branches
                .iter_mut()
                .find(|b| b.nick == member.nick && b.name == name)
            {
                Some(known) => known.uncommitted = known.uncommitted.max(files),
                None => branches.push(Branch {
                    nick: member.nick,
                    session: member.session,
                    name,
                    base: None,
                    changed: files,
                    uncommitted: files,
                }),
            }
        }
        branches
    }

    /// The branches the machines are changing, each with what's stacked on it as one group,
    /// its rows from the top of the stack down. A branch that landed since its last commit
    /// is no longer one.
    fn tree_branches(&self, heard: &Heard, now: DateTime<Utc>) -> Vec<Group> {
        let mut branches = self.tree_changing();
        let said = |branch: &Branch| heard.said.get(&(fold(&branch.nick), branch.name.clone()));
        // Landed since its last commit: CI said its build passed, or every commit it holds is
        // on the trunk, and nothing of it is uncommitted.
        branches.retain(|branch| {
            let said = said(branch);
            let landed = heard.builds.get(&branch.name).is_some_and(|build| {
                build.state == Some(State::Passed)
                    && !build.tried
                    && said
                        .and_then(|s| s.last)
                        .is_none_or(|last| last <= build.at)
            });
            let all_copies = said.is_some_and(|s| {
                !s.subjects.is_empty()
                    && s.subjects
                        .iter()
                        .all(|subject| heard.landed_as(subject).is_some())
            });
            branch.uncommitted > 0 || !(landed || all_copies)
        });
        // What each is stacked on, among the same machine's branches.
        let parent: Vec<Option<usize>> = branches
            .iter()
            .enumerate()
            .map(|(i, branch)| {
                let on = said(branch)?.on.as_deref()?;
                branches
                    .iter()
                    .position(|b| b.nick == branch.nick && b.name == on)
                    .filter(|&p| p != i)
            })
            .collect();
        let mut groups = Vec::new();
        for (root, _) in parent.iter().enumerate().filter(|(_, p)| p.is_none()) {
            // The stack from its top down: what's stacked on a branch comes before it.
            let mut stack = Vec::new();
            let mut seen = BTreeSet::new();
            Self::tree_stack(root, &parent, &mut seen, &mut stack);
            let fork = branches[root].base.as_deref().and_then(|base| {
                heard
                    .trunk
                    .iter()
                    .position(|landed| landed.commit.starts_with(base))
            });
            let mut rows = Vec::new();
            // Whether any of the stack is far behind the trunk's head: its line says so.
            let mut far = false;
            for &i in &stack {
                let on = parent[i].map(|p| branches[p].name.as_str());
                let carries: Vec<&str> = parent
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| **p == Some(i))
                    .map(|(child, _)| branches[child].name.as_str())
                    .collect();
                let (branch, behind) =
                    self.tree_branch_rows(&branches[i], heard, fork, on, &carries, now);
                rows.extend(branch);
                far |= behind;
            }
            groups.push(Group {
                fork,
                order: (
                    1,
                    format!("{}/{}", fold(&branches[root].nick), branches[root].name),
                ),
                dashed: rows.iter().all(|row| row.dashed),
                tone: far.then(|| "warning".to_owned()),
                apart: fork.is_none() && branches[root].base.is_some() && !heard.trunk.is_empty(),
                rows,
            });
        }
        groups
    }

    /// `branch` and every branch stacked on it, into `out` from the top of the stack down.
    fn tree_stack(
        branch: usize,
        parent: &[Option<usize>],
        seen: &mut BTreeSet<usize>,
        out: &mut Vec<usize>,
    ) {
        if !seen.insert(branch) {
            return;
        }
        for (child, _) in parent
            .iter()
            .enumerate()
            .filter(|(_, p)| **p == Some(branch))
        {
            Self::tree_stack(child, parent, seen, out);
        }
        out.push(branch);
    }

    /// A branch's row, then a row for each commit it still holds that has landed, and whether
    /// it's far behind the trunk's head. `fork` is
    /// where its stack forks from the trunk, `on` the branch it's stacked on and `carries`
    /// those stacked on it.
    fn tree_branch_rows(
        &self,
        branch: &Branch,
        heard: &Heard,
        fork: Option<usize>,
        on: Option<&str>,
        carries: &[&str],
        now: DateTime<Utc>,
    ) -> (Vec<TreeRow>, bool) {
        let key = format!("{}/{}", fold(&branch.nick), branch.name);
        let stands = Stands::of(branch, heard, fork);
        let session = branch.session.as_deref();
        let who = session.map(|session| self.tree_session(&branch.nick, session));
        let doing = session.and_then(|session| self.doing_words(&branch.nick, session, now));
        let title = stands
            .own
            .last()
            .map(|subject| (*subject).clone())
            .or(doing)
            .unwrap_or_else(|| branch.name.clone());
        let (chip, state) = stands.state(branch);
        let what = shown(&title);
        let sub: Vec<&str> = who
            .iter()
            .map(|(name, _, _)| name.as_str())
            .chain([branch.name.as_str()])
            .collect();
        let conversation = who
            .as_ref()
            .map(|(_, _, conversation)| conversation.as_str());
        let mut rows = vec![TreeRow {
            key: key.clone(),
            column: 0,
            indent: 0,
            mark: if who.is_some() {
                TreeMark::Face
            } else {
                TreeMark::Dot
            },
            face: who.as_ref().map(|(_, face, _)| face.clone()),
            label: format!("{what}, {}, {state}", chip.words),
            status: Some(chip),
            dashed: !stands.committed,
            what,
            state,
            head: false,
            line: None,
            card: Some(TreeCard {
                sub: sub.join(" · "),
                facts: stands.facts(branch, on, carries),
                links: stands.links(branch, conversation),
                title,
            }),
        }];
        rows.extend(stands.copies(&key, branch, heard, now));
        (rows, stands.far)
    }

    /// What sessions said they're taking on or about to change, with no branch changed for
    /// it yet: each a group of one row, forking from the trunk's head. Only what's still to
    /// come: a task its session has landed something since isn't (a `taking:` stays until a
    /// `done:`, which not every landing brings), and zircd's own word of what a session is
    /// changing ([`zirc_proto::auto_intent`]) is of a branch, which its working set draws.
    fn tree_planned(&self, heard: &Heard, now: DateTime<Utc>) -> Vec<Group> {
        let rooms: Vec<&str> = self.tree_rooms().collect();
        let secs = u64::try_from(now.timestamp()).unwrap_or_default();
        let changing: Vec<(String, String)> = rooms
            .iter()
            .flat_map(|room| self.presence.built(room))
            .filter(|built| !built.changed.is_empty())
            .filter_map(|built| Some((fold(&built.nick), built.session?)))
            .chain(
                rooms
                    .iter()
                    .flat_map(|room| self.presence.members(room))
                    .filter_map(|member| Some((fold(&member.nick), member.session?))),
            )
            .collect();
        let landed_since = |nick: &str, session: &str, since: u64| {
            heard.trunk.iter().any(|landed| {
                landed.session.as_deref() == Some(session)
                    && landed
                        .machine
                        .as_deref()
                        .is_some_and(|machine| machine.eq_ignore_ascii_case(nick))
                    && u64::try_from(landed.at.timestamp()).unwrap_or_default() >= since
            })
        };
        let claims = rooms
            .iter()
            .flat_map(|room| self.presence.claims(room))
            .filter(|claim| secs.saturating_sub(claim.since) < PLANNED_HOURS * 3600)
            .filter(|claim| !landed_since(&claim.nick, &claim.session, claim.since))
            .map(|claim| (claim.nick, claim.session, claim.task));
        let by_zircd = zirc_proto::BY_ZIRCD.trim_start();
        let intents = rooms
            .iter()
            .flat_map(|room| self.presence.intents(room, secs))
            .filter(|intent| !intent.summary.trim_end().ends_with(by_zircd))
            .map(|intent| {
                let task = zirc_proto::short_intent(&intent.summary).unwrap_or(intent.summary);
                (intent.nick, intent.session, task)
            });
        let mut planned: Vec<(String, String, String)> = Vec::new();
        for (nick, session, task) in claims.chain(intents) {
            let theirs = (fold(&nick), session.clone());
            let known = planned
                .iter()
                .any(|(n, s, _)| (fold(n), s.clone()) == theirs);
            if !known && !changing.contains(&theirs) && session != zirc_proto::NO_SESSION {
                planned.push((nick, session, task));
            }
        }
        planned
            .into_iter()
            .map(|(nick, session, task)| {
                let (name, face, conversation) = self.tree_session(&nick, &session);
                let what = shown(&task);
                let key = format!("{}/{session}", fold(&nick));
                Group {
                    fork: (!heard.trunk.is_empty()).then_some(0),
                    order: (0, key.clone()),
                    dashed: true,
                    tone: None,
                    apart: false,
                    rows: vec![TreeRow {
                        key,
                        column: 0,
                        indent: 0,
                        mark: TreeMark::Face,
                        face: Some(face),
                        status: Some(status(PLANNED, "faint", false)),
                        dashed: true,
                        label: format!("{what}, {PLANNED}"),
                        what,
                        state: String::new(),
                        head: false,
                        line: None,
                        card: Some(TreeCard {
                            title: task,
                            sub: format!("{name} · no branch yet"),
                            facts: vec![fact("State", "Planned, nothing changed yet")],
                            links: vec![TreeLink {
                                label: CONVERSATION.to_owned(),
                                href: None,
                                opens: Some(conversation),
                            }],
                        }),
                    }],
                }
            })
            .collect()
    }

    /// A commit of the trunk as its row, `index` from its head.
    fn tree_trunk_row(&self, landed: &Landed, index: usize, now: DateTime<Utc>) -> TreeRow {
        let who = landed
            .machine
            .as_deref()
            .zip(landed.session.as_deref())
            .map(|(machine, session)| self.tree_session(machine, session));
        let what = shown(&landed.subject);
        let state = ago_short(landed.at, now);
        let mut sub = vec![short(&landed.commit).to_owned()];
        sub.extend(who.iter().map(|(name, _, _)| name.clone()));
        sub.extend(landed.branch.clone());
        let mut links = Vec::new();
        if let Some(repo) = &landed.repo {
            links.push(page(
                format!("Commit {}", short(&landed.commit)),
                commit_link(repo, &landed.commit),
            ));
        }
        if let (Some(build), Some(url)) = (&landed.build, &landed.url) {
            links.push(page(format!("Build {build}"), url.clone()));
        }
        if let Some((_, _, conversation)) = &who {
            links.push(TreeLink {
                label: CONVERSATION.to_owned(),
                href: None,
                opens: Some(conversation.clone()),
            });
        }
        let ago = landed_ago(landed.at, now);
        TreeRow {
            key: landed.commit.clone(),
            column: 0,
            indent: 0,
            mark: if who.is_some() {
                TreeMark::Face
            } else {
                TreeMark::Dot
            },
            face: who.as_ref().map(|(_, face, _)| face.clone()),
            status: None,
            dashed: false,
            label: format!("{what}, landed {ago}"),
            what,
            state,
            head: index == 0,
            line: None,
            card: Some(TreeCard {
                title: landed.subject.clone(),
                sub: sub.join(" · "),
                facts: vec![fact(
                    "Landed",
                    match &landed.build {
                        Some(build) => format!("{ago}, build {build}"),
                        None => ago,
                    },
                )],
                links,
            }),
        }
    }

    /// The rows and the branches' lines, laid out: the groups that fork near the trunk's head
    /// above it, a column each, the one forking from the newest commit innermost, so nothing
    /// is ever drawn right of a node on its own row; then the trunk, its newest commits and
    /// those something forks from, folded between; a group that forks deeper just above the
    /// commit it forks from, and one whose machine doesn't say what it's built on above the
    /// trunk's last row. `older` says the rooms have history before what's read.
    fn tree_laid_out(
        &self,
        trunk: &[Landed],
        groups: Vec<Group>,
        older: bool,
        now: DateTime<Utc>,
    ) -> (Vec<TreeRow>, Vec<TreeLine>) {
        if trunk.is_empty() && groups.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let mut rows: Vec<TreeRow> = Vec::new();
        let mut placed: Vec<Placed> = Vec::new();
        let mut place = |rows: &mut Vec<TreeRow>, group: Group, column: usize| {
            let line = number(placed.len());
            placed.push(Placed {
                column: number(column),
                from: rows.len(),
                fork: group.fork,
                dashed: group.dashed,
                tone: group.tone,
            });
            rows.extend(group.rows.into_iter().map(|row| TreeRow {
                column: number(column),
                line: Some(line),
                ..row
            }));
        };
        let near = |group: &Group| group.fork.is_some_and(|fork| fork <= FRESH);
        let (fresh, deep): (Vec<Group>, Vec<Group>) = groups.into_iter().partition(near);
        // The trunk's commits shown: its newest few, and every commit a group forks from. The
        // rest fold between them, so a branch's line passes a row or two on its way down, not
        // every landing since it forked.
        let mut shown: BTreeSet<usize> = BTreeSet::new();
        if !trunk.is_empty() {
            shown.extend(0..TRUNK_LEAST.min(trunk.len()));
            shown.extend(fresh.iter().chain(&deep).filter_map(|group| group.fork));
        }
        for (i, group) in fresh.into_iter().enumerate() {
            place(&mut rows, group, i + 1);
        }
        let mut deep = deep;
        let mut trunk_row: HashMap<usize, usize> = HashMap::new();
        let mut next = 0;
        for &index in &shown {
            if index > next {
                rows.push(fold_row(format!("fold-{next}"), more_commits(index - next)));
            }
            let (here, rest): (Vec<Group>, Vec<Group>) = deep
                .into_iter()
                .partition(|group| group.fork == Some(index));
            deep = rest;
            for (i, group) in here.into_iter().enumerate() {
                place(&mut rows, group, i + 1);
            }
            trunk_row.insert(index, rows.len());
            rows.push(self.tree_trunk_row(&trunk[index], index, now));
            next = index + 1;
        }
        if trunk.len() > next {
            rows.push(fold_row(
                format!("fold-{next}"),
                more_commits(trunk.len() - next),
            ));
        }
        // What forks before what's heard, above the trunk's last row, which says it goes on.
        let last = !deep.is_empty() || older || trunk.is_empty();
        for (i, group) in deep.into_iter().enumerate() {
            place(&mut rows, group, i + 1);
        }
        if last {
            let words = if trunk.is_empty() {
                NOTHING_LANDED
            } else {
                EARLIER
            };
            rows.push(fold_row("earlier".to_owned(), words.to_owned()));
        }
        let end = rows.len().saturating_sub(1);
        let lines: Vec<TreeLine> = placed
            .into_iter()
            .map(|line| TreeLine {
                column: line.column,
                from: number(line.from),
                to: number(
                    line.fork
                        .and_then(|fork| trunk_row.get(&fork).copied())
                        .unwrap_or(end),
                ),
                dashed: line.dashed,
                tone: line.tone,
            })
            .collect();
        for (index, row) in rows.iter_mut().enumerate() {
            let index = number(index);
            row.indent = lines
                .iter()
                .filter(|line| line.from <= index && index <= line.to)
                .map(|line| line.column)
                .max()
                .unwrap_or(0)
                .max(row.column);
        }
        (rows, lines)
    }
}
