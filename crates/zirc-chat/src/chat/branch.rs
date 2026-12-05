//! The branch card, as every app draws it (the user's choices, 2 Dec 2026: "one card per
//! branch that updates", and CI's landing card merged into it): a branch's commits, its push
//! and its landing are one card in the room they're said in, replaced in place by each
//! update and moved down to where the update was said. Its sender is whoever last moved it,
//! the branch's session while Committed or Pushed, CI from Landing on ("Session, then CI");
//! its state is the coloured first word, no pill; once landed it's one muted line. Every
//! word, state, tone and link is the core's: apps draw it ([`Line::branch`]) and call
//! [`super::Chat::toggle_more`] with its keys.

use std::collections::HashMap;

use serde::Serialize;
use ts_rs::TS;
use zirc_proto::card::State;
use zirc_proto::woke::Tone;

use super::lines::{CardButtons, Line};
use super::{CommitCard, IncidentLink};

/// The mark before a landing branch's state word.
pub const LANDING_MARK: &str = zirc_proto::incident::ON_IT;
/// The mark before a failed branch's state word.
pub const FAILED_MARK: &str = "✕";
/// The build's page's link, from Landing on.
pub const LOG: &str = "Log";
/// What opens a landing's full list of steps, after its progress line, as a toggle says it
/// ([`super::event_card::toggle`]): `Steps ›`.
pub const STEPS: &str = "Steps";

/// Where a branch stands, in order: Committed → Pushed → Landing → Landed, or Failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum BranchState {
    /// Its session committed on it, and hasn't pushed since.
    Committed,
    /// Its session pushed it.
    Pushed,
    /// CI is landing it.
    Landing,
    /// Its landing failed. It stays so until the branch is pushed again.
    Failed,
    /// It's on the default branch: one muted line, not a card ([`BranchCard::landed`]).
    Landed,
}

impl BranchState {
    /// Its mark, its word and the tone both are drawn in. The words are the in-flight
    /// tree's and the desk page's, one vocabulary, capitalised as they start the line.
    fn said(self) -> (Option<&'static str>, String, Tone) {
        use super::repo_tree::{COMMITTED, FAILED, PUSHED};
        match self {
            Self::Committed => (None, zirc_proto::capitalised(COMMITTED), Tone::Quiet),
            Self::Pushed => (None, zirc_proto::capitalised(PUSHED), Tone::Quiet),
            Self::Landing => (
                Some(LANDING_MARK),
                super::session_page::LANDING.to_owned(),
                Tone::Person,
            ),
            Self::Failed => (
                Some(FAILED_MARK),
                zirc_proto::capitalised(FAILED),
                Tone::Failed,
            ),
            Self::Landed => (
                Some(zirc_proto::incident::FIXED_MARK),
                String::new(),
                Tone::Passed,
            ),
        }
    }
}

/// A landing's progress while it runs: a thin bar, then `Step 4 of 9 · Test · 81 / 214`,
/// then [`STEPS`], which opens the full list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct BranchProgress {
    /// The bar's steps done, of [`BranchProgress::of`].
    pub done: u32,
    /// How many steps there are.
    pub of: u32,
    /// The line under the bar: `Step 4 of 9 · Test · 81 / 214`.
    pub line: String,
    /// What opens or shuts the list, [`STEPS`].
    pub label: String,
    /// What [`super::Chat::toggle_more`] takes to open or shut the list.
    pub key: String,
    /// Whether the list shows.
    pub open: bool,
    /// Each step's line while open, `✓ Build · 2:01`; empty while shut.
    pub steps: Vec<String>,
}

/// A branch's card in a room ([`Line::branch`]): the line's own head (picture, name, time)
/// is its sender's, the session's or CI's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct BranchCard {
    /// Where it stands, for an app's layout: [`BranchState::Landed`] is a muted line.
    pub state: BranchState,
    /// The mark before the state's word, in its tone: `●`, `✕`, `✓`; none while Committed or
    /// Pushed.
    pub state_mark: Option<String>,
    /// The state's word, first on line 1, in its tone: `Landing`. Empty once landed.
    pub state_words: String,
    /// The theme role the mark and word are drawn in ([`Tone::role`]): `muted`, `warning`,
    /// `error`, `ok`.
    pub state_tone: String,
    /// After the state's word on line 1: the newest commit's subject, 2 lines at most.
    pub subject: Option<String>,
    /// Line 2's start, in monospace, muted.
    pub branch: String,
    /// The rest of line 2, muted, after the branch, its separators the core's: ` · build
    /// 13285 · web-chat · after fix-a lands · in Test`; empty for none.
    pub detail: String,
    /// The link at its head's end: `3d8c706 ↗` while Committed or Pushed, `Log ↗` from
    /// Landing on.
    pub link: Option<IncidentLink>,
    /// The commit's message under the lines, Markdown drawn: its first bullets while
    /// Committed or Pushed; from Landing on, nothing until opened.
    pub body: Vec<super::RichBlock>,
    /// Under the body, what opens it, [`super::SHOW_ALL`], or folds it, [`super::SHOW_LESS`].
    pub body_more: Option<String>,
    /// Whether its body shows whole.
    pub body_open: bool,
    /// What [`super::Chat::toggle_more`] takes for its body: one per branch, so it stays
    /// open across updates.
    pub key: String,
    /// While landing, how far it got.
    pub progress: Option<BranchProgress>,
    /// Its commits' subjects behind their count ([`super::CardFold`]): `3 commits ›`, closed
    /// until pressed; `None` for one.
    pub commits: Option<super::CardFold>,
    /// Once failed, the targets that failed, in monospace, each linking its results.
    pub failed: Vec<IncidentLink>,
    /// Once failed, Retry, for the session's owner: the landing card's buttons.
    pub buttons: Option<CardButtons>,
    /// Once landed, the line's words after its mark, which open the build ([`Line::link`]):
    /// `web-chat · web-incident-lines landed · build 13285`.
    pub landed: Option<String>,
}

impl BranchCard {
    /// The branch as the one card every app draws ([`super::EventCard`]), said as `label`:
    /// the soft fill; its state first on its subject's line; its branch in mono with what
    /// else is known muted; its body and what unfolds it; a landing's progress; a failed
    /// build's targets, each a link to its log; CI's buttons as presses. `None` once landed:
    /// a line, not a card ([`BranchCard::landed`]).
    #[must_use]
    pub fn card(&self, label: &str) -> Option<super::EventCard> {
        use super::event_card::{
            CardLine, CardLook, CardMore, CardPart, CardState, CardStyle, EventAction, EventDoes,
        };
        if self.landed.is_some() {
            return None;
        }
        let actions = self
            .buttons
            .iter()
            .flat_map(|buttons| {
                buttons.actions.iter().map(|action| EventAction {
                    label: action.label.clone(),
                    primary: action.primary,
                    does: EventDoes::Press {
                        sender: buttons.sender.clone(),
                        card: buttons.card.clone(),
                        key: buttons.key.clone(),
                        action: action.id.clone(),
                        confirm: action.confirm.clone(),
                    },
                })
            })
            .collect();
        Some(super::EventCard {
            key: self.key.clone(),
            look: CardLook::soft(),
            state: Some(CardState {
                mark: self.state_mark.clone(),
                words: self.state_words.clone(),
                tone: self.state_tone.clone(),
                aside: None,
            }),
            state_apart: false,
            lead: self.subject.clone(),
            lines: vec![CardLine::of(vec![
                CardPart::new(&self.branch, CardStyle::Mono),
                CardPart::new(&self.detail, CardStyle::Muted),
            ])],
            body: self.body.clone(),
            more: self.body_more.as_ref().map(|more| CardMore {
                label: more.clone(),
                key: self.key.clone(),
                open: self.body_open,
            }),
            progress: self.progress.clone(),
            fold: self.commits.clone(),
            footer: self
                .failed
                .iter()
                .map(|failed| {
                    CardLine::of(vec![CardPart::link(
                        &failed.label,
                        CardStyle::Mono,
                        &failed.url,
                    )])
                })
                .collect(),
            outcome: None,
            actions,
            opens: None,
            label: label.to_owned(),
        })
    }
}

/// What a commit's, a push's or a landing's line says of its branch, by its line's key, as
/// [`branch_cards`] joins them.
#[derive(Debug, Clone)]
pub(super) struct Fact {
    /// The line's key.
    pub key: String,
    /// The repository, when said: a branch joins only its own repository's.
    pub repo: Option<String>,
    /// The branch.
    pub branch: String,
    /// The session it's of, when said: two sessions' work on one branch, such as `main`,
    /// are two cards.
    pub session: Option<String>,
    /// The machine whose session said it, when known: a landing CI names no machine for
    /// names its session as this one's does.
    pub machine: Option<String>,
    /// What was said.
    pub said: Said,
}

/// What a line said of its branch.
#[derive(Debug, Clone)]
pub(super) enum Said {
    /// Its session committed, or pushed, `commits` commits; its card unfolded.
    Commits {
        pushed: bool,
        commits: usize,
        /// The subjects it named, oldest first.
        subjects: Vec<String>,
        card: Box<CommitCard>,
    },
    /// CI said how its landing stands.
    Ci(Box<Ci>),
}

/// What CI said of a branch's landing.
#[derive(Debug, Clone, Default)]
pub(super) struct Ci {
    /// Landing, Failed or Landed; Pushed for one that was stopped.
    pub state: Option<BranchState>,
    pub build: Option<String>,
    pub page: Option<String>,
    /// Whose session it's for, as the room names it.
    pub session: Option<String>,
    /// The commit's subject, when CI said it.
    pub subject: Option<String>,
    /// The branches it waits on, `stacked_on`.
    pub after: Vec<String>,
    /// The step it failed in.
    pub failed_in: Option<String>,
    pub failed: Vec<IncidentLink>,
    pub steps: Vec<zirc_proto::card::Step>,
    pub buttons: Option<CardButtons>,
}

impl Ci {
    /// The branch state of a landing card's `state`, landed when it ever passed.
    pub(super) fn state_of(state: State, passed: bool) -> BranchState {
        match state {
            _ if passed => BranchState::Landed,
            State::Passed => BranchState::Landed,
            State::Failed | State::Warning => BranchState::Failed,
            State::Cancelled => BranchState::Pushed,
            State::Info | State::Pending | State::Running => BranchState::Landing,
        }
    }
}

/// One branch's card as it's built up, line by line.
#[derive(Default)]
struct Built {
    /// Where its latest line is in the lines kept so far.
    at: usize,
    repo: Option<String>,
    commits: usize,
    /// The subjects of its commits, oldest first, each once.
    subjects: Vec<String>,
    pushed: bool,
    card: Option<CommitCard>,
    ci: Option<Ci>,
}

/// What `toggle_more` takes for `branch`'s card's body, and its steps after `:steps`.
#[must_use]
pub fn key(branch: &str) -> String {
    format!("branch:{branch}")
}

/// `lines` with one card per branch, at its latest line: each line `facts` names takes the
/// branch's card, and the branch's earlier line goes, its day and its run's head passed on.
/// A landed branch's line ends its card: a commit on it after starts another.
pub(super) fn branch_cards(
    lines: Vec<Line>,
    facts: &[Fact],
    opened: &dyn Fn(&str) -> bool,
) -> Vec<Line> {
    if facts.is_empty() {
        return lines;
    }
    let facts: HashMap<&str, &Fact> = facts.iter().map(|fact| (fact.key.as_str(), fact)).collect();
    let mut kept: Vec<Option<Line>> = Vec::with_capacity(lines.len());
    let mut open: HashMap<(String, String), Built> = HashMap::new();
    for mut line in lines {
        let Some(fact) = facts.get(line.key.as_str()) else {
            kept.push(Some(line));
            continue;
        };
        let at = whose(&open, fact);
        let built = open.entry(at.clone()).or_default();
        if built.repo.is_some() && fact.repo.is_some() && built.repo != fact.repo {
            *built = Built::default();
        } else if built.commits > 0 || built.ci.is_some() {
            gone(&mut kept, built.at);
        }
        built.take(fact);
        let card = built.card(&fact.branch, opened);
        if card.state == BranchState::Landed {
            line.link = built.ci.as_ref().and_then(|ci| ci.page.clone());
            open.remove(&at);
        } else {
            built.at = kept.len();
            // A card starts its own head, its sender's name, time and Log ↗, never carrying
            // on a run, as when CI posts two landings in a row (the design review, 2 Dec
            // 2026); the landed line is quiet and may.
            line.continues = false;
        }
        line.card = card.card(&line.text);
        line.branch = Some(card);
        kept.push(Some(line));
    }
    settle(kept)
}

/// Which of `open`'s cards `fact` updates, by its branch and session: a fact that names no
/// session, the branch's card of any session's, the latest.
fn whose(open: &HashMap<(String, String), Built>, fact: &Fact) -> (String, String) {
    let own = (
        fact.branch.clone(),
        fact.session.clone().unwrap_or_default(),
    );
    if fact.session.is_some() || open.contains_key(&own) {
        return own;
    }
    open.iter()
        .filter(|((branch, _), _)| *branch == fact.branch)
        .max_by_key(|(_, built)| built.at)
        .map_or(own, |(at, _)| at.clone())
}

/// Takes the line at `at` out of `kept`, leaving its place for [`settle`].
fn gone(kept: &mut [Option<Line>], at: usize) {
    if let Some(slot) = kept.get_mut(at) {
        *slot = slot.take().map(|line| Line {
            key: String::new(),
            ..line
        });
    }
}

/// The lines kept, the ones taken out gone: each one's day and run's head passed to the
/// line after it.
fn settle(kept: Vec<Option<Line>>) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::with_capacity(kept.len());
    let mut day = None;
    let mut heads = false;
    for line in kept.into_iter().flatten() {
        if line.key.is_empty() {
            day = day.or(line.day);
            heads = heads || !line.continues;
            continue;
        }
        let mut line = line;
        line.day = line.day.or(day.take());
        if std::mem::take(&mut heads) {
            line.continues = false;
        }
        out.push(line);
    }
    out
}

impl Built {
    /// Takes in what a line said.
    fn take(&mut self, fact: &Fact) {
        self.repo = self.repo.take().or_else(|| fact.repo.clone());
        match &fact.said {
            Said::Commits {
                pushed,
                commits,
                subjects,
                card,
            } => {
                // A push after a landing failed takes it back to Pushed, on the same card.
                self.ci = None;
                self.pushed = *pushed;
                self.commits += commits;
                for subject in subjects {
                    if !self.subjects.contains(subject) {
                        self.subjects.push(subject.clone());
                    }
                }
                self.card = Some((**card).clone());
            }
            Said::Ci(ci) => self.ci = Some((**ci).clone()),
        }
    }

    /// Its card as it stands.
    fn card(&self, branch: &str, opened: &dyn Fn(&str) -> bool) -> BranchCard {
        let state = match &self.ci {
            Some(Ci {
                state: Some(state), ..
            }) => *state,
            _ if self.pushed => BranchState::Pushed,
            _ => BranchState::Committed,
        };
        let (mark, words, tone) = state.said();
        let key = key(branch);
        let ci = self.ci.as_ref().filter(|_| state != BranchState::Pushed);
        let mut card = BranchCard {
            state,
            state_mark: mark.map(str::to_owned),
            state_words: words,
            state_tone: tone.role().to_owned(),
            subject: self
                .card
                .as_ref()
                .and_then(|card| card.subject.clone())
                .or_else(|| ci.and_then(|ci| ci.subject.clone())),
            branch: branch.to_owned(),
            detail: Self::detail(ci),
            link: self.link(ci),
            body: Vec::new(),
            body_more: None,
            body_open: false,
            progress: ci
                .filter(|_| state == BranchState::Landing)
                .and_then(|ci| progress(&ci.steps, &key, opened)),
            failed: ci.map(|ci| ci.failed.clone()).unwrap_or_default(),
            buttons: ci.and_then(|ci| ci.buttons.clone()),
            commits: self.commits_fold(&key, opened),
            landed: (state == BranchState::Landed).then(|| self.landed(branch)),
            key,
        };
        let open = opened(&card.key);
        self.body(&mut card, open);
        card
    }

    /// Its commits' subjects behind their count, closed until pressed; none for one.
    fn commits_fold(&self, key: &str, opened: &dyn Fn(&str) -> bool) -> Option<super::CardFold> {
        (self.subjects.len() > 1).then(|| {
            let key = format!("{key}:commits");
            super::CardFold {
                label: super::event_card::toggle(&format!(
                    "{} {}",
                    self.subjects.len(),
                    super::commit::MORE_COMMITS.1
                )),
                open: opened(&key),
                key,
                items: self.subjects.clone(),
            }
        })
    }

    /// Line 2 after the branch: ` · build 13285 · web-chat · after fix-a lands · in Test`;
    /// its commits are behind their count ([`BranchCard::commits`]).
    fn detail(ci: Option<&Ci>) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some(ci) = ci {
            parts.extend(ci.build.as_ref().map(|build| format!("build {build}")));
            parts.extend(ci.session.clone());
            parts.extend(
                ci.after
                    .iter()
                    .map(|branch| format!("after {branch} lands")),
            );
        }
        if let Some(step) = ci.and_then(|ci| ci.failed_in.as_ref()) {
            parts.push(format!("in {step}"));
        }
        parts
            .iter()
            .fold(String::new(), |said, part| said + " · " + part)
    }

    /// The head's link: the commit while Committed or Pushed, the build's page from then.
    fn link(&self, ci: Option<&Ci>) -> Option<IncidentLink> {
        if let Some(ci) = ci {
            return ci.page.as_ref().map(|url| IncidentLink {
                label: format!("{LOG} {}", zirc_proto::incident::OPENS),
                url: url.clone(),
            });
        }
        let card = self.card.as_ref()?;
        Some(IncidentLink {
            label: format!("{} {}", card.sha, zirc_proto::incident::OPENS),
            url: card.sha_link.clone()?,
        })
    }

    /// Its body: the commit's first bullets while Committed or Pushed; from Landing on,
    /// folded whole behind [`super::SHOW_ALL`].
    fn body(&self, card: &mut BranchCard, open: bool) {
        let Some(commit) = &self.card else {
            return;
        };
        let mut commit = commit.clone();
        if matches!(card.state, BranchState::Committed | BranchState::Pushed) {
            commit.fold(open);
            card.body = commit.body;
            card.body_more = commit.body_more;
            card.body_open = commit.body_open;
        } else if !commit.body.is_empty() && card.state != BranchState::Landed {
            card.body_open = open;
            card.body = if open { commit.body } else { Vec::new() };
            card.body_more = Some(
                if open {
                    super::SHOW_LESS
                } else {
                    super::SHOW_ALL
                }
                .to_owned(),
            );
        }
    }

    /// A landed branch's line, after its mark: `web-chat · web-incident-lines landed · build
    /// 13285`.
    fn landed(&self, branch: &str) -> String {
        let ci = self.ci.as_ref();
        let session = ci
            .and_then(|ci| ci.session.as_ref())
            .map(|session| format!("{session} · "));
        let build = ci
            .and_then(|ci| ci.build.as_ref())
            .map(|build| format!(" · build {build}"));
        format!(
            "{}{branch} landed{}",
            session.unwrap_or_default(),
            build.unwrap_or_default()
        )
    }
}

/// A landing's progress from its `steps`: none without steps.
fn progress(
    steps: &[zirc_proto::card::Step],
    key: &str,
    opened: &dyn Fn(&str) -> bool,
) -> Option<BranchProgress> {
    if steps.is_empty() {
        return None;
    }
    let done = steps
        .iter()
        .filter(|step| matches!(step.state, State::Passed | State::Cancelled))
        .count();
    let at = steps
        .iter()
        .position(|step| step.state == State::Running)
        .unwrap_or(done.min(steps.len() - 1));
    let step = &steps[at];
    let counts = match (step.done, step.of) {
        (Some(done), Some(of)) => format!(" · {done} / {of}"),
        _ => String::new(),
    };
    let line = format!("Step {} of {} · {}{counts}", at + 1, steps.len(), step.name);
    let key = format!("{key}:steps");
    let open = opened(&key);
    Some(BranchProgress {
        done: u32::try_from(done).unwrap_or(u32::MAX),
        of: u32::try_from(steps.len()).unwrap_or(u32::MAX),
        line,
        label: super::event_card::toggle(STEPS),
        open,
        steps: if open {
            super::view::step_lines(steps)
        } else {
            Vec::new()
        },
        key,
    })
}
