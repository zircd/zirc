//! The branch card ([`Chat::lines`] of a room): a branch's commits, its push and its
//! landing are one card that updates in place, the session's then CI's, and one muted line
//! once landed.

use super::office::utc;
use super::*;

const REPO: &str = "https://github.com/zirc/api";

/// `cc-1`'s commit `sha` on `fix-login`, saying `subject` and `body`.
fn commit(sha: &str, subject: &str, body: Option<&str>) -> (&'static str, Message) {
    let event = Event::Commit {
        branch: "fix-login".into(),
        sha: sha.into(),
        subject: subject.into(),
        paths: Vec::new(),
        repo: Some(REPO.into()),
        body: body.map(str::to_owned),
    };
    ("me-mbp", Message::new("cc-1", event))
}

/// `cc-1`'s push of `subjects` to `fix-login`, at `head`.
fn push(subjects: &[&str], head: &str) -> (&'static str, Message) {
    let event = Event::Push {
        branch: "fix-login".into(),
        head: head.into(),
        forced: false,
        subjects: subjects.iter().map(|&s| s.to_owned()).collect(),
        paths: vec!["a.ts".into()],
        base: None,
        lines: std::collections::BTreeMap::new(),
        repo: Some(REPO.into()),
        on: None,
    };
    ("me-mbp", Message::new("cc-1", event))
}

/// CI's event for build `build` of `fix-login`, `state`, with `more` data, its card in it.
fn landing(build: &str, state: &str, more: serde_json::Value) -> (&'static str, Message) {
    landing_of("fix-login", build, state, more)
}

/// [`landing`], of `branch`.
fn landing_of(
    branch: &str,
    build: &str,
    state: &str,
    more: serde_json::Value,
) -> (&'static str, Message) {
    let mut data = serde_json::json!({
        "landing": format!("monorepo/{build}"), "build": build, "branch": branch,
        "repo": REPO, "session": "cc-1", "state": state, "url": format!("https://ci/{build}"),
        "subject": "Round half-even",
    });
    if let (Some(data), serde_json::Value::Object(more)) = (data.as_object_mut(), more) {
        data.extend(more);
    }
    let text = format!("cc-1: build {build} {state}");
    let card = zirc_proto::ci::landing_card(&data, &text).expect("a card");
    let post = ci_post(LANDING_KIND, card.into_data(data), &text);
    (zirc_proto::ci::NICK, post)
}

/// `#api`'s lines after `said`, each from its nick.
fn room(said: &[(&str, Message)]) -> Vec<lines::Line> {
    room_opened(said, &[])
}

/// [`room`], with the folded parts `opened` open.
fn room_opened(said: &[(&str, Message)], opened: &[&str]) -> Vec<lines::Line> {
    let mut chat = chat();
    for key in opened {
        chat.open_more(key);
    }
    chat.set_threshold("#api", crate::chat::COMMITS_AND_PUSHES_SHOW_AT);
    feed(&mut chat, &[":me!u@h JOIN #api"]);
    for (nick, message) in said {
        // A landing's card is longer than a line: it comes as a multiline message's body.
        let body = zirc_proto::encode_up_to(message, 8192).unwrap();
        feed(
            &mut chat,
            &[&format!(":{nick}!u@{nick}.zirc PRIVMSG #api :{body}")],
        );
    }
    chat.lines("#api", utc(), false)
}

/// The branch cards among `lines`, each with its line's sender.
#[test]
fn a_cards_source_link_is_at_its_head_as_a_messages_would_be() {
    let said = room(&[
        commit("aaa1111", "Round half-even", Some(BODY)),
        push(&["Round half-even"], "aaa1111"),
        landing("771", "running", serde_json::json!({})),
    ]);
    let line = said.iter().find(|line| line.branch.is_some()).unwrap();
    // CI's log, once it builds, at the end of its line's head: one place every app reads it
    // from. A push's commit is in its card's own head ([`CommitCard::card`]).
    assert_eq!(
        line.source.as_ref().map(|link| link.label.as_str()),
        Some("Log \u{2197}")
    );
    assert_eq!(line.source, line.branch.as_ref().unwrap().link);
    // A message has none.
    assert!(
        said.iter()
            .filter(|line| line.branch.is_none())
            .all(|line| line.source.is_none())
    );
}

#[test]
fn a_branch_is_the_one_event_card_its_failed_targets_last_and_landed_a_line() {
    use crate::chat::{CardKind, CardStyle};
    let failed = serde_json::json!({
        "failed": [{"target": "//web:e2e", "results": "https://zirc.dev/r/1"}],
        "steps": [{"name": "Build", "state": "passed"}, {"name": "Test", "state": "failed"}],
    });
    let lines = room(&[
        push(&["One", "Two"], "bbb2222"),
        landing("771", "failed", failed),
    ]);
    let line = lines.iter().find(|line| line.branch.is_some()).unwrap();
    let card = line.card.as_ref().expect("its card");
    // CI's posted card, as a landing is drawn anywhere (the user's choice, 5 Dec 2026): washed
    // red, its state on a line of its own, then its subject.
    assert_eq!(card.look.kind, CardKind::Wash);
    assert_eq!(
        (
            card.state.as_ref().map(|s| s.words.as_str()),
            card.state_apart,
            card.lead.as_deref()
        ),
        (Some("Failed in Test"), true, Some("Round half-even"))
    );
    // Its fields on one row, the branch first, in mono.
    let fields: Vec<(&str, CardStyle)> = card.lines[0]
        .parts
        .iter()
        .map(|p| (p.text.as_str(), p.style))
        .collect();
    assert_eq!(
        &fields[..2],
        [
            ("branch\u{a0}", CardStyle::Muted),
            ("fix-login", CardStyle::Mono)
        ]
    );
    // Its two commits behind their count.
    assert_eq!(
        card.fold.as_ref().map(|fold| fold.label.as_str()),
        Some("2 commits ›")
    );
    // Its failed target, a link to its results.
    let target = card
        .footer
        .iter()
        .flat_map(|line| &line.parts)
        .find(|part| part.text.starts_with("//web:e2e"))
        .expect("its target");
    assert_eq!(target.url.as_deref(), Some("https://zirc.dev/r/1"));
}

#[test]
fn a_push_is_headed_by_its_state_its_branch_and_its_commit_its_subject_below() {
    use crate::chat::{CardKind, CardStyle};
    let lines = room(&[push(&["Round half-even"], "aaa1111")]);
    let line = lines.iter().find(|line| line.branch.is_some()).unwrap();
    let card = line.card.as_ref().expect("its card");
    // No state of its own: its head says it, muted, never bold (the user's choice, 5 Dec 2026).
    assert_eq!((card.state.as_ref(), card.lead.as_ref()), (None, None));
    let head: Vec<(&str, CardStyle, bool)> = card.lines[0]
        .parts
        .iter()
        .map(|part| (part.text.as_str(), part.style, part.url.is_some()))
        .collect();
    assert_eq!(
        head,
        [
            ("Pushed ", CardStyle::Muted, false),
            ("fix-login", CardStyle::Mono, true),
            (
                crate::chat::event_card::PAIRS_APART,
                CardStyle::Muted,
                false
            ),
            ("aaa1111", CardStyle::Mono, true),
        ]
    );
    let subject = &card.lines[1].parts[0];
    assert_eq!(
        (subject.text.as_str(), subject.style),
        ("Round half-even", CardStyle::Subject)
    );
    // Saying no more than its head and subject, it's a line, no surface.
    assert_eq!(card.look.kind, CardKind::Plain);
}

fn cards(lines: &[lines::Line]) -> Vec<(String, BranchCard)> {
    lines
        .iter()
        .filter_map(|line| Some((line.from.clone(), line.branch.clone()?)))
        .collect()
}

const BODY: &str = "- **Why**: invoices were a cent off\n- What: `round_half_even`\n- Tested: yes";

#[test]
fn a_commit_says_nothing_in_a_room_its_push_is_the_sessions_card() {
    // Its commits fold into its push (the user's choice, 5 Dec 2026): no line of their own.
    let committed = room(&[commit("aaa1111", "Round half-even", Some(BODY))]);
    assert!(
        committed
            .iter()
            .all(|line| line.branch.is_none() && line.commit.is_none()),
        "{committed:#?}"
    );
    let pushed = room(&[
        commit("aaa1111", "Round half-even", Some(BODY)),
        push(&["Round half-even"], "aaa1111"),
    ]);
    let [(_, card)] = &cards(&pushed)[..] else {
        panic!("one card: {pushed:#?}");
    };
    assert_eq!(
        (card.state, card.detail.as_str()),
        (BranchState::Pushed, "")
    );
    // Its commit links from its card's head, not a source link besides.
    assert_eq!(card.link, None);
    // Its commit's bullets, which its push took, one list folding on the card every app draws.
    let event = pushed.iter().find_map(|line| line.card.as_ref()).unwrap();
    assert_eq!(
        (
            event.body.len(),
            event.more.as_ref().map(|more| more.label.as_str())
        ),
        (1, Some(SHOW_ALL))
    );
}

#[test]
fn a_landing_is_cis_on_the_same_card_its_steps_in_one_line() {
    let steps = serde_json::json!({"steps": [
        {"name": "Build", "state": "passed"},
        {"name": "Test", "state": "running", "done": 81, "of": 214},
        {"name": "Land"},
    ]});
    let said = [
        commit("aaa1111", "Round half-even", Some(BODY)),
        push(&["Round half-even"], "aaa1111"),
        landing("771", "running", steps),
    ];
    let lines = room(&said);
    let [(from, card)] = &cards(&lines)[..] else {
        panic!("one card: {lines:#?}");
    };
    assert_eq!(from, zirc_proto::ci::NICK);
    assert_eq!(
        (
            card.state_mark.as_deref(),
            card.state_words.as_str(),
            card.state_tone.as_str()
        ),
        (Some("●"), "Landing", "warning")
    );
    // Its session as people see it, on the machine its commits came from, never its id.
    let who = chat().agent_label("me-mbp", "cc-1");
    assert_eq!(card.detail, format!(" · build 771 · {who}"));
    assert_eq!(
        card.link.as_ref().map(|link| link.label.as_str()),
        Some("Log ↗")
    );
    // The bullets fold away behind Show all from Landing on.
    assert_eq!(
        (card.body.len(), card.body_more.as_deref()),
        (0, Some(SHOW_ALL))
    );
    let progress = card.progress.as_ref().expect("its progress");
    assert_eq!((progress.done, progress.of), (1, 3));
    assert_eq!(progress.line, "Step 2 of 3 · Test · 81 / 214");
    assert!(!progress.open && progress.steps.is_empty());
    // Opened, a step's line has no text bar: the card draws the real one.
    let opened = room_opened(&said, &[&progress.key]);
    let steps = cards(&opened).remove(0).1.progress.unwrap().steps;
    assert_eq!(steps[1], "◐ Test · 81 / 214");
}

#[test]
fn a_failed_landing_names_its_targets_until_a_push_and_a_landed_one_is_a_line() {
    let failed = serde_json::json!({
        "failed": [{"target": "//web:e2e", "results": "https://zirc.dev/r/1"}],
        "steps": [{"name": "Build", "state": "passed"}, {"name": "Test", "state": "failed"}],
    });
    let mut said = vec![
        push(&["One", "Two"], "bbb2222"),
        landing("771", "failed", failed),
    ];
    let lines = room(&said);
    let [(_, card)] = &cards(&lines)[..] else {
        panic!("one card: {lines:#?}");
    };
    assert_eq!(
        (card.state, card.state_mark.as_deref()),
        (BranchState::Failed, Some("✕"))
    );
    assert_eq!(card.detail, " · build 771 · cc-1 · in Test");
    // Its two commits behind their count, closed until pressed (the user's choice, 3 Dec 2026).
    let commits = card.commits.as_ref().unwrap();
    assert_eq!(
        (commits.label.as_str(), commits.open),
        ("2 commits ›", false)
    );
    assert_eq!(commits.items, ["One", "Two"]);
    assert_eq!(card.failed[0].label, "//web:e2e");
    // Pushed again, it's back to Pushed on the same card.
    said.push(push(&["Three"], "ccc3333"));
    let states: Vec<_> = cards(&room(&said))
        .iter()
        .map(|(_, card)| card.state)
        .collect();
    assert_eq!(states, [BranchState::Pushed]);
    said.extend([
        landing("772", "passed", serde_json::json!({})),
        push(&["Next"], "ddd4444"),
    ]);
    let lines = room(&said);
    let cards = cards(&lines);
    assert_eq!(cards.len(), 2, "landed, then a card of its own: {lines:#?}");
    let landed = &cards[0].1;
    assert_eq!(
        landed.landed.as_deref(),
        Some("cc-1 · fix-login landed · build 772")
    );
    assert_eq!(cards[1].1.state, BranchState::Pushed);
}

#[test]
fn a_card_starts_its_own_head_after_cis_card_for_another_branch() {
    let lines = room(&[
        landing_of("fix-login", "771", "running", serde_json::json!({})),
        landing_of("tls-certs", "772", "running", serde_json::json!({})),
    ]);
    let heads: Vec<(String, bool)> = lines
        .iter()
        .filter_map(|line| Some((line.branch.as_ref()?.branch.clone(), line.continues)))
        .collect();
    assert_eq!(
        heads,
        [
            ("fix-login".to_owned(), false),
            ("tls-certs".to_owned(), false)
        ]
    );
}

/// CI's landing of a release branch, as it said zirc 0.1.85's (build 14976, 5 Dec 2026): landed,
/// it's its branch's one muted line, never a card of rows.
#[test]
fn a_landed_release_is_its_branchs_line() {
    let data = serde_json::json!({
        "pipeline": "monorepo", "build": "14976", "branch": "zirc-0.1.85",
        "subject": "zirc 0.1.85: a landing fails in… trigger", "session": "cc-9940d9",
        "machine": "m3-mac", "repo": "https://github.com/zircd/monorepo",
        "commit": "4707d366df43479563b8f3621cedf00923c50d67",
        "url": "https://zirc.dev/builds/14976", "state": "passed", "landing": "monorepo/14976",
        "steps": [{"name": "Build and test", "state": "passed", "secs": 78}],
    });
    let text = "cc-9940d9: landed zirc-0.1.85 as 4707d36 (build 14976)";
    let card = zirc_proto::ci::landing_card(&data, text).expect("a card");
    let post = ci_post(LANDING_KIND, card.into_data(data), text);
    let lines = room(&[(zirc_proto::ci::NICK, post)]);
    let [(_, card)] = &cards(&lines)[..] else {
        panic!("one card: {lines:#?}");
    };
    assert_eq!(card.state, BranchState::Landed, "{lines:#?}");
}
