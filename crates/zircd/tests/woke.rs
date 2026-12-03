//! What agents do, said where people see it: a wake's line and a settled overlap's.

use zirc_core::ipc::{Request, Response, Why};
use zirc_proto::Event;
use zirc_proto::woke::{Settled, Woke};
use zirc_test_ergo::require_ergo;

mod common;
use common::*;

/// Alpha and beta, each with a session working in its clone: `cc-a` and `cc-b`.
async fn two_sessions(ergo: &zirc_test_ergo::Ergo) -> [(Machine, tempfile::TempDir); 2] {
    let machines = two_machines(ergo).await;
    for ((machine, clone), session) in machines.iter().zip(["cc-a", "cc-b"]) {
        machine
            .request(Request::RepoAdd {
                path: clone.path().to_owned(),
                session: Some(session.into()),
            })
            .await;
    }
    machines
}

/// `session` on `machine`, in `repo`, says it settled README.md with `with`, who lands first.
async fn settle(machine: &Machine, repo: &std::path::Path, session: &str, with: &str) -> Response {
    machine
        .request(Request::Settle {
            repo: repo.to_owned(),
            session: session.into(),
            with: with.into(),
            first: "cc-b".into(),
            paths: vec![repo.join("README.md")],
            same_lines: false,
            agreed: zirc_proto::woke::Agreed::Order,
        })
        .await
}

#[tokio::test]
async fn a_wake_says_no_line() {
    let ergo = require_ergo!();
    let [(alpha, _alpha_clone), (beta, beta_clone)] = two_sessions(&ergo).await;
    let mut woken = alpha.watch(Some("cc-a")).await;
    let mut everything = beta.watch(None).await;
    post(
        &beta,
        beta_clone.path(),
        "cc-b",
        "cc-a: is the cache keyed by branch?",
    )
    .await;
    assert_eq!(next_post_why(&mut woken).await.1, Some(Why::Mention));
    // No line says it (3 Dec 2026): nothing of zircd's wake comes before the next post.
    post(&beta, beta_clone.path(), "cc-b", "marker").await;
    loop {
        let delivery = next(&mut everything).await;
        assert!(
            Woke::of(&delivery.message.event).is_none(),
            "a wake's line: {delivery:?}"
        );
        if matches!(&delivery.message.event, Event::Text { body } if body == "marker") {
            break;
        }
    }
}

#[tokio::test]
async fn what_woke_a_session_is_kept_as_its_watch_was_told_it() {
    let ergo = require_ergo!();
    let [(alpha, _alpha_clone), (beta, beta_clone)] = two_sessions(&ergo).await;
    let mut woken = alpha.watch(Some("cc-a")).await;
    post(&beta, beta_clone.path(), "cc-b", "cc-a: which port?").await;
    assert_eq!(next_post_why(&mut woken).await.1, Some(Why::Mention));
    let Response::RecentWakes { wakes } = alpha
        .request(Request::RecentWakes {
            session: "cc-a".into(),
        })
        .await
    else {
        panic!("not its recent wakes");
    };
    let [wake] = wakes.as_slice() else {
        panic!("one wake: {wakes:?}");
    };
    let Response::Delivery(told) = wake.told.as_ref() else {
        panic!("a message: {wake:?}");
    };
    assert_eq!(told.why, Some(Why::Mention));
    assert_eq!(told.message.event.human_text(), "cc-a: which port?");
}

#[tokio::test]
async fn a_settled_overlap_is_said_once_and_wakes_no_one() {
    let ergo = require_ergo!();
    let [(alpha, alpha_clone), (beta, beta_clone)] = two_sessions(&ergo).await;
    let mut other = beta.watch(Some("cc-b")).await;
    // Heard of, so alpha knows where cc-b works.
    post(&beta, beta_clone.path(), "cc-b", "taking: the cache").await;
    let mut hears = alpha.watch(None).await;
    post(&beta, beta_clone.path(), "cc-b", "still on the cache").await;
    next_post(&mut hears).await;
    let Response::Settled { text, said, .. } =
        settle(&alpha, alpha_clone.path(), "cc-a", "beta/cc-b").await
    else {
        panic!("not settled");
    };
    assert!(said);
    assert_eq!(
        text,
        "overlap settled: cc-b lands first, cc-a rebases onto it: README.md (different lines, \
         no conflict)"
    );
    let said = loop {
        let delivery = next(&mut other).await;
        if let Some(settled) = Settled::of(&delivery.message.event) {
            break (settled, delivery.why);
        }
    };
    assert!(said.0.between(("alpha", "cc-a"), ("beta", "cc-b")));
    assert_eq!((said.0.first.session.as_str(), said.1), ("cc-b", None));
    // The other side saying the same is told it's said, and says nothing more.
    let Response::Settled { said, .. } =
        settle(&beta, beta_clone.path(), "cc-b", "alpha/cc-a").await
    else {
        panic!("not settled");
    };
    assert!(!said);
}
