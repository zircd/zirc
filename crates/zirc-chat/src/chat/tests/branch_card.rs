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
pub(super) fn push(subjects: &[&str], head: &str) -> (&'static str, Message) {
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
pub(super) fn landing(
    build: &str,
    state: &str,
    more: serde_json::Value,
) -> (&'static str, Message) {
    landing_of("fix-login", build, state, more)
}

/// [`landing`], of `branch`.
pub(super) fn landing_of(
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
    room_in("#api", said, opened)
}

/// The room `name`'s lines after `said`, each from its nick, the folded parts `opened` open.
pub(super) fn room_in(name: &str, said: &[(&str, Message)], opened: &[&str]) -> Vec<lines::Line> {
    let mut chat = chat();
    for key in opened {
        chat.open_more(key);
    }
    chat.set_threshold(name, crate::chat::COMMITS_AND_PUSHES_SHOW_AT);
    feed(&mut chat, &[&format!(":me!u@h JOIN {name}")]);
    for (at, (nick, message)) in said.iter().enumerate() {
        // A landing's card is longer than a line: it comes as a multiline message's body.
        let body = zirc_proto::encode_up_to(message, 8192).unwrap();
        // Each with an id, as a server gives one: a card's update points at its card's.
        feed(
            &mut chat,
            &[&format!(
                "@msgid=m{at} :{nick}!u@{nick}.zirc PRIVMSG {name} :{body}"
            )],
        );
    }
    chat.lines(name, utc(), false)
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
        Some("2 commits")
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

/// A push in a room is a muted line, never a card (the user's choice, 5 Dec 2026): who, its
/// branch, "pushed" and its commit, linked; more than one commit behind their count.
#[test]
fn a_push_in_a_room_is_a_muted_line_its_commit_linked() {
    use crate::chat::CardStyle;
    let lines = room(&[push(&["Round half-even", "Its test"], "aaa1111")]);
    let line = lines.iter().find(|line| line.branch.is_some()).unwrap();
    assert!(line.card.is_none(), "{line:#?}");
    let branch = line.branch.as_ref().unwrap();
    assert_eq!(
        branch.state_mark.as_deref(),
        Some(crate::chat::branch::PUSHED_MARK)
    );
    let parts: Vec<(&str, CardStyle, bool)> = branch
        .quiet
        .iter()
        .flat_map(|line| &line.parts)
        .map(|part| (part.text.as_str(), part.style, part.url.is_some()))
        .collect();
    assert_eq!(
        parts,
        [
            ("cc-1", CardStyle::Muted, false),
            (" · ", CardStyle::Muted, false),
            ("fix-login", CardStyle::Mono, false),
            (" pushed", CardStyle::Muted, false),
            (" · ", CardStyle::Muted, false),
            ("aaa1111", CardStyle::Mono, true),
        ]
    );
    let commits = branch.commits.as_ref().expect("its commits");
    // Its separator is the fold's, so the line's own parts end on its sha.
    assert_eq!(
        (commits.lead.as_str(), commits.label.as_str(), commits.open),
        (crate::chat::branch::QUIET_APART, "2 commits", false)
    );
}

/// A push of one commit ends on its sha: no fold, and no separator left for one.
#[test]
fn a_push_of_one_commit_ends_on_its_sha() {
    let lines = room(&[push(&["Round half-even"], "aaa1111")]);
    let branch = lines.iter().find_map(|line| line.branch.as_ref()).unwrap();
    assert!(branch.commits.is_none(), "{branch:#?}");
    let last = branch
        .quiet
        .iter()
        .flat_map(|line| &line.parts)
        .last()
        .unwrap();
    assert_eq!(last.text, "aaa1111");
}

/// A session named as its branch is said once, as the branch (the design review, 5 Dec 2026:
/// never `main-fix · main-fix landed`).
#[test]
fn a_session_named_as_its_branch_says_the_branch_once() {
    let (nick, mut message) = push(&["Round half-even"], "aaa1111");
    message.session = "fix-login".into();
    let lines = room(&[(nick, message)]);
    let branch = lines.iter().find_map(|line| line.branch.as_ref()).unwrap();
    let texts: Vec<&str> = branch
        .quiet
        .iter()
        .flat_map(|line| &line.parts)
        .map(|part| part.text.as_str())
        .collect();
    assert_eq!(texts, ["fix-login", " pushed", " · ", "aaa1111"]);
}

fn cards(lines: &[lines::Line]) -> Vec<(String, BranchCard)> {
    lines
        .iter()
        .filter_map(|line| Some((line.from.clone(), line.branch.clone()?)))
        .collect()
}

const BODY: &str = "- **Why**: invoices were a cent off\n- What: `round_half_even`\n- Tested: yes\n- Also: the receipts\n- And: the refunds\n- Then: the totals";

#[test]
fn a_commit_says_nothing_in_a_room_its_push_is_the_sessions_line() {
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
    // Its commit links from its line, not a source link besides, and no card draws it.
    assert_eq!(card.link, None);
    assert!(card.quiet.is_some(), "{card:#?}");
    assert!(pushed.iter().all(|line| line.card.is_none()), "{pushed:#?}");
    // One quiet line, its mark leading its words, under its session's head as it starts
    // their run (the user's choice, 7 Dec 2026: one row rule).
    let line = pushed.iter().find(|line| line.branch.is_some()).unwrap();
    assert_eq!(line.gutter, crate::chat::Gutter::Face);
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
    let chat = chat();
    let who = chat.session_named(&chat.sessions_called(), "cc-1", Some("me-mbp"));
    let who = who.unwrap();
    assert_eq!(card.detail, format!(" · build 771 · {who}"));
    assert_eq!(
        card.link.as_ref().map(|link| link.label.as_str()),
        Some("Log ↗")
    );
    // The bullets fold away whole from Landing on, behind how many lines.
    assert_eq!(
        (card.body.len(), card.body_more.as_deref()),
        (0, Some("6 more lines"))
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
    assert_eq!(card.detail, " · build 771 · Me-mbp's session · in Test");
    // Its two commits behind their count, closed until pressed (the user's choice, 3 Dec 2026).
    let commits = card.commits.as_ref().unwrap();
    assert_eq!((commits.label.as_str(), commits.open), ("2 commits", false));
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
    let words: String = landed
        .quiet
        .iter()
        .flat_map(|line| line.parts.iter().map(|part| part.text.as_str()))
        .collect();
    assert_eq!(words, "Landed Three · Me-mbp's session · build\u{a0}772");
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

/// CI's failure with no branch after a branch's landed line, as the Mac's Apple step says one
/// (build 14991, 5 Dec 2026): in CI's run, under the head its landed line starts (the user's
/// choice, 7 Dec 2026: a landed line is CI's as any line is), its `✕` leading its words, its
/// first error under them (the user's choice, 5 Dec 2026).
#[test]
fn a_failure_after_a_landed_line_carries_on_cis_run_and_its_mark_leads_its_words() {
    let landed = serde_json::json!({
        "build": "771", "branch": "fix-login", "session": "cc-1", "repo": REPO,
        "url": "https://ci/771", "state": "passed", "landing": "monorepo/771",
    });
    let text = "cc-1: landed fix-login as abc1234 (build 771)";
    let card = zirc_proto::ci::landing_card(&landed, text).expect("a card");
    let failed = "cc-3: build 14991's Apple apps failed on 0640a50: fix it on a branch\n\
                  - first error: `//crates/zirc-characters:stills failed`";
    let data = serde_json::json!({"build": "14991", "state": "failed", "url": "https://ci/14991"});
    let lines = room(&[
        (
            zirc_proto::ci::NICK,
            ci_post(LANDING_KIND, card.into_data(landed), text),
        ),
        (zirc_proto::ci::NICK, ci_post(LANDING_KIND, data, failed)),
    ]);
    let [quiet, failure] = &lines[..] else {
        panic!("two lines: {lines:#?}");
    };
    assert!(
        quiet
            .branch
            .as_ref()
            .is_some_and(|card| card.quiet.is_some()),
        "{quiet:#?}"
    );
    assert_eq!(quiet.gutter, crate::chat::Gutter::Face, "{quiet:#?}");
    assert!(failure.continues, "{failure:#?}");
    let system = failure.system.as_ref().unwrap();
    assert!(system.mark_leads, "{system:#?}");
    // Its first error plain under its words, not a list of one (the design review, 5 Dec 2026).
    assert!(
        !failure
            .rich
            .iter()
            .any(|block| matches!(block, RichBlock::Items { .. })),
        "{:#?}",
        failure.rich
    );
    // A session nothing here knows is named nowhere, never by its id.
    let session = system.session.as_ref().expect("its session");
    assert_eq!((session.label.as_str(), session.aside.as_str()), ("", ""));
}

/// A session's conversation, gathering its rooms' lines, draws its branch as the room does:
/// no commit, its push's card, and once landed the muted line (the user's screenshot, 5 Dec
/// 2026: a landed release drawn whole in a desk's conversation).
#[test]
fn a_sessions_conversation_draws_its_rooms_branch_as_the_room_does() {
    let mut chat = chat();
    feed(&mut chat, &[":me!u@h JOIN #api"]);
    for (nick, message) in [
        commit("aaa1111", "Round half-even", Some(BODY)),
        push(&["Round half-even"], "aaa1111"),
        landing("771", "passed", serde_json::json!({})),
    ] {
        let body = zirc_proto::encode_up_to(&message, 8192).unwrap();
        feed(
            &mut chat,
            &[&format!(":{nick}!u@{nick}.zirc PRIVMSG #api :{body}")],
        );
    }
    let lines = chat.agent_lines("me-mbp/cc-1", utc());
    assert!(
        lines.iter().all(|line| line
            .system
            .as_ref()
            .is_none_or(|s| s.icon != crate::chat::Icon::Commit)
            || line.branch.is_some()),
        "{lines:#?}"
    );
    let [(_, card)] = &cards(&lines)[..] else {
        panic!("one card: {lines:#?}");
    };
    assert_eq!(card.state, BranchState::Landed, "{lines:#?}");
}

/// A room's preview of CI's failure says it as its row does, without the session it's
/// addressed to (the design review, 5 Dec 2026: `CI: cc-3: build 14991's …`).
#[test]
fn a_rooms_preview_of_cis_line_leaves_out_the_session_it_names() {
    let mut chat = chat();
    feed(&mut chat, &[":me!u@h JOIN #api"]);
    let failed = "cc-3: build 14991's Apple apps failed on 0640a50: fix it on a branch";
    let data = serde_json::json!({"build": "14991", "state": "failed"});
    let body = zirc_proto::encode_up_to(&ci_post(LANDING_KIND, data, failed), 8192).unwrap();
    let nick = zirc_proto::ci::NICK;
    feed(
        &mut chat,
        &[&format!(":{nick}!u@{nick}.zirc PRIVMSG #api :{body}")],
    );
    let preview = chat.preview("#api").map(|preview| preview.text);
    assert_eq!(
        preview.as_deref(),
        Some("CI: build 14991's Apple apps failed on 0640a50: fix it on a branch")
    );
}
