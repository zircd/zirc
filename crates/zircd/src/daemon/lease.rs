//! The daemon's part in leases ([`zirc_core::leases`]): it says what this machine's
//! sessions want, release and extend as [`LEASE_KIND`] events in [`LEASES_CHANNEL`], takes
//! in other machines' alike, live and, on joining it, from its history (`super::replay`),
//! tells a session's watch when a lease is theirs, and gives back a session's leases once
//! its watch has been gone a while.

use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use zirc_core::ipc::{Delivery, Response};
use zirc_core::leases::{self, LEASE_KIND, LeaseEvent, Leases, Want};
use zirc_core::paths;
use zirc_core::project::ORG_CHANNEL;
use zirc_proto::LEASES_CHANNEL;
use zirc_proto::{Event, Message};

use super::book::Field;
use super::{Daemon, WATCHER_SESSION, read_saved};
use crate::clock::unix_ms as now_ms;
use crate::procs::Procs;
use crate::{config, room};

/// How long a session's watch may be gone before its leases are given back, for one that
/// watched: as long as a watch takes to be started again, and then some.
pub(super) const WATCH_GONE: Duration = Duration::from_mins(3);

/// How long a session's watch may be gone before it leaves the desk it sits at: long enough
/// to cover the gaps between a session's turns, whatever its tool, so its desk, and what it
/// says meanwhile as the desk, stay its own (the user's choice, 5 Dec 2026: a Codex session
/// left Fixer's desk between turns and its commit drew as a plain session's). Other leases
/// keep [`WATCH_GONE`]: a gone session mustn't hold a build slot this long.
pub(super) const DESK_GONE: Duration = Duration::from_mins(15);

/// How often, at most, a session without a watch is looked at for building ([`Procs::read`]
/// runs `ps`).
pub(super) const BUILDING_EVERY: Duration = Duration::from_secs(10);

/// How long a lease's holder may run nothing heavy under it ([`Procs::heavy_under`]) before
/// it's given back, however busy the machine.
pub(super) const IDLE_FOR: Duration = Duration::from_mins(10);

/// How often, at most, holders are looked at for running nothing.
const IDLE_EVERY: Duration = Duration::from_mins(1);

/// The leases on a device, which runs under the system rather than under whoever holds
/// it, so `ps` can't say whether its holder still uses it: they're never given back for
/// running nothing, only when their time is up or their holder's watch has gone.
const DEVICES: &[&str] = &["simulator", "emulator"];

/// Whether lease `name` is given back once its holder has run nothing heavy for
/// [`IDLE_FOR`]: any but a device's ([`DEVICES`]).
fn released_when_idle(name: &str) -> bool {
    // A role's seat is held while its session's watch lives, busy or not (`super::roles`).
    !DEVICES.contains(&name) && zirc_proto::desk::of_lease(name).is_none()
}

/// The longest a lease's name may be.
const MAX_NAME: usize = 64;

/// What this machine says about leases, and what it's heard.
#[derive(Debug, Default)]
pub(super) struct LeaseState {
    pub(super) leases: Leases,
    /// The requests whose session has been told the lease is theirs.
    told: std::collections::BTreeSet<String>,
    /// The requests said again as their turn started after waiting ([`leases::READ_BACK`]).
    started: std::collections::BTreeSet<String>,
    /// The requests made when their lease was free, held and waited for by nobody: `zirc
    /// lease` says they're the session's, so its watch needn't.
    free_when_asked: std::collections::BTreeSet<String>,
    /// The `zirc lease --wait` still waiting, by lease and session: its process id. While it
    /// runs it says the lease is the session's, so the session's watch needn't.
    waiters: std::collections::BTreeMap<(String, String), u32>,
    /// Since when each session holding or waiting for a lease has had no watch open.
    unwatched: std::collections::BTreeMap<String, Instant>,
    /// The coworker whose desk each session left only as its watch was gone [`DESK_GONE`]:
    /// it sits there again when its watch opens, if nobody sat there meanwhile, and is told
    /// either way (`super::roles`). Kept past [`LeaseState::forget_ended`], which forgets
    /// the sessions that hold nothing, as these do.
    pub(super) left_unwatched: std::collections::BTreeMap<String, String>,
    /// Counts the requests made, to name each apart.
    made: u64,
    /// Requests held back until this machine has room ([`crate::room`]), by lease and
    /// session: how long each would hold it, and why it waits.
    held: std::collections::BTreeMap<(String, String), Holding>,
    /// When the held requests' room was last looked at.
    room_checked: Option<Instant>,
    /// When the waiting commands were last looked at for having ended.
    waiters_checked: Option<Instant>,
    /// Who ran each session's last `zirc lease`, by process id: its agent, say.
    runners: std::collections::BTreeMap<String, u32>,
    /// Whether a session without a watch was building, and when that was last looked at.
    building: std::collections::BTreeMap<String, (Instant, bool)>,
    /// Whether a session without a watch had ended, its agent tool's process gone, and when
    /// that was last looked at.
    ended: std::collections::BTreeMap<String, (Instant, bool)>,
    /// Since when each holding request's runner has run nothing heavy.
    idle: std::collections::BTreeMap<String, Instant>,
    /// When holders were last looked at for running nothing.
    idle_checked: Option<Instant>,
    /// How many times each request has been held longer.
    renewals: std::collections::BTreeMap<String, u32>,
    /// This machine's requests found in #leases's history since it last asked for it
    /// (`super::replay`): what it holds beside them is said again ([`Daemon::say_unread`]).
    pub(super) read_back: std::collections::BTreeSet<String>,
}

impl LeaseState {
    /// Forgets what's kept of requests and sessions that no longer count: all but `mine`,
    /// this machine's requests still holding or waiting, and those held for room. Every
    /// `zirc lease` is a new request, and `tools/bazel` makes one a build: what was kept of
    /// each was never dropped.
    fn forget_ended(&mut self, mine: &[leases::Turn]) {
        let ids: std::collections::BTreeSet<&str> =
            mine.iter().map(|turn| turn.want.id.as_str()).collect();
        self.told.retain(|id| ids.contains(id.as_str()));
        self.started.retain(|id| ids.contains(id.as_str()));
        self.free_when_asked.retain(|id| ids.contains(id.as_str()));
        self.renewals.retain(|id, _| ids.contains(id.as_str()));
        let sessions: std::collections::BTreeSet<&str> = mine
            .iter()
            .map(|turn| turn.want.session.as_str())
            .chain(self.held.keys().map(|(_, session)| session.as_str()))
            .collect();
        self.runners
            .retain(|session, _| sessions.contains(session.as_str()));
        self.building
            .retain(|session, _| sessions.contains(session.as_str()));
        self.unwatched
            .retain(|session, _| sessions.contains(session.as_str()));
        self.waiters
            .retain(|(_, session), _| sessions.contains(session.as_str()));
    }
}

/// A request held back until this machine has room for the lease.
#[derive(Debug, Clone)]
struct Holding {
    seconds: u64,
    why: String,
    /// Since when its session has had no watch open.
    unwatched: Option<Instant>,
}

/// How often the `zirc lease --wait` commands still waiting are looked at for having ended.
const WAITERS_EVERY: Duration = Duration::from_secs(10);

/// How often held requests look again whether the machine has room.
const ROOM_EVERY: Duration = Duration::from_secs(10);

/// Why `session` can't give back lease `name`, with this machine's `mine`: who here holds
/// or waits for it instead, and how to give theirs back. A session that asked with
/// `--session` and gave back without it was told only that it held nothing, and kept its
/// slot for hours (6 Nov 2026).
fn not_yours(mine: &[leases::Turn], name: &str, session: &str, now: u64) -> String {
    let here: Vec<String> = mine
        .iter()
        .filter(|turn| turn.want.name == name)
        .map(|turn| {
            let how = if turn.start <= now {
                "holds it"
            } else {
                "waits for it"
            };
            format!(
                "{} {how} (zirc lease release {name} --session {})",
                turn.want.session, turn.want.session
            )
        })
        .collect();
    if here.is_empty() {
        format!("{session} neither holds nor waits for lease {name}, nor does any session here")
    } else {
        format!(
            "{session} neither holds nor waits for lease {name}; here, {}",
            here.join("; ")
        )
    }
}

impl Daemon {
    /// Takes in the leases saved before zircd last stopped.
    pub(super) fn restore_leases(&mut self) {
        if let Some(leases) = read_saved::<Leases>(&paths::leases(&self.org.state)) {
            self.leases.leases = leases;
        }
    }

    fn save_leases(&self) {
        let json = serde_json::to_string_pretty(&self.leases.leases).expect("leases serialize");
        if let Err(err) = paths::write_private(&paths::leases(&self.org.state), &json) {
            tracing::warn!("couldn't save the leases: {err}");
        }
    }

    /// This machine's nick, while it's in the organisation's channel, where leases are agreed:
    /// they're said in its name.
    pub(super) fn lease_nick(&self) -> Result<String> {
        let Some(client) = &self.client else {
            bail!("not connected to the server: leases are agreed there");
        };
        if !self.joined.contains(LEASES_CHANNEL) {
            bail!(
                "this machine isn't in {LEASES_CHANNEL}, where leases are agreed: it's there \
                 while it watches a repository (zirc repo add)"
            );
        }
        Ok(client.nick().to_owned())
    }

    /// Says `event` in [`LEASES_CHANNEL`], as `session`, and takes it in.
    pub(super) fn say_lease(&mut self, session: &str, event: LeaseEvent, text: String) {
        let data = serde_json::to_value(&event).expect("a lease event serializes");
        self.leases.leases.apply(event);
        self.save_leases();
        self.publish(
            LEASES_CHANNEL,
            session,
            Event::Custom {
                kind: LEASE_KIND.to_owned(),
                data,
                text,
            },
        );
    }

    /// [`zirc_core::ipc::Request::Lease`].
    pub(super) async fn lease(
        &mut self,
        name: &str,
        session: &str,
        seconds: Option<u64>,
        pid: Option<u32>,
        wait: bool,
    ) -> Result<Response> {
        let name = name.trim();
        if name.is_empty() || name.len() > MAX_NAME || name.contains(char::is_whitespace) {
            bail!("a lease's name is one word of at most {MAX_NAME} bytes, such as emulator");
        }
        let me = self.lease_nick()?;
        let now = now_ms();
        let seconds = seconds
            .unwrap_or(leases::DEFAULT_SECONDS)
            .clamp(1, leases::MAX_SECONDS);
        let runner = match pid {
            Some(pid) => Procs::read().await.and_then(|procs| procs.runner_of(pid)),
            None => None,
        };
        if let Some(runner) = runner {
            self.leases.runners.insert(session.to_owned(), runner);
        }
        let key = (name.to_owned(), session.to_owned());
        match pid.filter(|_| wait) {
            Some(pid) => self.leases.waiters.insert(key, pid),
            None => self.leases.waiters.remove(&key),
        };
        match self.leases.leases.turn_of(name, &me, session, now) {
            // Holding it: for `seconds` from now, or while others wait, to the cap.
            Some(turn) if turn.start <= now => self.renew(&me, &turn, seconds, now),
            // Waiting for it already.
            Some(_) => {}
            // Not until this machine has room: asked for then (lease_tick).
            None => {
                if let Some(why) = self.short_of(name).await {
                    let key = (name.to_owned(), session.to_owned());
                    self.leases.held.insert(
                        key,
                        Holding {
                            seconds,
                            why,
                            unwatched: None,
                        },
                    );
                } else {
                    let lease = self.leases.leases.lease(name, now, &me);
                    let free =
                        lease.holders.len() < leases::slots(name) && lease.waiting.is_empty();
                    let id = self.want(&me, name, session, seconds, now);
                    if free {
                        self.leases.free_when_asked.insert(id);
                    }
                }
            }
        }
        Ok(Response::Leases {
            leases: vec![self.with_held(self.leases.leases.lease(name, now, &me))],
        })
    }

    /// Holds `turn`'s lease longer, asked at `now` for `seconds` more ([`leases::renewal`]):
    /// past the cap while others wait, its session asks again behind them.
    pub(super) fn renew(&mut self, me: &str, turn: &leases::Turn, seconds: u64, now: u64) {
        let (name, session) = (&turn.want.name, &turn.want.session);
        let others = self.leases.leases.others_wait(turn, now);
        let (until, capped) = leases::renewal(turn, others, now, seconds);
        let times = self
            .leases
            .renewals
            .entry(turn.want.id.clone())
            .or_default();
        *times += 1;
        tracing::info!(
            "{session} asks again for lease {name}, held {}m so far, renewal {times}{}",
            now.saturating_sub(turn.start) / 60_000,
            if others { ", others waiting" } else { "" },
        );
        if until > turn.end {
            // The request again too: a machine joining reads back [`leases::READ_BACK`] of
            // #leases's history, and a desk held for days was asked for long before that.
            // Said again, it's within the last renewal; heard twice, it changes nothing.
            self.say_held(turn, until);
        }
        if capped && !self.leases.leases.asked_again(turn, now) {
            tracing::info!("{session} has held lease {name} its most in a row: queued again");
            let (name, session) = (name.clone(), session.clone());
            let _ = self.want(me, &name, &session, seconds, now);
        }
    }

    /// Says again that `turn`'s session holds its lease, until `until`: its request as it
    /// was made, then how long it's held, which is all a machine or the office's server
    /// reading #leases back needs to work out the same turn.
    pub(super) fn say_held(&mut self, turn: &leases::Turn, until: u64) {
        let (name, session) = (&turn.want.name, &turn.want.session);
        let text = format!("{session} still holds lease {name}");
        self.say_lease(session, LeaseEvent::Want(turn.want.clone()), text);
        let event = LeaseEvent::Extend {
            id: turn.want.id.clone(),
            until,
        };
        let text = format!("{session} holds lease {name} longer");
        self.say_lease(session, event, text);
    }

    /// Says again each request of this machine's, holding or waiting, that #leases's
    /// history lacks, once it's read back as this machine joins: one made before leases were
    /// said there, or whose history the server lost, is known to this machine alone, from
    /// what it saved, so the office's server, which learns the desks from #leases, showed
    /// every such desk empty after it restarted and woke nobody at it (all four of zirc's,
    /// 1 Dec 2026) until its session left it and took it again.
    pub(super) fn say_unread(&mut self) {
        let read = std::mem::take(&mut self.leases.read_back);
        let Ok(me) = self.lease_nick() else { return };
        let now = now_ms();
        let unread = self.leases.leases.mine(&me, now);
        for turn in unread.iter().filter(|turn| !read.contains(&turn.want.id)) {
            let (name, session) = (&turn.want.name, &turn.want.session);
            tracing::info!("{LEASES_CHANNEL}'s history lacks {session}'s lease {name}: said again");
            if turn.start <= now {
                self.say_held(turn, turn.end);
            } else {
                let text = format!("{session} still wants lease {name}");
                self.say_lease(session, LeaseEvent::Want(turn.want.clone()), text);
            }
        }
    }

    /// Asks the organisation's machines for lease `name` for `session`, for `seconds` once
    /// it's theirs.
    pub(super) fn want(
        &mut self,
        me: &str,
        name: &str,
        session: &str,
        seconds: u64,
        now: u64,
    ) -> String {
        self.leases.made += 1;
        let want = Want {
            id: format!("{me}-{now}-{}", self.leases.made),
            name: name.to_owned(),
            nick: me.to_owned(),
            session: session.to_owned(),
            at: now,
            seconds,
        };
        let text = format!("{session} wants lease {name}");
        let id = want.id.clone();
        self.say_lease(session, LeaseEvent::Want(want), text);
        id
    }

    /// Why this machine hasn't room for lease `name` yet, as its `config.toml` says
    /// (`[leases.<name>]`); `None` when it has, or says nothing about it.
    async fn short_of(&self, name: &str) -> Option<String> {
        let room = self
            .config
            .ask(|settings| config::lease_room(settings, name))?;
        room::short_now(&room).await
    }

    /// `lease` with this machine's requests for it that wait for room.
    fn with_held(&self, mut lease: leases::Lease) -> leases::Lease {
        lease.held = self
            .leases
            .held
            .iter()
            .filter(|((name, _), _)| *name == lease.name)
            .map(|((_, session), holding)| leases::Held {
                session: session.clone(),
                why: holding.why.clone(),
            })
            .collect();
        lease
    }

    /// [`zirc_core::ipc::Request::LeaseRelease`].
    pub(super) fn lease_release(&mut self, name: &str, session: &str) -> Result<Response> {
        let me = self.lease_nick()?;
        let now = now_ms();
        let key = (name.to_owned(), session.to_owned());
        // One still waiting for room was never asked for: nothing to say of it.
        let held = self.leases.held.remove(&key).is_some();
        let mine = self.leases.leases.mine(&me, now);
        if !self.give_back(&mine, name, session, now, "") && !held {
            bail!("{}", not_yours(&mine, name, session, now));
        }
        // A command still waiting for it stops by itself, and says nothing for the watch.
        self.leases.waiters.remove(&key);
        Ok(Response::Leases {
            leases: vec![self.with_held(self.leases.leases.lease(name, now, &me))],
        })
    }

    /// Gives back every request among `mine` that `session` made for lease `name`, holding
    /// or waiting, saying `why` after each: whether there was any. All of them, as a
    /// session that gives a lease back is done with it: a holder past its cap has asked
    /// again behind the others ([`Daemon::renew`]), and giving back the first alone left the
    /// session waiting for a lease it had just been told it gave back.
    fn give_back(
        &mut self,
        mine: &[leases::Turn],
        name: &str,
        session: &str,
        now: u64,
        why: &str,
    ) -> bool {
        let ids: Vec<String> = mine
            .iter()
            .filter(|turn| turn.want.name == name && turn.want.session == session)
            .map(|turn| turn.want.id.clone())
            .collect();
        for id in &ids {
            let event = LeaseEvent::Release {
                id: id.clone(),
                at: now,
            };
            self.say_lease(
                session,
                event,
                format!("{session} released lease {name}{why}"),
            );
        }
        !ids.is_empty()
    }

    /// [`zirc_core::ipc::Request::Leases`].
    pub(super) fn leases(&self) -> Response {
        let me = self.client.as_ref().map_or("", |client| client.nick());
        let now = now_ms();
        let mut leases: Vec<leases::Lease> = self
            .leases
            .leases
            .state(now, me)
            .into_iter()
            .map(|lease| self.with_held(lease))
            .collect();
        // Those only held here, which nobody holds or waits for yet.
        for (name, _) in self.leases.held.keys() {
            if !leases.iter().any(|lease| &lease.name == name) {
                leases.push(self.with_held(self.leases.leases.lease(name, now, me)));
            }
        }
        Response::Leases { leases }
    }

    /// Asks for the held requests whose lease this machine now has room for, at most every
    /// [`ROOM_EVERY`], and drops those whose session's watch has been gone [`WATCH_GONE`].
    async fn ask_held(&mut self, me: &str, watching: &std::collections::BTreeSet<String>) {
        if self.leases.held.is_empty()
            || self
                .leases
                .room_checked
                .is_some_and(|at| self.clock.now().duration_since(at) < ROOM_EVERY)
        {
            return;
        }
        self.leases.room_checked = Some(self.clock.now());
        let now = now_ms();
        let held: Vec<((String, String), Holding)> = self
            .leases
            .held
            .iter()
            .map(|(key, holding)| (key.clone(), holding.clone()))
            .collect();
        let at = self.clock.now();
        for ((name, session), holding) in held {
            let key = (name.clone(), session.clone());
            let unwatched = (!watching.contains(&session) && self.missed.contains_key(&session))
                .then(|| holding.unwatched.unwrap_or(at));
            if unwatched.is_some_and(|since| at.duration_since(since) >= WATCH_GONE)
                || (unwatched.is_some() && self.ended(&session).await)
            {
                self.leases.held.remove(&key);
                continue;
            }
            let Some(why) = self.short_of(&name).await else {
                self.leases.held.remove(&key);
                let _ = self.want(me, &name, &session, holding.seconds, now);
                continue;
            };
            if let Some(it) = self.leases.held.get_mut(&key) {
                it.why = why;
                it.unwatched = unwatched;
            }
        }
    }

    /// Whether a `zirc lease --wait` says `session` that lease `name` is its own, so its
    /// watch needn't wake for that too: one was waiting for it, and was still running when
    /// last looked at ([`Daemon::forget_dead_waiters`]). It isn't asked whether it runs now:
    /// it ends the moment it sees the lease is the session's, which is often just before
    /// this asks, and the watch was then told what the command had just said, with "release
    /// it when you're done" for a lease `tools/bazel` gives back itself.
    /// Codex needs the watch's queued wake: its background command's output or exit alone
    /// doesn't resume the chat, so a waiting command cannot speak for its watch.
    fn waiter_says_it(&mut self, name: &str, session: &str) -> bool {
        let waiting = self
            .leases
            .waiters
            .remove(&(name.to_owned(), session.to_owned()))
            .is_some();
        waiting && self.book.get(Field::Tool, session).as_deref() != Some(zirc_proto::CODEX)
    }

    /// Forgets the `zirc lease --wait` commands that have ended without their lease, as one
    /// interrupted has, looking at most every [`WAITERS_EVERY`]: their sessions' watches are
    /// then told when the lease is theirs, as nothing else will.
    async fn forget_dead_waiters(&mut self) {
        let at = self.clock.now();
        if self.leases.waiters.is_empty()
            || self
                .leases
                .waiters_checked
                .is_some_and(|last| at.duration_since(last) < WAITERS_EVERY)
        {
            return;
        }
        self.leases.waiters_checked = Some(at);
        let waiting: Vec<((String, String), u32)> = self
            .leases
            .waiters
            .iter()
            .map(|(key, pid)| (key.clone(), *pid))
            .collect();
        for (key, pid) in waiting {
            // Only one known to be gone: when the machine can't say, it's taken to run.
            if Procs::alive(pid).await == Some(false) {
                self.leases.waiters.remove(&key);
            }
        }
    }

    /// Whether `response` says a lease is a session's, of a request this machine no longer
    /// holds: news no more by the time a watch would hear it.
    pub(super) fn stale_lease_notice(&self, response: &Response) -> bool {
        let Response::Delivery(delivery) = response else {
            return false;
        };
        let Event::Custom { kind, data, .. } = &delivery.message.event else {
            return false;
        };
        let Some(id) = data.get("id").and_then(serde_json::Value::as_str) else {
            return false;
        };
        let Some(me) = self.client.as_ref().map(|client| client.nick().to_owned()) else {
            return false;
        };
        kind == LEASE_KIND
            && !self
                .leases
                .leases
                .mine(&me, now_ms())
                .iter()
                .any(|turn| turn.want.id == id)
    }

    /// Tells the watch of the session `text` names, in a lease line of zircd's own, which
    /// concerns only whom it names.
    pub(super) fn tell_session(&mut self, text: String, id: Option<&str>) {
        let from = self
            .client
            .as_ref()
            .map(|client| client.nick().to_owned())
            .unwrap_or_default();
        self.tell_watchers(&Response::Delivery(Delivery::new(
            ORG_CHANNEL,
            from,
            Message::new(
                WATCHER_SESSION,
                Event::Custom {
                    kind: LEASE_KIND.to_owned(),
                    // The request it's about, when a release makes it stale (`catch_up`).
                    data: id.map_or(
                        serde_json::Value::Null,
                        |id| serde_json::json!({ "id": id }),
                    ),
                    text,
                },
            ),
        )));
    }

    /// Gives back, telling its session's watch, each lease held here whose
    /// runner has run nothing heavy for [`IDLE_FOR`], or is gone: no device's
    /// ([`DEVICES`]). Looked at every [`IDLE_EVERY`], and only for sessions whose runner is known.
    async fn release_idle(&mut self, mine: &[leases::Turn], now: u64) {
        if self
            .leases
            .idle_checked
            .is_some_and(|at| self.clock.now().duration_since(at) < IDLE_EVERY)
        {
            return;
        }
        let holding: Vec<(leases::Turn, u32)> = mine
            .iter()
            .filter(|turn| turn.start <= now && released_when_idle(&turn.want.name))
            .filter_map(|turn| {
                let runner = *self.leases.runners.get(&turn.want.session)?;
                Some((turn.clone(), runner))
            })
            .collect();
        let ids: std::collections::BTreeSet<&String> =
            holding.iter().map(|(turn, _)| &turn.want.id).collect();
        self.leases.idle.retain(|id, _| ids.contains(id));
        if holding.is_empty() {
            return;
        }
        self.leases.idle_checked = Some(self.clock.now());
        let Some(procs) = Procs::read().await else {
            return;
        };
        for (turn, runner) in holding {
            let id = turn.want.id.clone();
            let running = procs.has(runner);
            // Whatever the load: a busy machine kept holders that had stopped for hours.
            if running && procs.heavy_under(runner).is_some() {
                self.leases.idle.remove(&id);
                continue;
            }
            let at = self.clock.now();
            let since = *self.leases.idle.entry(id.clone()).or_insert(at);
            if running && at.duration_since(since) < IDLE_FOR {
                continue;
            }
            self.leases.idle.remove(&id);
            let (session, name) = (turn.want.session.clone(), turn.want.name.clone());
            let why = if running {
                format!(
                    "nothing has run under it for {} minutes",
                    IDLE_FOR.as_secs() / 60
                )
            } else {
                "what asked for it has stopped".to_owned()
            };
            tracing::info!("{session} holds lease {name} and {why}: giving it back");
            self.give_back(mine, &name, &session, now, &format!(", {why}"));
            self.tell_session(
                format!(
                    "{session}: gave back lease {name}, as {why}; zirc lease {name} --session \
                 {session} to ask again"
                ),
                None,
            );
        }
    }

    /// Takes in what another machine, `from`, said in `channel`, if it's about leases there:
    /// only about its own requests, so no machine can give back or extend another's.
    pub(super) fn lease_heard(&mut self, channel: &str, from: &str, event: &Event) {
        let Event::Custom { kind, data, .. } = event else {
            return;
        };
        if channel != LEASES_CHANNEL || kind != LEASE_KIND {
            return;
        }
        let Ok(event) = serde_json::from_value::<LeaseEvent>(data.clone()) else {
            tracing::debug!("{from} said something about leases zircd can't read");
            return;
        };
        let theirs = match &event {
            LeaseEvent::Want(want) => want.nick == from,
            LeaseEvent::Release { id, .. } | LeaseEvent::Extend { id, .. } => {
                id.starts_with(&format!("{from}-"))
            }
        };
        if !theirs {
            tracing::debug!("{from} spoke for another machine's lease: ignored");
            return;
        }
        self.leases.leases.apply(event);
        self.save_leases();
    }

    /// Whether something heavy (Bazel, a compiler) runs under the process the session last
    /// asked for a lease from: it's building, whatever its watch says. Reads the processes
    /// at most every [`BUILDING_EVERY`], and says what it last found between.
    async fn builds_under(&mut self, session: &str) -> bool {
        let Some(&runner) = self.leases.runners.get(session) else {
            return false;
        };
        if let Some((at, found)) = self.leases.building.get(session)
            && self.clock.now().duration_since(*at) < BUILDING_EVERY
        {
            return *found;
        }
        let found = Procs::read()
            .await
            .is_some_and(|procs| procs.has(runner) && procs.heavy_under(runner).is_some());
        self.leases
            .building
            .insert(session.to_owned(), (self.clock.now(), found));
        found
    }

    /// Whether `session` has ended: the process of the agent tool it ran in, as its watch
    /// said it ([`Field::Pid`]), is gone. A session whose tool said none hasn't, as far as
    /// zircd knows. Reads the processes at most every [`BUILDING_EVERY`], and says what it
    /// last found between.
    async fn ended(&mut self, session: &str) -> bool {
        let Some(pid) = self
            .book
            .get(Field::Pid, session)
            .and_then(|pid| pid.parse::<u32>().ok())
        else {
            return false;
        };
        if let Some((at, found)) = self.leases.ended.get(session)
            && self.clock.now().duration_since(*at) < BUILDING_EVERY
        {
            return *found;
        }
        let found = Procs::read().await.is_some_and(|procs| !procs.has(pid));
        self.leases
            .ended
            .insert(session.to_owned(), (self.clock.now(), found));
        found
    }

    /// Once a second: tells each session here whose turn at a lease has come, and gives back
    /// the leases of sessions whose watch has been gone [`WATCH_GONE`], a desk's
    /// [`DESK_GONE`], or that have ended ([`Self::ended`]), at once.
    pub(super) async fn lease_tick(&mut self) {
        let Some(me) = self.client.as_ref().map(|client| client.nick().to_owned()) else {
            return;
        };
        let now = now_ms();
        let mine = self.leases.leases.mine(&me, now);
        let watching: std::collections::BTreeSet<String> = self
            .watchers
            .iter()
            .filter(|watcher| !watcher.heard.is_closed())
            .filter_map(|watcher| watcher.session.clone())
            .collect();
        self.ask_held(&me, &watching).await;
        self.forget_dead_waiters().await;
        let mut gone = Vec::new();
        for turn in &mine {
            let session = &turn.want.session;
            // A role's seat: `zirc desk take` said so, and one that came second is told apart.
            let role = zirc_proto::desk::of_lease(&turn.want.name).is_some();
            let grace = if role { DESK_GONE } else { WATCH_GONE };
            if watching.contains(session) || !self.missed.contains_key(session) {
                self.leases.unwatched.remove(session);
            } else {
                let at = self.clock.now();
                let since = *self.leases.unwatched.entry(session.clone()).or_insert(at);
                // A session that has ended won't watch again: its desk and leases are free
                // now rather than in three minutes (the user's choice, 4 Dec 2026).
                if self.ended(session).await {
                    gone.push(turn.clone());
                    continue;
                }
                if at.duration_since(since) >= grace {
                    // A holder still building keeps its lease: its watch ended when
                    // something woke it, and the agent starts it again only once its
                    // command returns, which for a 20-minute `bazel test` is long after
                    // WATCH_GONE. Giving the slot away mid-build put five Bazel servers
                    // on a machine whose lease said two (9 Nov).
                    if !(turn.start <= now && self.builds_under(session).await) {
                        gone.push(turn.clone());
                        continue;
                    }
                }
            }
            // A lease free when it was asked for, and the session's once settled, is what
            // `zirc lease` said: telling its watch too woke it for nothing.
            let at_once = self.leases.free_when_asked.contains(&turn.want.id)
                && turn.start <= turn.want.at + leases::SETTLE;
            if turn.start <= now
                && !role
                && self.leases.told.insert(turn.want.id.clone())
                && !at_once
                && !self.waiter_says_it(&turn.want.name, session)
            {
                let minutes = (turn.end.saturating_sub(now) / 60_000).max(1);
                let text = format!(
                    "{session}: lease {} is yours, for {minutes} minutes; zirc lease release {} \
                     --session {session} when you're done",
                    turn.want.name, turn.want.name
                );
                self.tell_session(text, Some(&turn.want.id));
            }
        }
        // A request that waited is said again as its turn starts: a machine joining reads
        // back [`leases::READ_BACK`] of #leases, which a wait and then a turn can outlast.
        let waited: Vec<leases::Turn> = mine
            .iter()
            .filter(|turn| turn.start <= now && turn.start > turn.want.at + leases::SETTLE)
            .filter(|turn| self.leases.started.insert(turn.want.id.clone()))
            .cloned()
            .collect();
        for turn in waited {
            let session = turn.want.session.clone();
            let text = format!("{session} holds lease {} now", turn.want.name);
            self.say_lease(&session, LeaseEvent::Want(turn.want), text);
        }
        for turn in gone {
            let session = turn.want.session.clone();
            let name = turn.want.name.clone();
            tracing::info!("{session}'s watch has been gone a while: giving back lease {name}");
            let event = LeaseEvent::Release {
                id: turn.want.id,
                at: now,
            };
            let text = format!("{session} released lease {name}, its watch gone");
            self.say_lease(&session, event, text);
            self.leases.unwatched.remove(&session);
            if let Some(role) = zirc_proto::desk::of_lease(&name) {
                self.leases
                    .left_unwatched
                    .insert(session.clone(), role.to_owned());
            }
        }
        self.release_idle(&mine, now).await;
        self.roles_tick();
        // Read again: a request held for room may have been asked for since `mine` was.
        let mine = self.leases.leases.mine(&me, now_ms());
        self.leases.forget_ended(&mine);
        if self.leases.leases.prune(now) {
            self.save_leases();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_lease_is_never_given_back_for_running_nothing() {
        assert!(released_when_idle("build"));
        assert!(!released_when_idle("simulator") && !released_when_idle("emulator"));
    }

    #[tokio::test]
    async fn a_waiting_command_speaks_for_the_watch_unless_it_ended_without_its_lease() {
        let home = tempfile::tempdir().unwrap();
        let org = super::super::Org {
            name: "zirc".into(),
            first: true,
            state: home.path().to_owned(),
            several: false,
        };
        let (inputs, _received) = tokio::sync::mpsc::unbounded_channel();
        let mut daemon = Daemon::new(
            home.path().to_owned(),
            org,
            "irc.example".into(),
            None,
            inputs,
        );
        let key = |session: &str| ("build".to_owned(), session.to_owned());
        // One that ended a while ago, as when interrupted, and one still running: this test.
        let mut ended = std::process::Command::new("true").spawn().unwrap();
        let gone = ended.id();
        ended.wait().unwrap();
        daemon.leases.waiters.insert(key("cc-gone"), gone);
        daemon
            .leases
            .waiters
            .insert(key("cc-waits"), std::process::id());
        daemon.forget_dead_waiters().await;
        // The one that ended says nothing, so the watch is told; the other speaks for it,
        // once, though it's not asked again whether it runs.
        assert!(!daemon.waiter_says_it("build", "cc-gone"));
        assert!(daemon.waiter_says_it("build", "cc-waits"));
        assert!(!daemon.waiter_says_it("build", "cc-waits"));
        // Looked at only now and then: one that ends is still taken to run till the next look.
        daemon.leases.waiters.insert(key("cc-late"), gone);
        daemon.forget_dead_waiters().await;
        assert!(daemon.leases.waiters.contains_key(&key("cc-late")));
        daemon.clock.advance(WAITERS_EVERY);
        daemon.forget_dead_waiters().await;
        assert!(!daemon.leases.waiters.contains_key(&key("cc-late")));
    }

    #[test]
    fn giving_a_lease_back_gives_back_every_request_the_session_made_for_it() {
        let home = tempfile::tempdir().unwrap();
        let org = super::super::Org {
            name: "zirc".into(),
            first: true,
            state: home.path().to_owned(),
            several: false,
        };
        let (inputs, _received) = tokio::sync::mpsc::unbounded_channel();
        let mut daemon = Daemon::new(
            home.path().to_owned(),
            org,
            "irc.example".into(),
            None,
            inputs,
        );
        // cc-1 holds it, cc-2 waits, and cc-1 has asked again behind it, as a holder past
        // its cap does; cc-1 waits for another lease too.
        let asked = [
            ("build", "cc-1", 0),
            ("build", "cc-2", 1_000),
            ("build", "cc-1", 2_000),
            ("emulator", "cc-1", 3_000),
        ];
        for (name, session, at) in asked {
            daemon.leases.leases.apply(LeaseEvent::Want(Want {
                id: format!("me-{at}"),
                name: name.into(),
                nick: "me".into(),
                session: session.into(),
                at,
                seconds: 1200,
            }));
        }
        let now = 10_000;
        let mine = daemon.leases.leases.mine("me", now);
        assert_eq!(mine.len(), 4);
        assert!(daemon.give_back(&mine, "build", "cc-1", now, ""));
        let left: Vec<(String, String)> = daemon
            .leases
            .leases
            .mine("me", now)
            .into_iter()
            .map(|turn| (turn.want.name, turn.want.session))
            .collect();
        let are = |name: &str, session: &str| (name.to_owned(), session.to_owned());
        assert_eq!(left, [are("build", "cc-2"), are("emulator", "cc-1")]);
        // Nothing of it left to give back.
        let mine = daemon.leases.leases.mine("me", now);
        assert!(!daemon.give_back(&mine, "build", "cc-1", now, ""));
    }

    #[test]
    fn what_is_kept_of_ended_requests_is_forgotten_and_of_current_ones_kept() {
        let turn = |session: &str| leases::Turn {
            want: Want {
                id: format!("me-{session}"),
                name: "build".into(),
                nick: "me".into(),
                session: session.into(),
                at: 0,
                seconds: 1200,
            },
            start: 0,
            end: 1_200_000,
        };
        let mut state = LeaseState::default();
        for session in ["cc-holds", "cc-ended", "cc-held"] {
            let id = format!("me-{session}");
            state.told.insert(id.clone());
            state.free_when_asked.insert(id.clone());
            state.renewals.insert(id, 2);
            state.runners.insert(session.to_owned(), 7);
            state
                .building
                .insert(session.to_owned(), (Instant::now(), true));
            state.unwatched.insert(session.to_owned(), Instant::now());
            state
                .waiters
                .insert(("build".to_owned(), session.to_owned()), 7);
        }
        // Held for room: no request yet, but its runner is who'll hold the lease.
        state.held.insert(
            ("build".to_owned(), "cc-held".to_owned()),
            Holding {
                seconds: 1200,
                why: "load 52 is over 40".to_owned(),
                unwatched: None,
            },
        );
        state.forget_ended(&[turn("cc-holds")]);
        let ids = |ids: &std::collections::BTreeSet<String>| -> Vec<String> {
            ids.iter().cloned().collect()
        };
        assert_eq!(ids(&state.told), ["me-cc-holds"]);
        assert_eq!(ids(&state.free_when_asked), ["me-cc-holds"]);
        assert_eq!(state.renewals.keys().collect::<Vec<_>>(), ["me-cc-holds"]);
        let kept = ["cc-held", "cc-holds"];
        assert_eq!(state.runners.keys().collect::<Vec<_>>(), kept);
        assert_eq!(state.building.keys().collect::<Vec<_>>(), kept);
        assert_eq!(state.unwatched.keys().collect::<Vec<_>>(), kept);
        let waiting: Vec<&str> = state
            .waiters
            .keys()
            .map(|(_, session)| session.as_str())
            .collect();
        assert_eq!(waiting, kept);
    }

    #[test]
    fn giving_back_another_sessions_lease_says_whose_it_is_and_how() {
        let turn = |session: &str, start: u64| leases::Turn {
            want: Want {
                id: format!("me-{session}"),
                name: "build".into(),
                nick: "me".into(),
                session: session.into(),
                at: 0,
                seconds: 1200,
            },
            start,
            end: 1_200_000,
        };
        assert_eq!(
            not_yours(
                &[turn("cc-1", 0), turn("cc-2", 5_000)],
                "build",
                "mattias",
                1_000
            ),
            "mattias neither holds nor waits for lease build; here, cc-1 holds it (zirc lease \
             release build --session cc-1); cc-2 waits for it (zirc lease release build \
             --session cc-2)"
        );
        assert_eq!(
            not_yours(&[], "build", "mattias", 0),
            "mattias neither holds nor waits for lease build, nor does any session here"
        );
    }
}
