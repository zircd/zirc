//! The tenant's recorder: one connection to Ergo on the pod's loopback, as
//! [`zirc_proto::activity::RECORDER`], that hears the activity records machines send it
//! ([`zirc_proto::activity`]: wakes, what sessions did after, prompts, notices of overlaps) and keeps a row of each
//! in the activity store ([`crate::activity`]). They're debug, so live only: sent as a
//! `TAGMSG` to the recorder alone, never kept in Ergo's history or seen by anyone else.
//!
//! Its account is made when it's first needed, with a passphrase derived from the endpoint's
//! token, as an integration's is ([`crate::say`]), so none is stored, and its nick is
//! reserved ([`zirc_proto::names::RESERVED_INTEGRATION_NICKS`]), so no team's hook can post
//! as it. It takes only records of zirc's activity kinds, each from a logged-in account, and
//! joins no channel. While it's away, what's sent to it is lost: Ergo answers the sender
//! that there's no such nick.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use tracing::{info, warn};
use zirc_irc::Line;
use zirc_proto::activity::RECORDER;

/// How long it waits before connecting again, at first and at most.
const RETRY: Duration = Duration::from_secs(5);
const RETRY_MOST: Duration = Duration::from_mins(5);

/// What each machine last told the recorder of its live sessions ([`zirc_proto::working`]),
/// by its account, with when it was heard in seconds since the epoch. Only true now: kept
/// here while the process runs, never in the store.
static LIVE: std::sync::LazyLock<
    std::sync::RwLock<std::collections::BTreeMap<String, (zirc_proto::session::Live, u64)>>,
> = std::sync::LazyLock::new(std::sync::RwLock::default);

/// Keeps what `account`'s machine said of its live sessions at `now`.
fn heard_live(account: String, live: zirc_proto::session::Live, now: u64) {
    LIVE.write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(account, (live, now));
}

/// What each machine said of its live sessions less than
/// [`zirc_proto::working::STALE_SECS`] before `now`, by its account: older, a machine that
/// left without saying so would still be taken at its word.
#[must_use]
pub fn live(now: u64) -> std::collections::BTreeMap<String, zirc_proto::session::Live> {
    LIVE.read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .filter(|(_, (_, at))| now.saturating_sub(*at) < zirc_proto::working::STALE_SECS)
        .map(|(account, (live, _))| (account.clone(), live.clone()))
        .collect()
}

/// Each worktree's working set as its machine last told the recorder, and when each machine
/// last told it any of them, in seconds since the epoch ([`zirc_proto::working::Kept`]). In
/// memory: a machine tells its whole sets again every [`zirc_proto::working::TELL_EVERY_SECS`].
/// One for each tenant, on its own state, never in a static: `//controller:ergo_test` runs many
/// tenants' sidecars in one process.
#[derive(Debug, Default)]
pub struct WorkingSets(std::sync::RwLock<(Vec<zirc_proto::working::Kept>, BTreeMap<String, u64>)>);

impl WorkingSets {
    /// Takes in a part of a worktree's set `account`'s machine told the recorder at `now`.
    pub fn heard(&self, account: &str, message: &zirc_proto::Message, now: u64) {
        let mut working = self
            .0
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        zirc_proto::working::Kept::take(&mut working.0, account, message);
        working.1.insert(account.to_owned(), now);
    }

    /// Each worktree's set of the machines that told the recorder of them less than
    /// [`zirc_proto::working::STALE_SECS`] before `now`.
    #[must_use]
    pub fn fresh(&self, now: u64) -> Vec<zirc_proto::working::Kept> {
        let working = self
            .0
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let fresh = |machine: &str| {
            working
                .1
                .get(machine)
                .is_some_and(|at| now.saturating_sub(*at) < zirc_proto::working::STALE_SECS)
        };
        working
            .0
            .iter()
            .filter(|set| fresh(&set.machine))
            .cloned()
            .collect()
    }
}

/// Each session's card as its machine last told the recorder, by the machine's account and the
/// session: what it's called and its tool, for Working now. In memory, as [`LIVE`] is.
static CARDS: std::sync::LazyLock<
    std::sync::RwLock<
        std::collections::BTreeMap<(String, String), zirc_proto::session::SessionCard>,
    >,
> = std::sync::LazyLock::new(std::sync::RwLock::default);

/// Keeps the card `account`'s machine said for one of its sessions.
fn heard_card(account: String, card: zirc_proto::session::SessionCard) {
    CARDS
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert((account, card.session.clone()), card);
}

/// The card of each session the machines told the recorder of, by account and session.
#[must_use]
pub fn cards() -> std::collections::BTreeMap<(String, String), zirc_proto::session::SessionCard> {
    CARDS
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// What the recorder needs to connect: Ergo's loopback address, its gate password, and the
/// endpoint's token its passphrase is derived from.
#[derive(Clone)]
pub struct Recorder {
    /// Ergo's loopback address.
    pub host: String,
    /// Its IRC port there.
    pub port: u16,
    /// The server's gate password, if it has one.
    pub gate: Option<String>,
    /// The endpoint's token, from which its passphrase is derived.
    pub token: String,
    /// Ergo's history, beside which the activity store is kept.
    pub history: PathBuf,
    /// Who's connected, which its connection watches (`crate::presence`), and Ergo's API to
    /// start from; none where nobody reads it.
    pub presence: Option<(std::sync::Arc<crate::presence::Presence>, crate::ergo::Api)>,
    /// What each worktree is changing, as machines tell it, which the sessions endpoint
    /// answers.
    pub working: std::sync::Arc<WorkingSets>,
}

/// The activity record `line` carries for the recorder, with its sender's account and the
/// server's time of it in nanoseconds, or `None` for any other line.
#[must_use]
pub fn record_in(line: &Line) -> Option<(Option<String>, i64, zirc_proto::Message)> {
    if line.command != "TAGMSG"
        || !line
            .params
            .first()
            .is_some_and(|target| target.eq_ignore_ascii_case(RECORDER))
    {
        return None;
    }
    let message = zirc_proto::from_payload(line.tag(zirc_proto::EVENT_TAG)?)
        .ok()?
        .came_live();
    let account = line
        .tag("account")
        .and_then(crate::exporter::known_account)
        .map(str::to_lowercase);
    let nanotime = line
        .tag("time")
        .and_then(|time| time.parse::<jiff::Timestamp>().ok())
        .unwrap_or_else(jiff::Timestamp::now)
        .as_nanosecond();
    Some((account, i64::try_from(nanotime).ok()?, message))
}

impl Recorder {
    /// Records what's sent to it until the process ends, connecting again whenever the
    /// connection drops. `account` makes sure its account exists with the derived
    /// passphrase (`reset` sets it again, as when the token changed).
    pub async fn run<F, Fut>(self, account: F)
    where
        F: Fn(bool) -> Fut,
        Fut: std::future::Future<Output = bool>,
    {
        let mut wait = RETRY;
        let mut reset = false;
        loop {
            if account(reset).await {
                match self.once().await {
                    Ok(()) => wait = RETRY,
                    Err(zirc_irc::Error::Sasl(why)) => {
                        warn!(%why, "the recorder's login was refused: setting its passphrase again");
                        reset = true;
                    }
                    Err(error) => warn!(%error, "the recorder's connection ended"),
                }
            }
            tokio::time::sleep(wait).await;
            wait = (wait * 2).min(RETRY_MOST);
        }
    }

    async fn once(&self) -> Result<(), zirc_irc::Error> {
        let mut config = crate::say::config(
            &self.host,
            self.port,
            self.gate.as_deref(),
            &self.token,
            RECORDER,
        );
        config.caps.extend(crate::presence::CAPS.map(str::to_owned));
        let (client, mut incoming) = zirc_irc::connect(&config).await?;
        info!("the recorder is listening");
        if let Some((presence, api)) = &self.presence {
            presence.listen(&client, api).await;
        }
        let store = crate::activity::path_for(&self.history);
        while let Some(line) = incoming.recv().await {
            if let Some((presence, _)) = &self.presence {
                presence.heard(&line);
            }
            let Some((account, nanotime, message)) = record_in(&line) else {
                continue;
            };
            // A session's card: what it's called, kept in memory beside the live lists.
            if let Some(card) = zirc_proto::session::SessionCard::of(&message.event) {
                if let Some(account) = account {
                    heard_card(account, card);
                }
                continue;
            }
            // Each worktree's working set too: kept in memory, never a row.
            if matches!(message.event, zirc_proto::Event::Working { .. }) {
                if let Some(account) = account {
                    let now = u64::try_from(nanotime / 1_000_000_000).unwrap_or_default();
                    self.working.heard(&account, &message, now);
                }
                continue;
            }
            // A machine's live sessions are only true now: kept in memory, never a row.
            if let Some(live) = zirc_proto::session::Live::of(&message.event) {
                if let Some(account) = account {
                    let now = u64::try_from(nanotime / 1_000_000_000).unwrap_or_default();
                    heard_live(account, live, now);
                }
                continue;
            }
            let store = store.clone();
            let kept = tokio::task::spawn_blocking(move || {
                let connection = crate::activity::open(&store)?;
                crate::activity::record_live(&connection, nanotime, account, &message)
            })
            .await;
            match kept {
                Ok(Ok(_)) => {}
                Ok(Err(error)) => warn!(%error, "the recorder couldn't keep a record"),
                Err(error) => warn!(%error, "keeping a record didn't finish"),
            }
        }
        if let Some((presence, _)) = &self.presence {
            presence.ended();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zirc_proto::activity::{Acted, Record, WakeOutcome};

    fn tagged(target: &str, message: &zirc_proto::Message) -> Line {
        let mut line = Line::new("TAGMSG", [target]);
        line.source = Some("ada-mbp!u@h".into());
        line.tags = vec![
            ("account".into(), Some("Ada-MBP".into())),
            ("time".into(), Some("2026-11-08T12:00:00.000Z".into())),
            (
                zirc_proto::EVENT_TAG.into(),
                Some(zirc_proto::payload(message).unwrap()),
            ),
        ];
        line
    }

    #[test]
    fn takes_what_is_sent_to_it_alone() {
        let outcome = zirc_proto::Message::new(
            "cc-1",
            WakeOutcome {
                wake: "w1".into(),
                acted: Acted::Posted,
                after: Some(40),
            }
            .event(),
        );
        let (account, nanotime, message) = record_in(&tagged("zirc-recorder", &outcome)).unwrap();
        assert_eq!(account.as_deref(), Some("ada-mbp"));
        assert_eq!(nanotime, 1_794_139_200_000_000_000);
        assert_eq!(WakeOutcome::of(&message.event).unwrap().after, Some(40));
        assert!(
            record_in(&tagged("#api", &outcome)).is_none(),
            "a channel's isn't for it"
        );
        let mut plain = tagged("zirc-recorder", &outcome);
        plain.command = "PRIVMSG".into();
        assert!(record_in(&plain).is_none());
    }

    #[test]
    fn keeps_each_worktrees_set_a_machine_tells_it_while_the_machine_is_fresh() {
        let set = zirc_proto::Message::new(
            "cc-1",
            zirc_proto::Event::Working {
                paths: vec!["a.rs".into()],
                continued: false,
                worktree: Some("fix".into()),
                branch: Some("fix-login".into()),
                part: Some(zirc_proto::ALONE),
                base: None,
                committed: Vec::new(),
            },
        );
        let working = WorkingSets::default();
        working.heard("ada-mbp", &set, 1_000);
        let of = |now| -> Vec<Vec<String>> {
            working
                .fresh(now)
                .into_iter()
                .map(|kept| kept.paths)
                .collect()
        };
        assert_eq!(of(1_000 + 60), [["a.rs"]]);
        // A machine that stopped telling it isn't taken at its word for long.
        assert!(of(1_000 + zirc_proto::working::STALE_SECS).is_empty());
    }

    #[test]
    fn keeps_what_a_machine_last_said_of_its_live_sessions_while_it_is_fresh() {
        let said = zirc_proto::session::Live {
            sessions: vec!["cc-1".into()],
            ..zirc_proto::session::Live::default()
        };
        heard_live("live-test-mbp".into(), said.clone(), 1_000);

        assert_eq!(live(1_000 + 60).get("live-test-mbp"), Some(&said));
        // A machine that left without a word isn't taken at its word for long.
        let stale = 1_000 + zirc_proto::working::STALE_SECS;
        assert_eq!(live(stale).get("live-test-mbp"), None);
    }
}
