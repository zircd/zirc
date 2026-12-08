//! Landings, CI lines and the branches that landed: whom they wake.

use zirc_core::ipc::{Request, Response, Target, Watching, Why};
use zirc_proto::Event;
use zirc_test_ergo::git::git;
use zirc_test_ergo::require_ergo;

mod common;
use common::*;

/// `lines.txt` pushed from main to a remote of its own, and the login session changing its
/// line 9: the remote, and the session's watch once zircd has seen both.
async fn login_on_line_9(
    machine: &Machine,
    main_root: &std::path::Path,
    login_root: &std::path::Path,
) -> (tempfile::TempDir, Watching) {
    let remote = tempfile::tempdir().unwrap();
    git(remote.path(), &["init", "--quiet", "--bare"]);
    let url = remote.path().to_str().unwrap();
    git(main_root, &["remote", "set-url", "origin", url]);
    std::fs::write(main_root.join("lines.txt"), ten_lines(0, "")).unwrap();
    git(main_root, &["add", "lines.txt"]);
    git(main_root, &["commit", "--quiet", "--message", "Lines"]);
    git(login_root, &["merge", "--quiet", "--ff-only", "main"]);
    git(main_root, &["push", "--quiet", "origin", "main"]);
    let login_hears = machine.watch(Some("cc-login")).await;
    until_who(
        machine,
        |channels| channels.iter().any(|c| !c.landings.is_empty()),
        "the first push",
    )
    .await;
    std::fs::write(login_root.join("lines.txt"), ten_lines(9, "login's")).unwrap();
    until_who(
        machine,
        |channels| {
            channels
                .iter()
                .flat_map(|c| &c.members)
                .any(|m| m.session.as_deref() == Some("cc-login") && m.paths == ["lines.txt"])
        },
        "the login worktree's change",
    )
    .await;

    (remote, login_hears)
}

#[tokio::test]
async fn a_landing_in_other_lines_of_a_sessions_file_waits_for_its_next_wake() {
    let ergo = require_ergo!();
    let (machine, _main, main_root, login_root) = machine_with_a_session_worktree(&ergo).await;
    let (_remote, mut login_hears) = login_on_line_9(&machine, &main_root, &login_root).await;

    // Main lands line 1: the login session's file, not its lines. No wake.
    std::fs::write(main_root.join("lines.txt"), ten_lines(1, "main's")).unwrap();
    git(
        &main_root,
        &["commit", "--quiet", "--all", "--message", "Line 1"],
    );
    git(&main_root, &["push", "--quiet", "origin", "main"]);
    let apart = loop {
        let delivery = next(&mut login_hears).await;
        if matches!(&delivery.message.event, Event::Push { subjects, .. } if subjects == &["Line 1"])
        {
            break delivery;
        }
    };
    assert_eq!(apart.why, None);

    // Then main lands next to line 9, the login session's own: a conflict ahead wakes it,
    // and the landing that waited is said again with it, as one that changed its files.
    let mut both = ten_lines(1, "main's");
    both = both.replace("line 8\n", "main's eight\n");
    std::fs::write(main_root.join("lines.txt"), both).unwrap();
    git(
        &main_root,
        &["commit", "--quiet", "--all", "--message", "Line 8"],
    );
    git(&main_root, &["push", "--quiet", "origin", "main"]);
    let mut waited = None;
    loop {
        match heard(&mut login_hears).await {
            zirc_core::ipc::Heard::Overlap(pushed) if pushed.pushed.is_some() => {
                assert_eq!(pushed.why, Some(Why::Overlap));
                break;
            }
            zirc_core::ipc::Heard::Message(delivery) if matches!(&delivery.message.event, Event::Push { subjects, .. } if subjects == &["Line 1"]) =>
            {
                waited = delivery.why;
            }
            _ => {}
        }
    }
    assert_eq!(
        waited,
        Some(Why::Landing),
        "the landing that waited comes with the wake"
    );
}

#[tokio::test]
async fn a_landing_wakes_the_sessions_it_changes_files_under_but_not_one_already_at_it() {
    let ergo = require_ergo!();
    let (machine, _main, main_root, login_root) = machine_with_a_session_worktree(&ergo).await;
    let remote = tempfile::tempdir().unwrap();
    git(remote.path(), &["init", "--quiet", "--bare"]);
    git(
        &main_root,
        &[
            "remote",
            "set-url",
            "origin",
            remote.path().to_str().unwrap(),
        ],
    );
    std::fs::write(main_root.join("lines.txt"), ten_lines(0, "")).unwrap();
    git(&main_root, &["add", "lines.txt"]);
    git(&main_root, &["commit", "--quiet", "--message", "Lines"]);
    git(&main_root, &["push", "--quiet", "origin", "main"]);
    let mut login_hears = machine.watch(Some("cc-login")).await;
    // Once zircd has seen main pushed, the next push says what it changed.
    until_who(
        &machine,
        |channels| channels.iter().any(|c| !c.landings.is_empty()),
        "the first push",
    )
    .await;

    // The login session changes lines.txt; main lands a change to it.
    std::fs::write(login_root.join("lines.txt"), ten_lines(9, "login's")).unwrap();
    until_who(
        &machine,
        |channels| {
            channels
                .iter()
                .flat_map(|c| &c.members)
                .any(|m| m.session.as_deref() == Some("cc-login") && m.paths == ["lines.txt"])
        },
        "the login worktree's change",
    )
    .await;
    std::fs::write(main_root.join("lines.txt"), ten_lines(1, "main's")).unwrap();
    git(
        &main_root,
        &["commit", "--quiet", "--all", "--message", "Main's line"],
    );
    git(&main_root, &["push", "--quiet", "origin", "main"]);
    // It changed another line of the file than the login session does: heard, and no wake.
    // It waits as a note for the session's next wake (the test below).
    let push = loop {
        let delivery = next(&mut login_hears).await;
        if matches!(&delivery.message.event, Event::Push { subjects, .. } if subjects == &["Main's line"])
        {
            break delivery;
        }
    };
    assert_eq!(
        push.why, None,
        "other lines of its file: a note, not a wake"
    );

    // Main makes another change, the login worktree catches up to it before it's pushed,
    // and then it lands: the login session is at it already.
    std::fs::write(main_root.join("lines.txt"), ten_lines(2, "main's again")).unwrap();
    git(
        &main_root,
        &["commit", "--quiet", "--all", "--message", "Again"],
    );
    std::fs::remove_file(login_root.join("lines.txt")).unwrap();
    git(&login_root, &["merge", "--quiet", "--ff-only", "main"]);
    std::fs::write(login_root.join("lines.txt"), ten_lines(9, "login's")).unwrap();
    // Changed after catching up, so the scan that lists it has seen the new HEAD too.
    std::fs::write(login_root.join("notes.md"), "login's notes\n").unwrap();
    until_who(
        &machine,
        |channels| {
            channels.iter().flat_map(|c| &c.members).any(|m| {
                m.session.as_deref() == Some("cc-login") && m.paths == ["lines.txt", "notes.md"]
            })
        },
        "the login worktree caught up",
    )
    .await;
    git(&main_root, &["push", "--quiet", "origin", "main"]);
    let push = loop {
        let delivery = next(&mut login_hears).await;
        if matches!(&delivery.message.event, Event::Push { subjects, .. } if subjects == &["Again"])
        {
            break delivery;
        }
    };
    assert_eq!(push.why, None);
}

#[tokio::test]
async fn a_sessions_own_ci_success_waits_and_its_failure_wakes_it() {
    let ergo = require_ergo!();
    let [(alpha, alpha_clone), _] = two_machines(&ergo).await;
    alpha
        .request(Request::RepoAdd {
            path: alpha_clone.path().to_owned(),
            session: Some("cc-1".into()),
        })
        .await;
    let mut cc1 = alpha.watch(Some("cc-1")).await;
    // CI, as one of zirc's own accounts, in the repository's channel.
    let (ci, mut ci_in) = zirc_test_irc::integration(&ergo, "zirc-ci").await;
    zirc_test_irc::joins(&ci, &mut ci_in, "#agents").await;
    let landed = "cc-1: landed login as 1a2b3c4 (build 7)";
    ci.privmsg("#agents", landed).unwrap();
    assert_eq!(next_post_why(&mut cc1).await, (landed.into(), None));
    // A failure wakes it, with what waited first.
    let failed = "cc-1: build 8 of login failed in test: //api:unit";
    ci.privmsg("#agents", failed).unwrap();
    let (intro, why) = next_post_why(&mut cc1).await;
    assert_eq!(
        (intro.as_str(), why),
        (
            "cc-1: meanwhile, for you and needing nothing yet:",
            Some(Why::Mention)
        )
    );
    assert_eq!(
        next_post_why(&mut cc1).await,
        (landed.into(), Some(Why::Mention))
    );
    assert_eq!(
        next_post_why(&mut cc1).await,
        (failed.into(), Some(Why::Mention))
    );
    // Said again, as CI says a landing in more than one channel, it's in no second digest.
    ci.privmsg("#agents", landed).unwrap();
    assert_eq!(next_post_why(&mut cc1).await, (landed.into(), None));
    let again = "cc-1: build 9 of login failed in test: //api:unit";
    ci.privmsg("#agents", again).unwrap();
    assert_eq!(
        next_post_why(&mut cc1).await,
        (again.into(), Some(Why::Mention))
    );
}

#[tokio::test]
async fn landings_and_a_broken_state_are_said_with_a_sessions_next_wake() {
    let ergo = require_ergo!();
    let [(alpha, alpha_clone), _] = two_machines(&ergo).await;
    std::fs::write(alpha_clone.path().join("feature.rs"), "unfinished\n").unwrap();
    let add = Request::RepoAdd {
        path: alpha_clone.path().to_owned(),
        session: Some("cc-1".into()),
    };
    alpha.request(add).await;
    unfinished(&alpha, true).await;
    let mut cc1 = alpha.watch(Some("cc-1")).await;
    let (ci, mut ci_in) = zirc_test_irc::integration(&ergo, "zirc-ci").await;
    zirc_test_irc::joins(&ci, &mut ci_in, "#agents").await;
    // Two landings of another session's, as ops/say.sh says them: neither wakes cc-1.
    for (commit, subject) in [("c", "Fix login"), ("d", "Add logout")] {
        let event = Event::Custom {
            kind: "x-zirc/landing".into(),
            data: serde_json::json!({
                "state": "passed", "session": "cc-9", "branch": "login",
                "commit": commit.repeat(12), "subject": subject,
            }),
            text: format!("cc-9: landed login as {} (build 7)", commit.repeat(7)),
        };
        let line = zirc_proto::encode(&ci_message(event)).unwrap();
        ci.privmsg("#agents", &line).unwrap();
        assert_eq!(next(&mut cc1).await.why, None);
    }
    // Nor does master said broken, which names nobody here; broken twice is one note.
    let state = |level| Request::SetState {
        repo: alpha_clone.path().to_owned(),
        session: "ci".into(),
        name: "master".into(),
        level,
        why: Some("//api:unit fails".into()),
        owner: None,
        link: None,
        until: None,
    };
    alpha.request(state(zirc_proto::state::Level::Broken)).await;
    alpha.request(state(zirc_proto::state::Level::Broken)).await;
    // What wakes it brings them first: one line for both landings, and the state.
    let failed = "cc-1: build 8 of login failed in test: //api:unit";
    ci.privmsg("#agents", failed).unwrap();
    let mut said = Vec::new();
    while said.last().is_none_or(|(text, _)| text != failed) {
        let delivery = next(&mut cc1).await;
        if let Some(why) = delivery.why {
            said.push((delivery.message.event.human_text(), why));
        }
    }
    let texts: Vec<&str> = said.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(
        texts[0],
        "cc-1: meanwhile, for you and needing nothing yet:"
    );
    assert_eq!(
        (texts[1], said[1].1),
        (
            "cc-1: main moved: 2 landings; the newest is ddddddd \"Add logout\"",
            Why::DefaultMoved
        )
    );
    assert!(
        texts[2].contains("default branch") && texts[2].contains("broken"),
        "{texts:?}"
    );
    assert_eq!((said[2].1, said.len()), (Why::StateChanged, 4));
}

/// A CI landing in an unrelated branch, received without waking the session.
async fn unrelated_landing(ci: &zirc_irc::Client, watch: &mut Watching, commit: &str) {
    let event = Event::Custom {
        kind: "x-zirc/landing".into(),
        data: serde_json::json!({
            "state": "passed", "session": "cc-9", "branch": "other",
            "commit": commit.repeat(40),
        }),
        text: format!("cc-9: landed other as {commit}"),
    };
    ci.privmsg("#agents", &zirc_proto::encode(&ci_message(event)).unwrap())
        .unwrap();
    loop {
        let delivery = next(watch).await;
        if matches!(delivery.message.event, Event::Custom { .. }) {
            assert_eq!(delivery.why, None);
            return;
        }
    }
}

/// The default-branch notes accompanying a real wake, not notices as wake triggers.
async fn default_notes(ci: &zirc_irc::Client, watch: &mut Watching) -> Vec<String> {
    let wake = "cc-1: can you review the failure?";
    ci.privmsg("#agents", wake).unwrap();
    let mut notes = Vec::new();
    loop {
        let delivery = next(watch).await;
        let text = delivery.message.event.human_text();
        if text == wake {
            assert_eq!(delivery.why, Some(Why::Mention));
            return notes;
        }
        if delivery.why == Some(Why::DefaultMoved) {
            notes.push(text);
        }
    }
}

async fn unfinished(machine: &Machine, yes: bool) {
    until_who(
        machine,
        |channels| {
            channels.iter().any(|c| {
                c.built.iter().any(|built| {
                    built.session.as_deref() == Some("cc-1") && !built.changed.is_empty()
                }) || c.members.iter().any(|member| {
                    member.session.as_deref() == Some("cc-1") && !member.paths.is_empty()
                })
            }) == yes
        },
        "the session's unfinished changes",
    )
    .await;
}

/// Wait until the daemon sees the feature as committed, still unfinished work.
async fn commit_feature(machine: &Machine, root: &std::path::Path) {
    // Give the committed path its final name: a different working set makes the scan
    // observable, since `who` deliberately combines dirty and committed paths.
    std::fs::rename(root.join("draft.rs"), root.join("feature.rs")).unwrap();
    git(root, &["add", "feature.rs"]);
    git(root, &["commit", "--quiet", "-m", "Feature"]);
    until_who(
        machine,
        |channels| {
            channels
                .iter()
                .flat_map(|c| &c.built)
                .any(|b| b.session.as_deref() == Some("cc-1") && b.changed == ["feature.rs"])
        },
        "committed but unlanded work",
    )
    .await;
}

/// CI rebases a feature onto another landing; the worktree keeps its original branch.
fn land_rebased_feature(root: &std::path::Path) {
    git(root, &["switch", "--quiet", "--detach", "origin/main"]);
    std::fs::write(root.join("other.rs"), "another landing\n").unwrap();
    git(root, &["add", "other.rs"]);
    git(root, &["commit", "--quiet", "-m", "Other"]);
    git(root, &["cherry-pick", "feature"]);
    git(root, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(root, &["switch", "--quiet", "feature"]);
}

#[tokio::test]
async fn default_branch_notes_end_when_the_work_lands_and_resume_with_new_work() {
    let ergo = require_ergo!();
    let [(alpha, repo), _] = two_machines(&ergo).await;
    let root = repo.path();
    git(root, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(root, &["switch", "--quiet", "-c", "feature"]);
    alpha
        .request(Request::RepoAdd {
            path: root.to_owned(),
            session: Some("cc-1".into()),
        })
        .await;
    let mut watch = alpha.watch(Some("cc-1")).await;
    let (ci, mut ci_in) = zirc_test_irc::integration(&ergo, "zirc-ci").await;
    zirc_test_irc::joins(&ci, &mut ci_in, "#agents").await;

    unrelated_landing(&ci, &mut watch, "a").await;
    assert!(default_notes(&ci, &mut watch).await.is_empty());

    std::fs::write(root.join("draft.rs"), "unfinished\n").unwrap();
    unfinished(&alpha, true).await;
    unrelated_landing(&ci, &mut watch, "b").await;
    assert!(default_notes(&ci, &mut watch).await[0].contains("1 landing"));

    // Committing doesn't finish the work: its changes still depend on the default branch.
    commit_feature(&alpha, root).await;
    unrelated_landing(&ci, &mut watch, "c").await;
    assert!(default_notes(&ci, &mut watch).await[0].contains("2 landings"));
    unrelated_landing(&ci, &mut watch, "d").await;

    // CI lands the change under a new id. The old branch and its merge base stay put.
    land_rebased_feature(root);
    unfinished(&alpha, false).await;
    // Even the note queued before the work landed is no longer useful.
    assert!(default_notes(&ci, &mut watch).await.is_empty());
    unrelated_landing(&ci, &mut watch, "e").await;
    assert!(default_notes(&ci, &mut watch).await.is_empty());

    std::fs::write(root.join("next.rs"), "new work\n").unwrap();
    unfinished(&alpha, true).await;
    unrelated_landing(&ci, &mut watch, "f").await;
    let notes = default_notes(&ci, &mut watch).await;
    assert_eq!(notes.len(), 1);
    assert!(notes[0].contains("1 landing"), "{notes:?}");
}

#[tokio::test]
async fn saved_default_branch_notes_are_dropped_if_work_ended_while_stopped() {
    let ergo = require_ergo!();
    let [(alpha, repo), _] = two_machines(&ergo).await;
    let feature = repo.path().join("feature.rs");
    std::fs::write(&feature, "unfinished\n").unwrap();
    alpha
        .request(Request::RepoAdd {
            path: repo.path().to_owned(),
            session: Some("cc-1".into()),
        })
        .await;
    unfinished(&alpha, true).await;
    let mut watch = alpha.watch(Some("cc-1")).await;
    let (ci, mut ci_in) = zirc_test_irc::integration(&ergo, "zirc-ci").await;
    zirc_test_irc::joins(&ci, &mut ci_in, "#agents").await;
    unrelated_landing(&ci, &mut watch, "a").await;
    drop(watch);

    let at = alpha.home.path().to_owned();
    let alpha = alpha
        .restart_after(async {
            std::fs::remove_file(feature).unwrap();
            long_away(&at);
        })
        .await;
    alpha
        .eventually(
            |status| status.channels.iter().any(|c| c == "#agents"),
            "joining #agents again",
        )
        .await;
    let mut watch = alpha.watch(Some("cc-1")).await;
    assert!(default_notes(&ci, &mut watch).await.is_empty());
}

#[tokio::test]
async fn the_apple_apps_passing_with_a_landing_wakes_the_session_waiting_on_it() {
    let ergo = require_ergo!();
    let [(alpha, alpha_clone), _] = two_machines(&ergo).await;
    alpha
        .request(Request::RepoAdd {
            path: alpha_clone.path().to_owned(),
            session: Some("cc-1".into()),
        })
        .await;
    // //ops:land, for a change to the Apple apps, waits on the Mac's build of master too.
    alpha.request(wait_for("cc-1", &["apple/login"])).await;
    let mut cc1 = alpha.watch(Some("cc-1")).await;
    // CI's account, saying it as ops/say.sh does: a landing event from its session `ci`.
    let (ci, mut ci_in) = zirc_test_irc::integration(&ergo, "zirc-alerts").await;
    zirc_test_irc::joins(&ci, &mut ci_in, "#agents").await;
    let landing = |text: &str| {
        zirc_proto::encode(&ci_message(Event::Custom {
            kind: "x-zirc/landing".into(),
            data: serde_json::json!({ "branch": "apple/login" }),
            text: text.into(),
        }))
        .unwrap()
    };
    let next_landing = async |watching: &mut Watching| loop {
        let delivery = next(watching).await;
        if let Event::Custom { text, .. } = delivery.message.event {
            return (text, delivery.why);
        }
    };
    // They compile: what it waits on, so it wakes it, as //ops:land and `zirc watch` say it
    // will (the user's choice, 24 Nov 2026: build 10258's pass, held for the next wake since
    // 0b14e18, went unheard by a session idle until it was said).
    let pass = "cc-1 (apple/login): build 7's Apple apps compile on 1a2b3c4";
    ci.privmsg("#agents", &landing(pass)).unwrap();
    assert_eq!(
        next_landing(&mut cc1).await,
        (pass.into(), Some(Why::Awaited))
    );
    // Their failure wakes it too.
    let broke = "cc-1 (apple/login): build 9's Apple apps failed to compile on 1a2b3c4";
    ci.privmsg("#agents", &landing(broke)).unwrap();
    assert_eq!(
        next_landing(&mut cc1).await,
        (broke.into(), Some(Why::Awaited))
    );
}

#[tokio::test]
async fn a_landing_a_session_waits_on_wakes_it() {
    let ergo = require_ergo!();
    let [(alpha, alpha_clone), (beta, beta_clone)] = two_machines(&ergo).await;
    alpha
        .request(Request::RepoAdd {
            path: alpha_clone.path().to_owned(),
            session: Some("cc-1".into()),
        })
        .await;
    for (machine, clone, session) in [
        (&alpha, &alpha_clone, Some("cc-1")),
        (&beta, &beta_clone, None),
    ] {
        machine
            .request(Request::Join {
                repo: clone.path().to_owned(),
                topic: "landings".into(),
                session: session.map(Into::into),
            })
            .await;
        machine
            .eventually(
                |status| status.channels.iter().any(|c| c == "#agents"),
                "joining #agents",
            )
            .await;
    }
    let mut cc1 = alpha.watch(Some("cc-1")).await;
    // CI's line, as //ops:land's are: an x-zirc/landing event, from CI's own account.
    let (ci, mut ci_in) = zirc_test_irc::integration(&ergo, "zirc-ci").await;
    zirc_test_irc::joins(&ci, &mut ci_in, "#agents").await;
    let says = |text: &str| {
        let event = Event::Custom {
            kind: "x-zirc/landing".into(),
            data: serde_json::Value::Null,
            text: text.into(),
        };
        let line = zirc_proto::encode(&ci_message(event)).unwrap();
        ci.privmsg("#agents", &line).unwrap();
    };
    let next_landing = async |watching: &mut Watching| loop {
        let delivery = next(watching).await;
        if let Event::Custom { text, .. } = delivery.message.event {
            return (text, delivery.why);
        }
    };
    let landed = "cc-2: landed fix-login as 1a2b3c4 (build 1299)";
    says(landed);
    assert_eq!(
        next_landing(&mut cc1).await,
        (landed.into(), None),
        "another's landing"
    );
    // Said it waits on build 1300, in a post: CI's line on it wakes it, once.
    alpha
        .request(Request::Post {
            repo: alpha_clone.path().to_owned(),
            session: "cc-1".into(),
            text: "waiting for build 1300 before I land".into(),
            to: Target::Agents,
            app: None,
            everyone: false,
            reply: None,
        })
        .await;
    let landed = "cc-3: landed api-keys as 5d6e7f8 (build 1300)";
    for why in [Some(Why::Awaited), None] {
        says(landed);
        assert_eq!(next_landing(&mut cc1).await, (landed.into(), why));
    }
    // And with zirc wait-for, on a session.
    let Response::Awaits { on } = alpha.request(wait_for("cc-1", &["cc-4"])).await else {
        panic!("what cc-1 waits on");
    };
    assert_eq!(on, ["cc-4"]);
    let failed = "cc-4: build 1301 failed: //web:e2e";
    says(failed);
    assert_eq!(
        next_landing(&mut cc1).await,
        (failed.into(), Some(Why::Awaited))
    );
}

/// Waiting on a build, as //ops:land does: how its steps stand while it runs, its start and
/// each step's live update (ops/land.sh's step), wakes nobody; how it ends does.
#[tokio::test]
async fn a_landings_steps_never_wake_a_session_waiting_on_it() {
    let ergo = require_ergo!();
    let [(alpha, alpha_clone), _] = two_machines(&ergo).await;
    alpha
        .request(Request::RepoAdd {
            path: alpha_clone.path().to_owned(),
            session: Some("cc-1".into()),
        })
        .await;
    alpha
        .request(Request::Join {
            repo: alpha_clone.path().to_owned(),
            topic: "landings".into(),
            session: Some("cc-1".into()),
        })
        .await;
    alpha
        .eventually(
            |status| status.channels.iter().any(|c| c == "#agents"),
            "joining #agents",
        )
        .await;
    let mut cc1 = alpha.watch(Some("cc-1")).await;
    let (ci, mut ci_in) = zirc_test_irc::integration(&ergo, "zirc-ci").await;
    zirc_test_irc::joins(&ci, &mut ci_in, "#agents").await;
    let next_landing = async |watching: &mut Watching| loop {
        let delivery = next(watching).await;
        if let Event::Custom { text, .. } = delivery.message.event {
            return (text, delivery.why);
        }
    };
    alpha.request(wait_for("cc-1", &["1302"])).await;
    let says = |text: &str, state: &str, level: Option<zirc_proto::Level>| {
        let steps = serde_json::json!([{ "name": "Build and test", "state": "running" }]);
        let mut message = ci_message(Event::Custom {
            kind: "x-zirc/landing".into(),
            data: serde_json::json!({ "build": "1302", "state": state, "steps": steps }),
            text: text.into(),
        });
        message.level = level;
        let line = zirc_proto::encode_up_to(&message, 4096).unwrap();
        ci.privmsg("#agents", &line).unwrap();
    };
    for (text, level) in [
        ("build 1302 started", None),
        ("build 1302: Build and test", Some(zirc_proto::Level::Debug)),
    ] {
        says(text, "running", level);
        assert_eq!(next_landing(&mut cc1).await, (text.into(), None), "{text}");
    }
    let failed = "cc-4: build 1302 failed: //web:unit";
    says(failed, "failed", None);
    assert_eq!(
        next_landing(&mut cc1).await,
        (failed.into(), Some(Why::Awaited))
    );
}

/// CI's word of a test failed while the build still runs, "more may have failed by its end",
/// ends no wait on it: the landing that follows wakes the session waiting on it. Ended by its
/// words, the wait on build 10517 dropped at that line, and its landing 17 minutes later woke
/// nobody (25 Nov 2026).
#[tokio::test]
async fn a_failure_said_while_a_build_runs_leaves_the_wait_for_how_it_ends() {
    let ergo = require_ergo!();
    let [(alpha, alpha_clone), _] = two_machines(&ergo).await;
    alpha
        .request(Request::RepoAdd {
            path: alpha_clone.path().to_owned(),
            session: Some("cc-1".into()),
        })
        .await;
    alpha
        .request(Request::Join {
            repo: alpha_clone.path().to_owned(),
            topic: "landings".into(),
            session: Some("cc-1".into()),
        })
        .await;
    alpha
        .eventually(
            |status| status.channels.iter().any(|c| c == "#agents"),
            "joining #agents",
        )
        .await;
    let mut cc1 = alpha.watch(Some("cc-1")).await;
    let (ci, mut ci_in) = zirc_test_irc::integration(&ergo, "zirc-ci").await;
    zirc_test_irc::joins(&ci, &mut ci_in, "#agents").await;
    let next_landing = async |watching: &mut Watching| loop {
        let delivery = next(watching).await;
        if let Event::Custom { text, .. } = delivery.message.event {
            return (text, delivery.why);
        }
    };
    alpha.request(wait_for("cc-1", &["1517"])).await;
    let says = |text: &str, state: &str| {
        let message = ci_message(Event::Custom {
            kind: "x-zirc/landing".into(),
            data: serde_json::json!({ "build": "1517", "state": state }),
            text: text.into(),
        });
        ci.privmsg(
            "#agents",
            &zirc_proto::encode_up_to(&message, 4096).unwrap(),
        )
        .unwrap();
    };
    // As CI says it, cut to fit one IRC line.
    let first = "cc-1: //w:t failed first; build 1517 still runs: more may have failed";
    says(first, "running");
    assert_eq!(
        next_landing(&mut cc1).await,
        (first.into(), Some(Why::Awaited))
    );
    let landed = "cc-1: landed avatar as 6a274ad (build 1517)";
    says(landed, "passed");
    assert_eq!(
        next_landing(&mut cc1).await,
        (landed.into(), Some(Why::Awaited))
    );
}

/// What waits for a session's next wake, such as CI saying its landing landed, outlives a
/// restart of zircd, kept on disk: a restart replays only what was said after what it last
/// heard, so it came again only by luck (the user's question, 25 Nov 2026: is a result lost
/// when zircd restarts?).
#[tokio::test]
async fn what_waits_for_a_sessions_next_wake_outlives_a_restart() {
    let ergo = require_ergo!();
    let [(alpha, alpha_clone), _] = two_machines(&ergo).await;
    alpha
        .request(Request::RepoAdd {
            path: alpha_clone.path().to_owned(),
            session: Some("cc-1".into()),
        })
        .await;
    alpha
        .request(Request::Join {
            repo: alpha_clone.path().to_owned(),
            topic: "landings".into(),
            session: Some("cc-1".into()),
        })
        .await;
    alpha
        .eventually(
            |status| status.channels.iter().any(|c| c == "#agents"),
            "joining #agents",
        )
        .await;
    let mut cc1 = alpha.watch(Some("cc-1")).await;
    let (ci, mut ci_in) = zirc_test_irc::integration(&ergo, "zirc-ci").await;
    zirc_test_irc::joins(&ci, &mut ci_in, "#agents").await;
    let landed = "cc-1: landed login as 1a2b3c4 (build 7)";
    ci.privmsg("#agents", landed).unwrap();
    assert_eq!(next_post_why(&mut cc1).await, (landed.into(), None));
    drop(cc1);

    // Back after longer than zircd replays, as the restart 43 minutes after the landing it
    // lost was: nothing said before is told again.
    let at = alpha.home.path().to_owned();
    let alpha = alpha.restart_after(async { long_away(&at) }).await;
    // In #agents again before CI says more: under load it comes back late, as `alpha_`.
    alpha
        .eventually(
            |status| status.channels.iter().any(|c| c == "#agents"),
            "joining #agents again",
        )
        .await;
    let mut cc1 = alpha.watch(Some("cc-1")).await;
    let failed = "cc-1: build 8 of login failed in test: //api:unit";
    ci.privmsg("#agents", failed).unwrap();
    let mut heard = Vec::new();
    while heard.last().is_none_or(|(said, _)| said != failed) {
        heard.push(next_post_why(&mut cc1).await);
    }
    assert_eq!(
        heard,
        [
            (
                "cc-1: meanwhile, for you and needing nothing yet:".into(),
                Some(Why::Mention)
            ),
            (landed.into(), Some(Why::Mention)),
            (failed.into(), Some(Why::Mention)),
        ]
    );
}

#[tokio::test]
async fn a_landings_line_is_news_only_to_the_session_it_names() {
    let ergo = require_ergo!();
    let [(alpha, alpha_clone), _] = two_machines(&ergo).await;
    for session in ["cc-1", "cc-2"] {
        alpha
            .request(Request::RepoAdd {
                path: alpha_clone.path().to_owned(),
                session: Some(session.into()),
            })
            .await;
    }
    let mut cc1 = alpha.watch(Some("cc-1")).await;
    // CI, as one of zirc's own accounts, in #agents.
    let (ci, mut ci_in) = zirc_test_irc::integration(&ergo, "zirc-ci").await;
    zirc_test_irc::joins(&ci, &mut ci_in, "#agents").await;
    // Another session's landing, and its Apple apps passing: nothing to cc-1.
    let theirs = "cc-2: build 7's Apple apps pass on 1a2b3c4";
    ci.privmsg("#agents", theirs).unwrap();
    assert_eq!(next_post_why(&mut cc1).await, (theirs.into(), None));
    // Its own is (a failure: a success comes with its next wake).
    let its = "cc-1: build 8 failed: //web:unit";
    ci.privmsg("#agents", its).unwrap();
    assert_eq!(
        next_post_why(&mut cc1).await,
        (its.into(), Some(Why::Mention))
    );
}

#[tokio::test]
async fn a_branch_that_changed_a_sessions_files_wakes_it_once_when_it_lands() {
    let ergo = require_ergo!();
    let [(alpha, alpha_clone), (beta, beta_clone)] = two_machines(&ergo).await;
    beta.request(Request::RepoAdd {
        path: beta_clone.path().to_owned(),
        session: Some("cc-b".into()),
    })
    .await;
    for machine in [&alpha, &beta] {
        machine
            .eventually(
                |status| status.channels.iter().any(|c| c == "#agents"),
                "joining #agents",
            )
            .await;
    }
    std::fs::write(beta_clone.path().join("README.md"), "beta's take\n").unwrap();
    until_own_sets(
        &beta,
        "beta",
        &[own_set("main", Some("cc-b"), &["README.md"])],
        "beta's change",
    )
    .await;
    let mut cc_b = beta.watch(Some("cc-b")).await;
    let (ci, mut ci_in) = zirc_test_irc::integration(&ergo, "zirc-ci").await;
    zirc_test_irc::joins(&ci, &mut ci_in, "#agents").await;
    let says = |text: &str, branch: &str| {
        let event = Event::Custom {
            kind: "x-zirc/landing".into(),
            data: serde_json::json!({ "branch": branch }),
            text: text.into(),
        };
        let line = zirc_proto::encode(&ci_message(event)).unwrap();
        ci.privmsg("#agents", &line).unwrap();
    };
    let next_landing = async |watching: &mut Watching| loop {
        let delivery = next(watching).await;
        if let Event::Custom { text, .. } = delivery.message.event {
            return (text, delivery.why);
        }
    };

    // Before anything told cc-b of fix-readme, its landing is another's.
    let early = "cc-a: landed fix-readme as 0a0b0c0 (build 10)";
    says(early, "fix-readme");
    assert_eq!(next_landing(&mut cc_b).await, (early.into(), None));

    // Alpha pushes fix-readme, changing the file cc-b is changing: news to cc-b. Its commit
    // went to alpha's owner alone (3 Dec 2026).
    let remote = tempfile::tempdir().unwrap();
    git(remote.path(), &["init", "--quiet", "--bare"]);
    let url = remote.path().to_str().unwrap();
    git(alpha_clone.path(), &["remote", "set-url", "origin", url]);
    // main first, which the push's files are counted from.
    git(alpha_clone.path(), &["push", "--quiet", "origin", "main"]);
    git(
        alpha_clone.path(),
        &["checkout", "--quiet", "-b", "fix-readme"],
    );
    std::fs::write(alpha_clone.path().join("README.md"), "alpha's take\n").unwrap();
    git(
        alpha_clone.path(),
        &["commit", "--quiet", "--all", "--message", "Alpha's take"],
    );
    git(
        alpha_clone.path(),
        &["push", "--quiet", "origin", "fix-readme"],
    );
    let (branch, why) = loop {
        let delivery = next(&mut cc_b).await;
        if let Event::Push { branch, .. } = &delivery.message.event {
            break (branch.clone(), delivery.why);
        }
    };
    // On fix-readme, not on main, which it was switched from just before.
    assert_eq!((branch.as_str(), why), ("fix-readme", Some(Why::Paths)));
    let Response::Awaits { on } = beta.request(wait_for("cc-b", &[])).await else {
        panic!("what cc-b waits on");
    };
    assert_eq!(on, ["fix-readme"], "zircd waits on it for cc-b");

    // Its failing, and another branch landing, stay quiet.
    for (text, branch) in [
        (
            "cc-a: build 11 of fix-readme failed in test: //api:unit",
            "fix-readme",
        ),
        (
            "cc-c: landed fix-readme-2 as 5d6e7f8 (build 12)",
            "fix-readme-2",
        ),
    ] {
        says(text, branch);
        assert_eq!(next_landing(&mut cc_b).await, (text.into(), None), "{text}");
    }
    // Its landing wakes cc-b, once.
    let landed = "cc-a: landed fix-readme as 1a2b3c4 (build 13)";
    for why in [Some(Why::BranchLanded), None] {
        says(landed, "fix-readme");
        assert_eq!(next_landing(&mut cc_b).await, (landed.into(), why));
    }
}

/// A landing's event from a member's machine isn't CI's word, whatever it says: zircd hands it
/// on as a plain post, so it ends no wait and finishes nobody's task.
#[tokio::test]
async fn a_machines_landing_event_is_a_post_and_ends_no_wait() {
    let ergo = require_ergo!();
    let [(alpha, alpha_clone), (beta, beta_clone)] = two_machines(&ergo).await;
    for (machine, clone, session) in [
        (&alpha, &alpha_clone, Some("cc-1")),
        (&beta, &beta_clone, None),
    ] {
        machine
            .request(Request::RepoAdd {
                path: clone.path().to_owned(),
                session: session.map(Into::into),
            })
            .await;
    }
    alpha.request(wait_for("cc-1", &["login"])).await;
    let mut cc1 = alpha.watch(Some("cc-1")).await;
    let landed = "cc-1: landed login as 1a2b3c4 (build 7)";
    beta.request(Request::Emit {
        repo: beta_clone.path().to_owned(),
        session: "ci".into(),
        kind: "x-zirc/landing".into(),
        data: serde_json::json!({ "branch": "login", "session": "cc-1", "state": "passed" }),
        text: landed.into(),
        to: Target::Agents,
        app: None,
    })
    .await;
    let heard = next(&mut cc1).await;
    assert_eq!(
        heard.message.event,
        Event::Text {
            body: landed.into()
        }
    );
    let Response::Awaits { on } = alpha.request(wait_for("cc-1", &[])).await else {
        panic!("what cc-1 waits on");
    };
    assert_eq!(on, ["login"], "still waited on: only CI says it landed");
}

/// `session` waiting on each of `on`, or saying what it waits on, as `zirc wait-for` asks.
fn wait_for(session: &str, on: &[&str]) -> Request {
    Request::WaitFor {
        deployed: Vec::new(),
        session: session.into(),
        on: on.iter().map(|&it| it.to_owned()).collect(),
        states: Vec::new(),
        reactions: Vec::new(),
        drop: false,
    }
}

/// A session stacked on a branch that's deleted from origin without landing is told so, once a
/// minute's look at origin finds it gone: not to land it, and the rebase past it. In the agent
/// evals' S5 a session waited on such a base for good, and another landed it to free its own.
#[tokio::test]
async fn a_session_stacked_on_a_branch_dropped_unlanded_is_told_what_to_do() {
    let ergo = require_ergo!();
    let clock = zircd::Clock::default();
    let hooks = zircd::Hooks {
        clock: clock.clone(),
        ..zircd::Hooks::default()
    };
    let machine = Machine::hooked(&ergo, "alpha", hooks).await;
    let remote = tempfile::tempdir().unwrap();
    git(remote.path(), &["init", "--quiet", "--bare"]);
    let clone = clone();
    let root = clone.path();
    git(
        root,
        &[
            "remote",
            "set-url",
            "origin",
            remote.path().to_str().unwrap(),
        ],
    );
    git(root, &["push", "--quiet", "origin", "main"]);
    git(root, &["switch", "--quiet", "-c", "money"]);
    std::fs::write(root.join("money.py"), "def format_cents(c): ...\n").unwrap();
    git(root, &["add", "money.py"]);
    git(root, &["commit", "--quiet", "--message", "Money"]);
    git(root, &["push", "--quiet", "origin", "money"]);
    let tip = String::from_utf8(
        std::process::Command::new("git")
            .args(["rev-parse", "money"])
            .current_dir(root)
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    machine
        .request(Request::RepoAdd {
            path: root.to_owned(),
            session: Some("cc-top".into()),
        })
        .await;
    let mut top = machine.watch(Some("cc-top")).await;
    let stack = |branch: Option<&str>, tip: Option<&str>| Request::Stack {
        session: "cc-top".into(),
        branch: branch.map(str::to_owned),
        tip: tip.map(str::to_owned),
        drop: false,
        gone: false,
    };
    machine
        .request(stack(Some("money"), Some(tip.trim())))
        .await;

    // Dropped: deleted from origin, from this repository, never landed. zircd sees its ref go.
    git(root, &["push", "--quiet", "origin", "--delete", "money"]);
    let mut looks = 0;
    let line = loop {
        looks += 1;
        assert!(looks <= 20, "never told money was dropped");
        clock.advance(std::time::Duration::from_mins(1));
        let Ok(heard) =
            tokio::time::timeout(std::time::Duration::from_secs(2), next(&mut top)).await
        else {
            continue;
        };
        if let Event::Text { body } = &heard.message.event
            && body.contains("deleted from origin without landing")
        {
            assert!(heard.why.is_some(), "{heard:?}");
            break body.clone();
        }
    };
    assert!(
        line.starts_with("cc-top: money, which your work is stacked on"),
        "{line}"
    );
    assert!(line.contains("don't land it yourself"), "{line}");
    let Response::Stacks { stacks, .. } = machine.request(stack(None, None)).await else {
        panic!("its stacks");
    };
    assert!(
        stacks.iter().any(|s| s.branch == "money" && s.dropped),
        "{stacks:?}"
    );
}

/// A session that says what it's stacked on only once that branch is gone from origin, as
/// `zirc stack` finds it from its clone's stale ref, is told it was dropped all the same: in
/// the agent evals' PL2 probe (17 Nov 2026) such a session waited the run out.
#[tokio::test]
async fn a_session_that_says_its_stack_once_its_base_is_gone_is_told_too() {
    let ergo = require_ergo!();
    let clock = zircd::Clock::default();
    let hooks = zircd::Hooks {
        clock: clock.clone(),
        ..zircd::Hooks::default()
    };
    let machine = Machine::hooked(&ergo, "alpha", hooks).await;
    let remote = tempfile::tempdir().unwrap();
    git(remote.path(), &["init", "--quiet", "--bare"]);
    let clone = clone();
    let root = clone.path();
    git(
        root,
        &[
            "remote",
            "set-url",
            "origin",
            remote.path().to_str().unwrap(),
        ],
    );
    git(root, &["push", "--quiet", "origin", "main"]);
    git(root, &["switch", "--quiet", "-c", "money"]);
    std::fs::write(root.join("money.py"), "def format_cents(c): ...\n").unwrap();
    git(root, &["add", "money.py"]);
    git(root, &["commit", "--quiet", "--message", "Money"]);
    git(root, &["push", "--quiet", "origin", "money"]);
    let tip = String::from_utf8(
        std::process::Command::new("git")
            .args(["rev-parse", "money"])
            .current_dir(root)
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    machine
        .request(Request::RepoAdd {
            path: root.to_owned(),
            session: Some("cc-top".into()),
        })
        .await;
    let mut top = machine.watch(Some("cc-top")).await;
    let stack = |branch: Option<&str>, tip: Option<&str>| Request::Stack {
        session: "cc-top".into(),
        branch: branch.map(str::to_owned),
        tip: tip.map(str::to_owned),
        drop: false,
        gone: true,
    };
    // Dropped before the session says its stack: `zirc stack`, which asks origin for it, says so.
    git(remote.path(), &["branch", "-D", "money"]);
    machine
        .request(stack(Some("money"), Some(tip.trim())))
        .await;
    let mut looks = 0;
    let line = loop {
        looks += 1;
        assert!(looks <= 20, "never told money was dropped");
        clock.advance(std::time::Duration::from_mins(1));
        let Ok(heard) =
            tokio::time::timeout(std::time::Duration::from_secs(2), next(&mut top)).await
        else {
            continue;
        };
        if let Event::Text { body } = &heard.message.event
            && body.contains("deleted from origin without landing")
        {
            assert!(heard.why.is_some(), "{heard:?}");
            break body.clone();
        }
    };
    assert!(
        line.starts_with("cc-top: money, which your work is stacked on"),
        "{line}"
    );
    assert!(line.contains("don't land it yourself"), "{line}");
    let Response::Stacks { stacks, .. } = machine.request(stack(None, None)).await else {
        panic!("its stacks");
    };
    assert!(
        stacks.iter().any(|s| s.branch == "money" && s.dropped),
        "{stacks:?}"
    );
}

/// A session that pushes a branch built on another, not landed, and never says `zirc stack`
/// is stacked on it all the same, by what its push shows, so it's told when that base is
/// dropped: in the agent evals' PL2 probe (17 Nov 2026) one that hadn't said waited for good.
#[tokio::test]
async fn a_session_that_pushed_on_a_base_and_never_said_so_is_told_its_dropped() {
    let ergo = require_ergo!();
    let clock = zircd::Clock::default();
    let hooks = zircd::Hooks {
        clock: clock.clone(),
        ..zircd::Hooks::default()
    };
    let machine = Machine::hooked(&ergo, "alpha", hooks).await;
    let remote = tempfile::tempdir().unwrap();
    git(remote.path(), &["init", "--quiet", "--bare"]);
    let clone = clone();
    let root = clone.path();
    git(
        root,
        &[
            "remote",
            "set-url",
            "origin",
            remote.path().to_str().unwrap(),
        ],
    );
    git(root, &["push", "--quiet", "origin", "main"]);
    git(root, &["switch", "--quiet", "-c", "money"]);
    std::fs::write(root.join("money.py"), "def format_cents(c): ...\n").unwrap();
    git(root, &["add", "money.py"]);
    git(root, &["commit", "--quiet", "--message", "Money"]);
    git(root, &["push", "--quiet", "origin", "money"]);
    let tip = String::from_utf8(
        std::process::Command::new("git")
            .args(["rev-parse", "money"])
            .current_dir(root)
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    machine
        .request(Request::RepoAdd {
            path: root.to_owned(),
            session: Some("cc-top".into()),
        })
        .await;
    let mut top = machine.watch(Some("cc-top")).await;
    let stack = |branch: Option<&str>, tip: Option<&str>| Request::Stack {
        session: "cc-top".into(),
        branch: branch.map(str::to_owned),
        tip: tip.map(str::to_owned),
        drop: false,
        gone: false,
    };
    // Built on money and pushed, with no word of a stack.
    git(root, &["switch", "--quiet", "-c", "receipt"]);
    std::fs::write(root.join("receipt.py"), "from money import format_cents\n").unwrap();
    git(root, &["add", "receipt.py"]);
    git(root, &["commit", "--quiet", "--message", "Receipt"]);
    git(root, &["push", "--quiet", "origin", "receipt"]);
    let mut noted = false;
    for _ in 0..50 {
        let Response::Stacks { stacks, .. } = machine.request(stack(None, None)).await else {
            panic!("its stacks");
        };
        if stacks
            .iter()
            .any(|s| s.branch == "money" && s.tip == tip.trim())
        {
            noted = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    assert!(noted, "its push never showed its stack on money");
    git(root, &["push", "--quiet", "origin", "--delete", "money"]);
    let mut looks = 0;
    let line = loop {
        looks += 1;
        assert!(looks <= 20, "never told money was dropped");
        clock.advance(std::time::Duration::from_mins(1));
        let Ok(heard) =
            tokio::time::timeout(std::time::Duration::from_secs(2), next(&mut top)).await
        else {
            continue;
        };
        if let Event::Text { body } = &heard.message.event
            && body.contains("deleted from origin without landing")
        {
            assert!(heard.why.is_some(), "{heard:?}");
            break body.clone();
        }
    };
    assert!(
        line.starts_with("cc-top: money, which your work is stacked on"),
        "{line}"
    );
    assert!(line.contains("don't land it yourself"), "{line}");
    let Response::Stacks { stacks, .. } = machine.request(stack(None, None)).await else {
        panic!("its stacks");
    };
    assert!(
        stacks.iter().any(|s| s.branch == "money" && s.dropped),
        "{stacks:?}"
    );
}

/// With no CI saying anything, a default branch that moved on origin under a session's files
/// is said by zircd itself once the repository has it, as after anyone's fetch there: what
/// moved, which of the session's files it changed, and the rebase. zircd asks origin nothing
/// and fetches nothing itself. A merge made on the Git host, or anyone's CI not wired to
/// zirc, said nothing before.
#[tokio::test]
async fn a_default_branch_that_moves_with_no_ci_is_said_to_the_session_it_changes() {
    let ergo = require_ergo!();
    let clock = zircd::Clock::default();
    let hooks = zircd::Hooks {
        clock: clock.clone(),
        ..zircd::Hooks::default()
    };
    let machine = Machine::hooked(&ergo, "alpha", hooks).await;
    let remote = tempfile::tempdir().unwrap();
    git(
        remote.path(),
        &["init", "--quiet", "--bare", "--initial-branch=main"],
    );
    let clone = clone();
    let root = clone.path();
    let origin = remote.path().to_str().unwrap();
    git(root, &["remote", "set-url", "origin", origin]);
    std::fs::write(root.join("money.py"), "def format_cents(c): ...\n").unwrap();
    git(root, &["add", "money.py"]);
    git(root, &["commit", "--quiet", "--message", "Money"]);
    git(root, &["push", "--quiet", "origin", "main"]);
    machine
        .request(Request::RepoAdd {
            path: root.to_owned(),
            session: Some("cc-top".into()),
        })
        .await;
    let mut top = machine.watch(Some("cc-top")).await;
    // The session's own work in the file, not committed yet.
    std::fs::write(root.join("money.py"), "def format_cents(c): return c\n").unwrap();
    machine
        .request(Request::Intend {
            repo: root.to_owned(),
            session: "cc-top".into(),
            summary: "money".into(),
            paths: vec!["money.py".into()],
            seconds: 3600,
        })
        .await;
    // Someone else's change to the same file reaches main, and no CI says so.
    let other = tempfile::tempdir().unwrap();
    git(other.path(), &["clone", "--quiet", origin, "."]);
    git(other.path(), &["config", "user.email", "bo@example.com"]);
    git(other.path(), &["config", "user.name", "Bo"]);
    std::fs::write(other.path().join("money.py"), "def format_money(c): ...\n").unwrap();
    git(
        other.path(),
        &[
            "commit",
            "--quiet",
            "--all",
            "--message",
            "Amounts say money",
        ],
    );
    git(other.path(), &["push", "--quiet", "origin", "main"]);

    // The repository here learns of it when someone fetches, and zircd reads it there.
    git(root, &["fetch", "--quiet", "origin"]);
    let mut looks = 0;
    let line = loop {
        looks += 1;
        assert!(looks <= 20, "never told main moved");
        clock.advance(std::time::Duration::from_secs(5));
        let Ok(heard) =
            tokio::time::timeout(std::time::Duration::from_secs(3), next(&mut top)).await
        else {
            continue;
        };
        if let Event::Text { body } = &heard.message.event
            && body.contains("moved on origin")
        {
            break body.clone();
        }
    };
    assert!(
        line.starts_with("cc-top: main moved on origin to "),
        "{line}"
    );
    assert!(
        line.contains("the newest is \"Amounts say money\""),
        "{line}"
    );
    assert!(
        line.contains("changing files you're changing: money.py"),
        "{line}"
    );
    assert!(line.contains("(`git rebase origin/main`)"), "{line}");
}

/// A branch a colleague's session is stacked on, deleted from its owner's machine, is gone
/// from the owner's repository and not the colleague's: the owner's zircd says so, as someone
/// said theirs is built on it, and the colleague's tells its session what to do. zircd asks
/// origin nothing; a branch nobody built on goes unsaid.
#[tokio::test]
async fn a_branch_dropped_on_its_owners_machine_is_said_to_a_colleague_stacked_on_it() {
    let ergo = require_ergo!();
    let [(alpha, owner), (beta, colleague)] = two_machines(&ergo).await;
    let remote = tempfile::tempdir().unwrap();
    git(remote.path(), &["init", "--quiet", "--bare"]);
    let origin = remote.path().to_str().unwrap();
    let (theirs, mine) = (owner.path(), colleague.path());
    for root in [theirs, mine] {
        git(root, &["remote", "set-url", "origin", origin]);
    }
    git(theirs, &["push", "--quiet", "origin", "main"]);
    for branch in ["money", "notes"] {
        git(theirs, &["switch", "--quiet", "-c", branch, "main"]);
        std::fs::write(theirs.join(format!("{branch}.py")), "...\n").unwrap();
        git(theirs, &["add", "--all"]);
        git(theirs, &["commit", "--quiet", "--message", branch]);
        git(theirs, &["push", "--quiet", "origin", branch]);
    }
    let _ = alpha;

    // The colleague's session builds on money, and pushes: its machine says what it's on.
    beta.request(Request::RepoAdd {
        path: mine.to_owned(),
        session: Some("cc-top".into()),
    })
    .await;
    let mut top = beta.watch(Some("cc-top")).await;
    git(mine, &["fetch", "--quiet", "origin"]);
    git(
        mine,
        &["checkout", "--quiet", "-b", "receipt", "origin/money"],
    );
    std::fs::write(mine.join("receipt.py"), "...\n").unwrap();
    git(mine, &["add", "receipt.py"]);
    git(mine, &["commit", "--quiet", "--message", "Receipt"]);
    git(mine, &["push", "--quiet", "origin", "receipt"]);
    let stacks = Request::Stack {
        session: "cc-top".into(),
        branch: None,
        tip: None,
        drop: false,
        gone: false,
    };
    let mut noted = false;
    for _ in 0..50 {
        let Response::Stacks { stacks, .. } = beta.request(stacks.clone()).await else {
            panic!("its stacks");
        };
        noted = stacks.iter().any(|s| s.branch == "money");
        if noted {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    assert!(noted, "its push never showed its stack on money");
    // The owner's machine has heard that push by now.
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;

    // The owner drops both: only money, which someone built on, is said.
    git(theirs, &["push", "--quiet", "origin", "--delete", "notes"]);
    git(theirs, &["push", "--quiet", "origin", "--delete", "money"]);
    let mut said = Vec::new();
    let line = loop {
        let heard = next(&mut top).await;
        match &heard.message.event {
            Event::Custom { kind, data, .. } if kind == zirc_proto::DROPPED_KIND => {
                said.push(data["branch"].as_str().unwrap_or_default().to_owned());
            }
            Event::Text { body } if body.contains("deleted from origin without landing") => {
                break body.clone();
            }
            _ => {}
        }
    };
    assert!(
        line.starts_with("cc-top: money, which your work is stacked on"),
        "{line}"
    );
    assert!(!said.iter().any(|branch| branch == "notes"), "{said:?}");
}

/// A push of a branch built on another session's, not landed, wakes that session, so it doesn't
/// rewrite its own from under the other, nor wait on it: the agent evals' S3 deadlock.
#[tokio::test]
async fn a_branch_pushed_on_another_sessions_unlanded_one_wakes_that_session() {
    let ergo = require_ergo!();
    let (machine, _main, main_root, login_root) = machine_with_a_session_worktree(&ergo).await;
    let remote = tempfile::tempdir().unwrap();
    git(remote.path(), &["init", "--quiet", "--bare"]);
    let origin = remote.path().to_str().unwrap();
    git(&main_root, &["remote", "set-url", "origin", origin]);
    std::fs::write(main_root.join("lines.txt"), ten_lines(0, "")).unwrap();
    git(&main_root, &["add", "lines.txt"]);
    git(&main_root, &["commit", "--quiet", "--message", "Lines"]);
    git(&main_root, &["push", "--quiet", "origin", "main"]);
    // The login session pushes its branch, which doesn't land.
    git(&login_root, &["merge", "--quiet", "--ff-only", "main"]);
    std::fs::write(login_root.join("login.txt"), "login\n").unwrap();
    git(&login_root, &["add", "login.txt"]);
    git(&login_root, &["commit", "--quiet", "--message", "Login"]);
    git(&login_root, &["push", "--quiet", "origin", "login"]);
    let mut login_hears = machine.watch(Some("cc-login")).await;

    // The main session builds on it, and pushes.
    git(&main_root, &["fetch", "--quiet", "origin"]);
    git(
        &main_root,
        &["checkout", "--quiet", "-b", "receipt", "origin/login"],
    );
    std::fs::write(main_root.join("receipt.txt"), "receipt\n").unwrap();
    git(&main_root, &["add", "receipt.txt"]);
    git(&main_root, &["commit", "--quiet", "--message", "Receipt"]);
    git(&main_root, &["push", "--quiet", "origin", "receipt"]);
    let (event, why) = loop {
        let (event, why) = next_concerning(&mut login_hears).await;
        if matches!(&event, Event::Push { branch, .. } if branch == "receipt") {
            break (event, why);
        }
    };
    assert!(
        matches!(&event, Event::Push { on: Some(on), .. } if on == "login"),
        "{event:?}"
    );
    assert_eq!(why, Why::StackedOn);
}

/// A session whose branch takes out what someone else landed, as a conflict's resolution does
/// when it keeps only its own side, is told so: the evals' S4, where the tests still passed.
#[tokio::test]
async fn a_branch_taking_out_anothers_landing_is_told() {
    let ergo = require_ergo!();
    let (machine, _main, main_root, login_root) = machine_with_a_session_worktree(&ergo).await;
    let remote = tempfile::tempdir().unwrap();
    git(remote.path(), &["init", "--quiet", "--bare"]);
    git(
        &main_root,
        &[
            "remote",
            "set-url",
            "origin",
            remote.path().to_str().unwrap(),
        ],
    );
    std::fs::write(
        main_root.join("report.py"),
        "def summary(n):\n    return f\"{n} orders in all\"\n",
    )
    .unwrap();
    git(&main_root, &["add", "report.py"]);
    git(&main_root, &["commit", "--quiet", "--message", "Report"]);
    // Carol lands new words for the line on main.
    std::fs::write(
        main_root.join("report.py"),
        "def summary(n):\n    return f\"orders: {n}, total so far\"\n",
    )
    .unwrap();
    git(&main_root, &["add", "report.py"]);
    git(
        &main_root,
        &[
            "-c",
            "user.name=Carol",
            "-c",
            "user.email=carol@example.com",
            "commit",
            "--quiet",
            "--message",
            "The summary names its numbers",
        ],
    );
    git(&main_root, &["push", "--quiet", "origin", "main"]);
    git(&login_root, &["fetch", "--quiet", "origin"]);
    git(&login_root, &["reset", "--quiet", "--hard", "origin/main"]);
    let mut login_hears = machine.watch(Some("cc-login")).await;

    // The login session puts its own words back over hers, and commits.
    std::fs::write(
        login_root.join("report.py"),
        "def summary(n):\n    return f\"{n} orders, {n * 2} in all\"\n",
    )
    .unwrap();
    git(
        &login_root,
        &[
            "commit",
            "--quiet",
            "--all",
            "--message",
            "Money in the summary",
        ],
    );
    let told = tokio::time::timeout(std::time::Duration::from_secs(20), async {
        loop {
            let delivery = next(&mut login_hears).await;
            if let Event::Text { body } = &delivery.message.event
                && body.contains("takes out")
            {
                return body.clone();
            }
        }
    })
    .await
    .expect("told its branch takes out Carol's landing");
    assert!(
        told.starts_with("cc-login: your branch takes out what Carol landed in"),
        "{told}"
    );
    assert!(told.contains("The summary names its numbers"), "{told}");
}

#[tokio::test]
async fn a_failed_landing_tells_its_session_the_gotcha_naming_the_target_it_failed_on() {
    let ergo = require_ergo!();
    let [(alpha, alpha_clone), _] = two_machines(&ergo).await;
    std::fs::write(alpha_clone.path().join("feature.rs"), "unfinished\n").unwrap();
    let add = Request::RepoAdd {
        path: alpha_clone.path().to_owned(),
        session: Some("cc-1".into()),
    };
    alpha.request(add).await;
    unfinished(&alpha, true).await;
    // A lesson about another part of the code, which names the target in its words.
    let kept = alpha
        .request(Request::Emit {
            repo: alpha_clone.path().to_owned(),
            session: "cc-1".into(),
            kind: zirc_core::gotchas::KIND.into(),
            data: serde_json::json!({ "paths": ["ops"] }),
            text: "//api:unit needs port 6697 free".into(),
            to: Target::Topic {
                name: "gotchas".into(),
            },
            app: None,
        })
        .await;
    assert!(matches!(kept, Response::Channel { .. }), "{kept:?}");
    let mut cc1 = alpha.watch(Some("cc-1")).await;
    let (ci, mut ci_in) = zirc_test_irc::integration(&ergo, "zirc-ci").await;
    zirc_test_irc::joins(&ci, &mut ci_in, "#agents").await;
    let event = Event::Custom {
        kind: "x-zirc/landing".into(),
        data: serde_json::json!({
            "state": "failed", "session": "cc-1",
            "failed": [{ "target": "//api:unit", "results": "r" }],
        }),
        text: "cc-1: build 8 failed".into(),
    };
    ci.privmsg("#agents", &zirc_proto::encode(&ci_message(event)).unwrap())
        .unwrap();
    let told = loop {
        let text = next(&mut cc1).await.message.event.human_text();
        if text.contains(zirc_core::gotchas::FAILED) {
            break text;
        }
    };
    assert!(
        told.starts_with("cc-1: your landing failed where others learnt 1 gotcha"),
        "{told}"
    );
    assert!(told.contains("needs port 6697 free"), "{told}");
}
