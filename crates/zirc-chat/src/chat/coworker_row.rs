//! One row in Messages for a role and the session holding it (the user's choices, 26 Nov
//! 2026, after an iPhone showed two "oncall" rows, the role's and its holder's, the
//! holder's saying "No messages yet" over lines). The holder's own conversation folds into
//! the role's row: writing there reaches whoever holds it, and the holder's wake lines and
//! what it and we said show there. A session holding no role keeps its own row.
//!
//! A row previews the last real message, never a wake's line; one with only wake lines
//! says how many ([`zirc_proto::woke::wakes`]), never "No messages yet".

use std::collections::HashMap;

use chrono::{DateTime, Utc};

use super::Chat;
use super::conversation::{Entry, Kind, agent, agent_channel, fold};
use super::woke::outcome_of;

impl Chat {
    /// The role whose row the conversation called `name` folds into: the role the agent
    /// session it's with holds. `None` for any other conversation.
    #[must_use]
    pub fn folds_into_role(&self, name: &str) -> Option<String> {
        let (nick, session) = agent(name)?;
        self.role_held(nick, session)
    }

    /// The conversation we have with the session that holds the role `role` now, by name,
    /// `henrik-mbp/cc-2`, whether or not anything's been said in it.
    #[must_use]
    pub fn holder_conversation(&self, role: &str) -> Option<String> {
        let holder = self.role_seat(role)?.holder?;
        Some(agent_channel(&holder.machine, &holder.session.session))
    }

    /// The wakes the role `role`'s conversation shows: those made from what was reported to
    /// its job ([`super::reported`]), and what the role's nick said in a room of what it woke
    /// for ([`zirc_proto::incident::Outcome`]), in time's order. zircd's own wake lines in the
    /// rooms are read no more: it says none since 3 Dec 2026.
    pub(super) fn role_wakes(&self, role: &str) -> Vec<&Entry> {
        let role = fold(role);
        let outcomes = self
            .conversations
            .iter()
            .filter(|room| room.kind == Kind::Channel)
            .flat_map(|room| &room.entries)
            .filter(|entry| {
                outcome_of(entry).is_some_and(|(outcome, _)| {
                    fold(&outcome.role) == role && fold(&entry.from) == role
                })
            });
        let reported = self
            .conversation(&role)
            .into_iter()
            .flat_map(|own| own.entries.iter())
            .filter(|entry| super::reported::made_here(entry));
        let mut wakes: Vec<&Entry> = outcomes.chain(reported).collect();
        wakes.sort_by_key(|entry| entry.time);
        wakes
    }

    /// How many wakes the conversation called `name` shows and when the newest was: a role's
    /// ([`Chat::role_wakes`]). Nothing for any other.
    pub(super) fn wakes_shown(&self, name: &str) -> Shown {
        if !self.is_role(name) {
            return (0, None);
        }
        self.wakes_shown_all().of(self, name)
    }

    /// [`Chat::wakes_shown`] for every conversation at once, in one pass over what's held,
    /// for a list of rows: each asking its own read every wake again, as JSON.
    pub(super) fn wakes_shown_all(&self) -> WakesShown {
        let mut shown = WakesShown::default();
        // A coworker's wakes made from what was reported to its job, in its own
        // conversation ([`super::reported`]).
        for desk in self
            .conversations
            .iter()
            .filter(|desk| desk.kind == Kind::Query && self.is_role(&desk.name))
        {
            for entry in desk
                .entries
                .iter()
                .filter(|entry| super::reported::made_here(entry))
            {
                count(shown.roles.entry(fold(&desk.name)).or_default(), entry.time);
            }
        }
        shown
    }

    /// The names whose words the row of the conversation `name` previews and counts: a
    /// role's and its holder's conversation, else its own alone.
    pub(super) fn row_names(&self, name: &str) -> Vec<String> {
        let mut names = vec![name.to_owned()];
        if self.is_role(name)
            && let Some(holder) = self.holder_conversation(name)
        {
            names.push(holder);
        }
        names
    }
}

/// How many wake lines a conversation shows, and when the newest was.
pub(super) type Shown = (usize, Option<DateTime<Utc>>);

/// What [`Chat::wakes_shown`] says of every conversation, made in one pass
/// ([`Chat::wakes_shown_all`]): by role.
#[derive(Default)]
pub(super) struct WakesShown {
    roles: HashMap<String, Shown>,
}

impl WakesShown {
    /// What the conversation called `name` shows: a role's, as [`Chat::wakes_shown`] says;
    /// nothing for any other.
    pub(super) fn of(&self, chat: &Chat, name: &str) -> Shown {
        let known = chat
            .is_role(name)
            .then(|| self.roles.get(&fold(name)))
            .flatten();
        known.copied().unwrap_or((0, None))
    }
}

/// One more wake line, said `at`, in `shown`.
fn count(shown: &mut Shown, at: DateTime<Utc>) {
    shown.0 += 1;
    shown.1 = shown.1.max(Some(at));
}
