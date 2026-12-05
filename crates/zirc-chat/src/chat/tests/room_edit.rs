//! A room opened from the Rooms page to change it ([`Chat::room_edit`]), and what's asked
//! before one is deleted ([`Chat::room_delete`]).

use super::*;
use zirc_proto::rooms::Figures;

/// In #api and #support, which has a topic; `role` is mine in the organisation.
fn in_support(role: &str) -> Scene {
    let mut scene = Scene::in_api();
    scene.set_role(role);
    scene.hears(&[
        ":me!u@h JOIN #support",
        ":server 332 me #support :Questions from people trying zirc",
        ":me!u@h JOIN #agents",
        ":server 322 me #flakes 2 :Tests that fail some of the time",
        ":server 323 me :End of /LIST",
    ]);
    scene
}

#[test]
fn a_member_changes_a_rooms_description_and_leaves_it_and_nothing_else() {
    let scene = in_support("member");
    let edit = scene.room_edit("#support").unwrap();
    assert_eq!(
        (edit.name.as_str(), edit.title.as_str()),
        ("#support", "support")
    );
    assert_eq!(edit.name_label, "Name");
    assert_eq!(edit.name_fixed, None);
    assert_eq!(edit.about_label, "Description");
    assert_eq!(edit.about, "Questions from people trying zirc");
    assert_eq!(
        edit.about_hint,
        "Shown under its name here and atop the room. Anyone in it can change it."
    );
    assert!(edit.describes);
    assert_eq!(edit.leave.as_deref(), Some("Leave"));
    assert_eq!(edit.leave_prompt, Some(scene.leave_prompt("#support")));
    assert_eq!(edit.delete, None);
    assert_eq!(
        (edit.save.as_str(), edit.cancel.as_str()),
        ("Save", "Cancel")
    );
    assert_eq!(scene.room_delete("#support"), None);
}

#[test]
fn an_owner_may_delete_a_room() {
    let scene = in_support("owner");
    let edit = scene.room_edit("#support").unwrap();
    assert_eq!(edit.delete.as_deref(), Some("Delete…"));
    // An admin is no owner.
    assert_eq!(
        in_support("admin").room_edit("#support").unwrap().delete,
        None
    );
}

#[test]
fn zircs_own_rooms_keep_their_name_and_only_take_a_description_and_leave() {
    let scene = in_support("owner");
    let edit = scene.room_edit("#agents").unwrap();
    assert_eq!(
        edit.name_fixed.as_deref(),
        Some("Zirc's room: its name is fixed")
    );
    assert!(edit.describes);
    assert_eq!(edit.leave.as_deref(), Some("Leave"));
    assert_eq!(edit.delete, None);
    assert_eq!(scene.room_delete("#agents"), None);
}

#[test]
fn a_room_im_not_in_shows_what_the_server_listed_and_offers_no_description_or_leave() {
    let scene = in_support("owner");
    let edit = scene.room_edit("#flakes").unwrap();
    assert_eq!(edit.about, "Tests that fail some of the time");
    assert!(!edit.describes);
    assert_eq!((edit.leave, edit.leave_prompt), (None, None));
    // An owner may still delete it.
    assert_eq!(edit.delete.as_deref(), Some("Delete…"));
}

#[test]
fn only_the_offices_rooms_open_to_be_changed() {
    let mut scene = in_support("owner");
    scene.hears(&[
        ":me-mbp!u@machine/me JOIN #support",
        ":me!u@h JOIN #me-mbp/cc-1",
    ]);
    for name in ["bob", "#me-mbp/cc-1", "#dm-abcdefghij"] {
        assert_eq!(scene.room_edit(name), None, "{name}");
    }
}

#[test]
fn deleting_a_room_asks_first_saying_what_goes_and_wants_its_name_typed() {
    let mut scene = in_support("owner");
    // Before the server has said how much was said in it.
    let ask = scene.room_delete("#support").unwrap();
    assert_eq!(
        ask.lines[0],
        "Everything said in it, and the files shared in it"
    );
    let at = |day: &str| {
        chrono::DateTime::parse_from_rfc3339(&format!("{day}T12:00:00Z"))
            .unwrap()
            .timestamp()
    };
    scene.learn_room(Figures {
        name: "#support".to_owned(),
        messages: 214,
        first: Some(at("2026-10-12")),
        last: Some(at("2026-10-29")),
    });
    let ask = scene.room_delete("#support").unwrap();
    assert_eq!(ask.ask, "Delete #support and everything said in it?");
    assert_eq!(
        ask.lines,
        [
            "214 messages, 12 Oct – 29 Oct, and the files shared in them",
            "For everyone: nobody can open it, and its name can't be used again",
            "Sessions told to watch it stop hearing it",
        ]
    );
    assert_eq!(
        ask.undone,
        "This can't be undone. The server's daily snapshots keep a copy for 7 days, then it's gone."
    );
    assert_eq!(ask.type_hint, "Type support to delete it");
    assert_eq!(
        (ask.button.as_str(), ask.cancel.as_str()),
        ("Delete room and history", "Cancel")
    );
    for typed in ["support", " Support ", "#support"] {
        assert!(ask.typed(typed), "{typed:?}");
    }
    for typed in ["", "suppor", "support-2", "#"] {
        assert!(!ask.typed(typed), "{typed:?}");
    }
}

#[test]
fn the_delete_prompt_counts_one_message_one_day_and_none() {
    let mut scene = in_support("owner");
    let at = chrono::DateTime::parse_from_rfc3339("2026-10-12T12:00:00Z")
        .unwrap()
        .timestamp();
    let mut figures = Figures {
        name: "#support".to_owned(),
        messages: 1,
        first: Some(at),
        last: Some(at),
    };
    scene.learn_room(figures.clone());
    assert_eq!(
        scene.room_delete("#support").unwrap().lines[0],
        "1 message, 12 Oct, and the files shared in them"
    );
    figures.messages = 0;
    (figures.first, figures.last) = (None, None);
    scene.learn_room(figures);
    assert_eq!(
        scene.room_delete("#support").unwrap().lines[0],
        "Nothing was said in it"
    );
}

#[test]
fn saving_a_description_sets_the_rooms_topic_only_when_it_changed() {
    let mut scene = in_support("member");
    assert_eq!(
        scene.describe_room("#support", " Questions from people trying zirc "),
        Vec::<Line>::new()
    );
    assert_eq!(
        scene.describe_room("#support", "Help with zirc"),
        [Line::new("TOPIC", ["#support", "Help with zirc"])]
    );
    // None at all clears it; a room I'm not in is not mine to describe.
    assert_eq!(
        scene.describe_room("#support", ""),
        [Line::new("TOPIC", ["#support", ""])]
    );
    assert_eq!(scene.describe_room("#flakes", "Flaky"), Vec::<Line>::new());
}

#[test]
fn a_deleted_room_is_gone_from_every_list_at_once() {
    let mut scene = in_support("owner");
    let listed = |scene: &Scene| -> Vec<String> {
        let directory = scene.room_directory();
        directory
            .rooms
            .iter()
            .chain(&directory.others)
            .chain(&directory.quiet)
            .map(|room| room.name.clone())
            .collect()
    };
    assert!(listed(&scene).contains(&"#support".to_owned()));
    assert!(listed(&scene).contains(&"#flakes".to_owned()));
    scene.room_deleted("#support");
    scene.room_deleted("#flakes");
    let after = listed(&scene);
    assert!(!after.contains(&"#support".to_owned()), "{after:?}");
    assert!(!after.contains(&"#flakes".to_owned()), "{after:?}");
    assert!(scene.conversation("#support").is_none());
}
