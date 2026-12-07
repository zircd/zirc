//! The agents' room ([`Chat::lines`] of `#agents`): a row when work starts and a row for how
//! it ended, in every conversation's row rule; the steps in between make none.

use super::branch_card::{landing, push, room_in};
use super::*;

/// `session` on `nick`'s machine saying `event` in `#agents`.
fn says(nick: &'static str, session: &str, event: Event) -> (&'static str, Message) {
    (nick, Message::new(session, event))
}

/// `session` taking `task` on.
fn taking(nick: &'static str, session: &str, task: &str) -> (&'static str, Message) {
    says(
        nick,
        session,
        Event::Text {
            body: format!("taking: {task}"),
        },
    )
}

/// `cc-1` saying what it's about to change.
fn intent() -> (&'static str, Message) {
    says(
        "me-mbp",
        "cc-1",
        Event::Intent {
            summary: "Round half-even".into(),
            paths: vec!["a.ts".into()],
            expires: None,
            lasts: None,
            auto: false,
        },
    )
}

/// A line's words as its muted line says them, its parts joined.
fn quiet(line: &lines::Line) -> String {
    line.branch
        .as_ref()
        .and_then(|card| card.quiet.as_ref())
        .map(|quiet| quiet.parts.iter().map(|part| part.text.as_str()).collect())
        .unwrap_or_default()
}

#[test]
fn a_session_starting_work_is_a_row_under_its_own_head() {
    let lines = room_in(
        "#agents",
        &[
            taking("me-mbp", "cc-1", "Rotate the certificates"),
            taking("raj-laptop", "cc-2", "Fix the flaky e2e"),
        ],
        &[],
    );
    let [first, second] = &lines[..] else {
        panic!("a row each, none for the run: {lines:#?}");
    };
    for (line, task) in [
        (first, "Rotate the certificates"),
        (second, "Fix the flaky e2e"),
    ] {
        let system = line.system.as_ref().unwrap();
        assert_eq!(line.shape, RowShape::System);
        assert_eq!(line.gutter, crate::chat::Gutter::Face);
        assert_eq!(system.brief, None);
        // The room's own words for it, which its row quotes ([`super::row_lines`]), on one
        // line: its task follows its lead.
        assert_eq!(system.lead, format!("{} Started", Icon::Taking.glyph()));
        assert_eq!(system.details, task);
        assert!(!system.details_apart);
    }
    // Another room keeps it the one quiet line it was.
    let api = room_in(
        "#api",
        &[taking("me-mbp", "cc-1", "Rotate the certificates")],
        &[],
    );
    assert_eq!(api[0].shape, RowShape::Brief);
}

#[test]
fn the_steps_on_the_way_make_no_row_and_a_landing_says_what_changed() {
    use crate::chat::CardStyle;
    let said = [
        taking("me-mbp", "cc-1", "Round invoices half-even"),
        intent(),
        push(&["Round half-even"], "aaa1111"),
        landing("771", "running", serde_json::json!({})),
    ];
    // Until it ends, only its start.
    let running = room_in("#agents", &said, &[]);
    assert_eq!(running.len(), 1, "{running:#?}");
    assert_eq!(running[0].system.as_ref().unwrap().icon, Icon::Taking);

    let mut said = said.to_vec();
    said.push(landing(
        "771",
        "passed",
        serde_json::json!({"sha": "aaa1111"}),
    ));
    let landed = room_in("#agents", &said, &[]);
    let [_, line] = &landed[..] else {
        panic!("its start and how it ended: {landed:#?}");
    };
    // CI's, under CI's head, what changed first, then whose, by its task, and the build,
    // linked.
    assert_eq!(line.gutter, crate::chat::Gutter::Face);
    assert!(!line.continues);
    let parts: Vec<(&str, CardStyle, bool)> = line
        .branch
        .as_ref()
        .and_then(|card| card.quiet.as_ref())
        .map(|quiet| {
            quiet
                .parts
                .iter()
                .map(|part| (part.text.as_str(), part.style, part.url.is_some()))
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(
        parts,
        [
            ("Landed ", CardStyle::Body, false),
            ("Round half-even", CardStyle::Body, false),
            (" · ", CardStyle::Muted, false),
            ("Round invoices half-even", CardStyle::Muted, false),
            (" · ", CardStyle::Muted, false),
            ("build\u{a0}771", CardStyle::Muted, true),
        ]
    );
    // Any other room still shows the push.
    let api = room_in("#api", &said[2..3], &[]);
    assert_eq!(api.len(), 1);
}

#[test]
fn cis_landed_lines_are_one_run_and_a_try_makes_no_row() {
    let other = |build: &str, state: &str, more: serde_json::Value| {
        super::branch_card::landing_of("fix-logout", build, state, more)
    };
    let lines = room_in(
        "#agents",
        &[
            push(&["Round half-even"], "aaa1111"),
            landing("771", "passed", serde_json::json!({})),
            push(&["Round half-even"], "bbb2222"),
            other("772", "passed", serde_json::json!({})),
            other("773", "info", serde_json::json!({"try": true})),
        ],
        &[],
    );
    let [first, second] = &lines[..] else {
        panic!("a row a landing: {lines:#?}");
    };
    assert!(quiet(first).starts_with("Landed "), "{first:#?}");
    assert_eq!(
        (first.gutter, second.gutter),
        (crate::chat::Gutter::Face, crate::chat::Gutter::Time)
    );
    assert!(second.continues);
}

#[test]
fn a_deploy_is_said_on_its_landings_line() {
    // CI's deploy of the same landing, as it says one: the landing's card, updated.
    let data = serde_json::json!({
        "landing": "monorepo/771", "build": "771", "branch": "fix-login", "session": "cc-1",
        "state": "passed", "url": "https://ci/771", "subject": "Round half-even",
        "deployed": ["web"],
    });
    let text = "cc-1: deployed to production: web at aaa1111 ✓";
    let card = zirc_proto::ci::landing_card(&data, text).expect("a card");
    let deploy = ci_post(zirc_proto::ci::DEPLOY_KIND, card.into_data(data), text);
    let nick = zirc_proto::ci::NICK;
    let lines = room_in(
        "#agents",
        &[
            push(&["Round half-even"], "aaa1111"),
            // Still running first, as CI says every landing.
            landing("771", "running", serde_json::json!({})),
            landing("771", "passed", serde_json::json!({})),
            taking("raj-laptop", "cc-2", "Fix the flaky e2e"),
            (nick, deploy),
        ],
        &[],
    );
    let [landed, started] = &lines[..] else {
        panic!("no row for the deploy: {lines:#?}");
    };
    assert!(quiet(landed).ends_with(" · deployed web"), "{landed:#?}");
    assert_eq!(started.system.as_ref().unwrap().icon, Icon::Taking);
}

#[test]
fn a_deploy_after_another_landing_is_still_said_on_its_own() {
    let other = |build: &str, state: &str| {
        super::branch_card::landing_of("fix-logout", build, state, serde_json::json!({}))
    };
    let data = serde_json::json!({
        "landing": "monorepo/771", "build": "771", "branch": "fix-login", "session": "cc-1",
        "state": "passed", "url": "https://ci/771", "subject": "Round half-even",
        "deployed": ["web"],
    });
    let text = "cc-1: deployed to production: web at aaa1111 ✓";
    let card = zirc_proto::ci::landing_card(&data, text).expect("a card");
    let deploy = ci_post(zirc_proto::ci::DEPLOY_KIND, card.into_data(data), text);
    let lines = room_in(
        "#agents",
        &[
            push(&["Round half-even"], "aaa1111"),
            landing("771", "running", serde_json::json!({})),
            landing("771", "passed", serde_json::json!({})),
            other("772", "passed"),
            (zirc_proto::ci::NICK, deploy),
        ],
        &[],
    );
    let [first, second] = &lines[..] else {
        panic!("a row a landing, none for the deploy: {lines:#?}");
    };
    assert!(quiet(first).ends_with(" · deployed web"), "{first:#?}");
    assert!(!quiet(second).contains("deployed"), "{second:#?}");
}
