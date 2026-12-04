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
    ]);
    let line = said.iter().find(|line| line.branch.is_some()).unwrap();
    // The card's link, once it's pushed, at the end of its line's head: one place every app reads it from.
    assert_eq!(
        line.source.as_ref().map(|link| link.label.as_str()),
        Some("aaa1111 \u{2197}")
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
    assert_eq!(card.look.kind, CardKind::Soft);
    // Its state first on its subject's line, then its branch in mono and what's known muted.
    assert_eq!(
        (
            card.state.as_ref().map(|s| s.words.as_str()),
            card.state_apart
        ),
        (Some("Failed"), false)
    );
    let branch: Vec<CardStyle> = card.lines[0].parts.iter().map(|p| p.style).collect();
    assert_eq!(branch, [CardStyle::Mono, CardStyle::Muted]);
    // Its failed target last, a link to its log.
    let target = &card.footer[0].parts[0];
    assert_eq!(
        (target.text.as_str(), target.url.as_deref()),
        ("//web:e2e", Some("https://zirc.dev/r/1"))
    );
}

#[test]
fn a_commit_that_says_no_more_than_its_subject_is_a_plain_card_its_state_first() {
    use crate::chat::{CardKind, CardStyle};
    let lines = room_opened(&[commit("aaa1111", "Round half-even", None)], &[]);
    // In a room it's the branch's card; out of one, the commit's own: built the same way here.
    let commit = lines.iter().find_map(|line| line.commit.clone()).unwrap();
    let card = commit.card("k", "label");
    assert_eq!(card.look.kind, CardKind::Plain);
    // `Committed Round half-even`, then its branch: no `Committed on` line before it.
    assert_eq!(
        card.state.as_ref().map(|s| s.words.as_str()),
        Some("Committed")
    );
    assert_eq!(card.lead.as_deref(), Some("Round half-even"));
    assert_eq!(card.lines[0].parts[0].style, CardStyle::Mono);
}

fn cards(lines: &[lines::Line]) -> Vec<(String, BranchCard)> {
    lines
        .iter()
        .filter_map(|line| Some((line.from.clone(), line.branch.clone()?)))
        .collect()
}

const BODY: &str = "- **Why**: invoices were a cent off\n- What: `round_half_even`\n- Tested: yes";

#[test]
fn a_commit_is_the_sessions_card_with_its_first_bullets_and_its_push_updates_it() {
    let committed = room(&[commit("aaa1111", "Round half-even", Some(BODY))]);
    let [(from, card)] = &cards(&committed)[..] else {
        panic!("one card: {committed:#?}");
    };
    assert_eq!(from, "me-mbp");
    assert_eq!(
        (card.state, card.state_mark.as_deref()),
        (BranchState::Committed, None)
    );
    assert_eq!(
        (card.state_words.as_str(), card.state_tone.as_str()),
        ("Committed", "muted")
    );
    assert_eq!(card.subject.as_deref(), Some("Round half-even"));
    // Kept local, nothing to open on the remote yet.
    assert_eq!(card.link, None);
    assert_eq!(card.body_more.as_deref(), Some(SHOW_ALL));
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
    assert_eq!(card.link.as_ref().unwrap().label, "aaa1111 ↗");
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
        commit("ddd4444", "Next", None),
    ]);
    let lines = room(&said);
    let cards = cards(&lines);
    assert_eq!(cards.len(), 2, "landed, then a card of its own: {lines:#?}");
    let landed = &cards[0].1;
    assert_eq!(
        landed.landed.as_deref(),
        Some("cc-1 · fix-login landed · build 772")
    );
    assert_eq!(cards[1].1.state, BranchState::Committed);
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
