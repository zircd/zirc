//! What a person types in `#ops` shows: the room shows info and above until its reader picks
//! otherwise, as every room does. It showed warnings and above until 29 Nov 2026, which hid a
//! person's plain line, info, even from its writer.

use super::*;

/// In `#ops` with bob, #api shown.
fn in_ops() -> Scene {
    let mut scene = Scene::in_api();
    scene.hears(&[":me!u@h JOIN #ops", ":bob!u@h JOIN #ops"]);
    let at = scene.position("#api").unwrap();
    let _ = scene.select(at);
    scene
}

#[test]
fn a_persons_line_shows_in_ops_and_counts_as_unread() {
    let mut scene = in_ops();
    scene.hears(&["@time=2026-10-30T11:10:00.000Z :bob!u@h PRIVMSG #ops :the deploy is stuck"]);
    assert!(scene.preview("#ops").is_some());
    assert!(scene.is_unread("#ops"));
    assert!(scene.last_said("#ops").is_some());
}

#[test]
fn what_i_type_in_ops_shows_to_me() {
    let mut scene = in_ops();
    scene.hears(&["@time=2026-10-30T11:10:00.000Z :me!u@h PRIVMSG #ops :looking at the deploy"]);
    assert!(scene.preview("#ops").is_some());
}
