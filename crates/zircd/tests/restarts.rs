//! zircd's server going away and coming back: a daemon whose Ergo restarts reconnects,
//! says again what its sessions are working on, and reads its leases back from #leases.

use zirc_core::ipc::{Request, Response};
use zirc_core::leases::Lease;
use zirc_test_ergo::Ergo;

mod common;
use common::*;

/// The lease `name` as `machine` sees it.
async fn seen(machine: &Machine, name: &str) -> Option<Lease> {
    let Ok(Response::Leases { leases }) = machine.try_request(Request::Leases).await else {
        return None;
    };
    leases.into_iter().find(|lease| lease.name == name)
}

fn held_by(lease: Option<&Lease>, nick: &str, session: &str) -> bool {
    lease
        .and_then(|lease| lease.holder.as_ref())
        .is_some_and(|holder| holder.nick == nick && holder.session == session)
}

/// Waits until `peer` lists cc-a's intent for `src`, the one zircd says for it as it changes
/// files there.
async fn sees_auto_intent(peer: &Peer, what: &str) {
    until_who(
        &peer.machine,
        |channels| {
            channels.iter().any(|c| {
                c.intents
                    .iter()
                    .any(|i| i.session == "cc-a" && i.paths == ["src"])
            })
        },
        &format!("cc-a's intent for src: {what}"),
    )
    .await;
}

/// Waits until `peer` sees alpha's cc-a holding the emulator.
async fn sees_lease(peer: &Peer, what: &str) {
    zirc_test_irc::eventually(&format!("alpha holding the emulator: {what}"), || async {
        held_by(
            seen(&peer.machine, "emulator").await.as_ref(),
            "alpha",
            "cc-a",
        )
    })
    .await;
}

/// Waits until `nicks` are all in `#api`, as a person who joins it sees.
async fn in_api_again(ergo: &zirc_test_ergo::Ergo, nicks: &[&str]) {
    let (ada, mut ada_in) = zirc_test_irc::person(ergo, "ada").await;
    zirc_test_irc::joins(&ada, &mut ada_in, "#agents").await;
    tokio::time::timeout(WAIT, async {
        loop {
            ada.send(zirc_irc::Line::new("NAMES", ["#agents"])).unwrap();
            let names = zirc_test_irc::next_matching(&mut ada_in, |line| line.command == "353")
                .await
                .params
                .last()
                .cloned()
                .unwrap_or_default();
            let here = |nick: &str| {
                names
                    .split(' ')
                    .any(|n| n.trim_start_matches(['@', '+']) == nick)
            };
            if nicks.iter().all(|nick| here(nick)) {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("everyone in #api again");
}

/// alpha's cc-a asks for the emulator, for an hour.
async fn takes_the_emulator(alpha: &Peer) {
    alpha
        .machine
        .request(Request::Lease {
            name: "emulator".into(),
            session: "cc-a".into(),
            seconds: Some(3600),
            pid: None,
            wait: false,
        })
        .await;
}

// A lease #leases's history doesn't have, such as one asked for before leases were said
// there, is known to its machine alone, from what it saved: it says it again once it has
// read #leases back, or nobody who joins later, the office's server among them, learns of
// it. Here the server keeps its history in memory, so restarted it has none.
#[tokio::test]
async fn a_lease_the_history_lacks_is_said_again_by_its_machine_as_it_joins() {
    let Some(mut ergo) = Ergo::start() else {
        return;
    };
    let alpha = Peer::join(Machine::start(&ergo, "alpha").await, Some("cc-a")).await;
    let _alpha_watch = alpha.watch().await;
    takes_the_emulator(&alpha).await;
    sees_lease(&alpha, "alpha's own, before").await;

    ergo.restart();

    let delta = Peer::join(Machine::start(&ergo, "delta").await, Some("cc-d")).await;
    sees_lease(&delta, "delta, new, with no history to read it from").await;
}

// The same with zircd itself restarted meanwhile: what it holds, it saved.
#[tokio::test]
async fn a_restarted_machine_says_again_the_lease_it_saved_that_the_history_lacks() {
    let Some(mut ergo) = Ergo::start() else {
        return;
    };
    let alpha = Peer::join(Machine::start(&ergo, "alpha").await, Some("cc-a")).await;
    let watch = alpha.watch().await;
    takes_the_emulator(&alpha).await;
    sees_lease(&alpha, "alpha's own, before").await;
    drop(watch);

    let Peer { machine, clone, .. } = alpha;
    let machine = machine.restart_after(async { ergo.restart() }).await;
    let alpha = Peer {
        machine,
        clone,
        session: Some("cc-a"),
    };
    let _alpha_watch = alpha.watch().await;

    let delta = Peer::join(Machine::start(&ergo, "delta").await, Some("cc-d")).await;
    sees_lease(&delta, "delta, new, after alpha's zircd restarted").await;
    sees_lease(&alpha, "alpha's own, after").await;
}

#[tokio::test]
async fn after_ergo_restarts_a_held_lease_and_an_intent_are_known_to_all_again() {
    // History on disk, as every tenant's server keeps it: #leases's survives the restart.
    let Some(mut ergo) = Ergo::start_with(zirc_test_ergo::HISTORY) else {
        return;
    };
    let alpha = Peer::join(Machine::start(&ergo, "alpha").await, Some("cc-a")).await;
    let beta = Peer::join(Machine::start(&ergo, "beta").await, Some("cc-b")).await;
    let _alpha_watch = alpha.watch().await;
    takes_the_emulator(&alpha).await;
    alpha.edits("src/login.rs", "fn login() {}\n");
    sees_auto_intent(&beta, "beta, before").await;
    sees_lease(&beta, "beta, before").await;

    // The server goes away and comes back with nobody in its channels, as for an upgrade.
    // A machine forgets what it heard when its connection drops, so beta knows the intent
    // again once alpha, reconnected, has said it anew, and the lease once it has read #leases
    // back.
    ergo.restart();
    // Both are in #api on the new server, which only a new connection can be: so each has
    // dropped its old one, and what it heard over it, by now.
    in_api_again(&ergo, &["alpha", "beta"]).await;
    sees_auto_intent(&beta, "beta, after").await;
    sees_lease(&beta, "beta, after").await;
    sees_lease(&alpha, "alpha's own, after").await;
    // And machines new to the server learn both as they join, one just after the other: a
    // machine joining just after another once heard of no lease (build 3366), when they were
    // said again to one who joined at most once a minute.
    let delta = Peer::join(Machine::start(&ergo, "delta").await, Some("cc-d")).await;
    let gamma = Peer::join(Machine::start(&ergo, "gamma").await, Some("cc-g")).await;
    sees_lease(&delta, "delta, new").await;
    sees_auto_intent(&gamma, "gamma, new").await;
    sees_lease(&gamma, "gamma, new").await;
}
