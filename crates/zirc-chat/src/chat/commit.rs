//! Commit cards, as every app draws them (the user's word, 30 Nov 2026: "a commit should look
//! like a commit"; mock `commit-1440`): a commit or a push in a conversation as an event card
//! under its session's name, as CI's cards are. A commit mark and [`COMMITTED_ON`] the branch,
//! muted, the short id at the right in monospace, a link; the subject on a line of its own;
//! and, for a push of several commits, one card with the latest subject and
//! `and 2 more commits · 9 files`. The commits a push carries fold into its card
//! ([`super::view`]'s `commits_pushed`). Every word is the core's.

use serde::Serialize;
use ts_rs::TS;
use zirc_proto::Event;

/// What `1 more commit` and `2 more commits` count, after their number.
pub const MORE_COMMITS: (&str, &str) = ("commit", "commits");

/// What a card for a commit, or a push that isn't forced, says before its branch.
pub const COMMITTED_ON: &str = "Committed on";

/// What a card for a push that rewrote history says before its branch.
pub const FORCE_PUSHED_TO: &str = "Force-pushed to";

/// The card's mark: zirc-theme's glyph of this name, `glyphs/commit.svg`
/// (`zirc_theme::glyphs::COMMIT`), which zirc-chat doesn't depend on.
pub const GLYPH: &str = "commit";

/// What a commit's or a push's line draws as its card ([`super::Line::commit`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct CommitCard {
    /// Its mark, zirc-theme's glyph by name ([`GLYPH`]), in the muted tone.
    pub glyph: String,
    /// How it stands, its card's first word, muted: `Committed`, `Pushed`, `Force-pushed`
    /// (the design review, 3 Dec 2026: a card's state is its first word).
    pub state_words: String,
    /// What comes before the branch, muted: [`COMMITTED_ON`], or [`FORCE_PUSHED_TO`].
    pub lead: String,
    /// The branch, in monospace after the lead.
    pub branch: String,
    /// The branch's page on the forge, when the event says which repository.
    pub branch_link: Option<String>,
    /// The commit's short id, at the card's right in monospace: a push's head.
    pub sha: String,
    /// The commit's page on the forge, when the event says which repository.
    pub sha_link: Option<String>,
    /// The latest commit's subject, on its own line in the body's ink; `None` for a push that
    /// didn't say its commits.
    pub subject: Option<String>,
    /// Under the subject, muted, for a push of several commits: `and 2 more commits · 9
    /// files`, the files left out when the push didn't say them.
    pub more: Option<String>,
    /// Its message under the subject, as Markdown drawn: its first [`BULLETS_SHOWN`] bullets
    /// while folded, all of it while open (the user's choice, 2 Dec 2026: "subject + bullets,
    /// folded"); a subject of several sentences with no body keeps its first, the rest here.
    pub body: Vec<super::RichBlock>,
    /// Under the body, what opens the rest, `7 more points`, or folds it again,
    /// [`super::SHOW_LESS`]; [`super::Chat::toggle_more`] with its line's key. `None` for one
    /// that shows whole.
    pub body_more: Option<String>,
    /// Whether its body shows whole, as [`super::Chat::toggle_more`] takes it (Android, 2 Dec
    /// 2026: so no app reads it from [`CommitCard::body_more`]'s words).
    pub body_open: bool,
}

/// How long a subject is before an aside in brackets goes to its body: git's subject line.
const SUBJECT_MAX: usize = 72;

/// How many of a commit message's bullets its card shows folded.
pub const BULLETS_SHOWN: usize = 2;

/// `body` with each bullet's lead word strong, `- Why: …` as `- **Why:** …`, as the mock the
/// user chose draws it (the design review, 2 Dec 2026): agents write it plain.
fn lead_words_strong(body: &str) -> String {
    body.lines()
        .map(|line| {
            let trimmed = line.trim_start();
            let indent = &line[..line.len() - trimmed.len()];
            let Some(item) = trimmed.strip_prefix("- ") else {
                return line.to_owned();
            };
            match item.split_once(": ") {
                Some((lead, rest))
                    if !lead.is_empty()
                        && lead.split_whitespace().count() <= 2
                        && !lead.contains(['*', '`'])
                        && lead.chars().next().is_some_and(char::is_uppercase) =>
                {
                    format!("{indent}- **{lead}:** {rest}")
                }
                _ => line.to_owned(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `subject` and `body` as a card says them: a body as written; with none, a subject of
/// several sentences is its first, its others the body, the user's one-paragraph commits.
fn subject_and_body(subject: &str, body: Option<&str>) -> (String, Vec<super::RichBlock>) {
    let subject = super::strip_formatting(subject);
    let (subject, rest) = match body {
        Some(body) => (subject, body.to_owned()),
        None => match subject.find(". ").filter(|at| *at + 2 < subject.len()) {
            Some(at) => (subject[..=at].to_owned(), subject[at + 2..].to_owned()),
            // A long one with an aside in brackets keeps what's before it, the aside its
            // body (the user's choice, 5 Dec 2026: a 150-character push subject drew whole).
            None => match subject
                .find(" (")
                .filter(|_| subject.chars().count() > SUBJECT_MAX && subject.ends_with([')', '.']))
            {
                Some(at) => {
                    let aside = subject[at + 2..]
                        .trim_end_matches('.')
                        .trim_end_matches(')');
                    (
                        subject[..at].to_owned(),
                        zirc_proto::capitalised(aside) + ".",
                    )
                }
                None => (subject, String::new()),
            },
        },
    };
    let blocks = super::rich::rich(&lead_words_strong(&rest))
        .into_iter()
        .map(super::RichBlock::from)
        .collect();
    (subject, blocks)
}

impl CommitCard {
    /// The commit, or a push and its commits, as the one card every app draws
    /// ([`super::EventCard`]), its line's `key`, said as `label` (the user's choice, 5 Dec
    /// 2026): its head one muted line, how it stands, `Pushed`, then its branch in mono and
    /// its short id, each a link to its page; its subject on a line of its own in the body's
    /// ink, never bold; how many more, muted; its body and what unfolds it. One that says no
    /// more than its head and subject is a line, no surface (the user's rule).
    #[must_use]
    pub fn card(&self, key: &str, label: &str) -> super::EventCard {
        use super::event_card::{CardLine, CardLook, CardMore, CardPart, CardStyle, PAIRS_APART};
        let linked = |text: &str, url: &Option<String>| match url {
            Some(url) => CardPart::link(text, CardStyle::Mono, url),
            None => CardPart::new(text, CardStyle::Mono),
        };
        let mut lines = vec![CardLine::of(vec![
            CardPart::new(format!("{} ", self.state_words), CardStyle::Muted),
            linked(&self.branch, &self.branch_link),
            CardPart::new(PAIRS_APART, CardStyle::Muted),
            linked(&self.sha, &self.sha_link),
        ])];
        lines.extend(
            self.subject
                .iter()
                .map(|subject| CardLine::of(vec![CardPart::new(subject, CardStyle::Subject)])),
        );
        lines.extend(
            self.more
                .iter()
                .map(|more| CardLine::of(vec![CardPart::new(more, CardStyle::Muted)])),
        );
        let plain = self.body.is_empty() && self.more.is_none();
        super::EventCard {
            key: key.to_owned(),
            look: if plain {
                CardLook::plain()
            } else {
                CardLook::soft()
            },
            lines,
            body: self.body.clone(),
            more: self.body_more.as_ref().map(|more| CardMore {
                label: more.clone(),
                key: key.to_owned(),
                open: self.body_open,
            }),
            label: label.to_owned(),
            ..super::EventCard::default()
        }
    }
}

impl CommitCard {
    /// The card for `event`, when it's a commit or a push.
    #[must_use]
    pub fn of(event: &Event) -> Option<Self> {
        let pushed = matches!(event, Event::Push { .. });
        let (branch, sha, forced, subjects, paths, repo, body) = match event {
            Event::Commit {
                branch,
                sha,
                subject,
                repo,
                body,
                ..
            } => (
                branch,
                sha,
                false,
                std::slice::from_ref(subject),
                &[][..],
                repo,
                body.as_deref(),
            ),
            Event::Push {
                branch,
                head,
                forced,
                subjects,
                paths,
                repo,
                ..
            } => (
                branch,
                head,
                *forced,
                subjects.as_slice(),
                paths.as_slice(),
                repo,
                None,
            ),
            _ => return None,
        };
        let branch = super::strip_formatting(branch);
        let (subject, body) = subjects.last().map_or((None, Vec::new()), |subject| {
            let (subject, body) = subject_and_body(subject, body);
            (Some(subject), body)
        });
        let state_words = if forced {
            FORCE_PUSHED_TO.trim_end_matches(" to").to_owned()
        } else if pushed {
            zirc_proto::capitalised(super::repo_tree::PUSHED)
        } else {
            zirc_proto::capitalised(super::repo_tree::COMMITTED)
        };
        Some(Self {
            glyph: GLYPH.to_owned(),
            state_words,
            lead: if forced {
                FORCE_PUSHED_TO
            } else {
                COMMITTED_ON
            }
            .to_owned(),
            // Linked only once it's on the remote: a commit kept local has no page there to
            // open (the user's report, 4 Dec 2026), as a row of the repo tree ([`super::
            // repo_tree`]).
            branch_link: repo
                .as_deref()
                .filter(|_| pushed || forced)
                .map(|repo| super::branch_link(repo, &branch)),
            sha_link: repo
                .as_deref()
                .filter(|_| pushed || forced)
                .map(|repo| super::commit_link(repo, sha)),
            sha: super::describe::short(sha).to_owned(),
            subject: subject.filter(|subject| !subject.is_empty()),
            more: more(subjects.len().saturating_sub(1), paths.len()),
            branch,
            body,
            body_more: None,
            body_open: false,
        })
    }

    /// The card folded, or `open`: its body cut to its first [`BULLETS_SHOWN`] bullets and
    /// what's before them, with [`CommitCard::body_more`] to show the rest, when that hides
    /// enough to fold ([`zirc_proto::fold::FOLD_AT_LEAST`]).
    pub(super) fn fold(&mut self, open: bool) {
        use super::more::{drawn_lines, folds, hidden_words, toggle_words};
        // What's before its first list and that list's first bullets; with no list, nothing:
        // a one-paragraph message's rest is folded whole, its subject its first sentence.
        let (shown, points, rest) = match self
            .body
            .iter()
            .position(|block| matches!(block, super::RichBlock::Items { .. }))
        {
            Some(at) => {
                let mut shown = self.body[..at].to_vec();
                let mut points = Vec::new();
                if let super::RichBlock::Items { start, items } = &self.body[at] {
                    shown.push(super::RichBlock::Items {
                        start: *start,
                        items: items.iter().take(BULLETS_SHOWN).cloned().collect(),
                    });
                    points = items.iter().skip(BULLETS_SHOWN).cloned().collect();
                }
                (shown, points, &self.body[at + 1..])
            }
            None => (Vec::new(), Vec::new(), &self.body[..]),
        };
        let hidden = drawn_lines(&super::RichBlock::Items {
            start: None,
            items: points.clone(),
        }) + rest.iter().map(drawn_lines).sum::<usize>();
        if !folds(hidden) {
            return;
        }
        // Bullets alone are counted as points; with anything else, as lines.
        let words = if rest.is_empty() {
            hidden_words(points.len(), "more point", "more points")
        } else {
            hidden_words(hidden, "more line", "more lines")
        };
        self.body_more = Some(toggle_words(open, words));
        self.body_open = open;
        if !open {
            self.body = shown;
        }
    }

    /// A push's card that named no commits (an older zircd's), completed from the `subjects`
    /// of those it carries, oldest first, which it changed `files` in.
    pub(super) fn carrying(&mut self, subjects: &[String], files: usize) {
        if self.subject.is_some() || subjects.is_empty() {
            return;
        }
        self.subject = subjects.last().cloned();
        self.more = more(subjects.len() - 1, files);
    }

    /// The card as one sentence, for a screen reader and copying: `Committed on main
    /// abc1234: Fix login, and 2 more commits · 9 files`.
    #[must_use]
    pub fn said(&self) -> String {
        let mut said = format!("{} {} {}", self.lead, self.branch, self.sha);
        if let Some(subject) = &self.subject {
            said = format!("{said}: {subject}");
        }
        if let Some(more) = &self.more {
            said = format!("{said}, {more}");
        }
        said
    }
}

/// What a push's card says under its subject of the `others` commits it shows no subject
/// for, and the `files` it changed: `and 2 more commits · 9 files`; `None` with no others.
fn more(others: usize, files: usize) -> Option<String> {
    let commits = format!("and {}", super::more_count(others, Some(MORE_COMMITS))?);
    Some(match files {
        0 => commits,
        n => format!("{commits} · {}", super::describe::files(n)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::RichBlock;

    fn push(subjects: &[&str], paths: usize, forced: bool) -> Event {
        Event::Push {
            branch: "office-reaching".into(),
            head: "3d8c706aa1b2c3d4e5f60718293a4b5c6d7e8f90".into(),
            forced,
            subjects: subjects.iter().map(|&s| s.to_owned()).collect(),
            paths: (0..paths).map(|n| format!("web/{n}.ts")).collect(),
            base: None,
            lines: std::collections::BTreeMap::new(),
            repo: Some("https://github.com/zirc/api".into()),
            on: None,
        }
    }

    #[test]
    fn a_commit_is_its_branch_id_and_subject() {
        let card = CommitCard::of(&Event::Commit {
            branch: "main".into(),
            sha: "66252f2aa1b2c3d4e5f60718293a4b5c6d7e8f90".into(),
            subject: "WIP: office-board test".into(),
            paths: vec!["a.ts".into()],
            repo: None,
            body: None,
        })
        .unwrap();
        assert_eq!(card.glyph, GLYPH);
        assert_eq!(card.lead, COMMITTED_ON);
        assert_eq!(card.branch, "main");
        assert_eq!(card.sha, "66252f2");
        assert_eq!(card.subject.as_deref(), Some("WIP: office-board test"));
        assert_eq!(
            (card.more, card.sha_link, card.branch_link),
            (None, None, None)
        );
    }

    #[test]
    fn a_commit_kept_local_links_neither_its_branch_nor_its_id() {
        // Its repository known, but not on the remote yet: its links would find nothing there.
        let card = CommitCard::of(&Event::Commit {
            branch: "dry-session-order".into(),
            sha: "3125d56ba6a1b2c3d4e5f60718293a4b5c6d7e8f".into(),
            subject: "Agents go by the time each row shows".into(),
            paths: vec!["a.rs".into()],
            repo: Some("https://github.com/zirc/api".into()),
            body: None,
        })
        .unwrap();
        assert_eq!(card.sha, "3125d56");
        assert_eq!((card.sha_link, card.branch_link), (None, None));
        let forced = CommitCard::of(&push(&["One"], 1, true)).unwrap();
        assert!(forced.sha_link.is_some() && forced.branch_link.is_some());
    }

    #[test]
    fn a_push_of_several_is_one_card_with_the_latest_subject() {
        let card = CommitCard::of(&push(&["First", "Second", "Latest"], 9, false)).unwrap();
        assert_eq!(card.subject.as_deref(), Some("Latest"));
        assert_eq!(card.more.as_deref(), Some("and 2 more commits · 9 files"));
        assert_eq!(card.sha, "3d8c706");
        assert_eq!(
            card.sha_link.as_deref(),
            Some(
                super::super::commit_link(
                    "https://github.com/zirc/api",
                    "3d8c706aa1b2c3d4e5f60718293a4b5c6d7e8f90"
                )
                .as_str()
            )
        );
        assert!(card.branch_link.is_some());
        assert_eq!(
            card.said(),
            "Committed on office-reaching 3d8c706: Latest, and 2 more commits · 9 files"
        );
        let two = CommitCard::of(&push(&["One", "Two"], 0, false)).unwrap();
        assert_eq!(two.more.as_deref(), Some("and 1 more commit"));
        let one = CommitCard::of(&push(&["One"], 3, false)).unwrap();
        assert_eq!(one.more, None);
    }

    #[test]
    fn a_forced_push_says_so_and_one_without_subjects_has_none() {
        let card = CommitCard::of(&push(&[], 0, true)).unwrap();
        assert_eq!(card.lead, FORCE_PUSHED_TO);
        assert_eq!((card.subject, card.more), (None, None));
        assert_eq!(CommitCard::of(&Event::custom("x", "y")), None);
    }

    fn commit(subject: &str, body: Option<&str>) -> CommitCard {
        CommitCard::of(&Event::Commit {
            branch: "dry-x".into(),
            sha: "abc1234def".into(),
            subject: subject.into(),
            paths: Vec::new(),
            repo: None,
            body: body.map(str::to_owned),
        })
        .unwrap()
    }

    /// A subject, then its first two bullets drawn, then how many more (the user's choices, 2
    /// Dec 2026: "subject + bullets, folded"; 5 Dec 2026: `4 more points`, and no fold of
    /// fewer than four lines).
    #[test]
    fn a_commits_card_shows_its_first_two_bullets_then_how_many_more() {
        let three = "- Why: it was long\n- What: `office` split\n- Tested: `//ops:unit`";
        let mut whole = commit("The sidebar's pick is its own", Some(three));
        whole.fold(false);
        assert!(matches!(&whole.body[..], [RichBlock::Items { items, .. }] if items.len() == 3));
        assert_eq!(whole.body_more, None);
        let body = "- Why: it was long\n- What: `office` split\n- Tested: `//ops:unit`\n- Also: a\n- And: b\n- Then: c";
        let mut card = commit("The sidebar's pick is its own", Some(body));
        card.fold(false);
        assert_eq!(
            card.subject.as_deref(),
            Some("The sidebar's pick is its own")
        );
        assert!(matches!(&card.body[..], [RichBlock::Items { items, .. }] if items.len() == 2));
        assert_eq!(card.body_more.as_deref(), Some("4 more points"));
        // Each bullet's lead word strong, as the user's mock draws it.
        assert_eq!(
            lead_words_strong("- Why: it was long\n- plain words: kept"),
            "- **Why:** it was long\n- plain words: kept"
        );
        let mut open = commit("The sidebar's pick is its own", Some(body));
        open.fold(true);
        assert!(matches!(&open.body[..], [RichBlock::Items { items, .. }] if items.len() == 6));
        assert_eq!(open.body_more.as_deref(), Some(crate::chat::SHOW_LESS));
        assert!(open.body_open && !card.body_open);
    }

    /// A one-paragraph message: its first sentence the subject, the rest under it, whole: one
    /// line is too few to fold.
    #[test]
    fn a_one_paragraph_commit_keeps_its_first_sentence_and_shows_the_rest() {
        let mut card = commit(
            "Idle desks are green. The badge's dot matched nothing.",
            None,
        );
        card.fold(false);
        assert_eq!(card.subject.as_deref(), Some("Idle desks are green."));
        assert_eq!((card.body.len(), card.body_more), (1, None));
        let mut short = commit("Fix the login", None);
        short.fold(false);
        assert_eq!((short.body.len(), short.body_more), (0, None));
    }
}
