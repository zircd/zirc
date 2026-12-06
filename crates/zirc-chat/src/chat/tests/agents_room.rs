//! The agents' room ([`Chat::lines`] of `#agents`): sessions that started work one after
//! another as one line that opens to show each.

use super::office::utc;
use super::*;

/// Connected as `me` and in `#agents`, where three sessions take something on in turn and
/// then henrik says something.
fn agents() -> Chat {
    let mut chat = bare();
    chat.connected(link(true));
    feed(&mut chat, &[":me!u@h JOIN #agents"]);
    for (nick, session, task) in [
        ("henrik-mbp", "cc-1", "Rotate the certificates"),
        ("raj-laptop", "cc-2", "Fix the flaky e2e"),
        ("henrik-mbp", "cc-3", "Rename the metrics"),
    ] {
        let taking = Message::new(
            session,
            Event::Text {
                body: format!("taking: {task}"),
            },
        );
        feed(
            &mut chat,
            &[&line_from(nick, "#agents", &taking).to_string()],
        );
    }
    feed(&mut chat, &[":henrik!u@h PRIVMSG #agents :morning"]);
    chat
}

#[test]
fn sessions_that_started_work_in_turn_are_one_line_that_opens_to_show_each() {
    let lines = agents().lines("#agents", utc(), false);
    let group = lines
        .iter()
        .find(|line| line.folds)
        .expect("a line for the run");
    assert_eq!(
        group.text,
        "3 sessions started work: Rotate the certificates, Fix the flaky e2e, Rename the metrics"
    );
    assert_eq!(group.shape, RowShape::Brief);
    let folded: Vec<_> = lines
        .iter()
        .filter(|line| line.folded_in.as_deref() == Some(group.key.as_str()))
        .collect();
    assert_eq!(folded.len(), 3);
    // What's said after them stands on its own.
    assert!(lines.last().unwrap().folded_in.is_none());
}

#[test]
fn a_single_start_and_other_rooms_fold_nothing() {
    let chat = agents();
    assert!(
        chat.lines("#api", utc(), false)
            .iter()
            .all(|line| !line.folds)
    );
    assert_eq!(
        landing_brief("replay-index", Some("1419")),
        "replay-index landing · build 1419"
    );
    assert_eq!(
        started_work(&["a".into(), "b".into()]),
        "2 sessions started work: a, b"
    );
}
