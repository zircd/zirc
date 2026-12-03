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
use super::conversation::{Entry, EntryKind, Kind, agent, agent_channel, fold};
use super::woke::{outcome_of, woke_of};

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

    /// The wake lines the role `role`'s conversation shows, from every room, in their
    /// rooms' order: those it was woken for, and its holder's own since it took the role,
    /// and what the role's nick said of what it woke for ([`zirc_proto::incident::Outcome`]);
    /// never one a room's own message caused, which is that room's alone
    /// ([`zirc_proto::woke::Woke::in_its_chat`]).
    pub(super) fn role_wakes(&self, role: &str) -> Vec<&Entry> {
        let role = fold(role);
        let holder = self.role_seat(&role).and_then(|seat| seat.holder);
        let holders = |entry: &Entry| {
            let EntryKind::Zirc(message) = &entry.kind else {
                return false;
            };
            holder.as_ref().is_some_and(|holder| {
                entry.from.eq_ignore_ascii_case(&holder.machine)
                    && message.session == holder.session.session
                    && u64::try_from(entry.time.timestamp()).unwrap_or(0) >= holder.since
            })
        };
        let in_rooms = self
            .conversations
            .iter()
            .filter(|room| room.kind == Kind::Channel)
            .flat_map(|room| room.entries.iter().map(move |entry| (room, entry)))
            .filter(|(room, entry)| {
                // A report's wake is the one made from the report, in the role's own
                // conversation ([`super::reported`]), not one zircd said.
                woke_of(entry).is_some_and(|woke| {
                    woke.report.is_none()
                        && !woke.in_its_chat(&room.name)
                        && (woke.role.as_deref().is_some_and(|of| fold(of) == role)
                            || holders(entry))
                }) || outcome_of(entry).is_some_and(|(outcome, _)| {
                    fold(&outcome.role) == role && fold(&entry.from) == role
                })
            })
            .map(|(_, entry)| entry);
        let reported = self
            .conversation(&role)
            .into_iter()
            .flat_map(|own| own.entries.iter())
            .filter(|entry| super::reported::made_here(entry));
        let mut wakes: Vec<&Entry> = in_rooms.chain(reported).collect();
        wakes.sort_by_key(|entry| entry.time);
        wakes
    }

    /// How many wake lines the conversation called `name` shows and when the newest was:
    /// a role's ([`Chat::role_wakes`]) or an agent session's own. Nothing for any other.
    pub(super) fn wakes_shown(&self, name: &str) -> Shown {
        if !self.is_role(name) && agent(name).is_none() {
            return (0, None);
        }
        self.wakes_shown_all().of(self, name)
    }

    /// [`Chat::wakes_shown`] for every conversation at once, in one pass over what's held,
    /// for a list of rows: each asking its own read every wake again, as JSON.
    pub(super) fn wakes_shown_all(&self) -> WakesShown {
        // Who holds each role, and since when: their own wakes since show as the role's.
        let mut holders: HashMap<(String, String), Vec<(&str, u64)>> = HashMap::new();
        for (role, (_, seat)) in &self.role_seats {
            if let Some(holder) = &seat.holder {
                holders
                    .entry((fold(&holder.machine), holder.session.session.clone()))
                    .or_default()
                    .push((role.as_str(), holder.since));
            }
        }
        let mut shown = WakesShown::default();
        for room in self
            .conversations
            .iter()
            .filter(|room| room.kind == Kind::Channel)
        {
            for entry in &room.entries {
                let (EntryKind::Zirc(message), Some(woke)) = (&entry.kind, woke_of(entry)) else {
                    continue;
                };
                // A report's wake counts once, as the one made from the report, below.
                if woke.report.is_some() {
                    continue;
                }
                let from = (fold(&entry.from), message.session.clone());
                if !woke.in_its_chat(&room.name) {
                    let at = u64::try_from(entry.time.timestamp()).unwrap_or(0);
                    let mut roles: Vec<String> =
                        woke.role.as_deref().map(fold).into_iter().collect();
                    for (role, since) in holders.get(&from).into_iter().flatten() {
                        if at >= *since && !roles.iter().any(|known| known == role) {
                            roles.push((*role).to_owned());
                        }
                    }
                    for role in roles {
                        count(shown.roles.entry(role).or_default(), entry.time);
                    }
                }
                if room.joined {
                    count(shown.sessions.entry(from).or_default(), entry.time);
                }
            }
        }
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
/// ([`Chat::wakes_shown_all`]): by role, and by agent session, its machine folded.
#[derive(Default)]
pub(super) struct WakesShown {
    roles: HashMap<String, Shown>,
    sessions: HashMap<(String, String), Shown>,
}

impl WakesShown {
    /// What the conversation called `name` shows: a role's or an agent session's, as
    /// [`Chat::wakes_shown`] says.
    pub(super) fn of(&self, chat: &Chat, name: &str) -> Shown {
        let known = if chat.is_role(name) {
            self.roles.get(&fold(name))
        } else if let Some((nick, session)) = agent(name) {
            self.sessions.get(&(fold(nick), session.to_owned()))
        } else {
            None
        };
        known.copied().unwrap_or((0, None))
    }
}

/// One more wake line, said `at`, in `shown`.
fn count(shown: &mut Shown, at: DateTime<Utc>) {
    shown.0 += 1;
    shown.1 = shown.1.max(Some(at));
}
