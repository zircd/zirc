//! The Office as a badge board, a phone's bar and its Chats tab ([`Chat::bar`],
//! [`Chat::chats_page`]), and the wide screens' health column ([`OfficeHealth::rows`]).

use super::office::{office, tls_asks, utc};
use super::*;

#[test]
fn a_phones_bar_is_office_chats_activity_and_you() {
    let scene = office();
    let office = scene.office(utc());
    let bar = scene.bar(&office, &scene.chats_page());
    let tabs: Vec<(BarTab, &str)> = bar.iter().map(|i| (i.tab, i.title.as_str())).collect();
    assert_eq!(
        tabs,
        [
            (BarTab::Office, "Office"),
            (BarTab::Chats, "Chats"),
            (BarTab::Activity, "Activity"),
            (BarTab::You, "You")
        ]
    );
}

#[test]
fn chats_counts_its_rooms_and_the_office_counts_the_questions_waiting() {
    let mut scene = tls_asks();
    scene.hears(&[":bob!u@h PRIVMSG me :lunch?"]);
    let office = scene.office(utc());
    let chats = scene.chats_page();
    // bob's message is the Chats tab's; tls-rotation's question is the Office's.
    assert!(chats.people.iter().any(|row| row.name == "bob"));
    let bar = scene.bar(&office, &chats);
    assert_eq!(bar[1].badge_label.as_deref(), Some("1"));
    assert!(bar[0].badge >= 1, "{:?}", bar[0]);
    assert_eq!(bar[3].badge_label, None);
}

#[test]
fn the_chats_tab_is_the_rooms_then_the_people() {
    let scene = office();
    let chats = scene.chats_page();
    let wide = scene.wide_sidebar(&scene.office(utc()));
    assert_eq!(chats, ChatsPage::of(&wide));
    assert_eq!(chats.people_heading, "People");
}

#[test]
fn the_health_column_has_a_row_for_the_server_the_questions_the_overlaps_and_who_works() {
    let scene = tls_asks();
    let office = scene.office(utc());
    let health = scene.office_health(&office);
    assert_eq!(health.heading, "How your office stands");
    let rows: Vec<(&str, &str, HealthTone)> = health
        .rows
        .iter()
        .map(|r| (r.label.as_str(), r.text.as_str(), r.tone))
        .collect();
    assert_eq!(rows[0], ("Office server", "Open", HealthTone::Fine));
    assert_eq!(
        rows[1],
        ("Waiting for you", "1 question", HealthTone::Warning)
    );
    assert_eq!(rows[2], ("Overlaps", "None", HealthTone::Fine));
    assert_eq!(rows[3].0, "Working");
}

#[test]
fn a_badges_strip_takes_its_desks_colour() {
    let office = office().office(utc());
    let tones: Vec<(&str, &str)> = office
        .coworkers
        .iter()
        .map(|c| (c.nick.as_str(), c.tone.as_str()))
        .collect();
    // John sits at his desk, idle; Julien's desk is empty: both muted, as only a question
    // draws attention (the user's revision, 30 Nov 2026).
    assert_eq!(tones, [("john", "muted"), ("julien", "muted")]);
}
