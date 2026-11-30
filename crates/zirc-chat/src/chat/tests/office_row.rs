//! One row for a coworker and a hot desk alike ([`OfficeRow`], layout C, the user's choice of
//! 30 Nov 2026): its dot (here, away, offline, asked) and line two, `14m · what it last did`.

use chrono::Duration;

use super::office::{office, utc};
use super::stepping_in::said;
use super::*;

#[test]
fn a_session_is_here_while_watching_or_lately_active_then_away_then_offline() {
    let now = noon();
    let away = Listening::Away {
        since: now - Duration::minutes(30),
        waiting: 0,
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
fn hot_desks_and_coworkers_carry_the_same_row() {
    let mut scene = office();
    scene.hears(&[
        &said("me-mbp", &["cc-9"], &[], &[]),
        &said("henrik-mbp", &[], &["cc-7"], &[]),
    ]);
    let office = scene.office(utc());
    let desk = |key: &str| {
        office
            .hot_desks
            .iter()
            .chain(&office.hot_desks_folded)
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
    // Nothing said yet: line two says whose it is, never nothing.
    let whose = office
        .hot_desks
        .iter()
        .chain(&office.hot_desks_folded)
        .find(|desk| desk.conversation == "henrik-mbp/cc-7")
        .unwrap()
        .whose
        .clone();
    assert_eq!(away.words, whose);
    assert!(!away.words.is_empty());
    // A coworker's row says its desk's line as line two, its dot from the session at its desk.
    for card in &office.coworkers {
        assert_eq!(card.row.words, card.state, "{}", card.nick);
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
