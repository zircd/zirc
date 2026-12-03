//! What woke a session's watch, put as a [`Woke`]: whose doing it was and what happened, never
//! what anyone said, for where it's shown as thinking. No line says a wake any more (the
//! user's choice, 3 Dec 2026: "the message line itself is not needed"): each is counted and
//! recorded ([`super::wakes`]), `zirc wakes --session` lists them, and an agent's page asks
//! the office's server for them.

use zirc_core::ipc::{Delivery, Direct, Response, Why};
use zirc_proto::woke::{By, Chat, What, Woke};
use zirc_proto::{Event, ci};

use super::{Daemon, WATCHER_SESSION};

impl Daemon {
    /// Where `session`, woken by `response` for `why`, is shown as thinking, if it is: the
    /// chat whose person wrote to it, named it, replied to it or asked for more on what it
    /// said (❓ 🤔 👀), for it's going to answer there (the user's word, 30 Nov 2026: "Yes,
    /// make it automatic"); with the desk it sits at, when that's what they wrote to, as it
    /// answers as the desk (the user's choice, 3 Dec 2026: "Lisa is thinking…"). Never for
    /// room chatter, an `@everyone`, another agent, CI or a tool, a colleague's reply or a
    /// message to the whole machine, nor while the session is paused: nobody is going to
    /// answer those.
    pub(super) fn thinking_to(
        &self,
        session: &str,
        why: Why,
        response: &Response,
    ) -> Option<(String, Option<String>)> {
        if self.live.paused.contains_key(session) {
            return None;
        }
        let to_it = match response {
            Response::Direct(direct) => {
                direct.session.as_deref() == Some(session)
                    && direct.pause.is_none()
                    && !direct.colleague
            }
            Response::Delivery(delivery) => !self.broadcast(delivery),
            Response::Reaction(reaction) => {
                !reaction.removed
                    && zirc_proto::request::answer_of(&reaction.emoji)
                        == Some(zirc_proto::request::Answer::More)
            }
            _ => false,
        };
        if !to_it {
            return None;
        }
        let woke = self.woke_by(session, why, response);
        if woke.by != By::Person
            || !matches!(
                woke.what,
                What::Wrote | What::Mentioned | What::Replied | What::Reacted
            )
        {
            return None;
        }
        let desk = match response {
            Response::Direct(direct) => direct.role.clone(),
            _ => None,
        };
        match woke.chat()? {
            Chat::Channel(chat) | Chat::Direct(chat) => Some((chat.to_owned(), desk)),
        }
    }

    /// What `response`, which woke `session` for `why`, was, as its wake's line says it.
    fn woke_by(&self, session: &str, why: Why, response: &Response) -> Woke {
        match response {
            Response::Delivery(delivery) => self.delivery_woke(why, delivery),
            Response::Direct(direct) => direct_woke(direct),
            Response::Reaction(reaction) => Woke {
                from: Some(reaction.from.clone()),
                channel: Some(reaction.channel.clone()),
                line: Some(reaction.to.clone()),
                ..Woke::new(What::Reacted, self.nick_is(&reaction.from, ""))
            },
            Response::Answered(answered) => Woke {
                from: Some(answered.by.clone()),
                line: Some(answered.msgid.clone()),
                ..Woke::new(What::Decided, By::Person)
            },
            // A push's is recorded as it was when it was an alert of its own.
            Response::Overlap(overlap) => Woke {
                from: Some(overlap.nick.clone()),
                branch: overlap.pushed.clone(),
                ..Woke::new(
                    overlap
                        .pushed
                        .as_ref()
                        .map_or(What::Overlap, |_| What::Conflict),
                    By::Agent,
                )
                .with_paths(&overlap.paths)
            },
            // The other worktree's session, on this machine.
            Response::LocalOverlap(overlap) => Woke {
                from: self.client.as_ref().map(|client| client.nick().to_owned()),
                session: overlap
                    .worktrees
                    .iter()
                    .filter_map(|worktree| self.session_of(worktree))
                    .find(|other| *other != session)
                    .map(str::to_owned),
                ..Woke::new(What::Overlap, By::Agent).with_paths(&overlap.paths)
            },
            _ => Woke::new(What::Other, By::Zirc),
        }
    }

    /// Whose `nick` is, `session` being the session its message says: CI's or another
    /// integration's, an agent's on a machine, zircd's own word, or a person's.
    fn nick_is(&self, nick: &str, session: &str) -> By {
        if zirc_proto::names::is_integration_nick(&nick.to_ascii_lowercase()) {
            By::Ci
        } else if session == WATCHER_SESSION {
            By::Zirc
        } else if self.is_machine(nick) {
            By::Agent
        } else {
            By::Person
        }
    }

    /// A line said in a channel, as a wake's line says it.
    fn delivery_woke(&self, why: Why, delivery: &Delivery) -> Woke {
        let message = &delivery.message;
        // A person's words come with no session; a machine's say which of its agents'.
        let by = match self.nick_is(&delivery.from, &message.session) {
            By::Person if delivery.hosted_by.is_some() || !message.session.is_empty() => By::Agent,
            by => by,
        };
        let said = Woke {
            from: (by != By::Ci).then(|| delivery.from.clone()),
            session: (by == By::Agent).then(|| message.session.clone()),
            channel: Some(self.wire_name(&delivery.channel)),
            line: delivery.id.clone(),
            ..Woke::new(What::Other, by)
        };
        if let Event::Custom { kind, data, .. } = &message.event
            && ci::only_cis(kind)
        {
            let data = ci::Data::of(data);
            // A branch that landed changes the session's files: that, not how its build went.
            let what = if why == Why::BranchLanded {
                What::Landed
            } else {
                What::Build
            };
            return Woke {
                what,
                by: By::Ci,
                from: None,
                build: data.build,
                // How it stands as a card's state reads, the name CI gives it.
                state: data.state.and_then(|state| {
                    serde_json::from_value(serde_json::Value::String(state)).ok()
                }),
                branch: data.branch,
                landing: kind == ci::LANDING_KIND,
                ..said
            };
        }
        if let Some(state) = zirc_proto::state::State::of(&message.event) {
            return Woke {
                what: What::State,
                by: By::Ci,
                from: None,
                level: Some(state.level),
                branch: Some(state.name),
                ..said
            };
        }
        let what = match (why, &message.event) {
            (Why::Decision, _) => What::Decided,
            (Why::Mention, _) if delivery.reply.is_some() => What::Replied,
            (Why::Mention, _) => What::Mentioned,
            (Why::Intent, _) => What::Intends,
            (Why::Overlap | Why::Paths, Event::Commit { .. } | Event::Push { .. }) => {
                What::Committed
            }
            (Why::Overlap, _) => What::Overlap,
            (Why::StackedOn, _) => What::StackedOn,
            (Why::Landing | Why::BranchLanded, _) => What::Landed,
            (Why::Paths | Why::Topic | Why::Channel, _) => What::Posted,
            _ => What::Other,
        };
        let branch = match &message.event {
            Event::Push { branch, .. } if what == What::Landed => Some(branch.clone()),
            _ => None,
        };
        // What a push or a commit changed, which its card names.
        let paths = match &message.event {
            Event::Push { paths, .. } | Event::Commit { paths, .. } => paths.as_slice(),
            _ => &[],
        };
        Woke {
            what,
            branch,
            ..said
        }
        .with_paths(paths)
    }
}

/// What was sent to the machine directly, as a wake's line says it.
fn direct_woke(direct: &Direct) -> Woke {
    // What woke a role, as its nick said it.
    if let Some(woke) = &direct.woke {
        return woke.clone();
    }
    let (what, by) = if direct.query.is_some() {
        (What::Asked, By::Agent)
    } else if direct.answer.is_some() {
        (What::Answered, By::Agent)
    } else if direct.note {
        (What::Noted, By::Agent)
    } else {
        (What::Wrote, By::Person)
    };
    Woke {
        from: Some(direct.from.clone()),
        session: direct.from_session.clone(),
        line: direct.id.clone(),
        role: direct.role.clone(),
        ..Woke::new(what, by)
    }
}
