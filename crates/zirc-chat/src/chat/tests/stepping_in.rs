//! Stepping in ([`Chat::desk_menu`]): a working Office row's ⋯ offers Message, Pause (Resume
//! while paused) to its own person, and Open; a paused session's row says so.

use std::collections::BTreeMap;

use zirc_proto::session::{Away, Live};

use super::office::{office, past_noon, utc};
use super::*;

/// What machine `nick` says of its sessions: `live` online, `away` away since 11:58, and
/// `paused` paused.
pub(super) fn said(nick: &str, live: &[&str], away: &[&str], paused: &[&str]) -> String {
    let message = Message {
        level: Some(zirc_proto::Level::Debug),
        ..Message::new(
            zirc_proto::NO_SESSION,
            Live {
                sessions: live.iter().map(|&s| s.to_owned()).collect(),
                away: away
                    .iter()
                    .map(|&s| {
                        let since = past_noon(-2);
                        (s.to_owned(), Away { since, waiting: 0 })
                    })
                    .collect(),
                paused: paused
                    .iter()
                    .map(|&s| (s.to_owned(), past_noon(-1)))
                    .collect::<BTreeMap<_, _>>(),
                ..Default::default()
            }
            .event(),
        )
    };
    zirc(nick, &message)
}

/// Each item of `menu`: what it does, its words, the line under them, whether it can be
/// pressed and what it opens.
fn items(menu: &DeskMenu) -> Vec<(DeskAction, &str, &str, bool, Option<&str>)> {
    menu.items
        .iter()
        .map(|item| {
            (
                item.action,
                item.title.as_str(),
                item.under.as_str(),
                item.enabled,
                item.opens.as_deref(),
            )
        })
        .collect()
}

#[test]
fn our_own_sessions_row_offers_pause_and_its_id_to_copy() {
    let mut scene = office();
    scene.hears(&[&said("me-mbp", &["cc-9"], &[], &[])]);
    let office = scene.office(utc());
    assert_eq!(office.hot_desks[0].menu, "Step in with Your session");
    let menu = scene.desk_menu("me-mbp/cc-9").unwrap();
    assert_eq!(menu.name, "Your session");
    assert_eq!(
        items(&menu),
        // Each thing once: the row opens the conversation, so no Message or Open here.
        [
            (
                DeskAction::Pause,
                "Pause",
                "Stops at a safe point and waits for you",
                true,
                None
            ),
            (DeskAction::Copy, "Copy session id", "", true, None),
        ]
    );
    assert_eq!(menu.items[1].copies.as_deref(), Some("cc-9"));
    // Row menu A (the user's choice, 2 Dec 2026): each a line icon; Copy's id at its end, in
    // mono, rather than under it; no rule, as there's no Edit.
    let laid: Vec<_> = menu
        .items
        .iter()
        .map(|item| (item.icon.as_str(), item.aside.as_deref(), item.rule_before))
        .collect();
    assert_eq!(
        laid,
        [("pause", None, false), ("copy", Some("cc-9"), false)]
    );

    // Pause is one line to its machine, which only its owner's zircd takes.
    let lines: Vec<String> = scene
        .pause_desk("me-mbp/cc-9", true)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(lines.len(), 1);
    let body = lines[0].strip_prefix("PRIVMSG me-mbp :").unwrap();
    let message = zirc_proto::decode(body).unwrap().unwrap();
    assert_eq!(
        zirc_proto::pause::Pause::of(&message.event),
        Some(zirc_proto::pause::Pause {
            session: "cc-9".into(),
            paused: true,
        })
    );
    assert_eq!(message.level, Some(zirc_proto::Level::Debug));
}

#[test]
fn pause_is_greyed_while_no_watch_is_open() {
    let mut scene = office();
    scene.hears(&[&said("me-mbp", &[], &["cc-9"], &[])]);
    let menu = scene.desk_menu("me-mbp/cc-9").unwrap();
    assert_eq!(
        items(&menu)[0],
        (
            DeskAction::Pause,
            "Pause",
            "Not watching zirc now, so it can't hear a pause",
            false,
            None
        )
    );
}

#[test]
fn someone_elses_session_offers_no_pause() {
    let mut scene = office();
    scene.hears(&[&said("henrik-mbp", &["cc-1", "cc-2"], &[], &[])]);
    // John's desk, where henrik's cc-1 sits: Message reaches John; nothing to pause; Edit and
    // Remove open zirc.dev's page for John.
    let john = scene.desk_menu("john").unwrap();
    assert_eq!(
        (john.name.as_str(), john.under.as_str()),
        ("John", "Henrik's Claude Code")
    );
    // A rule above Edit alone, so Edit and Remove… stand apart from Message.
    let rules: Vec<_> = john
        .items
        .iter()
        .map(|item| (item.icon.as_str(), item.rule_before))
        .collect();
    assert_eq!(
        rules,
        [("message", false), ("edit", true), ("remove", false)]
    );
    assert_eq!(
        items(&john)
            .iter()
            .map(|(action, _, _, _, opens)| (*action, *opens))
            .collect::<Vec<_>>(),
        [
            (DeskAction::Message, Some("john")),
            (DeskAction::Edit, Some("john")),
            (DeskAction::Remove, Some("john"))
        ]
    );
    assert_eq!(
        items(&john)
            .iter()
            .map(|(_, title, _, _, _)| *title)
            .collect::<Vec<_>>(),
        ["Message John", "Edit", "Remove…"]
    );
    assert!(scene.pause_desk("john", true).is_empty());
    assert!(scene.pause_desk("henrik-mbp/cc-2", true).is_empty());
    // An empty desk's menu: Message, Edit, Remove, nothing to pause.
    let julien = scene.desk_menu("julien").unwrap();
    assert_eq!(
        items(&julien)
            .iter()
            .map(|(action, _, _, _, _)| *action)
            .collect::<Vec<_>>(),
        [DeskAction::Message, DeskAction::Edit, DeskAction::Remove]
    );
    let office = scene.office(utc());
    assert_eq!(
        office.coworkers[0].menu.as_deref(),
        Some("Step in with John")
    );
    assert!(office.coworkers[1].menu.is_some());
}

#[test]
fn a_paused_sessions_row_says_who_paused_it_and_offers_resume() {
    let mut scene = office();
    scene.hears(&[
        &said("me-mbp", &["cc-9"], &[], &["cc-9"]),
        &said("henrik-mbp", &["cc-1"], &[], &["cc-1"]),
    ]);
    let office = scene.office(utc());
    let ours = office
        .hot_desks
        .iter()
        .find(|desk| desk.conversation == "me-mbp/cc-9")
        .unwrap();
    assert_eq!(ours.doing.as_deref(), Some("Paused by you"));
    assert_eq!(
        (office.coworkers[0].state.as_str(), office.coworkers[0].desk),
        ("Paused by henrik", DeskState::Paused)
    );
    let menu = scene.desk_menu("me-mbp/cc-9").unwrap();
    assert_eq!(
        (menu.doing.as_str(), menu.desk),
        ("Paused by you", DeskState::Paused)
    );
    assert_eq!(
        items(&menu)[0],
        (
            DeskAction::Resume,
            "Resume",
            "Carries on where it stopped",
            true,
            None
        )
    );
}

/// A session that asked the person heads its menu in the asking tone, as its row is drawn,
/// never green beside an amber row (the design review, 2 Dec 2026).
#[test]
fn an_asking_sessions_menu_is_headed_in_the_asking_tone() {
    let scene = super::office::tls_asks();
    let menu = scene.desk_menu("me-mbp/cc-9").unwrap();
    assert_eq!(
        (menu.desk, menu.tone.as_str()),
        (DeskState::Asked, "warning")
    );
}
