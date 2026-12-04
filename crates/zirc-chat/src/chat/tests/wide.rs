//! The sidebar at desktop width ([`Chat::wide_sidebar`]), the Mac's and the web chat's.

use super::office::{office, utc};
use super::*;

#[test]
fn the_wide_sidebar_is_the_office_and_activity_then_rooms_people_and_coworkers() {
    let scene = office();
    let office = scene.office(utc());
    let wide = scene.wide_sidebar(&office);
    // The places atop it, the Office counting what works, as its header does.
    assert_eq!(
        wide.places
            .iter()
            .map(|place| (place.kind, place.title.as_str()))
            .collect::<Vec<_>>(),
        [
            (PlaceKind::Office, "Office"),
            (PlaceKind::Activity, "Activity")
        ]
    );
    assert_eq!(wide.places[0].count, office.working);
    // The rooms, then the phones' Messages page: people, then coworkers (board 4, the user's
    // choice, 28 Nov 2026).
    assert_eq!(
        wide.rooms,
        scene.sidebar_list(&ListOptions {
            tab: Some(SidebarSection::Channels)
        })
    );
    assert_eq!(wide.messages, scene.messages_page());
}

/// `level` said of `name` in `#ops` by CI, as `zirc state set` says it.
fn state_said(name: &str, level: zirc_proto::state::Level) -> String {
    let state = zirc_proto::state::State {
        repo: "#api".into(),
        name: name.into(),
        level,
        why: None,
        owner: None,
        link: None,
        until: None,
    };
    let message = Message::new(zirc_proto::NO_SESSION, state.event());
    super::line_from("zirc-ci", "#ops", &message).to_string()
}

#[test]
fn the_health_chip_names_what_it_checked_or_what_needs_a_look() {
    use zirc_proto::state::Level;
    let mut scene = office();
    scene.hears(&[":me!u@h JOIN #ops"]);
    // Nothing said yet: the server alone, fine while connected.
    let health = scene.office_health(&scene.office(utc()));
    assert_eq!(health.tone, HealthTone::Fine);
    assert_eq!(health.line, "All fine · server");
    assert_eq!(health.opens, "#ops");
    // master broke, then is fine again: the newest of each name counts.
    scene.hears(&[&state_said("master", Level::Broken)]);
    let health = scene.office_health(&scene.office(utc()));
    assert_eq!(health.tone, HealthTone::Broken);
    assert_eq!(health.line, "Needs a look · default branch");
    assert_eq!(health.short, health.line);
    scene.hears(&[&state_said("master", Level::Ok)]);
    let health = scene.office_health(&scene.office(utc()));
    assert_eq!(health.tone, HealthTone::Fine);
    assert_eq!(health.line, "All fine · default branch, server");
    assert_eq!(health.short, "All fine");
}

#[test]
fn the_health_chip_names_whats_broken_before_what_warns() {
    use zirc_proto::state::Level;
    let mut scene = office();
    scene.hears(&[
        ":me!u@h JOIN #ops",
        &state_said("e2e", Level::Warning),
        &state_said("landings", Level::Broken),
    ]);
    let health = scene.office_health(&scene.office(utc()));
    assert_eq!(health.tone, HealthTone::Broken);
    assert_eq!(health.line, "Needs a look · landings, e2e");
}

#[test]
fn the_wide_sidebar_lists_eight_hot_desks_and_folds_the_rest() {
    let mut scene = office();
    scene.hears(&[&super::office::live_away(
        "henrik-mbp",
        &[
            "cc-1", "cc-2", "cc-3", "cc-4", "cc-5", "cc-6", "cc-7", "cc-9", "cc-a",
        ],
        &[("cc-8", -180)],
    )]);
    let office = scene.office(utc());
    let wide = scene.wide_sidebar(&office);
    // cc-1 sits at John's desk: eight hot desks working, listed as the office picks them.
    assert_eq!(wide.hot_desks_heading, "Agents · 8 working");
    assert_eq!(wide.hot_desks, office.hot_desks_shown);
    assert_eq!(wide.hot_desks.len(), SIDEBAR_HOT_DESKS);
    assert_eq!(wide.hot_desks_more.as_deref(), Some("+ 1 more"));
    assert_eq!(wide.hot_desks_rest.len(), 1);
    assert_eq!(wide.activity.heading, "Activity");
    assert_eq!(wide.activity.title, "What changed for you");
    assert_eq!(wide.activity.count, None);
    assert!(!wide.activity.unread);
    // With no more than eight, nothing folds.
    let mut scene = super::office::office();
    scene.hears(&[&super::office::live_away("henrik-mbp", &["cc-2"], &[])]);
    let office = scene.office(utc());
    assert_eq!(scene.wide_sidebar(&office).hot_desks_more, None);
}

/// The bell says something waits by a plain dot and a word, never how many (the user's
/// choice, 1 Dec 2026, as office tiles and rows).
#[test]
fn the_bell_says_unread_never_how_many() {
    let bell = ActivityLink::of(4);
    assert!(bell.unread);
    assert!(!bell.label.contains('4'), "{}", bell.label);
    assert!(bell.label.starts_with(&bell.title));
    let quiet = ActivityLink::of(0);
    assert!(!quiet.unread);
    assert_eq!(quiet.label, quiet.title);
}
