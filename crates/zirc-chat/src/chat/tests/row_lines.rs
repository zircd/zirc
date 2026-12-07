//! A row's line two says what its conversation says of the same line, never its wire words
//! (the design review of 1 Dec 2026: a room's row read `tls-rotation: taking: Rotate…` and a
//! request's IRC words, where its conversation read `is taking` and the question).

use zirc_proto::request::Request;

use super::*;

/// The scene in `#agents`, as `me`, with `henrik-mbp`'s session `cc-1` there, and `me`'s own
/// machine in `#decisions`, whose requests wait on `me`.
fn in_agents() -> Scene {
    let mut scene = Scene::in_api();
    scene.hears(&[
        ":me!u@h JOIN #agents",
        ":me!u@h JOIN #decisions",
        ":henrik-mbp!u@machine/henrik JOIN #agents",
        ":me-mbp!u@machine/me JOIN #decisions",
    ]);
    scene
}

/// `body` as session `cc-1` on `henrik-mbp` says it in `channel`.
fn said(scene: &mut Scene, channel: &str, body: &str) {
    let message = Message::new(
        "cc-1",
        Event::Text {
            body: body.to_owned(),
        },
    );
    scene.hears(&[&line_from("henrik-mbp", channel, &message).to_string()]);
}

/// What the conversation's newest line says, as one line: a system line's verb and details,
/// a message's text.
fn conversation_says(scene: &Scene, channel: &str) -> String {
    let lines = scene.lines(channel, chrono::FixedOffset::east_opt(0).unwrap(), false);
    let line = lines.last().expect("a line");
    match &line.system {
        Some(system) if !system.verb.is_empty() => format!("{} {}", system.verb, system.details)
            .trim_end()
            .to_owned(),
        Some(system) => system.details.clone(),
        None => line.text.clone(),
    }
}

/// What the room's row says on its line two, after its time.
fn row_says(scene: &Scene, channel: &str) -> String {
    let tabs = scene.room_tabs();
    let tab = tabs
        .tabs
        .iter()
        .chain(&tabs.rest)
        .find(|tab| tab.name == channel)
        .expect("the room's row");
    tab.words.clone()
}

#[test]
fn a_status_line_reads_on_its_row_as_its_conversation_says_it() {
    for body in [
        "taking: Rotate the certificates",
        "done: Rotate the certificates",
        "dropped: Rotate the certificates",
    ] {
        let mut scene = in_agents();
        said(&mut scene, "#agents", body);
        let row = row_says(&scene, "#agents");
        let conversation = conversation_says(&scene, "#agents");
        assert!(
            row.ends_with(&conversation),
            "{body}: the row says {row:?}, its conversation {conversation:?}"
        );
    }
    // Taking on a task is said as the conversation says it, never `taking: …`.
    let mut scene = in_agents();
    said(&mut scene, "#agents", "taking: Rotate the certificates");
    let row = row_says(&scene, "#agents");
    assert!(row.ends_with("Rotate the certificates: Started"), "{row}");
    assert!(!row.contains("taking:"), "{row}");
}

#[test]
fn a_plain_message_reads_on_its_row_as_its_conversation_says_it() {
    let mut scene = in_agents();
    scene.hears(&[":henrik!u@h PRIVMSG #agents :morning, all"]);
    let row = row_says(&scene, "#agents");
    assert!(
        row.ends_with(&conversation_says(&scene, "#agents")),
        "{row}"
    );
    assert!(row.ends_with("morning, all"), "{row}");
}

#[test]
fn a_request_that_waits_on_you_reads_on_its_row_as_asked_you_and_its_question() {
    let mut scene = in_agents();
    let revoke = Request::open(
        "me-mbp/1",
        "cc-1",
        "me",
        "Revoke last month's certificate now?",
        "it's revoked",
        "it stays valid",
    );
    let message = Message::new("cc-1", revoke.event());
    // Longer than a line, as the server hands a multiline message's history to a test.
    let posted = format!(
        "@msgid=r1 :{} PRIVMSG {} :{}",
        source("me-mbp"),
        zirc_proto::request::CHANNEL,
        zirc_proto::encode_up_to(&message, 4096).unwrap()
    );
    scene.hears(&[&posted]);
    let row = row_says(&scene, zirc_proto::request::CHANNEL);
    // The question as its line in the conversation draws it, never its IRC words, `me: …`.
    let lines = scene.lines(
        zirc_proto::request::CHANNEL,
        chrono::FixedOffset::east_opt(0).unwrap(),
        false,
    );
    let question = lines
        .last()
        .and_then(|line| line.question.as_ref())
        .expect("the request's line is its question");
    assert!(question.asked.is_some());
    assert!(
        row.ends_with(&format!(
            "{}: {}",
            super::super::activity::asked(),
            question.question
        )),
        "{row}"
    );
    assert!(!row.contains("me: Revoke"), "{row}");
    // The session that asked, untitled, by whose it is, as its row names it, never its
    // id (the design review, 1 Dec 2026: `cc-1 asked you: …`).
    assert!(!row.contains("cc-1"), "{row}");
}

#[test]
fn a_start_in_the_agents_room_is_quoted_by_its_row_and_says_its_task_once() {
    let mut scene = in_agents();
    said(&mut scene, "#agents", "taking: Rotate the certificates");
    // The room's line and its row's line two say it in the same words (the design review, 1
    // Dec 2026), the room's own for a start (the user's word, 7 Dec 2026). A session with no
    // title of its own is named by its task, which its head and the row's name have said:
    // `Started` alone, never the task twice (the user's choice, 7 Dec 2026).
    let row = row_says(&scene, "#agents");
    assert!(row.ends_with("Rotate the certificates: Started"), "{row}");
    assert_eq!(conversation_says(&scene, "#agents"), "Started");
    // Named by anything else, as once it takes the next task on, the first start says its own.
    said(&mut scene, "#agents", "taking: Fix the flaky e2e");
    let lines = scene.lines("#agents", chrono::FixedOffset::east_opt(0).unwrap(), false);
    let said: Vec<(&str, &str)> = lines
        .iter()
        .filter_map(|line| {
            Some((
                line.speaker.as_ref()?.name.as_str(),
                line.system.as_ref()?.details.as_str(),
            ))
        })
        .collect();
    assert_eq!(
        said,
        [
            ("Fix the flaky e2e", "Rotate the certificates"),
            ("Fix the flaky e2e", "")
        ]
    );
}

#[test]
fn a_rooms_row_is_read_as_its_name_a_room_and_its_line_never_number() {
    let mut scene = in_agents();
    scene.hears(&[":henrik!u@h PRIVMSG #agents :morning, all"]);
    let tabs = scene.room_tabs();
    let tab = tabs
        .tabs
        .iter()
        .chain(&tabs.rest)
        .find(|tab| tab.name == "#agents")
        .expect("the room's row");
    // Line two's parts as a reader pauses on them, never "middle dot" (the design review).
    assert_eq!(
        tab.label,
        format!(
            "agents, {}, {}",
            super::super::room_tabs::ROOM,
            tab.line.replace(" · ", ", ")
        )
    );
    assert!(!tab.label.contains('·'), "{}", tab.label);
    assert!(!tab.label.contains('#'), "{}", tab.label);
}

#[test]
fn a_sessions_own_conversation_doesnt_say_its_id_after_its_lines() {
    let mut scene = in_agents();
    said(&mut scene, "#agents", "taking: Rotate the certificates");
    // The same said to the person alone: its own conversation's.
    said(&mut scene, "me", "taking: Rotate the certificates");
    let session = |name: &str| {
        scene
            .lines(name, chrono::FixedOffset::east_opt(0).unwrap(), false)
            .last()
            .and_then(|line| line.system.as_ref())
            .map(|system| system.session.is_some())
    };
    // In a room it's said whose line it is; in its own conversation the title says so.
    assert_eq!(session("#agents"), Some(true));
    assert_eq!(
        session(&super::super::agent_channel("henrik-mbp", "cc-1")),
        Some(false)
    );
}

#[test]
fn a_room_says_the_persons_own_machine_joined_as_theirs() {
    let mut scene = in_agents();
    scene.hears(&[":me-mbp!u@machine/me JOIN #agents"]);
    let lines = scene.lines("#agents", chrono::FixedOffset::east_opt(0).unwrap(), false);
    let joined = lines
        .iter()
        .rev()
        .find_map(|line| line.system.as_ref().filter(|s| s.verb.contains("joined")))
        .expect("a join line");
    // As the sessions say yours (the design review, 1 Dec 2026), never "me's mbp".
    assert!(joined.verb.contains("your mbp"), "{}", joined.verb);
    // Leading the line, it reads as a name does: `Your mbp joined`.
    let mut alone = Scene::in_api();
    alone.hears(&[":me!u@h JOIN #ops", ":me-mbp!u@machine/me JOIN #ops"]);
    let lines = alone.lines("#ops", chrono::FixedOffset::east_opt(0).unwrap(), false);
    let first = lines
        .iter()
        .find_map(|line| line.system.as_ref().filter(|s| s.verb.contains("joined")))
        .expect("a join line");
    assert!(first.verb.starts_with("Your mbp"), "{}", first.verb);
}
