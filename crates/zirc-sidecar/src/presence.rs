//! Who's connected, as Ergo says it when it changes: no asking on a timer, nor a read.
//!
//! The recorder's connection (`crate::recorder`), which the sidecar holds anyway, watches
//! every account with `MONITOR`. Ergo then tells it, as it happens (Ergo 2.19.1, proven in
//! `//controller:ergo_test`):
//!
//! - a machine's first client connecting, `730`, and its last one quitting, `731`;
//! - a person's last app closing, `AWAY :User is currently disconnected` ([`AUTO_AWAY`]),
//!   and one connecting again, `AWAY` with no words. A person's account is always-on, so it
//!   never quits; it's auto-away (`crate::accounts::set_always_on`), which is what says so.
//!   Away set by hand while connected carries the person's own words, and is connected.
//!
//! Nothing says a second client attached or left, so this knows on and off, never how many.
//!
//! What's known is rebuilt on every (re)connect: one `ns/list`, the `MONITOR` replies, and
//! one `whois` a person, as `MONITOR` says a person's account is there whether or not an
//! app is. Until every account is answered for, while the connection is down, and where
//! Ergo watches no more for it (`734`: more accounts than the hundred it lets one
//! connection watch, `limits.monitor-entries`), [`Presence::known`] is none and
//! its reader asks Ergo as before (`crate::accounts::sessions`). Nothing a client or
//! Ergo's login waits on is here.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, PoisonError};

use tracing::{info, warn};
use zirc_irc::{Client, Line};

use crate::ergo::Api;

/// What Ergo sets a person's account away with when its last client detaches, said once
/// for the apps too.
pub use zirc_proto::AUTO_AWAY;

/// The capabilities the watching connection needs beside the client's defaults, which have
/// `away-notify`: `extended-monitor` sends a watched nick's `AWAY` with no room shared.
pub const CAPS: [&str; 1] = ["extended-monitor"];

/// How many names one `MONITOR` line carries: ten of 32 characters stay well inside a line.
const NAMES_A_LINE: usize = 10;

/// Who's connected, while it's known.
#[derive(Default)]
pub struct Presence {
    live: Mutex<Watch>,
}

#[derive(Default)]
struct Watch {
    live: Option<Live>,
    /// Registrations and removals while the initial account list is being read.
    changed: BTreeMap<String, bool>,
}

struct Live {
    /// The connection that watches, to watch one more or one fewer on; none in a test.
    client: Option<Client>,
    /// Every account, by its lower-case name, and whether it has a client connected.
    accounts: BTreeMap<String, bool>,
    /// Those `MONITOR` hasn't answered for yet.
    unanswered: BTreeSet<String>,
}

impl Presence {
    /// Starts watching on `client`, the recorder's, just connected: every account Ergo has,
    /// and for each person whether an app is on now. Leaves nothing known when the
    /// connection can't watch or Ergo doesn't answer.
    pub async fn listen(&self, client: &Client, api: &Api) {
        self.ended();
        if !client.has_cap("away-notify") || CAPS.iter().any(|cap| !client.has_cap(cap)) {
            warn!("Ergo didn't grant what watching who's connected needs: asking it instead");
            return;
        }
        let registered = match crate::accounts::registered(api).await {
            Ok(registered) => registered,
            Err(failure) => {
                warn!(%failure, "couldn't list Ergo's accounts to watch");
                return;
            }
        };
        // Watching first, so nothing between the answers below and the watch is missed:
        // what's said meanwhile waits its turn, and the latest of it is the truth.
        for names in registered.chunks(NAMES_A_LINE) {
            if client.send(monitor('+', &names.join(","))).is_err() {
                return;
            }
        }
        let people = registered
            .iter()
            .filter(|name| crate::accounts::is_person(&name.to_lowercase()))
            .map(|name| async move {
                let clients = crate::accounts::whois(api, name).await.unwrap_or(0);
                (name.to_lowercase(), clients > 0)
            });
        let people: BTreeMap<String, bool> = futures::future::join_all(people)
            .await
            .into_iter()
            .collect();
        self.begin(Some(client.clone()), &registered, &people);
        info!(accounts = registered.len(), "watching who's connected");
    }

    /// What's known from now: `registered` accounts, none answered for yet, and of them the
    /// `people` with an app on.
    fn begin(
        &self,
        client: Option<Client>,
        registered: &[String],
        people: &BTreeMap<String, bool>,
    ) {
        let names: BTreeSet<String> = registered.iter().map(|name| name.to_lowercase()).collect();
        let accounts = names
            .iter()
            .map(|name| (name.clone(), people.get(name).copied().unwrap_or(false)))
            .collect();
        let mut watch = self.lock();
        let mut live = Live {
            client,
            accounts,
            unanswered: names,
        };
        // An account can change after ns/list answered but before this snapshot is ready.
        // Apply those changes under the same lock as add/remove, before publishing it.
        for (name, added) in std::mem::take(&mut watch.changed) {
            if !live.change(&name, added) {
                return;
            }
        }
        watch.live = Some(live);
    }

    /// The watching connection ended: nothing is known until the next one.
    pub fn ended(&self) {
        *self.lock() = Watch::default();
    }

    /// What the watching connection heard.
    pub fn heard(&self, line: &Line) {
        let mut watch = self.lock();
        let Some(known) = watch.live.as_mut() else {
            return;
        };
        match line.command.as_str() {
            // RPL_MONONLINE and RPL_MONOFFLINE: `<me> <nick>[!user@host],…`.
            "730" | "731" => {
                let on = line.command == "730";
                for name in line
                    .params
                    .get(1)
                    .into_iter()
                    .flat_map(|all| all.split(','))
                {
                    let name = name.split('!').next().unwrap_or(name).to_lowercase();
                    let answer = known.unanswered.remove(&name);
                    // A person's account is there with every app closed: as watching
                    // starts, it's `whois` that said whether one is on. Said later, it's
                    // their first app ever.
                    if answer && crate::accounts::is_person(&name) {
                        continue;
                    }
                    if let Some(connected) = known.accounts.get_mut(&name) {
                        *connected = on;
                    }
                }
            }
            // ERR_MONLISTFULL: some go unwatched, so nothing is known.
            "734" => {
                warn!("Ergo watches no more accounts: asking it who's connected instead");
                watch.live = None;
            }
            "AWAY" => {
                let name = line
                    .source
                    .as_deref()
                    .and_then(|source| source.split('!').next())
                    .map(str::to_lowercase);
                if let Some(name) = name.filter(|name| crate::accounts::is_person(name))
                    && let Some(connected) = known.accounts.get_mut(&name)
                {
                    *connected = line.params.first().map(String::as_str) != Some(AUTO_AWAY);
                }
            }
            _ => {}
        }
    }

    /// Account `name` was made: watched from now, not on until Ergo says so.
    pub fn add(&self, name: &str) {
        self.change(name, true);
    }

    /// Account `name` was erased: watched no longer.
    pub fn remove(&self, name: &str) {
        self.change(name, false);
    }

    fn change(&self, name: &str, added: bool) {
        let mut watch = self.lock();
        let name = name.to_lowercase();
        if let Some(live) = watch.live.as_mut() {
            if !live.change(&name, added) {
                watch.live = None;
            }
        } else {
            watch.changed.insert(name, added);
        }
    }

    /// Every account by its lower-case name, and whether it has a client connected; none
    /// while that isn't known for each of them.
    #[must_use]
    pub fn known(&self) -> Option<Vec<(String, bool)>> {
        let watch = self.lock();
        let known = watch
            .live
            .as_ref()
            .filter(|known| known.unanswered.is_empty())?;
        Some(
            known
                .accounts
                .iter()
                .map(|(name, on)| (name.clone(), *on))
                .collect(),
        )
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Watch> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Live {
    /// Applies an account change, including one made while the initial list was read.
    fn change(&mut self, name: &str, added: bool) -> bool {
        if added {
            if self.accounts.contains_key(name) {
                return true;
            }
            if !self.send(monitor('+', name)) {
                return false;
            }
            self.accounts.insert(name.to_owned(), false);
            self.unanswered.insert(name.to_owned());
        } else {
            self.unanswered.remove(name);
            if self.accounts.remove(name).is_some() && !self.send(monitor('-', name)) {
                return false;
            }
        }
        true
    }

    /// Whether `line` went to the watching connection, where there is one.
    fn send(&self, line: Line) -> bool {
        self.client
            .as_ref()
            .is_none_or(|client| client.send(line).is_ok())
    }
}

/// Whether machine `account` is on, as `known` has it ([`Presence::known`], by name): none
/// where nothing is known, and for a person's account, which is there for Ergo with every
/// app closed, so that it's connected or not doesn't say.
#[must_use]
pub fn machine_on(known: Option<&BTreeMap<String, bool>>, account: &str) -> Option<bool> {
    if crate::accounts::is_person(account) {
        return None;
    }
    known?.get(account).copied()
}

/// `MONITOR + <names>` or `MONITOR - <names>`.
fn monitor(sign: char, names: &str) -> Line {
    Line::new("MONITOR", [sign.to_string(), names.to_owned()])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ada and her machine, and Bob, watched, with Ada's app on as `whois` said.
    fn watching() -> Presence {
        let presence = Presence::default();
        let registered = ["Ada".to_owned(), "ada-mbp".to_owned(), "bob".to_owned()];
        let people = BTreeMap::from([("ada".to_owned(), true), ("bob".to_owned(), false)]);
        presence.begin(None, &registered, &people);
        presence
    }

    fn said(presence: &Presence, source: Option<&str>, command: &str, params: &[&str]) {
        let mut line = Line::new(command, params.iter().copied());
        line.source = source.map(str::to_owned);
        presence.heard(&line);
    }

    fn on(presence: &Presence) -> Vec<String> {
        let known = presence.known().expect("known");
        known
            .into_iter()
            .filter(|(_, on)| *on)
            .map(|(name, _)| name)
            .collect()
    }

    /// [`watching`], once `MONITOR` has answered for all three: the machine is on.
    fn answered() -> Presence {
        let presence = watching();
        said(
            &presence,
            None,
            "730",
            &["zirc-recorder", "Ada!~u@h,ada-mbp!~u@h"],
        );
        said(&presence, None, "731", &["zirc-recorder", "bob"]);
        presence
    }

    #[test]
    fn nothing_is_known_until_every_account_is_answered_for() {
        let presence = watching();
        said(
            &presence,
            None,
            "730",
            &["zirc-recorder", "Ada!~u@h,ada-mbp!~u@h"],
        );
        assert_eq!(presence.known(), None);
        said(&presence, None, "731", &["zirc-recorder", "bob"]);
        assert_eq!(on(&presence), ["ada", "ada-mbp"]);
    }

    #[test]
    fn an_account_created_during_startup_is_not_lost() {
        let presence = Presence::default();
        // The account list was fetched before this registration completed.
        presence.add("ada-mbp");
        presence.begin(None, &[], &BTreeMap::new());
        assert_eq!(presence.known(), None, "the stale empty list is not ready");
        said(&presence, None, "730", &["zirc-recorder", "ada-mbp"]);
        assert_eq!(on(&presence), ["ada-mbp"]);
    }

    #[test]
    fn an_account_removed_during_startup_is_not_kept() {
        let presence = Presence::default();
        presence.remove("Ada-MBP");
        presence.begin(None, &["ada-mbp".to_owned()], &BTreeMap::new());
        assert_eq!(presence.known(), Some(vec![]));
        said(&presence, None, "730", &["zirc-recorder", "ada-mbp"]);
        assert_eq!(presence.known(), Some(vec![]));
    }

    #[test]
    fn startup_keeps_the_last_account_change() {
        let presence = Presence::default();
        presence.add("ada-mbp");
        presence.remove("ada-mbp");
        presence.add("Ada-MBP");
        presence.begin(None, &[], &BTreeMap::new());
        said(&presence, None, "730", &["zirc-recorder", "ada-mbp"]);
        assert_eq!(on(&presence), ["ada-mbp"]);
    }

    #[test]
    fn a_persons_account_being_there_as_watching_starts_isnt_an_app_being_on() {
        let presence = watching();
        // Bob's always-on account is there, with every app closed, as whois said.
        said(
            &presence,
            None,
            "730",
            &["zirc-recorder", "Ada,ada-mbp,bob"],
        );
        assert_eq!(on(&presence), ["ada", "ada-mbp"]);
    }

    #[test]
    fn a_machine_is_on_from_its_first_client_to_its_last() {
        let presence = answered();
        said(&presence, None, "731", &["zirc-recorder", "ada-mbp"]);
        assert_eq!(on(&presence), ["ada"]);
        said(&presence, None, "730", &["zirc-recorder", "ada-mbp!~u@h"]);
        assert_eq!(on(&presence), ["ada", "ada-mbp"]);
    }

    #[test]
    fn a_person_is_off_when_their_last_app_closes_and_on_when_one_connects() {
        let presence = answered();
        said(&presence, Some("Ada!~u@h"), "AWAY", &[AUTO_AWAY]);
        assert_eq!(on(&presence), ["ada-mbp"]);
        said(&presence, Some("Ada!~u@h"), "AWAY", &[]);
        assert_eq!(on(&presence), ["ada", "ada-mbp"]);
    }

    #[test]
    fn away_set_by_hand_is_still_connected() {
        let presence = answered();
        said(&presence, Some("Ada!~u@h"), "AWAY", &["at lunch"]);
        assert_eq!(on(&presence), ["ada", "ada-mbp"]);
        // Their last app closing says so over their own words.
        said(&presence, Some("Ada!~u@h"), "AWAY", &[AUTO_AWAY]);
        assert_eq!(on(&presence), ["ada-mbp"]);
    }

    #[test]
    fn a_persons_first_app_ever_is_on() {
        let presence = answered();
        said(&presence, None, "730", &["zirc-recorder", "bob!~u@h"]);
        assert_eq!(on(&presence), ["ada", "ada-mbp", "bob"]);
    }

    #[test]
    fn an_account_made_is_watched_and_one_erased_is_gone() {
        let presence = answered();
        presence.add("ada-air");
        assert_eq!(presence.known(), None, "not answered for yet");
        said(&presence, None, "730", &["zirc-recorder", "ada-air"]);
        assert_eq!(on(&presence), ["ada", "ada-air", "ada-mbp"]);
        presence.remove("Ada-MBP");
        assert_eq!(on(&presence), ["ada", "ada-air"]);
        assert_eq!(presence.known().unwrap().len(), 3);
    }

    #[test]
    fn a_machine_is_on_or_off_as_known_and_a_person_isnt_said() {
        let known: BTreeMap<String, bool> = answered().known().unwrap().into_iter().collect();
        assert_eq!(machine_on(Some(&known), "ada-mbp"), Some(true));
        assert_eq!(machine_on(Some(&known), "ada-air"), None, "no such account");
        // Ada's account is there for Ergo whether her app is on or not.
        assert_eq!(machine_on(Some(&known), "ada"), None);
        assert_eq!(machine_on(None, "ada-mbp"), None, "nothing known");
        let off = BTreeMap::from([("ada-mbp".to_owned(), false)]);
        assert_eq!(machine_on(Some(&off), "ada-mbp"), Some(false));
    }

    #[test]
    fn nothing_is_known_once_the_connection_ends_or_ergo_watches_no_more() {
        let presence = answered();
        presence.ended();
        assert_eq!(presence.known(), None);
        let presence = answered();
        said(
            &presence,
            None,
            "734",
            &["zirc-recorder", "100", "x", "Monitor list is full"],
        );
        assert_eq!(presence.known(), None);
    }
}
