//! The repo tree ([`Chat::repo_tree`]): the trunk from CI's landings, each branch forking from
//! what it's built on, and where every row and line sits.

use super::office::office;
use super::*;
use crate::chat::repo_tree::NOTHING_HEARD;

/// CI's word, at `time`, of `build` of `branch`, queued by cc-7 on henrik's mbp: `state`, and
/// once landed the `commit` it landed as.
fn ci(time: &str, build: &str, branch: &str, state: &str, commit: Option<&str>) -> String {
    let event = Event::Custom {
        kind: zirc_proto::ci::LANDING_KIND.into(),
        data: serde_json::json!({
            "landing": format!("monorepo/{build}"),
            "build": build,
            "branch": branch,
            "subject": format!("The {branch} change"),
            "session": "cc-7",
            "machine": "henrik-mbp",
            "repo": "https://github.com/zircapp/monorepo",
            "url": format!("https://zirc.dev/builds/{build}"),
            "state": state,
            "commit": commit,
        }),
        text: format!("{branch}: {state}"),
    };
    long(
        time,
        &format!("ci-{build}-{state}"),
        "zirc-ci",
        &Message::new("ci", event),
    )
}

/// `message` from `nick` in `#api` at `hh:mm`, as the server's id `id`: however long, as CI's
/// lines and a push's with its subjects are.
fn long(time: &str, id: &str, nick: &str, message: &Message) -> String {
    format!(
        "@time=2026-10-30T{time}:00.000Z;msgid={id} :{} PRIVMSG #api :{}",
        source(nick),
        zirc_proto::encode_up_to(message, 4096).unwrap()
    )
}

/// The commit a landing named `name` landed as: forty digits, its first twelve `name`'s.
fn commit(name: &str) -> String {
    format!("{name:0<40}")
}

/// Three landings, `aaa` the oldest and `ccc` the head.
fn landed() -> Scene {
    let mut scene = office();
    scene.hears(&[
        &ci("11:10", "101", "first", "passed", Some(&commit("aaa"))),
        &ci("11:20", "102", "second", "passed", Some(&commit("bbb"))),
        &ci("11:30", "103", "third", "passed", Some(&commit("ccc"))),
    ]);
    scene
}

/// cc-8 on henrik's mbp changing `files` committed files on `branch`, built on `base`.
fn working(branch: &str, base: &str, files: usize, uncommitted: &[&str]) -> String {
    let event = Event::Working {
        paths: uncommitted.iter().map(|path| (*path).to_owned()).collect(),
        continued: false,
        worktree: Some(branch.into()),
        branch: Some(branch.into()),
        part: Some(zirc_proto::ALONE),
        base: Some(base.into()),
        committed: (0..files).map(|n| format!("src/{branch}-{n}.rs")).collect(),
    };
    zirc("henrik-mbp", &Message::new("cc-8", event))
}

/// cc-8's push of `branch`, holding `subjects`, stacked on `on`.
fn pushed(time: &str, branch: &str, subjects: &[&str], on: Option<&str>) -> String {
    let event = Event::Push {
        branch: branch.into(),
        head: commit("fff"),
        forced: false,
        subjects: subjects
            .iter()
            .map(|subject| (*subject).to_owned())
            .collect(),
        paths: Vec::new(),
        base: None,
        lines: std::collections::BTreeMap::new(),
        repo: Some("https://github.com/zircapp/monorepo".into()),
        on: on.map(str::to_owned),
    };
    long(
        time,
        &format!("push-{branch}-{time}"),
        "henrik-mbp",
        &Message::new("cc-8", event),
    )
}

/// Each row as its column, its indent, its mark and its words: its status in brackets, what
/// it is, and what's known beside.
fn drawn(tree: &RepoTree) -> Vec<(u32, u32, TreeMark, String)> {
    tree.rows
        .iter()
        .map(|row| {
            let words = [row.what.as_str(), row.state.as_str()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" | ");
            let words = match &row.status {
                Some(status) => format!("[{}] {words}", status.words),
                None => words,
            };
            (
                row.column,
                row.indent,
                row.mark,
                words.trim_end().to_owned(),
            )
        })
        .collect()
}

#[test]
fn with_nothing_heard_the_tree_says_so() {
    let tree = office().repo_tree();
    assert_eq!(tree.title, "In-flight work");
    assert_eq!(tree.empty.as_deref(), Some(NOTHING_HEARD));
    assert!(tree.rows.is_empty() && tree.lines.is_empty());
    assert_eq!(tree.line, None);
}

#[test]
fn the_trunk_is_cis_landings_newest_first_and_only_cis_word_is_believed() {
    let mut scene = landed();
    // A machine saying something landed isn't CI saying so.
    let forged = ci("11:40", "104", "forged", "passed", Some(&commit("eee")));
    scene.hears(&[&forged.replace("zirc-ci!", "henrik-mbp!")]);
    let tree = scene.repo_tree();
    assert_eq!(
        drawn(&tree),
        [
            (0, 0, TreeMark::Face, "The third change | 30m".to_owned()),
            (0, 0, TreeMark::Face, "The second change | 40m".to_owned()),
            (0, 0, TreeMark::Face, "The first change | 50m".to_owned()),
            // The room has history before what's read: the trunk goes on.
            (0, 0, TreeMark::Fold, "Earlier commits".to_owned()),
        ]
    );
    assert_eq!(
        tree.rows.iter().map(|row| row.head).collect::<Vec<_>>(),
        [true, false, false, false]
    );
    let card = tree.rows[0].card.as_ref().unwrap();
    assert_eq!(card.facts[0].value, "30m ago, build 103");
    let links: Vec<(&str, Option<&str>, Option<&str>)> = card
        .links
        .iter()
        .map(|link| {
            (
                link.label.as_str(),
                link.href.as_deref(),
                link.opens.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        links,
        [
            (
                "Commit ccc0000",
                Some(
                    "https://github.com/zircapp/monorepo/commit/ccc0000000000000000000000000000000000000"
                ),
                None
            ),
            ("Build 103", Some("https://zirc.dev/builds/103"), None),
            ("Conversation", None, Some("henrik-mbp/cc-7")),
        ]
    );
}

#[test]
fn landings_said_in_the_same_instant_keep_the_order_they_were_heard_in() {
    let mut scene = office();
    scene.hears(&[
        &ci("11:10", "101", "first", "passed", Some(&commit("aaa"))),
        &ci("11:10", "102", "second", "passed", Some(&commit("bbb"))),
        &ci("11:10", "103", "third", "passed", Some(&commit("ccc"))),
    ]);
    let tree = scene.repo_tree();
    assert_eq!(
        tree.rows[..3]
            .iter()
            .map(|row| row.what.as_str())
            .collect::<Vec<_>>(),
        ["The third change", "The second change", "The first change"]
    );
}

#[test]
fn a_branch_forks_from_the_commit_its_built_on_and_no_words_cross_its_line() {
    let mut scene = landed();
    scene.hears(&[
        &working("tls", "bbb000000000", 2, &[]),
        &pushed("11:45", "tls", &["Rotate the TLS certificates"], None),
    ]);
    let tree = scene.repo_tree();
    assert_eq!(
        drawn(&tree),
        [
            (
                1,
                1,
                TreeMark::Face,
                "[pushed] Rotate the TLS certificates | 2 files · 1 behind".to_owned()
            ),
            // The head, which the branch's line passes on its way to what it forks from.
            (0, 1, TreeMark::Face, "The third change | 30m".to_owned()),
            (0, 1, TreeMark::Face, "The second change | 40m".to_owned()),
            (0, 0, TreeMark::Face, "The first change | 50m".to_owned()),
            (0, 0, TreeMark::Fold, "Earlier commits".to_owned()),
        ]
    );
    assert_eq!(
        tree.lines,
        [TreeLine {
            column: 1,
            from: 0,
            to: 2,
            dashed: false,
            tone: None
        }]
    );
    assert_eq!((tree.columns, tree.rows[0].line), (1, Some(0)));
    assert_eq!(tree.line.as_deref(), Some("1 branch"));
    let card = tree.rows[0].card.as_ref().unwrap();
    let facts: Vec<(&str, &str)> = card
        .facts
        .iter()
        .map(|fact| (fact.label.as_str(), fact.value.as_str()))
        .collect();
    assert_eq!(
        facts,
        [
            ("State", "Pushed, not in CI"),
            ("Built on", "bbb0000, 1 behind"),
            ("Changes", "2 files"),
        ]
    );
    assert_eq!(card.sub, "cc-8 · tls");
}

#[test]
fn a_branch_says_how_ci_stands_with_it_until_its_committed_to_again() {
    let mut scene = landed();
    scene.hears(&[
        &working("tls", "ccc000000000", 1, &[]),
        &pushed("11:40", "tls", &["Rotate the TLS certificates"], None),
        &ci("11:41", "110", "tls", "running", None),
    ]);
    let row = scene.repo_tree().rows.remove(0);
    let chip = |row: &TreeRow| {
        let status = row.status.clone().unwrap();
        (status.words, status.tone, status.filled)
    };
    assert_eq!(chip(&row), ("in CI".into(), "signal".into(), true));
    assert_eq!(row.state, "build 110");
    scene.hears(&[&ci("11:50", "110", "tls", "failed", None)]);
    let tree = scene.repo_tree();
    assert_eq!(chip(&tree.rows[0]), ("failed".into(), "error".into(), true));
    assert_eq!(tree.rows[0].state, "build 110");
    assert_eq!(tree.rows[0].what, "Rotate the TLS certificates");
    assert_eq!(tree.line.as_deref(), Some("1 branch"));
    // Committed to since: the failure is behind it.
    scene.hears(&[&pushed("11:55", "tls", &["Rotate them once"], None)]);
    let row = scene.repo_tree().rows.remove(0);
    assert_eq!(chip(&row), ("pushed".into(), "text".into(), true));
    assert_eq!(
        (row.state.as_str(), row.what.as_str()),
        ("1 file", "Rotate them once")
    );
    // Landed: it's the trunk's head now, and no branch.
    scene.hears(&[&ci("11:58", "111", "tls", "passed", Some(&commit("ddd")))]);
    let tree = scene.repo_tree();
    assert_eq!(tree.lines, []);
    assert_eq!(tree.rows[0].what, "The tls change");
}

#[test]
fn a_branch_with_nothing_committed_is_dashed_and_says_so() {
    let mut scene = landed();
    scene.hears(&[&working("wip", "ccc000000000", 0, &["a.rs", "b.rs"])]);
    let tree = scene.repo_tree();
    let row = &tree.rows[0];
    let status = row.status.as_ref().unwrap();
    assert_eq!(
        (row.what.as_str(), status.words.as_str(), status.filled),
        ("wip", "uncommitted", false)
    );
    assert_eq!(row.state, "2 files");
    assert!(row.dashed && tree.lines[0].dashed);
    assert_eq!(
        row.card.as_ref().unwrap().facts[0].value,
        "Nothing committed yet"
    );
}

#[test]
fn a_branch_stacked_on_another_sits_above_it_in_its_column() {
    let mut scene = landed();
    scene.hears(&[
        &working("cards", "bbb000000000", 1, &[]),
        &working("files", "bbb000000000", 2, &[]),
        &pushed("11:40", "cards", &["Wakes are cards"], None),
        &pushed(
            "11:41",
            "files",
            &["Wakes are cards", "Wakes carry files"],
            Some("cards"),
        ),
    ]);
    let tree = scene.repo_tree();
    assert_eq!(
        drawn(&tree)[..2],
        [
            (
                1,
                1,
                TreeMark::Face,
                "[pushed] Wakes carry files | 2 files · 1 behind".to_owned()
            ),
            (
                1,
                1,
                TreeMark::Face,
                "[pushed] Wakes are cards | 1 file · 1 behind".to_owned()
            ),
        ]
    );
    assert_eq!(tree.lines.len(), 1);
    let fact = |row: usize, label: &str| {
        let card = tree.rows[row].card.as_ref().unwrap();
        card.facts
            .iter()
            .find(|fact| fact.label == label)
            .map(|fact| fact.value.clone())
    };
    assert_eq!(fact(0, "Stacked on").as_deref(), Some("cards"));
    assert_eq!(fact(1, "Carries").as_deref(), Some("files"));
}

#[test]
fn a_commit_a_branch_still_holds_that_landed_is_a_row_of_its_own() {
    let mut scene = landed();
    scene.hears(&[
        &working("words", "bbb000000000", 2, &[]),
        &pushed(
            "11:40",
            "words",
            &["The third change, in full", "Row words"],
            None,
        ),
    ]);
    let tree = scene.repo_tree();
    assert_eq!(
        drawn(&tree)[..2],
        [
            (
                1,
                1,
                TreeMark::Face,
                "[pushed] Row words | 2 files · 1 behind".to_owned()
            ),
            (1, 1, TreeMark::Copy, "[landed] as ccc0000".to_owned()),
        ]
    );
    let card = tree.rows[1].card.as_ref().unwrap();
    assert_eq!(card.title, "The third change, in full");
    assert_eq!(card.sub, "a copy on words of a commit that landed");
}

#[test]
fn a_task_taken_on_with_nothing_changed_is_planned_off_the_head() {
    let mut scene = landed();
    scene.hears(&[&zirc(
        "henrik-mbp",
        &Message::new(
            "cc-9",
            Event::Text {
                body: "taking: the office menu".into(),
            },
        ),
    )]);
    let tree = scene.repo_tree();
    assert_eq!(
        drawn(&tree)[0],
        (1, 1, TreeMark::Face, "[planned] the office menu".to_owned())
    );
    assert!(tree.rows[0].dashed);
    assert_eq!(tree.lines[0].to, 1);
    assert_eq!(tree.line.as_deref(), Some("1 planned"));
}

/// `session` on henrik's mbp saying `body` at `time`.
fn says(time: &str, session: &str, body: &str) -> String {
    let event = Event::Text { body: body.into() };
    long(
        time,
        &format!("says-{session}-{time}"),
        "henrik-mbp",
        &Message::new(session, event),
    )
}

#[test]
fn a_task_its_session_landed_something_since_is_no_longer_planned() {
    let mut scene = office();
    // cc-7 took something on, then its landings landed: nothing says `done:`, and it's done.
    scene.hears(&[&says("11:05", "cc-7", "taking: the first change")]);
    scene.hears(&[&ci("11:10", "101", "first", "passed", Some(&commit("aaa")))]);
    assert_eq!(scene.repo_tree().line, None);
    // What it takes on after that is still to come.
    scene.hears(&[&says("11:20", "cc-7", "taking: the second change")]);
    let tree = scene.repo_tree();
    assert_eq!(tree.line.as_deref(), Some("1 planned"));
    assert_eq!(tree.rows[0].what, "the second change");
}

#[test]
fn zircds_own_word_of_what_a_session_is_changing_is_no_plan() {
    let mut scene = landed();
    let intent = |summary: String, auto: bool| {
        let event = Event::Intent {
            summary,
            paths: vec!["src/db.ts".into()],
            expires: None,
            lasts: Some(1800),
            auto,
        };
        zirc("henrik-mbp", &Message::new("cc-9", event))
    };
    // Said for a session that's changing files: its working set draws the branch, once heard.
    scene.hears(&[&intent(
        zirc_proto::auto_intent(&["src/db.ts"], Some("oncall-steps")),
        true,
    )]);
    assert_eq!(scene.repo_tree().line, None);
    // What the session itself says it's about to change is a plan.
    scene.hears(&[&intent("the on-call steps".to_owned(), false)]);
    assert_eq!(scene.repo_tree().line.as_deref(), Some("1 planned"));
}

#[test]
fn branches_take_a_column_each_the_one_forking_from_the_newest_commit_innermost() {
    let mut scene = landed();
    scene.hears(&[
        &working("old", "aaa000000000", 1, &[]),
        &working("new", "ccc000000000", 1, &[]),
    ]);
    let tree = scene.repo_tree();
    assert_eq!(
        drawn(&tree),
        [
            (1, 1, TreeMark::Face, "[committed] new | 1 file".to_owned()),
            (
                2,
                2,
                TreeMark::Face,
                "[committed] old | 1 file · 2 behind".to_owned()
            ),
            (0, 2, TreeMark::Face, "The third change | 30m".to_owned()),
            (0, 2, TreeMark::Face, "The second change | 40m".to_owned()),
            (0, 2, TreeMark::Face, "The first change | 50m".to_owned()),
            (0, 0, TreeMark::Fold, "Earlier commits".to_owned()),
        ]
    );
    assert_eq!(
        tree.lines
            .iter()
            .map(|line| (line.column, line.from, line.to))
            .collect::<Vec<_>>(),
        [(1, 0, 2), (2, 1, 4)]
    );
}

#[test]
fn a_branch_that_forks_deep_sits_above_its_commit_with_the_trunk_folded_between() {
    let mut scene = office();
    let names = [
        "a1", "a2", "a3", "a4", "a5", "a6", "a7", "a8", "a9", "b1", "b2", "b3",
    ];
    for (minute, name) in names.iter().enumerate() {
        let time = format!("11:{:02}", 10 + minute);
        scene.hears(&[&ci(
            &time,
            &format!("2{minute:02}"),
            name,
            "passed",
            Some(&commit(name)),
        )]);
    }
    // Built on the second landing of twelve: ten behind.
    scene.hears(&[&working("stale", "a20000000000", 1, &[])]);
    let tree = scene.repo_tree();
    assert_eq!(
        drawn(&tree),
        [
            (0, 0, TreeMark::Face, "The b3 change | 39m".to_owned()),
            (0, 0, TreeMark::Face, "The b2 change | 40m".to_owned()),
            (0, 0, TreeMark::Face, "The b1 change | 41m".to_owned()),
            (0, 0, TreeMark::Fold, "7 more commits".to_owned()),
            (
                1,
                1,
                TreeMark::Face,
                "[committed] stale | 1 file · 10 behind".to_owned()
            ),
            // Where it forks from, its words clear of the line that joins the trunk here.
            (0, 1, TreeMark::Face, "The a2 change | 49m".to_owned()),
            (0, 0, TreeMark::Fold, "1 more commit".to_owned()),
            (0, 0, TreeMark::Fold, "Earlier commits".to_owned()),
        ]
    );
    assert_eq!(
        tree.lines
            .iter()
            .map(|line| (line.from, line.to))
            .collect::<Vec<_>>(),
        [(4, 5)]
    );
}

#[test]
fn a_branch_built_on_a_commit_nobody_heard_land_is_listed_under_the_tree() {
    let mut scene = landed();
    scene.hears(&[&working("ancient", "999000000000", 1, &[])]);
    let tree = scene.repo_tree();
    // Nothing to fork it from: no row of the tree's, and no line.
    assert_eq!(drawn(&tree).len(), 4);
    assert_eq!(tree.lines, []);
    assert_eq!(tree.behind_heading.as_deref(), Some("Far behind · 1"));
    let row = &tree.behind[0];
    assert_eq!(
        (row.what.as_str(), row.state.as_str(), row.line),
        ("ancient", "1 file · over 3 behind", None)
    );
    assert!(row.card.is_some());
    assert_eq!(tree.line.as_deref(), Some("1 branch"));
}

#[test]
fn the_trunk_folds_between_its_newest_commits_and_where_a_branch_forks() {
    let mut scene = office();
    let names = ["a1", "a2", "a3", "a4", "a5", "a6", "a7", "a8"];
    for (minute, name) in names.iter().enumerate() {
        let time = format!("11:{:02}", 10 + minute);
        scene.hears(&[&ci(
            &time,
            &format!("3{minute:02}"),
            name,
            "passed",
            Some(&commit(name)),
        )]);
    }
    // Built on the third landing of eight: five behind, near enough to sit above the head.
    scene.hears(&[&working("tls", "a30000000000", 1, &[])]);
    let tree = scene.repo_tree();
    assert_eq!(
        drawn(&tree),
        [
            (
                1,
                1,
                TreeMark::Face,
                "[committed] tls | 1 file · 5 behind".to_owned()
            ),
            (0, 1, TreeMark::Face, "The a8 change | 43m".to_owned()),
            (0, 1, TreeMark::Face, "The a7 change | 44m".to_owned()),
            (0, 1, TreeMark::Face, "The a6 change | 45m".to_owned()),
            (0, 1, TreeMark::Fold, "2 more commits".to_owned()),
            (0, 1, TreeMark::Face, "The a3 change | 48m".to_owned()),
            (0, 0, TreeMark::Fold, "2 more commits".to_owned()),
            (0, 0, TreeMark::Fold, "Earlier commits".to_owned()),
        ]
    );
    assert_eq!(
        tree.lines
            .iter()
            .map(|line| (line.from, line.to))
            .collect::<Vec<_>>(),
        [(0, 5)]
    );
}

#[test]
fn a_rows_status_says_how_far_its_work_has_got_hollow_until_it_leaves_its_machine() {
    let mut scene = landed();
    let chip = |scene: &Scene| {
        let row = scene.repo_tree().rows.remove(0);
        let status = row.status.unwrap();
        (status.words, status.filled, row.state)
    };
    // Changed, nothing committed.
    scene.hears(&[&working("tls", "ccc000000000", 0, &["a.rs"])]);
    assert_eq!(chip(&scene), ("uncommitted".into(), false, "1 file".into()));
    // A commit of its own, and something still uncommitted beside it: on its machine alone.
    scene.hears(&[&working("tls", "ccc000000000", 1, &["a.rs"])]);
    assert_eq!(
        chip(&scene),
        ("committed".into(), false, "2 files · 1 uncommitted".into())
    );
    // Pushed: others can see it now.
    scene.hears(&[&pushed(
        "11:40",
        "tls",
        &["Rotate the TLS certificates"],
        None,
    )]);
    assert_eq!(chip(&scene).0, "pushed");
    assert!(chip(&scene).1);
    // A commit of the trunk has landed: it has no chip.
    assert_eq!(scene.repo_tree().rows[1].status, None);
}

#[test]
fn a_task_taken_on_hours_ago_with_nothing_to_show_is_no_longer_planned() {
    let mut scene = office();
    scene.hears(&[&says("08:30", "cc-7", "taking: something long forgotten")]);
    assert_eq!(scene.repo_tree().line, None);
    scene.hears(&[&says("11:30", "cc-8", "taking: something just begun")]);
    assert_eq!(scene.repo_tree().line.as_deref(), Some("1 planned"));
}
