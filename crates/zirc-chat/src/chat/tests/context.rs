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
fn a_coworker_is_its_page_and_a_session_its_hot_desk() {
    let mut scene = office();
    scene.hears(&[&live("henrik-mbp", &["cc-1", "cc-2"], &[])]);
    let Some(Context::Coworker { nick, page }) = scene.context("john", utc()) else {
        panic!("john is a coworker");
    };
    assert_eq!((nick.as_str(), page.name.as_str()), ("john", "John"));
    let Some(Context::Desk { desk, .. }) = scene.context("henrik-mbp/cc-2", utc()) else {
        panic!("cc-2 sits at a hot desk");
    };
    assert_eq!(desk.conversation, "henrik-mbp/cc-2");
}

#[test]
fn a_person_says_how_they_stand_and_their_sessions_at_hot_desks() {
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
    assert_eq!(person.sessions_heading, "Sessions");
    // cc-1 sits at John's desk: only cc-2 is at a hot desk.
    let sessions: Vec<&str> = person
        .sessions
        .iter()
        .map(|desk| desk.conversation.as_str())
        .collect();
    assert_eq!(sessions, ["henrik-mbp/cc-2"]);
    assert_eq!(person.no_sessions, None);

    let Some(Context::Person { person: andre }) = scene.context("andre", utc()) else {
        panic!("andre is a person");
    };
    assert!(andre.sessions.is_empty());
    assert_eq!(
        andre.no_sessions.as_deref(),
        Some("No sessions at a desk now")
    );
    assert!(scene.context("nobody", utc()).is_none());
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
