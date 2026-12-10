//! The organisation's coworkers ([`zirc_proto::coworkers`]), each a nick of the server's own
//! that stands for it: listed among the members, written to by anyone, and speaking for
//! whichever session sits at its desk. What a coworker does is its job's, which several may
//! hold, each in its own repository. A coworker is a role to every reader that knows roles
//! ([`Staff::role_of`]), and so "role" below is a coworker as its desk stands.
//!
//! Who they are comes from zirc.dev, whole: a staff ([`Given`], `PUT /v1/staff`). A
//! coworker's repository is set here when a session first sits at its desk ([`Brain::sit`]), and kept when zirc.dev gives none. Who sits at a desk comes
//! from the lease events machines say in the organisation's channel ([`zirc_proto::leases`]),
//! the seat being the lease [`desk::lease`], worked out here as every zircd works it out.
//! When a seat is taken or left, the role's nick says so in the agents' room
//! ([`desk::SeatChange`]), and to whoever's messages waited for the holder.
//!
//! What comes to a role wakes its holder, through the role's nick to the holder's machine
//! ([`desk::Wake`]), whose zircd takes it only from the role's own account for a session
//! holding the role there: a direct message to the role, from a person, or what one of its
//! triggers matches ([`zirc_proto::trigger`]): a state said, words said where it listens, a
//! person's reaction, a landing's paths, a time coming round. Reports wake it too, once a
//! kind's time for each thing reported ([`Brain::reported`]). What comes
//! for a job, by a trigger, a report or a tool's post, wakes one coworker ([`Brain::wake_job`]):
//! of those holding the job in the repository it's about, or anywhere when it's about none,
//! the one at its desk that was woken longest ago; with none at a desk it waits for the first
//! to sit. For a vacant role, what came waits for the next holder, and the person
//! who wrote is answered, alone, with how to fill it ([`desk::Vacant`]). What the holder says
//! as the role ([`desk::Say`]) goes out from the role's nick, as the holder's session.
//!
//! [`Brain`] decides all of it from what's heard, with no connection, so it's tested on its
//! own; [`Host`] keeps the nicks connected and carries out what it says. What's kept, beside
//! Ergo's history ([`KEPT`]): the staff, each role's last holder, what waits for the next
//! one, and when each role's times last came round. Nothing anyone said is logged.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tracing::{info, warn};
use zirc_proto::coworkers::{Given, Staff, takes_from};
use zirc_proto::desk::{
    self, Came, Emptied, Handover, Holder, Say, Seat, SeatChange, Vacant, Wake,
};
use zirc_proto::inbound::Tool;
use zirc_proto::job_report::Subject;
use zirc_proto::leases::{LeaseEvent, Leases};
use zirc_proto::roles::{Address, Definition, Listing, Standing};
use zirc_proto::session::SessionCard;
use zirc_proto::state::State;
use zirc_proto::trigger::{Happened, Trigger, came_round};
use zirc_proto::woke::{By, What, Woke};
use zirc_proto::{Event, Message};

/// The legacy JSON file imported into the desk database once.
pub const KEPT: &str = "zirc-roles.json";

mod store;
mod work;

/// How long after the sidecar starts, and after a role's nick last joined #leases
/// ([`Input::Asked`]), it only listens, in milliseconds, unless it has read the leases back
/// from #leases's history by then ([`Input::LeasesRead`]): until it has, a seat that seems
/// vacant may not be, and no seat is said taken or left. Counted from the start alone, a
/// nick that joined late heard the machines too late: a restart said its held seat left, and
/// it came back ten minutes on (25 Nov 2026).
pub const LISTEN_FIRST: u64 = 90_000;

/// A day, in milliseconds.
const DAY_MS: u64 = 86_400_000;

/// How long the sessions a state names have to take it or say it isn't theirs before a job
/// that wakes on it is woken, in milliseconds: a quarter of an hour (the user's choice, 1 Dec
/// 2026). zirc-core's `broken` hint says the same to them, a copy: change both.
pub const ANSWER_WITHIN: u64 = 15 * 60_000;

/// A state that isn't fine and names who's on it, held back from the jobs that wake on it
/// while those sessions may answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unanswered {
    /// The state as last said, with the sessions still named.
    pub state: State,
    /// The repository it's about, if it's about one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    /// When it was first said naming someone, in unix milliseconds.
    pub since: u64,
}

/// The most messages that wait for a vacant role's next holder: the oldest go first.
pub const MAX_WAITING: usize = 50;

/// Something that came to a role while it was vacant: what wakes its next holder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiting {
    /// What woke it, its role said.
    pub woke: Woke,
    /// Its words: a direct message's, or what woke it.
    pub text: String,
    /// When, unix seconds.
    pub at: u64,
}

/// Something that came while none of the desks it may go to had a session at it: what wakes
/// the first of them to have one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pending {
    /// The job it came for, as kept before desks owned their signals: its holders may take
    /// it where [`Pending::desks`] is empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub job: String,
    /// The desks that may take it, by nick.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub desks: Vec<String>,
    /// The repository it's about, if it's about one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    /// The id of the line that reported it, for a report said in a room: whoever takes it is
    /// said to ([`zirc_proto::job_report::Taken`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    /// What came.
    pub waiting: Waiting,
}

/// What's kept, beside the history.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// Report work survives delivery, session changes and server restarts.
    #[serde(default, skip_serializing)]
    pub work: BTreeMap<String, work::Item>,
    /// The coworkers and jobs, each coworker's repository as zirc.dev gave it or as set here.
    #[serde(default)]
    pub staff: Staff,
    /// Each job's address, as zirc.dev last gave them.
    #[serde(default)]
    pub addresses: Vec<Address>,
    /// Where the office's pages are on zirc.dev, as it last said ([`Given::office`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub office: Option<String>,
    /// What zirc.dev said the staff is at.
    #[serde(default)]
    pub version: String,
    /// The repository set here for each coworker zirc.dev gave none, by coworker: from the
    /// checkout of the session that first sat at its desk.
    #[serde(default)]
    pub sat: BTreeMap<String, String>,
    /// What waits for the first holder of its job to sit, oldest first.
    #[serde(default)]
    pub pending: Vec<Pending>,
    /// When each coworker was last woken, by coworker, in unix milliseconds: of several that
    /// may take what comes for a job, the one woken longest ago does.
    #[serde(default)]
    pub woke_at: BTreeMap<String, u64>,
    /// Each role's holder, as last said, by role.
    #[serde(default)]
    pub held: BTreeMap<String, Holder>,
    /// Each role's holder before, by role.
    #[serde(default)]
    pub last: BTreeMap<String, Holder>,
    /// What waits for each vacant role's next holder, oldest first, by role.
    #[serde(default)]
    pub waiting: BTreeMap<String, Vec<Waiting>>,
    /// The states that name who's on them, not yet answered ([`Brain::stands`]).
    #[serde(default)]
    pub unanswered: Vec<Unanswered>,
    /// When each job's trigger last came round and was dealt with, by job and trigger: as
    /// kept before desks owned their schedules, read into [`Kept::came`] once.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fired: BTreeMap<String, BTreeMap<usize, u64>>,
    /// When each schedule last came round and was dealt with, by the schedule as JSON, the
    /// same for every desk that has it ([`Staff::schedules`]).
    #[serde(default)]
    pub came: BTreeMap<String, u64>,
    /// How many times each role woke on the day it last did, by role: the day (days since
    /// 1970, UTC) and the count.
    #[serde(default)]
    pub woke: BTreeMap<String, (u64, u32)>,
    /// What woke each coworker lately, oldest first, at most [`desk::RECENT`], by
    /// coworker: for the next session to sit at its desk ([`Brain::handover`]).
    #[serde(default)]
    pub recent: BTreeMap<String, Vec<Waiting>>,
    /// What a session at each coworker's desk last said it was doing there, by coworker.
    #[serde(default)]
    pub doing: BTreeMap<String, String>,
    /// What the last session to leave each coworker's desk left for the next, by coworker
    /// ([`desk::HANDOVER`]): kept until a session there takes a task on.
    #[serde(default)]
    pub left: BTreeMap<String, String>,
    /// The coworkers whose hirer was told their desk is empty with work waiting, since a
    /// session last asked for it ([`Brain::tell_hirer`]).
    #[serde(default)]
    pub told: BTreeSet<String>,
    /// The coworkers a session has ever asked for the desk of: one nobody has sat at doesn't
    /// empty.
    #[serde(default)]
    pub seated: BTreeSet<String>,
}

/// Who sent something, as the server's accounts say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sender {
    /// A person.
    Person,
    /// A machine, whose sessions are agents.
    Machine,
    /// An integration, such as CI.
    Integration,
    /// zirc's own, or nobody signed in.
    Other,
}

/// Something heard, that may concern a role.
#[derive(Debug, Clone)]
pub enum Input {
    /// A machine, `from`, said a lease event in #leases ([`zirc_proto::LEASES_CHANNEL`]),
    /// live or as its history keeps it.
    Lease {
        /// The machine.
        from: String,
        /// Whose machine it is, by handle, as the server knows.
        owner: Option<String>,
        /// What it said.
        event: LeaseEvent,
    },
    /// A role's nick joined #leases, whose history is read back next ([`Input::LeasesRead`]).
    Asked,
    /// What #leases's history keeps was read back, each event as an [`Input::Lease`]: the
    /// seats are known, and said from now on.
    LeasesRead,
    /// A machine said what one of its sessions is called.
    Card {
        /// The machine.
        machine: String,
        /// The session's card.
        card: SessionCard,
    },
    /// Something was sent to the role `role`'s nick directly.
    ToRole {
        /// The role.
        role: String,
        /// Who sent it, by nick.
        from: String,
        /// Their account.
        account: String,
        /// Who they are.
        sender: Sender,
        /// Its id on the server.
        id: Option<String>,
        /// What it carries, if it's one of zirc's.
        message: Option<Message>,
        /// Its text.
        text: String,
    },
    /// Something was said in a channel the roles listen in.
    Said {
        /// The channel.
        channel: String,
        /// Who said it, by nick.
        from: String,
        /// Who they are.
        sender: Sender,
        /// Its id on the server.
        id: Option<String>,
        /// What it carries, if it's one of zirc's.
        message: Option<Message>,
        /// Its text.
        text: String,
    },
    /// Someone joined `#ops`, where reports are said ([`zirc_proto::state::CHANNEL`]):
    /// which desk took each report lately is said again to them ([`Brain::taken`]).
    Joined {
        /// Who, by nick.
        nick: String,
    },
    /// A person reacted to a message in a channel the roles listen in.
    Reacted {
        /// The channel.
        channel: String,
        /// Who, by nick.
        from: String,
        /// The reaction.
        reaction: String,
        /// The message's id.
        id: String,
    },
}

/// What a role's nick does.
#[derive(Debug, Clone, PartialEq)]
pub struct Out {
    /// The role whose nick says it.
    pub role: String,
    /// To whom: a nick, or a channel.
    pub to: String,
    /// What it says.
    pub message: Message,
}

/// What the host has the roles' nicks do, in the order it's to be done: a person's app takes
/// a message from a desk's nick as its thinking done, so the thinking a session shows as the
/// desk goes the same way as what it says, never ahead of a line said before it.
#[derive(Debug, Clone, PartialEq)]
pub enum Said {
    /// What the nicks say.
    Outs(Vec<Out>),
    /// Role `role`'s nick shows `to` it's thinking, or has stopped: `state` is `+typing`'s.
    Thinking {
        /// The role.
        role: String,
        /// A person's nick, or a room.
        to: String,
        /// `active` or `done`.
        state: String,
    },
    /// The desks changed: one of their nicks says so in the agents' room, for every app to
    /// read the office again ([`zirc_proto::coworkers::CHANGED_KIND`]), once one is connected.
    DesksChanged,
}

#[cfg(test)]
impl Said {
    /// What the nicks say, if it's that.
    pub(crate) fn outs(self) -> Vec<Out> {
        match self {
            Self::Outs(outs) => outs,
            Self::Thinking { .. } | Self::DesksChanged => Vec::new(),
        }
    }
}

/// Every decision about roles, from what's heard.
#[derive(Debug, Default)]
pub struct Brain {
    kept: Kept,
    /// Every coworker as the role it amounts to ([`Staff::desks`]).
    roles: Vec<Definition>,
    leases: Leases,
    /// Whose each machine is, by machine, as heard with its lease events.
    owners: BTreeMap<String, String>,
    /// What each machine said its sessions are called, by machine and session.
    cards: BTreeMap<(String, String), SessionCard>,
    /// When it started, or a nick last joined #leases, in unix milliseconds: until
    /// [`LISTEN_FIRST`] after, seats are learnt, never said, unless `read` says otherwise.
    listens_from: u64,
    /// Whether #leases's history was read back since `listens_from`.
    read: bool,
    /// When each thing reported last woke its job's holder, or was left waiting for one, by
    /// its id, in unix seconds: what [`Brain::reported`] wakes once for. Not kept: the
    /// wakes are in the organisation's history, which [`crate::reports`] reads it from on
    /// start ([`Brain::woke_about`]).
    woken: BTreeMap<String, u64>,
    /// Which desk took each report said in a room lately, with when, in unix milliseconds,
    /// newest last: said again to whoever joins `#ops` ([`Input::Joined`]). Not kept: a
    /// restart forgets it, and an app then guesses ([`Staff::on_report`]).
    taken: Vec<(zirc_proto::job_report::Taken, u64)>,
    /// When the takings were last said again to each nick that joined, in unix milliseconds:
    /// every role's nick hears the same join.
    told_joined: BTreeMap<String, u64>,
    /// Whether what's kept changed since it was last written.
    changed: bool,
    /// Outputs wait until their state has committed successfully.
    unsaved_outs: Vec<Out>,
}

impl Brain {
    /// A brain that starts at `now` (unix milliseconds) from what was `kept`.
    #[must_use]
    pub fn new(mut kept: Kept, now: u64) -> Self {
        // The version says what zirc.dev gave, never what this binary kept of it: a sidecar
        // from before `Staff::former` dropped the handles yet kept their staff's version, and
        // the one after it was never given them (lisa and tess, 6 Dec 2026). So a start
        // forgets it, and zirc.dev's next sweep gives the staff again, whole.
        kept.version.clear();
        for (job, fired) in std::mem::take(&mut kept.fired) {
            let Some(job) = kept.staff.job(&job) else {
                continue;
            };
            for (i, at) in fired {
                if let Some(trigger) = job.triggers.get(i) {
                    let at = kept
                        .came
                        .get(&schedule_key(trigger))
                        .map_or(at, |was| at.max(*was));
                    kept.came.insert(schedule_key(trigger), at);
                }
            }
        }
        Self {
            roles: kept.staff.desks(),
            kept,
            listens_from: now,
            ..Self::default()
        }
    }

    /// What's kept now, if it changed since this was last asked.
    pub fn take_kept(&mut self) -> Option<Kept> {
        std::mem::take(&mut self.changed).then(|| self.kept.clone())
    }

    /// Every coworker as the role it amounts to.
    #[must_use]
    pub fn roles(&self) -> &[Definition] {
        &self.roles
    }

    /// The staff, each coworker's repository as it's known here.
    #[must_use]
    pub fn staff(&self) -> &Staff {
        &self.kept.staff
    }

    /// The role coworker `name` amounts to.
    fn role(&self, name: &str) -> Option<&Definition> {
        self.roles.iter().find(|role| role.name == name)
    }

    /// The signing secrets of job `job`'s address, by tool, when `secret` opens it; `None`
    /// when it doesn't, or the job has no address.
    #[must_use]
    pub fn opened(
        &self,
        job: &str,
        secret: &str,
    ) -> Option<BTreeMap<zirc_proto::inbound::Tool, String>> {
        self.kept
            .addresses
            .iter()
            .find(|address| address.role == job && address.opens(secret))
            .map(|address| address.signing.clone())
    }

    /// Takes zirc.dev's word for the staff, if it keeps every rule. A coworker it gives no
    /// repository keeps the one set here ([`Brain::sit`]). What waited and can now be taken
    /// is said.
    ///
    /// # Errors
    ///
    /// Why it doesn't.
    pub fn set_staff(&mut self, given: Given, now: u64) -> Result<Vec<Out>, String> {
        given.check()?;
        // A schedule added or changed says what to do; one set before it was asked keeps on.
        given.staff.check_change(Some(&self.kept.staff))?;
        let Given {
            mut staff,
            addresses,
            office,
            version,
        } = given;
        // zirc.dev's word for a repository is the one; where it says none, what a session
        // sitting there set.
        self.kept.sat.retain(|name, _| {
            staff
                .coworker(name)
                .is_some_and(|coworker| coworker.repository.is_none())
        });
        for coworker in &mut staff.coworkers {
            if coworker.repository.is_none() {
                coworker.repository = self.kept.sat.get(&coworker.name).cloned();
            }
        }
        let names: BTreeSet<&str> = staff.coworkers.iter().map(|c| c.name.as_str()).collect();
        let jobs: BTreeSet<&str> = staff.jobs.iter().map(|job| job.name.as_str()).collect();
        let schedules: BTreeSet<String> = staff
            .schedules()
            .into_iter()
            .map(|(trigger, _)| schedule_key(trigger))
            .collect();
        self.kept
            .held
            .retain(|name, _| names.contains(name.as_str()));
        self.kept
            .waiting
            .retain(|name, _| names.contains(name.as_str()));
        self.kept
            .woke_at
            .retain(|name, _| names.contains(name.as_str()));
        self.kept.came.retain(|key, _| schedules.contains(key));
        self.kept.pending.retain(|pending| {
            pending
                .desks
                .iter()
                .any(|desk| names.contains(desk.as_str()))
                || (pending.desks.is_empty() && jobs.contains(pending.job.as_str()))
        });
        self.kept.staff = staff;
        self.kept.addresses = addresses;
        self.kept.office = office;
        self.kept.version = version;
        self.derive();
        Ok(self.deliver_pending(now))
    }

    /// Sits a session at coworker `name`'s desk for the first time, in a checkout of
    /// `repository`: the coworker's from now on, if it had none. Answers the role it amounts
    /// to now, and what waited for it that it can now take.
    ///
    /// # Errors
    ///
    /// When there's no such coworker, or it works in another repository, in words for the
    /// session.
    pub fn sit(
        &mut self,
        name: &str,
        repository: &str,
        now: u64,
    ) -> Result<(Definition, Vec<Out>), String> {
        let repository = repository.trim();
        let Some(coworker) = self
            .kept
            .staff
            .coworkers
            .iter_mut()
            .find(|coworker| coworker.name == name)
        else {
            return Err(format!("there's no desk named {name}"));
        };
        if repository.is_empty() {
            return Err("a desk's repository has a name".to_owned());
        }
        match coworker.repository.as_deref() {
            Some(theirs) if theirs == repository => {}
            Some(theirs) => return Err(zirc_proto::coworkers::works_elsewhere(name, theirs)),
            None => {
                coworker.repository = Some(repository.to_owned());
                self.kept.sat.insert(name.to_owned(), repository.to_owned());
                self.derive();
            }
        }
        let outs = self.deliver_pending(now);
        let role = self
            .role(name)
            .cloned()
            .ok_or_else(|| format!("there's no desk named {name}"))?;
        Ok((role, outs))
    }

    /// Works out again what follows from the staff, which changed: the roles it amounts to.
    fn derive(&mut self) {
        self.roles = self.kept.staff.desks();
        self.changed = true;
    }

    /// Who holds `role` at `now` (unix milliseconds), as the lease events say.
    /// The tool a machine's session says it runs in, from any of its messages, kept on its
    /// card: a seat says whose session sits there and in which tool, `Henrik's Claude Code`
    /// (`RoleSeatShown::sitting`), though a session may never send a card of its own.
    /// Only for a session that has a card already or sits at a desk now, so the cards don't
    /// grow with every session that ever speaks.
    fn learn_tool(&mut self, machine: &str, message: Option<&zirc_proto::Message>, now: u64) {
        let Some(message) = message else { return };
        let Some(tool) = message.tool.as_ref() else {
            return;
        };
        let key = (machine.to_owned(), message.session.clone());
        if !self.cards.contains_key(&key) && !self.sits_at_a_desk(machine, &message.session, now) {
            return;
        }
        let card = self.cards.entry(key).or_insert_with(|| SessionCard {
            session: message.session.clone(),
            name: message.name.clone(),
            title: None,
            tool: None,
        });
        if card.tool.is_none() {
            card.tool = Some(tool.clone());
        }
    }

    /// Whether `machine`'s session `session` holds a desk at `now`.
    fn sits_at_a_desk(&self, machine: &str, session: &str, now: u64) -> bool {
        self.roles.iter().any(|role| {
            self.leases
                .lease(&desk::lease(&role.name), now, "")
                .holders
                .iter()
                .any(|held| held.nick == machine && held.session == session)
        })
    }

    /// Whether `machine`'s `session` sits at role `role`'s desk at `now`.
    fn holds(&self, role: &str, machine: &str, session: &str, now: u64) -> bool {
        self.holder(role, now).is_some_and(|holder| {
            holder.machine.eq_ignore_ascii_case(machine) && holder.session.session == session
        })
    }

    fn holder(&self, role: &str, now: u64) -> Option<Holder> {
        let name = desk::lease(role);
        let lease = self.leases.lease(&name, now, "");
        let held = lease.holders.into_iter().next()?;
        let turn = self.leases.turn_of(&name, &held.nick, &held.session, now)?;
        let card = self
            .cards
            .get(&(held.nick.clone(), held.session.clone()))
            .cloned()
            .unwrap_or_else(|| SessionCard {
                session: held.session.clone(),
                name: None,
                title: None,
                tool: None,
            });
        Some(Holder {
            machine: held.nick,
            since: turn.start / 1000,
            session: card,
        })
    }

    /// How every role stands at `now`.
    #[must_use]
    pub fn standing(&self, now: u64) -> Standing {
        Standing {
            // Never the addresses' digests: what it answers reaches members and machines.
            listing: Listing {
                roles: self.roles.clone(),
                addresses: Vec::new(),
                version: self.kept.version.clone(),
            },
            seats: self.roles.iter().map(|role| self.seat(role, now)).collect(),
            staff: self.kept.staff.clone(),
        }
    }

    fn seat(&self, role: &Definition, now: u64) -> Seat {
        Seat {
            role: role.name.clone(),
            repository: role.repository.clone(),
            holder: self.holder(&role.name, now),
            last: self.kept.last.get(&role.name).cloned(),
            waiting: self.waiting_for(&role.name),
            wakes_on: role.wakes_on(),
            woke_today: self
                .kept
                .woke
                .get(&role.name)
                .filter(|(day, _)| *day == now / DAY_MS)
                .map_or(0, |(_, count)| *count),
        }
    }

    /// What `input`, heard at `now` (unix milliseconds), has the roles' nicks say.
    pub fn heard(&mut self, input: Input, now: u64) -> Vec<Out> {
        match input {
            Input::Lease { from, owner, event } => {
                if let Some(owner) = owner {
                    self.owners.insert(from.to_lowercase(), owner);
                }
                let theirs = match &event {
                    LeaseEvent::Want(want) => want.nick.eq_ignore_ascii_case(&from),
                    LeaseEvent::Release { id, .. } | LeaseEvent::Extend { id, .. } => {
                        id.starts_with(&format!("{from}-"))
                    }
                };
                if theirs {
                    // A session asking for a desk sits there, as far as telling its hirer
                    // goes, at once: seats are said only after listening first.
                    if let LeaseEvent::Want(want) = &event
                        && let Some(desk) = desk::of_lease(&want.name)
                    {
                        let new = self.kept.seated.insert(desk.to_owned());
                        let untold = self.kept.told.remove(desk);
                        self.changed |= new || untold;
                    }
                    self.leases.apply(event);
                }
                self.seats_moved(now)
            }
            Input::Joined { nick } => self.taken_to(&nick, now),
            Input::Asked => {
                self.listens_from = self.listens_from.max(now);
                self.read = false;
                Vec::new()
            }
            Input::LeasesRead => {
                self.read = true;
                self.seats_moved(now)
            }
            Input::Card { machine, card } => {
                self.cards.insert((machine, card.session.clone()), card);
                Vec::new()
            }
            Input::ToRole {
                role,
                from,
                account,
                sender,
                id,
                message,
                text,
            } => self.came_to(&role, (&from, &account, sender), id, message, text, now),
            Input::Said {
                channel,
                from,
                sender,
                id,
                message,
                text,
            } => {
                if sender == Sender::Machine {
                    self.learn_tool(&from, message.as_ref(), now);
                }
                self.said(&channel, &from, sender, id, message.as_ref(), &text, now)
            }
            Input::Reacted {
                channel,
                from,
                reaction,
                id,
            } => {
                let woke = Woke {
                    from: Some(from),
                    channel: Some(channel),
                    line: Some(id),
                    ..Woke::new(What::Reacted, By::Person)
                };
                self.triggered(
                    &Happened::Reaction {
                        reaction: &reaction,
                    },
                    &woke,
                    None,
                    now,
                )
            }
        }
    }

    /// What a role's nick says as time passes, at `now`: a seat taken or left once heard
    /// settled, a state nobody it names answered, and each trigger whose time came round.
    pub fn tick(&mut self, now: u64) -> Vec<Out> {
        let mut outs = self.seats_moved(now);
        // A state nobody it names answered in time: the jobs that wake on it, now.
        let (late, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.kept.unanswered)
            .into_iter()
            .partition(|u| u.since + ANSWER_WITHIN <= now);
        self.kept.unanswered = waiting;
        self.changed |= !late.is_empty();
        for u in late {
            outs.extend(self.state_wakes(&u.state, u.repository.as_deref(), now));
        }
        let seconds = now / 1000;
        let schedules: Vec<(Trigger, Vec<String>)> = self
            .kept
            .staff
            .schedules()
            .into_iter()
            .map(|(trigger, desks)| (trigger.clone(), names_of(&desks)))
            .collect();
        for (trigger, desks) in schedules {
            let Some(schedule) = trigger.schedule().ok().flatten() else {
                continue;
            };
            let key = schedule_key(&trigger);
            let Some((at, act)) = came_round(schedule, self.kept.came.get(&key).copied(), seconds)
            else {
                continue;
            };
            self.kept.came.insert(key, at);
            self.changed = true;
            if act {
                let woke = Woke::new(What::Other, By::Zirc);
                // A time is about no repository: any desk that has it takes it.
                outs.extend(self.wake_one(&desks, None, woke, &trigger.told(), now));
            }
        }
        outs
    }

    /// When the next trigger's time comes round after `now` (unix milliseconds), in unix
    /// milliseconds, or a settled seat may need saying: whoever runs the brain ticks then.
    #[must_use]
    pub fn next_due(&self, now: u64) -> u64 {
        let seconds = now / 1000;
        self.kept
            .staff
            .schedules()
            .into_iter()
            .filter_map(|(trigger, _)| trigger.schedule().ok().flatten())
            .map(|schedule| schedule.next(seconds) * 1000)
            .chain(self.kept.unanswered.iter().map(|u| u.since + ANSWER_WITHIN))
            .chain([now + zirc_proto::leases::SETTLE])
            .min()
            .unwrap_or(now + zirc_proto::leases::SETTLE)
    }

    /// Counts a wake of coworker `name` at `now`.
    fn count(&mut self, name: &str, now: u64) {
        let today = now / DAY_MS;
        let count = self.kept.woke.entry(name.to_owned()).or_insert((today, 0));
        if count.0 != today {
            *count = (today, 0);
        }
        count.1 = count.1.saturating_add(1);
        self.kept.woke_at.insert(name.to_owned(), now);
        self.changed = true;
    }

    /// How many things wait for coworker `name`: messages to it, and what came for a job it
    /// may take.
    fn waiting_for(&self, name: &str) -> u32 {
        u32::try_from(
            self.kept.waiting.get(name).map_or(0, Vec::len)
                + self
                    .kept
                    .pending
                    .iter()
                    .filter(|pending| {
                        self.may_take(name, pending)
                            && pending
                                .waiting
                                .woke
                                .report
                                .as_ref()
                                .is_none_or(|r| !self.kept.work.contains_key(&r.id))
                    })
                    .count()
                + self
                    .kept
                    .work
                    .values()
                    .filter(|item| {
                        item.status != zirc_proto::incident::WorkStatus::Done
                            && item.holder.is_none()
                            && item.desk.as_ref().map_or_else(
                                || self.may_take(name, &item.pending),
                                |desk| desk == name,
                            )
                    })
                    .count(),
        )
        .unwrap_or(u32::MAX)
    }

    /// The direct message from coworker `name` telling whoever hired it, at `now`, that its
    /// desk is empty with work waiting, once per emptying (the user's choice, 27 Nov 2026):
    /// when a session has left it and something waits. None while a session sits there, for
    /// a desk nobody has sat at, when nothing waits, when told already since a session last
    /// asked for it, or when nobody's said to have hired it.
    fn tell_hirer(&mut self, name: &str, now: u64) -> Option<Out> {
        if !self.kept.seated.contains(name)
            || self.kept.told.contains(name)
            || self.holder(name, now).is_some()
            || self.waiting_for(name) == 0
        {
            return None;
        }
        let waiting = self.waiting_for(name);
        self.kept.told.insert(name.to_owned());
        self.changed = true;
        let hirer = self.kept.staff.coworker(name)?.added_by.clone()?;
        let emptied = Emptied {
            coworker: name.to_owned(),
            waiting,
        };
        Some(Out {
            role: name.to_owned(),
            to: hirer,
            message: Message::new(name, emptied.event()),
        })
    }

    /// Keeps that `woke` and `text` woke coworker `name` at `at` (unix seconds), for the next
    /// session to sit at its desk.
    fn remember(&mut self, name: &str, woke: &Woke, text: &str, at: u64) {
        let recent = self.kept.recent.entry(name.to_owned()).or_default();
        recent.push(Waiting {
            woke: woke.clone(),
            text: text.to_owned(),
            at,
        });
        if recent.len() > desk::RECENT {
            recent.remove(0);
        }
        self.changed = true;
    }

    /// What coworker `name`'s desk hands the next session to sit there: what a session there
    /// was doing, what woke the coworker lately and what waits for it. `None` when
    /// there's no such coworker.
    #[must_use]
    pub fn handover(&self, name: &str) -> Option<Handover> {
        let role = self.role(name)?;
        let came = |waited: &Waiting| Came {
            woke: waited.woke.clone(),
            text: waited.text.clone(),
            at: waited.at,
        };
        let mut waiting: Vec<Came> = self
            .kept
            .waiting
            .get(&role.name)
            .into_iter()
            .flatten()
            .chain(
                self.kept
                    .pending
                    .iter()
                    .filter(|pending| self.may_take(&role.name, pending))
                    .map(|pending| &pending.waiting),
            )
            .map(came)
            .collect();
        waiting.retain(|came| {
            came.woke
                .report
                .as_ref()
                .is_none_or(|r| !self.kept.work.contains_key(&r.id))
        });
        waiting.extend(
            self.kept
                .work
                .values()
                .filter(|item| {
                    item.status != zirc_proto::incident::WorkStatus::Done
                        && item.desk.as_ref().map_or_else(
                            || self.may_take(&role.name, &item.pending),
                            |desk| desk == &role.name,
                        )
                })
                .map(|item| Came {
                    woke: item.pending.waiting.woke.clone(),
                    text: item.told(),
                    at: item.pending.waiting.at,
                }),
        );
        Some(Handover {
            coworker: role.name.clone(),
            left: self.kept.left.get(&role.name).cloned(),
            doing: self.kept.doing.get(&role.name).cloned(),
            recent: self
                .kept
                .recent
                .get(&role.name)
                .into_iter()
                .flatten()
                .map(came)
                .collect(),
            waiting,
        })
    }

    /// Keeps what `message`, said by a machine, says a session at a coworker's desk is doing
    /// there: its `taking:`, `done:` or `dropped:`, or its intent, said as the coworker
    /// ([`Message::desk`]); or what it left for the next session there, its `handover:`,
    /// which a session there taking a task on has read.
    fn note_doing(&mut self, message: &Message) {
        let Some(desk) = message.desk.as_deref() else {
            return;
        };
        let Some(name) = self.role(desk).map(|role| role.name.clone()) else {
            return;
        };
        if let Event::Text { body } = &message.event
            && let Some(note) = desk::handed_over(body)
        {
            let note = zirc_proto::clip_line(note, desk::MAX_NOTE);
            if !note.is_empty() {
                self.kept.left.insert(name, note);
                self.changed = true;
            }
            return;
        }
        if matches!(&message.event, Event::Intent { .. })
            || matches!(&message.event, Event::Text { body } if zirc_proto::says_taking(body))
        {
            self.changed |= self.kept.left.remove(&name).is_some();
        }
        let doing = match &message.event {
            Event::Intent { summary, .. } => summary,
            Event::Text { body }
                if zirc_proto::says_taking(body) || zirc_proto::says_finished(body) =>
            {
                body
            }
            _ => return,
        };
        let doing = zirc_proto::clip_line(doing, zirc_proto::session::MAX_TITLE);
        if !doing.is_empty() {
            self.kept.doing.insert(name, doing);
            self.changed = true;
        }
    }

    /// Wakes the session at coworker `role`'s desk with `woke` and `text`, or keeps it for
    /// the next one: what a direct message does.
    pub fn wake(&mut self, role: &str, woke: Woke, text: &str, now: u64) -> Vec<Out> {
        let Some(definition) = self.role(role) else {
            return Vec::new();
        };
        let role = definition.name.clone();
        let woke = Woke {
            role: Some(role.clone()),
            ..woke
        };
        self.count(&role, now);
        if let Some(holder) = self.holder(&role, now) {
            self.remember(&role, &woke, text, now / 1000);
            return vec![wake_out(&role, &holder, woke, text, now / 1000)];
        }
        let waiting = self.kept.waiting.entry(role.clone()).or_default();
        waiting.push(Waiting {
            woke,
            text: text.to_owned(),
            at: now / 1000,
        });
        if waiting.len() > MAX_WAITING {
            waiting.remove(0);
        }
        self.changed = true;
        self.tell_hirer(&role, now).into_iter().collect()
    }

    /// Of `desks`, the one that takes what comes about `repository` at `now`, with the
    /// session at it: the least busy of those with a session at their desks (the user's
    /// choice, 3 Dec 2026: signals may overlap, and each thing wakes one desk on it, round
    /// robin), one working in `repository` before others, then the one woken longest ago, the
    /// first added of those never woken.
    fn taker(
        &self,
        desks: &[String],
        repository: Option<&str>,
        now: u64,
    ) -> Option<(String, Holder)> {
        desks
            .iter()
            .filter_map(|name| Some((name.clone(), self.holder(name, now)?)))
            .min_by_key(|(name, _)| {
                let elsewhere = repository.is_some()
                    && self
                        .kept
                        .staff
                        .coworker(name)
                        .is_none_or(|desk| desk.repository.as_deref() != repository);
                (elsewhere, self.kept.woke_at.get(name).copied().unwrap_or(0))
            })
    }

    /// The desks `pending` may go to: those it names, or, kept before desks owned their
    /// signals, its job's holders.
    fn desks_of(&self, pending: &Pending) -> Vec<String> {
        if pending.desks.is_empty() {
            names_of(&self.kept.staff.holders(&pending.job).collect::<Vec<_>>())
        } else {
            pending.desks.clone()
        }
    }

    /// Whether coworker `name` may take `pending`.
    fn may_take(&self, name: &str, pending: &Pending) -> bool {
        self.desks_of(pending).iter().any(|desk| desk == name)
    }

    /// Wakes one of `desks` with `woke` and `text`, which is about `repository` or about none
    /// ([`Brain::taker`]); with none of them at a desk, keeps it for the first to have a session:
    /// what a trigger, a report or a tool's post does. Nothing with no desk to go to.
    pub fn wake_one(
        &mut self,
        desks: &[String],
        repository: Option<&str>,
        woke: Woke,
        text: &str,
        now: u64,
    ) -> Vec<Out> {
        self.wake_one_for(desks, (repository, None), woke, text, now)
    }

    /// [`Brain::wake_one`], for what the line `line` reported, when it's one said in a room:
    /// whichever desk takes it is said live there to have ([`Brain::took`]).
    fn wake_one_for(
        &mut self,
        desks: &[String],
        (repository, line): (Option<&str>, Option<&str>),
        woke: Woke,
        text: &str,
        now: u64,
    ) -> Vec<Out> {
        if desks.is_empty() {
            return Vec::new();
        }
        if let Some(report) = &woke.report
            && let Some(item) = self.kept.work.get(&report.id)
            && item.status != zirc_proto::incident::WorkStatus::Done
            && item
                .pending
                .waiting
                .woke
                .report
                .as_ref()
                .is_some_and(|old| old.report == report.report)
        {
            return Vec::new();
        }
        self.keep_work(Pending {
            job: String::new(),
            desks: desks.to_vec(),
            repository: repository.map(str::to_owned),
            line: line.map(str::to_owned),
            waiting: Waiting {
                woke: woke.clone(),
                text: text.to_owned(),
                at: now / 1000,
            },
        });
        if let Some((name, holder)) = self.taker(desks, repository, now) {
            self.count(&name, now);
            let woke = Woke {
                role: Some(name.clone()),
                ..woke
            };
            self.work_delivered(&name, &holder, &woke);
            self.remember(&name, &woke, text, now / 1000);
            let took = self.took(&name, &woke, line, now);
            return std::iter::once(wake_out(&name, &holder, woke, text, now / 1000))
                .chain(took)
                .collect();
        }
        self.kept.pending.push(Pending {
            job: String::new(),
            desks: desks.to_vec(),
            repository: repository.map(str::to_owned),
            line: line.map(str::to_owned),
            waiting: Waiting {
                woke,
                text: text.to_owned(),
                at: now / 1000,
            },
        });
        let same = |pending: &Pending| pending.desks == desks;
        if self.kept.pending.iter().filter(|p| same(p)).count() > MAX_WAITING
            && let Some(oldest) = self.kept.pending.iter().position(same)
        {
            self.kept.pending.remove(oldest);
        }
        self.changed = true;
        desks
            .iter()
            .filter_map(|name| self.tell_hirer(name, now))
            .collect()
    }

    /// Wakes whoever can now take what waited: said when a session sits, and when the staff
    /// or a coworker's repository changes.
    fn deliver_pending(&mut self, now: u64) -> Vec<Out> {
        let mut outs = Vec::new();
        for pending in std::mem::take(&mut self.kept.pending) {
            let desks = self.desks_of(&pending);
            let Some((name, holder)) = self.taker(&desks, pending.repository.as_deref(), now)
            else {
                self.kept.pending.push(pending);
                continue;
            };
            if let Some(report) = &pending.waiting.woke.report {
                if self
                    .kept
                    .work
                    .get(&report.id)
                    .is_some_and(|item| item.status == zirc_proto::incident::WorkStatus::Done)
                {
                    continue;
                }
                if !self.kept.work.contains_key(&report.id) {
                    self.keep_work(pending.clone());
                }
            }
            self.count(&name, now);
            let woke = Woke {
                role: Some(name.clone()),
                ..pending.waiting.woke
            };
            self.work_delivered(&name, &holder, &woke);
            self.remember(&name, &woke, &pending.waiting.text, pending.waiting.at);
            let took = self.took(&name, &woke, pending.line.as_deref(), now);
            outs.push(wake_out(
                &name,
                &holder,
                woke,
                &pending.waiting.text,
                pending.waiting.at,
            ));
            outs.extend(took);
        }
        outs
    }

    /// How long which desk took a report is said again to whoever joins, in milliseconds: a
    /// day, as an app reads that far back.
    const TAKEN_FOR: u64 = DAY_MS;

    /// The most takings kept to say again.
    const TAKEN_MOST: usize = 200;

    /// That desk `name` took what `woke` was about, said live where its line `line` was
    /// (`#ops`), at `now`: none for a wake that's about no report, or about one said in no
    /// room. Kept to say again to whoever joins ([`Brain::taken_to`]).
    fn took(&mut self, name: &str, woke: &Woke, line: Option<&str>, now: u64) -> Option<Out> {
        let taken = zirc_proto::job_report::Taken {
            line: line?.to_owned(),
            report: woke.report.as_ref()?.id.clone(),
            desk: name.to_owned(),
        };
        self.taken
            .retain(|(was, at)| was.line != taken.line && now < at + Self::TAKEN_FOR);
        self.taken.push((taken.clone(), now));
        if self.taken.len() > Self::TAKEN_MOST {
            self.taken.remove(0);
        }
        Some(taken_out(&taken, zirc_proto::state::CHANNEL))
    }

    /// Which desk took each report lately, said again to `nick`, who joined `#ops`, at `now`:
    /// once however many of the roles' nicks heard it join.
    fn taken_to(&mut self, nick: &str, now: u64) -> Vec<Out> {
        let nick = nick.to_lowercase();
        if self
            .told_joined
            .get(&nick)
            .is_some_and(|at| now < at + zirc_proto::leases::SETTLE)
        {
            return Vec::new();
        }
        self.told_joined
            .retain(|_, at| now < *at + zirc_proto::leases::SETTLE);
        self.told_joined.insert(nick.clone(), now);
        self.taken
            .iter()
            .filter(|(_, at)| now < at + Self::TAKEN_FOR)
            .map(|(taken, _)| taken_out(taken, &nick))
            .collect()
    }

    /// The coworker whose nick says what's said for `desks` about `repository`: one of them
    /// working there, else the first of them, else any, as someone must say it.
    #[must_use]
    pub fn speaker(&self, desks: &[String], repository: Option<&str>) -> Option<String> {
        let staff = &self.kept.staff;
        desks
            .iter()
            .filter_map(|name| staff.coworker(name))
            .find(|desk| repository.is_some() && desk.repository.as_deref() == repository)
            .or_else(|| desks.first().and_then(|name| staff.coworker(name)))
            .or_else(|| staff.coworkers.first())
            .map(|coworker| coworker.name.clone())
    }

    /// That the job's holder was woken about what was reported as `id` at `at` (unix
    /// seconds), as the history says: [`Brain::reported`] wakes no one again for it within
    /// its kind's time.
    pub fn woke_about(&mut self, id: &str, at: u64) {
        let last = self.woken.entry(id.to_owned()).or_default();
        *last = (*last).max(at);
    }

    /// That the job's holder said it's done with `id`, as the history says
    /// ([`zirc_proto::incident::Outcome::done`]): reported again, it wakes the holder again.
    pub fn done_with(&mut self, id: &str) {
        self.woken.remove(id);
    }

    /// Wakes one holder of `report`'s job at `now` (unix milliseconds), or keeps it for the
    /// first to sit; for a tool's report, a card in the agents' room too, from whoever takes
    /// it, saying whether it woke them or waits ([`zirc_proto::inbound::card`]). The same thing
    /// reported again within its kind's time ([`Subject::wakes_once_for`]) of the last wake
    /// about it, or while a wake about it waits, adds nothing and wakes no one, unless its
    /// holder said since that it's done with it.
    ///
    /// [`Subject::wakes_once_for`]: zirc_proto::job_report::Subject::wakes_once_for
    pub fn reported(
        &mut self,
        report: &zirc_proto::job_report::JobReport,
        line: Option<&str>,
        now: u64,
    ) -> Vec<Out> {
        let id = report.id();
        let seconds = now / 1000;
        if let Some(previous) = self
            .kept
            .work
            .get(&id)
            .and_then(|item| item.pending.waiting.woke.report.as_ref())
            .map(|reported| &reported.report)
        {
            let changed = previous.summary != report.summary
                || previous.details != report.details
                || previous.build != report.build
                || previous.link != report.link;
            if !changed {
                return Vec::new();
            }
            self.kept
                .pending
                .retain(|p| p.waiting.woke.report.as_ref().is_none_or(|r| r.id != id));
        } else if !report
            .kind
            .wakes_again(self.woken.get(&id).copied(), seconds)
        {
            return Vec::new();
        }
        let longest = crate::reports::longest();
        self.woken
            .retain(|_, last| seconds < last.saturating_add(longest));
        self.woken.insert(id, seconds);
        let repository = report.repository.as_deref();
        let desks = self
            .kept
            .work
            .get(&report.id())
            .and_then(|i| i.desk.clone())
            .map_or_else(
                || {
                    names_of(
                        &self
                            .kept
                            .staff
                            .on_report(&report.role, report.kind, report.tool),
                    )
                },
                |desk| vec![desk],
            );
        let mut outs = self.wake_one_for(
            &desks,
            (repository, line),
            Woke::reported(report),
            &report.told(),
            now,
        );
        if report.tool.is_none() {
            return outs;
        }
        let woken = outs.first().map(|out| out.role.clone());
        let held = woken.is_some();
        let Some(role) = woken
            .or_else(|| self.speaker(&desks, repository))
            .and_then(|name| self.role(&name).cloned())
        else {
            return outs;
        };
        outs.push(Out {
            role: role.name.clone(),
            to: zirc_proto::AGENTS_CHANNEL.to_owned(),
            message: Message {
                repo: repo_of(&role),
                ..Message::new(&role.name, zirc_proto::inbound::card_event(report, held))
            },
        });
        outs
    }

    /// Each seat taken or left since last said, said: in the agents' room, and to whoever's
    /// messages waited; and what waited, to the new holder.
    fn seats_moved(&mut self, now: u64) -> Vec<Out> {
        if !self.read && now < self.listens_from + LISTEN_FIRST {
            return Vec::new();
        }
        let mut outs = Vec::new();
        for role in self.roles.clone() {
            let name = role.name.clone();
            // Held once settled: the lease model gives a want its turn only after SETTLE.
            let now_held = self.holder(&name, now);
            let before = self.kept.held.get(&name).cloned();
            let same = |a: &Holder, b: &Holder| {
                a.machine == b.machine && a.session.session == b.session.session
            };
            match (&before, &now_held) {
                (Some(before), Some(now_held)) if same(before, now_held) => continue,
                (None, None) => continue,
                _ => {}
            }
            if let Some(before) = before {
                self.release_work(&name);
                self.kept.last.insert(name.clone(), before.clone());
                self.kept.held.remove(&name);
                let left = Self::seat_said(&role, before.clone(), false);
                // Left empty: whoever hired it is told now if work waits, else once some
                // comes; told so, the machine's owner isn't also told it left.
                let mut told = None;
                if let Some(out) = self.tell_hirer(&name, now) {
                    told = Some(out.to.clone());
                    outs.push(out);
                }
                if let Some(owner) = self.owners.get(&before.machine.to_lowercase())
                    && told.as_deref() != Some(owner.as_str())
                {
                    outs.push(Out {
                        to: owner.clone(),
                        ..left.clone()
                    });
                }
                outs.push(left);
            }
            if let Some(holder) = now_held {
                self.kept.held.insert(name.clone(), holder.clone());
                let change = Self::seat_said(&role, holder.clone(), true);
                let waited = self.kept.waiting.remove(&name).unwrap_or_default();
                // Whoever's messages waited, and the holder's owner, in their own
                // conversation with the role.
                let wrote: BTreeSet<String> = waited
                    .iter()
                    .filter(|w| w.woke.what == What::Wrote)
                    .filter_map(|w| w.woke.from.clone())
                    .chain(self.owners.get(&holder.machine.to_lowercase()).cloned())
                    .collect();
                for person in wrote {
                    outs.push(Out {
                        to: person,
                        ..change.clone()
                    });
                }
                outs.push(change);
                for waited in waited {
                    self.remember(&name, &waited.woke, &waited.text, waited.at);
                    outs.push(wake_out(
                        &name,
                        &holder,
                        waited.woke,
                        &waited.text,
                        waited.at,
                    ));
                }
            }
            self.changed = true;
        }
        if !self.kept.pending.is_empty() {
            outs.extend(self.deliver_pending(now));
        }
        outs.extend(self.resume_work(now));
        outs
    }

    /// The role's nick saying, in the agents' room, that `holder` took or left it.
    fn seat_said(role: &Definition, holder: Holder, took: bool) -> Out {
        let change = SeatChange {
            role: role.name.clone(),
            repository: role.repository.clone(),
            holder,
            took,
        };
        Out {
            role: role.name.clone(),
            to: zirc_proto::AGENTS_CHANNEL.to_owned(),
            message: Message {
                repo: repo_of(role),
                ..Message::new(&role.name, change.event())
            },
        }
    }

    /// What came to role `role`'s nick directly.
    fn came_to(
        &mut self,
        role: &str,
        (from, account, sender): (&str, &str, Sender),
        id: Option<String>,
        message: Option<Message>,
        text: String,
        now: u64,
    ) -> Vec<Out> {
        let Some(definition) = self.role(role).cloned() else {
            return Vec::new();
        };
        // The holder, speaking as the role, or saying it woke for a person's word to the role
        // (zirc_proto::woke::Woke::chat): said in their chat with the role, as it's theirs.
        if let Some(message) = &message {
            let said = Say::of(&message.event);
            let woke = Woke::of(&message.event);
            if said.is_some() || woke.is_some() {
                let holder = self.holder(role, now);
                let theirs = sender == Sender::Machine
                    && holder.as_ref().is_some_and(|holder| {
                        holder.machine.eq_ignore_ascii_case(account)
                            && holder.session.session == message.session
                    });
                if !theirs {
                    return Vec::new();
                }
                let out = match (said, woke) {
                    (Some((say, text)), _) if say.role == role => {
                        if say
                            .about
                            .as_ref()
                            .and_then(|id| self.kept.work.get(id))
                            .is_some_and(|item| item.desk.as_deref() != Some(role))
                        {
                            return Vec::new();
                        }
                        self.progress_work(role, &say, text);
                        // Done with what it was woken about: the same reported again wakes
                        // it again, as a pull request pushed to after its review.
                        if let Some(about) = say.about.as_ref().filter(|_| say.done)
                            && !self.kept.work.contains_key(about)
                        {
                            self.woken.remove(about);
                        }
                        Some(Self::say_as(&definition, message, say, text))
                    }
                    (_, Some(woke)) if woke.role.as_deref() == Some(role) => {
                        woke.chat().and_then(|chat| match chat {
                            zirc_proto::woke::Chat::Direct(to) => Some(Out {
                                role: definition.name.clone(),
                                to: to.to_owned(),
                                message: Message {
                                    repo: repo_of(&definition),
                                    ..message.clone()
                                },
                            }),
                            zirc_proto::woke::Chat::Channel(_) => None,
                        })
                    }
                    _ => None,
                };
                let Some(out) = out.filter(|_| theirs) else {
                    info!(
                        role,
                        "something said as a role by a session not holding it: refused"
                    );
                    return Vec::new();
                };
                return vec![out];
            }
        }
        // Another coworker's nick passing on what its session said to this one
        // ([`Self::say_as`]) wakes the session here as a person's word does, from that
        // coworker: signed in as that coworker's own account, which only the sidecar holds.
        let a_coworker = account.eq_ignore_ascii_case(from)
            && !from.eq_ignore_ascii_case(role)
            && self.role(from).is_some();
        let by = match sender {
            Sender::Person => By::Person,
            Sender::Other if a_coworker => By::Agent,
            _ => return Vec::new(),
        };
        let text = match message.map(|m| m.event) {
            Some(Event::Text { body }) => body,
            Some(_) => return Vec::new(),
            None => text,
        };
        if text.trim().is_empty() {
            return Vec::new();
        }
        let woke = Woke {
            from: Some(from.to_owned()),
            line: id.clone(),
            ..Woke::new(What::Wrote, by)
        };
        let mut outs = self.wake(role, woke, &text, now);
        if outs.is_empty() {
            let vacant = Vacant {
                seat: self.seat(&definition, now),
                reply_to: id,
            };
            outs.push(Out {
                role: role.to_owned(),
                to: from.to_owned(),
                message: Message::new(role, vacant.event()),
            });
        }
        outs
    }

    /// What the holder says as the role, from the role's nick, as its session.
    fn say_as(role: &Definition, message: &Message, say: Say, text: &str) -> Out {
        // What the holder did about a wake goes on its card, which the agents' room has for
        // every member, and on its job page ([`crate::reports::recent`]).
        let event = match say.about {
            Some(about) => zirc_proto::incident::Outcome {
                status: Some(say.status.unwrap_or(if say.done {
                    zirc_proto::incident::WorkStatus::Done
                } else {
                    zirc_proto::incident::WorkStatus::Working
                })),
                role: role.name.clone(),
                about,
                done: say.done,
                ended: say.ended,
            }
            .event(text),
            None => Event::Text {
                body: text.to_owned(),
            },
        };
        let to = match (&event, say.to) {
            (Event::Text { .. }, Some(to)) => to,
            _ => zirc_proto::AGENTS_CHANNEL.to_owned(),
        };
        Out {
            role: role.name.clone(),
            to,
            message: Message {
                name: message.name.clone(),
                tool: message.tool.clone(),
                avatar: message.avatar.clone(),
                desk: message.desk.clone(),
                repo: repo_of(role),
                ..Message::new(&message.session, event)
            },
        }
    }

    /// What `text`, said in `channel` by `from`, wakes: a state said, a landing, or words a
    /// role listens for.
    #[allow(clippy::too_many_arguments, reason = "one message's parts")]
    fn said(
        &mut self,
        channel: &str,
        from: &str,
        sender: Sender,
        id: Option<String>,
        message: Option<&Message>,
        text: &str,
        now: u64,
    ) -> Vec<Out> {
        if sender == Sender::Machine
            && let Some(message) = message
        {
            self.note_doing(message);
        }
        let event = message.map(|m| &m.event);
        if let Some(state) = event.and_then(State::of) {
            // How something stands is the team's and its CI's to say.
            if sender == Sender::Other {
                return Vec::new();
            }
            let repository = about(message).or_else(|| named(&state.repo));
            let by = message
                .filter(|_| sender == Sender::Machine)
                .map(|m| m.session.as_str());
            return self.stands(state, repository, by, now);
        }
        if let Some(Event::Custom { kind, data, .. }) = event
            && kind == zirc_proto::ci::LANDING_KIND
            && sender == Sender::Integration
        {
            let data = zirc_proto::ci::Data::of(data);
            if data.tried {
                return Vec::new();
            }
            // A landing failing by its own fault wakes a `failed` trigger, where it failed: not
            // the default branch's own build, whose break is a state, nor a failure sent to see
            // an agent wake. A check of master tells each landing it reaches that it failed, with
            // no branch (build 15088): only a failure with a branch is a landing's.
            if data.state.as_deref() == Some("failed")
                && data.branch.is_some()
                && !data.default_branch
                && !data.test
                && data
                    .cause
                    .as_deref()
                    .is_some_and(|cause| zirc_proto::ci::OWN_FAULTS.contains(&cause))
            {
                let packages = zirc_proto::trigger::failed_packages(
                    data.failed.iter().map(|failed| failed.target.as_str()),
                );
                let woke = Woke {
                    build: data.build.clone(),
                    branch: data.branch.clone(),
                    state: Some(zirc_proto::card::State::Failed),
                    landing: true,
                    ..Woke::new(What::Build, By::Ci)
                };
                return self.triggered(
                    &Happened::Failed {
                        packages: &packages,
                    },
                    &woke,
                    about(message).as_deref(),
                    now,
                );
            }
            if data.state.as_deref() != Some("passed") {
                return Vec::new();
            }
            let woke = Woke {
                build: data.build.clone(),
                branch: data.branch.clone(),
                landing: true,
                ..Woke::new(What::Landed, By::Ci)
            };
            let changed = data.changed;
            return self.triggered(
                &Happened::Landed { changed: &changed },
                &woke,
                about(message).as_deref(),
                now,
            );
        }
        // A person's or an integration's words, never an agent's.
        if !matches!(sender, Sender::Person | Sender::Integration) {
            return Vec::new();
        }
        let words = match event {
            Some(Event::Text { body }) => body.as_str(),
            // An integration's word of its own kind, by what it shows: CI's first test to fail
            // on master while its check still runs is an `x-zirc/check` (ops/stream_tests.py),
            // which the fixer's `said` trigger never heard (build 11583, 29 Nov 2026).
            Some(Event::Custom { text, .. }) if sender == Sender::Integration => text.as_str(),
            Some(_) => return Vec::new(),
            None => text,
        };
        let by = if sender == Sender::Person {
            By::Person
        } else {
            By::Ci
        };
        let woke = Woke {
            from: Some(from.to_owned()),
            channel: Some(channel.to_owned()),
            line: id,
            ..Woke::new(What::Posted, by)
        };
        self.triggered(
            &Happened::Said { text: words },
            &woke,
            about(message).as_deref(),
            now,
        )
    }

    /// A state said, about `repository`, by the session `by` when a machine's said it: what
    /// it wakes. One that names nobody, or is fine, wakes the jobs that wake on it at once.
    /// One that isn't fine and names sessions is theirs first (the user's rule, 1 Dec 2026:
    /// the session CI names hears it too, and a fixer woken beside it mended the same break
    /// twice, builds 12304 and 12313, 12309 and 12311): it's held, and wakes those jobs once
    /// said again naming nobody, as it is when each has said it isn't theirs (`zirc state
    /// not-mine`), or [`ANSWER_WITHIN`] after it was first said ([`Brain::tick`]). Said by
    /// one of those it names, it's taken (`zirc state take`), and wakes no job.
    fn stands(
        &mut self,
        state: State,
        repository: Option<String>,
        by: Option<&str>,
        now: u64,
    ) -> Vec<Out> {
        let held = self
            .kept
            .unanswered
            .iter()
            .position(|u| u.state.repo == state.repo && u.state.name == state.name);
        let since = held.map(|at| self.kept.unanswered.remove(at).since);
        self.changed |= since.is_some();
        let owners = state.owners();
        if state.level != zirc_proto::state::Level::Ok && !owners.is_empty() {
            if !by.is_some_and(|by| owners.contains(&by)) {
                self.kept.unanswered.push(Unanswered {
                    state,
                    repository,
                    since: since.unwrap_or(now),
                });
                self.changed = true;
            }
            return Vec::new();
        }
        self.state_wakes(&state, repository.as_deref(), now)
    }

    /// Wakes one holder of each held job that wakes on `state`, about an item of its own
    /// ([`JobReport::state`]), so its line ends in the id `zirc desk say --about` takes and
    /// its card shows what its coworker did. Fine again, each job woken for the same state
    /// since says it's done with it (the user's choice, 1 Dec 2026), as nothing is left to
    /// do; one woken longer ago than [`crate::reports::longest`] is forgotten, and says
    /// nothing.
    ///
    /// [`JobReport::state`]: zirc_proto::job_report::JobReport::state
    fn state_wakes(&mut self, state: &State, repository: Option<&str>, now: u64) -> Vec<Out> {
        use zirc_proto::job_report::JobReport;
        let happened = Happened::State {
            name: &state.name,
            level: state.level,
        };
        let mut outs = Vec::new();
        let on: Vec<String> = names_of(
            &self
                .kept
                .staff
                .on_trigger(&happened)
                .into_iter()
                .map(|(desk, _)| desk)
                .collect::<Vec<_>>(),
        );
        if !on.is_empty() {
            // Its item is said by the desk it may go to first, the same whichever takes it, so
            // the state fine again closes it.
            let report = JobReport::state(&on[0], state, repository);
            let id = report.id();
            let woke = Woke {
                level: Some(state.level),
                branch: Some(state.name.clone()),
                report: Some(Box::new(zirc_proto::woke::Reported {
                    status: None,
                    id: id.clone(),
                    report,
                })),
                ..Woke::new(What::State, By::Ci)
            };
            // The state's own line, which names its repository, where a coworker of two
            // couldn't tell which broke; then the item's id.
            let told = format!("{} [{id}]", state.text());
            self.woken.insert(id, now / 1000);
            outs.extend(self.wake_one(&on, repository, woke, &told, now));
        } else if state.level == zirc_proto::state::Level::Ok {
            let names = names_of(&self.kept.staff.coworkers.iter().collect::<Vec<_>>());
            // Woken for it before, by desk or, kept from before desks owned their signals, job.
            let jobs: Vec<_> = self
                .kept
                .staff
                .jobs
                .iter()
                .map(|job| job.name.clone())
                .collect();
            for name in names.into_iter().chain(jobs) {
                let report = JobReport::state(&name, state, repository);
                let id = report.id();
                self.finish_work(&id);
                if self.woken.remove(&id).is_none() {
                    continue;
                }
                let desks = names_of(&self.kept.staff.named_by(&name));
                let Some(role) = self
                    .speaker(&desks, repository)
                    .and_then(|name| self.role(&name).cloned())
                else {
                    continue;
                };
                let outcome = zirc_proto::incident::Outcome {
                    status: None,
                    ended: None,
                    role: role.name.clone(),
                    about: id,
                    done: true,
                };
                outs.push(Out {
                    role: role.name.clone(),
                    to: zirc_proto::AGENTS_CHANNEL.to_owned(),
                    message: Message {
                        repo: repo_of(&role),
                        ..Message::new(&role.name, outcome.event(&report.summary))
                    },
                });
            }
        }
        outs
    }

    /// Wakes one of the desks with a trigger `happened` matches, which is about `repository`
    /// or about none, told the first such desk's trigger.
    fn triggered(
        &mut self,
        happened: &Happened<'_>,
        woke: &Woke,
        repository: Option<&str>,
        now: u64,
    ) -> Vec<Out> {
        let on = self.kept.staff.on_trigger(happened);
        let Some(words) = on.first().map(|(_, trigger)| trigger.words()) else {
            return Vec::new();
        };
        let desks = names_of(&on.into_iter().map(|(desk, _)| desk).collect::<Vec<_>>());
        self.wake_one(&desks, repository, woke.clone(), &words, now)
    }
}

/// Each of `desks` by its nick.
fn names_of(desks: &[&zirc_proto::coworkers::Coworker]) -> Vec<String> {
    desks.iter().map(|desk| desk.name.clone()).collect()
}

/// `taken` said live to `to` by the desk that took it: out of history, as how something stands
/// now ([`zirc_proto::Message::live`]).
fn taken_out(taken: &zirc_proto::job_report::Taken, to: &str) -> Out {
    Out {
        role: taken.desk.clone(),
        to: to.to_owned(),
        message: Message {
            level: Some(zirc_proto::Level::Debug),
            live: true,
            ..Message::new(&taken.desk, taken.event())
        },
    }
}

/// A schedule as [`Kept::came`] keys it.
fn schedule_key(trigger: &Trigger) -> String {
    serde_json::to_string(trigger).unwrap_or_default()
}

/// The repository `role` works in, as a line it says is about; none before a session has sat
/// at its desk.
fn repo_of(role: &Definition) -> Option<String> {
    named(&role.repository)
}

/// The repository `said` names, by name as zirc spells it, where it names one: a state names
/// it as its channel was (`#monorepo`).
fn named(said: &str) -> Option<String> {
    let name = said.trim().trim_start_matches('#');
    (!name.is_empty()).then(|| name.to_owned())
}

/// The repository `message` is about, where it says one.
fn about(message: Option<&Message>) -> Option<String> {
    message
        .and_then(|message| message.repo.as_deref())
        .and_then(named)
}

/// Role `role`'s nick waking `holder` with `woke` and `text`, which happened `at`.
fn wake_out(role: &str, holder: &Holder, woke: Woke, text: &str, at: u64) -> Out {
    let event = Wake {
        session: holder.session.session.clone(),
        woke,
        at,
    }
    .event(text);
    Out {
        role: role.to_owned(),
        to: holder.machine.clone(),
        message: Message::new(role, event),
    }
}

/// What's kept beside the history `history`.
///
/// # Panics
/// If the durable database cannot be read. Starting with an empty queue would lose work.
#[must_use]
pub fn kept(history: &Path) -> Kept {
    store::load(history).expect("couldn't read durable desk state")
}

fn path(history: &Path) -> PathBuf {
    history
        .parent()
        .map_or_else(|| PathBuf::from(KEPT), |dir| dir.join(KEPT))
}

/// The roles, shared by the host that keeps their nicks connected and the endpoints that ask
/// how they stand or change them.
#[derive(Clone)]
pub struct Coworkers {
    brain: Arc<Mutex<Brain>>,
    history: PathBuf,
    /// What a role's nick is to say or show, for the host to carry out.
    outs: mpsc::UnboundedSender<Said>,
    /// The roles' names now, for the host to connect each.
    names: Arc<tokio::sync::watch::Sender<BTreeSet<String>>>,
}

impl Coworkers {
    /// The roles kept beside `history`, and what their nicks are to say.
    ///
    /// # Panics
    /// If the durable desk database cannot be opened or read.
    #[must_use]
    pub fn beside(history: &Path) -> (Self, mpsc::UnboundedReceiver<Said>) {
        let brain = Brain::new(kept(history), crate::now_ms());
        let names = brain.roles().iter().map(|r| r.name.clone()).collect();
        let (outs, said) = mpsc::unbounded_channel();
        (
            Self {
                brain: Arc::new(Mutex::new(brain)),
                history: history.to_owned(),
                outs,
                names: Arc::new(tokio::sync::watch::Sender::new(names)),
            },
            said,
        )
    }

    /// Runs `f` on the brain, keeping what changed and passing on what its nicks are to say.
    fn with<T>(&self, f: impl FnOnce(&mut Brain) -> (T, Vec<Out>)) -> T {
        let mut brain = self.brain.lock().unwrap_or_else(PoisonError::into_inner);
        let (answer, outs) = f(&mut brain);
        brain.unsaved_outs.extend(outs);
        if let Some(kept) = brain.take_kept()
            && let Err(error) = store::save(&self.history, &kept)
        {
            brain.changed = true;
            warn!(%error, "couldn't commit desk state; retaining outputs for retry");
            return answer;
        }
        let outs = std::mem::take(&mut brain.unsaved_outs);
        drop(brain);
        if !outs.is_empty() {
            let _ = self.outs.send(Said::Outs(outs));
        }
        answer
    }

    /// A session on `machine` thinking as role `role` for `to`, a person or a room, as its
    /// typing `TAGMSG` to the role's nick says ([`zirc_proto::typing::THINKING_FOR_TAG`]):
    /// shown there from the role's nick if the session sits at its desk, and nothing
    /// otherwise, so no one else can think for a desk.
    pub fn thinking(&self, role: &str, (machine, session): (&str, &str), to: &str, state: &str) {
        let holds = self.with(|brain| {
            (
                brain.holds(role, machine, session, crate::now_ms()),
                Vec::new(),
            )
        });
        if holds {
            let _ = self.outs.send(Said::Thinking {
                role: role.to_owned(),
                to: to.to_owned(),
                state: state.to_owned(),
            });
        } else {
            info!(
                role,
                "thinking as a role by a session not holding it: refused"
            );
        }
    }

    /// How every role stands now.
    #[must_use]
    pub fn standing(&self) -> Standing {
        self.with(|brain| (brain.standing(crate::now_ms()), Vec::new()))
    }

    /// Where the office's pages are on zirc.dev, as it last said ([`Given::office`]).
    #[must_use]
    pub fn office(&self) -> Option<String> {
        self.with(|brain| (brain.kept.office.clone(), Vec::new()))
    }

    /// Each coworker's nick, folded, with the name its badge shows
    /// ([`zirc_proto::coworkers::Coworker::badge_name`]): `fixer` and `John`.
    #[must_use]
    pub fn badge_names(&self) -> Vec<(String, String)> {
        self.with(|brain| {
            let names = brain
                .staff()
                .coworkers
                .iter()
                .map(|coworker| (coworker.name.to_lowercase(), coworker.badge_name()))
                .collect();
            (names, Vec::new())
        })
    }

    /// Coworker `nick`'s name as people see it, when `nick` is a coworker's.
    #[must_use]
    pub fn shown(&self, nick: &str) -> Option<String> {
        self.with(|brain| {
            let shown = brain
                .staff()
                .coworkers
                .iter()
                .find(|coworker| coworker.name.eq_ignore_ascii_case(nick))
                .map(|coworker| {
                    coworker
                        .shown_name
                        .clone()
                        .unwrap_or_else(|| coworker.name.clone())
                });
            (shown, Vec::new())
        })
    }

    /// What coworker `name`'s desk hands the next session to sit there ([`Brain::handover`]).
    #[must_use]
    pub fn handover(&self, name: &str) -> Option<Handover> {
        self.with(|brain| (brain.handover(name), Vec::new()))
    }

    /// Runs `f` on the brain for what it has the nicks say, or why it won't, then connects
    /// a nick for each coworker there now is.
    fn changed<T>(
        &self,
        f: impl FnOnce(&mut Brain) -> Result<(T, Vec<Out>), String>,
    ) -> Result<T, String> {
        let (answer, names) = self.with(|brain| match f(brain) {
            Ok((answer, outs)) => {
                let names = brain.roles().iter().map(|r| r.name.clone()).collect();
                ((Ok(answer), Some(names)), outs)
            }
            Err(why) => ((Err(why), None), Vec::new()),
        });
        if let Some(names) = names {
            self.names
                .send_if_modified(|current: &mut BTreeSet<String>| {
                    let modified = *current != names;
                    *current = names;
                    modified
                });
        }
        answer
    }

    /// Takes zirc.dev's word for the staff ([`Brain::set_staff`]).
    ///
    /// # Errors
    ///
    /// Why it won't do.
    pub fn set_staff(&self, given: Given) -> Result<(), String> {
        let differs = self.changed(|brain| {
            let before = brain.staff().clone();
            let outs = brain.set_staff(given, crate::now_ms())?;
            Ok((*brain.staff() != before, outs))
        })?;
        // Said only when they differ: zirc.dev saying the staff again as it was reads nothing.
        if differs {
            let _ = self.outs.send(Said::DesksChanged);
        }
        Ok(())
    }

    /// Sits a session at coworker `name`'s desk for the first time, in a checkout of
    /// `repository` ([`Brain::sit`]).
    ///
    /// # Errors
    ///
    /// Why it can't, in words for the session.
    pub fn sit(&self, name: &str, repository: &str) -> Result<Definition, String> {
        self.changed(|brain| brain.sit(name, repository, crate::now_ms()))
    }

    /// Whether what `role`'s address is for takes a report of `kind` that `tool` posted to
    /// it: the desk it names, as its own kinds say; a job's, as the job's do, so one tool
    /// posting to two jobs' addresses is taken at each for its own kinds alone; any other.
    #[must_use]
    pub fn takes(&self, role: &str, kind: Subject, tool: Tool) -> bool {
        self.with(|brain| {
            let staff = brain.staff();
            let takes = match (staff.coworker(role), staff.job(role)) {
                (Some(desk), _) => takes_from(staff.duty(desk).reports, tool, kind),
                (None, Some(job)) => job.takes_from(tool, kind),
                (None, None) => true,
            };
            (takes, Vec::new())
        })
    }

    /// Whether any desk takes `report`, a tool's ([`zirc_proto::coworkers::Staff::on_report`]):
    /// with none, it wakes no one now or later, and its tool's row says so.
    #[must_use]
    pub fn has_desk_for(&self, report: &zirc_proto::job_report::JobReport) -> bool {
        self.with(|brain| {
            let desks = brain
                .staff()
                .on_report(&report.role, report.kind, report.tool);
            (!desks.is_empty(), Vec::new())
        })
    }

    /// The signing secrets of job `job`'s address, by tool, when `secret` opens it
    /// ([`Brain::opened`]); `None` when it doesn't.
    #[must_use]
    pub fn opened(
        &self,
        job: &str,
        secret: &str,
    ) -> Option<BTreeMap<zirc_proto::inbound::Tool, String>> {
        self.with(|brain| (brain.opened(job, secret), Vec::new()))
    }

    /// Job `job` as zirc.dev defined it, if it's one.
    #[must_use]
    pub fn job(&self, job: &str) -> Option<zirc_proto::coworkers::Job> {
        self.with(|brain| {
            let found = brain
                .staff()
                .jobs
                .iter()
                .find(|one| one.name == job)
                .cloned();
            (found, Vec::new())
        })
    }

    /// Has a coworker's nick say `report` in `#ops`, where the sidecar hears it
    /// ([`crate::reports`]): whether there was one to say it ([`Brain::speaker`]). The desk
    /// or job it names says it; what names neither, as the office's own address does
    /// ([`zirc_proto::roles::OFFICE_ROLE`]), is said by one of the desks that take it.
    #[must_use]
    pub fn report(&self, report: &zirc_proto::job_report::JobReport) -> bool {
        let repository = report.repository.as_deref();
        let Some(nick) = self.with(|brain| {
            let staff = brain.staff();
            let named = names_of(&staff.named_by(&report.role));
            let desks = if named.is_empty() {
                names_of(&staff.on_report(&report.role, report.kind, report.tool))
            } else {
                named
            };
            (brain.speaker(&desks, repository), Vec::new())
        }) else {
            return false;
        };
        let out = Out {
            to: zirc_proto::state::CHANNEL.to_owned(),
            message: Message {
                // Its kind's level, said by the sender (the user's choice, 25 Nov 2026).
                level: Some(report.kind.level()),
                ..Message::new(&nick, report.event())
            },
            role: nick,
        };
        self.outs.send(Said::Outs(vec![out])).is_ok()
    }

    /// Wakes one desk on `report`'s signal, once a kind's time, saying which where its line
    /// `line` was, if it was said in a room ([`Brain::reported`]).
    pub fn reported(&self, report: &zirc_proto::job_report::JobReport, line: Option<&str>) {
        self.with(|brain| ((), brain.reported(report, line, crate::now_ms())));
    }

    /// That the job's holder was woken about `id` at `at` ([`Brain::woke_about`]).
    pub fn woke_about(&self, id: &str, at: u64) {
        self.with(|brain| {
            brain.woke_about(id, at);
            ((), Vec::new())
        });
    }

    /// That the job's holder said it's done with `id` ([`Brain::done_with`]).
    pub fn done_with(&self, id: &str) {
        self.with(|brain| {
            brain.done_with(id);
            ((), Vec::new())
        });
    }

    /// What `input` has the nicks say.
    pub fn heard(&self, input: Input) {
        self.with(|brain| ((), brain.heard(input, crate::now_ms())));
    }

    /// What the time passing has the nicks say; and when to tick next, in unix milliseconds.
    #[must_use]
    pub fn tick(&self) -> u64 {
        self.with(|brain| {
            let now = crate::now_ms();
            let outs = brain.tick(now);
            (brain.next_due(now), outs)
        })
    }

    /// The roles' names, as they change.
    #[must_use]
    pub fn names(&self) -> tokio::sync::watch::Receiver<BTreeSet<String>> {
        self.names.subscribe()
    }

    /// The handles desks once had and none has now, as zirc.dev's staff says them
    /// ([`Staff::former`]): whose direct messages the server deletes.
    #[must_use]
    pub fn former(&self) -> Vec<String> {
        let brain = self.brain.lock().unwrap_or_else(PoisonError::into_inner);
        let staff = brain.staff();
        staff
            .former
            .iter()
            .filter(|was| staff.was_desk(was))
            .map(|was| was.to_lowercase())
            .collect()
    }

    /// Whether `account` is one of these roles' nicks, which count as zirc's own accounts,
    /// never a person's ([`crate::nicks::is_zircs_own`]). This server's alone: a process with
    /// several sidecars, as the controller's Ergo tests have, kept them in one static, and a
    /// coworker `ada` hired in one test refused the person `ada` in another with 409 `taken`.
    #[must_use]
    pub fn is_coworker(&self, account: &str) -> bool {
        self.names.borrow().contains(&account.to_lowercase())
    }
}

/// The channels a role's nick is in: the organisation's, where seats are agreed; the agents'
/// room, where seats are said and CI lands; and `#ops`, where states are said.
const CHANNELS: [&str; 4] = [
    zirc_proto::ORG_CHANNEL,
    zirc_proto::LEASES_CHANNEL,
    zirc_proto::AGENTS_CHANNEL,
    zirc_proto::state::CHANNEL,
];

/// How long a role whose account couldn't be had waits to be tried again.
const RETRY: std::time::Duration = std::time::Duration::from_secs(30);

/// Keeps a nick connected for each role, passing what they hear to [`Coworkers`] and saying
/// what it has them say.
pub struct Host {
    /// Ergo's loopback address.
    pub host: String,
    /// Its IRC port there.
    pub port: u16,
    /// The server's gate password, if it has one.
    pub gate: Option<String>,
    /// The endpoint's token, which a role's passphrase is derived from.
    pub token: String,
    /// The server's machines, to tell a person from a machine.
    pub machines: crate::machines::Machines,
    /// The roles.
    pub roles: Coworkers,
}

type Links = BTreeMap<String, mpsc::UnboundedSender<connection::Do>>;

use crate::nicks::connection;

impl Host {
    /// Runs until the process ends. `account` makes sure a nick has an account, made with the
    /// derived passphrase if it has none, never one that's someone's.
    pub async fn run<F, Fut>(self, account: F, mut said: mpsc::UnboundedReceiver<Said>)
    where
        F: Fn(String) -> Fut,
        Fut: std::future::Future<Output = bool>,
    {
        let mut names = self.roles.names();
        let mut links = Links::new();
        let (hear, mut heard) = mpsc::unbounded_channel();
        let mut due = crate::now_ms();
        // The desks changed, to be said once a nick is connected to say it.
        let mut desks_changed = false;
        loop {
            let wanted = names.borrow_and_update().clone();
            links.retain(|name, _| wanted.contains(name));
            let mut short = false;
            let missing: Vec<String> = wanted
                .iter()
                .filter(|name| !links.contains_key(*name))
                .cloned()
                .collect();
            for name in &missing {
                if account(name.clone()).await {
                    info!(role = name, "a role's nick connects");
                    links.insert(name.clone(), self.link(name, &hear));
                } else {
                    warn!(
                        role = name,
                        "a role's nick has no account of its own: not connected"
                    );
                    short = true;
                }
            }
            if desks_changed && let Some(link) = links.values().next() {
                let said = connection::Do::Say(
                    zirc_proto::AGENTS_CHANNEL.to_owned(),
                    Box::new(zirc_proto::coworkers::changed()),
                );
                desks_changed = link.send(said).is_err();
            }
            let wait = std::time::Duration::from_millis(due.saturating_sub(crate::now_ms()));
            tokio::select! {
                changed = names.changed() => if changed.is_err() { return },
                Some(heard) = heard.recv() => {
                    let asked = matches!(heard, connection::Heard::Asked);
                    if let Some((role, holder, to, state)) = self.thinking(&heard) {
                        let (machine, session) = (holder.0.as_str(), holder.1.as_str());
                        self.roles.thinking(&role, (machine, session), &to, &state);
                    } else if let Some(input) = self.input(heard, &links) {
                        self.roles.heard(input);
                    }
                    if asked {
                        self.read_leases().await;
                    }
                }
                Some(said) = said.recv() => match said {
                    Said::Outs(outs) => {
                        for out in outs {
                            if let Some(link) = links.get(&out.role) {
                                let _ = link.send(connection::Do::Say(out.to, Box::new(out.message)));
                            }
                        }
                    }
                    Said::Thinking { role, to, state } => {
                        if let Some(link) = links.get(&role) {
                            let _ = link.send(connection::Do::Typing(to, state));
                        }
                    }
                    Said::DesksChanged => desks_changed = true,
                },
                () = tokio::time::sleep(wait) => due = self.roles.tick(),
                () = tokio::time::sleep(RETRY), if short => {}
            }
        }
    }

    /// Takes in what #leases's history keeps of the last [`zirc_proto::leases::READ_BACK`], as
    /// a nick heard it live, then that it's read ([`Input::LeasesRead`]): every lease still
    /// counting was asked for or renewed since. A history that can't be read leaves the seats
    /// to [`LISTEN_FIRST`].
    async fn read_leases(&self) {
        let history = self.roles.history.clone();
        let since = crate::now_ms().saturating_sub(zirc_proto::leases::READ_BACK);
        let read = tokio::task::spawn_blocking(move || {
            crate::exporter::said_since(&history, zirc_proto::LEASES_CHANNEL, since)
        })
        .await;
        let said = match read {
            Ok(Ok(said)) => said,
            Ok(Err(error)) => return warn!(%error, "couldn't read #leases's history"),
            Err(error) => return warn!(%error, "reading #leases's history didn't finish"),
        };
        for (said, message) in said {
            let account = said.account().unwrap_or_default();
            if let Some(input) = self.lease(said.nick.to_lowercase(), &account, &message) {
                self.roles.heard(input);
            }
        }
        self.roles.heard(Input::LeasesRead);
    }

    /// What a machine's lease event, `message` from `from` with `account`, is to the roles;
    /// `None` for anything else, or anyone else's.
    fn lease(&self, from: String, account: &str, message: &Message) -> Option<Input> {
        let Event::Custom { kind, data, .. } = &message.event else {
            return None;
        };
        if kind != zirc_proto::LEASE_KIND || self.sender(account) != Sender::Machine {
            return None;
        }
        let event = serde_json::from_value(data.clone()).ok()?;
        let owner = self.machines.owner(account);
        Some(Input::Lease { from, owner, event })
    }

    /// Connects role `name`'s nick in [`CHANNELS`], passing on what it hears to `hear`.
    fn link(
        &self,
        name: &str,
        hear: &mpsc::UnboundedSender<connection::Heard>,
    ) -> mpsc::UnboundedSender<connection::Do> {
        let (send, todo) = mpsc::unbounded_channel();
        let config = crate::say::config(
            &self.host,
            self.port,
            self.gate.as_deref(),
            &self.token,
            name,
        );
        tokio::spawn(connection::run(
            config,
            CHANNELS.iter().map(|c| (*c).to_owned()).collect(),
            todo,
            hear.clone(),
        ));
        send
    }

    /// Who `account` is.
    fn sender(&self, account: &str) -> Sender {
        let Some(account) = crate::exporter::known_account(account).map(str::to_lowercase) else {
            return Sender::Other;
        };
        if crate::nicks::is_zircs_own(&self.roles, &account) {
            Sender::Other
        } else if zirc_proto::names::is_integration_nick(&account) {
            Sender::Integration
        } else if self.machines.owner(&account).is_some() {
            Sender::Machine
        } else {
            Sender::Person
        }
    }

    /// The thinking a machine's session at role `nick`'s desk asks the nick to show, if
    /// `heard` is that: a typing `TAGMSG` to the nick from a machine, naming its session and
    /// whom it's for. The role, the machine's account and the session, whom, and the state.
    #[allow(clippy::type_complexity, reason = "one TAGMSG's parts")]
    fn thinking(
        &self,
        heard: &connection::Heard,
    ) -> Option<(String, (String, String), String, String)> {
        use zirc_proto::typing::{SESSION_TAG, THINKING_FOR_TAG, TYPING_TAG};
        let connection::Heard::Live { nick, line } = heard else {
            return None;
        };
        if line.command != "TAGMSG" || !line.params.first()?.eq_ignore_ascii_case(nick) {
            return None;
        }
        let state = line.tag(TYPING_TAG)?;
        let to = line.tag(THINKING_FOR_TAG).filter(|to| !to.is_empty())?;
        let session = line.tag(SESSION_TAG).filter(|s| !s.is_empty())?;
        let account = line.tag("account").unwrap_or_default().to_lowercase();
        if self.sender(&account) != Sender::Machine
            || !matches!(state, "active" | "paused" | "done")
            || to.contains([' ', ','])
        {
            return None;
        }
        Some((
            nick.clone(),
            (account, session.to_owned()),
            to.to_owned(),
            state.to_owned(),
        ))
    }

    /// What `heard`, by one of the nicks, says to the roles: what came to a nick directly,
    /// and, as the first nick heard it in a channel, what was said there.
    fn input(&self, heard: connection::Heard, links: &Links) -> Option<Input> {
        let (nick, line) = match heard {
            connection::Heard::Live { nick, line } => (nick, line),
            connection::Heard::Asked => return Some(Input::Asked),
        };
        if line.command == "JOIN" {
            let joined = line.params.first()?;
            let who = line.source.as_deref()?.split('!').next()?.to_lowercase();
            return (joined.eq_ignore_ascii_case(zirc_proto::state::CHANNEL)
                && !links.contains_key(&who))
            .then_some(Input::Joined { nick: who });
        }
        if !matches!(line.command.as_str(), "PRIVMSG" | "TAGMSG") {
            return None;
        }
        let target = line.params.first()?.to_lowercase();
        let from = line
            .source
            .as_deref()
            .and_then(|source| source.split('!').next())?
            .to_lowercase();
        let account = line.tag("account").unwrap_or_default().to_lowercase();
        let sender = self.sender(&account);
        let id = line.tag("msgid").map(str::to_owned);
        let text = line.params.get(1).cloned().unwrap_or_default();
        let message = if line.command == "TAGMSG" {
            line.tag(zirc_proto::EVENT_TAG)
                .and_then(|payload| zirc_proto::from_payload(payload).ok())
                .map(zirc_proto::Message::came_live)
        } else {
            zirc_proto::decode(&text).ok().flatten()
        };
        if target == nick {
            return (line.command == "PRIVMSG").then_some(Input::ToRole {
                role: nick,
                from,
                account,
                sender,
                id,
                message,
                text,
            });
        }
        // Each channel's lines once: as the first of the nicks hears them.
        if links.keys().next() != Some(&nick) || !target.starts_with('#') {
            return None;
        }
        // #leases is the machines' bookkeeping: only their lease events there are anyone's.
        if target == zirc_proto::LEASES_CHANNEL {
            return self.lease(from, &account, message.as_ref()?);
        }
        if let Some(card) = message.as_ref().and_then(|m| SessionCard::of(&m.event)) {
            return (sender == Sender::Machine).then_some(Input::Card {
                machine: from,
                card,
            });
        }
        if line.command == "TAGMSG" {
            let reaction = line.tag("+draft/react")?.to_owned();
            let id = line.tag("+draft/reply")?.to_owned();
            return (sender == Sender::Person).then_some(Input::Reacted {
                channel: target,
                from,
                reaction,
                id,
            });
        }
        Some(Input::Said {
            channel: target,
            from,
            sender,
            id,
            message,
            text,
        })
    }
}

#[cfg(test)]
mod tests;
