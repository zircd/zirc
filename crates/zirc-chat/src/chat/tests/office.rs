//! The office ([`Chat::office`]): the coworkers at their desks, everyone's sessions at no
//! desk, a coworker's page and the sheet of an empty desk.

use zirc_proto::coworkers::{Coworker, Job, Staff};
use zirc_proto::desk::{Came, Handover};
use zirc_proto::desk::{Holder, Seat};
use zirc_proto::request::Request;
use zirc_proto::roles::{Listing, Standing};
use zirc_proto::session::{Away, Live, SessionCard};
use zirc_proto::woke::Woke;

use super::*;

pub(super) fn utc() -> chrono::FixedOffset {
    chrono::FixedOffset::east_opt(0).unwrap()
}

/// Seconds since the epoch, `minutes` past noon.
pub(super) fn past_noon(minutes: i64) -> u64 {
    u64::try_from((noon() + chrono::Duration::minutes(minutes)).timestamp()).unwrap()
}

/// A wake, as its JSON says it.
fn woke(json: serde_json::Value) -> Woke {
    serde_json::from_value(json).unwrap()
}

fn coworker(name: &str, shown: &str, job: Option<&str>, picture: &str) -> Coworker {
    Coworker {
        brief: None,
        triggers: Vec::new(),
        reports: Vec::new(),
        template: None,
        name: name.into(),
        shown_name: Some(shown.into()),
        jobs: job.into_iter().map(str::to_owned).collect(),
        repository: Some("web".into()),
        picture: Some(picture.into()),
        hue: Some(60),
        added_by: Some("henrik".into()),
        hired: None,
        seats: 1,
    }
}

/// Unix seconds at 09:00 UTC on `day` `month` `year`.
fn day(year: i32, month: u32, day: u32) -> u64 {
    u64::try_from(
        Utc.with_ymd_and_hms(year, month, day, 9, 0, 0)
            .unwrap()
            .timestamp(),
    )
    .unwrap()
}

fn job(name: &str) -> Job {
    Job {
        name: name.into(),
        shown_name: None,
        brief: "Does it.".into(),
        triggers: Vec::new(),
        reports: Vec::new(),
    }
}

/// John the fixer, at his desk on henrik's mbp as cc-1 since 08:02; Julien at triage, his desk
/// empty with one waiting, its last session gone at 11:30.
pub(super) fn standing() -> Standing {
    let john = Holder {
        machine: "henrik-mbp".into(),
        since: past_noon(-238),
        session: SessionCard {
            session: "cc-1".into(),
            name: Some("john-desk".into()),
            title: None,
            tool: Some(zirc_proto::CLAUDE_CODE.into()),
        },
    };
    let julien_last = Holder {
        since: past_noon(-30),
        ..john.clone()
    };
    Standing {
        listing: Listing {
            roles: Vec::new(),
            addresses: Vec::new(),
            version: "1".into(),
        },
        seats: vec![
            Seat {
                role: "john".into(),
                repository: "web".into(),
                holder: Some(john),
                last: None,
                waiting: 0,
                wakes_on: Vec::new(),
                woke_today: 0,
            },
            Seat {
                role: "julien".into(),
                repository: "web".into(),
                holder: None,
                last: Some(julien_last),
                waiting: 1,
                wakes_on: Vec::new(),
                woke_today: 0,
            },
        ],
        staff: Staff {
            former: Vec::new(),
            coworkers: vec![
                Coworker {
                    hired: Some(day(2026, 10, 27)),
                    ..coworker("john", "John", Some("fixer"), "char-03")
                },
                Coworker {
                    hired: Some(day(2025, 12, 3)),
                    ..coworker("julien", "Julien", Some("triage"), "char-10")
                },
            ],
            jobs: vec![job("fixer"), job("triage")],
        },
    }
}

/// What the machine `nick` says of its sessions: `live` watching, `away` not.
pub(super) fn live(nick: &str, live: &[&str], away: &[&str]) -> String {
    let away: Vec<(&str, i64)> = away.iter().map(|&s| (s, -2)).collect();
    live_away(nick, live, &away)
}

/// What machine `nick` says of its sessions: `live` online, and each of `away` away since its
/// minutes past noon.
pub(super) fn live_away(nick: &str, live: &[&str], away: &[(&str, i64)]) -> String {
    let message = Message {
        level: Some(zirc_proto::Level::Debug),
        ..Message::new(
            zirc_proto::NO_SESSION,
            Live {
                sessions: live.iter().map(|&s| s.to_owned()).collect(),
                away: away
                    .iter()
                    .map(|&(s, minutes)| {
                        let since = past_noon(minutes);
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

/// `#api` with henrik's mbp and ours in it, and the server's standing learnt.
pub(super) fn office() -> Scene {
    let mut scene = Scene::in_api();
    scene.hears(&[
        ":henrik-mbp!u@machine/henrik JOIN #api",
        ":me-mbp!u@machine/me JOIN #api",
    ]);
    scene.learn_standing(standing());
    scene
}

fn states(office: &Office) -> Vec<(&str, &str, DeskState)> {
    office
        .coworkers
        .iter()
        .map(|c| (c.name.as_str(), c.state.as_str(), c.desk))
        .collect()
}

#[test]
fn each_coworker_has_a_card_saying_how_its_desk_stands_and_how_many_sit() {
    let mut scene = office();
    let office = scene.office(utc());
    assert_eq!(
        states(&office),
        [
            ("John", "At desk, idle", DeskState::Idle),
            ("Julien", "Empty · 1 waiting", DeskState::Empty),
        ]
    );
    assert_eq!(office.coworkers_heading, "Desks");
    assert_eq!(office.count.as_deref(), Some("1 of 2 taken"));
    // Its row's line two says who sits there and how they stand, which a screen reader reads.
    assert_eq!(
        office.coworkers[0].label,
        "John, Claude Code on henrik's mbp, idle"
    );
    assert!(office.no_coworkers.is_none());
    // Drawn as the character each was given.
    let Face::Agent { character, .. } = &office.coworkers[1].face else {
        panic!("an agent is drawn as its character");
    };
    assert_eq!(character.as_deref(), Some("char-10"));
    assert!(DeskState::Asked.wants_you() && !DeskState::Empty.wants_you());

    // The session at John's desk takes something on: his card says it.
    let taking = Message::new(
        "cc-1",
        Event::Text {
            body: "taking: Fixing build 431".into(),
        },
    );
    scene.hears(&[
        &live("henrik-mbp", &["cc-1"], &[]),
        &zirc("henrik-mbp", &taking),
    ]);
    assert_eq!(
        states(&scene.office(utc()))[0],
        ("John", "Fixing build 431", DeskState::Working)
    );
    // His row among a room's people says it too, not the session's id and machine.
    scene.hears(&[&format!(
        ":john!u@{} JOIN #api",
        zirc_proto::names::role_host("john")
    )]);
    let john = scene.coworker_members("#api");
    assert_eq!(
        (john[0].label.as_str(), john[0].line.as_str()),
        ("John", "Fixing build 431")
    );
}

/// The character and the still of the face on the Office's `at`th coworker's card.
fn drawn(office: &Office, at: usize) -> (String, String) {
    match &office.coworkers[at].face {
        Face::Agent {
            character, still, ..
        } => (character.clone().unwrap(), still.clone().unwrap()),
        _ => panic!("a coworker is drawn as its character"),
    }
}

#[test]
fn a_coworker_is_drawn_as_its_desk_stands_and_at_rest_beside_what_it_says() {
    // John at rest, by his character's own still; Julien, whose desk is empty, asleep (the
    // user's choices, 1 Dec 2026).
    let mut scene = office();
    let (john, johns) = drawn(&scene.office(utc()), 0);
    assert_eq!(johns, john);
    assert_eq!(drawn(&scene.office(utc()), 1).1, "char-10-empty");

    // The session at John's desk takes something on: he's drawn at work, on his card and
    // wherever the core is asked for his face.
    let taking = Message::new(
        "cc-1",
        Event::Text {
            body: "taking: Fixing build 431".into(),
        },
    );
    scene.hears(&[
        &live("henrik-mbp", &["cc-1"], &[]),
        &zirc("henrik-mbp", &taking),
    ]);
    assert_eq!(drawn(&scene.office(utc()), 0).1, format!("{john}-working"));
    assert_eq!(
        scene.role_face("john"),
        scene.office(utc()).coworkers[0].face
    );
    // Beside what he says he stays at rest ("the picture beside each message keeps the idle
    // face").
    assert_eq!(
        scene.face_at_rest(&crate::chat::Avatar::Person {
            nick: "john".into()
        }),
        scene.role_face_in("john", zirc_proto::characters::Pose::Idle)
    );
}

#[test]
fn everyones_sessions_at_no_coworkers_desk_are_sessions_online_first() {
    let mut scene = office();
    scene.hears(&[
        &live("henrik-mbp", &["cc-1", "cc-2"], &[]),
        &live("me-mbp", &[], &["cc-9"]),
    ]);
    let desks: Vec<(String, String, Option<String>, bool)> = scene
        .office(utc())
        .sessions
        .into_iter()
        .map(|desk| (desk.conversation, desk.whose, desk.doing, desk.online))
        .collect();
    // cc-1 sits at John's desk, so it's John's card, not a session.
    assert_eq!(
        desks,
        [
            (
                "henrik-mbp/cc-2".into(),
                "Henrik's session".into(),
                None,
                true
            ),
            ("me-mbp/cc-9".into(), "Your session".into(), None, false),
        ]
    );
    let office = scene.office(utc());
    // The board heads them Unnamed, under the badges (the user's word, 1 Dec 2026).
    assert_eq!(
        office.sessions_heading,
        super::super::office::AGENTS_AT_NO_DESK
    );
    // Each is its tool's mark on its colour, never a character.
    let Face::Agent {
        character, ground, ..
    } = &office.sessions[0].face
    else {
        panic!("a session at no desk is an agent");
    };
    assert!(character.is_none() && ground.is_some());
}

/// What henrik's machine last told the server: cc-2 online, as checkout-form in Claude Code,
/// and cc-3 away since a minute before noon.
fn henriks_sessions() -> zirc_proto::working::Standing {
    let away = Away {
        since: past_noon(-1),
        waiting: 0,
        ended: None,
    };
    let listed = Live {
        sessions: vec!["cc-2".into()],
        away: [("cc-3".to_owned(), away)].into(),
        ..Live::default()
    };
    let card = SessionCard {
        session: "cc-2".into(),
        name: Some("checkout-form".into()),
        title: None,
        tool: Some(zirc_proto::CLAUDE_CODE.into()),
    };
    let machines = [("henrik-mbp".to_owned(), listed)].into();
    let cards = [(("henrik-mbp".to_owned(), "cc-2".to_owned()), card)].into();
    zirc_proto::working::standing(
        &machines,
        &cards,
        &std::collections::BTreeSet::default(),
        past_noon(0),
    )
}

/// The office's sessions, each as its conversation, name, whose it is and whether online, in one line.
fn desk_lines(scene: &Scene) -> Vec<String> {
    let office = scene.office(utc());
    let line = |d: SessionRow| format!("{} {} ({}) {}", d.conversation, d.name, d.whose, d.online);
    office.sessions.into_iter().map(line).collect()
}

/// A session's header marks it as its row in the office's list does, from the core alone (the
/// design review, 5 Dec 2026), and nothing else's header has a mark.
#[test]
fn a_sessions_header_marks_it_as_its_row_does() {
    let mut scene = office();
    scene.hears(&[&live("henrik-mbp", &["cc-4"], &[])]);
    let office = scene.office(utc());
    let row = &office.sessions.first().unwrap().row;
    let mark = scene.header_mark("henrik-mbp/cc-4").unwrap();
    assert_eq!(
        (mark.tone.as_str(), mark.ring),
        (row.tone.as_str(), row.ring)
    );
    assert_eq!(scene.header_mark("#api"), None);
}

/// A header marks what no row lists from the core too (the design review, 5 Dec 2026): a
/// session the list doesn't show as gone, a desk as its page does, and a session seated at a
/// desk as its desk.
#[test]
fn a_header_marks_an_unlisted_session_a_desk_and_a_seated_session() {
    let scene = office();
    let mark = |name: &str| {
        let mark = scene.header_mark(name).unwrap();
        (mark.tone, mark.ring)
    };
    assert!(scene.office(utc()).sessions.is_empty());
    let gone = crate::chat::RowPresence::Offline;
    assert_eq!(
        mark("henrik-mbp/cc-9"),
        (gone.tone().to_owned(), gone.ring())
    );
    let john = scene.desk_page("john", utc()).unwrap();
    assert_eq!(mark("john"), (john.tone.clone(), john.ring));
    assert_eq!(mark("henrik-mbp/cc-1"), (john.tone, john.ring));
}

/// A session's card and profile card mark it as its row and header do, amber while its
/// question waits on the person (the user's choice, 6 Dec 2026).
#[test]
fn a_sessions_cards_mark_it_as_its_row_and_header_do() {
    let scene = tls_asks();
    let header = scene.header_mark("me-mbp/cc-9").unwrap();
    assert_eq!(header.tone, "warning");
    let now = (scene.clock)();
    assert_eq!(scene.agent_card("me-mbp", "cc-9", now).mark, header);
    let card = scene.session_card("me-mbp", "cc-9", now, |at| at.naive_utc());
    assert_eq!(card.mark, Some(header));
}

/// A session's header says how it stands once: one heard a moment ago with no watch open is
/// marked gone, and its line says when it was heard, never that it's active (the design
/// review, 5 Dec 2026).
#[test]
fn a_header_line_never_claims_more_than_its_mark() {
    let mut scene = office();
    let taking = Message::new(
        "cc-9",
        Event::Text {
            body: "taking: the old export".into(),
        },
    );
    scene.hears(&[&said_at("11:58", "henrik-mbp", &taking)]);
    let mark = scene.header_mark("henrik-mbp/cc-9").unwrap();
    let gone = crate::chat::RowPresence::Offline;
    assert_eq!((mark.tone.as_str(), mark.ring), (gone.tone(), gone.ring()));
    let line = scene.header_line("henrik-mbp/cc-9").unwrap();
    assert_eq!(
        (line.text.as_str(), line.kind),
        (
            "Henrik's session · Last heard 2m ago",
            HeaderLineKind::Agent
        )
    );
}

/// A session named by its task reads it as it wrote it, its first letter too, in its row and
/// its header alike (the user's choice, 5 Dec 2026: "As the session wrote it").
#[test]
fn a_task_name_reads_as_the_session_wrote_it() {
    let mut scene = office();
    let taking = Message::new(
        "cc-9",
        Event::Text {
            body: "taking: the old export".into(),
        },
    );
    scene.hears(&[
        &live("henrik-mbp", &["cc-9"], &[]),
        &said_at("11:58", "henrik-mbp", &taking),
    ]);
    let office = scene.office(utc());
    assert_eq!(office.sessions.first().unwrap().name, "the old export");
    let called = scene.sessions_called();
    let named = scene.session_named(&called, "cc-9", Some("henrik-mbp"));
    assert_eq!(named.as_deref(), Some("the old export"));
}

/// Two untitled sessions with no task yet read apart: the second by its key carries a number
/// (the user's choice, 5 Dec 2026: no two rows read the same).
#[test]
fn two_sessions_with_no_title_or_task_yet_never_read_the_same() {
    let mut scene = office();
    scene.hears(&[&live("henrik-mbp", &["cc-4", "cc-5"], &[])]);
    assert_eq!(
        desk_lines(&scene),
        [
            "henrik-mbp/cc-4 Henrik's session (Henrik's session) true",
            "henrik-mbp/cc-5 Henrik's session 2 (Henrik's session) true",
        ]
    );
}

#[test]
fn the_servers_word_of_the_sessions_gives_the_sessions_until_each_machine_says_its_own() {
    let mut scene = office();
    let said = henriks_sessions();
    scene.learn_sessions(&said);
    assert_eq!(
        desk_lines(&scene),
        [
            "henrik-mbp/cc-2 Henrik's Claude Code (Henrik's · Claude Code) true",
            "henrik-mbp/cc-3 Henrik's session (Henrik's session) false",
        ]
    );
    // The machine's own list, said live, wins, and the server's word heard after it doesn't
    // undo it.
    scene.hears(&[&live("henrik-mbp", &["cc-4"], &[])]);
    scene.learn_sessions(&said);
    assert_eq!(
        desk_lines(&scene),
        ["henrik-mbp/cc-4 Henrik's session (Henrik's session) true"]
    );
}

#[test]
fn sessions_go_by_the_time_each_row_shows_and_fold_past_eight() {
    let mut scene = office();
    // Online, online, away ten minutes; cc-7 was named once and then left out of its
    // machine's list: ended.
    scene.hears(&[
        &live_away("me-mbp", &["cc-7"], &[]),
        &live_away("henrik-mbp", &["cc-2", "cc-3"], &[("cc-4", -10)]),
        &live_away("me-mbp", &[], &[]),
    ]);
    let conversations = |desks: &[SessionRow]| {
        desks
            .iter()
            .map(|d| d.conversation.clone())
            .collect::<Vec<_>>()
    };
    // Nothing said: none shows a time, so those connected first, then the newest gone.
    let office = scene.office(utc());
    assert_eq!(
        conversations(&office.sessions),
        ["henrik-mbp/cc-2", "henrik-mbp/cc-3", "henrik-mbp/cc-4"]
    );
    assert_eq!(office.sessions_fold, None);
    // A line in its conversation gives cc-4's row a time, which puts it above those with none,
    // away though it is (the user's choice, 4 Dec 2026: by the time the row shows).
    scene.hears(&[&dm("henrik-mbp", "cc-4", "Rebased onto master", 0)]);
    let office = scene.office(utc());
    assert_eq!(office.sessions[0].conversation, "henrik-mbp/cc-4");
    // Past eight, the rest fold under one line, those working among them still counted; never
    // fewer than four of them (the user's rule, 5 Dec 2026).
    let many = [
        "cc-2", "cc-3", "cc-5", "cc-6", "cc-8", "cc-9", "cc-a", "cc-b", "cc-c", "cc-d", "cc-e",
    ];
    scene.hears(&[&live_away("henrik-mbp", &many, &[("cc-4", -10)])]);
    let office = scene.office(utc());
    assert_eq!(office.sessions.len(), zirc_proto::sessions::SHOWN);
    assert_eq!(office.sessions_folded.len(), 4);
    assert_eq!(office.sessions_fold.as_deref(), Some("4 more"));
    assert_eq!(office.sessions_count.as_deref(), Some("11 working"));
}

#[test]
fn before_its_server_answers_an_office_draws_the_hosts_staff_greyed_never_none() {
    let mut scene = Scene::in_api();
    let staff = Staff {
        former: Vec::new(),
        coworkers: vec![Coworker {
            brief: None,
            triggers: Vec::new(),
            reports: Vec::new(),
            template: None,
            name: "john".into(),
            shown_name: Some("John".into()),
            jobs: vec!["fixer".into()],
            repository: None,
            picture: None,
            hue: None,
            added_by: None,
            hired: Some(1_761_523_200),
            seats: 1,
        }],
        jobs: Vec::new(),
    };
    scene.learn_host_staff(staff);
    // At once, from what the host knows: John, as its badge says him, with nothing of his
    // desk, no count and no menu, and no "No coworkers yet" (the user's choice, 30 Nov 2026).
    let office = scene.office(utc());
    let john = &office.coworkers[0];
    assert_eq!(john.name, "John");
    assert!(
        john.unheard
            && john.state.is_empty()
            && !john.ring
            && john.menu.is_none()
            && john.seat.is_none()
    );
    assert_eq!(
        (
            office.count.as_deref(),
            office.no_coworkers.as_ref(),
            office.reaching.as_ref()
        ),
        (None, None, None)
    );
    // Its server can't be reached: the cards stay, greyed, with one quiet line under them.
    scene.disconnected("timed out");
    scene.connecting();
    let down = scene.office(utc());
    assert!(down.coworkers[0].unheard);
    assert_eq!(
        down.reaching.map(|r| r.state),
        Some(ReachingState::Unreachable)
    );
    // Reached, and who's in its room said: John as his server says him, not greyed.
    connected(&mut scene);
    scene.hears(&[":s 315 me #api :End of WHO list"]);
    let heard = scene.office(utc());
    assert!(!heard.coworkers[0].unheard && !heard.coworkers[0].state.is_empty());
    assert!(heard.count.is_some() && heard.reaching.is_none());
}

#[test]
fn before_its_server_answers_a_coworkers_page_says_its_job_from_the_hosts_staff() {
    // The host names each coworker's jobs but hands on none of their definitions.
    let coworker = |name: &str, job: &str| Coworker {
        brief: None,
        triggers: Vec::new(),
        reports: Vec::new(),
        template: None,
        name: name.into(),
        shown_name: None,
        jobs: vec![job.into()],
        repository: None,
        picture: None,
        hue: None,
        added_by: None,
        hired: Some(1_761_523_200),
        seats: 1,
    };
    let mut scene = Scene::in_api();
    scene.learn_host_staff(Staff {
        former: Vec::new(),
        coworkers: vec![coworker("john", "fixer"), coworker("ada", "release-notes")],
        jobs: Vec::new(),
    });
    // A ready-made job reads from its name, as once the server has said (the design review,
    // 1 Dec 2026: "No job yet" under "Fixer · @john").
    let john = scene.desk_page("john", utc()).unwrap();
    let fixer = zirc_proto::coworkers::JobKind::Fixer;
    assert_eq!(
        john.job_line,
        fixer.line(),
        "no role's name before what it does"
    );
    assert_eq!(
        john.about[0].text.split(' ').next(),
        fixer.line().split(' ').next()
    );
    assert!(john.about[0].text.ends_with(&format!("{}.", fixer.wakes())));
    // An office's own job, by its name alone; never as no job.
    let ada = scene.desk_page("ada", utc()).unwrap();
    assert_eq!(ada.job_line, "Release notes");
    assert_eq!(ada.about[0].text, "Release notes");
    for page in [&john, &ada] {
        assert_ne!(page.job_line, super::super::office::NO_JOB);
        assert_ne!(page.about[0].text, super::super::office::NO_JOB);
    }
}

#[test]
fn a_desk_with_words_of_its_own_says_them_whatever_its_role() {
    // Test Maintainer, 5 Dec 2026: its own words and no role read as none. A desk's own
    // words win over its role's (Staff::duty), here as on its server.
    let desk = |name: &str, jobs: Vec<String>, brief: Option<&str>| Coworker {
        brief: brief.map(Into::into),
        triggers: Vec::new(),
        reports: Vec::new(),
        template: None,
        name: name.into(),
        shown_name: None,
        jobs,
        repository: None,
        picture: None,
        hue: None,
        added_by: None,
        hired: Some(1_761_523_200),
        seats: 1,
    };
    let mut scene = Scene::in_api();
    scene.learn_host_staff(Staff {
        former: Vec::new(),
        coworkers: vec![
            desk(
                "tests",
                Vec::new(),
                Some("You make tests fail only for real bugs.\n\nKeep your watch running."),
            ),
            desk(
                "john",
                vec!["fixer".into()],
                Some("- **Fix** master first.\n- Then the rest."),
            ),
            desk("idle", Vec::new(), Some("  ")),
        ],
        jobs: Vec::new(),
    });
    let tests = scene.desk_page("tests", utc()).unwrap();
    assert_eq!(tests.job_line, "You make tests fail only for real bugs.");
    assert_eq!(tests.about[0].label, "What it does");
    assert!(tests.about[0].text.starts_with("You make tests fail"));
    assert!(tests.brief.is_some(), "its words, folded as a role's are");
    let john = scene.desk_page("john", utc()).unwrap();
    assert_eq!(john.job_line, "Fix master first.");
    assert!(john.about[0].text.starts_with("- **Fix** master first."));
    // Blank words are none: it does what it's asked.
    let idle = scene.desk_page("idle", utc()).unwrap();
    assert_eq!(idle.job_line, super::super::office::NO_JOB);
    assert!(idle.brief.is_none());
}

#[test]
fn an_unheard_coworker_with_a_blank_shown_name_is_named_by_its_job_never_blank() {
    let mut scene = Scene::in_api();
    scene.learn_host_staff(Staff {
        former: Vec::new(),
        coworkers: vec![Coworker {
            brief: None,
            triggers: Vec::new(),
            reports: Vec::new(),
            template: None,
            name: "john".into(),
            shown_name: Some(String::new()),
            jobs: vec!["fixer".into()],
            repository: None,
            picture: None,
            hue: None,
            added_by: None,
            hired: Some(1_761_523_200),
            seats: 1,
        }],
        jobs: Vec::new(),
    });
    // A blank shown name is none: the badge is named by its job, said once.
    let office = scene.office(utc());
    let john = &office.coworkers[0];
    assert_eq!(john.name, "Fixer", "{john:?}");
    assert!(!john.label.starts_with(','), "{}", john.label);
}

#[test]
fn a_host_that_knows_no_coworkers_says_so_before_the_server_does() {
    let mut scene = Scene::in_api();
    scene.learn_host_staff(Staff::default());
    let office = scene.office(utc());
    assert!(office.coworkers.is_empty() && office.reaching.is_none());
    assert!(office.no_coworkers.is_some());
}

#[test]
fn an_office_with_no_coworkers_offers_to_hire_one() {
    let mut scene = Scene::in_api();
    // Before its server has said who's there, it's connecting: never an office with none,
    // and no way to add one (the user's office of four read "No coworkers yet", 30 Nov 2026).
    let office = scene.office(utc());
    assert!(office.coworkers.is_empty() && office.no_coworkers.is_none());
    let reaching = office.reaching.unwrap();
    assert_eq!(
        (reaching.state, reaching.line.as_str(), reaching.under),
        (
            ReachingState::Connecting,
            "Connecting to your office…",
            None
        )
    );
    // A connection lost before it was ever heard: its server can't be reached, with what to
    // do, however often the app tries again.
    scene.disconnected("timed out");
    scene.connecting();
    let down = scene.office(utc()).reaching.unwrap();
    assert_eq!(
        (down.state, down.line.as_str(), down.under.is_some()),
        (
            ReachingState::Unreachable,
            "Can't reach the office's server.",
            true
        )
    );
    assert!(scene.office(utc()).no_coworkers.is_none());
    // Reached, and who's in its room said, with no coworker among them: it has none.
    connected(&mut scene);
    scene.hears(&[":s 315 me #api :End of WHO list"]);
    let office = scene.office(utc());
    assert!(office.coworkers.is_empty() && office.count.is_none());
    assert_eq!(office.reaching, None);
    // And stays one with none while the connection is lost again: as last known.
    scene.disconnected("timed out");
    assert!(scene.office(utc()).reaching.is_none());
    // `none yet` beside its heading (the user's choice, 30 Nov 2026).
    let said = office.coworkers_none.as_deref();
    let none = office.no_coworkers.unwrap();
    assert_eq!(
        (none.line.as_str(), none.hire.as_str(), said),
        (
            "No desks yet.",
            "Add a desk",
            Some(super::super::words::NONE_YET)
        )
    );
    assert_eq!(
        hire_page("https://zirc.dev/", "acme"),
        "https://zirc.dev/office/acme/add"
    );
    // Under the core's office page path, which HIRE_PAGE_PATH copies.
    assert!(hire_page("", "acme").starts_with(&zirc_proto::profile::office_page_path("acme")));
}

/// The office, John's desk handing over what he was on and that build 431 woke him at 09:12.
fn john_handed_over() -> Scene {
    let mut scene = office();
    scene.learn_handover(Handover {
        coworker: "john".into(),
        left: None,
        doing: Some("the flaky checkout wait".into()),
        recent: vec![Came {
            woke: woke(serde_json::json!({"what": "build", "by": "ci", "build": "431"})),
            text: String::new(),
            at: past_noon(-168),
        }],
        waiting: Vec::new(),
    });
    scene
}

#[test]
fn a_coworkers_page_says_who_it_is_and_what_its_on() {
    let mut scene = john_handed_over();
    scene.set_org_name(Some("Home"));
    let page = scene.desk_page("John", utc()).unwrap();
    assert_eq!(
        (page.name.as_str(), page.handle.as_str()),
        ("John", "@john · joined 27 Oct")
    );
    // Its page is headed as its badge is.
    assert_eq!(
        (page.office.as_str(), page.badge.as_str()),
        ("Home", "Desk")
    );
    assert_eq!(page.pill, "At desk, idle");
    assert_eq!(page.now.as_deref(), Some("the flaky checkout wait"));
    assert!(page.now_under.unwrap().starts_with("Woke 09:12 · "));
    assert_eq!(page.message, "Message John");
    assert_eq!(
        page.recent
            .iter()
            .map(|came| came.at.as_str())
            .collect::<Vec<_>>(),
        ["09:12"]
    );
    assert!(scene.desk_page("nobody", utc()).is_none());
}

#[test]
fn a_coworkers_page_says_its_job_desk_and_who_hired_it() {
    let page = john_handed_over().desk_page("john", utc()).unwrap();
    let about: Vec<(&str, &str)> = page
        .about
        .iter()
        .map(|row| (row.label.as_str(), row.text.as_str()))
        .collect();
    assert_eq!(about[0].0, "What it does");
    assert!(about[0].1.starts_with("Owns a broken default branch"));
    assert!(
        about[0]
            .1
            .contains(" Wakes on the default branch is broken")
    );
    assert_eq!(
        about[1],
        ("Desk", "Claude Code on henrik's mbp · since 08:02")
    );
    assert_eq!(about[2], ("Added by", "henrik"));
}

#[test]
fn a_coworkers_context_says_its_job_and_desk_in_a_line_each_and_its_buttons() {
    let page = john_handed_over().desk_page("john", utc()).unwrap();
    assert_eq!(page.about_label, "About John");
    assert_eq!(page.title_line, "@john · joined 27 Oct");
    assert_eq!(page.job_heading, "What it does");
    assert!(page.job_line.starts_with("Owns a broken default branch"));
    assert_eq!(page.desk_heading, "Desk");
    assert_eq!(page.desk_line, "Claude Code on henrik's mbp · since 08:02");
    assert_eq!(page.wakes_on_line, None);
    assert_eq!(
        (page.edit.as_str(), page.remove.as_str()),
        ("Edit", "Remove")
    );
}

#[test]
fn an_empty_desks_context_says_so() {
    let julien = julien_waits().desk_page("julien", utc()).unwrap();
    assert_eq!(julien.desk_line, "Empty · 1 waiting");
    // Its mark is its badge's, wherever its desk is said: a muted ring while nobody sits
    // there, a dot in its desk's colour once one does.
    assert_eq!((julien.tone.as_str(), julien.ring), ("muted", true));
    let john = john_handed_over().desk_page("john", utc()).unwrap();
    assert_eq!((john.tone.as_str(), john.ring), (john.desk.tone(), false));
}

/// A seated desk's dot follows its session's watch: the session keeps its seat a while after
/// its watch goes, but it isn't here (the user's choice, 5 Dec 2026: "seated is different
/// from presence").
#[test]
fn a_desk_whose_watch_is_gone_keeps_its_seat_but_is_not_here() {
    let mut scene = office();
    scene.hears(&[&live_away("henrik-mbp", &["cc-1"], &[("cc-1", -5)])]);
    let john = scene.office(utc()).coworkers.remove(0);
    assert_eq!(john.desk, DeskState::Idle, "still seated");
    assert_eq!(john.row.presence, RowPresence::Away);
    // Its watch open again: green.
    scene.hears(&[&live_away("henrik-mbp", &["cc-1"], &[])]);
    assert_eq!(
        scene.office(utc()).coworkers[0].row.presence,
        RowPresence::Here
    );
}

/// A badge's mark is its row's presence, as the sidebar's row draws it, never worked out
/// from its desk's state (the user's word, 1 Dec 2026: "grey for someone at their desk and
/// listening, instead of green"): green while the session at its desk listens, whatever it's
/// doing; as its row says while no watch of its is open; grey with nobody there.
#[test]
fn a_badges_mark_is_its_rows_presence() {
    let mut scene = office();
    // Seated, with no watch heard: green all the same, as its row says (the user's choice, 3
    // Dec 2026, "Green everywhere": a seated desk is green, idle in words only).
    let john = scene.office(utc()).coworkers.remove(0);
    assert_eq!(
        (john.mark.as_str(), john.mark_ring),
        (john.row.tone.as_str(), john.row.ring)
    );
    assert_eq!(john.row.presence, RowPresence::Here);
    // Seated and listening, idle: green, as its row.
    scene.hears(&[&live_away("henrik-mbp", &["cc-1"], &[])]);
    let office = scene.office(utc());
    let john = &office.coworkers[0];
    assert_eq!(john.desk, DeskState::Idle);
    assert_eq!(john.row.presence, RowPresence::Here);
    // Its strip keeps its desk's colour: seated and idle is green, as its row's dot (the
    // user, 2 Dec 2026).
    assert_eq!(john.tone, "ok");
    assert_eq!(
        (john.mark.as_str(), john.mark_ring),
        (RowPresence::Here.tone(), false)
    );
    // Nobody at the desk: grey, as its row.
    let julien = &office.coworkers[1];
    assert_eq!(julien.desk, DeskState::Empty);
    assert_eq!(
        (julien.mark.as_str(), julien.mark_ring),
        (julien.row.tone.as_str(), false)
    );
}

#[test]
fn a_coworkers_row_on_a_phone_says_its_job_its_conversations_age_and_last_line() {
    let mut scene = john_handed_over();
    // A phone's row (mock M2): its job and its conversation's age, its last line, bold while
    // something's new, never a count (the user's choice, 30 Nov 2026: "No counts anywhere").
    scene.hears(&[":john!u@h PRIVMSG me :master is fine again"]);
    let card = scene.office(utc()).coworkers.remove(0);
    // One name on screen: no role in its byline (the user's choice, 1 Dec 2026).
    assert!(!card.byline.contains("Fixer"), "{}", card.byline);
    assert_eq!(card.said.as_deref(), Some("master is fine again"));
    assert!(card.row.bold);
}

#[test]
fn a_coworkers_conversation_says_where_its_desk_is_then_that_its_private() {
    let scene = office();
    assert_eq!(
        scene.header_line("john").unwrap().text,
        "At desk on henrik's mbp · private to you"
    );
    assert_eq!(
        scene.header_line("julien").unwrap().text,
        "Empty, in web · private to you"
    );
}

/// The office, Raj's message waiting at Julien's empty desk since 07:55.
fn julien_waits() -> Scene {
    let mut scene = office();
    scene.learn_handover(Handover {
        coworker: "julien".into(),
        left: None,
        doing: None,
        recent: Vec::new(),
        waiting: vec![Came {
            woke: woke(serde_json::json!({"what": "wrote", "by": "person", "from": "raj"})),
            text: "Checkout button overlaps the total".into(),
            at: past_noon(-245),
        }],
    });
    scene
}

#[test]
fn an_empty_desk_says_what_waits_for_it() {
    let scene = julien_waits();
    assert!(scene.empty_desk("john", utc()).is_none());
    let sheet = scene.empty_desk("julien", utc()).unwrap();
    assert_eq!(sheet.title, "Seat a session at Julien");
    assert_eq!(sheet.under, "Triage · last session ended 11:30");
    assert_eq!(
        sheet.waiting_heading.as_deref(),
        Some("1 waiting for Julien")
    );
    assert_eq!(
        (sheet.waiting[0].at.as_str(), sheet.waiting[0].text.as_str()),
        (
            "07:55",
            "raj wrote to it: Checkout button overlaps the total"
        )
    );
    // Its page says so too.
    let page = scene.desk_page("julien", utc()).unwrap();
    assert_eq!(page.pill, "Empty · 1 waiting");
    assert_eq!(page.about[1].text, "Empty · 1 waiting");
}

/// An empty desk's steps, each as `(done, text)`, its spans' mono parts in backticks.
fn steps(sheet: &EmptyDesk) -> Vec<(bool, String)> {
    sheet
        .steps
        .iter()
        .map(|step| {
            let text = step
                .text
                .iter()
                .map(|span| {
                    if span.mono {
                        format!("`{}`", span.text)
                    } else {
                        span.text.clone()
                    }
                })
                .collect();
            (step.done, text)
        })
        .collect()
}

#[test]
fn an_empty_desk_says_three_steps_the_first_ticked_by_a_machine_of_ours() {
    // me-mbp, ours, is in #api: zirc runs on it.
    let sheet = julien_waits().empty_desk("julien", utc()).unwrap();
    assert_eq!(sheet.steps_heading, "Three steps on your computer:");
    assert_eq!(
        steps(&sheet),
        [
            (true, "Zirc is running on me-mbp".to_owned()),
            (false, "Open Claude Code or Codex in `web`".to_owned()),
            (false, "Tell it:".to_owned()),
        ]
    );
    let running = &sheet.steps[0];
    assert_eq!(running.under.as_deref(), Some("Another computer?"));
    assert_eq!(running.link.as_deref(), Some("Install steps"));
    assert_eq!(running.url.as_deref(), Some(INSTALL_STEPS_URL));
    let say = sheet.steps[2].say.as_ref().unwrap();
    assert_eq!(
        (say.text.as_str(), say.copy.as_str()),
        ("You're Julien. Take your desk.", "Copy")
    );
    assert_eq!(sheet.wait, "Waiting for a session to sit down…");
    assert_eq!(
        (sheet.message.as_str(), sheet.close.as_str()),
        ("Message Julien", "Close")
    );
    assert_eq!(
        sheet.foot,
        "This closes by itself once Julien is seated. Messages you send now wait for it there."
    );
}

#[test]
fn an_empty_desk_says_to_install_zirc_while_no_machine_of_ours_runs_it() {
    let mut scene = julien_waits();
    scene.hears(&[":me-mbp!u@machine/me PART #api"]);
    let sheet = scene.empty_desk("julien", utc()).unwrap();
    let running = &sheet.steps[0];
    assert_eq!(
        steps(&sheet)[0],
        (
            false,
            "Install Zirc and run zircd on your computer".to_owned()
        )
    );
    assert_eq!(running.under, None);
    assert_eq!(running.link.as_deref(), Some("Install steps"));
}

#[test]
fn a_server_that_says_no_staff_shows_the_roles_its_lines_name() {
    let mut scene = Scene::in_api();
    let host = zirc_proto::names::role_host("fixer");
    scene.hears(&[&format!(":fixer!u@{host} JOIN #api")]);
    let office = scene.office(utc());
    assert_eq!(states(&office), [("fixer", "Empty", DeskState::Empty)]);
}

#[test]
fn a_coworkers_card_is_its_office_badge() {
    let mut scene = office();
    scene.set_org_name(Some("Home"));
    let office = scene.office(utc());
    assert_eq!(
        (
            office.name.as_str(),
            office.desk.as_str(),
            office.session_badge.as_str()
        ),
        ("Home", "Desk", "Session")
    );
    let handles: Vec<&str> = office.coworkers.iter().map(|c| c.handle.as_str()).collect();
    // Hired this year says the day; another year says it too.
    assert_eq!(
        handles,
        ["@john · joined 27 Oct", "@julien · joined 3 Dec 2025"]
    );
    // Julien's empty desk says what waits, muted: only a question draws attention.
    let julien = &office.coworkers[1];
    assert_eq!(julien.state, "Empty · 1 waiting");
    assert!(!julien.desk.wants_you());
}

#[test]
fn an_unnamed_coworkers_badge_says_its_job_once_as_its_name() {
    // John came over from the roles: no shown name, his nick his job's.
    let mut standing = standing();
    standing.staff.coworkers[0] = Coworker {
        name: "fixer".into(),
        shown_name: None,
        ..standing.staff.coworkers[0].clone()
    };
    standing.seats[0].role = "fixer".into();
    let mut scene = office();
    scene.learn_standing(standing);
    let office = scene.office(utc());
    let fixer = &office.coworkers[0];
    assert_eq!(fixer.name, "Fixer");
    assert!(fixer.label.starts_with("Fixer, "), "{}", fixer.label);
    // Named, the badge says the name alone.
    let julien = &office.coworkers[1];
    assert_eq!(julien.name, "Julien");
    let page = scene.desk_page("fixer", utc()).unwrap();
    assert_eq!(page.name, "Fixer");
    assert_eq!(
        coworker_web_page("https://zirc.dev/", "acme", "Fixer"),
        "https://zirc.dev/office/acme/coworkers/fixer#name"
    );
}

#[test]
fn a_sessions_badge_says_whose_it_is_its_tool_and_what_its_doing() {
    let mut scene = office();
    let taking = Message {
        name: Some("checkout-form".into()),
        tool: Some(zirc_proto::CLAUDE_CODE.into()),
        ..Message::new(
            "cc-2",
            Event::Text {
                body: "taking: Changing the payment form".into(),
            },
        )
    };
    scene.hears(&[
        &live("henrik-mbp", &["cc-1", "cc-2"], &[]),
        &zirc("henrik-mbp", &taking),
    ]);
    let office = scene.office(utc());
    let desk = &office.sessions[0];
    // Its title names it, as prose, never the short name its watch made up (the user's
    // choice, 29 Nov 2026: "title only").
    assert_eq!(
        (desk.name.as_str(), desk.mono, desk.whose.as_str()),
        ("Changing the payment form", false, "Henrik's · Claude Code")
    );
    // Its `taking:` is a status line, not what it wrote, and its second line never says its
    // title again.
    assert_eq!(desk.said, None);
    assert_eq!(desk.doing, None);
    // A screen reader hears line two whole, its time too, and whose it is once (the iPhone's
    // review, 1 Dec 2026).
    assert_eq!(
        desk.label,
        "Changing the payment form, a session at no desk, now, Henrik's, Claude Code"
    );
    // Whose it is is that line, not the owner's small face on its picture (the user, 28 Nov
    // 2026: "the owner picture in the bottom right corner doesn't look good").
    assert!(
        matches!(&desk.face, Face::Agent { owner, owner_photo: None, .. } if owner.is_empty()),
        "{:?}",
        desk.face
    );
}

#[test]
fn a_session_says_what_it_last_wrote_and_how_long_ago_it_was_active() {
    let mut scene = office();
    let wrote = Message {
        name: Some("checkout-form".into()),
        ..Message::new(
            "cc-2",
            Event::Text {
                body: "Rebased onto **master**\nlanding now".into(),
            },
        )
    };
    // Four minutes before noon, its first line what shows, Markdown's marks gone.
    let said = zirc("henrik-mbp", &wrote);
    scene.hears(&[
        &live("henrik-mbp", &["cc-1", "cc-2"], &[]),
        &format!("@time=2026-10-30T11:56:00.000Z {said}"),
    ]);
    let desk = &scene.office(utc()).sessions[0];
    assert_eq!(desk.said.as_deref(), Some("Rebased onto master"));
    assert_eq!(desk.doing, desk.said);
    // It has no title and is on no task: whose it is and its tool name it (the user's choice, 30
    // Nov 2026), never the name its watch made up, nor its id while whose it is is known.
    assert_eq!((desk.name.as_str(), desk.mono), ("Henrik's session", false));
    assert_eq!(desk.active.as_deref(), Some("4m"));
    // Before it has done anything, no time.
    scene.hears(&[&live("henrik-mbp", &["cc-1", "cc-2", "cc-3"], &[])]);
    let quiet = scene.office(utc()).sessions;
    let cc3 = quiet.iter().find(|d| d.conversation.ends_with("cc-3"));
    assert_eq!(cc3.map(|d| d.active.clone()), Some(None));
}

#[test]
fn a_line_said_at_a_coworkers_desk_is_headed_by_its_name_and_job_with_no_tag() {
    let mut scene = office();
    let seated = Message {
        desk: Some("john".into()),
        tool: Some(zirc_proto::CLAUDE_CODE.into()),
        ..Message::new(
            "cc-1",
            Event::Text {
                body: "on it".into(),
            },
        )
    };
    scene.hears(&[&zirc("henrik-mbp", &seated)]);
    let line = scene.lines("#api", utc(), false).pop().unwrap();
    let speaker = line.speaker.unwrap();
    // Its one name, no role after it (the user's choice, 1 Dec 2026: "Fixer · 19:20").
    assert_eq!(
        (
            speaker.name.as_str(),
            speaker.detail.as_deref(),
            speaker.tag
        ),
        ("John", None, None)
    );
    assert_eq!(speaker.label, "John");
    // A session at no desk says whose it is by its tool, never "agent".
    let hot = Message {
        tool: Some(zirc_proto::CODEX.into()),
        ..Message::new(
            "cc-2",
            Event::Text {
                body: "looking".into(),
            },
        )
    };
    scene.hears(&[&zirc("henrik-mbp", &hot)]);
    let line = scene.lines("#api", utc(), false).pop().unwrap();
    let speaker = line.speaker.unwrap();
    // Untitled, it's named by whose it is, as its row names it, never its id.
    assert_eq!(
        (speaker.name.as_str(), speaker.detail.as_deref()),
        ("Henrik's Codex", None)
    );
}

/// A seated session's push is its desk's, as its lines are: headed by the coworker's one
/// name, with no "your Codex" after it (the one speaker rule). A room shows no commit.
#[test]
fn a_seated_sessions_push_is_headed_by_its_desk() {
    let mut scene = office();
    let seated = |event: Event| Message {
        desk: Some("john".into()),
        name: Some("john".into()),
        tool: Some(zirc_proto::CODEX.into()),
        ..Message::new("cc-1", event)
    };
    let push = seated(Event::Push {
        branch: "fix-login".into(),
        head: "abc1234def".into(),
        forced: false,
        subjects: vec!["Fix the login".into()],
        paths: vec!["src/login.rs".into()],
        base: None,
        lines: std::collections::BTreeMap::new(),
        repo: None,
        on: None,
    });
    {
        let message = push;
        scene.hears(&[&zirc("henrik-mbp", &message)]);
        let line = scene.lines("#api", utc(), false).pop().unwrap();
        let speaker = line.speaker.clone().unwrap();
        assert_eq!(
            (speaker.name.as_str(), speaker.detail.as_deref()),
            ("John", None),
            "{line:?}"
        );
    }
}

/// `message` said by machine `nick` at `hh:mm` on the test's day, to `#api`, or to
/// `#decisions` for a request, which is longer than a line.
pub(super) fn said_at(time: &str, nick: &str, message: &Message) -> String {
    let request = matches!(
        &message.event,
        Event::Custom { kind, .. } if kind == zirc_proto::request::KIND
    );
    let line = if request {
        format!(
            ":{} PRIVMSG {} :{}",
            source(nick),
            zirc_proto::request::CHANNEL,
            zirc_proto::encode_up_to(message, 4096).unwrap()
        )
    } else {
        zirc(nick, message)
    };
    format!("@time=2026-10-30T{time}:00.000Z;msgid=at-{time} {line}")
}

/// cc-9's push of `head` to its branch.
fn pushed(head: &str) -> Message {
    Message::new(
        "cc-9",
        Event::Push {
            branch: "tls".into(),
            head: head.into(),
            forced: false,
            subjects: Vec::new(),
            paths: Vec::new(),
            base: None,
            lines: std::collections::BTreeMap::new(),
            repo: None,
            on: None,
        },
    )
}

pub(super) fn intent(summary: &str) -> Message {
    Message::new(
        "cc-9",
        Event::Intent {
            summary: summary.into(),
            paths: Vec::new(),
            expires: None,
            lasts: None,
            auto: false,
        },
    )
}

/// Our cc-9 at no desk, rotating the TLS certificates since 11:30, which asked us at 11:35
/// whether to revoke last month's.
pub(super) fn tls_asks() -> Scene {
    let mut scene = office();
    scene.hears(&[
        ":me!u@h JOIN #decisions",
        ":me-mbp!u@machine/me JOIN #decisions",
        &live("me-mbp", &["cc-9"], &[]),
    ]);
    let mut revoke = Request::open(
        "me-mbp/1",
        "cc-9",
        "me",
        "Revoke last month's TLS certificate now?",
        "It's revoked",
        "It stays valid",
    );
    revoke.irreversible = true;
    scene.hears(&[
        &said_at("11:30", "me-mbp", &intent("Rotating the TLS certificates")),
        &said_at("11:35", "me-mbp", &Message::new("cc-9", revoke.event())),
    ]);
    scene
}

#[test]
fn a_question_shows_on_its_askers_row_and_opens_there_not_atop_the_office() {
    let scene = tls_asks();
    let office = scene.office(utc());
    let desk = office
        .sessions
        .iter()
        .find(|d| d.conversation == "me-mbp/cc-9")
        .unwrap();
    assert_eq!(
        desk.doing.as_deref(),
        Some("Asked you · Revoke last month's TLS certificate now?")
    );
    let question = desk.question.as_ref().unwrap();
    assert_eq!(question.asked, "Asked you · 25m");
    assert_eq!(
        (question.name.as_str(), question.mono),
        ("Rotating the TLS certificates", false)
    );
    // Named by its task, whose it is goes under it; never the name twice (the design review,
    // 1 Dec 2026).
    assert_eq!(question.under, "Your session");
    assert_eq!(
        (
            question.opens.as_str(),
            question.open.as_str(),
            question.more.as_str()
        ),
        ("me-mbp/cc-9", "Open", "More answers")
    );
    assert_eq!(
        question
            .item
            .buttons
            .iter()
            .map(|b| b.label.as_str())
            .collect::<Vec<_>>(),
        ["Yes", "No"]
    );
    // It's waited on its answer since: nothing to say.
    assert_eq!(question.kept_working, None);
    // Other rows ask nothing.
    assert!(
        office
            .sessions
            .iter()
            .filter(|d| d.conversation != "me-mbp/cc-9")
            .all(|d| d.question.is_none())
    );
    assert!(office.coworkers.iter().all(|c| c.question.is_none()));
}

#[test]
fn an_asking_session_away_long_stays_on_its_row() {
    let mut scene = tls_asks();
    scene.hears(&[&live_away("me-mbp", &[], &[("cc-9", -60)])]);
    let office = scene.office(utc());
    assert!(
        office
            .sessions
            .iter()
            .any(|d| d.conversation == "me-mbp/cc-9")
    );
    assert!(office.sessions_folded.is_empty());
}

#[test]
fn an_opened_question_says_when_its_session_has_kept_working_since() {
    let mut scene = tls_asks();
    // Its intent said again, unchanged: still waiting on us.
    scene.hears(&[&said_at(
        "11:40",
        "me-mbp",
        &intent("Rotating the TLS certificates"),
    )]);
    let kept = |scene: &Scene| {
        scene
            .office(utc())
            .sessions
            .into_iter()
            .find(|d| d.conversation == "me-mbp/cc-9")
            .and_then(|d| d.question)
            .and_then(|q| q.kept_working)
    };
    assert_eq!(kept(&scene), None);
    // A new task: it's moved on, maybe answered in its own tool.
    scene.hears(&[&said_at(
        "11:45",
        "me-mbp",
        &intent("Rotate the staging certificates"),
    )]);
    assert_eq!(
        kept(&scene).as_deref(),
        Some(
            "It has kept working since asking: now on Rotate the staging certificates. If you \
             answered in the session, it'll take this back."
        )
    );
    // And two pushes, the second said in two channels.
    scene.hears(&[
        &said_at("11:50", "me-mbp", &pushed("a1")),
        &said_at("11:52", "me-mbp", &pushed("b2")),
        &said_at("11:52", "me-mbp", &pushed("b2")).replace("msgid=at-11:52", "msgid=again"),
    ]);
    assert_eq!(
        kept(&scene).as_deref(),
        Some(
            "It has kept working since asking: 2 pushes, now on Rotate the staging \
             certificates. If you answered in the session, it'll take this back."
        )
    );
}

#[test]
fn a_session_its_machine_never_named_gets_a_row_for_its_question() {
    let mut scene = office();
    scene.hears(&[
        ":me!u@h JOIN #decisions",
        ":me-mbp!u@machine/me JOIN #decisions",
    ]);
    let revoke = Request::open("me-mbp/1", "cc-4", "me", "Revoke it?", "y", "n");
    scene.hears(&[&said_at(
        "11:35",
        "me-mbp",
        &Message::new("cc-4", revoke.event()),
    )]);
    let office = scene.office(utc());
    let desk = office
        .sessions
        .iter()
        .find(|d| d.conversation == "me-mbp/cc-4")
        .expect("a row for the question");
    assert_eq!(desk.doing.as_deref(), Some("Asked you · Revoke it?"));
}

/// The office with henrik's cc-2 and our cc-9, both online, both changing api/payments.rs.
fn overlapping() -> Scene {
    let mut scene = office();
    scene.hears(&[
        &live("henrik-mbp", &["cc-2"], &[]),
        &live("me-mbp", &["cc-9"], &[]),
        &zirc("henrik-mbp", &working("cc-2", &["api/payments.rs"])),
        &zirc("me-mbp", &working("cc-9", &["api/payments.rs"])),
    ]);
    scene
}

/// A session's id is a row under Branch, and the files it's about to change its Details'
/// Files, which its header counts after its task, never their paths (newcomer
/// simplification 4, the user's choices, 5 Dec 2026).
#[test]
fn a_sessions_column_has_its_id_and_files_which_its_header_counts() {
    let mut scene = overlapping();
    let intent = Event::Intent {
        summary: "payments retry".into(),
        paths: vec!["api/payments.rs".into(), "api/retry.rs".into()],
        expires: None,
        lasts: Some(86_400),
        auto: false,
    };
    scene.hears(&[&said_at("11:41", "me-mbp", &Message::new("cc-9", intent))]);
    let Some(Context::Desk { page, .. }) = scene.context("me-mbp/cc-9", utc()) else {
        panic!("our cc-9 is at no desk");
    };
    assert_eq!(
        (page.session_label.as_str(), page.session.as_str()),
        ("Session id", "cc-9")
    );
    assert!(!page.lead.contains("cc-9"), "{}", page.lead);
    assert_eq!(page.files_heading, "Files");
    assert_eq!(page.files, ["api/payments.rs", "api/retry.rs"]);
    // Named by its task, its header's line counts its files alone: never its name again (the
    // design review, 5 Dec 2026).
    assert_eq!(
        scene.header_line("me-mbp/cc-9").unwrap().text,
        "Changing 2 files"
    );
}

#[test]
fn a_sessions_column_says_whose_its_branch_whom_it_meets_and_what_it_did_never_its_title() {
    let mut scene = overlapping();
    let push = Event::Push {
        branch: "payments".into(),
        head: "66252f2a9".into(),
        forced: false,
        subjects: Vec::new(),
        paths: Vec::new(),
        base: None,
        lines: std::collections::BTreeMap::new(),
        repo: None,
        on: None,
    };
    scene.hears(&[
        &said_at("11:40", "me-mbp", &Message::new("cc-9", push)),
        &landed("me-mbp", "cc-9", "11686"),
    ]);
    let Some(Context::Desk { page, .. }) = scene.context("me-mbp/cc-9", utc()) else {
        panic!("our cc-9 is at no desk");
    };
    // Whose it is and where, never its title, which its header has.
    assert!(
        page.lead.starts_with("Your session") && page.lead.contains("on "),
        "{}",
        page.lead
    );
    assert_eq!(
        (page.session.as_str(), page.copy.as_str()),
        ("cc-9", "Copy session id")
    );
    // Its last push, when and its head short, and how its landing stands, in its tone.
    let rows: Vec<(&str, &str)> = page
        .branch
        .iter()
        .map(|r| (r.label.as_str(), r.text.as_str()))
        .collect();
    assert!(rows.contains(&("Last push", "11:40 · 66252f2")), "{rows:?}");
    assert!(
        rows.contains(&("Landing", "Build 11686 passed")),
        "{rows:?}"
    );
    assert_eq!(page.landing_tone.as_deref(), Some("ok"));
    // Henrik's cc-2 in the same file, and how the two stand, and it opens.
    let [meet] = page.meets.as_slice() else {
        panic!("one session met: {:?}", page.meets);
    };
    assert_eq!(
        (meet.opens.as_str(), meet.under.as_str()),
        ("henrik-mbp/cc-2", "Different lines, no conflict.")
    );
    // What it did, newest first, one line each.
    assert!(!page.recent.is_empty() && page.recent.len() <= 5);
}

#[test]
fn the_office_counts_who_is_working_and_a_desk_says_what_an_overlap_agreed() {
    let mut scene = overlapping();
    let office = scene.office(utc());
    // Both online and on something: the header and the sessions count them. An overlap
    // is no health warning: no app shows a notice of one (the user's word, 3 Dec 2026).
    assert_eq!(office.working.as_deref(), Some("2 working"));
    assert_eq!(office.sessions_count.as_deref(), Some("2 working"));
    assert!(!scene.office_health(&office).line.contains("overlap"));

    // One of them says they settled it: the desk's page says what they agreed.
    let settled = zirc_proto::woke::Settled {
        first: zirc_proto::woke::Side {
            machine: "henrik-mbp".into(),
            session: "cc-2".into(),
            name: None,
        },
        second: zirc_proto::woke::Side {
            machine: "me-mbp".into(),
            session: "cc-9".into(),
            name: None,
        },
        paths: vec!["api/payments.rs".into()],
        same_lines: true,
        agreed: zirc_proto::woke::Agreed::Order,
    };
    // Said in #api as the sessions' room has it: its event as heard.
    let at = scene.position("#api").unwrap();
    let mut entry = scene.conversations[at].entries.last().unwrap().clone();
    entry.from = "me-mbp".into();
    entry.kind = EntryKind::Zirc(Message::new("cc-9", settled.event()));
    scene.conversations[at].entries.push(entry);
    let Some(Context::Desk { page, .. }) = scene.context("me-mbp/cc-9", utc()) else {
        panic!("our cc-9 is at no desk");
    };
    assert_eq!(
        page.meets[0].under,
        "Agreed: cc-2 lands first; cc-9 rebases onto it."
    );
}

#[test]
fn an_empty_desks_row_offers_seat_and_every_coworker_has_its_menu() {
    let office = office().office(utc());
    let julien = office
        .coworkers
        .iter()
        .find(|c| c.nick == "julien")
        .unwrap();
    assert_eq!(julien.seat.as_deref(), Some("Take a desk"));
    // An empty desk's menu too: Message, Edit, Remove (the user's choice, 30 Nov 2026).
    assert!(julien.menu.is_some());
    let john = office.coworkers.iter().find(|c| c.nick == "john").unwrap();
    assert!(john.seat.is_none() && john.menu.is_some());
    // Nothing's on anything yet.
    assert!(office.working.is_none());
}

#[test]
fn messages_lists_people_then_coworkers_and_says_where_sessions_went() {
    let mut scene = office();
    let said = Message::new(
        "cc-9",
        Event::Text {
            body: "done".into(),
        },
    );
    scene.hears(&[
        ":bob!u@h PRIVMSG me :hey",
        ":john!u@role/john PRIVMSG me :fixed it",
        &line_from("me-mbp", "me", &said).to_string(),
    ]);
    let page = scene.messages_page();
    let names = |rows: &[crate::chat::ListRow]| -> Vec<String> {
        rows.iter().map(|row| row.name.clone()).collect()
    };
    assert_eq!(page.people_heading, "People");
    assert_eq!(names(&page.people), ["bob"]);
    assert_eq!(page.coworkers_heading, "Desks");
    assert_eq!(names(&page.coworkers), ["john"]);
    let desks = page
        .desks
        .expect("our session's conversation went to its desk");
    assert_eq!(
        (desks.text.as_str(), desks.link.as_str()),
        (
            "Your sessions' conversations are on their desks",
            "Office ›"
        )
    );
}

/// CI's word that `session` on `machine` landed as `build`, in #api.
fn landed(machine: &str, session: &str, build: &str) -> String {
    let event = Event::Custom {
        kind: zirc_proto::ci::LANDING_KIND.into(),
        data: serde_json::json!({
            "landing": format!("monorepo/{build}"),
            "build": build,
            "session": session,
            "machine": machine,
            "state": "passed",
        }),
        text: format!("landed build {build}"),
    };
    zirc("zirc-ci", &Message::new("ci", event))
}

#[test]
fn activity_says_what_changed_for_us_our_landings_folded_past_three() {
    let mut scene = office();
    scene.hears(&[
        &landed("me-mbp", "cc-9", "433"),
        &landed("henrik-mbp", "cc-2", "434"),
        ":bob!u@h PRIVMSG #api :me: main's red, and your agent's on it",
    ]);
    let page = scene.activity_page(utc());
    assert_eq!(
        (page.title.as_str(), page.under.as_str()),
        ("Activity", "What changed for you")
    );
    let rows: Vec<(ChangeKind, String, String)> = page.days[0]
        .rows
        .iter()
        .map(|row| (row.kind, row.lead.clone(), row.rest.clone()))
        .collect();
    // Henrik's landing isn't ours; said at one moment, ours comes first.
    assert_eq!(
        rows,
        [
            (ChangeKind::Landed, "cc-9".into(), " landed".into()),
            (
                ChangeKind::Mention,
                "bob".into(),
                " mentioned you in #api".into()
            ),
        ]
    );
    assert_eq!(page.days[0].heading, "Today");

    scene.hears(&[
        &landed("me-mbp", "cc-8", "435"),
        &landed("me-mbp", "cc-7", "436"),
    ]);
    let page = scene.activity_page(utc());
    let folded = page.days[0]
        .rows
        .iter()
        .find(|row| row.kind == ChangeKind::Landed)
        .unwrap();
    assert_eq!(folded.lead, "3 of your sessions");
    assert_eq!(folded.under.as_deref(), Some("cc-9, cc-8, cc-7"));
}

#[test]
fn you_lists_our_machines_with_their_zircd_and_the_empty_desks_to_seat() {
    let mut scene = office();
    let said = |version: &str, newer: Option<&str>| Message {
        level: Some(zirc_proto::Level::Debug),
        ..Message::new(
            zirc_proto::NO_SESSION,
            Live {
                sessions: vec!["cc-9".into(), "cc-8".into()],
                version: Some(version.into()),
                newer: newer.map(str::to_owned),
                ..Default::default()
            }
            .event(),
        )
    };
    scene.hears(&[
        &zirc("me-mbp", &said("0.1.72", Some("0.1.73"))),
        &zirc("henrik-mbp", &said("0.1.73", None)),
    ]);
    let page = scene.you_page();
    assert_eq!(page.machines_heading, "Your machines");
    // Ours alone, henrik's mbp being his.
    let [mbp] = page.machines.as_slice() else {
        panic!("one machine of ours: {:?}", page.machines);
    };
    assert_eq!(mbp.under, "zirc 0.1.72 · 2 sessions");
    assert_eq!(mbp.update.as_deref(), Some("update to 0.1.73"));
    assert_eq!(
        page.update.as_ref().map(|u| u.text.as_str()),
        Some("zirc update")
    );
    // Julien's desk is empty: the sentence that seats a session, to copy.
    let [julien] = page.seats.as_slice() else {
        panic!("one empty desk: {:?}", page.seats);
    };
    assert_eq!(julien.under, "Triage · Empty");
    assert_eq!(julien.sentence.text, "You're Julien. Take your desk.");
}

#[test]
fn the_offices_people_are_the_others_the_person_themself_in_its_foot() {
    let mut scene = office();
    scene.hears(&[
        ":me!u@h JOIN #agents",
        ":henrik!u@h JOIN #agents",
        ":henrik-mbp!u@machine/henrik JOIN #agents",
        ":andre!u@h JOIN #agents",
        ":andre!u@h AWAY :lunch",
        ":zirc-ci!u@h JOIN #agents",
    ]);
    let office = scene.office(utc());
    assert_eq!(office.people_heading, "People");
    // CI says things in the office's room; it isn't one of its people.
    let people: Vec<(&str, Option<&str>, bool)> = office
        .people
        .iter()
        .map(|p| (p.nick.as_str(), p.you.as_deref(), p.here))
        .collect();
    // Never the person themself, who's in the sidebar's foot (the user's choice, 30 Nov 2026).
    let me = office.me.as_ref().unwrap();
    assert_eq!((me.nick.as_str(), me.you.as_deref()), ("me", Some("you")));
    assert_eq!(people, [("henrik", None, true), ("andre", None, false)]);
    assert_eq!(office.people[1].line, "Away: lunch");
}

#[test]
fn someone_outside_the_rooms_who_writes_is_one_of_the_offices_people() {
    let mut scene = office();
    scene.hears(&[
        ":me!u@h JOIN #agents",
        ":henrik!u@h JOIN #agents",
        ":henrik!u@h JOIN #general",
        ":me!u@h JOIN #general",
        ":dana!u@h JOIN #general",
        // Dana is in a room of ours but not #agents; Olga is in none: both wrote.
        ":dana!u@h PRIVMSG me :hi",
        ":olga!u@h PRIVMSG me :hello from outside",
        // Henrik's machine, its session and CI write too: none is a person.
        ":henrik-mbp!u@machine/henrik PRIVMSG me :built",
        ":zirc-ci!u@h PRIVMSG me :passed",
    ]);
    // A conversation the person opened, before anyone wrote in it, is no one yet: a coworker
    // just added is such a one until the office's staff says so.
    scene.open("ada");
    let office = scene.office(utc());
    let people: Vec<(&str, bool)> = office
        .people
        .iter()
        .map(|p| (p.nick.as_str(), p.here))
        .collect();
    // Here as a room says, where one does; the server says nothing of anyone else.
    assert_eq!(people, [("dana", true), ("henrik", true), ("olga", false)]);
    assert_eq!(office.people[2].standing, "Offline");
}

#[test]
fn a_conversation_opened_with_someone_connected_lists_them_before_they_write() {
    let mut scene = office();
    scene.hears(&[":me!u@h JOIN #agents"]);
    // Opening it asks the server who's there.
    assert!(scene.open("olga").iter().any(|l| l.command == "WHOIS"));
    // A coworker's host says it's no person, and someone offline isn't known yet.
    scene.open("ada");
    scene.open("bo");
    scene.hears(&[
        ":srv 311 me olga u h * :Olga Berg",
        &format!(
            ":srv 311 me ada u {} * :Ada",
            zirc_proto::names::role_host("ada")
        ),
        ":srv 401 me bo :No such nick/channel",
    ]);
    let people = |scene: &Scene| {
        scene
            .office(utc())
            .people
            .iter()
            .map(|p| (p.nick.clone(), p.here))
            .collect::<Vec<_>>()
    };
    assert_eq!(people(&scene), [("olga".to_owned(), true)]);
    // Her face says so too, in the conversation's header as on her row.
    assert_eq!(scene.standing("olga").presence(), Presence::Here);
    // Renamed, she's the same person, still connected.
    scene.hears(&[":olga!u@h NICK olga_b"]);
    assert_eq!(people(&scene), [("olga_b".to_owned(), true)]);
    // Gone from the server before writing, she's no one again.
    scene.hears(&[":olga_b!u@h QUIT :bye"]);
    assert!(people(&scene).is_empty());
    assert_eq!(scene.standing("olga_b").presence(), Presence::Gone);
}

#[test]
fn an_empty_part_says_none_yet_and_people_invite_while_nobody_else_is_there() {
    let mut scene = office();
    scene.hears(&[":me!u@h JOIN #agents"]);
    let office = scene.office(utc());
    // Nobody else, no sessions: People asks someone in, or says none yet where it can't, and the
    // sessions say none yet.
    assert!(office.invite);
    assert_eq!(
        office.people_none.as_deref(),
        Some(super::super::words::NONE_YET)
    );
    assert_eq!(
        office.sessions_none.as_deref(),
        Some(super::super::words::NONE_YET)
    );
    // Someone else, at no desk: no invite, no none yet.
    scene.hears(&[
        ":henrik!u@h JOIN #agents",
        ":henrik-mbp!u@machine/henrik JOIN #agents",
    ]);
    let office = scene.office(utc());
    assert!(!office.invite);
    // Coworkers say none yet exactly when the office says it has none.
    assert_eq!(
        office.coworkers_none.is_some(),
        office.no_coworkers.is_some()
    );
}

#[test]
fn a_coworkers_wake_is_headed_by_its_name_never_its_nick() {
    let scene = office();
    // John's desk is held by henrik-mbp's cc-1 (standing()).
    let ci = woke(serde_json::json!({"what": "build", "by": "ci", "build": "431"}));
    let callout = scene.woke_callout(&ci, "henrik-mbp", "cc-1", "#api");
    // Its name as the office shows it (the journeys, 1 Dec 2026: "woke john").
    assert!(callout.label.contains("John"), "{}", callout.label);
    assert!(!callout.label.contains("john"), "{}", callout.label);
}

#[test]
fn a_handle_a_desk_once_had_is_no_person_for_what_it_wrote() {
    let mut scene = office();
    let mut standing = standing();
    standing.staff.former = vec!["lisa".into(), "tess".into()];
    scene.learn_standing(standing);
    scene.hears(&[
        ":me!u@h JOIN #agents",
        // What Lisa wrote as a desk, kept in a conversation until its server deletes it.
        ":lisa!u@h PRIVMSG me :reviewed it",
        ":olga!u@h PRIVMSG me :hello from outside",
    ]);
    let nicks = |scene: &Scene| -> Vec<String> {
        let people = scene.office(utc()).people;
        people.into_iter().map(|p| p.nick).collect()
    };
    // The user's People list, 5 Dec 2026: lisa and tess, desks long removed, among its people.
    assert_eq!(nicks(&scene), ["olga"]);
    // Someone connected under the name now is a person as anyone: names stay free to take.
    scene.hears(&[":tess!u@h JOIN #agents"]);
    assert_eq!(nicks(&scene), ["tess", "olga"]);
}

#[test]
fn offline_the_office_keeps_its_people_as_last_seen_and_the_person_is_offline() {
    let mut scene = office();
    scene.hears(&[
        ":me!u@h JOIN #agents",
        ":henrik!u@h JOIN #agents",
        ":andre!u@h JOIN #agents",
    ]);
    scene.disconnected("timed out");
    let office = scene.office(utc());
    // Everyone else as last seen, never the invite row alone (the journeys, 1 Dec 2026).
    let nicks: Vec<&str> = office.people.iter().map(|p| p.nick.as_str()).collect();
    assert_eq!(nicks, ["andre", "henrik"]);
    assert!(!office.invite);
    // The person themself is gone from the server: never the green dot, and connecting again.
    let me = office.me.as_ref().unwrap();
    assert_eq!(me.presence, RowPresence::Offline);
    assert_eq!(me.standing, crate::connection::CONNECTING);
}

/// The person's own row at the sidebar's foot says "Connecting…" until the server lists them,
/// then how they stand (the user's choice, 1 Dec 2026 evening): the core's words for every app.
#[test]
fn your_own_row_says_connecting_until_the_server_lists_you() {
    let mut scene = office();
    // Connected and listed: how they stand.
    let me = scene.office(utc()).me.unwrap();
    assert_eq!(
        (me.standing.as_str(), me.presence),
        (super::super::office::HERE, RowPresence::Here)
    );
    // Not connected, as before the first connection or while reconnecting: Connecting…, still
    // theirs, never the green dot.
    scene.disconnected("timed out");
    let me = scene.office(utc()).me.unwrap();
    assert_eq!(
        (me.standing.as_str(), me.you.is_some()),
        (crate::connection::CONNECTING, true)
    );
    assert_ne!(me.presence, RowPresence::Here);
}

#[test]
fn offline_the_office_keeps_its_coworkers_as_last_seen() {
    let mut scene = office();
    let before = scene.office(utc());
    assert!(!before.coworkers.is_empty());
    scene.disconnected("timed out");
    let office = scene.office(utc());
    // As last seen, never "none yet" (the release gate, 1 Dec 2026).
    assert_eq!(office.coworkers.len(), before.coworkers.len());
    assert_eq!(office.coworkers_none, None);
}

#[test]
fn a_coworker_the_host_just_added_shows_though_the_server_has_answered() {
    // The server has said who's there: John and Julien (standing()).
    let mut scene = office();
    let before: Vec<String> = scene
        .office(utc())
        .coworkers
        .iter()
        .map(|c| c.name.clone())
        .collect();
    // zirc.dev adds Ada; the server hasn't said her yet.
    let mut host = standing().staff;
    host.coworkers
        .push(coworker("ada", "Ada", Some("fixer"), "char-03"));
    scene.learn_host_staff(host);
    let names: Vec<String> = scene
        .office(utc())
        .coworkers
        .iter()
        .map(|c| c.name.clone())
        .collect();
    // At once, by her name, never her nick (the states' pictures, 1 Dec 2026).
    assert_eq!(names.len(), before.len() + 1);
    assert!(names.contains(&"Ada".to_owned()), "{names:?}");
}

#[test]
fn a_persons_mark_stands_by_the_rule_a_sessions_does() {
    let mut scene = office();
    scene.hears(&[
        ":me!u@h JOIN #agents",
        ":henrik!u@h JOIN #agents",
        ":andre!u@h JOIN #agents",
        ":andre!u@h AWAY :lunch",
        // Raj's machine is here, Raj himself not: gone from the server.
        ":raj-mbp!u@machine/raj JOIN #agents",
    ]);
    let office = scene.office(utc());
    let marks: Vec<(&str, RowPresence, &str, bool, bool)> = office
        .people
        .iter()
        .map(|p| {
            (
                p.nick.as_str(),
                p.presence,
                p.tone.as_str(),
                p.ring,
                p.dimmed,
            )
        })
        .collect();
    // Here a green dot, away a grey ring, gone a solid grey dot with the face dimmed (the
    // user's rule, 30 Nov 2026), as a session's row says them.
    assert_eq!(
        marks,
        [
            ("henrik", RowPresence::Here, "presence-here", false, false),
            ("andre", RowPresence::Away, "presence-away", true, false),
            ("raj", RowPresence::Offline, "presence-gone", false, true),
        ]
    );
    let me = office.me.as_ref().unwrap();
    assert_eq!(me.presence, RowPresence::Here);
    // Gone from the server is never said "away": that's what Ana said herself.
    let standing: Vec<&str> = office.people.iter().map(|p| p.standing.as_str()).collect();
    assert_eq!(standing, ["Here", "Away: lunch", "Offline"]);
}

#[test]
fn a_coworkers_page_says_its_day_and_what_wakes_it() {
    let mut standing = standing();
    standing.seats[0].wakes_on = vec!["A message to John".into(), "master breaking".into()];
    standing.seats[0].woke_today = 2;
    let mut scene = office();
    scene.learn_standing(standing);
    let page = scene.desk_page("john", utc()).unwrap();
    assert_eq!(page.wakes_on_heading, "Wakes on");
    assert_eq!(page.wakes_on, ["A message to John", "master breaking"]);
    assert_eq!(page.today_heading, "Today");
    // Sentences, the wakes' with the link that says what a wake is (newcomer simplification
    // 3, the user's choice, 5 Dec 2026).
    let today: Vec<(&str, Option<&str>)> = page
        .today
        .iter()
        .map(|line| (line.text.as_str(), line.explain.as_deref()))
        .collect();
    assert_eq!(
        today,
        [
            ("Woke 2 times today", Some("what's a wake?")),
            ("No questions waiting for you", None)
        ]
    );
    // The link shows zirc-proto's six words, the wake's marked.
    assert_eq!(page.glossary.title, "Zirc in six words");
    let words: Vec<&str> = page
        .glossary
        .terms
        .iter()
        .map(|t| t.word.as_str())
        .collect();
    assert_eq!(
        words,
        ["Office", "Desk", "Session", "Room", "Wake", "Landing"]
    );
    let marked: Vec<&str> = page
        .glossary
        .terms
        .iter()
        .filter(|t| t.marked)
        .map(|t| t.word.as_str())
        .collect();
    assert_eq!(marked, ["Wake"]);
    // Beside its conversation (mock M1): what wakes it in one line.
    assert_eq!(
        page.wakes_on_line.as_deref(),
        Some("A message to John · master breaking")
    );
}

#[test]
fn a_coworkers_wakes_today_are_what_the_server_says_of_its_seat() {
    let mut standing = standing();
    standing.seats[0].woke_today = 1;
    let mut scene = office();
    scene.learn_standing(standing);
    let wakes = |scene: &Scene| {
        scene.desk_page("john", utc()).unwrap().today[0]
            .text
            .clone()
    };
    assert_eq!(wakes(&scene), "Woke once today");
    // A wake line in a room counts no more: zircd says none since 3 Dec 2026.
    let line = woke(serde_json::json!({"what": "message", "by": "person", "role": "john"}));
    scene.hears(&[&said_at(
        "12:30",
        "henrik-mbp",
        &Message::new("cc-1", line.event()),
    )]);
    assert_eq!(wakes(&scene), "Woke once today");
}

/// A coworker's day counts every wake its Recent wakes lists, once the office's server has said
/// them: its seat's count leaves out what zircd woke it for itself, as being named in a post
/// (design review, 3 Dec 2026: "N wakes today" read fewer than the list beside it).
#[test]
fn a_coworkers_wakes_today_count_what_its_recent_wakes_list() {
    use zirc_proto::push::{PUSHER, Said, TAG, WakeSeen};
    let mut standing = standing();
    standing.seats[0].woke_today = 1;
    let mut scene = office();
    scene.learn_standing(standing);
    let now = (scene.clock)().timestamp_millis();
    let wake = |n: usize, why: &str, minutes: i64| WakeSeen {
        at_ms: now - minutes * 60_000,
        wake: zirc_proto::activity::Wake {
            id: format!("w{n}"),
            why: why.into(),
            kind: "text".into(),
            level: None,
            line: None,
            automatic: false,
            desk: None,
            wrote: None,
        },
    };
    let said = Said::Wakes {
        machine: "henrik-mbp".into(),
        session: "cc-1".into(),
        wakes: vec![
            wake(1, "mention", 1),
            wake(2, "direct", 2),
            wake(3, "overlap", 3),
        ],
    };
    scene.hears(&[&format!("@{TAG}={} :{PUSHER}!u@h TAGMSG me", said.tag())]);
    let page = scene.desk_page("john", utc()).unwrap();
    assert_eq!(page.today[0].text, "Woke 3 times today");
}

#[test]
fn a_coworkers_work_is_what_its_session_took_on_and_how_each_ended() {
    let mut scene = office();
    scene.learn_standing(standing());
    // Before its session says anything it took on: what's missing, in words, and no rows.
    let page = scene.desk_page("john", utc()).unwrap();
    assert!(page.work.is_empty() && page.work_empty.is_some());
    // It took a task on, then CI said its landing failed, then that it landed: one row, the
    // landing's state in its tone, its build to open.
    let landing = |state: &str, time: &str| {
        let event = Event::Custom {
            kind: zirc_proto::ci::LANDING_KIND.into(),
            data: serde_json::json!({
                "build": "11686",
                "session": "cc-1",
                "machine": "henrik-mbp",
                "state": state,
                "url": "https://zirc.dev/builds/11686",
            }),
            text: format!("build 11686 {state}"),
        };
        said_at(time, "zirc-ci", &Message::new("ci", event))
    };
    scene.hears(&[
        &said_at(
            "12:10",
            "henrik-mbp",
            &Message::new(
                "cc-1",
                Event::Text {
                    body: "taking: the flaky checkout wait".into(),
                },
            ),
        ),
        &landing("failed", "12:20"),
    ]);
    let page = scene.desk_page("john", utc()).unwrap();
    let [row] = page.work.as_slice() else {
        panic!("one task: {:?}", page.work);
    };
    assert_eq!((row.tone.as_str(), row.link.is_some()), ("warning", true));
    scene.hears(&[&landing("passed", "12:40")]);
    let page = scene.desk_page("john", utc()).unwrap();
    assert_eq!(page.work[0].tone, "ok");
    assert_eq!(page.work_empty, None);
    // With nobody at its desk, it says so rather than guess.
    assert!(
        julien_waits()
            .desk_page("julien", utc())
            .unwrap()
            .work_empty
            .is_some()
    );
}

#[test]
fn a_desk_names_its_repository_only_while_the_office_has_several() {
    let page = office().desk_page("john", utc()).unwrap();
    assert_eq!(
        page.about[1].text,
        "Claude Code on henrik's mbp · since 08:02"
    );
    let mut standing = standing();
    standing.seats[1].repository = "api".into();
    let mut scene = office();
    scene.learn_standing(standing);
    let john = scene.desk_page("john", utc()).unwrap();
    assert_eq!(
        john.about[1].text,
        "Claude Code on henrik's mbp, in web · since 08:02"
    );
    let julien = scene.desk_page("julien", utc()).unwrap();
    assert_eq!(julien.about[1].text, "Empty · 1 waiting · in api");
}

#[test]
fn a_coworkers_page_says_the_branches_its_desk_is_changing() {
    let mut scene = office();
    assert!(scene.desk_page("john", utc()).unwrap().in_flight.is_empty());
    let event = zirc_proto::Event::Working {
        paths: vec!["a.rs".into(), "b.rs".into()],
        continued: false,
        worktree: Some("checkout".into()),
        branch: Some("fix-checkout".into()),
        part: Some([1, 1]),
        base: None,
        committed: Vec::new(),
    };
    scene.hears(&[&zirc("henrik-mbp", &Message::new("cc-1", event))]);
    let page = scene.desk_page("john", utc()).unwrap();
    assert_eq!(page.in_flight_heading, "In-flight work");
    let rows: Vec<(&str, bool, &str, &str)> = page
        .in_flight
        .iter()
        .map(|r| (r.name.as_str(), r.mono, r.state.as_str(), r.tone.as_str()))
        .collect();
    assert_eq!(rows, [("fix-checkout", true, "2 files changing", "signal")]);
}

#[test]
fn a_wake_or_a_settled_overlap_in_a_room_leaves_it_read() {
    let mut scene = office();
    // Nobody's looking, so what comes in the room shown counts too.
    let _ = scene.set_looking(false);
    let wake = woke(
        serde_json::json!({"what": "build", "by": "ci", "build": "612", "state": "failed", "branch": "main"}),
    );
    let settled = zirc_proto::woke::Settled {
        first: zirc_proto::woke::Side {
            machine: "henrik-mbp".into(),
            session: "cc-2".into(),
            name: None,
        },
        second: zirc_proto::woke::Side {
            machine: "me-mbp".into(),
            session: "cc-9".into(),
            name: None,
        },
        paths: vec!["api/payments.rs".into()],
        same_lines: false,
        agreed: zirc_proto::woke::Agreed::Order,
    };
    let long = |message: &Message| {
        format!(
            ":{} PRIVMSG #api :{}",
            source("henrik-mbp"),
            zirc_proto::encode_up_to(message, 4096).unwrap()
        )
    };
    scene.hears(&[
        &long(&Message::new("cc-2", wake.event())),
        &long(&Message::new("cc-2", settled.event())),
    ]);
    // Neither is anything to read: the room isn't bold, nor counted.
    assert!(!scene.is_unread("#api"));
    // Someone saying something is.
    scene.hears(&[":bob!u@h PRIVMSG #api :hello"]);
    assert!(scene.is_unread("#api"));
}

/// An office's own role with a long brief: its structure drawn, its numbered steps a list and
/// its Bazel targets in mono, its first lines shown and the rest under `5 more lines` (the user's
/// choice, 2 Dec 2026, "Format + fold", of Tess's journeys brief).
#[test]
fn a_long_brief_is_drawn_as_written_and_folds_after_its_first_lines() {
    use crate::chat::{RichBlock, SHOW_LESS};
    let brief = "Keeps every user journey played and honest on every surface.\n\n\
        Each day, on the default branch:\n\
        1. Run the runners: //web:journeys and //oss/web:journeys.\n\
        2. Build the grid and the board.\n\
        3. Compare with the grid before.\n\
        4. Read the sign-offs: `bazel run //ops:journeys -- --all`.";
    let mut scene = Scene::in_api();
    scene.learn_host_staff(Staff {
        former: Vec::new(),
        coworkers: vec![Coworker {
            jobs: vec!["journeys".into()],
            ..coworker("tess", "Tess", None, "char-05")
        }],
        jobs: vec![Job {
            brief: brief.into(),
            ..job("journeys")
        }],
    });
    let page = scene.desk_page("tess", utc()).unwrap();
    let folded = page.brief.expect("its brief");
    assert_eq!(folded.more.as_deref(), Some("5 more lines"));
    // Short on a phone too: its first paragraph, or a short line and the next.
    assert!(folded.blocks.len() <= 2, "{:#?}", folded.blocks);
    scene.toggle_more(&folded.key, folded.open);
    let open = scene.desk_page("tess", utc()).unwrap().brief.unwrap();
    assert_eq!(open.more.as_deref(), Some(SHOW_LESS));
    assert!(open.blocks.len() > folded.blocks.len() || open.blocks != folded.blocks);
    assert!(
        open.blocks
            .iter()
            .any(|block| matches!(block, RichBlock::Items { .. }))
    );
    assert!(format!("{:?}", open.blocks).contains("//web:journeys"));
    // A target inside a command in backticks stays in the command's one code span.
    assert!(format!("{:?}", open.blocks).contains("\"bazel run //ops:journeys -- --all\""));
}

/// The office's server saying its desks changed has the app read the office again, once,
/// and is no line of any conversation (the user's rule, 5 Dec 2026: lookups are
/// event-based).
#[test]
fn desks_changed_has_the_office_read_again_once_and_shows_nothing() {
    let mut scene = office();
    let before = scene.lines("#api", utc(), false).len();
    assert!(!scene.office_stale());
    scene.hears(&[&zirc("fixer", &zirc_proto::coworkers::changed())]);
    assert!(scene.office_stale());
    assert!(scene.take_office_stale());
    assert!(!scene.take_office_stale(), "taken once");
    assert_eq!(scene.lines("#api", utc(), false).len(), before, "no line");
}

#[test]
fn a_new_office_says_what_a_desk_and_a_session_are_until_one_sits_or_got_it() {
    let mut scene = Scene::in_api();
    // Before its server has said who sits where: nothing, as it may well be an old office.
    let office = scene.office(utc());
    assert!(office.intro.is_none() && office.desks_about.is_none());
    // Heard, nobody at a desk: the about lines and the intro (newcomer simplification 1).
    connected(&mut scene);
    scene.hears(&[":s 315 me #api :End of WHO list"]);
    let office = scene.office(utc());
    assert_eq!(
        (
            office.desks_about.as_deref(),
            office.sessions_about.as_deref()
        ),
        (
            Some("Standing jobs. A session sits at each one."),
            Some("Claude Code and Codex doing one-off work.")
        )
    );
    let intro = office.intro.unwrap();
    assert_eq!(
        (
            intro.title.as_str(),
            intro.got_it.as_str(),
            intro.add.as_str()
        ),
        ("How this office works", "Got it", "Add a desk")
    );
    // What a desk is, in the glossary's words: one copy.
    assert!(intro.lines[0].starts_with("A desk is a standing job, like Fixer. "));
    assert_eq!(intro.lines.len(), 2);
    assert!(intro.lines.iter().all(|line| !line.contains(';')));
    // Got it puts all of it away; what an app kept gives it back.
    scene.set_intro_done(true);
    assert!(scene.intro_done());
    let office = scene.office(utc());
    assert!(
        office.intro.is_none() && office.desks_about.is_none() && office.sessions_about.is_none()
    );
    scene.set_intro_done(false);
    assert!(scene.office(utc()).intro.is_some());
    // An office where a session sits at a desk needs none of it.
    let office = office_scene_seated();
    assert!(office.intro.is_none() && office.sessions_about.is_none());
}

/// [`office`]'s, with John's desk taken.
fn office_scene_seated() -> Office {
    let mut scene = office();
    connected(&mut scene);
    scene.hears(&[":s 315 me #api :End of WHO list"]);
    scene.office(utc())
}

/// An untitled session's header and cards call it as its row does, never by its id, which
/// goes under it (the design review, 6 Dec 2026: a card titled `cc-5e5510 · bea2`).
#[test]
fn an_untitled_sessions_header_and_cards_call_it_as_its_row_does() {
    let mut scene = office();
    scene.hears(&[&live("henrik-mbp", &["cc-4"], &[])]);
    let now = (scene.clock)();
    let row = scene.office(utc()).sessions.first().unwrap().name.clone();
    assert_eq!(row, "Henrik's session");
    assert_eq!(scene.header_title("henrik-mbp/cc-4"), row);
    let card = scene.session_card("henrik-mbp", "cc-4", now, |at| at.naive_utc());
    assert_eq!(card.title, row);
    assert_eq!(card.ids.as_deref(), Some("henrik-mbp · cc-4"));
    // Nor does a line under it say whose again.
    assert_eq!(card.agent, None);
    let agent = scene.agent_card("henrik-mbp", "cc-4", now);
    assert_eq!(agent.title, row);
    assert_eq!(agent.head_line, "henrik-mbp · cc-4");
    // Never registered and doing nothing said: no `Nothing in progress`, nor where again.
    assert_eq!((agent.now, agent.place, agent.tool), (None, None, None));
}

/// A session named by its task says it once on its cards, as its header does: no Now line nor
/// doing line that only says the title again (the design review, 6 Dec 2026).
#[test]
fn a_session_named_by_its_task_says_it_once_on_its_cards() {
    let mut scene = office();
    let taking = Message::new(
        "cc-9",
        Event::Text {
            body: "taking: the old export".into(),
        },
    );
    scene.hears(&[&said_at("11:58", "henrik-mbp", &taking)]);
    let now = (scene.clock)();
    let agent = scene.agent_card("henrik-mbp", "cc-9", now);
    assert_eq!(agent.title, "the old export");
    assert_eq!((agent.now, agent.task), (None, None));
    let card = scene.session_card("henrik-mbp", "cc-9", now, |at| at.naive_utc());
    assert!(card.title.starts_with("the old export"), "{}", card.title);
    assert_eq!(card.doing, None);
}

/// Look-alike sessions' rows keep their number whole past what a narrow row cuts, so two never
/// read the same (the design review, 6 Dec 2026: both drawn `Henrik4fd05 Person's ses…`).
#[test]
fn a_numbered_sessions_row_keeps_its_number_apart_from_what_it_may_cut() {
    let mut scene = office();
    scene.hears(&[&live("henrik-mbp", &["cc-2", "cc-3"], &[])]);
    let office = scene.office(utc());
    let mut parts: Vec<(&str, &str, &str)> = office
        .sessions
        .iter()
        .map(|row| {
            (
                row.name.as_str(),
                row.name_cut.as_str(),
                row.name_kept.as_str(),
            )
        })
        .collect();
    parts.sort_unstable();
    assert_eq!(
        parts,
        [
            ("Henrik's session", "Henrik's session", ""),
            ("Henrik's session 2", "Henrik's session", " 2"),
        ]
    );
}

/// A teammate's untitled session is listed as its row calls it, never by its id: whose added
/// only where the name doesn't say it already (the design review, 6 Dec 2026).
#[test]
fn a_teammates_untitled_session_is_listed_as_its_row_calls_it() {
    let mut scene = office();
    scene.hears(&[&live("henrik-mbp", &["cc-4"], &[])]);
    assert_eq!(scene.title("henrik-mbp/cc-4"), "Henrik's session");
    let taking = Message::new(
        "cc-9",
        Event::Text {
            body: "taking: the old export".into(),
        },
    );
    scene.hears(&[&said_at("11:58", "henrik-mbp", &taking)]);
    let title = scene.title("henrik-mbp/cc-9");
    assert!(
        title.to_lowercase().starts_with("the old export · henrik"),
        "{title}"
    );
}
