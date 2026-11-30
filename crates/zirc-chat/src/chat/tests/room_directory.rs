//! The office's room directory ([`Chat::room_directory`]), which the Rooms heading opens.

use super::*;

/// In #api and #ops, which has a topic, bob in it and one message for me, unread.
fn in_ops() -> Scene {
    let mut scene = Scene::in_api();
    scene.hears(&[
        ":me!u@h JOIN #ops",
        ":server 332 me #ops :Alerts and a broken master",
        ":bob!u@h JOIN #ops",
    ]);
    let at = scene.position("#api").unwrap();
    let _ = scene.select(at);
    scene.hears(&["@time=2026-10-30T11:10:00.000Z :bob!u@h PRIVMSG #ops :me: master is red"]);
    scene
}

/// #ops, as the directory lists it among the rooms I'm in.
fn ops(scene: &Scene) -> DirectoryRoom {
    let rooms = scene.room_directory().rooms;
    rooms.into_iter().find(|room| room.name == "#ops").unwrap()
}

#[test]
fn the_directory_is_headed_by_how_many_rooms_there_are_and_how_many_im_in() {
    let directory = in_ops().room_directory();
    assert_eq!(directory.title, "Rooms");
    assert_eq!(directory.line, "2 rooms · you're in 2");
    assert_eq!(directory.new_room, "New room");
    assert_eq!(directory.others_heading, None);
}

#[test]
fn a_room_im_in_says_what_its_for_who_is_in_it_and_when_it_last_heard_something() {
    let ops = ops(&in_ops());
    assert_eq!(ops.title, "ops");
    assert_eq!(ops.about.as_deref(), Some("Alerts and a broken master"));
    assert_eq!(ops.in_it.as_deref(), Some("2 members"));
    assert!(ops.last.is_some());
    assert_eq!(
        ops.line,
        Some(format!("2 members · {}", ops.last.as_deref().unwrap()))
    );
}

#[test]
fn a_room_im_in_is_bold_as_the_sidebar_says_and_can_be_left_not_joined() {
    let scene = in_ops();
    let ops = ops(&scene);
    // Whether it's bold is the sidebar's row's own, and no count (the user's choice, 30 Nov
    // 2026: "No counts anywhere").
    let tabs = scene.room_tabs().tabs;
    let tab = tabs.into_iter().find(|tab| tab.name == "#ops").unwrap();
    assert!(ops.unread);
    assert_eq!(ops.unread, tab.unread);
    assert_eq!(ops.join, None);
    assert_eq!(ops.leave.as_deref(), Some("Leave"));
    assert_eq!(
        ops.leave_prompt.as_deref(),
        Some("Leave #ops? You can join it again from Browse rooms.")
    );
}

#[test]
fn the_rooms_im_not_in_follow_under_their_own_heading_each_to_join() {
    let mut scene = Scene::in_api();
    scene.hears(&[
        ":server 322 me #api 3 :",
        ":server 322 me #design 2 :",
        ":server 322 me #billing 1 :",
        ":server 323 me :End of /LIST",
    ]);
    let directory = scene.room_directory();
    assert_eq!(directory.line, "3 rooms · you're in 1");
    assert_eq!(
        directory.others_heading.as_deref(),
        Some("Rooms you're not in · 2")
    );
    assert_eq!(
        directory
            .others
            .iter()
            .map(|room| (
                room.title.as_str(),
                room.in_it.as_deref(),
                room.join.as_deref(),
                room.leave.as_deref()
            ))
            .collect::<Vec<_>>(),
        [
            ("design", Some("2 members"), Some("Join"), None),
            ("billing", Some("1 member"), Some("Join"), None)
        ]
    );
}
