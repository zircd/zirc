//! Who's working on what: the working sets this machine says in each channel, and the
//! overlaps it finds between them.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use zirc_core::clashes::Meets;
use zirc_core::ipc::{ChannelPresence, Member, Response, Worktree};
use zirc_core::presence::{LocalOverlap, Overlap};
use zirc_irc::Line;
use zirc_proto::AGENTS_CHANNEL;
use zirc_proto::telemetry as usage;
use zirc_proto::telemetry::Event as Usage;

use super::book::Field;
use super::{Daemon, now, worktree_name};

impl Daemon {
    /// Everyone's working sets in the repositories' scopes, each of this machine's
    /// worktrees on its own.
    pub(super) fn who(&self) -> Response {
        let nick = self.client.as_ref().map(|client| client.nick().to_owned());
        let scopes = self.scopes();
        let channels = self
            .joined
            .iter()
            .filter(|channel| scopes.contains(*channel))
            .map(|channel| {
                let mut members = self.presence.members(channel);
                if let Some(nick) = &nick {
                    members.extend(
                        self.local(channel)
                            .into_iter()
                            .filter(|(_, _, paths)| !paths.is_empty())
                            .map(|(worktree, session, paths)| Member {
                                nick: nick.clone(),
                                name: worktree_name(&worktree.path),
                                branch: worktree.branch.clone(),
                                session_name: session
                                    .as_deref()
                                    .and_then(|session| self.name_of(session)),
                                session_tool: session
                                    .as_deref()
                                    .and_then(|session| self.book.get(Field::Tool, session)),
                                session_avatar: session
                                    .as_deref()
                                    .and_then(|session| self.book.get(Field::Avatar, session)),
                                session,
                                worktree: Some(worktree),
                                paths: paths.into_iter().collect(),
                            }),
                    );
                }
                members.sort_by(|a, b| (&a.nick, &a.worktree).cmp(&(&b.nick, &b.worktree)));
                let mut built = self.presence.built(channel);
                if let Some(nick) = &nick {
                    let here = self.sets_said(channel).into_iter();
                    built.extend(here.filter_map(|((_, branch), said)| said.built(nick, branch)));
                }
                ChannelPresence {
                    channel: channel.clone(),
                    org: None,
                    members,
                    claims: self.presence.claims(channel),
                    intents: self.presence.intents(channel, now()),
                    landings: self.presence.landings(channel),
                    built,
                }
            })
            .collect();
        Response::Who { channels }
    }

    /// This machine's working sets in `channel`, each with where it is, whose it is and its
    /// paths: one for each worktree.
    pub(super) fn local(&self, channel: &str) -> Vec<(Worktree, Option<String>, BTreeSet<String>)> {
        self.repos
            .iter()
            .filter(|(_, watched)| watched.scope == channel)
            .flat_map(|(root, watched)| {
                watched.sets().into_iter().map(|set| {
                    let worktree = Worktree {
                        path: root.clone(),
                        branch: set.branch,
                    };
                    // Its own commits that haven't landed are its work as much as what's
                    // uncommitted.
                    let paths = set.paths.union(&set.committed).cloned().collect();
                    (worktree, set.session.map(str::to_owned), paths)
                })
            })
            .collect()
    }

    /// Notes that this machine's sets in `channel` may have changed: each worktree whose set
    /// did is said alone, in the channel and to the office, once it's due
    /// ([`Daemon::update_due`]). Never all of them again: the office keeps them for whoever
    /// joins ([`zirc_proto::working::Kept`]).
    pub(super) fn announce_soon(&mut self, channel: &str) {
        self.worktree_updates.changed(channel);
    }

    /// Someone joined `channel`, this machine itself if `ours`. Whoever it is hears which
    /// sessions are live and zircd's own intents again, but no working set: the office keeps
    /// them, and an app reads them there in one request. Said again to every newcomer, a busy
    /// machine's sets were some 250 lines, 12 s at the 20 a second Ergo lets one connection
    /// send, every time an app opened (the user's choice, 2 Dec 2026). When it's this machine,
    /// back after a gap, it says its sets in each scope again, as what's in the channel may have
    /// missed what changed meanwhile, and tells the office them whole. `#agents` is every
    /// watched repository's: this machine in it is in each one's scope.
    ///
    /// When `who` is one of zirc's integrations, only which sessions are live is said again
    /// (the roles' nicks read it): they post or read history and go. CI joins for each line it
    /// says, and saying all of it again for each, some 370 lines here every 8 seconds, was more
    /// than Ergo lets a connection send: it held every line this machine sent back by minutes
    /// (24 Nov 2026).
    pub(super) fn someone_joined(&mut self, channel: &str, who: &str, ours: bool) {
        // Which sessions are live is out of history too.
        self.live.say_again(channel);
        if !ours && zirc_proto::names::is_integration_nick(who) {
            return;
        }
        if ours {
            self.joined.insert(channel.to_owned());
            if self.invite_owner.remove(channel)
                && let (Some(owner), Some(client)) = (&self.owner, &self.client)
            {
                let _ = client.send(Line::new("INVITE", [owner.as_str(), channel]));
            }
            // Back after a gap: what was said meanwhile; in #leases, every lease still counting.
            self.replay_joined(channel);
            self.keep_ops(channel);
        }
        if channel != AGENTS_CHANNEL {
            return;
        }
        for scope in self.scopes() {
            if ours {
                self.joined.insert(scope.clone());
                self.worktree_updates.rejoined(&scope);
                self.tell_office(&scope);
            }
            // So are zircd's own intents.
            self.say_auto_intents_again(&scope);
        }
    }

    /// Says what's due in each channel: each worktree's set that changed, and every set to the
    /// office again once [`zirc_proto::working::TELL_EVERY_SECS`] has passed.
    pub(super) fn announce_due(&mut self, now: Instant) {
        self.update_due(now);
        self.office_due(now);
    }

    /// Tells watching clients about overlaps in `channel`: with other machines, and between
    /// this machine's own worktrees. Either is told once its lines are compared, in a task
    /// of its own ([`Daemon::fitted`]), and again when what's said of a file changes, as
    /// when changes in different parts of it come to meet in the same lines.
    pub(super) fn check_overlaps(&mut self, channel: &str) {
        // Where another machine's lines are being compared, what's found tells: an
        // overlap is said once, with its lines.
        if !self.predict_remote(channel) {
            self.tell_remote(channel);
        }
        self.refresh_pairs(channel);
    }

    /// Tells watching clients where each worktree here in `channel` and another machine
    /// change the same files, with what was last found of their lines
    /// ([`Daemon::predict_remote`]): what's news of it, as between this machine's own.
    pub(super) fn tell_remote(&mut self, channel: &str) {
        let mut alerts = Vec::new();
        for (worktree, _, paths) in self.local(channel) {
            for mut overlap in self.presence.overlaps(channel, &paths) {
                overlap.worktree = Some(worktree.clone());
                self.predictions.dress(&mut overlap);
                if let [session] = &overlap.sessions[..] {
                    overlap.desk = self.presence.desk_of(&overlap.nick, session);
                }
                if let Some(escalated) = self.told.remote_news(&mut overlap, self.clock.now()) {
                    alerts.push((Response::Overlap(overlap), escalated));
                }
            }
        }
        let met: Vec<Response> = alerts.iter().map(|(alert, _)| alert.clone()).collect();
        self.tell_overlaps(channel, alerts);
        for alert in &met {
            if let Response::Overlap(overlap) = alert {
                self.met_remotely(overlap);
            }
        }
    }

    /// Tells watching clients what's news of the `overlaps` between this machine's own
    /// worktrees in `channel`, whose lines were just compared ([`Daemon::refresh_pairs`]).
    /// Until 26 Nov 2026 a file was told once for as long as both changed it, so one told
    /// as changed in different parts was never told again when the lines came to meet.
    pub(super) fn tell_local(&mut self, channel: &str, overlaps: Vec<LocalOverlap>) {
        let alerts: Vec<(Response, bool)> = overlaps
            .into_iter()
            .filter_map(|mut overlap| {
                let escalated = self.told.local_news(&mut overlap, self.clock.now())?;
                Some((Response::LocalOverlap(overlap), escalated))
            })
            .collect();
        // After they're told of this one: a pair that keeps meeting hears so last.
        let met: Vec<LocalOverlap> = alerts
            .iter()
            .filter_map(|(alert, _)| match alert {
                Response::LocalOverlap(overlap) => Some(overlap.clone()),
                _ => None,
            })
            .collect();
        self.tell_overlaps(channel, alerts);
        for overlap in &met {
            self.met_in(channel, overlap);
        }
    }

    /// Tells watching clients each of `alerts`, an overlap in `channel` and whether it turns
    /// changes told as apart into a clash.
    fn tell_overlaps(&mut self, channel: &str, alerts: Vec<(Response, bool)>) {
        for (mut alert, escalated) in alerts {
            // The same lines in both: who's proposed to land first goes with it.
            if meets(&alert) == Some(Meets::SameLines) {
                self.propose(channel, &mut alert);
            }
            tracing::info!("overlap in {channel}: {alert:?}");
            self.tell_watchers(&alert);
            let kind = overlap_kind(&alert);
            let woke = meets(&alert) == Some(Meets::SameLines);
            self.noticed(&alert, Some(kind), woke, escalated);
            self.count(&Usage::OverlapNotified(usage::OverlapNotified {
                local: matches!(alert, Response::LocalOverlap(_)),
                kind,
                woke,
                escalated,
            }));
        }
    }

    /// Counts `event` in analytics, as one of this daemon's organisation's.
    pub(super) fn count(&self, event: &Usage) {
        zirc_core::telemetry::record_in(event, Some(&self.org.name));
    }
}

/// What `alert`, an overlap, amounts to, as its telemetry says: the worst of its paths.
fn overlap_kind(alert: &Response) -> usage::OverlapKind {
    let Some((paths, same_lines, apart)) = lines_of(alert) else {
        return usage::OverlapKind::Path;
    };
    match Meets::of(paths, same_lines, apart) {
        Meets::SameLines => usage::OverlapKind::SameLines,
        Meets::Apart => usage::OverlapKind::Apart,
        Meets::Unknown => kind_of_unknown(paths.iter().filter(|path| !apart.contains(path))),
    }
}

/// [`usage::OverlapKind::Lockfile`] when every one of `paths` is a lockfile, else
/// [`usage::OverlapKind::Path`].
fn kind_of_unknown<'a>(mut paths: impl Iterator<Item = &'a String>) -> usage::OverlapKind {
    if paths.all(|path| zirc_core::hunks::is_lockfile(path)) {
        usage::OverlapKind::Lockfile
    } else {
        usage::OverlapKind::Path
    }
}

/// An overlap's paths, the lines both sides change in them, and the paths they change apart.
type Lines<'a> = (
    &'a [String],
    &'a BTreeMap<String, Vec<[u32; 2]>>,
    &'a [String],
);

/// The paths of `alert`, an overlap with another machine or between worktrees here, with
/// the lines both sides change and the paths they change apart.
fn lines_of(alert: &Response) -> Option<Lines<'_>> {
    match alert {
        Response::Overlap(Overlap {
            paths,
            same_lines,
            apart,
            ..
        })
        | Response::LocalOverlap(LocalOverlap {
            paths,
            same_lines,
            apart,
            ..
        }) => Some((paths, same_lines, apart)),
        _ => None,
    }
}

/// How the two sides of `alert`, an overlap, meet by their lines: what decides who hears
/// of it, with another machine as between worktrees here.
pub(super) fn meets(alert: &Response) -> Option<Meets> {
    let (paths, same_lines, apart) = lines_of(alert)?;
    Some(Meets::of(paths, same_lines, apart))
}
