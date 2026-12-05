//! Presence as zircd keeps it: a machine's working set goes to people as a TAGMSG, which no
//! history keeps, as it changes, and to the office's recorder, which keeps it for whoever
//! joins, never said again to them; a session is watching only while its
//! watch is open, and one whose watch has been gone three minutes gives back its leases, a
//! desk's after fifteen, so it stops holding up the next session waiting.

use std::time::Duration;

use tempfile::TempDir;
use zirc_core::ipc::{Request, Response};
use zirc_irc::{Incoming, Line};
use zirc_proto::Event;
use zirc_test_ergo::{Ergo, require_ergo};

mod common;
use common::*;

/// The paths of the next working set `nick` says in `#api`, as a person's client hears it:
/// failing the test if it comes as a PRIVMSG, which history would keep.
async fn next_working_tagmsg(incoming: &mut Incoming, nick: &str) -> Vec<String> {
    let working = |line: &Line| {
        line.source
            .as_deref()
            .is_some_and(|source| source.starts_with(&format!("{nick}!")))
            && line
                .tag(zirc_proto::EVENT_TAG)
                .and_then(|payload| zirc_proto::from_payload(payload).ok())
                .or_else(|| {
                    line.params
                        .get(1)
                        .and_then(|body| zirc_proto::decode(body).ok().flatten())
                })
                .is_some_and(|message| matches!(message.event, Event::Working { .. }))
    };
    let line = zirc_test_irc::next_matching(incoming, working).await;
    assert_eq!(
        line.command, "TAGMSG",
        "a working set kept out of history: {line:?}"
    );
    let message = zirc_proto::from_payload(line.tag(zirc_proto::EVENT_TAG).unwrap()).unwrap();
    let Event::Working { paths, .. } = message.event else {
        unreachable!()
    };
    paths
}

/// A worktree's set goes as it changes: to the people in `#agents`, as a TAGMSG, and to the
/// office's recorder, which keeps it for whoever comes later. Nobody joining or asking hears it
/// again: a busy machine's sets, said again to each newcomer, were some 250 lines, 12 s at the
/// 20 a second a server lets one connection send, every time an app opened (2 Dec 2026).
#[tokio::test]
async fn a_working_set_goes_as_it_changes_to_people_and_the_office_and_never_again_to_newcomers() {
    let ergo = require_ergo!();
    // The office's recorder, as the tenant's sidecar connects it.
    let (_recorder, mut recorder_in) =
        zirc_test_irc::person(&ergo, zirc_proto::activity::RECORDER).await;
    let (ada, mut ada_in) = zirc_test_irc::person(&ergo, "ada").await;
    zirc_test_irc::joins(&ada, &mut ada_in, "#agents").await;
    let alpha = Machine::start(&ergo, "alpha").await;
    let clone = clone();
    alpha.add_repo(None, clone.path()).await.unwrap();
    alpha
        .eventually(
            |status| status.channels.iter().any(|c| c == "#agents"),
            "joining #agents",
        )
        .await;

    std::fs::write(clone.path().join("README.md"), "alpha's take\n").unwrap();
    assert_eq!(
        next_working_tagmsg(&mut ada_in, "alpha").await,
        ["README.md"]
    );
    assert_eq!(
        next_working_tagmsg(&mut recorder_in, "alpha").await,
        ["README.md"]
    );

    // Bob joining, CI joining for a line, and an app asking, as one attaching to an account
    // that's always in the channel does: none hears it again.
    let (bob, mut bob_in) = zirc_test_irc::person(&ergo, "bob").await;
    zirc_test_irc::joins(&bob, &mut bob_in, "#agents").await;
    let (ci, mut ci_in) = zirc_test_irc::person(&ergo, zirc_proto::ci::NICK).await;
    zirc_test_irc::joins(&ci, &mut ci_in, "#agents").await;
    ada.send(zirc_core::presence::ask("#agents")).unwrap();
    assert!(
        tokio::time::timeout(
            Duration::from_secs(3),
            next_working_tagmsg(&mut bob_in, "alpha")
        )
        .await
        .is_err(),
        "said again to a newcomer"
    );
}

/// A machine on `clock`, watching a clone of zirc/app, in `#general`.
async fn member(ergo: &Ergo, nick: &str, clock: &zircd::Clock) -> (Machine, TempDir) {
    let hooks = zircd::Hooks {
        clock: clock.clone(),
        ..zircd::Hooks::default()
    };
    let machine = Machine::hooked(ergo, nick, hooks).await;
    let clone = zirc_test_ergo::git::clone("git@github.com:zirc/app.git");
    machine.add_repo(None, clone.path()).await.unwrap();
    machine
        .eventually(
            |status| status.channels.iter().any(|c| c == "#general"),
            "joining #general",
        )
        .await;
    (machine, clone)
}

async fn lease(machine: &Machine, name: &str, session: &str) {
    machine
        .request(Request::Lease {
            name: name.into(),
            session: session.into(),
            seconds: Some(3600),
            pid: None,
            wait: false,
        })
        .await;
}

/// Who holds lease `name` and who waits, by session, as `machine` sees it.
async fn holders(machine: &Machine, name: &str) -> (Vec<String>, Vec<String>) {
    let Ok(Response::Leases { leases }) = machine.try_request(Request::Leases).await else {
        return (Vec::new(), Vec::new());
    };
    let sessions = |list: &[zirc_core::leases::Holder]| -> Vec<String> {
        list.iter().map(|it| it.session.clone()).collect()
    };
    leases
        .iter()
        .find(|lease| lease.name == name)
        .map(|lease| (sessions(&lease.holders), sessions(&lease.waiting)))
        .unwrap_or_default()
}

async fn until_holders(machine: &Machine, name: &str, holding: &[&str], waiting: &[&str]) {
    zirc_test_irc::eventually(
        &format!("{name} held by {holding:?}, {waiting:?} waiting"),
        || async { holders(machine, name).await == (to_strings(holding), to_strings(waiting)) },
    )
    .await;
}

fn to_strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|&it| it.to_owned()).collect()
}

#[tokio::test]
async fn a_session_whose_watch_has_gone_three_minutes_gives_back_its_leases() {
    let ergo = require_ergo!();
    let clock = zircd::Clock::default();
    let (alpha, _alpha_clone) = member(&ergo, "alpha", &clock).await;
    let (beta, _beta_clone) = member(&ergo, "beta", &zircd::Clock::default()).await;

    // cc-gone and cc-here each hold a device, which no idleness gives back, and cc-next on
    // beta waits behind cc-gone.
    let gone = alpha.watch(Some("cc-gone")).await;
    let _here = alpha.watch(Some("cc-here")).await;
    let mut waiting = beta.watch(Some("cc-next")).await;
    lease(&alpha, "emulator", "cc-gone").await;
    lease(&alpha, "simulator", "cc-here").await;
    until_holders(&beta, "emulator", &["cc-gone"], &[]).await;
    lease(&beta, "emulator", "cc-next").await;
    until_holders(&alpha, "emulator", &["cc-gone"], &["cc-next"]).await;
    until_holders(&alpha, "simulator", &["cc-here"], &[]).await;

    // cc-gone's watch ends: it's no longer watching, at once.
    drop(gone);
    alpha
        .eventually(
            |status| {
                !status.watching.contains(&Some("cc-gone".into()))
                    && status.watching.contains(&Some("cc-here".into()))
            },
            "cc-gone no longer watching",
        )
        .await;

    // Three minutes on, by alpha's clock, its lease is given back and cc-next has it. The
    // clock moves a minute at a time, as zircd notices a watch gone at its next look.
    zirc_test_irc::eventually("cc-gone's lease given back", || async {
        clock.advance(Duration::from_mins(1));
        holders(&alpha, "emulator").await.0 == ["cc-next"]
    })
    .await;
    let line = loop {
        let delivery = next(&mut waiting).await;
        if delivery.why.is_some()
            && let Event::Custom { kind, text, .. } = &delivery.message.event
            && kind == zirc_core::leases::LEASE_KIND
        {
            break text.clone();
        }
    };
    assert!(
        line.starts_with("cc-next: lease emulator is yours"),
        "{line}"
    );
    // cc-here, still watching, keeps its own through the same minutes: the look that gave
    // cc-gone's back looked at it too.
    assert_eq!(holders(&alpha, "simulator").await.0, ["cc-here"]);
}
