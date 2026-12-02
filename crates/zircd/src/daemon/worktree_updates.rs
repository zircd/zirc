//! Each worktree's working set said alone as it changes ([`zirc_proto::ALONE`]), in as many
//! parts as it takes, [`UPDATE_EVERY`] after the channel last heard one, in the channel and to
//! the office's recorder ([`zirc_proto::working::Kept`]), which is told them all again every
//! [`zirc_proto::working::TELL_EVERY_SECS`]. Nobody is told them all on joining: an app reads
//! them from the office, and this machine asks the office for the others' once one of its
//! sessions changes files ([`Daemon::ask_office`]), then follows what they say as it changes.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use zirc_core::ipc::Built;
use zirc_proto::{AGENTS_CHANNEL, Event};

use super::{Daemon, WATCHER_SESSION, now, worktree_name};

/// How often at most a channel hears a worktree's set alone: as long as another machine may
/// wait to hear of an edit, which tests that wait for one allow for.
pub const UPDATE_EVERY: Duration = Duration::from_secs(15);

/// Where a set is on this machine: its worktree's name and branch.
type Place = (Option<String>, Option<String>);

/// What a machine says of one place's set: a [`Event::Working`] but for where it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Said {
    /// Whose it is.
    session: String,
    /// The paths with uncommitted changes.
    paths: BTreeSet<String>,
    /// What its work is built on.
    base: Option<String>,
    /// The paths its own commits change, beyond `paths`.
    committed: BTreeSet<String>,
    /// The lines of `base` its work changes, file by file.
    lines: BTreeMap<String, Vec<[u32; 2]>>,
}

impl Said {
    /// The event that says it of the set at `place`, as part `part`.
    pub(super) fn event(self, (worktree, branch): Place, continued: bool, part: [u32; 2]) -> Event {
        Event::Working {
            paths: self.paths.into_iter().collect(),
            continued,
            worktree,
            branch,
            part: Some(part),
            base: self.base.as_deref().map(said_base),
            committed: self.committed.into_iter().collect(),
        }
    }

    /// What says the lines it changes ([`zirc_proto::lines`]), when it's built on a known
    /// commit: none of a set without one. A set that's gone says none, which clears what
    /// was said.
    pub(super) fn lines(&self) -> Option<Event> {
        let gone = self.paths.is_empty() && self.committed.is_empty();
        let base = match &self.base {
            Some(base) => said_base(base),
            None if gone => String::new(),
            None => return None,
        };
        Some(
            zirc_proto::lines::Lines {
                base,
                continued: false,
                lines: self.lines.clone(),
            }
            .event(),
        )
    }

    /// Whose it is.
    pub(super) fn session(&self) -> &str {
        &self.session
    }

    /// It as `zirc who` and `zirc sessions` have it of the machine `nick`, on `branch`:
    /// `None` when what it's built on isn't known.
    pub(super) fn built(self, nick: &str, branch: Option<String>) -> Option<Built> {
        Some(Built {
            nick: nick.to_owned(),
            session: (self.session != WATCHER_SESSION).then_some(self.session),
            branch,
            base: said_base(&self.base?),
            changed: self.paths.union(&self.committed).cloned().collect(),
        })
    }
}

/// A commit as a working set says what it's built on: the start of its id.
fn said_base(commit: &str) -> String {
    commit.chars().take(zirc_proto::BASE_DIGITS).collect()
}

/// What each place's set is.
type Sets = BTreeMap<Place, Said>;

/// What each channel was last told of this machine's sets, which channels are due, and how
/// the office stands.
#[derive(Debug, Default)]
pub(super) struct WorktreeUpdates {
    /// By channel: what it was last told, and when.
    told: BTreeMap<String, (Sets, Instant)>,
    /// The channels whose sets have changed since they were last told.
    due: BTreeSet<String>,
    /// By channel: when the office was last told this machine's sets whole.
    office: BTreeMap<String, Instant>,
    /// Whether the office was asked for the other machines' sets on this connection.
    asked: bool,
}

impl WorktreeUpdates {
    /// Notes that this machine's sets in `channel` may have changed.
    pub(super) fn changed(&mut self, channel: &str) {
        self.due.insert(channel.to_owned());
    }

    /// Notes that this machine joined `channel` again: it's told every set as though none
    /// had been, as it may have missed what changed while this machine was away.
    pub(super) fn rejoined(&mut self, channel: &str) {
        self.told.remove(channel);
        self.due.insert(channel.to_owned());
    }

    /// Notes a new connection: the other machines' sets are asked for again when needed.
    pub(super) fn connected(&mut self) {
        self.asked = false;
    }
}

/// The places whose sets differ between `told` and `now`, with what each is now: nothing
/// but whose it was for one that's gone.
fn changes(told: &Sets, now: &Sets) -> Vec<(Place, Said)> {
    let mut changes: Vec<_> = now
        .iter()
        .filter(|(place, set)| told.get(*place) != Some(*set))
        .map(|(place, set)| (place.clone(), set.clone()))
        .collect();
    changes.extend(
        told.iter()
            .filter(|(place, _)| !now.contains_key(*place))
            .map(|(place, set)| {
                let gone = Said {
                    session: set.session.clone(),
                    ..Said::default()
                };
                (place.clone(), gone)
            }),
    );
    changes
}

impl Daemon {
    /// What this machine says of its sets in `channel` now, a worktree at a time: those
    /// with uncommitted changes or commits of their own.
    pub(super) fn sets_said(&self, channel: &str) -> Vec<(Place, Said)> {
        self.repos
            .iter()
            .filter(|(_, watched)| watched.scope == channel)
            .flat_map(|(root, watched)| {
                watched.sets().into_iter().map(|set| {
                    let said = Said {
                        session: set.session.unwrap_or(WATCHER_SESSION).to_owned(),
                        paths: set.paths,
                        base: set.base,
                        committed: set.committed,
                        lines: set.lines,
                    };
                    ((worktree_name(root), set.branch), said)
                })
            })
            .filter(|(_, said)| !said.paths.is_empty() || !said.committed.is_empty())
            .collect()
    }

    /// This machine's sets in `channel` as they are now, by place.
    pub(super) fn sets_now(&self, channel: &str) -> Sets {
        self.sets_said(channel).into_iter().collect()
    }

    /// Tells `channel` the lines `said`, `session`'s set, changes, in as many parts as it
    /// takes. Unsigned, without the session's name, tool and picture: its working set says
    /// those, and a line has room for a file's lines only without them.
    pub(super) fn publish_lines(&mut self, channel: &str, session: &str, said: &Said) {
        let Some(event) = said.lines() else {
            return;
        };
        let parts =
            zirc_core::send::fitting_as(&zirc_proto::Message::new(session, event.clone()), event);
        for part in parts {
            self.publish_message(channel, zirc_proto::Message::new(session, part));
        }
    }

    /// Says `said`, the set at `place`, alone, in as many parts as it takes: the first replacing
    /// what was said of it, the rest adding to it ([`zirc_proto::Event::Working`]'s
    /// `continued`).
    fn alone(&self, place: Place, said: Said) -> Vec<(String, Event)> {
        let session = said.session().to_owned();
        let event = said.event(place, false, zirc_proto::ALONE);
        zirc_core::send::fitting_as(&self.signed(&session, event.clone()), event)
            .into_iter()
            .enumerate()
            .map(|(i, mut part)| {
                if let Event::Working { continued, .. } = &mut part {
                    *continued = i > 0;
                }
                (session.clone(), part)
            })
            .collect()
    }

    /// Tells the office's recorder `event`, a part of a set in `channel` (a repository's
    /// scope), as its repository's: what it keeps for whoever joins ([`zirc_proto::working`]).
    fn tell_recorder(&self, channel: &str, session: &str, event: Event) {
        let Some(client) = &self.client else {
            return;
        };
        let mut message = self.signed(session, event);
        let _ = self.on_wire(channel, &mut message);
        if let Some(line) =
            zirc_core::presence::working_line(zirc_proto::activity::RECORDER, &message)
        {
            let _ = client.send(line);
        }
    }

    /// Tells the office this machine's sets in `channel` whole, each worktree's alone: on
    /// joining, and every [`zirc_proto::working::TELL_EVERY_SECS`], as a recorder that started
    /// since knows none.
    pub(super) fn tell_office(&mut self, channel: &str) {
        for (place, said) in self.sets_now(channel) {
            for (session, event) in self.alone(place, said) {
                self.tell_recorder(channel, &session, event);
            }
        }
        self.worktree_updates
            .office
            .insert(channel.to_owned(), self.clock.now());
    }

    /// Tells the office this machine's sets again in each channel it was told them in
    /// [`zirc_proto::working::TELL_EVERY_SECS`] ago.
    pub(super) fn office_due(&mut self, now: Instant) {
        let every = Duration::from_secs(zirc_proto::working::TELL_EVERY_SECS);
        let due: Vec<String> = self
            .worktree_updates
            .office
            .iter()
            .filter(|(_, at)| now.duration_since(**at) >= every)
            .map(|(channel, _)| channel.clone())
            .collect();
        for channel in due {
            self.tell_office(&channel);
        }
    }

    /// Asks the office, once a connection, for each worktree's set of the other machines, as
    /// one of this machine's sessions starts changing files: it compares its own with them
    /// then, and follows what they say as they change. Nothing's asked while nothing here
    /// changes, and a machine whose office keeps nothing hears of the others' as they change.
    fn ask_office(&mut self) {
        if std::mem::replace(&mut self.worktree_updates.asked, true) {
            return;
        }
        let Some(server) = self.content_server() else {
            return;
        };
        let inputs = self.inputs.clone();
        tokio::spawn(async move {
            match server.sessions().await {
                Ok(standing) => {
                    let _ = inputs.send(super::Input::OfficeSets(standing.working));
                }
                Err(why) => tracing::debug!("couldn't ask the office for working sets: {why}"),
            }
        });
    }

    /// Takes in what the office keeps of the other machines' sets, each as though its machine
    /// said it alone, unless it has since; then compares this machine's with them.
    pub(super) fn office_sets(&mut self, kept: Vec<zirc_proto::working::Kept>) {
        let me = self.client.as_ref().map(|client| client.nick().to_owned());
        let at = now();
        for set in kept {
            let place = (set.worktree.clone(), set.branch.clone());
            if me
                .as_deref()
                .is_some_and(|me| me.eq_ignore_ascii_case(&set.machine))
                || self
                    .presence
                    .has_set(AGENTS_CHANNEL, set.repo.as_deref(), &set.machine, &place)
            {
                continue;
            }
            self.presence
                .apply(AGENTS_CHANNEL, &set.machine, &set.message(), at, None);
        }
        for scope in self.scopes() {
            self.check_overlaps(&scope);
        }
    }

    /// Tells each channel due each worktree's set that changed, alone, and the office too,
    /// where it's been [`Daemon::update_every`] since the channel last heard one. One this
    /// machine joined again hears every set.
    pub(super) fn update_due(&mut self, now: Instant) {
        let due: Vec<String> = self.worktree_updates.due.iter().cloned().collect();
        for channel in due {
            let told = self.worktree_updates.told.get(&channel).cloned();
            if told
                .as_ref()
                .is_some_and(|(_, at)| now.duration_since(*at) < self.update_every)
            {
                continue;
            }
            self.worktree_updates.due.remove(&channel);
            let sets = self.sets_now(&channel);
            let (told, at) = told.map_or((Sets::new(), None), |(sets, at)| (sets, Some(at)));
            let changed = changes(&told, &sets);
            let heard = !changed.is_empty();
            if !sets.is_empty() {
                self.ask_office();
            }
            // Lines first: a machine that hears a set compares it with its own work then, by
            // the lines it has ([`Daemon::check_overlaps`]).
            for (_, said) in &changed {
                self.publish_lines(&channel, said.session(), said);
            }
            for (place, said) in changed {
                for (session, event) in self.alone(place, said) {
                    self.publish(&channel, &session, event.clone());
                    self.tell_recorder(&channel, &session, event);
                }
            }
            // What it last heard is when it heard something: nothing said starts no wait.
            let at = match at {
                Some(at) if !heard => at,
                _ if !heard => now.checked_sub(self.update_every).unwrap_or(now),
                _ => now,
            };
            self.worktree_updates
                .told
                .insert(channel.clone(), (sets, at));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sets(entries: &[(&str, &str, &[&str])]) -> Sets {
        entries
            .iter()
            .map(|(worktree, session, paths)| {
                let place = (Some((*worktree).to_owned()), Some(format!("{worktree}-b")));
                let said = Said {
                    session: (*session).to_owned(),
                    paths: paths.iter().map(|&path| path.to_owned()).collect(),
                    ..Said::default()
                };
                (place, said)
            })
            .collect()
    }

    #[test]
    fn says_only_the_places_that_changed_and_those_gone() {
        let told = sets(&[("one", "cc-1", &["a.rs"]), ("two", "cc-2", &["b.rs"])]);
        let now = sets(&[
            ("one", "cc-1", &["a.rs"]),
            ("three", "cc-3", &["c.rs"]),
            ("two", "cc-2", &["b.rs", "d.rs"]),
        ]);
        let place = |name: &str| (Some(name.to_owned()), Some(format!("{name}-b")));
        let said = |session: &str, paths: &[&str]| Said {
            session: session.to_owned(),
            paths: paths.iter().map(|&p| p.to_owned()).collect(),
            ..Said::default()
        };
        assert_eq!(
            changes(&told, &now),
            vec![
                (place("three"), said("cc-3", &["c.rs"])),
                (place("two"), said("cc-2", &["b.rs", "d.rs"])),
            ]
        );
        let gone = sets(&[("one", "cc-1", &["a.rs"])]);
        assert_eq!(
            changes(&told, &gone),
            vec![(place("two"), said("cc-2", &[]))]
        );
        assert!(changes(&told, &told).is_empty());
        // A worktree that committed its work, or was rebased, is said again.
        let mut rebased = told.clone();
        let two = rebased.get_mut(&place("two")).unwrap();
        two.base = Some("b".repeat(40));
        two.committed = ["e.rs".to_owned()].into();
        assert_eq!(
            changes(&told, &rebased),
            vec![(place("two"), rebased[&place("two")].clone())]
        );
    }
}
