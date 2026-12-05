//! What zirc.dev's Office shows beside the conversation picked ([`Chat::context`]).

use super::office::{live, office, utc};

use super::*;

#[test]
fn a_room_says_who_is_here_now_and_who_posts_and_only_agents_hears_today() {
    let mut scene = office();
    scene.hears(&[
        ":me!u@h JOIN #agents",
        ":henrik!u@h JOIN #agents",
        ":henrik-mbp!u@machine/henrik JOIN #agents",
        ":andre!u@h JOIN #agents",
        ":andre!u@h AWAY :lunch",
        &live("henrik-mbp", &["cc-2"], &[]),
        "@time=2026-10-30T11:10:00.000Z :henrik!u@h PRIVMSG #agents :landing the checkout fix",
        "@time=2026-10-30T11:11:00.000Z :henrik!u@h PRIVMSG #agents :done",
        "@time=2026-10-30T11:12:00.000Z :me!u@h PRIVMSG #agents :thanks",
    ]);
    let Some(Context::Room { room }) = scene.context("#agents", utc()) else {
        panic!("#agents is a room");
    };
    assert_eq!(room.title, "# agents");
    // Henrik and the person are here, Andre's away: two faces, and Henrik's session counted.
    let here: Vec<&str> = room.here.iter().map(|face| face.nick.as_str()).collect();
    assert_eq!(here, ["henrik", "me"]);
    assert_eq!(room.here_heading, "Here now · 3");
    assert_eq!(room.here_more.as_deref(), Some("+1"));
    assert_eq!(room.heard_today.as_deref(), Some("What it heard today"));
    assert_eq!(room.posters_heading, "Who posts here");
    assert_eq!(room.posters, ["henrik", "me"]);
    assert_eq!(room.posters_more, None);

    let Some(Context::Room { room: api }) = scene.context("#api", utc()) else {
        panic!("#api is a room");
    };
    assert_eq!(api.heard_today, None);
}

/// A session that posts in a room is among who posts there by its name, never its id (the
/// design review, 5 Dec 2026).
#[test]
fn a_session_posting_in_a_room_is_named_among_who_posts_never_by_its_id() {
    let mut scene = office();
    let posted = Message::new(
        "cc-2",
        Event::Text {
            body: "on it".into(),
        },
    );
    scene.hears(&[
        ":me!u@h JOIN #api",
        ":henrik-mbp!u@machine/henrik JOIN #api",
        &live("henrik-mbp", &["cc-2"], &[]),
        &zirc("henrik-mbp", &posted),
    ]);
    let Some(Context::Room { room }) = scene.context("#api", utc()) else {
        panic!("#api is a room");
    };
    assert_eq!(room.posters, ["Henrik's session"]);
}

/// A numbered session reads the same in its office row as among who posts (the design
/// review, 5 Dec 2026): both read `Chat::sessions_called`.
#[test]
fn a_numbered_session_reads_the_same_in_its_row_and_among_who_posts() {
    let mut scene = office();
    let posted = Message::new(
        "cc-5",
        Event::Text {
            body: "on it".into(),
        },
    );
    scene.hears(&[
        ":me!u@h JOIN #api",
        ":henrik-mbp!u@machine/henrik JOIN #api",
        &live("henrik-mbp", &["cc-4", "cc-5"], &[]),
        &zirc("henrik-mbp", &posted),
    ]);
    let Some(Context::Room { room }) = scene.context("#api", utc()) else {
        panic!("#api is a room");
    };
    let office = scene.office(utc());
    let row = office
        .sessions
        .iter()
        .find(|row| row.conversation == "henrik-mbp/cc-5");
    assert_eq!(row.unwrap().name, "Henrik's session 2");
    assert_eq!(room.posters, ["Henrik's session 2"]);
}

#[test]
fn a_rooms_topic_leads_its_column_and_its_header_says_only_who_is_in_it() {
    let mut scene = office();
    scene.hears(&[
        ":me!u@h JOIN #agents",
        ":henrik!u@h JOIN #agents",
        ":s 332 me #agents :Agents' work in every repository",
    ]);
    let Some(Context::Room { room }) = scene.context("#agents", utc()) else {
        panic!("#agents is a room");
    };
    // What it's for leads the column; the header beside it says who and what's in it, once.
    assert_eq!(
        room.about.as_deref(),
        Some("Agents' work in every repository")
    );
    let header = room.header.as_deref().unwrap();
    assert!(
        header.contains("members") && !header.contains("Agents' work"),
        "{header}"
    );
}

#[test]
fn a_coworker_is_its_page_and_a_session_its_session() {
    let mut scene = office();
    scene.hears(&[&live("henrik-mbp", &["cc-1", "cc-2"], &[])]);
    let Some(Context::Coworker { nick, page }) = scene.context("john", utc()) else {
        panic!("john is an agent");
    };
    assert_eq!((nick.as_str(), page.name.as_str()), ("john", "John"));
    let Some(Context::Desk { desk, .. }) = scene.context("henrik-mbp/cc-2", utc()) else {
        panic!("cc-2 sits at no desk");
    };
    assert_eq!(desk.conversation, "henrik-mbp/cc-2");
}

#[test]
fn a_person_says_how_they_stand_and_their_sessions_at_sessions() {
    let mut scene = office();
    scene.hears(&[
        ":me!u@h JOIN #agents",
        ":henrik!u@h JOIN #agents",
        ":henrik-mbp!u@machine/henrik JOIN #agents",
        ":andre!u@h JOIN #agents",
        &live("henrik-mbp", &["cc-1", "cc-2"], &[]),
    ]);
    let Some(Context::Person { person }) = scene.context("henrik", utc()) else {
        panic!("henrik is a person");
    };
    assert_eq!(person.row.name, "henrik");
    assert_eq!(person.sessions_heading.as_deref(), Some("Sessions"));
    // cc-1 sits at John's desk: only cc-2 is at no desk.
    let sessions: Vec<&str> = person
        .sessions
        .iter()
        .map(|desk| desk.conversation.as_str())
        .collect();
    assert_eq!(sessions, ["henrik-mbp/cc-2"]);

    let Some(Context::Person { person: andre }) = scene.context("andre", utc()) else {
        panic!("andre is a person");
    };
    // No sessions, no part saying so; under his name, as on a coworker's page, his handle,
    // and nothing of when he was last seen while he's here.
    assert!(andre.sessions.is_empty());
    assert_eq!(andre.sessions_heading, None);
    assert_eq!(andre.title_line, "@andre");
    assert!(scene.context("nobody", utc()).is_none());
}

#[test]
fn a_person_gone_says_when_they_were_last_seen_as_their_intro_does() {
    let mut scene = office();
    scene.clock = || Utc.with_ymd_and_hms(2026, 3, 4, 15, 0, 0).unwrap();
    scene.hears(&[
        ":me!u@h JOIN #agents",
        "@time=2026-03-04T11:50:00.000Z :olga!u@h PRIVMSG me :hello",
        "@time=2026-03-04T12:00:00.000Z :olga!u@h QUIT :bye",
    ]);
    let Some(Context::Person { person }) = scene.context("olga", utc()) else {
        panic!("olga wrote: she's a person");
    };
    // When she last said something, as a list of things words a time.
    assert_eq!(person.title_line, "@olga · last seen 11:50");
    // Away, when she went.
    scene.hears(&[
        ":olga!u@h JOIN #agents",
        "@time=2026-03-04T14:10:00.000Z :olga!u@h AWAY :lunch",
    ]);
    let Some(Context::Person { person }) = scene.context("olga", utc()) else {
        panic!("olga is a person");
    };
    assert_eq!(person.title_line, "@olga · last seen 14:10");
    // A coworker's says the day it joined, as its page does.
    let Some(Context::Coworker { page, .. }) = scene.context("john", utc()) else {
        panic!("john is a coworker");
    };
    assert!(page.title_line.starts_with("@john"));
}

#[test]
fn a_coworker_has_one_name_on_its_row_in_its_header_and_its_lines() {
    let mut scene = office();
    scene.hears(&[":john!u@role/john JOIN #api"]);
    let card = scene
        .office(utc())
        .coworkers
        .into_iter()
        .find(|card| card.nick == "john")
        .unwrap();
    assert_eq!(card.name, "John");
    assert_eq!(scene.shown_name("john"), card.name);
}
