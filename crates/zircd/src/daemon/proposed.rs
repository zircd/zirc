//! Who zircd proposes lands first when two sessions change the same lines (the user's
//! choice, 8 Dec 2026: "Pushed first, else older task"): the side whose branch is pushed,
//! as the other can build on it; with neither or both pushed, the one whose task started
//! earlier. Said with the overlap ([`zirc_core::presence::LandsFirst`]), for the two to take
//! or not: `zirc settle` is still theirs to say, and what holds the second's landing.
//!
//! Both machines work it out from what both hear, so they propose alike: each session's
//! pushes of a branch that isn't the default one, and each `taking:` with its time
//! ([`super::same_work::OpenTasks`]). A machine that didn't hear one of them, as one whose
//! zircd started since, proposes nothing rather than guess.

use std::collections::BTreeMap;

use zirc_core::ipc::Response;
use zirc_core::presence::{FirstWhy, LandsFirst};
use zirc_proto::Event;

use super::{Daemon, now};

/// How long a push counts, with no task of its session's to date it by: as long as a task
/// stays open.
const PUSHED_FOR: u64 = 24 * 60 * 60;

/// When each session last pushed a branch of its own, in seconds since the Unix epoch, by
/// the repository's channel, machine (lowercase) and session.
#[derive(Debug, Default)]
pub(super) struct Pushes(BTreeMap<(String, String, String), u64>);

impl Pushes {
    fn pushed(&mut self, channel: &str, machine: &str, session: &str, at: u64) {
        self.0
            .retain(|_, then| at.saturating_sub(*then) < PUSHED_FOR);
        let key = (
            channel.to_owned(),
            machine.to_ascii_lowercase(),
            session.to_owned(),
        );
        self.0.insert(key, at);
    }

    fn last(&self, channel: &str, machine: &str, session: &str) -> Option<u64> {
        let key = (
            channel.to_owned(),
            machine.to_ascii_lowercase(),
            session.to_owned(),
        );
        self.0.get(&key).copied()
    }
}

/// How one side of an overlap stands, as the proposal reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stands {
    machine: String,
    session: String,
    /// Whether its branch is pushed: since its task started, or lately with none known.
    pushed: bool,
    /// When its task started, where its `taking:` was heard.
    started: Option<u64>,
}

/// Which of `a` and `b` zircd proposes lands first, and why; none when their tasks' starts
/// would decide and one isn't known.
fn first(a: &Stands, b: &Stands) -> Option<LandsFirst> {
    let of = |side: &Stands, why| LandsFirst {
        machine: side.machine.clone(),
        session: side.session.clone(),
        why,
    };
    if a.pushed != b.pushed {
        return Some(of(if a.pushed { a } else { b }, FirstWhy::Pushed));
    }
    let (started_a, started_b) = (a.started?, b.started?);
    // Started the same second: whichever both machines sort first.
    let name = |side: &Stands| (side.machine.to_ascii_lowercase(), side.session.clone());
    let a_first = (started_a, name(a)) <= (started_b, name(b));
    Some(of(if a_first { a } else { b }, FirstWhy::OlderTask))
}

impl Daemon {
    /// A push by `machine`'s `session` in `channel` was heard, this machine's own or
    /// another's: kept when it's of a branch of its own, not the default one.
    pub(super) fn pushed_by(
        &mut self,
        channel: &str,
        (machine, session): (&str, &str),
        event: &Event,
    ) {
        let Event::Push { branch, .. } = event else {
            return;
        };
        if session.is_empty() || self.default_branch(channel).as_deref() == Some(branch) {
            return;
        }
        self.pushes.pushed(channel, machine, session, now());
    }

    fn stands(&self, channel: &str, machine: &str, session: &str) -> Stands {
        let started = self.open_tasks.started(channel, machine, session);
        let at = now();
        let pushed =
            self.pushes
                .last(channel, machine, session)
                .is_some_and(|then| match started {
                    Some(started) => then >= started,
                    None => at.saturating_sub(then) < PUSHED_FOR,
                });
        Stands {
            machine: machine.to_owned(),
            session: session.to_owned(),
            pushed,
            started,
        }
    }

    /// `alert`, an overlap in `channel` whose two sides change the same lines, with who
    /// zircd proposes lands first, where each side is one session it can tell.
    pub(super) fn propose(&self, channel: &str, alert: &mut Response) {
        let Some(me) = self.client.as_ref().map(|client| client.nick().to_owned()) else {
            return;
        };
        match alert {
            Response::Overlap(overlap) => {
                let ours = overlap
                    .worktree
                    .as_ref()
                    .and_then(|worktree| self.session_of(worktree));
                let (Some(ours), [theirs]) = (ours, &overlap.sessions[..]) else {
                    return;
                };
                overlap.first = first(
                    &self.stands(channel, &me, ours),
                    &self.stands(channel, &overlap.nick, theirs),
                );
            }
            Response::LocalOverlap(overlap) => {
                let [a, b] = &overlap.worktrees;
                let (Some(a), Some(b)) = (self.session_of(a), self.session_of(b)) else {
                    return;
                };
                overlap.first = first(&self.stands(channel, &me, a), &self.stands(channel, &me, b));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(session: &str, pushed: bool, started: Option<u64>) -> Stands {
        Stands {
            machine: "ada-mbp".into(),
            session: session.into(),
            pushed,
            started,
        }
    }

    #[test]
    fn the_pushed_side_is_first_whichever_started_earlier() {
        let (a, b) = (side("cc-1", false, Some(10)), side("cc-2", true, Some(50)));
        let proposed = first(&a, &b).unwrap();
        assert_eq!(
            (proposed.session.as_str(), proposed.why),
            ("cc-2", FirstWhy::Pushed)
        );
        // Either way round, as each machine names itself first.
        assert_eq!(first(&b, &a), Some(proposed));
    }

    #[test]
    fn with_neither_or_both_pushed_the_older_task_is_first() {
        for pushed in [false, true] {
            let (a, b) = (
                side("cc-1", pushed, Some(90)),
                side("cc-2", pushed, Some(50)),
            );
            let proposed = first(&a, &b).unwrap();
            assert_eq!(
                (proposed.session.as_str(), proposed.why),
                ("cc-2", FirstWhy::OlderTask)
            );
            assert_eq!(first(&b, &a), Some(proposed));
        }
        // Started the same second: the same one from both sides.
        let (a, b) = (side("cc-1", false, Some(50)), side("cc-2", false, Some(50)));
        assert_eq!(first(&a, &b), first(&b, &a));
        assert_eq!(first(&a, &b).unwrap().session, "cc-1");
    }

    #[test]
    fn a_task_not_heard_proposes_nothing_unless_a_push_decides() {
        let (a, b) = (side("cc-1", false, Some(50)), side("cc-2", false, None));
        assert_eq!(first(&a, &b), None);
        let pushed = side("cc-2", true, None);
        assert_eq!(first(&a, &pushed).unwrap().session, "cc-2");
    }

    #[test]
    fn a_push_is_kept_by_channel_machine_and_session_for_a_day() {
        let mut pushes = Pushes::default();
        pushes.pushed("#web", "Ada-MBP", "cc-1", 100);
        assert_eq!(pushes.last("#web", "ada-mbp", "cc-1"), Some(100));
        assert_eq!(pushes.last("#api", "ada-mbp", "cc-1"), None);
        pushes.pushed("#web", "ada-mbp", "cc-2", 100 + PUSHED_FOR);
        assert_eq!(pushes.last("#web", "ada-mbp", "cc-1"), None);
    }
}
