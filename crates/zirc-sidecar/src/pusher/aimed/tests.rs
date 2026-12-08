use super::*;
use crate::trim::testing::{add, add_direct, add_item, history};

const SECOND: i64 = 1_000_000_000;

/// What the history's rows say for `people`, as the pusher notes it while each of them, and
/// ada, has an app in front.
fn noted(path: &Path, people: &[&str]) -> Vec<Noted> {
    let mut in_front = people.to_vec();
    in_front.push("ada");
    noted_with(path, people, &in_front)
}

/// What the history's rows say for `people`, as the pusher notes it while those `in_front`
/// have an app in front of them.
fn noted_with(path: &Path, people: &[&str], in_front: &[&str]) -> Vec<Noted> {
    let connection = crate::trim::open(path).unwrap();
    let people: BTreeSet<String> = people.iter().map(|p| (*p).to_owned()).collect();
    let in_front: BTreeSet<String> = in_front.iter().map(|p| (*p).to_owned()).collect();
    kept::after(&connection, 0, None)
        .unwrap()
        .kept
        .iter()
        .flat_map(|row| {
            let answered = row
                .said
                .tags
                .get("+draft/reply")
                .and_then(|msgid| kept::by_msgid(&connection, msgid).unwrap());
            note(row, answered.as_ref(), &people, &in_front)
        })
        .collect()
}

fn zirc(event: zirc_proto::Event) -> String {
    zirc_proto::encode_up_to(&zirc_proto::Message::new("cc-1", event), 16_384).unwrap()
}

/// CI's line on landing monorepo/12, from Ada's machine, naming her: what puts a landing in
/// her Activity, never its failing alone (the user's choice, 1 Dec 2026).
fn landing(state: &str) -> String {
    zirc(zirc_proto::Event::Custom {
        kind: zirc_proto::ci::LANDING_KIND.into(),
        data: serde_json::json!({"landing": "monorepo/12", "state": state, "machine": "ada-mbp"}),
        text: format!("cc-1: monorepo/12 {state}, for ada"),
    })
}

fn summary(noted: &[Noted]) -> Vec<(&str, ActivityKind, &str, &str)> {
    noted
        .iter()
        .map(|n| {
            (
                n.account.as_str(),
                n.item.kind,
                n.item.id.as_str(),
                n.item.text.as_str(),
            )
        })
        .collect()
}

/// A history with a line of each kind, some aimed at ada, and what's noted of it for ada,
/// bob and cy.
fn each_kind() -> Vec<Noted> {
    let dir = tempfile::tempdir().unwrap();
    let path = history(dir.path());
    add(
        &path,
        "m0",
        "#api",
        SECOND,
        "ada",
        "deploying the login fix",
    );
    add(&path, "m1", "#api", 2 * SECOND, "bob", "ada: does it work?");
    add(&path, "m2", "#api", 3 * SECOND, "bob", "nothing for anyone");
    add_item(
        &path,
        "m3",
        "#api",
        4 * SECOND,
        &serde_json::json!({
            "Type": 8, "Nick": "bob!u@h", "AccountName": "bob",
            "Message": {"Message": ""}, "Tags": {"+draft/reply": "m0", "+draft/react": "👍"},
        }),
    );
    // A person's direct message is the sidebar's; a session's question to them is Activity.
    add_direct(&path, "m4", 5 * SECOND, "bob", "ada", "lunch?");
    let asked = zirc(zirc_proto::Event::Text {
        body: "Shall I land it?".into(),
    });
    add_direct(&path, "m5", 6 * SECOND, "ada-mbp", "ada", &asked);
    add(
        &path,
        "m6",
        "#agents",
        7 * SECOND,
        "zirc-ci",
        &landing("running"),
    );
    add(
        &path,
        "m7",
        "#agents",
        8 * SECOND,
        "zirc-ci",
        &landing("failed"),
    );

    noted(&path, &["ada", "bob", "cy"])
}

#[test]
fn notes_what_is_aimed_at_each_person() {
    assert_eq!(
        summary(&each_kind()),
        [
            ("ada", ActivityKind::Mention, "m1", "ada: does it work?"),
            (
                "ada",
                ActivityKind::Reaction,
                "m3",
                "deploying the login fix"
            ),
            ("ada", ActivityKind::Question, "m5", "Shall I land it?"),
            // Each of CI's lines naming her is the landing's one item, said again.
            (
                "ada",
                ActivityKind::Landing,
                "l:monorepo/12",
                "cc-1: monorepo/12 running, for ada"
            ),
            (
                "ada",
                ActivityKind::Landing,
                "l:monorepo/12",
                "cc-1: monorepo/12 failed, for ada"
            ),
        ]
    );
}

#[test]
fn a_reaction_opens_at_what_its_to_and_a_channels_needs_its_member() {
    let noted = each_kind();
    assert_eq!(noted[1].item.msgid, "m0");
    assert_eq!(noted[1].words_msgid, "m0");
    assert_eq!(noted[1].item.emoji.as_deref(), Some("👍"));
    assert_eq!(noted[0].channel.as_deref(), Some("#api"));
    assert_eq!(noted[2].channel, None);
    assert_eq!(noted[2].item.conversation, "ada-mbp");
    assert_eq!(noted[2].item.session.as_deref(), Some("cc-1"));
    assert_eq!(noted[0].item.at_ms, 2_000);
}

#[test]
fn keeps_a_week_of_items_one_a_landing_and_how_far_each_person_saw() {
    let dir = tempfile::tempdir().unwrap();
    let path = history(dir.path());
    add(&path, "m1", "#api", 2 * SECOND, "bob", "ada: does it work?");
    add(
        &path,
        "m6",
        "#agents",
        3 * SECOND,
        "zirc-ci",
        &landing("failed"),
    );
    add(
        &path,
        "m7",
        "#agents",
        4 * SECOND,
        "zirc-ci",
        &landing("failed"),
    );
    let store = super::super::store::open(&dir.path().join("zirc_push.db")).unwrap();
    for noted in noted(&path, &["ada"]) {
        keep(&store, &noted, 5_000).unwrap();
    }
    let (items, seen_ms) = said(&store, &path, "ada", 5_000).unwrap();
    let ids: Vec<(&str, &str)> = items
        .iter()
        .map(|item| (item.id.as_str(), item.msgid.as_str()))
        .collect();
    assert_eq!(ids, [("l:monorepo/12", "m7"), ("m1", "m1")]);
    assert_eq!(items[1].text, "ada: does it work?");
    assert_eq!(
        items[0].state,
        Some(zirc_proto::push::ActivityState::Failed)
    );
    assert_eq!(seen_ms, 0);

    assert_eq!(see(&store, "ada", 4_000).unwrap(), 4_000);
    assert_eq!(
        see(&store, "ada", 3_000).unwrap(),
        4_000,
        "the latest any app said"
    );
    assert_eq!(seen(&store, "bob").unwrap(), 0);

    // A week on, it's gone.
    let week = ACTIVITY_DAYS * DAY_MS;
    assert!(
        said(&store, &path, "ada", 2_000 + week + 1)
            .unwrap()
            .0
            .len()
            < 2
    );
    super::super::store::forget_account(&store, "ada").unwrap();
    assert_eq!(said(&store, &path, "ada", 5_000).unwrap(), (Vec::new(), 0));
}

#[test]
fn an_item_whose_message_is_gone_goes() {
    let dir = tempfile::tempdir().unwrap();
    let path = history(dir.path());
    add(&path, "m1", "#api", 2 * SECOND, "bob", "ada: does it work?");
    let store = super::super::store::open(&dir.path().join("zirc_push.db")).unwrap();
    let mut noted = noted(&path, &["ada"]).remove(0);
    keep(&store, &noted, 5_000).unwrap();
    noted.item.id = "m9".into();
    noted.words_msgid = "m9".into();
    keep(&store, &noted, 5_000).unwrap();
    let (items, _) = said(&store, &path, "ada", 5_000).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(
        kept_for(&store, "ada", 5_000).unwrap().len(),
        1,
        "forgotten"
    );
}

#[test]
fn keeps_the_newest_of_a_persons_items() {
    let dir = tempfile::tempdir().unwrap();
    let store = super::super::store::open(&dir.path().join("zirc_push.db")).unwrap();
    let item = |n: usize| Noted {
        account: "ada".into(),
        channel: None,
        words_msgid: format!("m{n}"),
        item: ActivityItem {
            id: format!("m{n}"),
            kind: ActivityKind::Mention,
            conversation: "#api".into(),
            from: "bob".into(),
            msgid: format!("m{n}"),
            at_ms: i64::try_from(n).unwrap(),
            text: String::new(),
            emoji: None,
            state: None,
            request: None,
            session: None,
        },
    };
    for n in 0..=ACTIVITY_MOST {
        keep(&store, &item(n), 1_000).unwrap();
    }
    let kept = kept_for(&store, "ada", 1_000).unwrap();
    assert_eq!(kept.len(), ACTIVITY_MOST);
    assert_eq!(kept[0].0.id, format!("m{ACTIVITY_MOST}"));
    assert!(kept.iter().all(|(item, _)| item.id != "m0"));
}

#[test]
fn an_item_kept_without_its_session_is_served_with_its_lines() {
    let dir = tempfile::tempdir().unwrap();
    let path = history(dir.path());
    let body = zirc(zirc_proto::Event::Text {
        body: "ada: the login page is yours?".into(),
    });
    add(&path, "m1", "#api", 2 * SECOND, "bob-mbp", &body);
    let store = super::super::store::open(&dir.path().join("zirc_push.db")).unwrap();
    for mut noted in noted(&path, &["ada"]) {
        // As a pusher before 5 Dec 2026 kept it: with no session.
        let session = noted.item.session.take();
        assert!(session.is_some(), "the line says its session");
        keep(&store, &noted, 5_000).unwrap();
    }
    let (items, _) = said(&store, &path, "ada", 5_000).unwrap();
    assert_eq!(items.len(), 1);
    assert!(items[0].session.is_some(), "read from its line when served");
}

/// A direct message that comes while no app of the person's is in front is Activity, one
/// item for the conversation with its newest words; with an app in front it's the sidebar's
/// alone (the user's choice, 8 Dec 2026).
#[test]
fn a_direct_message_is_noted_only_for_someone_away() {
    let dir = tempfile::tempdir().unwrap();
    let path = history(dir.path());
    add_direct(&path, "m1", SECOND, "bob", "ada", "are you there?");
    add_direct(&path, "m2", 2 * SECOND, "bob", "ada", "lunch at noon");
    assert_eq!(summary(&noted_with(&path, &["ada", "bob"], &["ada"])), []);
    let away = noted_with(&path, &["ada", "bob"], &["bob"]);
    assert_eq!(
        summary(&away),
        [
            ("ada", ActivityKind::Direct, "d:bob", "are you there?"),
            ("ada", ActivityKind::Direct, "d:bob", "lunch at noon"),
        ]
    );
    assert_eq!(away[1].item.conversation, "bob");
    assert_eq!(away[1].item.msgid, "m2");

    // Kept, the newer takes the older's place.
    let store = Connection::open_in_memory().unwrap();
    store.execute_batch(TABLES).unwrap();
    for noted in &away {
        keep(&store, noted, 3_000).unwrap();
    }
    let kept = kept_for(&store, "ada", 3_000).unwrap();
    let [(item, words_msgid)] = kept.as_slice() else {
        panic!("one item: {kept:?}");
    };
    assert_eq!(
        (item.kind, words_msgid.as_str()),
        (ActivityKind::Direct, "m2")
    );
}
