//! What woke each session's watch lately, each line as it was told: what `zirc wakes
//! --session` lists, now that no line says a wake where people read (the user's choice, 3
//! Dec 2026: the wake line "is not needed"; "a way of accessing recent wakes, and seeing the
//! messages they were woken up with" is). In zircd's memory alone, never saved or sent: the
//! lines are what was said.

use std::collections::{BTreeMap, VecDeque};

use zirc_core::ipc::{RECENT_WAKES, RecentWake, Response};

/// By session, the lines that woke its watch, oldest first.
#[derive(Debug, Default)]
pub(super) struct RecentWakes(BTreeMap<String, VecDeque<RecentWake>>);

impl RecentWakes {
    /// Keeps `told`, which woke `session` at `at`, dropping its oldest past [`RECENT_WAKES`].
    pub(super) fn keep(&mut self, session: &str, at: u64, told: Response) {
        let kept = self.0.entry(session.to_owned()).or_default();
        if kept.len() == RECENT_WAKES {
            kept.pop_front();
        }
        kept.push_back(RecentWake {
            at,
            told: Box::new(told),
        });
    }

    /// `session`'s, oldest first.
    pub(super) fn of(&self, session: &str) -> Vec<RecentWake> {
        self.0
            .get(session)
            .map(|kept| kept.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Forgets the sessions `keep` doesn't say to.
    pub(super) fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        self.0.retain(|session, _| keep(session));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_sessions_latest_lines_oldest_first() {
        let mut recent = RecentWakes::default();
        let told = |n: u64| Response::Error {
            message: format!("line {n}"),
        };
        for n in 0..=RECENT_WAKES as u64 {
            recent.keep("cc-1", n, told(n));
        }
        let kept = recent.of("cc-1");
        assert_eq!(kept.len(), RECENT_WAKES);
        assert_eq!(
            (kept[0].at, kept.last().unwrap().at),
            (1, RECENT_WAKES as u64)
        );
        assert!(recent.of("cc-2").is_empty());
        recent.retain(|session| session != "cc-1");
        assert!(recent.of("cc-1").is_empty());
    }
}
