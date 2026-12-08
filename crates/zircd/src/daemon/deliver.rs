//! What each watch hears, and why: deliveries to watching sessions, what's kept for one
//! that isn't watching, and the reasons a line concerns a session.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ops::ControlFlow;
use std::time::Duration;

use tokio::sync::mpsc;
use zirc_core::clashes::Meets;
use zirc_core::ipc::{Delivery, Response, Why, Worktree};
use zirc_core::sessions::LANDING_KIND;
use zirc_core::{decisions, paths, presence};
use zirc_irc::Client;
use zirc_proto::decision::Decision;
use zirc_proto::{Event, Message};

use crate::activity;

use super::{
    Daemon, MISSED, MISSED_FOR, WATCHER_SESSION, Watched, answered_concerns, channel_of,
    direct_concerns, lands_under, later, mentions, now, read_saved, routine, wakes,
};

/// Whether `kept` and `response` tell of the same thing said: by the id the server gave it
/// when both have one, and otherwise, for what's said in a channel, by where, who and what.
/// What this machine's own session says is told here at once, before the server gives it an
/// id, and comes with one in what's replayed after a restart.
fn same_said(kept: &Response, response: &Response) -> bool {
    match (kept, response) {
        (Response::Delivery(kept), Response::Delivery(said)) => match (&kept.id, &said.id) {
            (Some(kept), Some(said)) => kept == said,
            _ => {
                kept.channel.eq_ignore_ascii_case(&said.channel)
                    && kept.message.session == said.message.session
                    && kept.message.event == said.message.event
            }
        },
        (Response::Direct(kept), Response::Direct(said)) => kept.id.is_some() && kept.id == said.id,
        _ => false,
    }
}

/// A woken session shown thinking: where, and the desk it sits at when it's thinking as the
/// desk ([`Daemon::thinking_to`]).
type Thinking = (String, (String, Option<String>));

/// How long zircd shows a woken session as thinking, at most: `zirc thinking`'s default.
fn thinking_seconds() -> u64 {
    zirc_core::time::duration(zirc_core::ipc::THINKING_FOR).expect("THINKING_FOR is a duration")
}

/// What's kept for the sessions with no watch open, as it's saved: by session, each line
/// with when it was kept, in seconds since the Unix epoch.
type SavedMissed = BTreeMap<String, Vec<(u64, Response)>>;

impl Daemon {
    /// Tells every watcher, each with why it concerns the session watching, if it does.
    pub(super) fn tell_watchers(&mut self, response: &Response) {
        self.keep_said(response);
        self.settled_heard(response);
        // An intent's renewal is only noted as told, to whomever it touches: it's no news
        // to anyone, no watch's line, and wakes nobody (zirc_proto::renewal).
        if let Response::Delivery(delivery) = response
            && let Some(intent) = zirc_proto::renewed(&delivery.message.event)
        {
            let mut said = delivery.clone();
            said.message.event = intent;
            self.stale_intent(&Response::Delivery(said));
            return;
        }
        let stale = self.stale_intent(response);
        self.telling += 1;
        let mut reasons = self.live_reasons(response, &stale);
        // Told another's branch changes its files, a session waits for it to land.
        self.follow_branches(response, &reasons);
        self.hold_reports(response, &mut reasons);
        self.hold(response, &mut reasons, Why::Intent, Self::quiet_intent);
        self.hold(response, &mut reasons, Why::Landing, Self::quiet_landing);
        self.hold(response, &mut reasons, Why::Overlap, |_, response, _| {
            super::fit::noted_overlap(response)
        });
        self.gate_wakes(response, &mut reasons);
        // Before what waited is taken: a state fine again takes back its note that it broke.
        let waking: BTreeSet<String> = self
            .watchers
            .iter()
            .zip(&reasons)
            .filter_map(|(watcher, why)| why.and(watcher.session.clone()))
            .collect();
        self.note_quietly(response, &waking);
        let mut waited = self.waited_for(&reasons);
        let woken: Vec<(String, Why)> = self
            .watchers
            .iter()
            .zip(&reasons)
            .filter(|(watcher, _)| watcher.reachable())
            .filter_map(|(watcher, why)| Some((watcher.session.clone()?, (*why)?)))
            .collect();
        self.say_told(response, &woken);
        let automatic = wakes::automatic(response);
        let line = wakes::Line::of(response, self.owner.as_deref());
        // Each wake's line where people see it, said once every watcher has heard what woke it.
        // Each wake counted and recorded, and said nowhere: no line says a wake (the user's
        // choice, 3 Dec 2026: "the message line itself is not needed"); `zirc wakes
        // --session` and an agent's page list them.
        let thinking = self.thinking_for(&woken, response);
        for (session, why) in woken {
            let line = self.line_said(line.clone(), &session, why, response);
            self.woke(&session, why, automatic, line);
            self.heard_now(&session, response);
        }
        self.awaits_heard(response);
        let dressed: Vec<Response> = self
            .watchers
            .iter()
            .zip(&reasons)
            .map(|(watcher, why)| self.dressed(response, *why, watcher.session.as_deref()))
            .collect();
        self.keep_recent_wakes(&reasons, &dressed);
        let reasons = reasons.into_iter().zip(dressed);
        // A watcher that can't keep up misses messages rather than stalling the daemon.
        for (watcher, (why, dressed)) in self.watchers.iter().zip(reasons) {
            if why.is_some()
                && let Some(earlier) = watcher
                    .session
                    .as_ref()
                    .and_then(|session| waited.remove(session))
            {
                for response in earlier {
                    let _ = watcher.heard.try_send(response);
                }
            }
            // A note is for its session's watch alone, even with `--all`.
            if why.is_none()
                && watcher.session.is_some()
                && matches!(response, Response::Direct(direct) if direct.note)
            {
                continue;
            }
            let _ = watcher.heard.try_send(dressed);
        }
        // After the line itself: a failed landing's session hears the gotchas that fit it.
        self.gotchas_after_landing(response);
        // One that hung up is dropped, but never while a line is being told: telling one
        // can say another (a landing's `done:`, a wake's own line), and each watcher's
        // reason for the first is found by its place among them.
        self.telling -= 1;
        if self.telling == 0 {
            self.watchers.retain(|watcher| !watcher.heard.is_closed());
        }
        // Kept for the sessions that have watched, while none of their watches is open.
        // A watch that fell behind and dropped this line doesn't count as one.
        let watching: BTreeSet<&str> = self
            .watchers
            .iter()
            .filter(|watcher| watcher.reachable())
            .filter_map(|watcher| watcher.session.as_deref())
            .collect();
        let away: Vec<String> = self
            .missed
            .keys()
            .filter(|session| !watching.contains(session.as_str()))
            .cloned()
            .collect();
        self.keep_missed(response, &stale, away);
        self.broadcast_told(response);
        self.say_trips();
        self.show_thinking(thinking);
    }

    /// Why each reachable watch needs `response`. A closed or full watch must not consume
    /// background context or count a live wake: its session's missed-message path keeps
    /// what it couldn't hear instead. Keep one entry per watcher, including those skipped.
    fn live_reasons(&self, response: &Response, stale: &BTreeSet<String>) -> Vec<Option<Why>> {
        self.watchers
            .iter()
            .map(|watcher| {
                if watcher.reachable() {
                    self.news_why(response, watcher.session.as_deref(), stale)
                } else {
                    None
                }
            })
            .collect()
    }

    /// Keeps what woke each session, as its watch is told it (`dressed`, by `reasons`), for
    /// `zirc wakes --session`.
    fn keep_recent_wakes(&mut self, reasons: &[Option<Why>], dressed: &[Response]) {
        let now = super::now();
        for (watcher, (why, told)) in self.watchers.iter().zip(reasons.iter().zip(dressed)) {
            if let (Some(session), Some(_)) = (&watcher.session, why) {
                self.recent_wakes.keep(session, now, told.clone());
            }
        }
    }

    /// Where each of the sessions `woken` by `response` is shown as thinking
    /// ([`Daemon::thinking_to`]).
    fn thinking_for(&self, woken: &[(String, Why)], response: &Response) -> Vec<Thinking> {
        woken
            .iter()
            .filter_map(|(session, why)| {
                Some((session.clone(), self.thinking_to(session, *why, response)?))
            })
            .collect()
    }

    /// Shows each of `thinking`'s sessions as thinking, where it's going to answer.
    fn show_thinking(&mut self, thinking: Vec<Thinking>) {
        for (session, (to, desk)) in thinking {
            if let Err(err) = self.start_typing(session, (&to, desk), thinking_seconds()) {
                tracing::debug!("couldn't show a session thinking: {err:#}");
            }
        }
    }

    /// Takes in what was kept for sessions with no watch open before zircd last stopped,
    /// while it's no older than zircd keeps it: a restart, as for an update, lost a stopped
    /// session's direct messages, though the person who sent them was told nothing (a
    /// user's review, 22 Nov 2026).
    pub(super) fn restore_missed(&mut self) {
        let Some(saved) = read_saved::<SavedMissed>(&paths::missed(&self.org.state)) else {
            return;
        };
        let (at, clock) = (now(), self.clock.now());
        for (session, kept) in saved {
            let kept: VecDeque<_> = kept
                .into_iter()
                .filter_map(|(then, response)| {
                    let age = Duration::from_secs(at.saturating_sub(then));
                    (age < MISSED_FOR).then(|| (clock.checked_sub(age).unwrap_or(clock), response))
                })
                .collect();
            if !kept.is_empty() {
                self.missed.insert(session, kept);
            }
        }
    }

    /// Saves what's kept for sessions with no watch open, for after a restart: in a file
    /// only this machine's user reads, as it holds what was said to them.
    fn save_missed(&self) {
        let (at, clock) = (now(), self.clock.now());
        let saved: SavedMissed = self
            .missed
            .iter()
            .filter(|(_, kept)| !kept.is_empty())
            .map(|(session, kept)| {
                let kept = kept
                    .iter()
                    .map(|(then, response)| {
                        let age = clock.saturating_duration_since(*then).as_secs();
                        (at.saturating_sub(age), response.clone())
                    })
                    .collect();
                (session.clone(), kept)
            })
            .collect();
        let json = serde_json::to_string(&saved).expect("what was missed serializes");
        if let Err(err) = paths::write_private(&paths::missed(&self.org.state), &json) {
            tracing::warn!("couldn't save what sessions missed: {err}");
        }
    }

    /// Keeps `response` for each of the `away` sessions it concerns, to tell them when they
    /// watch again.
    pub(super) fn keep_missed(
        &mut self,
        response: &Response,
        stale: &BTreeSet<String>,
        away: Vec<String>,
    ) {
        let now = self.clock.now();
        let mut kept = false;
        for session in away {
            let Some(why) = self.news_why(response, Some(&session), stale) else {
                continue;
            };
            if (why == Why::Mention
                && (later::waits(response) || self.broadcast_waits(response, &session)))
                || (why == Why::Topic && later::agent_chatter(response))
            {
                self.keep_for_later(&session, response, why);
                continue;
            }
            if why == Why::Intent && self.quiet_intent(response, &session) {
                let dressed = self.dressed(response, Some(why), Some(&session));
                self.keep_for_later(&session, &dressed, why);
                continue;
            }
            // Kept already: what was said just before a restart is kept from before it, and
            // comes again in what's replayed after it.
            if self
                .missed
                .get(&session)
                .is_some_and(|missed| missed.iter().any(|(_, kept)| same_said(kept, response)))
            {
                continue;
            }
            let dressed = self.dressed(response, Some(why), Some(&session));
            let missed = self.missed.entry(session).or_default();
            missed.retain(|(at, _)| now.duration_since(*at) < MISSED_FOR);
            missed.push_back((now, dressed));
            while missed.len() > MISSED {
                missed.pop_front();
            }
            kept = true;
        }
        if kept {
            self.save_missed();
        }
    }

    /// Tells a watch `session` just started what concerned the session while none of its
    /// watches was open, as between one ending and the next starting, between a line before
    /// and a line after.
    pub(super) fn catch_up(&mut self, heard: &mpsc::Sender<Response>, session: &str) {
        let now = self.clock.now();
        let kept = self
            .missed
            .insert(session.to_owned(), VecDeque::new())
            .unwrap_or_default();
        if !kept.is_empty() {
            self.save_missed();
        }
        let missed: Vec<Response> = kept
            .into_iter()
            .filter(|(at, _)| now.duration_since(*at) < MISSED_FOR)
            .map(|(_, response)| response)
            .filter(|response| !self.stale_lease_notice(response))
            .collect();
        if missed.is_empty() {
            return;
        }
        if self.catch_up_held(session, &missed) {
            return;
        }
        // Attach background context only once a current wake survives filtering. Taking
        // it when the wake arrived left a digest alone after a lease was released, and
        // that digest's header woke the next one-shot watch for nothing.
        let earlier = self.take_later(session);
        // Answers, reactions and direct messages say no channel: the header goes in the
        // organisation's when nothing kept does. Dropping them for want of one lost a
        // request's answer that came between two watches.
        let channel = missed
            .iter()
            .chain(&earlier)
            .find_map(channel_of)
            .unwrap_or(zirc_core::project::ORG_CHANNEL)
            .to_owned();
        let me = self.client.as_ref().map(|client| client.nick().to_owned());
        let say = |body: String| {
            Response::Delivery(Delivery {
                why: Some(Why::Mention),
                ..Delivery::new(
                    channel.clone(),
                    me.clone().unwrap_or_default(),
                    Message::new(WATCHER_SESSION, Event::Text { body }),
                )
            })
        };
        let _ = heard.try_send(say(format!(
            "{session}: while no watch of yours ran, {} concerned you:",
            match missed.len() {
                1 => "this".to_owned(),
                n => format!("these {n}"),
            }
        )));
        for response in earlier.iter().chain(&missed) {
            let _ = heard.try_send(response.clone());
        }
        let _ = heard.try_send(say(format!("{session}: that's what you missed")));
        // A replay wakes a one-shot watch too. Keep its actual triggers in `zirc wakes`,
        // which otherwise showed only live deliveries and hid these extra wake-ups.
        let at = super::now();
        for response in &missed {
            self.recent_wakes.keep(session, at, response.clone());
        }
        self.say_seen(&missed);
    }

    /// Which of `paths`, which someone intends to change, touch what `session` on `me` has
    /// changed in `channel`, `mine`, or has said it's about to change.
    pub(super) fn shared_with_mine(
        &self,
        channel: &str,
        me: &str,
        session: Option<&str>,
        mine: &BTreeSet<&str>,
        paths: &[String],
    ) -> Vec<String> {
        let intended: Vec<String> = self
            .presence
            .intents(channel, now())
            .into_iter()
            .filter(|intent| intent.nick == me && session == Some(intent.session.as_str()))
            .flat_map(|intent| intent.paths)
            .collect();
        let mine: Vec<&str> = mine
            .iter()
            .copied()
            .chain(intended.iter().map(String::as_str))
            .collect();
        presence::touching(paths, &mine)
    }

    /// What `session` works on in the repositories of `channel`.
    pub(super) fn session_paths(&self, channel: &str, session: &str) -> BTreeSet<String> {
        self.repos
            .values()
            .filter(|watched| watched.sessions.contains(session))
            .filter(|watched| watched.scope == channel)
            .flat_map(|watched| watched.paths_of(session))
            .collect()
    }

    /// [`Daemon::why`], but for an intent among `stale`'s, which tells the session nothing
    /// new ([`Daemon::stale_intent`]).
    pub(super) fn news_why(
        &self,
        heard: &Response,
        session: Option<&str>,
        stale: &BTreeSet<String>,
    ) -> Option<Why> {
        let why = self.why(heard, session)?;
        let old = matches!(why, Why::Intent) && session.is_some_and(|s| stale.contains(s));
        (!old).then_some(why)
    }

    /// Why `heard` concerns `session`, if it does, so its watcher wakes only for what needs
    /// it: overlaps with its paths, messages to it or this machine, posts that name it, its
    /// paths, or a topic it's in, and pushes that change its paths on the
    /// branch it'll rebase onto. Its own posts come back without a reason.
    pub(super) fn why(&self, heard: &Response, session: Option<&str>) -> Option<Why> {
        let me = self.client.as_ref().map(|client| client.nick().to_owned());
        let me = me.as_deref().unwrap_or_default();
        let anyone = session.is_none();
        match heard {
            Response::Delivery(delivery) => self.why_delivered(delivery, me, session),
            Response::Direct(direct) => direct_concerns(direct, session),
            Response::Reaction(reaction) => self.reacted_to(reaction, me, session).or_else(|| {
                session
                    .is_some_and(|session| self.awaits.reaction_wakes(session, reaction))
                    .then_some(Why::ReactionAwaited)
            }),
            Response::Answered(answered) => answered_concerns(answered, session),
            // With the branch the session built on, in its files alone, there's nothing to
            // ask: it's what it built on.
            Response::Overlap(overlap)
                if overlap.pushed.is_none()
                    && session.is_some_and(|s| self.awaits.in_its_base(s, &overlap.paths)) =>
            {
                None
            }
            // Another's work in a session's files, on another machine or in another
            // worktree here: it hears unless the lines are apart, which merge on their own,
            // or the two settled ([`Daemon::overlap_news`]). The person here hears it all.
            Response::Overlap(overlap) => {
                let mine = self.paths_in(&overlap.channel, session);
                // A push's lines were compared with a worktree's work, committed too.
                let its = overlap.pushed.is_some()
                    || overlap
                        .paths
                        .iter()
                        .any(|path| mine.contains(path.as_str()));
                (its && session.is_none_or(|session| self.overlap_news(heard, me, session)))
                    .then_some(Why::Overlap)
            }
            Response::LocalOverlap(_) => (anyone
                || session.is_some_and(|session| self.overlap_news(heard, me, session)))
            .then_some(Why::Overlap),
            _ => None,
        }
    }

    /// The repositories `session` works in that `channel` is of; for a watcher that isn't a
    /// session, such as the machine's person, all of them. A session no repository was added
    /// with works in none: it hears what names it, not every worktree's news.
    fn watched_in(&self, channel: &str, session: Option<&str>) -> Vec<&Watched> {
        self.repos
            .values()
            .filter(|watched| session.is_none_or(|s| watched.sessions.contains(s)))
            .filter(|watched| watched.scope == channel)
            .collect()
    }

    /// The paths `session` is changing in `channel`'s repositories; for the person here,
    /// every worktree's.
    pub(super) fn paths_in(&self, channel: &str, session: Option<&str>) -> BTreeSet<String> {
        match session {
            Some(session) => self.session_paths(channel, session),
            None => self
                .watched_in(channel, None)
                .into_iter()
                .flat_map(|watched| watched.snapshot.dirty.clone())
                .collect(),
        }
    }

    /// Why a message heard in a channel concerns `session`, if it does ([`Self::why`]).
    fn why_delivered(&self, delivery: &Delivery, me: &str, session: Option<&str>) -> Option<Why> {
        // `@everyone` is how a post reaches every session on purpose. The machine and its
        // owner are named by what's for the person here, such as CI saying what it did for
        // them: news to every session on the machine at once, so to none of them.
        // `@everyone` reaches every session only from a post's own words (below): never
        // from a decision's quote, a card, a request or any event that carries text.
        let names: Vec<&str> = match session {
            Some(session) => vec![session],
            None => [Some(me), self.owner.as_deref()]
                .into_iter()
                .flatten()
                .collect(),
        };
        // A line in `#agents` is its repository's, but only what names a session in it is
        // news.
        let home = delivery.scope();
        let channel = home.as_str();
        if delivery.from == me && session == Some(delivery.message.session.as_str()) {
            return None;
        }
        // This machine's own notices, such as a worktree gone, are for whom they name:
        // their words, a path among them, are no other session's news. One addressed to a
        // session, `cc-b: you've started changing web, where gotchas…`, is that session's
        // alone: the gotchas it passes on name who learnt them, which woke those sessions
        // for another's news (three times in one session, 11 Nov 2026).
        if delivery.from == me
            && delivery.message.session == WATCHER_SESSION
            && let Event::Text { body } = &delivery.message.event
        {
            if let (Some(session), Some((to, _))) = (session, zirc_proto::addressed(body)) {
                return to.eq_ignore_ascii_case(session).then_some(Why::Mention);
            }
            return mentions(body, &names).then_some(Why::Mention);
        }
        // A gotcha is for whoever changes its paths later, when zircd tells it them; its
        // retiring is no one's news either, nor the team's hints changing, which zircd reads.
        // Nor a wake's own line or an overlap settled, which are for people to see: a wake
        // that woke another would never end. Nor a report to a role, whose holder the
        // tenant's sidecar wakes once for each thing reported, however often it is. Nor
        // a coworker's word on what it did about one, which is for its card. Desk events
        // have their own delivery: a seating announcement naming its session is no mention.
        if let Event::Custom { kind, .. } = &delivery.message.event
            && (zirc_core::gotchas::is_kind(kind)
                || kind == zirc_proto::hints::CHANGED_KIND
                || zirc_proto::woke::is_kind(kind)
                || zirc_proto::desk::is_kind(kind)
                || zirc_proto::job_report::is_kind(kind)
                || zirc_proto::incident::is_kind(kind))
        {
            return None;
        }
        if let ControlFlow::Break(settled) = self.why_awaited(delivery, channel, session, &names) {
            return settled;
        }
        // CI's landing or deploy for another machine's session is no news to one of ours of
        // the same id: a session's id is unique only on its machine. What's waited on by its
        // branch or build woke it above.
        if session.is_some() && ci_for_another_machine(delivery, me) {
            return None;
        }
        let mine = self.paths_in(channel, session);
        let mine: BTreeSet<&str> = mine.iter().map(String::as_str).collect();
        match &delivery.message.event {
            Event::Text { body } | Event::Custom { text: body, .. } => {
                self.why_said(delivery, body, channel, session, &names, &mine)
            }
            // One that's ended, as a withdrawn one, is nobody's news.
            Event::Intent {
                expires: Some(expires),
                ..
            } if *expires <= now() => None,
            Event::Intent { summary, paths, .. } => {
                if self
                    .shared_with_mine(channel, me, session, &mine, paths)
                    .is_empty()
                {
                    mentions(summary, &names).then_some(Why::Mention)
                } else {
                    Some(Why::Intent)
                }
            }
            // A branch built on the one the session works on, not landed: it's to hear before
            // it amends or force-pushes its own from under it (the agent evals' S3, 16 Nov
            // 2026, where the two waited on each other for good).
            Event::Push { on: Some(on), .. }
                if self
                    .watched_in(channel, session)
                    .iter()
                    .any(|watched| watched.snapshot.branch.as_deref() == Some(on.as_str())) =>
            {
                Some(Why::StackedOn)
            }
            Event::Push {
                branch,
                head,
                paths,
                ..
            } if lands_under(&self.watched_in(channel, session), branch, head, paths)
                || session
                    .is_some_and(|session| self.awaits.moves_stack(session, branch, head)) =>
            {
                Some(Why::Landing)
            }
            // A push on another machine that touches what the session's changing is the first
            // it hears of that work, before it's anywhere near landing. One made here is no
            // news: this machine compares its worktrees' lines as they change, and says so
            // when they meet ([`Response::LocalOverlap`]). Its commits said this until 3 Dec
            // 2026, when they went to their owner alone (the user's choice: "until the push").
            Event::Push { paths, .. } => {
                let here = self
                    .client
                    .as_ref()
                    .is_some_and(|client| client.nick() == delivery.from);
                let shared = paths.iter().any(|path| mine.contains(path.as_str()));
                (shared
                    && !here
                    && !session.is_some_and(|session| self.settled_sender(delivery, session)))
                .then_some(Why::Paths)
            }
            _ => None,
        }
    }

    /// Ends or moves the waits `response` answers: a landing line saying how one ended, a
    /// push moving a branch sessions are stacked on, a state said anew.
    fn awaits_heard(&mut self, response: &Response) {
        // A session here whose landing landed: the intent it declared for it ends.
        if let Response::Delivery(delivery) = response
            && let Event::Custom { kind, text, data } = &delivery.message.event
            && kind == LANDING_KIND
            && text.contains(" landed ")
            && let Some(session) = zirc_proto::ci::Data::of(data).session
        {
            self.intent_landed(&session);
            self.task_landing_landed(&session);
        }
        // Told how it ended, the sessions waiting on it wait no more. Not by a line said while
        // it still runs, whatever its words: CI's "the first test to fail, while build 10517
        // still runs: more may have failed by its end" ended the wait on 10517, so its
        // landing, 17 minutes later, woke nobody (25 Nov 2026).
        if let Response::Delivery(delivery) = response
            && let Event::Custom { kind, text, data } = &delivery.message.event
            && kind == LANDING_KIND
            && !zirc_proto::ci::Data::of(data).under_way()
            && self
                .awaits
                .heard(text, zirc_proto::ci::Data::of(data).branch.as_deref())
        {
            self.save_awaits();
        }
        // A deploy waited on: its landing's build learnt, or it's out or failed.
        if let Response::Delivery(delivery) = response
            && let Event::Custom { kind, .. } = &delivery.message.event
            && (kind == LANDING_KIND || kind == zirc_proto::ci::DEPLOY_KIND)
            && self.awaits.deploys_heard(&delivery.message.event)
        {
            self.save_awaits();
        }
        self.stacks_heard(response);
        // A branch sessions are stacked on moved: their stacks say where to.
        if let Response::Delivery(delivery) = response
            && let Event::Push { branch, head, .. } = &delivery.message.event
            && self.awaits.pushed(branch, head)
        {
            self.save_awaits();
        }
        // Told how a state stands now, the sessions waiting on it changing wait no more.
        if let Response::Delivery(delivery) = response
            && let Some(state) = zirc_proto::state::State::of(&delivery.message.event)
        {
            let at = delivery
                .time
                .as_deref()
                .and_then(zirc_core::time::seconds_at)
                .unwrap_or_else(super::now);
            self.unowned_heard(&state, at);
            self.holds.heard(&state);
            if self.awaits.state_heard(&state) {
                self.save_awaits();
            }
        }
    }

    /// Why a message concerns `session` whatever it says, when it's something the session
    /// asked for or waits on: an answer to its request, a decision for it, a state it waits
    /// on said at another level, or CI on a landing it waits on. Breaks with the answer when
    /// it's one of those, which may be that it isn't this session's.
    fn why_awaited(
        &self,
        delivery: &Delivery,
        channel: &str,
        session: Option<&str>,
        names: &[&str],
    ) -> ControlFlow<Option<Why>> {
        if let Some(asker) = self.asker_replied_to(delivery) {
            return ControlFlow::Break(session.is_none_or(|s| s == asker).then_some(Why::Decision));
        }
        if let Some(decision) = Decision::of(&delivery.message.event) {
            return ControlFlow::Break(
                self.decided_for(&decision, channel, session, names)
                    .then_some(Why::Decision),
            );
        }
        // A state the session waits on, said at another level.
        if let Some(state) = zirc_proto::state::State::of(&delivery.message.event)
            && let Some(session) = session
            && self.awaits.state_changed(session, &state)
        {
            return ControlFlow::Break(Some(Why::StateChanged));
        }
        // CI saying a deploy the session waits on is out, or failed: its landing's line
        // only teaches the wait which build it is.
        if let Event::Custom { kind, .. } = &delivery.message.event
            && kind == zirc_proto::ci::DEPLOY_KIND
            && let Some(session) = session
            && self
                .awaits
                .deploy_answered(session, &delivery.message.event)
        {
            return ControlFlow::Break(Some(Why::Awaited));
        }
        // CI on a landing the session waits on, however routine for others; but not how its
        // steps stand while it runs (ops/land.sh's step), which needs no one.
        if let Event::Custom { kind, text, data } = &delivery.message.event
            && kind == LANDING_KIND
            && !under_way(&delivery.message, data)
            && let Some(session) = session
            && let ci = zirc_proto::ci::Data::of(data)
            && let Some(why) = self.awaits.concerns(
                session,
                text,
                ci.branch.as_deref(),
                ci.state() == Some(zirc_proto::card::State::Failed),
            )
        {
            return ControlFlow::Break(Some(why));
        }
        ControlFlow::Continue(())
    }

    /// Why what a message says, `body`, concerns `session`: it names it, or a path of
    /// `mine`, or was said where the session listens.
    fn why_said(
        &self,
        delivery: &Delivery,
        body: &str,
        channel: &str,
        session: Option<&str>,
        names: &[&str],
        mine: &BTreeSet<&str>,
    ) -> Option<Why> {
        // What goes as it should, such as a deploy done, isn't news to a
        // channel's every joiner, only to whom it names.
        let topic = self.in_topic(channel, session) && !routine(&delivery.from, &delivery.message);
        if mentions(body, names) || self.broadcast(delivery) || self.stacked_on_named(body, session)
        {
            Some(Why::Mention)
        } else if Self::is_post_room(&delivery.channel) {
            // Agents saying what they're doing: news only to whom it names.
            None
        } else if mine.iter().any(|path| body.contains(path)) {
            Some(Why::Paths)
        } else {
            topic.then_some(Why::Topic)
        }
    }

    /// Whether `body` names `session`, or a branch it's built on: what wakes it whoever
    /// else the post is for.
    pub(super) fn named(&self, body: &str, session: &str) -> bool {
        mentions(body, &[session]) || self.stacked_on_named(body, Some(session))
    }

    /// Whether `body` names a branch `session` is stacked on that hasn't landed: what its
    /// owner says of it, such as that it's dropped and why, is the news the session waits
    /// on, though it names no session. In the agent evals' PL2 probe (17 Nov 2026) a
    /// colleague's `checkout is dropped: the team decided against the move` reached nobody,
    /// and the session built on it asked its person whether the branch was lost.
    fn stacked_on_named(&self, body: &str, session: Option<&str>) -> bool {
        session.is_some_and(|session| {
            self.awaits
                .stacks(session)
                .iter()
                .any(|stack| !stack.landed && names_branch(body, &stack.branch))
        })
    }

    /// Whether `decision`, heard in `channel`, concerns `session`: the person here hears every
    /// one; a session, those it relayed, those that name it, those for it or a branch it works
    /// on, and all of them once it joined `#decisions` (or `#ops`, where they went before), as
    /// a coordinator does. Waking every session
    /// for each made each spend a turn to say it wasn't theirs.
    pub(super) fn decided_for(
        &self,
        decision: &Decision,
        channel: &str,
        session: Option<&str>,
        names: &[&str],
    ) -> bool {
        let Some(session) = session else { return true };
        decision.session.as_deref() == Some(session)
            || mentions(&decision.quote, names)
            || mentions(&decision.about, names)
            || decision.for_.iter().any(|it| {
                it == session
                    || self.repos.values().any(|watched| {
                        watched.sessions.contains(session)
                            && watched.snapshot.branch.as_deref() == Some(it.as_str())
                    })
            })
            || ([decisions::CHANNEL, decisions::EARLIER].contains(&channel)
                && self.in_topic(channel, Some(session)))
    }

    /// Whether `channel` is a topic `session` joined. A topic is news to the sessions that
    /// joined it, not to every session on the machine.
    pub(super) fn in_topic(&self, channel: &str, session: Option<&str>) -> bool {
        self.topics.get(channel).is_some_and(|joiners| {
            session.is_none() || joiners.contains(&session.map(str::to_owned))
        })
    }

    /// Whether `heard`, an overlap, is news to `session` on `me`: one side its own work and
    /// the other not, the lines not all apart ([`Meets`]), and not with sessions it settled
    /// with, every one of them ([`Daemon::settled_with`]). A settle is the one way to say an
    /// overlap is sorted (the user's choice, 25 Nov 2026: an intent that named the other
    /// session and covered the files once quieted it too).
    fn overlap_news(&self, heard: &Response, me: &str, session: &str) -> bool {
        let (channel, its, others): (_, _, Vec<(&str, &str)>) = match heard {
            Response::Overlap(overlap) => (
                &overlap.channel,
                overlap
                    .worktree
                    .as_ref()
                    .is_none_or(|worktree| self.works_in(worktree, session)),
                overlap
                    .sessions
                    .iter()
                    .map(|other| (overlap.nick.as_str(), other.as_str()))
                    .collect(),
            ),
            Response::LocalOverlap(overlap) => {
                let (its, others): (Vec<&Worktree>, Vec<&Worktree>) = overlap
                    .worktrees
                    .iter()
                    .partition(|worktree| self.works_in(worktree, session));
                (
                    &overlap.channel,
                    !its.is_empty() && !others.is_empty(),
                    others
                        .into_iter()
                        .filter_map(|worktree| Some((me, self.session_of(worktree)?)))
                        .collect(),
                )
            }
            _ => return false,
        };
        let settled = !others.is_empty()
            && others
                .iter()
                .all(|&other| self.settled_with(channel, (me, session), other));
        its && !settled && super::announce::meets(heard) != Some(Meets::Apart)
    }

    /// The session whose work `worktree`, one of this machine's working sets, is, if known.
    pub(super) fn session_of(&self, worktree: &Worktree) -> Option<&str> {
        self.repos
            .get(&worktree.path)?
            .sets()
            .into_iter()
            .find(|set| set.branch == worktree.branch)?
            .session
    }

    /// Whether `session` and the session `delivery` is from settled who lands first
    /// ([`Daemon::settled_with`]): the second hears that landing, and neither needs the
    /// other's commits meanwhile.
    pub(super) fn settled_sender(&self, delivery: &Delivery, session: &str) -> bool {
        self.client.as_ref().map(Client::nick).is_some_and(|me| {
            self.settled_with(
                &delivery.scope(),
                (me, session),
                (&delivery.from, &delivery.message.session),
            )
        })
    }

    /// Whether `worktree`, one of this machine's working sets, is `session`'s.
    pub(super) fn works_in(&self, worktree: &Worktree, session: &str) -> bool {
        self.repos
            .get(&worktree.path)
            .is_some_and(|watched| watched.is_of(session))
    }
}

/// Whether `delivery` is CI's landing or deploy for a session on a machine other than `me`,
/// as its data's `machine` says. An older CI's event names no machine: never another's.
fn ci_for_another_machine(delivery: &Delivery, me: &str) -> bool {
    let Event::Custom { kind, data, .. } = &delivery.message.event else {
        return false;
    };
    (kind == zirc_proto::ci::LANDING_KIND || kind == zirc_proto::ci::DEPLOY_KIND)
        && zirc_proto::ci::Data::of(data)
            .machine
            .is_some_and(|machine| !machine.eq_ignore_ascii_case(me))
}

/// Whether a landing's event, `message` with its `data`, only says how its steps stand while
/// it runs: a live update ([`Message::is_live`]), or its start, running with its steps. A
/// wait on the landing is for how it ends.
fn under_way(message: &Message, data: &serde_json::Value) -> bool {
    let data = zirc_proto::ci::Data::of(data);
    message.is_live()
        || (data.state() == Some(zirc_proto::card::State::Running) && !data.steps.is_empty())
}

/// Whether `text` names `branch` as a word of its own, in backticks or not: `checkout`, not
/// `checkouts` nor `pre-checkout`.
pub(super) fn names_branch(text: &str, branch: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || "-_/.".contains(c);
    !branch.is_empty()
        && text.match_indices(branch).any(|(at, _)| {
            !text[..at].chars().next_back().is_some_and(part)
                && !text[at + branch.len()..].chars().next().is_some_and(part)
        })
}

impl Daemon {
    /// Says what `response` was told to whom, the `woken` sessions each with why
    /// ([`crate::activity`]): an overlap once for all it woke, else for each session a
    /// message delivered to it or what woke it.
    fn say_told(&mut self, response: &Response, woken: &[(String, Why)]) {
        let mut sessions: Vec<(&str, Why)> = Vec::new();
        for (session, why) in woken {
            if !sessions.iter().any(|(said, _)| said == session) {
                sessions.push((session, *why));
            }
        }
        let named = |session: &str| activity::who(session, self.name_of(session).as_deref());
        let overlapped: Vec<String> = sessions
            .iter()
            .filter(|(_, why)| *why == Why::Overlap)
            .map(|(session, _)| named(session))
            .collect();
        let mut lines = Vec::new();
        if !overlapped.is_empty() {
            // With the coworker or the one session it's with, where it says, else the machine.
            let (with, paths) = match response {
                Response::Overlap(overlap) => {
                    let with = match (&overlap.desk, overlap.sessions.as_slice()) {
                        (Some(desk), _) => desk.clone(),
                        (None, [session]) => named(session),
                        (None, _) => overlap.nick.clone(),
                    };
                    (Some(with), overlap.paths.as_slice())
                }
                Response::LocalOverlap(overlap) => (None, overlap.paths.as_slice()),
                _ => (None, [].as_slice()),
            };
            lines.push(activity::overlap(&overlapped, with.as_deref(), paths));
        }
        for (session, why) in sessions.iter().filter(|(_, why)| *why != Why::Overlap) {
            let to = named(session);
            lines.push(match response {
                Response::Direct(direct) => {
                    let what = if direct.query.is_some() {
                        "a query"
                    } else if direct.answer.is_some() {
                        "an answer"
                    } else if direct.note {
                        "a note"
                    } else if direct.colleague {
                        "a reply"
                    } else {
                        "a dm"
                    };
                    let from = direct.from_session.as_deref().map_or_else(
                        || direct.from.clone(),
                        |session| format!("{}/{session}", direct.from),
                    );
                    activity::delivered(what, &from, &to)
                }
                Response::Delivery(delivery) => {
                    activity::woke(&to, *why, Some(&delivery.from), Some(&delivery.channel))
                }
                _ => activity::woke(&to, *why, None, None),
            });
        }
        for line in lines {
            self.activity.say(&line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn says_in_a_line_each_message_it_delivers_and_who_joined_and_left() {
        let home = tempfile::tempdir().unwrap();
        let org = super::super::Org {
            name: "zirc".into(),
            first: true,
            state: home.path().to_owned(),
            several: false,
        };
        let (inputs, _received) = mpsc::unbounded_channel();
        let mut daemon = Daemon::new(
            home.path().to_owned(),
            org,
            "irc.example".into(),
            None,
            inputs,
        );
        let (heard, mut hearing) = mpsc::channel(8);
        daemon.watchers.push(super::super::Watcher {
            heard,
            session: Some("cc-1".into()),
        });
        daemon.live_tick(1_000);
        assert_eq!(daemon.activity.said, ["cc-1 joined"]);
        let said = serde_json::json!({
            "from": "mattias",
            "session": "cc-1",
            "text": "the secret plan",
        });
        daemon.tell_watchers(&Response::Direct(serde_json::from_value(said).unwrap()));
        assert!(hearing.try_recv().is_ok(), "the watch heard it");
        assert_eq!(
            daemon.activity.said[1..],
            ["delivered a dm from mattias to cc-1"]
        );
        // Never what was said.
        assert!(
            daemon
                .activity
                .said
                .iter()
                .all(|line| !line.contains("secret"))
        );
        drop(hearing);
        daemon.watchers.clear();
        // Gone a while without saying why, it left.
        daemon.live_tick(1_000 + zirc_proto::session::LIVE_GRACE_SECS);
        assert_eq!(
            daemon.activity.said.last().map(String::as_str),
            Some("cc-1 left: closed")
        );
    }

    /// CI's landing for `session` on `machine`, or naming no machine, as an older CI's does.
    fn landing(machine: Option<&str>) -> Delivery {
        let mut data = serde_json::json!({ "session": "cc-1", "state": "passed" });
        if let Some(machine) = machine {
            data["machine"] = machine.into();
        }
        let event = Event::Custom {
            kind: zirc_proto::ci::LANDING_KIND.into(),
            data,
            text: "cc-1: landed web as abc1234".into(),
        };
        Delivery::new("#api", zirc_proto::ci::NICK, Message::new("ci", event))
    }

    #[test]
    fn a_woken_session_thinks_for_zirc_thinkings_two_minutes() {
        assert_eq!(thinking_seconds(), 120);
    }

    #[test]
    fn a_landing_names_its_sessions_machine() {
        assert!(ci_for_another_machine(
            &landing(Some("bob-laptop")),
            "me-mbp"
        ));
        assert!(!ci_for_another_machine(&landing(Some("ME-MBP")), "me-mbp"));
        // An older CI names no machine, or an empty one: never another's.
        assert!(!ci_for_another_machine(&landing(None), "me-mbp"));
        assert!(!ci_for_another_machine(&landing(Some("")), "me-mbp"));
    }
}
