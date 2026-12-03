//! Two sessions whose lines met, one of them this machine's, as an overlap's card says while
//! they haven't settled it ([`zirc_proto::woke::Met`]): when their lines first met, and
//! whether one asked the other since. Said live, out of history, when it's news and again to
//! whoever joins, as automatic intents are. Wake lines said it until 3 Dec 2026, when they
//! went (the user's choice: "the message line itself is not needed"). Kept only while zircd
//! runs, for as long as a settle is remembered.

use std::collections::BTreeMap;

use zirc_proto::woke::{Met, SETTLED_PATHS, Side};

use super::{Daemon, now};

/// How long a pair's meeting is kept after it, in seconds: as long as a settle is.
const KEPT_FOR: u64 = zirc_core::clashes::SETTLED_FOR;

/// A side as a key: its machine in ASCII lower case, and its session.
type Key = (String, String);

/// Each pair's meeting, by the repository's scope and the two sides, in order.
#[derive(Debug, Default)]
pub(super) struct MetPairs(BTreeMap<(String, Key, Key), Met>);

fn key(side: &Side) -> Key {
    (side.machine.to_ascii_lowercase(), side.session.clone())
}

impl MetPairs {
    /// `a` and `b`'s lines met in `paths` in `scope` at `at`: their meeting, when that's
    /// news, their first in [`KEPT_FOR`].
    fn met(&mut self, scope: &str, (a, b): (Side, Side), paths: &[String], at: u64) -> Option<Met> {
        self.0.retain(|_, met| at.saturating_sub(met.at) < KEPT_FOR);
        let (first, second) = if key(&a) <= key(&b) { (a, b) } else { (b, a) };
        let entry = (scope.to_owned(), key(&first), key(&second));
        if self.0.contains_key(&entry) {
            return None;
        }
        let met = Met {
            first,
            second,
            paths: paths.iter().take(SETTLED_PATHS).cloned().collect(),
            at,
            asked: None,
        };
        self.0.insert(entry, met.clone());
        Some(met)
    }

    /// `asker`, (machine, session), asked `session` on `machine`, or any session there: each
    /// meeting between them, with its scope, that this makes news of.
    fn asked(
        &mut self,
        asker: (&str, &str),
        (machine, session): (&str, Option<&str>),
    ) -> Vec<(String, Met)> {
        let mut news = Vec::new();
        for ((scope, _, _), met) in &mut self.0 {
            if met.asked.is_some() {
                continue;
            }
            let other = match (
                met.first.is(asker.0, asker.1),
                met.second.is(asker.0, asker.1),
            ) {
                (true, _) => &met.second,
                (_, true) => &met.first,
                _ => continue,
            };
            if other.machine.eq_ignore_ascii_case(machine)
                && session.is_none_or(|session| other.session == session)
            {
                met.asked = Some((asker.1.to_owned(), other.session.clone()));
                news.push((scope.clone(), met.clone()));
            }
        }
        news
    }

    /// The meetings kept in `scope`.
    fn in_scope(&self, scope: &str) -> Vec<Met> {
        self.0
            .iter()
            .filter(|((said_in, _, _), _)| said_in == scope)
            .map(|(_, met)| met.clone())
            .collect()
    }
}

impl Daemon {
    /// `mine`, a session here, and `other` met in the same lines of `paths` in `scope`: said
    /// when it's news.
    pub(super) fn lines_met(&mut self, scope: &str, mine: &str, other: Side, paths: &[String]) {
        let Some(me) = self.client.as_ref().map(|client| client.nick().to_owned()) else {
            return;
        };
        let side = Side {
            machine: me,
            session: mine.to_owned(),
            name: self.name_of(mine),
        };
        if let Some(met) = self.met_pairs.met(scope, (side, other), paths, now()) {
            self.say_met(scope, &met);
        }
    }

    /// `session` here asked `to`, a session on `machine` or the machine itself: each meeting
    /// between them is said again, asked.
    pub(super) fn met_asked(&mut self, session: &str, machine: &str, to: Option<&str>) {
        let Some(me) = self.client.as_ref().map(|client| client.nick().to_owned()) else {
            return;
        };
        for (scope, met) in self.met_pairs.asked((&me, session), (machine, to)) {
            self.say_met(&scope, &met);
        }
    }

    /// Says each meeting kept in `scope` again, to whoever just joined.
    pub(super) fn say_met_again(&mut self, scope: &str) {
        for met in self.met_pairs.in_scope(scope) {
            self.say_met(scope, &met);
        }
    }

    /// Says `met` in `scope`, live, as the side of it that's this machine's.
    fn say_met(&mut self, scope: &str, met: &Met) {
        let me = self
            .client
            .as_ref()
            .map(|client| client.nick().to_owned())
            .unwrap_or_default();
        let ours = if met.first.machine.eq_ignore_ascii_case(&me) {
            &met.first
        } else {
            &met.second
        };
        let session = ours.session.clone();
        self.publish_debug(scope, &session, met.event());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(machine: &str, session: &str) -> Side {
        Side {
            machine: machine.into(),
            session: session.into(),
            name: None,
        }
    }

    #[test]
    fn a_pair_meets_once_and_is_asked_once() {
        let mut pairs = MetPairs::default();
        let paths = vec!["a.rs".to_owned()];
        let met = pairs
            .met(
                "#api",
                (side("mbp", "cc-b"), side("mbp", "cc-a")),
                &paths,
                100,
            )
            .expect("news");
        assert_eq!((met.first.session.as_str(), met.at), ("cc-a", 100));
        // Again, either way round: no news.
        assert!(
            pairs
                .met(
                    "#api",
                    (side("MBP", "cc-a"), side("mbp", "cc-b")),
                    &paths,
                    200
                )
                .is_none()
        );
        // Asked: news once, saying who asked whom.
        let asked = pairs.asked(("mbp", "cc-b"), ("mbp", Some("cc-a")));
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].1.asked, Some(("cc-b".into(), "cc-a".into())));
        assert!(pairs.asked(("mbp", "cc-a"), ("mbp", None)).is_empty());
        assert_eq!(pairs.in_scope("#api").len(), 1);
        // Long after, they meet anew.
        assert!(
            pairs
                .met(
                    "#api",
                    (side("mbp", "cc-a"), side("mbp", "cc-b")),
                    &paths,
                    100 + KEPT_FOR
                )
                .is_some()
        );
    }
}
