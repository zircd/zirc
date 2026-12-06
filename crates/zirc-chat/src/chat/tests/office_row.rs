//! One row for a coworker and a session alike ([`OfficeRow`], layout C, the user's choice of
//! 30 Nov 2026): its dot (here, away, offline, asked) and line two, `14m · what it last did`.

use chrono::Duration;

use super::office::{live, office, utc};
use super::stepping_in::said;
use super::*;

#[test]
fn a_session_is_here_while_watching_or_lately_active_then_away_then_offline() {
    let now = noon();
    let away = Listening::Away {
        since: now - Duration::minutes(30),
        waiting: 0,
        ended: None,
    };
    let ended = Listening::Ended {
        since: Some(now - Duration::hours(3)),
    };
    let ago = |minutes| Some(now - Duration::minutes(minutes));
    // Watching: here, however long since it last did anything.
    assert_eq!(
        RowPresence::of(false, Some(&Listening::Online), ago(90), now),
        RowPresence::Here
    );
    // No watch, but active in the last 10 minutes: still here.
    assert_eq!(
        RowPresence::of(false, Some(&away), ago(9), now),
        RowPresence::Here
    );
    // No watch and nothing for 10 minutes: away, a grey ring.
    assert_eq!(
        RowPresence::of(false, Some(&away), ago(10), now),
        RowPresence::Away
    );
    assert_eq!(
        RowPresence::of(false, Some(&away), None, now),
        RowPresence::Away
    );
    // Its session gone, or nobody at the desk: offline, its face dimmed.
    assert_eq!(
        RowPresence::of(false, Some(&ended), ago(1), now),
        RowPresence::Offline
    );
    assert_eq!(
        RowPresence::of(false, None, None, now),
        RowPresence::Offline
    );
    // A question waiting on the person outranks the rest.
    assert_eq!(RowPresence::of(true, None, None, now), RowPresence::Asked);
    let tones: Vec<&str> = [
        RowPresence::Here,
        RowPresence::Away,
        RowPresence::Offline,
        RowPresence::Asked,
    ]
    .map(RowPresence::tone)
    .to_vec();
    assert_eq!(
        tones,
        ["presence-here", "presence-away", "presence-gone", "warning"]
    );
}

#[test]
fn line_two_leads_with_the_time_then_what_it_was() {
    let now = noon();
    let row = OfficeRow::new(
        RowPresence::Away,
        Some(now - Duration::minutes(14)),
        "Closed the Sentry alert".into(),
        now,
    );
    assert_eq!(
        (row.when.as_deref(), row.words.as_str(), row.line.as_str()),
        (
            Some("14m"),
            "Closed the Sentry alert",
            "14m · Closed the Sentry alert"
        )
    );
    assert!(!row.dimmed && !row.asked);
    let offline = OfficeRow::new(RowPresence::Offline, None, String::new(), now);
    assert!(offline.dimmed);
    assert_eq!((offline.when, offline.line.as_str()), (None, ""));
}

#[test]
fn sessions_and_coworkers_carry_the_same_row() {
    let mut scene = office();
    scene.hears(&[
        &said("me-mbp", &["cc-9"], &[]),
        &said("henrik-mbp", &[], &["cc-7"]),
    ]);
    let office = scene.office(utc());
    let desk = |key: &str| {
        office
            .sessions
            .iter()
            .chain(&office.sessions_folded)
            .find(|desk| desk.conversation == key)
            .unwrap()
            .row
            .clone()
    };
    // Watching: here, green.
    assert_eq!(desk("me-mbp/cc-9").presence, RowPresence::Here);
    assert_eq!(desk("me-mbp/cc-9").tone, "presence-here");
    // No watch and nothing said: away, a ring, its face not dimmed.
    let away = desk("henrik-mbp/cc-7");
    assert_eq!(
        (away.presence, away.ring, away.dimmed),
        (RowPresence::Away, true, false)
    );
    assert!(!desk("me-mbp/cc-9").ring);
    // No title and nothing said yet: its name says whose it is and its tool, so line two
    // doesn't say it again, and with no time, has no separator either.
    let cc7 = office
        .sessions
        .iter()
        .chain(&office.sessions_folded)
        .find(|desk| desk.conversation == "henrik-mbp/cc-7")
        .unwrap();
    assert_eq!(cc7.name, "Henrik's session");
    assert_eq!(away.words, "");
    assert!(!away.line.starts_with(" ·") && !away.line.ends_with("· "));
    // A coworker's row's dot is the session's at its desk; its words are who sits there
    // (a_desks_line_two_says_who_sits_there_never_its_chat).
    for card in &office.coworkers {
        assert_eq!(card.row.tone, card.row.presence.tone(), "{}", card.nick);
    }
    // An empty desk: nobody there, offline.
    let empty = office
        .coworkers
        .iter()
        .find(|card| card.desk == DeskState::Empty)
        .unwrap();
    assert_eq!(empty.row.presence, RowPresence::Offline);
}

#[test]
fn an_untitled_session_is_named_by_what_its_on_and_says_what_it_last_said() {
    use super::office::{intent, live, said_at};
    let mut scene = office();
    scene.hears(&[
        ":me!u@h JOIN #decisions",
        ":me-mbp!u@machine/me JOIN #decisions",
        &live("me-mbp", &["cc-9"], &[]),
        &said_at("11:50", "me-mbp", &intent("Fixing build 11,482")),
        &said_at(
            "11:55",
            "me-mbp",
            &Message::new(
                "cc-9",
                Event::Text {
                    body: "Rebased onto master".into(),
                },
            ),
        ),
    ]);
    let office = scene.office(utc());
    let desk = office
        .sessions
        .iter()
        .chain(&office.sessions_folded)
        .find(|desk| desk.conversation == "me-mbp/cc-9")
        .unwrap();
    // Untitled, it goes by its task, and line two says what it last said (the user's choice,
    // 5 Dec 2026, "Its task").
    assert_eq!(desk.name, "Fixing build 11,482");
    assert_eq!(desk.said.as_deref(), Some("Rebased onto master"));
    // Line two whole, the separator the core's: when, then the words.
    let when = desk.row.when.clone().unwrap();
    assert_eq!(desk.row.line, format!("{when} · Rebased onto master"));
}

#[test]
fn a_rows_name_is_bold_while_its_conversation_has_anything_unread_and_nothing_else() {
    let mut scene = office();
    scene.hears(&[
        ":me!u@h JOIN #agents",
        ":henrik!u@h JOIN #agents",
        &said("me-mbp", &["cc-9"], &[]),
        &dm("me-mbp", "cc-9", "Rebased onto master", 1),
        &dm("me-mbp", "cc-9", "Landing now", 2),
        ":henrik!u@h PRIVMSG me :got a minute?",
    ]);
    let office = scene.office(utc());
    let desk = office
        .sessions
        .iter()
        .chain(&office.sessions_folded)
        .find(|desk| desk.conversation == "me-mbp/cc-9")
        .unwrap();
    assert!(desk.row.bold);
    let bold = |office: &Office, nick: &str| {
        office
            .people
            .iter()
            .find(|person| person.nick == nick)
            .unwrap()
            .bold
    };
    assert!(bold(&office, "henrik"));
    // The person themself, and a coworker nobody has written to: not bold.
    assert!(!office.me.as_ref().unwrap().bold);
    assert!(office.coworkers.iter().all(|card| !card.row.bold));
    // The sidebar's rule, one rule: its row of the same conversation is bold too.
    let sidebar = scene
        .sidebar_list(&ListOptions::default())
        .into_iter()
        .find(|row| row.name == "henrik")
        .unwrap();
    assert!(sidebar.bold);
    // Muted: never bold, as the sidebar has it.
    scene.mute_for("henrik", 1);
    assert!(!bold(&scene.office(utc()), "henrik"));
}

#[test]
fn a_desks_line_two_is_its_newest_message_and_who_sits_there_its_detail() {
    let mut scene = office();
    let john = |scene: &Scene| {
        scene
            .office(utc())
            .coworkers
            .into_iter()
            .find(|card| card.nick == "john")
            .unwrap()
            .row
    };
    // Before anything's said with it: who sits at the desk and how they stand, with no time,
    // and no detail, as line two says it.
    let row = john(&scene);
    assert_eq!(
        (row.when.as_deref(), row.line.as_str(), row.asked),
        (None, "Claude Code on henrik's mbp · idle", false)
    );
    assert_eq!(row.detail, None);
    // Once something is (the user's choice, 6 Dec 2026): the newest message and its time,
    // as every other row, and who sits there is the row's detail.
    scene.hears(&["@time=2026-10-30T11:00:00.000Z :john!u@h PRIVMSG me :master is fine again"]);
    let row = john(&scene);
    assert_eq!(
        (row.when.as_deref(), row.line.as_str(), row.asked),
        (Some("1h"), "1h · master is fine again", false)
    );
    assert_eq!(
        row.detail.as_deref(),
        Some("Claude Code on henrik's mbp · idle")
    );
    // Sent counts as received does, the text alone.
    scene.hears(&["@time=2026-10-30T11:30:00.000Z :me!u@h PRIVMSG john :thanks, leave it"]);
    assert_eq!(john(&scene).line, "30m · thanks, leave it");
}

#[test]
fn a_desks_seat_says_how_its_session_stands_and_an_empty_desk_asks_for_one() {
    let mut scene = office();
    let john = |scene: &Scene| {
        scene
            .office(utc())
            .coworkers
            .into_iter()
            .find(|card| card.nick == "john")
            .unwrap()
            .row
    };
    // On something: working.
    let taking = Message::new(
        "cc-1",
        Event::Text {
            body: "taking: Fixing build 431".into(),
        },
    );
    scene.hears(&[
        &live("henrik-mbp", &["cc-1"], &[]),
        &zirc("henrik-mbp", &taking),
    ]);
    assert_eq!(john(&scene).line, "Claude Code on henrik's mbp · working");
    // An empty desk asks for a session, in amber: what waits for it, else Seat one.
    assert_eq!(
        crate::chat::office::no_session_yet(0),
        "No session yet · Seat one"
    );
    let julien = scene
        .office(utc())
        .coworkers
        .into_iter()
        .find(|card| card.nick == "julien")
        .unwrap()
        .row;
    assert_eq!(
        (julien.line.as_str(), julien.asked),
        ("No session yet · 1 waiting", true)
    );
}

#[test]
fn a_sessions_line_two_is_the_newest_line_in_its_own_conversation() {
    let mut scene = office();
    // Not its posts in a room.
    scene.hears(&[
        &said("me-mbp", &["cc-9"], &[]),
        "@time=2026-10-30T11:58:00.000Z :me-mbp!u@machine/me PRIVMSG #api :room chatter",
        &dm("me-mbp", "cc-9", "Rebased onto master", 0),
    ]);
    let office = scene.office(utc());
    let desk = office
        .sessions
        .iter()
        .chain(&office.sessions_folded)
        .find(|desk| desk.conversation == "me-mbp/cc-9")
        .unwrap();
    assert_eq!(desk.row.line, "now · Rebased onto master");
}

#[test]
fn a_rooms_row_has_the_same_line_two_its_sender_named() {
    let mut scene = office();
    scene.hears(&["@time=2026-10-30T11:56:00.000Z :bob!u@h PRIVMSG #api :master is red"]);
    let rooms = scene.room_tabs();
    let api = rooms
        .tabs
        .iter()
        .chain(&rooms.rest)
        .find(|tab| tab.name == "#api")
        .unwrap();
    assert_eq!(api.line, "4m · bob: master is red");
    assert_eq!(api.line, line_two(api.when.as_deref(), &api.words));
}

#[test]
fn a_persons_row_previews_the_newest_message_sent_or_received() {
    let mut scene = office();
    let henrik = |scene: &Scene| {
        scene
            .office(utc())
            .people
            .into_iter()
            .find(|person| person.nick == "henrik")
            .unwrap()
    };
    // Nothing said with them yet: one line, as it was.
    assert_eq!(henrik(&scene).row, None);
    // Only what we sent them: previewed all the same, the text alone, how they stand the
    // row's detail.
    scene
        .hears(&["@time=2026-10-30T11:00:00.000Z;msgid=p1 :me!u@h PRIVMSG henrik :lunch at noon?"]);
    let person = henrik(&scene);
    let row = person.row.clone().unwrap();
    assert_eq!(row.line, "1h · lunch at noon?");
    assert_eq!(row.detail.as_deref(), Some(person.line.as_str()));
    assert_eq!((row.presence, row.bold), (person.presence, person.bold));
    // What they answer, unnamed too.
    scene.hears(&["@time=2026-10-30T11:30:00.000Z;msgid=p2 :henrik!u@h PRIVMSG me :see you there"]);
    assert_eq!(henrik(&scene).row.unwrap().line, "30m · see you there");
    // The newest deleted: the one before it.
    scene.hears(&[":henrik!u@h REDACT me p2"]);
    assert_eq!(henrik(&scene).row.unwrap().line, "1h · lunch at noon?");
    // The person themself has no such row.
    assert_eq!(scene.office(utc()).me.unwrap().row, None);
}
