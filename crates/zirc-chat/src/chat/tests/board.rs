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
fn the_health_column_has_a_row_for_the_server_the_questions_and_who_works() {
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
    // No overlap row: no app shows overlaps (the user's choice, 3 Dec 2026: "Drop the row").
    assert_eq!(rows[2].0, "Working");
    assert_eq!(rows.len(), 3);
}

#[test]
fn a_badges_strip_takes_its_desks_colour() {
    let office = office().office(utc());
    let tones: Vec<(&str, &str)> = office
        .coworkers
        .iter()
        .map(|c| (c.nick.as_str(), c.tone.as_str()))
        .collect();
    // John sits at his desk, idle: green, as a seated desk's watch runs (the user, 2 Dec
    // 2026); Julien's desk is empty: muted.
    assert_eq!(tones, [("john", "ok"), ("julien", "muted")]);
}

/// A seated desk's badge dot is its row's green, idle as working (the user, 3 Dec 2026: "the
/// presence indicator here should be green when at desk, and idle"), whether the core made its
/// card or a page draws it from the desk's state alone (zirc.dev before its connection answers).
#[test]
fn a_seated_idle_desks_dot_is_its_rows_green() {
    use crate::chat::{DeskState, RowPresence};
    let office = office().office(utc());
    let john = office.coworkers.iter().find(|c| c.nick == "john").unwrap();
    assert_eq!(john.desk, DeskState::Idle);
    assert_eq!(
        (john.mark.as_str(), john.mark_ring),
        (RowPresence::Here.tone(), false)
    );
    for seated in [DeskState::Idle, DeskState::Working] {
        assert_eq!(seated.presence(), RowPresence::Here);
    }
    assert_eq!(DeskState::Empty.presence(), RowPresence::Offline);
}
