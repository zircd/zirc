//! The Office's rooms along its top ([`Chat::room_tabs`]), as zirc.dev's dashboard draws them.

use super::*;

#[test]
fn the_rooms_that_matter_are_tabs_agents_first_and_the_rest_are_under_all_rooms() {
    let mut scene = Scene::in_api();
    scene.hears(&[
        ":me!u@h JOIN #general",
        ":me!u@h JOIN #agents",
        ":me!u@h JOIN #web",
        ":me!u@h JOIN #ops",
    ]);
    let at = scene.position("#ops").unwrap();
    let _ = scene.select(at);
    let rooms = scene.room_tabs();
    assert_eq!(
        rooms
            .tabs
            .iter()
            .map(|tab| (tab.title.as_str(), tab.shown))
            .collect::<Vec<_>>(),
        [("# agents", false), ("# ops", true), ("# general", false)]
    );
    assert_eq!(rooms.all, "All rooms");
    assert_eq!(
        rooms
            .rest
            .iter()
            .map(|tab| tab.name.as_str())
            .collect::<Vec<_>>(),
        ["#api", "#web"]
    );
}

#[test]
fn a_room_says_what_is_new_in_it() {
    let mut scene = Scene::in_api();
    scene.hears(&[":me!u@h JOIN #agents", ":me!u@h JOIN #ops"]);
    let at = scene.position("#agents").unwrap();
    let _ = scene.select(at);
    scene.hears(&[
        "@time=2026-10-30T11:10:00.000Z :bob!u@h PRIVMSG #ops :me: master is red",
        "@time=2026-10-30T11:11:00.000Z :bob!u@h PRIVMSG #ops :me: looking",
    ]);
    let ops = scene
        .room_tabs()
        .tabs
        .into_iter()
        .find(|tab| tab.name == "#ops")
        .unwrap();
    // Bold, and no count (the user's choice, 30 Nov 2026: "No counts anywhere").
    assert!(ops.unread);
}
