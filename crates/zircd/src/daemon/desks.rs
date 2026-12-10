//! A role's seat taken and left by this machine's sessions ([`zirc_proto::roles`]), and what
//! comes to the holder from the role's nick. A role here is a coworker as its desk stands
//! ([`zirc_proto::coworkers`]): its seat is the coworker's desk, taken by the coworker's name,
//! and the first session to sit there sets the coworker's repository, from its checkout.
//!
//! The seat is the lease [`desk::lease`], agreed as every lease is ([`zirc_core::leases`]):
//! taken only when no session holds it, held as long as its session's watch lives (zircd
//! asks for more before it ends, and never gives it back for running nothing), and given back
//! when the session leaves the role or its watch has been gone a while, as any lease is. A
//! session that asked at the same moment as another and came second is told so, and its
//! request withdrawn: a role never queues.
//!
//! The role's nick, which the server's sidecar keeps, wakes the holder with what came to the
//! role ([`desk::Wake`]): taken in only from that nick's own account, for a session that
//! holds the role here, so no one else can speak for a role. What the holder says as the
//! role goes to the role's nick ([`desk::Say`]), whose sidecar says it if the session holds
//! the seat.

use anyhow::{Context, Result, bail};
use zirc_core::desk_edit::How;
use zirc_core::ipc::{Direct, Response};
use zirc_core::leases::{self, LeaseEvent};
use zirc_proto::Message;
use zirc_proto::activity::{self, Record as _};
use zirc_proto::desk::{self, Say, Wake};
use zirc_proto::desk_edit::{Change, Made};

use super::Daemon;
use crate::clock::unix_ms as now_ms;

/// How long before its turn ends a role's lease is asked for again, in milliseconds: well
/// before, so a busy machine never lets it lapse.
const RENEW_BEFORE: u64 = leases::MAX_SECONDS * 1000 / 2;

impl Daemon {
    /// The role `session` holds here, if it holds one.
    pub(super) fn role_of(&self, session: &str) -> Option<String> {
        self.roles_held()
            .into_iter()
            .find_map(|(holder, role)| (holder == session).then_some(role))
    }

    /// Each role a session here holds now, with the session.
    pub(super) fn roles_held(&self) -> Vec<(String, String)> {
        let Some(client) = &self.client else {
            return Vec::new();
        };
        self.roles_held_as(client.nick())
    }

    /// [`Self::roles_held`], as this machine's nick `me`.
    fn roles_held_as(&self, me: &str) -> Vec<(String, String)> {
        let now = now_ms();
        self.leases
            .leases
            .mine(me, now)
            .into_iter()
            .filter(|turn| turn.start <= now)
            .filter_map(|turn| {
                let role = desk::of_lease(&turn.want.name)?;
                Some((turn.want.session.clone(), role.to_owned()))
            })
            .collect()
    }

    /// [`zirc_core::ipc::Request::RoleTake`].
    pub(super) async fn role_take(
        &mut self,
        role: &str,
        session: &str,
        repo: Option<&str>,
    ) -> Result<Response> {
        let server = self
            .content_server()
            .context("this machine can't ask its office's server about its desks")?;
        let standing = server.roles().await.map_err(anyhow::Error::msg)?;
        // A person names a coworker as it's shown ("You're John.") or by its job: its desk is
        // its nick's.
        let role = desk_named(&standing, role)?;
        if let Some(held) = self.role_of(session)
            && held != role
        {
            bail!(
                "{session} sits at {held}'s desk already: a session sits at one desk, so leave it \
                 first ({} desk leave)",
                zirc_proto::PROGRAM
            );
        }
        let Some((definition, seat)) = standing.role(role) else {
            let names: Vec<String> = standing
                .listing
                .roles
                .iter()
                .map(|role| role.name.clone())
                .collect();
            bail!("{}", zirc_proto::coworkers::no_agent(role, &names));
        };
        // A coworker nobody has sat at yet has no repository: this session's checkout sets it,
        // once it's known the desk is free.
        let unset = definition.repository.is_empty();
        if unset && repo.is_none() {
            bail!(
                "{role} works in the repository of whoever sits at its desk first: run this \
                 in a checkout zirc watches"
            );
        }
        if !unset && repo != Some(definition.repository.as_str()) {
            bail!(
                "{}",
                zirc_proto::coworkers::works_elsewhere(role, &definition.repository)
            );
        }
        let mut definition = definition.clone();
        let me = self.lease_nick()?;
        let now = now_ms();
        let name = desk::lease(role);
        let lease = self.leases.leases.lease(&name, now, &me);
        if let Some(holder) = lease
            .holders
            .iter()
            .chain(&lease.waiting)
            .find(|holder| !(holder.mine && holder.session == session))
        {
            bail!("{}", self.desk_taken_words(holder, role));
        }
        if let (true, Some(repo)) = (unset, repo) {
            definition = server.sit(role, repo).await.map_err(anyhow::Error::msg)?;
        }
        if lease.holders.is_empty() && lease.waiting.is_empty() {
            self.want(&me, &name, session, leases::MAX_SECONDS, now);
        }
        let mut seat = seat.cloned().unwrap_or_else(|| desk::Seat {
            role: role.to_owned(),
            repository: definition.repository.clone(),
            holder: None,
            last: None,
            waiting: 0,
            wakes_on: definition.wakes_on(),
            woke_today: 0,
        });
        seat.repository.clone_from(&definition.repository);
        self.seated(session, role);
        // What the last session at the desk left: a desk that can't say still seats it.
        let handover = server
            .handover(role)
            .await
            .inspect_err(|why| tracing::info!("no handover for a desk: {why}"))
            .ok();
        let added_by = standing
            .staff
            .coworker(role)
            .and_then(|c| c.added_by.clone());
        Ok(Response::RoleTaken {
            role: definition,
            seat,
            handover,
            added_by,
        })
    }

    /// Why coworker `role`'s desk can't be taken: `holder` sits there. A session here whose
    /// watch has stopped may have quit without leaving, so it's said how to free it.
    fn desk_taken_words(&self, holder: &leases::Holder, role: &str) -> String {
        let who = format!("{}/{}", holder.nick, holder.session);
        let or_free = if holder.mine && !self.watches(&holder.session) {
            format!(
                ", or if it has quit, free the desk with {}",
                desk::free_command(role)
            )
        } else {
            String::new()
        };
        format!(
            "{who} is the {role}: ask it with {} ask --to {who} \"…\", or wait until it leaves \
             the role{or_free}",
            zirc_proto::PROGRAM
        )
    }

    /// Tells the recorder that `session` sat at coworker `desk`'s desk, for onboarding's seat
    /// step ([`activity::Seated`]).
    fn seated(&self, session: &str, desk: &str) {
        let seated = activity::Seated {
            desk: desk.to_owned(),
        };
        self.record(session, seated.event());
    }

    /// Seats `session`, whose watch just opened, at the desk it left only as its watch was
    /// gone ([`super::lease::DESK_GONE`]), as nobody sat there meanwhile, and tells its watch
    /// so; or tells it who sits there now. It never chose to leave: a watch restarted late,
    /// behind a long command, cost the fixer its desk, and the master break its wakes held,
    /// for two hours (28 Nov 2026).
    pub(super) fn back_at_desk(&mut self, session: &str) {
        let Ok(me) = self.lease_nick() else {
            return;
        };
        self.back_at_desk_as(&me, session);
    }

    /// [`Self::back_at_desk`], as this machine's nick `me`.
    fn back_at_desk_as(&mut self, me: &str, session: &str) {
        let Some(role) = self.leases.left_unwatched.remove(session) else {
            return;
        };
        // Sat down again by hand before its watch opened.
        if self
            .roles_held_as(me)
            .iter()
            .any(|(holder, _)| holder == session)
        {
            return;
        }
        let minutes = super::lease::DESK_GONE.as_secs() / 60;
        let now = now_ms();
        let name = desk::lease(&role);
        let lease = self.leases.leases.lease(&name, now, me);
        let text = if let Some(holder) = lease.holders.iter().chain(&lease.waiting).next() {
            let holder = format!("{}/{}", holder.nick, holder.session);
            desk::desk_taken_meanwhile_words(session, &role, minutes, &holder)
        } else {
            self.want(me, &name, session, leases::MAX_SECONDS, now);
            self.seated(session, &role);
            desk::back_at_desk_words(session, &role, minutes)
        };
        self.tell_session(text, None);
    }

    /// [`zirc_core::ipc::Request::RoleLeave`].
    pub(super) fn role_leave(&mut self, session: &str) -> Result<Response> {
        let me = self.lease_nick()?;
        let now = now_ms();
        let turns: Vec<leases::Turn> = self
            .leases
            .leases
            .mine(&me, now)
            .into_iter()
            .filter(|turn| {
                turn.want.session == session && desk::of_lease(&turn.want.name).is_some()
            })
            .collect();
        if turns.is_empty() {
            bail!("{session} sits at no desk");
        }
        for turn in turns {
            let role = desk::of_lease(&turn.want.name).unwrap_or_default();
            let text = desk::left_words(session, role);
            let event = LeaseEvent::Release {
                id: turn.want.id,
                at: now,
            };
            self.say_lease(session, event, text);
        }
        Ok(Response::Done)
    }

    /// [`zirc_core::ipc::Request::RoleFree`]: gives back coworker `role`'s desk, held here by
    /// a session whose watch has stopped, for `session` to take. A session that quits without
    /// leaving its desk keeps it while zircd hasn't seen its watch go: one quit on 30 Nov
    /// 2026 still held the fixer's desk with three hours of its lease to run. A desk whose
    /// session still watches, or held on another machine, isn't this command's to free.
    pub(super) async fn role_free(&mut self, role: &str, session: &str) -> Result<Response> {
        let server = self
            .content_server()
            .context("this machine can't ask its office's server about its desks")?;
        let standing = server.roles().await.map_err(anyhow::Error::msg)?;
        let role = desk_named(&standing, role)?.to_owned();
        let me = self.lease_nick()?;
        let freed = self.free_desk_as(&me, &role, session)?;
        Ok(Response::RoleFreed {
            role,
            session: freed,
        })
    }

    /// [`Self::role_free`], as this machine's nick `me`, coworker `role` named by its nick:
    /// the session it was freed from.
    fn free_desk_as(&mut self, me: &str, role: &str, session: &str) -> Result<String> {
        let now = now_ms();
        let name = desk::lease(role);
        let lease = self.leases.leases.lease(&name, now, me);
        let Some(holder) = lease.holders.iter().chain(&lease.waiting).next().cloned() else {
            bail!(
                "nobody sits at {role}'s desk: take it with {}",
                desk::take_command(role)
            );
        };
        let who = format!("{}/{}", holder.nick, holder.session);
        if !holder.mine {
            bail!(
                "{who} sits at {role}'s desk on another machine: only that machine frees it, \
                 so ask it to leave with {} ask --to {who} \"…\"",
                zirc_proto::PROGRAM
            );
        }
        if holder.session == session {
            bail!(
                "{session} sits at {role}'s desk: leave it with {} desk leave",
                zirc_proto::PROGRAM
            );
        }
        if self.watches(&holder.session) {
            bail!(
                "{who} sits at {role}'s desk and its watch runs: ask it to leave with {} ask \
                 --to {who} \"…\"",
                zirc_proto::PROGRAM
            );
        }
        let turns: Vec<leases::Turn> = self
            .leases
            .leases
            .mine(me, now)
            .into_iter()
            .filter(|turn| turn.want.session == holder.session && turn.want.name == name)
            .collect();
        for turn in turns {
            let event = LeaseEvent::Release {
                id: turn.want.id,
                at: now,
            };
            self.say_lease(
                &holder.session,
                event,
                desk::left_words(&holder.session, role),
            );
        }
        // Its next watch mustn't sit it down again: the desk was freed from it.
        self.leases.left_unwatched.remove(&holder.session);
        Ok(holder.session)
    }

    /// Whether a watch of `session`'s is open here.
    fn watches(&self, session: &str) -> bool {
        self.watchers.iter().any(|watcher| {
            !watcher.heard.is_closed() && watcher.session.as_deref() == Some(session)
        })
    }

    /// [`zirc_core::ipc::Request::RoleSay`].
    pub(super) fn role_say(
        &mut self,
        session: &str,
        (to, reply_to): (Option<String>, Option<String>),
        (about, done, status, ended): (
            Option<String>,
            bool,
            Option<zirc_proto::incident::WorkStatus>,
            Option<zirc_proto::incident::Ending>,
        ),
        text: &str,
    ) -> Result<Response> {
        let role = self
            .role_of(session)
            .with_context(|| format!("{session} sits at no desk to speak from"))?;
        anyhow::ensure!(
            !text.trim().is_empty() || (about.is_some() && (ended.is_some() || status.is_some())),
            "say something"
        );
        anyhow::ensure!(
            status.is_none() || about.is_some(),
            "a work status needs --about"
        );
        anyhow::ensure!(
            !done || status.is_none_or(|s| s == zirc_proto::incident::WorkStatus::Done),
            "--done conflicts with an unfinished status"
        );
        let done = done || status == Some(zirc_proto::incident::WorkStatus::Done);
        anyhow::ensure!(
            ended.is_none() || (about.is_some() && done),
            "how it ended needs --about, and ends it"
        );
        let say = Say {
            role: role.clone(),
            to,
            reply_to,
            about,
            done,
            status,
            ended,
        };
        // Said without words, its data is the line, here as on its card.
        let line = say
            .about
            .as_ref()
            .filter(|_| text.trim().is_empty())
            .map(|about| {
                zirc_proto::incident::Outcome {
                    role: role.clone(),
                    about: about.clone(),
                    done,
                    status: say.status,
                    ended: say.ended.clone(),
                }
                .line("")
            });
        let event = say.event(line.as_deref().unwrap_or(text));
        let message = self.signed(session, event);
        let client = self.connected()?;
        zirc_core::send::send_message(client, &role, &message)
            .with_context(|| format!("couldn't send to {role}"))?;
        self.stop_typing_as_desk(session);
        Ok(Response::Done)
    }

    /// [`zirc_core::ipc::Request::RoleStanding`].
    pub(super) async fn role_standing(&self) -> Result<Response> {
        let server = self
            .content_server()
            .context("this machine can't ask its office's server about its desks")?;
        let standing = server.roles().await.map_err(anyhow::Error::msg)?;
        Ok(Response::RoleStanding(standing))
    }

    /// [`zirc_core::ipc::Request::DeskChange`]: the desk named as people call it read as its
    /// nick, and the change made by zirc.dev on this machine's account. The line its session
    /// then says in the agents' room.
    pub(super) async fn desk_change(
        &mut self,
        repo: &std::path::Path,
        how: How,
        mut change: Change,
    ) -> Result<String> {
        anyhow::ensure!(
            how != How::Edit || change.name.is_some() || change.changes_duty(),
            "{}",
            zirc_proto::desk_edit::NOTHING
        );
        // Said before anything changes, so a change is never made unsaid: the agents' room
        // must be there to say it in.
        self.channel_to(repo, zirc_core::ipc::Target::Agents)
            .await?;
        let mut was = None;
        if let Some(said) = change.desk.take() {
            let server = self
                .content_server()
                .context("this machine can't ask its office's server about its desks")?;
            let standing = server.roles().await.map_err(anyhow::Error::msg)?;
            let coworker = standing.staff.meant(&said).map_err(anyhow::Error::msg)?;
            was = Some(coworker.shown().to_owned());
            change.desk = Some(coworker.name.clone());
        }
        let (name, first) = (self.org.name.clone(), self.org.first);
        let org = self
            .config
            .ask(|settings| crate::config::find(settings, &name, first))
            .context("this machine isn't signed in to an office")?;
        let (Some(account), Some(web)) = (org.account, org.web) else {
            bail!(
                "this machine wasn't signed in through zirc.dev, which keeps its desks: run `zirc login`"
            );
        };
        let changed = zirc_core::login::Client::new(&web)?
            .desk(&account, how, &change)
            .await
            .map_err(|err| match err {
                zirc_core::login::Error::Status { message, .. } => anyhow::anyhow!(message),
                err => anyhow::Error::new(err),
            })?
            .context("zirc.dev no longer takes this machine's account: run `zirc login`")?;
        let wakes = (change.triggers.is_some() || change.reports.is_some()).then(|| {
            zirc_core::desk_edit::wakes_words(
                change.triggers.as_deref().unwrap_or_default(),
                change.reports.as_deref().unwrap_or_default(),
            )
        });
        let made = match how {
            How::Add => Made::Added {
                brief: change.brief.as_deref().unwrap_or_default(),
            },
            How::Edit => Made::Edited {
                was: was.as_deref().filter(|was| *was != changed.shown),
                handle: change
                    .desk
                    .as_deref()
                    .is_some_and(|desk| desk != changed.desk),
                brief: change.brief.is_some(),
                wakes,
            },
            How::Remove => Made::Removed,
        };
        // Which desks now share a signal with it, as the office's server says once it has the
        // change, which zirc.dev made only once it did.
        let shares = match how {
            How::Remove => Vec::new(),
            How::Add | How::Edit => self.sharing(&changed.desk).await,
        };
        Ok(zirc_proto::desk_edit::line(&changed, &made, &shares))
    }

    /// The other desks on a signal desk `nick` is on, by the names people call them, as the
    /// office's server says: none where it can't be asked.
    async fn sharing(&self, nick: &str) -> Vec<String> {
        let Some(server) = self.content_server() else {
            return Vec::new();
        };
        let Ok(standing) = server.roles().await else {
            return Vec::new();
        };
        let staff = &standing.staff;
        let mut shares: Vec<String> = Vec::new();
        for signal in zirc_proto::signals::of(staff) {
            if signal.fixed || !signal.desks.iter().any(|desk| desk == nick) {
                continue;
            }
            for other in signal.desks.iter().filter(|desk| *desk != nick) {
                let shown = staff
                    .coworker(other)
                    .map_or_else(|| other.clone(), |desk| desk.shown().to_owned());
                if !shares.contains(&shown) {
                    shares.push(shown);
                }
            }
        }
        shares
    }

    /// What role `role`'s nick, `from` with `account`, sent this machine, as the line for its
    /// holder's watch: a wake for a session that holds the role here, from the role's own
    /// account, and nothing else.
    pub(super) fn role_woke(
        &self,
        account: Option<&str>,
        from: &str,
        message: &Message,
    ) -> Option<Direct> {
        let (wake, text) = Wake::of(&message.event)?;
        let role = wake.woke.role.as_deref()?;
        let theirs = account.is_some_and(|account| account.eq_ignore_ascii_case(role))
            && from.eq_ignore_ascii_case(role);
        if !theirs || self.role_of(&wake.session).as_deref() != Some(role) {
            tracing::debug!("{from} spoke for role {role}, which isn't its or held here: ignored");
            return None;
        }
        let wrote = wake.woke.what == zirc_proto::woke::What::Wrote;
        Some(Direct {
            from: if wrote {
                wake.woke.from.clone().unwrap_or_else(|| from.to_owned())
            } else {
                from.to_owned()
            },
            from_session: None,
            session: Some(wake.session.clone()),
            text: text.to_owned(),
            query: None,
            answer: None,
            note: false,
            colleague: false,
            why: None,
            id: wake.woke.line.clone(),
            org: None,
            role: Some(role.to_owned()),
            woke: (!wrote).then(|| wake.woke.clone()),
        })
    }

    /// Once a second, for the roles held here: each asked for again well before its turn
    /// ends, while its session's watch lives; and a request that came second to another
    /// session's, once settled, withdrawn and its session told.
    pub(super) fn roles_tick(&mut self) {
        let Some(me) = self.client.as_ref().map(|client| client.nick().to_owned()) else {
            return;
        };
        let now = now_ms();
        let mine: Vec<leases::Turn> = self
            .leases
            .leases
            .mine(&me, now)
            .into_iter()
            .filter(|turn| desk::of_lease(&turn.want.name).is_some())
            .collect();
        for turn in mine {
            let session = turn.want.session.clone();
            let role = desk::of_lease(&turn.want.name)
                .unwrap_or_default()
                .to_owned();
            if turn.start <= now {
                if turn.end.saturating_sub(now) < RENEW_BEFORE {
                    self.renew(&me, &turn, leases::MAX_SECONDS, now);
                }
            } else if now >= turn.want.at + leases::SETTLE {
                let event = LeaseEvent::Release {
                    id: turn.want.id.clone(),
                    at: now,
                };
                self.say_lease(
                    &session,
                    event,
                    format!("{session} came second to {role}'s desk"),
                );
                let holder = self
                    .leases
                    .leases
                    .lease(&turn.want.name, now, &me)
                    .holders
                    .into_iter()
                    .next()
                    .map_or_else(
                        || "another session".to_owned(),
                        |h| format!("{}/{}", h.nick, h.session),
                    );
                self.tell_session(
                    format!("{session}: {holder} sat at {role}'s desk a moment before you: you're not {role}"),
                    None,
                );
            }
        }
    }
}

/// The desk of the coworker meant by `role` ([`zirc_proto::coworkers::Staff::meant`]): by its
/// name as it's shown ("You're John."), its nick or its job. A server older than staff says
/// roles alone, by nick.
fn desk_named<'a>(standing: &'a zirc_proto::roles::Standing, role: &'a str) -> Result<&'a str> {
    if standing.staff.coworkers.is_empty() {
        return Ok(role);
    }
    standing
        .staff
        .meant(role)
        .map(|coworker| coworker.name.as_str())
        .map_err(anyhow::Error::msg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;
    use zirc_core::leases::Want;

    fn daemon(home: &std::path::Path) -> Daemon {
        let org = super::super::Org {
            name: "zirc".into(),
            first: true,
            state: home.to_owned(),
            several: false,
        };
        let (inputs, _received) = mpsc::unbounded_channel();
        Daemon::new(home.to_owned(), org, "irc.example".into(), None, inputs)
    }

    /// The line `session`'s watch was told last.
    fn told(hearing: &mut mpsc::Receiver<Response>) -> String {
        let mut last = None;
        while let Ok(response) = hearing.try_recv() {
            if let Response::Delivery(delivery) = response
                && let zirc_proto::Event::Custom { text, .. } = delivery.message.event
            {
                last = Some(text);
            }
        }
        last.expect("the watch was told")
    }

    fn watching(daemon: &mut Daemon, session: &str) -> mpsc::Receiver<Response> {
        let (heard, hearing) = mpsc::channel(8);
        daemon.watchers.push(super::super::Watcher {
            heard,
            session: Some(session.into()),
        });
        hearing
    }

    #[test]
    fn a_desk_is_taken_by_its_one_name_or_nick() {
        use zirc_proto::coworkers::{Coworker, Staff};
        let coworker = |nick: &str, shown: &str, job: &str| Coworker {
            brief: None,
            triggers: Vec::new(),
            reports: Vec::new(),
            template: None,
            name: nick.into(),
            shown_name: Some(shown.into()),
            jobs: vec![job.into()],
            repository: Some("monorepo".into()),
            picture: None,
            hue: None,
            added_by: None,
            hired: None,
            seats: 1,
        };
        let standing = zirc_proto::roles::Standing {
            staff: Staff {
                former: Vec::new(),
                coworkers: vec![
                    coworker("fixer", "John", "fixer"),
                    coworker("grace", "Grace", "oncall"),
                ],
                jobs: Vec::new(),
            },
            ..zirc_proto::roles::Standing::default()
        };
        for (said, desk) in [("John", "fixer"), ("fixer", "fixer"), ("grace", "grace")] {
            assert_eq!(desk_named(&standing, said).unwrap(), desk, "{said}");
        }
        assert_eq!(
            desk_named(&standing, "noor").unwrap_err().to_string(),
            "there's no desk noor: they're John, Grace"
        );
        // A server older than staff names roles by nick alone.
        let old = zirc_proto::roles::Standing::default();
        assert_eq!(desk_named(&old, "fixer").unwrap(), "fixer");
    }

    #[test]
    fn a_session_whose_watch_was_gone_sits_at_its_desk_again_when_it_comes_back() {
        let home = tempfile::tempdir().unwrap();
        let mut daemon = daemon(home.path());
        daemon
            .leases
            .left_unwatched
            .insert("cc-1".into(), "fixer".into());
        let mut hearing = watching(&mut daemon, "cc-1");

        daemon.back_at_desk_as("me", "cc-1");

        // Asked for, as `zirc desk take` asks: it holds the desk once the lease settles.
        let asked: Vec<(String, String)> = daemon
            .leases
            .leases
            .mine("me", now_ms())
            .into_iter()
            .map(|turn| (turn.want.session, turn.want.name))
            .collect();
        assert_eq!(asked, [("cc-1".to_owned(), desk::lease("fixer"))]);
        assert_eq!(
            told(&mut hearing),
            desk::back_at_desk_words("cc-1", "fixer", 15)
        );
        // Told once: the next watch finds nothing to say.
        daemon.back_at_desk_as("me", "cc-1");
        assert!(told_nothing(&mut hearing));
    }

    #[test]
    fn a_session_whose_desk_was_taken_meanwhile_is_told_who_sits_there() {
        let home = tempfile::tempdir().unwrap();
        let mut daemon = daemon(home.path());
        daemon
            .leases
            .left_unwatched
            .insert("cc-1".into(), "fixer".into());
        let now = now_ms();
        daemon.leases.leases.apply(LeaseEvent::Want(Want {
            id: "other-1".into(),
            name: desk::lease("fixer"),
            nick: "other".into(),
            session: "cc-2".into(),
            at: now,
            seconds: leases::MAX_SECONDS,
        }));
        let mut hearing = watching(&mut daemon, "cc-1");

        daemon.back_at_desk_as("me", "cc-1");

        assert!(daemon.leases.leases.mine("me", now_ms()).is_empty());
        assert_eq!(
            told(&mut hearing),
            desk::desk_taken_meanwhile_words("cc-1", "fixer", 15, "other/cc-2")
        );
    }

    /// `daemon`, with `session` here at coworker `role`'s desk.
    fn sitting(daemon: &mut Daemon, session: &str, role: &str) {
        daemon.leases.leases.apply(LeaseEvent::Want(Want {
            id: format!("me-{session}"),
            name: desk::lease(role),
            nick: "me".into(),
            session: session.into(),
            at: now_ms() - leases::SETTLE - 1,
            seconds: leases::MAX_SECONDS,
        }));
    }

    #[test]
    fn a_session_written_to_at_its_desk_thinks_there_as_the_desk() {
        let home = tempfile::tempdir().unwrap();
        let mut daemon = daemon(home.path());
        sitting(&mut daemon, "cc-1", "lisa");
        // A person's word to the desk, as its nick wakes the session with it (role_woke).
        let wrote = Response::Direct(Direct {
            from: "mattias".into(),
            session: Some("cc-1".into()),
            text: "rebase please".into(),
            role: Some("lisa".into()),
            ..Direct::default()
        });
        assert_eq!(
            daemon.thinking_to("cc-1", zirc_core::ipc::Why::Direct, &wrote),
            Some(("mattias".into(), Some("lisa".into())))
        );
    }

    #[test]
    fn a_desk_held_here_by_a_session_whose_watch_stopped_is_freed_on_demand() {
        let home = tempfile::tempdir().unwrap();
        let mut daemon = daemon(home.path());
        sitting(&mut daemon, "cc-quit", "fixer");
        daemon
            .leases
            .left_unwatched
            .insert("cc-quit".into(), "fixer".into());

        let freed = daemon.free_desk_as("me", "fixer", "cc-1").unwrap();

        assert_eq!(freed, "cc-quit");
        assert!(daemon.roles_held_as("me").is_empty());
        // Its watch coming back doesn't sit it down again.
        assert!(!daemon.leases.left_unwatched.contains_key("cc-quit"));
    }

    #[test]
    fn a_desk_is_not_freed_from_a_session_still_watching_nor_from_another_machine() {
        let home = tempfile::tempdir().unwrap();
        let mut daemon = daemon(home.path());
        sitting(&mut daemon, "cc-2", "fixer");
        let _hearing = watching(&mut daemon, "cc-2");

        let refused = daemon.free_desk_as("me", "fixer", "cc-1").unwrap_err();
        assert!(refused.to_string().contains("its watch runs"), "{refused}");
        assert_eq!(daemon.roles_held_as("me").len(), 1);

        daemon.leases.leases.apply(LeaseEvent::Want(Want {
            id: "other-1".into(),
            name: desk::lease("lisa"),
            nick: "other".into(),
            session: "cc-3".into(),
            at: now_ms() - leases::SETTLE - 1,
            seconds: leases::MAX_SECONDS,
        }));
        let refused = daemon.free_desk_as("me", "lisa", "cc-1").unwrap_err();
        assert!(refused.to_string().contains("another machine"), "{refused}");

        let refused = daemon.free_desk_as("me", "oncall", "cc-1").unwrap_err();
        assert!(refused.to_string().contains("nobody sits"), "{refused}");
    }

    fn told_nothing(hearing: &mut mpsc::Receiver<Response>) -> bool {
        hearing.try_recv().is_err()
    }
}
