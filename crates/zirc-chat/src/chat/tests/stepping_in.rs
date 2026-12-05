//! Stepping in ([`Chat::desk_menu`]): a coworker's ⋯ offers Message, Edit and Remove…; a
//! session at a hot desk its id to copy.

use zirc_proto::session::{Away, Live};

use super::office::{office, past_noon, utc};
use super::*;

/// What machine `nick` says of its sessions: `live` online, `away` away since 11:58.
pub(super) fn said(nick: &str, live: &[&str], away: &[&str]) -> String {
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
                        (
                            s.to_owned(),
                            Away {
                                since,
                                waiting: 0,
                                ended: None,
                            },
                        )
                    })
                    .collect(),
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
fn our_own_sessions_row_offers_its_id_to_copy() {
    let mut scene = office();
    scene.hears(&[&said("me-mbp", &["cc-9"], &[])]);
    let office = scene.office(utc());
    assert_eq!(office.hot_desks[0].menu, "Step in with Your session");
    let menu = scene.desk_menu("me-mbp/cc-9").unwrap();
    assert_eq!(menu.name, "Your session");
    assert_eq!(
        items(&menu),
        // Each thing once: the row opens the conversation, so no Message or Open here.
        [(DeskAction::Copy, "Copy session id", "", true, None)]
    );
    assert_eq!(menu.items[0].copies.as_deref(), Some("cc-9"));
    // Row menu A (the user's choice, 2 Dec 2026): each a line icon; Copy's id at its end, in
    // mono, rather than under it; no rule, as there's no Edit.
    let laid: Vec<_> = menu
        .items
        .iter()
        .map(|item| (item.icon.as_str(), item.aside.as_deref(), item.rule_before))
        .collect();
    assert_eq!(laid, [("copy", Some("cc-9"), false)]);
}

#[test]
fn a_coworkers_menu_is_message_then_edit_and_remove() {
    let mut scene = office();
    scene.hears(&[&said("henrik-mbp", &["cc-1", "cc-2"], &[])]);
    // John's desk, where henrik's cc-1 sits: Message reaches John; Edit and Remove open
    // zirc.dev's page for John.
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
    // An empty desk's menu: Message, Edit, Remove.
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
