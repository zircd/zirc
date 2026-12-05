//! Leases between two machines on one Ergo: one session holds a lease at a time, the other
//! waits its turn, both machines agree who's who, and the one waiting hears when it's theirs.

use std::time::Duration;

use tempfile::TempDir;
use zirc_core::ipc::{Heard, Request, Response, Watching};
use zirc_core::leases::Lease;
use zirc_proto::Event;
use zirc_test_ergo::{Ergo, require_ergo};

mod common;
use common::{Machine, WAIT};

/// A machine that watches a clone, which puts it in `#general` and `#leases`.
struct Member {
    machine: Machine,
    clone: TempDir,
}

impl std::ops::Deref for Member {
    type Target = Machine;
    fn deref(&self) -> &Machine {
        &self.machine
    }
}

impl Member {
    async fn start(ergo: &Ergo, nick: &str) -> Self {
        let machine = Machine::connect(ergo, nick).await;
        let clone = zirc_test_ergo::git::clone("git@github.com:zirc/app.git");
        machine.add_repo(None, clone.path()).await.unwrap();
        machine
            .eventually(
                |status| {
                    status
                        .channels
                        .iter()
                        .any(|it| it == zirc_proto::LEASES_CHANNEL)
                },
                "joining #leases",
            )
            .await;
        Self { machine, clone }
    }

    async fn lease(&self, name: &str, session: &str, seconds: u64) {
        self.request(Request::Lease {
            name: name.into(),
            session: session.into(),
            seconds: Some(seconds),
            pid: None,
            wait: false,
        })
        .await;
    }

    /// Asks for `name` as `zirc lease --wait` does, from this test's own process.
    async fn lease_waiting(&self, name: &str, session: &str, seconds: u64) {
        self.request(Request::Lease {
            name: name.into(),
            session: session.into(),
            seconds: Some(seconds),
            pid: Some(std::process::id()),
            wait: true,
        })
        .await;
    }

    /// The lease `name` as this machine sees it.
    async fn seen(&self, name: &str) -> Option<Lease> {
        let Ok(Response::Leases { leases }) = self.try_request(Request::Leases).await else {
            return None;
        };
        leases.into_iter().find(|lease| lease.name == name)
    }

    /// Waits until this machine sees the lease `name` as `holds` says.
    async fn sees(&self, name: &str, what: &str, holds: impl Fn(Option<&Lease>) -> bool) {
        tokio::time::timeout(WAIT, async {
            while !holds(self.seen(name).await.as_ref()) {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("timed out waiting for {what}"));
    }
}

/// Whose `lease` is, as `nick/session`, with who's waiting.
fn whose(lease: Option<&Lease>) -> (Option<String>, Vec<String>) {
    let who = |it: &zirc_core::leases::Holder| format!("{}/{}", it.nick, it.session);
    lease.map_or((None, Vec::new()), |lease| {
        (
            lease.holder.as_ref().map(who),
            lease.waiting.iter().map(who).collect(),
        )
    })
}

/// The next lease line `watching` hears.
async fn next_lease_line(watching: &mut Watching) -> String {
    tokio::time::timeout(WAIT, async {
        loop {
            if let Heard::Message(delivery) = watching.next().await.unwrap().unwrap()
                && let Event::Custom { kind, text, .. } = &delivery.message.event
                && kind == zirc_core::leases::LEASE_KIND
                && delivery.why.is_some()
            {
                return text.clone();
            }
        }
    })
    .await
    .expect("no lease line heard")
}

/// Queue and grant a lease while the session's watch is closed. The machine-wide observer
/// is a barrier: the grant's notice is in the session's backlog before it is released.
async fn grant_while_away(member: &Member, session: &str) {
    let mut observer = member.watch(None).await;
    member.lease("emulator", "holder", 600).await;
    member
        .sees("emulator", "the first holder", |lease| {
            whose(lease).0.as_deref() == Some("alpha/holder")
        })
        .await;
    member.lease("emulator", session, 600).await;
    member
        .request(Request::LeaseRelease {
            name: "emulator".into(),
            session: "holder".into(),
        })
        .await;
    loop {
        let delivery = common::next(&mut observer).await;
        if delivery.message.session == zirc_proto::NO_SESSION
            && matches!(&delivery.message.event, Event::Custom { kind, .. }
                if kind == zirc_core::leases::LEASE_KIND)
        {
            break;
        }
    }
}

#[tokio::test]
async fn a_stale_lease_cannot_turn_background_notes_into_a_replay_wake() {
    let ergo = require_ergo!();
    let member = Member::start(&ergo, "alpha").await;
    let mut watch = member.watch(Some("cc-a")).await;
    let (ci, mut ci_in) = zirc_test_irc::integration(&ergo, "zirc-ci").await;
    zirc_test_irc::joins(&ci, &mut ci_in, "#agents").await;
    let background = "cc-a: landed feature as 1a2b3c4 (build 7)";
    ci.privmsg("#agents", background).unwrap();
    assert_eq!(common::next_post_why(&mut watch).await.1, None);
    drop(watch);
    member
        .eventually(
            |status| !status.watching.iter().any(|s| s.as_deref() == Some("cc-a")),
            "the one-shot watch closing",
        )
        .await;
    grant_while_away(&member, "cc-a").await;
    member
        .request(Request::LeaseRelease {
            name: "emulator".into(),
            session: "cc-a".into(),
        })
        .await;

    let mut watch = member.watch(Some("cc-a")).await;
    // A line heard but not addressed to us is a barrier after catch-up. Nothing before it
    // may have woken us; the useful background note must still wait for a real trigger.
    ci.privmsg("#agents", "cc-other: marker").unwrap();
    let before = common::until_marker(&mut watch, |h| common::says(h, "cc-other: marker")).await;
    assert!(
        !before
            .iter()
            .any(|h| matches!(h, Heard::Message(d) if d.why.is_some())),
        "{before:?}"
    );

    let wake = "cc-a: can you check the failure?";
    ci.privmsg("#agents", wake).unwrap();
    let after = common::until_marker(&mut watch, |h| common::says(h, wake)).await;
    assert_eq!(
        after.iter().filter(|h| common::says(h, background)).count(),
        1
    );
    assert!(after.iter().any(|h| matches!(h, Heard::Message(d)
        if common::says(h, wake) && d.why.is_some())));
}

#[tokio::test]
async fn a_current_lease_replays_and_is_recorded_as_a_wake() {
    let ergo = require_ergo!();
    let member = Member::start(&ergo, "alpha").await;
    drop(member.watch(Some("cc-a")).await);
    member
        .eventually(
            |status| !status.watching.iter().any(|s| s.as_deref() == Some("cc-a")),
            "the one-shot watch closing",
        )
        .await;
    grant_while_away(&member, "cc-a").await;
    let mut watch = member.watch(Some("cc-a")).await;
    let lease = loop {
        let delivery = common::next(&mut watch).await;
        if matches!(&delivery.message.event, Event::Custom { kind, .. }
            if kind == zirc_core::leases::LEASE_KIND)
        {
            break delivery;
        }
    };
    assert!(lease.why.is_some());
    let Response::RecentWakes { wakes } = member
        .request(Request::RecentWakes {
            session: "cc-a".into(),
        })
        .await
    else {
        panic!("not recent wakes");
    };
    assert_eq!(wakes.len(), 1, "only the lease, not catch-up's framing");
    assert_eq!(wakes[0].told.as_ref(), &Response::Delivery(lease));
}

#[tokio::test]
async fn one_session_holds_a_lease_at_a_time_and_the_next_hears_its_turn() {
    let ergo = require_ergo!();
    let alpha = Member::start(&ergo, "alpha").await;
    let beta = Member::start(&ergo, "beta").await;
    let mut beta_hears = beta.watch(Some("cc-b")).await;
    let mut alpha_hears = alpha.watch(Some("cc-a")).await;

    alpha.lease("emulator", "cc-a", 600).await;
    let held_by_alpha = |lease: Option<&Lease>| whose(lease).0.as_deref() == Some("alpha/cc-a");
    alpha
        .sees("emulator", "alpha holding it", held_by_alpha)
        .await;
    beta.sees("emulator", "beta hearing alpha holds it", held_by_alpha)
        .await;

    // Beta waits its turn, and both machines agree on the queue.
    beta.lease("emulator", "cc-b", 600).await;
    let queued = |lease: Option<&Lease>| {
        whose(lease) == (Some("alpha/cc-a".into()), vec!["beta/cc-b".into()])
    };
    beta.sees("emulator", "beta queued behind alpha", queued)
        .await;
    alpha
        .sees("emulator", "alpha seeing beta queued", queued)
        .await;
    let lease = beta.seen("emulator").await.unwrap();
    assert!(!lease.holder.unwrap().mine && lease.waiting[0].mine);

    // Nobody gives back another session's lease.
    let refused = beta
        .try_request(Request::LeaseRelease {
            name: "emulator".into(),
            session: "cc-a".into(),
        })
        .await
        .unwrap_err();
    assert!(refused.to_string().contains("neither holds"), "{refused}");

    // Alpha gives it back: beta's turn, and its watch hears so.
    alpha
        .try_request(Request::LeaseRelease {
            name: "emulator".into(),
            session: "cc-a".into(),
        })
        .await
        .unwrap();
    let line = next_lease_line(&mut beta_hears).await;
    assert!(line.starts_with("cc-b: lease emulator is yours"), "{line}");
    // Alpha's was free when it asked: `zirc lease` said it was its, so its watch doesn't.
    // Beta naming cc-a comes after anything alpha's watch would have been told of it.
    beta.request(common::plain_post(
        beta.clone.path(),
        "cc-b",
        "cc-a: marker",
        zirc_core::ipc::Target::Agents,
    ))
    .await;
    let told: Vec<String> = common::until_marker(&mut alpha_hears, |heard| {
        common::says(heard, "cc-a: marker")
    })
    .await
    .iter()
    .filter_map(|heard| match heard {
        Heard::Message(delivery) if delivery.why.is_some() => match &delivery.message.event {
            Event::Custom { kind, text, .. } if kind == zirc_core::leases::LEASE_KIND => {
                Some(text.clone())
            }
            _ => None,
        },
        _ => None,
    })
    .collect();
    assert!(told.is_empty(), "{told:?}");
    let held_by_beta = |lease: Option<&Lease>| whose(lease).0.as_deref() == Some("beta/cc-b");
    alpha
        .sees("emulator", "alpha seeing beta hold it", held_by_beta)
        .await;

    // A lease ends by itself.
    alpha.lease("simulator", "cc-a", 2).await;
    alpha
        .sees("simulator", "alpha holding the simulator", |lease| {
            whose(lease).0.is_some()
        })
        .await;
    beta.sees("simulator", "the simulator's lease ending", |lease| {
        lease.is_none()
    })
    .await;
}

#[tokio::test]
async fn two_sessions_hold_a_build_and_the_others_wait() {
    let ergo = require_ergo!();
    let alpha = Member::start(&ergo, "alpha").await;
    let beta = Member::start(&ergo, "beta").await;
    alpha.lease("build", "cc-a", 600).await;
    beta.lease("build", "cc-b", 600).await;
    alpha.lease("build", "cc-c", 600).await;
    let one = |lease: Option<&Lease>| {
        lease.is_some_and(|lease| {
            let sessions = |list: &[zirc_core::leases::Holder]| {
                list.iter().map(|it| it.session.clone()).collect::<Vec<_>>()
            };
            sessions(&lease.holders) == ["cc-a", "cc-b"] && sessions(&lease.waiting) == ["cc-c"]
        })
    };
    alpha
        .sees("build", "two holders and one waiting", one)
        .await;
    beta.sees("build", "beta agreeing", one).await;
}

/// `tools/bazel` asked for an hour while one build ran at a time (here the emulator's lease,
/// which still has one slot): the fourth session's turn
/// is past the longest a request waits, if each ahead ran its hour. zircd then said nobody
/// here waited for it, so each command asked again, and each `zirc lease release` gave back
/// one request while the next came back as the queue shortened: a session was a waiter or
/// the holder again seconds after it "gave back lease build", five times over (3 Dec 2026).
#[tokio::test]
async fn a_session_that_gave_a_lease_back_never_comes_back_to_its_queue() {
    let ergo = require_ergo!();
    let alpha = Member::start(&ergo, "alpha").await;
    let sessions = |list: &[zirc_core::leases::Holder]| {
        list.iter().map(|it| it.session.clone()).collect::<Vec<_>>()
    };
    for session in ["cc-a", "cc-b", "cc-c"] {
        alpha.lease("emulator", session, 3600).await;
    }
    // Asked for by three commands, one interrupted: it waits once.
    for _ in 0..3 {
        alpha.lease_waiting("emulator", "cc-x", 3600).await;
    }
    // Once cc-a's request has settled.
    let queued = |lease: Option<&Lease>| {
        lease.is_some_and(|lease| {
            sessions(&lease.holders) == ["cc-a"]
                && sessions(&lease.waiting) == ["cc-b", "cc-c", "cc-x"]
        })
    };
    alpha.sees("emulator", "cc-x waiting once", queued).await;
    let release = |session: &'static str| {
        alpha.request(Request::LeaseRelease {
            name: "emulator".into(),
            session: session.into(),
        })
    };
    // The queue shortens, cc-x gives it back, and it shortens again: cc-x stays gone.
    release("cc-a").await;
    release("cc-b").await;
    release("cc-x").await;
    let only_c = |lease: Option<&Lease>| {
        lease.is_some_and(|lease| sessions(&lease.holders) == ["cc-c"] && lease.waiting.is_empty())
    };
    alpha
        .sees("emulator", "cc-c alone holding it", only_c)
        .await;
    release("cc-c").await;
    assert_eq!(alpha.seen("emulator").await, None);
}

#[tokio::test]
async fn lease_events_are_kept_in_leases_and_read_back_by_a_machine_that_joins_later() {
    let ergo = require_ergo!();
    let (ada, mut heard) = zirc_test_irc::person(&ergo, "ada").await;
    ada.join(zirc_proto::LEASES_CHANNEL).unwrap();
    let alpha = Member::start(&ergo, "alpha").await;
    alpha.lease("emulator", "cc-1", 600).await;
    // One in #leases gets it as a PRIVMSG, which its history keeps.
    let line = zirc_test_irc::next_matching(&mut heard, |line| {
        line.command == "PRIVMSG"
            && zirc_proto::decode(&line.params[1]).ok().flatten().is_some_and(|message| {
                matches!(&message.event, Event::Custom { kind, .. } if kind == zirc_core::leases::LEASE_KIND)
            })
    })
    .await;
    assert_eq!(line.params[0], zirc_proto::LEASES_CHANNEL, "{line:?}");
    alpha
        .sees("emulator", "alpha holding it", |lease| {
            whose(lease).0.as_deref() == Some("alpha/cc-1")
        })
        .await;
    // A machine that joins afterwards reads it back from the history, alpha saying nothing
    // more, and agrees who holds it.
    let beta = Member::start(&ergo, "beta").await;
    beta.sees("emulator", "beta seeing alpha hold it", |lease| {
        whose(lease).0.as_deref() == Some("alpha/cc-1")
    })
    .await;
}

#[tokio::test]
async fn a_session_waiting_with_wait_gets_its_turn_without_its_watch_waking() {
    waiting_command_and_watch(None, false).await;
}

#[tokio::test]
async fn codex_is_woken_for_its_lease_even_with_a_waiting_command() {
    waiting_command_and_watch(Some(zirc_proto::CODEX), true).await;
}

#[tokio::test]
async fn claude_code_keeps_the_waiting_command_notification_only() {
    waiting_command_and_watch(Some(zirc_proto::CLAUDE_CODE), false).await;
}

async fn waiting_command_and_watch(tool: Option<&str>, wakes: bool) {
    let ergo = require_ergo!();
    let alpha = Member::start(&ergo, "alpha").await;
    let beta = Member::start(&ergo, "beta").await;
    beta.request(Request::Name {
        session: "cc-b".into(),
        tool: tool.map(str::to_owned),
        name: None,
        avatar: None,
        title: None,
        tool_title: None,
        tool_session: None,
        pid: None,
        surface: None,
        link: None,
    })
    .await;
    let mut beta_hears = beta.watch(Some("cc-b")).await;
    alpha.lease("emulator", "cc-a", 600).await;
    let held_by =
        |who: &'static str| move |lease: Option<&Lease>| whose(lease).0.as_deref() == Some(who);
    beta.sees(
        "emulator",
        "beta hearing alpha holds it",
        held_by("alpha/cc-a"),
    )
    .await;

    // A waiting command substitutes for the watch only when its harness wakes on output.
    beta.lease_waiting("emulator", "cc-b", 600).await;
    alpha
        .request(Request::LeaseRelease {
            name: "emulator".into(),
            session: "cc-a".into(),
        })
        .await;
    beta.sees("emulator", "beta holding it", held_by("beta/cc-b"))
        .await;
    let woke = tokio::time::timeout(Duration::from_secs(3), next_lease_line(&mut beta_hears)).await;
    assert_eq!(woke.is_ok(), wakes, "tool {tool:?}, watch result: {woke:?}");
    if let Ok(line) = woke {
        assert!(line.contains("lease emulator is yours"), "{line}");
    }
}
