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
    assert_eq!(directory.yours_heading, "Your rooms");
    assert_eq!(directory.others_heading, None);
    // Three columns and no Unread: a bold name says it (the user's choice, 5 Dec 2026).
    assert_eq!(
        (
            directory.room_heading.as_str(),
            directory.in_it_heading.as_str(),
            directory.last_heading.as_str()
        ),
        ("Room", "In it", "Last")
    );
    assert_eq!(directory.quiet_heading, None);
    assert!(directory.quiet.is_empty());
    assert_eq!(directory.sessions_note, None);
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
        ":server 322 me #design 2 :Mocks and reviews",
        ":server 322 me #billing 1 :",
        ":server 323 me :End of /LIST",
    ]);
    let directory = scene.room_directory();
    assert_eq!(directory.line, "3 rooms · you're in 1");
    assert_eq!(directory.others_heading.as_deref(), Some("Other rooms · 2"));
    // What each is for, as the server listed it; none where it says nothing.
    assert_eq!(
        directory
            .others
            .iter()
            .map(|room| room.about.as_deref())
            .collect::<Vec<_>>(),
        [Some("Mocks and reviews"), None]
    );
    assert_eq!(directory.no_description, "No description");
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

#[test]
fn zircs_own_rooms_are_tagged_and_no_other() {
    let mut scene = in_ops();
    scene.hears(&[
        ":me!u@h JOIN #agents",
        ":server 322 me #decisions 1 :",
        ":server 322 me #design 2 :",
        ":server 323 me :End of /LIST",
    ]);
    let directory = scene.room_directory();
    let tagged: Vec<(&str, Option<&str>)> = directory
        .rooms
        .iter()
        .chain(&directory.others)
        .map(|room| (room.name.as_str(), room.zircs.as_deref()))
        .collect();
    for (name, tag) in tagged {
        assert_eq!(
            tag,
            zirc_proto::own_room(name).then_some("Zirc's"),
            "{name}"
        );
    }
    assert!(zirc_proto::own_room("#agents") && zirc_proto::own_room("#OPS"));
    assert!(!zirc_proto::own_room("#api"));
}

#[test]
fn rooms_nothing_was_said_in_for_thirty_days_fold_under_their_own_heading() {
    let mut scene = in_ops();
    let older: Vec<String> = ["#old-a", "#old-b", "#old-c"]
        .iter()
        .flat_map(|room| {
            [
                format!(":me!u@h JOIN {room}"),
                format!("@time=2026-09-01T11:00:00.000Z :bob!u@h PRIVMSG {room} :long ago"),
            ]
        })
        .collect();
    scene.hears(&older.iter().map(String::as_str).collect::<Vec<_>>());
    scene.hears(&[
        ":me!u@h JOIN #old",
        "@time=2026-09-29T11:00:00.000Z :bob!u@h PRIVMSG #old :the last word here",
        ":me!u@h JOIN #recent",
        "@time=2026-10-01T11:00:00.000Z :bob!u@h PRIVMSG #recent :twenty-nine days ago",
        ":me!u@h JOIN #new",
        // One of Zirc's own never folds, however long ago it heard anything.
        ":me!u@h JOIN #decisions",
        "@time=2026-08-01T11:00:00.000Z :bob!u@h PRIVMSG #decisions :an old question",
    ]);
    let directory = scene.room_directory();
    let names = |rooms: &[DirectoryRoom]| -> Vec<String> {
        rooms.iter().map(|room| room.name.clone()).collect()
    };
    let mut quiet = names(&directory.quiet);
    quiet.sort();
    assert_eq!(quiet, ["#old", "#old-a", "#old-b", "#old-c"]);
    assert_eq!(
        directory.quiet_heading.as_deref(),
        Some("Quiet for 30 days · 4")
    );
    // It's still the person's to leave, and counted beside the title as any room is.
    assert_eq!(directory.quiet[0].leave.as_deref(), Some("Leave"));
    let yours = names(&directory.rooms);
    assert!(!yours.contains(&"#old".to_owned()));
    for kept in ["#recent", "#new", "#decisions"] {
        assert!(yours.contains(&kept.to_owned()), "{kept} in {yours:?}");
    }
    assert_eq!(
        directory.line,
        format!("{0} rooms · you're in {0}", yours.len() + 4)
    );
}

#[test]
fn too_few_quiet_rooms_to_fold_are_listed_where_they_would_be() {
    // The user's rule, 5 Dec 2026: "never hide fewer than 4 items".
    let mut scene = in_ops();
    scene.hears(&[
        ":me!u@h JOIN #old",
        "@time=2026-09-29T11:00:00.000Z :bob!u@h PRIVMSG #old :the last word here",
    ]);
    let directory = scene.room_directory();
    assert!(directory.quiet.is_empty());
    assert_eq!(directory.quiet_heading, None);
    assert!(directory.rooms.iter().any(|room| room.name == "#old"));
}

#[test]
fn a_sessions_own_room_is_left_out_and_the_page_says_where_it_is() {
    let mut scene = in_ops();
    scene.hears(&[
        ":me-mbp!u@machine/me JOIN #ops",
        ":me!u@h JOIN #me-mbp/cc-1",
        ":server 322 me #me-mbp/cc-2 1 :",
        ":server 322 me #api/design 1 :",
        ":server 323 me :End of /LIST",
    ]);
    assert!(scene.is_session_room("#me-mbp/cc-1"));
    assert!(!scene.is_session_room("#api/design"));
    assert!(!scene.is_session_room("#ops"));
    let directory = scene.room_directory();
    let all: Vec<&str> = directory
        .rooms
        .iter()
        .chain(&directory.others)
        .chain(&directory.quiet)
        .map(|room| room.name.as_str())
        .collect();
    assert!(
        !all.iter().any(|name| name.starts_with("#me-mbp/")),
        "{all:?}"
    );
    assert!(all.contains(&"#api/design"), "{all:?}");
    assert_eq!(
        directory.sessions_note.as_deref(),
        Some("Session rooms are under Sessions, with the session.")
    );
}
