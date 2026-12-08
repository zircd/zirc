//! Activity as the office's server keeps it ([`zirc_proto::push`]): asked for on connecting,
//! made from the conversations until it's said whole, unread after how far the person has
//! seen it, which opening Activity on any app moves.

use zirc_proto::push::{self, ActivityItem, ActivityState, PUSHER, Said};

use super::office::utc;
use super::*;

/// `said` as the pusher says it to us.
fn from_pusher(said: &Said) -> String {
    format!("@{}={} :{PUSHER}!u@h TAGMSG me", push::TAG, said.tag())
}

fn item(id: &str, kind: push::ActivityKind, at_ms: i64) -> ActivityItem {
    ActivityItem {
        id: id.into(),
        kind,
        conversation: "#api".into(),
        from: "bob".into(),
        msgid: id.into(),
        at_ms,
        text: "me: can you look?".into(),
        emoji: None,
        state: None,
        request: None,
        session: None,
    }
}

/// What a line to the pusher says, if it is one.
fn to_pusher(line: &str) -> Option<Said> {
    let line: Line = line.parse().ok()?;
    (line.command == "TAGMSG" && line.params.first().map(String::as_str) == Some(PUSHER))
        .then(|| line.tag(push::TAG).and_then(Said::of))
        .flatten()
}

fn marking_chat() -> (Chat, Vec<String>) {
    let mut chat = chat_with(Options {
        show_first_channel: false,
        ..Options::default()
    });
    let lines = texts(&chat.connected(Link {
        read_marker: true,
        ..link(true)
    }));
    (chat, lines)
}

#[test]
fn asks_the_office_on_connecting_to_zircs_server_alone() {
    let (_, lines) = marking_chat();
    assert!(
        lines
            .iter()
            .any(|line| to_pusher(line) == Some(Said::ActivityAsk {})),
        "{lines:?}"
    );
    // A server without read markers isn't zirc's: nothing's asked.
    let mut other = chat_with(Options::default());
    let lines = texts(&other.connected(link(true)));
    assert!(lines.iter().all(|line| to_pusher(line).is_none()));
}

/// A chat the office's server said a question, a landing naming the person and a mention to,
/// the first two unseen.
fn kept_three() -> Chat {
    let (mut chat, _) = marking_chat();
    let mut question = item("q:mbp/1", push::ActivityKind::Question, 3_000);
    question.conversation = "#decisions".into();
    question.from = "mbp".into();
    question.request = Some("mbp/1".into());
    question.state = Some(ActivityState::Open);
    let mut landing = item("l:monorepo/12", push::ActivityKind::Landing, 2_000);
    landing.conversation = "#agents".into();
    landing.from = "zirc-ci".into();
    landing.state = Some(ActivityState::Landed);
    let mention = item("m1", push::ActivityKind::Mention, 1_000);
    feed(
        &mut chat,
        &[
            &from_pusher(&Said::ActivityItems {
                items: vec![question, landing, mention],
            }),
            &from_pusher(&Said::ActivityDone { seen_ms: 1_000 }),
        ],
    );
    chat
}

#[test]
fn made_from_the_conversations_until_the_office_says_it_whole() {
    let (mut chat, _) = marking_chat();
    feed(
        &mut chat,
        &[
            ":me!u@h JOIN #api",
            "@time=2026-11-10T09:05:00.000Z;msgid=m5 :bob!u@h PRIVMSG #api :me: can you look?",
        ],
    );
    assert!(!chat.activity_kept());
    assert_eq!(chat.activity().len(), 1);
    assert!(kept_three().activity_kept());
}

#[test]
fn shows_what_the_office_keeps_unread_after_what_was_seen() {
    let chat = kept_three();
    let rows: Vec<(ActivityKind, String, String, bool, Option<String>)> = chat
        .activity()
        .into_iter()
        .map(|row| (row.kind, row.headline, row.key, row.unread, row.request))
        .collect();
    assert_eq!(
        rows,
        [
            (
                ActivityKind::Question,
                format!("{} in #decisions", asked()),
                "q:mbp/1".into(),
                true,
                Some("mbp/1".into())
            ),
            (
                ActivityKind::Landing,
                format!("{LANDED} in #agents"),
                "l:monorepo/12".into(),
                true,
                None
            ),
            (
                ActivityKind::Mention,
                format!("{MENTIONED} in #api"),
                "m1".into(),
                false,
                None
            ),
        ]
    );
    assert_eq!(chat.activity_unread(), 2);
    assert_eq!(usize::try_from(chat.badges().activity).unwrap(), 2);
}

#[test]
fn the_phones_tab_lists_what_the_office_keeps_alone() {
    let kinds: Vec<ChangeKind> = kept_three()
        .activity_page(utc())
        .days
        .iter()
        .flat_map(|day| day.rows.iter().map(|row| row.kind))
        .collect();
    assert_eq!(
        kinds,
        [ChangeKind::Asked, ChangeKind::Landed, ChangeKind::Mention]
    );
}

#[test]
fn an_item_said_again_replaces_it_and_opening_activity_sees_all_of_it() {
    let (mut chat, _) = marking_chat();
    feed(
        &mut chat,
        &[
            &from_pusher(&Said::ActivityItems {
                items: vec![item("m1", push::ActivityKind::Mention, 1_000)],
            }),
            &from_pusher(&Said::ActivityDone { seen_ms: 0 }),
        ],
    );
    let mut landing = item("l:monorepo/12", push::ActivityKind::Landing, 2_000);
    landing.state = Some(ActivityState::Running);
    let mut landed = landing.clone();
    landed.state = Some(ActivityState::Landed);
    landed.at_ms = 3_000;
    for said in [landing, landed] {
        feed(
            &mut chat,
            &[&from_pusher(&Said::ActivityItems { items: vec![said] })],
        );
    }
    let whats: Vec<String> = chat.activity().into_iter().map(|row| row.what).collect();
    assert_eq!(whats, [LANDED.to_owned(), MENTIONED.to_owned()]);
    assert_eq!(chat.activity_unread(), 2);

    // Opening Activity reads all of it, and tells the office, for every app of ours.
    let told: Vec<Option<Said>> = texts(&chat.see_activity())
        .iter()
        .map(|line| to_pusher(line))
        .collect();
    assert_eq!(told, [Some(Said::ActivitySeen { at_ms: 3_000 })]);
    assert_eq!(chat.activity_unread(), 0);
    assert!(chat.see_activity().is_empty(), "nothing more to see");

    // Seen on another app: said by the office.
    feed(
        &mut chat,
        &[&from_pusher(&Said::ActivityItems {
            items: vec![item("m9", push::ActivityKind::Reply, 4_000)],
        })],
    );
    assert_eq!(chat.activity_unread(), 1);
    feed(
        &mut chat,
        &[&from_pusher(&Said::ActivitySeen { at_ms: 4_000 })],
    );
    assert_eq!(chat.activity_unread(), 0);
}

#[test]
fn asked_again_on_reconnecting_what_the_office_no_longer_keeps_goes() {
    let (mut chat, _) = marking_chat();
    feed(
        &mut chat,
        &[
            &from_pusher(&Said::ActivityItems {
                items: vec![
                    item("m1", push::ActivityKind::Mention, 1_000),
                    item("m2", push::ActivityKind::Mention, 2_000),
                ],
            }),
            &from_pusher(&Said::ActivityDone { seen_ms: 0 }),
        ],
    );
    chat.disconnected("gone");
    chat.connected(Link {
        read_marker: true,
        ..link(true)
    });
    // Until it's said whole again, what it said before stays.
    assert_eq!(chat.activity().len(), 2);
    feed(
        &mut chat,
        &[
            &from_pusher(&Said::ActivityItems {
                items: vec![item("m2", push::ActivityKind::Mention, 2_000)],
            }),
            &from_pusher(&Said::ActivityDone { seen_ms: 0 }),
        ],
    );
    let keys: Vec<String> = chat.activity().into_iter().map(|row| row.key).collect();
    assert_eq!(keys, ["m2"]);
    // Only the pusher's word counts.
    let forged = from_pusher(&Said::ActivitySeen { at_ms: 9_000 }).replace(PUSHER, "mallory");
    feed(&mut chat, &[&forged]);
    assert_eq!(chat.activity_unread(), 1);
}

#[test]
fn each_landing_state_is_worded_once_and_told_apart_on_the_phones_tab() {
    let (mut chat, _) = marking_chat();
    let states = [
        (Some(ActivityState::Landed), LANDED, ChangeKind::Landed),
        (
            Some(ActivityState::Cancelled),
            LANDING_CANCELLED,
            ChangeKind::LandingFailed,
        ),
        (
            Some(ActivityState::Running),
            LANDING_UNDER_WAY,
            ChangeKind::LandingUnderWay,
        ),
        (None, LANDING_UNDER_WAY, ChangeKind::LandingUnderWay),
    ];
    let items = (0_i64..)
        .zip(&states)
        .map(|(n, (state, ..))| {
            let mut landing = item(
                &format!("l:monorepo/{n}"),
                push::ActivityKind::Landing,
                9 - n,
            );
            landing.state = *state;
            landing
        })
        .collect();
    feed(
        &mut chat,
        &[
            &from_pusher(&Said::ActivityItems { items }),
            &from_pusher(&Said::ActivityDone { seen_ms: 0 }),
        ],
    );
    let whats: Vec<String> = chat.activity().into_iter().map(|row| row.what).collect();
    let words: Vec<&str> = states.iter().map(|(_, words, _)| *words).collect();
    assert_eq!(whats, words);
    let kinds: Vec<ChangeKind> = chat
        .activity_page(utc())
        .days
        .iter()
        .flat_map(|day| day.rows.iter().map(|row| row.kind))
        .collect();
    let expected: Vec<ChangeKind> = states.iter().map(|(.., kind)| *kind).collect();
    assert_eq!(kinds, expected);
}

#[test]
fn a_sessions_question_opens_its_desks_conversation() {
    let (mut chat, _) = marking_chat();
    let mut question = item("q:mbp/1", push::ActivityKind::Question, 1_000);
    question.conversation = "#decisions".into();
    question.from = "mbp".into();
    question.session = Some("cc-1".into());
    feed(
        &mut chat,
        &[
            &from_pusher(&Said::ActivityItems {
                items: vec![question],
            }),
            &from_pusher(&Said::ActivityDone { seen_ms: 0 }),
        ],
    );
    let row = chat.activity().remove(0);
    let desk = super::super::conversation::agent_channel("mbp", "cc-1");
    assert_eq!(row.conversation, desk);
    assert_eq!(row.place, chat.title(&desk));
    assert_eq!(row.headline, asked(), "said to us alone");
}

/// A landing that failed is no row of Activity, though the office's server kept it for the
/// week before the user dropped them (1 Dec 2026: "Drop them"): its session wakes for it.
#[test]
fn a_failed_landing_the_office_kept_is_no_row() {
    let (mut chat, _) = marking_chat();
    let mut landing = item("l:monorepo/12", push::ActivityKind::Landing, 2_000);
    landing.conversation = "#agents".into();
    landing.from = "zirc-ci".into();
    landing.state = Some(ActivityState::Failed);
    let mention = item("m1", push::ActivityKind::Mention, 1_000);
    feed(
        &mut chat,
        &[
            &from_pusher(&Said::ActivityItems {
                items: vec![landing, mention],
            }),
            &from_pusher(&Said::ActivityDone { seen_ms: 0 }),
        ],
    );
    let kinds: Vec<ActivityKind> = chat.activity().iter().map(|row| row.kind).collect();
    assert_eq!(kinds, [ActivityKind::Mention]);
}

/// What woke an agent session lately, for its page: asked of the office's server, which
/// answers with its wake records, each with the message found here by its id.
#[test]
fn a_sessions_page_lists_what_woke_it_with_the_message() {
    let (mut chat, _) = marking_chat();
    let asked = chat
        .ask_recent_wakes("ada-mbp/cc-a1b2c3")
        .expect("asked")
        .to_string();
    assert_eq!(
        to_pusher(&asked),
        Some(Said::WakesAsk {
            machine: "ada-mbp".into(),
            session: "cc-a1b2c3".into(),
        })
    );
    feed(
        &mut chat,
        &[
            "@time=2026-10-30T09:00:00.000Z;msgid=m1 :bob!u@h PRIVMSG #api :ada-mbp/cc-a1b2c3: which port?",
        ],
    );
    let wake = zirc_proto::activity::Wake {
        id: "w1".into(),
        why: "mention".into(),
        kind: "text".into(),
        level: None,
        line: Some("m1".into()),
        automatic: false,
        desk: None,
        wrote: None,
        by: None,
        from: None,
        local: false,
    };
    feed(
        &mut chat,
        &[&from_pusher(&Said::Wakes {
            machine: "ADA-mbp".into(),
            session: "cc-a1b2c3".into(),
            wakes: vec![push::WakeSeen { at_ms: 1, wake }],
        })],
    );
    let listed = chat.recent_wakes("ada-mbp/cc-a1b2c3", utc());
    assert_eq!(listed.heading, "Why it woke");
    let [row] = listed.wakes.try_into().unwrap();
    // Where it was named, in words a person reads (newcomer simplification 3, 5 Dec 2026).
    assert_eq!(row.why, "Mentioned in #api");
    assert_eq!(
        row.said.as_deref(),
        Some("bob: which port?"),
        "no nick, no address"
    );
    assert_eq!(row.opens.as_deref(), Some("#api"));
    assert_eq!(row.head, format!("{} · Mentioned in #api", row.when));
}

/// A wake by a direct message says who wrote, ourselves as "You"; one whose message this app
/// hasn't got says only what kind it was (newcomer simplification 3, the user's choice, 5 Dec
/// 2026).
#[test]
fn a_wake_by_a_message_says_who_wrote_it() {
    let (mut chat, _) = marking_chat();
    let me = chat.me().to_owned();
    feed(
        &mut chat,
        &[
            "@time=2026-10-30T09:00:00.000Z;msgid=m1 :bob!u@h PRIVMSG #api :ada-mbp/cc-a1b2c3: which port?",
            &format!(
                "@time=2026-10-30T09:01:00.000Z;msgid=m2 :{me}!u@h PRIVMSG #api :ada-mbp/cc-a1b2c3: and the host?"
            ),
        ],
    );
    let wake = |id: &str, why: &str, line: Option<&str>| push::WakeSeen {
        at_ms: 1,
        wake: zirc_proto::activity::Wake {
            id: id.into(),
            why: why.into(),
            kind: "text".into(),
            level: None,
            line: line.map(Into::into),
            automatic: false,
            desk: None,
            wrote: None,
            by: None,
            from: None,
            local: false,
        },
    };
    feed(
        &mut chat,
        &[&from_pusher(&Said::Wakes {
            machine: "ada-mbp".into(),
            session: "cc-a1b2c3".into(),
            wakes: vec![
                wake("w1", "direct", Some("m1")),
                wake("w2", "direct", Some("m2")),
                wake("w3", "direct", None),
                wake("w4", "awaited", None),
            ],
        })],
    );
    let whys: Vec<String> = chat
        .recent_wakes("ada-mbp/cc-a1b2c3", utc())
        .wakes
        .into_iter()
        .map(|row| row.why)
        .collect();
    assert_eq!(
        whys,
        [
            "bob wrote to it",
            "You wrote to it",
            "A message to it",
            "What it waited for came"
        ]
    );
}

/// The first-wake note sits over the first wake our own agent's page lists, while our person
/// hasn't seen it, and goes with Got it (the user's choice, 3 Dec 2026: "Move it to the first
/// wake listed", once wake lines went).
#[test]
fn our_agents_page_says_what_a_wake_is_over_its_first_wake_once() {
    let (mut chat, _) = marking_chat();
    let host = zirc_proto::names::machine_host("me");
    feed(
        &mut chat,
        &[":me!u@h JOIN #api", &format!(":me-mbp!u@{host} JOIN #api")],
    );
    let wake = zirc_proto::activity::Wake {
        id: "w1".into(),
        why: "mention".into(),
        kind: "text".into(),
        level: None,
        line: None,
        automatic: false,
        desk: None,
        wrote: None,
        by: None,
        from: None,
        local: false,
    };
    feed(
        &mut chat,
        &[&from_pusher(&Said::Wakes {
            machine: "me-mbp".into(),
            session: "cc-1".into(),
            wakes: vec![push::WakeSeen { at_ms: 1, wake }],
        })],
    );
    // Until an app says which notes were seen, none shows.
    assert_eq!(chat.recent_wakes("me-mbp/cc-1", utc()).note, None);
    chat.set_notes_seen([]);
    let note = chat
        .recent_wakes("me-mbp/cc-1", utc())
        .note
        .expect("the note");
    assert!(
        note.said().starts_with("This is a wake."),
        "{}",
        note.said()
    );
    chat.see_note(note.action.as_deref().unwrap());
    assert_eq!(chat.recent_wakes("me-mbp/cc-1", utc()).note, None);
}

/// A session's mention of us is said by the session, by its title, never its machine's nick
/// (newcomer simplification 4, the user's choice, 5 Dec 2026), and opens where it was said;
/// untitled, it's named by whose it is, as its lines are.
#[test]
fn a_sessions_mention_is_said_by_the_session_not_its_machine() {
    let (mut chat, _) = marking_chat();
    feed(
        &mut chat,
        &[
            ":me!u@h JOIN #agents",
            ":s 353 me = #agents :me alice-mbp",
            ":s 366 me #agents :End",
            ":s 354 me 42 machine/alice alice-mbp H alice-mbp :alice",
        ],
    );
    let mut mention = item("m1", push::ActivityKind::Mention, 1_000);
    mention.conversation = "#agents".into();
    mention.from = "alice-mbp".into();
    mention.session = Some("cc-1".into());
    feed(
        &mut chat,
        &[
            &from_pusher(&Said::ActivityItems {
                items: vec![mention],
            }),
            &from_pusher(&Said::ActivityDone { seen_ms: 0 }),
        ],
    );
    let row = chat.activity().remove(0);
    assert_eq!(row.conversation, "#agents", "opens where it was said");
    assert_eq!(row.headline, format!("{MENTIONED} in #agents"));
    assert_eq!(row.speaker.session.as_deref(), Some("cc-1"));
    assert_eq!(row.speaker.name, "Alice's session");

    let card = zirc_proto::session::SessionCard {
        session: "cc-1".into(),
        name: None,
        title: Some("Test Maintainer role and desk template editing".into()),
        tool: Some(zirc_proto::CLAUDE_CODE.into()),
    };
    let said = Message::new("cc-1", card.event());
    feed(
        &mut chat,
        &[&line_from("alice-mbp", "#agents", &said).to_string()],
    );
    let row = chat.activity().remove(0);
    assert_eq!(
        row.speaker.name,
        "Test Maintainer role and desk template editing"
    );
}

/// A direct message the office kept, as it came while no app of ours was in front, `at`.
fn direct(at: &str) -> ActivityItem {
    let at_ms = chrono::DateTime::parse_from_rfc3339(at)
        .unwrap()
        .timestamp_millis();
    ActivityItem {
        conversation: "bob".into(),
        text: "are you there?".into(),
        ..item("d:bob", push::ActivityKind::Direct, at_ms)
    }
}

/// A direct message that came while the person was away is a row of Activity and counts in
/// its bell, until Activity is opened or its conversation is read; one in a conversation
/// that doesn't notify is no row (the user's choice, 8 Dec 2026).
#[test]
fn a_direct_message_kept_while_away_is_a_row_until_its_read() {
    let (mut chat, _) = marking_chat();
    feed(
        &mut chat,
        &[
            "@time=2026-11-10T09:05:00.000Z;msgid=m5 :bob!u@h PRIVMSG me :are you there?",
            &from_pusher(&Said::ActivityItems {
                items: vec![direct("2026-11-10T09:05:00.000Z")],
            }),
            &from_pusher(&Said::ActivityDone { seen_ms: 0 }),
        ],
    );
    let rows: Vec<(ActivityKind, String, String, bool)> = chat
        .activity()
        .into_iter()
        .map(|row| (row.kind, row.headline, row.conversation, row.unread))
        .collect();
    assert_eq!(
        rows,
        [(ActivityKind::Direct, WROTE.to_owned(), "bob".into(), true)]
    );
    assert_eq!(chat.activity_unread(), 1);
    assert!(chat.inbox_button().dot);
    let kinds: Vec<ChangeKind> = chat
        .activity_page(utc())
        .days
        .iter()
        .flat_map(|day| day.rows.iter().map(|row| row.kind))
        .collect();
    assert_eq!(kinds, [ChangeKind::Direct]);

    // Muted, it's no row and counts for nothing; turned back on, it is again.
    chat.mute("bob", Some(Muted::Off));
    assert_eq!((chat.activity().len(), chat.activity_unread()), (0, 0));
    chat.mute("bob", None);
    assert_eq!(chat.activity_unread(), 1);

    // Read in its conversation, on any app: seen, though Activity wasn't opened.
    feed(
        &mut chat,
        &[":irc.example MARKREAD bob timestamp=2026-11-10T09:05:00.000Z"],
    );
    assert_eq!(chat.activity_unread(), 0);
    assert!(!chat.activity()[0].unread);
}

/// Whether each [`Said::Front`] among `lines` says the app is in front, in order.
fn fronts(lines: &[String]) -> Vec<bool> {
    lines
        .iter()
        .filter_map(|line| match to_pusher(line)? {
            Said::Front { device, front } => {
                assert_eq!(device, "0707070707070707");
                Some(front)
            }
            _ => None,
        })
        .collect()
}

/// A chat with randomness to make its id of, connected to zirc's server in front of the
/// person, and what it said on connecting.
fn in_front_chat() -> (Chat, Vec<String>) {
    let mut chat = chat_with(Options::default());
    chat.random = |bytes| {
        bytes.fill(7);
        true
    };
    let connected = texts(&chat.connected(Link {
        read_marker: true,
        ..link(true)
    }));
    (chat, connected)
}

/// The app says to the office's server that it's in front of the person, by an id it made
/// up, on connecting and again each tick.
#[test]
fn says_its_in_front_on_connecting_and_each_tick() {
    let (chat, connected) = in_front_chat();
    assert_eq!(fronts(&connected), [true]);
    assert_eq!(fronts(&texts(&chat.tick())), [true]);
}

/// Another application in front, the app says it's not, once, and nothing each tick; in
/// front again, that it is.
#[test]
fn says_when_another_application_is_in_front() {
    let (mut chat, _) = in_front_chat();
    assert_eq!(fronts(&texts(&chat.set_in_front(false))), [false]);
    assert!(fronts(&texts(&chat.tick())).is_empty());
    assert!(fronts(&texts(&chat.set_in_front(false))).is_empty());
    assert_eq!(fronts(&texts(&chat.set_in_front(true))), [true]);
}

/// The screen locked, idle too long, or a phone's app in the background: not in front,
/// until it's in use again.
#[test]
fn says_its_not_in_front_while_the_screen_is_out_of_use() {
    let (mut chat, _) = in_front_chat();
    assert_eq!(fronts(&texts(&chat.set_idle(0, true))), [false]);
    assert_eq!(fronts(&texts(&chat.set_idle(0, false))), [true]);
    assert_eq!(
        fronts(&texts(&chat.set_idle(IDLE_AFTER_SECS, false))),
        [false]
    );
    assert_eq!(fronts(&texts(&chat.set_idle(0, false))), [true]);
    assert_eq!(fronts(&texts(&chat.set_background(true))), [false]);
}

/// No randomness, no id to say it by: nothing's said.
#[test]
fn says_nothing_of_being_in_front_without_an_id() {
    let (mut plain, lines) = marking_chat();
    assert!(fronts(&lines).is_empty());
    assert!(fronts(&texts(&plain.set_in_front(false))).is_empty());
}
