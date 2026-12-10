use zirc_proto::coworkers::Given;
use zirc_proto::desk::{SeatChange, Vacant, Wake};
use zirc_proto::leases::Want;
use zirc_proto::roles::{Address, Definition};
use zirc_proto::state::Level;

use super::*;

/// When the brain starts, in unix milliseconds.
const START: u64 = 1_800_000_000_000;

/// Long enough after the start for seats to be said.
const LATER: u64 = START + LISTEN_FIRST + 1;

fn fixer() -> Definition {
    serde_json::from_value(serde_json::json!({
        "name": "fixer",
        "repository": "monorepo",
        "brief": "Owns a broken master and flaky tests.",
        "triggers": [{"state": "master", "level": "broken"}, {"landed": ["server/"]}],
    }))
    .unwrap()
}

/// zirc.dev's word: one coworker, the fixer, holding the job of its name, which [`fixer`] is.
fn given() -> Given {
    let fixer = fixer();
    Given {
        office: None,
        staff: serde_json::from_value(serde_json::json!({
            "coworkers": [{"name": "fixer", "jobs": ["fixer"], "repository": fixer.repository}],
            "jobs": [{"name": "fixer", "brief": fixer.brief, "triggers": fixer.triggers}],
        }))
        .unwrap(),
        addresses: vec![Address {
            role: "fixer".into(),
            digest: Address::digest_of("k7Qp2vXe9LmR0aBcDeFgHiJk"),
            signing: std::collections::BTreeMap::new(),
        }],
        version: "1".into(),
    }
}

fn brain() -> Brain {
    let mut brain = Brain::new(Kept::default(), START);
    brain.set_staff(given(), START).unwrap();
    brain
}

fn take(brain: &mut Brain, machine: &str, session: &str, at: u64) -> Vec<Out> {
    sit_at(brain, "fixer", machine, session, at)
}

/// `session` on `machine` asks for coworker `name`'s desk at `at`.
fn sit_at(brain: &mut Brain, name: &str, machine: &str, session: &str, at: u64) -> Vec<Out> {
    brain.heard(
        Input::Lease {
            from: machine.into(),
            owner: Some("henrik".into()),
            event: LeaseEvent::Want(Want {
                // A machine's lease ids differ: its count of them, the name here.
                id: format!(
                    "{machine}-{at}-{}",
                    if name == "fixer" { "1" } else { name }
                ),
                name: zirc_proto::desk::lease(name),
                nick: machine.into(),
                session: session.into(),
                at,
                seconds: zirc_proto::leases::MAX_SECONDS,
            }),
        },
        at,
    )
}

fn write(brain: &mut Brain, text: &str, at: u64) -> Vec<Out> {
    brain.heard(
        Input::ToRole {
            role: "fixer".into(),
            from: "ada".into(),
            account: "ada".into(),
            sender: Sender::Person,
            id: Some("m1".into()),
            message: None,
            text: text.into(),
        },
        at,
    )
}

fn wake_of(out: &Out) -> (Wake, String) {
    let (wake, text) = Wake::of(&out.message.event).expect("a wake");
    (wake, text.to_owned())
}

#[test]
fn a_message_to_a_vacant_role_waits_and_only_its_writer_is_told_how_to_fill_it() {
    let mut brain = brain();
    let outs = write(&mut brain, "main is red", LATER);
    assert_eq!(outs.len(), 1);
    assert_eq!(outs[0].to, "ada");
    let vacant = Vacant::of(&outs[0].message.event).expect("the vacant card");
    assert_eq!(vacant.seat.waiting, 1);
    assert_eq!(vacant.reply_to.as_deref(), Some("m1"));
    assert_eq!(brain.standing(LATER).seats[0].waiting, 1);
}

#[test]
fn the_next_holder_is_woken_by_what_waited_and_its_writer_told() {
    let mut brain = brain();
    write(&mut brain, "main is red", LATER);
    assert!(take(&mut brain, "henrik-mbp", "cc-1", LATER).is_empty());
    let outs = brain.tick(LATER + zirc_proto::leases::SETTLE);
    let to: Vec<&str> = outs.iter().map(|out| out.to.as_str()).collect();
    assert_eq!(
        to,
        ["ada", "henrik", zirc_proto::AGENTS_CHANNEL, "henrik-mbp"]
    );
    let change = SeatChange::of(&outs[2].message.event).unwrap();
    assert_eq!(change.words(), "cc-1 sat at fixer's desk in monorepo");
    let (wake, text) = wake_of(&outs[3]);
    assert_eq!(
        (wake.session.as_str(), text.as_str()),
        ("cc-1", "main is red")
    );
    assert_eq!(wake.woke.role.as_deref(), Some("fixer"));
    assert_eq!(wake.woke.from.as_deref(), Some("ada"));
    assert_eq!(brain.standing(LATER).seats[0].waiting, 0);
}

#[test]
fn a_message_to_a_held_role_wakes_its_holder_alone() {
    let mut brain = brain();
    take(&mut brain, "henrik-mbp", "cc-1", LATER);
    brain.tick(LATER + zirc_proto::leases::SETTLE);
    let outs = write(&mut brain, "is it the same flake?", LATER + 5000);
    assert_eq!(outs.len(), 1);
    assert_eq!(outs[0].to, "henrik-mbp");
    let (wake, _) = wake_of(&outs[0]);
    assert_eq!(wake.woke.what, What::Wrote);
    assert_eq!(wake.woke.line.as_deref(), Some("m1"));
    assert_eq!(brain.standing(LATER + 5000).seats[0].woke_today, 1);
}

#[test]
fn a_trigger_wakes_the_holder_and_its_words_say_the_role() {
    let mut brain = brain();
    take(&mut brain, "henrik-mbp", "cc-1", LATER);
    brain.tick(LATER + zirc_proto::leases::SETTLE);
    let state = zirc_proto::state::State {
        repo: "monorepo".into(),
        name: "master".into(),
        level: Level::Broken,
        why: None,
        owner: None,
        link: None,
        until: None,
    };
    let message = Message::new("ci", state.event());
    let outs = brain.heard(
        Input::Said {
            channel: "#ops".into(),
            from: "zirc-ci".into(),
            sender: Sender::Integration,
            id: Some("s1".into()),
            message: Some(message),
            text: String::new(),
        },
        LATER + 5000,
    );
    assert_eq!(outs.len(), 1);
    let (wake, text) = wake_of(&outs[0]);
    let id = zirc_proto::job_report::JobReport::state("fixer", &state, None).id();
    // The state's own line, then its item's id; its words are how it stands.
    assert_eq!(text, format!("{} [{id}]", state.text()));
    assert_eq!(
        wake.woke.words(None),
        zirc_proto::state::stands(&state.name, Some(state.level))
    );
    assert_eq!(wake.woke.heading("main-fix"), "main-fix woke as fixer:");
    // The item its holder's `zirc desk say --about` names, and its card is keyed by.
    assert_eq!(zirc_proto::incident::key(&wake.woke), Some(id));
}

/// The fixer's seat taken, then `#ops` told the default branch stands at `level`.
fn default_branch(brain: &mut Brain, level: Level, now: u64) -> Vec<Out> {
    let state = zirc_proto::state::State {
        repo: "monorepo".into(),
        name: "master".into(),
        level,
        why: None,
        owner: None,
        link: None,
        until: None,
    };
    brain.heard(
        Input::Said {
            channel: "#ops".into(),
            from: "zirc-ci".into(),
            sender: Sender::Integration,
            id: None,
            message: Some(Message::new("ci", state.event())),
            text: String::new(),
        },
        now,
    )
}

#[test]
fn a_state_fine_again_says_its_item_done_once() {
    let mut brain = brain();
    take(&mut brain, "henrik-mbp", "cc-1", LATER);
    brain.tick(LATER + zirc_proto::leases::SETTLE);
    let woke = default_branch(&mut brain, Level::Broken, LATER + 5000);

    let fine = default_branch(&mut brain, Level::Ok, LATER + 6000);
    let again = default_branch(&mut brain, Level::Ok, LATER + 7000);

    let about = zirc_proto::incident::key(&wake_of(&woke[0]).0.woke);
    assert_eq!(fine.len(), 1);
    assert_eq!(fine[0].to, zirc_proto::AGENTS_CHANNEL);
    let Event::Custom { data, text, .. } = &fine[0].message.event else {
        panic!("an outcome: {:?}", fine[0].message.event);
    };
    let outcome: zirc_proto::incident::Outcome = serde_json::from_value(data.clone()).unwrap();
    assert_eq!((Some(outcome.about), outcome.done), (about, true));
    assert_eq!(text, &zirc_proto::state::stands("master", Some(Level::Ok)));
    assert!(again.is_empty(), "said again: {again:?}");
}

#[test]
fn a_state_fine_with_nothing_woken_for_it_says_nothing() {
    let mut brain = brain();
    take(&mut brain, "henrik-mbp", "cc-1", LATER);
    brain.tick(LATER + zirc_proto::leases::SETTLE);

    let fine = default_branch(&mut brain, Level::Ok, LATER + 5000);

    assert!(fine.is_empty(), "{fine:?}");
}

#[test]
fn an_integrations_line_of_its_own_kind_wakes_on_the_words_it_shows() {
    let mut given = given();
    given.staff = serde_json::from_value(serde_json::json!({
        "coworkers": [{"name": "fixer", "jobs": ["fixer"], "repository": "monorepo"}],
        "jobs": [{
            "name": "fixer",
            "brief": "Owns a broken master and flaky tests.",
            "triggers": [{"said": "first test to fail on master"}],
        }],
    }))
    .unwrap();
    let mut brain = Brain::new(Kept::default(), START);
    brain.set_staff(given, START).unwrap();
    take(&mut brain, "henrik-mbp", "cc-1", LATER);
    brain.tick(LATER + zirc_proto::leases::SETTLE);
    // As ops/stream_tests.py says it while master's check still runs.
    let check = |sender: Sender, id: &str| Input::Said {
        channel: "#ops".into(),
        from: "zirc-ci".into(),
        sender,
        id: Some(id.into()),
        message: Some(Message::new(
            "ci",
            Event::Custom {
                kind: "x-zirc/check".into(),
                data: serde_json::json!({}),
                text: "fixer: //a:t is the first test to fail on master, while build 7 still runs"
                    .into(),
            },
        )),
        text: String::new(),
    };
    let outs = brain.heard(check(Sender::Integration, "c1"), LATER + 5000);
    assert_eq!(outs.len(), 1, "{outs:?}");
    assert_eq!(wake_of(&outs[0]).0.woke.line.as_deref(), Some("c1"));
    // An agent's own kind of line wakes nobody on its words, as before.
    assert!(
        brain
            .heard(check(Sender::Machine, "c2"), LATER + 6000)
            .is_empty()
    );
}

#[test]
fn a_landing_failing_by_its_own_fault_wakes_a_failed_trigger_where_it_failed() {
    let mut given = given();
    given.staff = serde_json::from_value(serde_json::json!({
        "coworkers": [{"name": "tester", "jobs": ["tester"], "repository": "monorepo"}],
        "jobs": [{
            "name": "tester",
            "brief": "Makes tests fail only for real bugs.",
            "triggers": [{"failed": ["web"]}],
        }],
    }))
    .unwrap();
    let mut brain = Brain::new(Kept::default(), START);
    brain.set_staff(given, START).unwrap();
    sit_at(&mut brain, "tester", "henrik-mbp", "cc-1", LATER);
    brain.tick(LATER + zirc_proto::leases::SETTLE);
    let landing = |data: serde_json::Value| Input::Said {
        channel: "#agents".into(),
        from: "zirc-ci".into(),
        sender: Sender::Integration,
        id: Some("l1".into()),
        message: Some(Message::new(
            "ci",
            Event::Custom {
                kind: zirc_proto::ci::LANDING_KIND.into(),
                data,
                text: "cc-2: build 7 failed: //web:e2e".into(),
            },
        )),
        text: String::new(),
    };
    let failed = |cause: &str, target: &str, flag: Option<&str>| {
        let mut data = serde_json::json!({
            "build": "7", "branch": "fix-it", "state": "failed", "cause": cause,
            "failed": [{"target": target, "results": "https://zirc.dev/test-results/7"}],
        });
        if let Some(flag) = flag {
            data[flag] = (flag != "branch").then_some(true).into();
        }
        landing(data)
    };
    let outs = brain.heard(failed("test", "//web:e2e", None), LATER + 5000);
    assert_eq!(outs.len(), 1, "{outs:?}");
    let woke = &wake_of(&outs[0]).0.woke;
    assert_eq!(woke.words(None), "build 7 failed on fix-it");
    // Not elsewhere, not a try, the default branch's build, a test of a wake, a failure that
    // isn't the branch's own, or a check of master's that names no branch.
    for (cause, target, flag) in [
        ("test", "//crates/zirc:test", None),
        ("test", "//web:e2e", Some("try")),
        ("test", "//web:e2e", Some("default_branch")),
        ("test", "//web:e2e", Some("test")),
        ("conflict", "//web:e2e", None),
        ("ci", "//web:e2e", None),
        ("build", "//web:e2e", Some("branch")),
    ] {
        let outs = brain.heard(failed(cause, target, flag), LATER + 6000);
        assert!(outs.is_empty(), "{cause} {target} {flag:?}: {outs:?}");
    }
}

#[test]
fn only_the_holders_session_speaks_as_the_role() {
    let mut brain = brain();
    take(&mut brain, "henrik-mbp", "cc-1", LATER);
    brain.tick(LATER + zirc_proto::leases::SETTLE);
    let say = |session: &str, account: &str| Input::ToRole {
        role: "fixer".into(),
        from: account.into(),
        account: account.into(),
        sender: Sender::Machine,
        id: None,
        message: Some(Message::new(
            session,
            Event::Custom {
                kind: zirc_proto::desk::SAY_KIND.into(),
                data: serde_json::json!({"role": "fixer", "to": "ada"}),
                text: "a fix is on its way".into(),
            },
        )),
        text: String::new(),
    };
    let outs = brain.heard(say("cc-1", "henrik-mbp"), LATER + 5000);
    assert_eq!(outs.len(), 1);
    assert_eq!(
        (outs[0].role.as_str(), outs[0].to.as_str()),
        ("fixer", "ada")
    );
    assert_eq!(outs[0].message.session, "cc-1");
    assert_eq!(outs[0].message.repo.as_deref(), Some("monorepo"));
    assert!(
        brain
            .heard(say("cc-2", "henrik-mbp"), LATER + 5000)
            .is_empty()
    );
    assert!(
        brain
            .heard(say("cc-1", "other-mac"), LATER + 5000)
            .is_empty()
    );
}

#[test]
fn the_holders_wake_for_a_persons_word_to_the_role_is_said_to_them_as_the_role() {
    let mut brain = brain();
    take(&mut brain, "henrik-mbp", "cc-1", LATER);
    brain.tick(LATER + zirc_proto::leases::SETTLE);
    let woke = |what, role: &str| Woke {
        from: Some("ada".into()),
        role: Some(role.into()),
        ..Woke::new(what, By::Person)
    };
    let said = |session: &str, account: &str, woke: &Woke| Input::ToRole {
        role: "fixer".into(),
        from: account.into(),
        account: account.into(),
        sender: Sender::Machine,
        id: None,
        message: Some(Message::new(session, woke.event())),
        text: String::new(),
    };
    let wrote = woke(What::Wrote, "fixer");
    let outs = brain.heard(said("cc-1", "henrik-mbp", &wrote), LATER + 5000);
    let [out] = &outs[..] else {
        panic!("one line: {outs:?}");
    };
    assert_eq!((out.role.as_str(), out.to.as_str()), ("fixer", "ada"));
    assert_eq!(Woke::of(&out.message.event), Some(wrote.clone()));
    assert_eq!(
        (out.message.session.as_str(), out.message.repo.as_deref()),
        ("cc-1", Some("monorepo"))
    );
    // Only the holder's, only for a person's word to this role, never a room's.
    for (session, account, woke) in [
        ("cc-2", "henrik-mbp", wrote.clone()),
        ("cc-1", "other-mac", wrote.clone()),
        ("cc-1", "henrik-mbp", woke(What::Wrote, "oncall")),
        ("cc-1", "henrik-mbp", woke(What::Asked, "fixer")),
        (
            "cc-1",
            "henrik-mbp",
            Woke {
                channel: Some("#general".into()),
                ..woke(What::Mentioned, "fixer")
            },
        ),
    ] {
        let outs = brain.heard(said(session, account, &woke), LATER + 5000);
        assert!(outs.is_empty(), "{session} {account} {woke:?}: {outs:?}");
    }
}

#[test]
fn a_seat_is_learnt_not_said_while_the_sidecar_first_listens() {
    let mut brain = brain();
    take(&mut brain, "henrik-mbp", "cc-1", START);
    assert!(brain.tick(START + 10_000).is_empty());
    // Once it's listened long enough, the holder it learnt is said once: in the room, and
    // to its owner.
    let outs = brain.tick(LATER);
    assert_eq!(outs.len(), 2);
    assert!(brain.tick(LATER + 1000).is_empty());
}

/// A sidecar holding cc-1 as the fixer, restarted at `restarted` with what it kept, its nick
/// joining and asking the machines what they hold at `asked`.
fn restarted(restarted: u64, asked: u64) -> Brain {
    let mut before = brain();
    take(&mut before, "henrik-mbp", "cc-1", LATER);
    assert_eq!(before.tick(LATER + zirc_proto::leases::SETTLE).len(), 2);
    let mut brain = Brain::new(before.kept.clone(), restarted);
    assert!(brain.heard(Input::Asked, asked).is_empty());
    brain
}

#[test]
fn a_restarted_sidecar_keeps_a_held_seat_the_machine_says_again_once_asked() {
    // Its nick joined late, as after a restart: the machine is asked 80 s on, and answers
    // 30 s after that, past the listening counted from the start.
    let restart = LATER + 3_600_000;
    let asked = restart + 80_000;
    let mut brain = restarted(restart, asked);
    assert!(brain.tick(restart + LISTEN_FIRST + 1).is_empty());
    let said_again = brain.heard(
        Input::Lease {
            from: "henrik-mbp".into(),
            owner: Some("henrik".into()),
            event: LeaseEvent::Want(Want {
                id: format!("henrik-mbp-{LATER}-1"),
                name: zirc_proto::desk::lease("fixer"),
                nick: "henrik-mbp".into(),
                session: "cc-1".into(),
                at: LATER,
                seconds: zirc_proto::leases::MAX_SECONDS,
            }),
        },
        asked + 30_000,
    );
    // No line, then or once it's listened long enough: the seat never moved.
    assert!(said_again.is_empty());
    assert!(brain.tick(asked + LISTEN_FIRST + 1).is_empty());
    let seat = &brain.standing(asked + LISTEN_FIRST + 1).seats[0];
    assert_eq!(seat.holder.as_ref().unwrap().session.session, "cc-1");
}

#[test]
fn a_restarted_sidecar_says_a_seat_left_once_asked_machines_say_nothing_of_it() {
    let restart = LATER + 3_600_000;
    let asked = restart + 80_000;
    let mut brain = restarted(restart, asked);
    assert!(brain.tick(asked + LISTEN_FIRST - 1).is_empty());
    // One line, in the agents' room: whose the machine is was heard with its lease events,
    // which this sidecar hasn't heard.
    let outs = brain.tick(asked + LISTEN_FIRST + 1);
    let to: Vec<&str> = outs.iter().map(|out| out.to.as_str()).collect();
    assert_eq!(to, [zirc_proto::AGENTS_CHANNEL]);
    assert_eq!(
        SeatChange::of(&outs[0].message.event).unwrap().words(),
        "cc-1 left fixer's desk"
    );
    assert!(brain.tick(asked + LISTEN_FIRST + 2000).is_empty());
}

/// Read back from #leases's history as its nick joins, the seats are known at once: no
/// waiting [`LISTEN_FIRST`] for machines to say them again.
#[test]
fn a_restarted_sidecar_knows_the_seats_once_it_reads_leases_back() {
    let restart = LATER + 3_600_000;
    let asked = restart + 1000;
    // The history keeps cc-1's request: the seat never moved, and nothing's said.
    let mut kept = restarted(restart, asked);
    take(&mut kept, "henrik-mbp", "cc-1", LATER);
    assert!(kept.heard(Input::LeasesRead, asked + 50).is_empty());
    let seat = &kept.standing(asked + 50).seats[0];
    assert_eq!(seat.holder.as_ref().unwrap().session.session, "cc-1");
    // The history keeps nothing of it: it's said left there and then.
    let mut gone = restarted(restart, asked);
    let outs = gone.heard(Input::LeasesRead, asked + 50);
    assert_eq!(
        SeatChange::of(&outs[0].message.event).unwrap().words(),
        "cc-1 left fixer's desk"
    );
}

#[test]
fn leaving_says_so_and_keeps_the_last_holder() {
    let mut brain = brain();
    take(&mut brain, "henrik-mbp", "cc-1", LATER);
    brain.tick(LATER + zirc_proto::leases::SETTLE);
    let outs = brain.heard(
        Input::Lease {
            from: "henrik-mbp".into(),
            owner: Some("henrik".into()),
            event: LeaseEvent::Release {
                id: format!("henrik-mbp-{LATER}-1"),
                at: LATER + 9000,
            },
        },
        LATER + 9000,
    );
    // To its owner, in their conversation with the role, and in the agents' room.
    let to: Vec<&str> = outs.iter().map(|out| out.to.as_str()).collect();
    assert_eq!(to, ["henrik", zirc_proto::AGENTS_CHANNEL]);
    assert_eq!(
        SeatChange::of(&outs[1].message.event).unwrap().words(),
        "cc-1 left fixer's desk"
    );
    let seat = &brain.standing(LATER + 9000).seats[0];
    assert!(seat.holder.is_none());
    assert_eq!(seat.last.as_ref().unwrap().machine, "henrik-mbp");
}

#[test]
fn another_machine_cant_give_back_a_seat() {
    let mut brain = brain();
    take(&mut brain, "henrik-mbp", "cc-1", LATER);
    brain.tick(LATER + zirc_proto::leases::SETTLE);
    let outs = brain.heard(
        Input::Lease {
            from: "other-mac".into(),
            owner: None,
            event: LeaseEvent::Release {
                id: format!("henrik-mbp-{LATER}-1"),
                at: LATER + 9000,
            },
        },
        LATER + 9000,
    );
    assert!(outs.is_empty());
    assert!(brain.standing(LATER + 9000).seats[0].holder.is_some());
}

#[test]
fn how_roles_stand_never_says_their_addresses() {
    let brain = brain();
    assert!(brain.opened("fixer", "k7Qp2vXe9LmR0aBcDeFgHiJk").is_some());
    assert!(brain.opened("fixer", "k7Qp2vXe9LmR0aBcDeFgHiJ0").is_none());
    assert!(brain.standing(LATER).listing.addresses.is_empty());
}

#[test]
fn unfinished_work_does_not_wake_again_without_new_evidence() {
    let mut brain = staffed();
    sit_at(&mut brain, "grace", "henrik-mbp", "cc-2", LATER);
    brain.tick(LATER + zirc_proto::leases::SETTLE);
    let at = LATER + zirc_proto::leases::SETTLE + 1000;
    let report = zirc_proto::job_report::JobReport {
        repository: Some("api".into()),
        ..zirc_proto::job_report::JobReport::new(
            "fixer",
            zirc_proto::job_report::Subject::Flaky,
            "//a:b",
        )
    };
    assert_eq!(brain.reported(&report, None, at).len(), 1);
    let window = report.kind.wakes_once_for() * 1000;
    assert!(brain.reported(&report, None, at + window - 1000).is_empty());
    assert!(brain.reported(&report, None, at + window).is_empty());
    // A wake the history says came before a restart counts too.
    let other = zirc_proto::job_report::JobReport {
        key: "//c:d".into(),
        ..report
    };
    brain.woke_about(&other.id(), at / 1000);
    assert!(brain.reported(&other, None, at + 1000).is_empty());
    // Its holder done with it, the same again wakes it again.
    brain.done_with(&other.id());
    assert_eq!(brain.reported(&other, None, at + 2000).len(), 1);
}

#[test]
fn a_report_again_while_its_wake_waits_adds_nothing() {
    let mut brain = brain();
    let report = zirc_proto::job_report::JobReport::new(
        "fixer",
        zirc_proto::job_report::Subject::Flaky,
        "//a:b",
    );
    for _ in 0..3 {
        assert!(brain.reported(&report, None, LATER).is_empty());
    }
    assert_eq!(brain.standing(LATER).seats[0].waiting, 1);
}

/// A staff of the fixer job, held by `ada` in web, `grace` in api and `hedy`, whom no session
/// has sat at yet, and `linus`, who has no job.
fn staffed() -> Brain {
    let given: Given = serde_json::from_value(serde_json::json!({
        "staff": {
            "coworkers": [
                {"name": "ada", "jobs": ["fixer"], "repository": "web", "added_by": "henrik"},
                {"name": "grace", "jobs": ["fixer"], "repository": "api"},
                {"name": "hedy", "jobs": ["fixer"]},
                {"name": "linus"},
            ],
            "jobs": [{
                "name": "fixer",
                "brief": "Owns a broken master and flaky tests.",
                "triggers": [{"state": "master", "level": "broken"}],
                "reports": ["flaky"],
            }],
        },
        "addresses": [{"role": "fixer", "digest": Address::digest_of("k7Qp2vXe9LmR0aBcDeFgHiJk")}],
        "version": "1",
    }))
    .unwrap();
    let mut brain = Brain::new(Kept::default(), START);
    brain.set_staff(given, START).unwrap();
    brain
}

/// A broken master said in `#ops` about `repository`, heard at `at`.
fn master_broke(brain: &mut Brain, repository: Option<&str>, at: u64) -> Vec<Out> {
    let state = zirc_proto::state::State {
        repo: String::new(),
        name: "master".into(),
        level: Level::Broken,
        why: None,
        owner: None,
        link: None,
        until: None,
    };
    let message = Message {
        repo: repository.map(str::to_owned),
        ..Message::new("ci", state.event())
    };
    brain.heard(
        Input::Said {
            channel: zirc_proto::state::CHANNEL.into(),
            from: "ci".into(),
            sender: Sender::Integration,
            id: None,
            message: Some(message),
            text: String::new(),
        },
        at,
    )
}

#[test]
fn the_first_session_to_sit_sets_a_coworkers_repository_and_zirc_devs_next_word_keeps_it() {
    let mut brain = staffed();
    let standing = brain.standing(LATER);
    assert_eq!(standing.seats[2].role, "hedy");
    assert_eq!(standing.seats[2].repository, "");
    assert_eq!(standing.seats[2].status(""), "Empty");
    assert_eq!(standing.staff.coworkers[2].repository, None);
    let (role, _) = brain.sit("hedy", "docs", LATER).unwrap();
    assert_eq!(role.repository, "docs");
    // Sitting again there is fine; from another repository it's refused, in words.
    assert!(brain.sit("hedy", "docs", LATER).is_ok());
    assert_eq!(
        brain.sit("hedy", "web", LATER).unwrap_err(),
        "hedy works in docs: run this in a checkout of it"
    );
    assert_eq!(
        brain.sit("nobody", "web", LATER).unwrap_err(),
        "there's no desk named nobody"
    );
    // zirc.dev, which gave it none, says the staff again: it stays, and is said back.
    let mut given = Given {
        office: None,
        staff: brain.staff().clone(),
        addresses: Vec::new(),
        version: "2".into(),
    };
    given.staff.coworkers[2].repository = None;
    brain.set_staff(given.clone(), LATER).unwrap();
    assert_eq!(
        brain.standing(LATER).staff.coworkers[2]
            .repository
            .as_deref(),
        Some("docs")
    );
    // Its own word for one replaces it.
    given.staff.coworkers[2].repository = Some("server".into());
    brain.set_staff(given, LATER).unwrap();
    assert_eq!(brain.standing(LATER).seats[2].repository, "server");
}

/// [`staffed`] with ada's and grace's desks taken, by `cc-1` and `cc-2`, and when it's so.
fn seated() -> (Brain, u64) {
    let mut brain = staffed();
    sit_at(&mut brain, "ada", "henrik-mbp", "cc-1", LATER);
    sit_at(&mut brain, "grace", "henrik-mbp", "cc-2", LATER);
    brain.tick(LATER + zirc_proto::leases::SETTLE);
    (brain, LATER + zirc_proto::leases::SETTLE + 1000)
}

#[test]
fn what_comes_for_a_job_wakes_its_holder_in_that_repository_and_no_other() {
    let (mut brain, at) = seated();
    let outs = master_broke(&mut brain, Some("api"), at);
    assert_eq!(outs.len(), 1);
    assert_eq!(outs[0].role, "grace");
    let (wake, _) = wake_of(&outs[0]);
    assert_eq!(wake.session, "cc-2");
    assert_eq!(wake.woke.role.as_deref(), Some("grace"));
    // ada, who holds it in web, and linus, who has no job, aren't woken.
    let counts: Vec<u32> = brain
        .standing(at)
        .seats
        .iter()
        .map(|seat| seat.woke_today)
        .collect();
    assert_eq!(counts, [0, 1, 0, 0]);
}

#[test]
fn what_is_about_a_repository_no_desk_on_it_works_in_goes_to_one_elsewhere() {
    // A desk on a signal is the office's, whatever its repository (the user's choice, 3 Dec
    // 2026): docs broke, where no fixer works, and a seated one takes it, nothing waiting.
    let (mut brain, at) = seated();
    let outs = master_broke(&mut brain, Some("docs"), at);
    assert_eq!(outs.len(), 1);
    assert!(["ada", "grace"].contains(&outs[0].role.as_str()));
    assert!(brain.kept.pending.is_empty());
}

#[test]
fn of_several_holders_the_one_woken_longest_ago_takes_what_names_no_repository() {
    let (mut brain, at) = seated();
    // Neither woken yet: the first added. Then the other, then the first again.
    let taker = |brain: &mut Brain, at| {
        let report = zirc_proto::job_report::JobReport::new(
            "fixer",
            zirc_proto::job_report::Subject::Flaky,
            &format!("test-{at}"),
        );
        brain.reported(&report, None, at)[0].role.clone()
    };
    assert_eq!(taker(&mut brain, at), "ada");
    assert_eq!(taker(&mut brain, at + 1), "grace");
    assert_eq!(taker(&mut brain, at + 2), "ada");
    // A direct message is the coworker's alone, whoever is idle.
    let outs = brain.heard(
        Input::ToRole {
            role: "ada".into(),
            from: "henrik".into(),
            account: "henrik".into(),
            sender: Sender::Person,
            id: Some("m1".into()),
            message: None,
            text: "hello".into(),
        },
        at + 3,
    );
    assert_eq!(outs[0].role, "ada");
}

#[test]
fn a_report_is_taken_by_its_jobs_holder_and_said_by_someone() {
    let mut brain = staffed();
    sit_at(&mut brain, "grace", "henrik-mbp", "cc-2", LATER);
    brain.tick(LATER + zirc_proto::leases::SETTLE);
    let at = LATER + zirc_proto::leases::SETTLE + 1000;
    let report = |repository: Option<&str>| zirc_proto::job_report::JobReport {
        repository: repository.map(str::to_owned),
        ..zirc_proto::job_report::JobReport::new(
            "fixer",
            zirc_proto::job_report::Subject::Flaky,
            if repository == Some("api") {
                "//a:b"
            } else {
                "//c:d"
            },
        )
    };
    let outs = brain.reported(&report(Some("api")), None, at);
    assert_eq!(outs.len(), 1);
    assert_eq!(outs[0].role, "grace");
    // ada works in web with no session at her desk: a desk on the signal is the office's
    // whatever its repository (the user's choice, 3 Dec 2026), so grace, seated, takes it.
    let outs = brain.reported(&report(Some("web")), None, at);
    assert_eq!(outs[0].role, "grace");
    assert_eq!(brain.standing(at).seats[0].waiting, 0);
    // Who says it: a desk on it working there, else the first of them, else anyone.
    let fixers = ["ada".to_owned(), "grace".to_owned()];
    assert_eq!(
        brain.speaker(&fixers, Some("api")).as_deref(),
        Some("grace")
    );
    assert_eq!(brain.speaker(&fixers, Some("docs")).as_deref(), Some("ada"));
    assert_eq!(brain.speaker(&[], None).as_deref(), Some("ada"));
}

#[test]
fn what_the_holder_did_about_a_wake_is_said_as_the_role_on_its_card() {
    let (mut brain, at) = fixer_seated();
    let say = zirc_proto::desk::Say {
        status: None,
        ended: Some(zirc_proto::incident::Ending::Nothing),
        role: "fixer".into(),
        to: Some("henrik".into()),
        reply_to: None,
        about: Some("3f2a1b9c".into()),
        done: true,
    };
    let outs = brain.heard(
        Input::ToRole {
            role: "fixer".into(),
            from: "henrik-mbp".into(),
            account: "henrik-mbp".into(),
            sender: Sender::Machine,
            id: None,
            message: Some(Message::new("cc-1", say.event("nothing to fix"))),
            text: "nothing to fix".into(),
        },
        at,
    );
    assert_eq!(outs.len(), 1);
    // In the agents' room, whoever it named, as its card is there.
    assert_eq!(outs[0].to, zirc_proto::AGENTS_CHANNEL);
    let (outcome, text) = zirc_proto::incident::Outcome::of(&outs[0].message.event).unwrap();
    assert_eq!(
        (outcome.about.as_str(), outcome.done, text.as_str()),
        ("3f2a1b9c", true, "Needed nothing · nothing to fix")
    );
    // How it ended goes with it, for a day's summary to group by.
    assert_eq!(outcome.ended, Some(zirc_proto::incident::Ending::Nothing));
}

/// What `session` on `machine` says in `#agents` at `at`, sitting at `desk` or at none.
fn says(brain: &mut Brain, machine: &str, session: &str, desk: Option<&str>, text: &str, at: u64) {
    let message = Message {
        desk: desk.map(str::to_owned),
        ..Message::new(session, Event::Text { body: text.into() })
    };
    brain.heard(
        Input::Said {
            channel: zirc_proto::AGENTS_CHANNEL.into(),
            from: machine.into(),
            sender: Sender::Machine,
            id: None,
            message: Some(message),
            text: text.into(),
        },
        at,
    );
}

/// The fixer's desk with henrik-mbp's `cc-1` at it, and a moment after it sat.
fn fixer_seated() -> (Brain, u64) {
    let mut brain = brain();
    take(&mut brain, "henrik-mbp", "cc-1", LATER);
    brain.tick(LATER + zirc_proto::leases::SETTLE);
    (brain, LATER + zirc_proto::leases::SETTLE + 1000)
}

#[test]
fn a_desks_handover_says_what_its_session_was_on_and_what_woke_it() {
    let (mut brain, at) = fixer_seated();
    write(&mut brain, "main is red", at);
    says(
        &mut brain,
        "henrik-mbp",
        "cc-1",
        Some("fixer"),
        "taking: fix main",
        at,
    );
    // Said by a session at no desk, or of other work: not the coworker's.
    says(
        &mut brain,
        "henrik-mbp",
        "cc-2",
        None,
        "taking: my own thing",
        at,
    );
    says(
        &mut brain,
        "henrik-mbp",
        "cc-1",
        Some("fixer"),
        "looking at the logs",
        at,
    );
    let handover = brain.handover("fixer").unwrap();
    assert_eq!(handover.doing.as_deref(), Some("taking: fix main"));
    let recent: Vec<&str> = handover
        .recent
        .iter()
        .map(|came| came.text.as_str())
        .collect();
    assert_eq!(recent, ["main is red"]);
    assert!(handover.waiting.is_empty());
    assert!(brain.handover("nobody").is_none());
}

#[test]
fn a_desks_handover_note_is_kept_until_the_next_session_takes_a_task_on() {
    let (mut brain, at) = fixer_seated();
    says(
        &mut brain,
        "henrik-mbp",
        "cc-1",
        Some("fixer"),
        "handover: #2113 waits on the login test; land it next",
        at,
    );
    let handover = brain.handover("fixer").unwrap();
    assert_eq!(
        handover.left.as_deref(),
        Some("#2113 waits on the login test; land it next")
    );
    // Not what it was doing: that stays its last task.
    assert_eq!(handover.doing, None);
    says(
        &mut brain,
        "henrik-mbp",
        "cc-2",
        Some("fixer"),
        "taking: land #2113",
        at,
    );
    assert_eq!(brain.handover("fixer").unwrap().left, None);
}

#[test]
fn a_desks_handover_says_what_waits_once_its_session_has_gone() {
    let (mut brain, at) = fixer_seated();
    brain.heard(
        Input::Lease {
            from: "henrik-mbp".into(),
            owner: Some("henrik".into()),
            event: LeaseEvent::Release {
                id: format!("henrik-mbp-{LATER}-1"),
                at,
            },
        },
        at,
    );
    let later = at + zirc_proto::leases::SETTLE;
    brain.tick(later);
    write(&mut brain, "still red", later);
    let handover = brain.handover("fixer").unwrap();
    let waiting: Vec<&str> = handover
        .waiting
        .iter()
        .map(|came| came.text.as_str())
        .collect();
    assert_eq!(waiting, ["still red"]);
}

#[test]
fn a_desk_keeps_only_its_latest_wakes() {
    let (mut brain, at) = fixer_seated();
    for n in 0..=desk::RECENT {
        write(&mut brain, &format!("wake {n}"), at + n as u64);
    }
    let handover = brain.handover("fixer").unwrap();
    assert_eq!(handover.recent.len(), desk::RECENT);
    assert_eq!(handover.recent[0].text, "wake 1");
}

/// What ada's nick sends whoever hired her about her empty desk, among `outs`.
fn emptied(outs: &[Out]) -> Vec<(String, Emptied)> {
    outs.iter()
        .filter_map(|out| Some((out.to.clone(), Emptied::of(&out.message.event)?)))
        .collect()
}

#[test]
fn whoever_hired_a_coworker_is_told_once_when_work_comes_to_its_empty_desk() {
    let (mut brain, at) = seated();
    brain.heard(
        Input::Lease {
            from: "henrik-mbp".into(),
            owner: Some("henrik".into()),
            event: LeaseEvent::Release {
                id: format!("henrik-mbp-{LATER}-ada"),
                at,
            },
        },
        at,
    );
    // grace, also on the signal, leaves too, so no desk on it has a session.
    brain.heard(
        Input::Lease {
            from: "henrik-mbp".into(),
            owner: Some("henrik".into()),
            event: LeaseEvent::Release {
                id: format!("henrik-mbp-{LATER}-grace"),
                at,
            },
        },
        at,
    );
    let later = at + zirc_proto::leases::SETTLE;
    // Left with nothing waiting: nobody's told yet.
    assert!(emptied(&brain.tick(later)).is_empty());
    let told = emptied(&master_broke(&mut brain, Some("web"), later));
    let expected = Emptied {
        coworker: "ada".into(),
        waiting: 1,
    };
    assert_eq!(told, [("henrik".to_owned(), expected.clone())]);
    assert_eq!(
        expected.text(),
        "Empty · 1 waiting. To seat a session, tell it: \"You're ada. Take your desk.\""
    );
    // Once per emptying: more work tells nobody again.
    assert!(emptied(&master_broke(&mut brain, Some("web"), later + 1)).is_empty());
    assert_eq!(
        brain.standing(later).seats[0].member_line(""),
        "Empty · 1 waiting"
    );
}

#[test]
fn a_coworker_nobody_has_left_tells_nobody_of_work_waiting() {
    let mut brain = staffed();
    assert!(emptied(&master_broke(&mut brain, Some("web"), LATER)).is_empty());
}

/// The default branch broken, naming `owner`.
fn master_broken(owner: Option<&str>) -> zirc_proto::state::State {
    zirc_proto::state::State {
        repo: "monorepo".into(),
        name: "master".into(),
        level: Level::Broken,
        why: None,
        owner: owner.map(str::to_owned),
        link: None,
        until: None,
    }
}

/// The default branch said broken in `#ops`, naming `owner`, by CI or by the machine's
/// session `by`, heard at `at`.
fn master_stands(brain: &mut Brain, owner: Option<&str>, by: Option<&str>, at: u64) -> Vec<Out> {
    let state = master_broken(owner);
    brain.heard(
        Input::Said {
            channel: zirc_proto::state::CHANNEL.into(),
            from: by.map_or("zirc-ci", |_| "raj-mbp").into(),
            sender: by.map_or(Sender::Integration, |_| Sender::Machine),
            id: None,
            message: Some(Message::new(by.unwrap_or("ci"), state.event())),
            text: String::new(),
        },
        at,
    )
}

#[test]
fn a_break_that_names_sessions_wakes_the_fixer_once_each_has_said_its_not_theirs() {
    let (mut brain, at) = fixer_seated();
    // CI names two landings' sessions: theirs first, so the fixer isn't woken beside them.
    assert!(master_stands(&mut brain, Some("login-page (cc-a), cc-b"), None, at + 1).is_empty());
    // cc-a says it isn't its own: said again without it, and cc-b is still named.
    assert!(master_stands(&mut brain, Some("cc-b"), Some("cc-a"), at + 2).is_empty());
    // cc-b too: nobody is named, and the fixer is woken.
    let outs = master_stands(&mut brain, None, Some("cc-b"), at + 3);
    assert_eq!(outs.len(), 1);
    let told = wake_of(&outs[0]).1;
    assert!(told.starts_with(&master_broken(None).text()), "{told}");
    // Nothing is left to come round later.
    assert!(brain.tick(at + 3 + ANSWER_WITHIN).is_empty());
}

#[test]
fn a_break_nobody_it_names_answers_wakes_the_fixer_after_a_quarter_of_an_hour() {
    let (mut brain, at) = fixer_seated();
    assert!(master_stands(&mut brain, Some("cc-a"), None, at).is_empty());
    // Said again by CI, with one more suspect: the quarter of an hour is from the first.
    assert!(master_stands(&mut brain, Some("cc-a, cc-b"), None, at + 60_000).is_empty());
    assert!(brain.tick(at + ANSWER_WITHIN - 1).is_empty());
    assert!(brain.next_due(at + ANSWER_WITHIN - 1) <= at + ANSWER_WITHIN);
    let outs = brain.tick(at + ANSWER_WITHIN);
    assert_eq!(outs.len(), 1);
    let told = wake_of(&outs[0]).1;
    assert!(told.starts_with(&master_broken(None).text()), "{told}");
    assert!(brain.tick(at + 2 * ANSWER_WITHIN).is_empty());
    // And a sidecar started again meanwhile still knows: it's kept.
    let (mut brain, at) = fixer_seated();
    master_stands(&mut brain, Some("cc-a"), None, at);
    let kept = brain.take_kept().unwrap();
    assert_eq!(kept.unanswered.len(), 1);
    assert_eq!(kept.unanswered[0].since, at);
}

#[test]
fn a_break_one_of_its_sessions_takes_or_that_is_mended_wakes_no_fixer() {
    // Taken: said again by a session it names, as zirc state take does.
    let (mut brain, at) = fixer_seated();
    assert!(master_stands(&mut brain, Some("cc-a, cc-b"), None, at).is_empty());
    assert!(master_stands(&mut brain, Some("cc-a"), Some("cc-a"), at + 1).is_empty());
    assert!(brain.tick(at + ANSWER_WITHIN).is_empty());
    // Mended before anyone answered.
    let (mut brain, at) = fixer_seated();
    assert!(master_stands(&mut brain, Some("cc-a"), None, at).is_empty());
    let fine = zirc_proto::state::State {
        repo: "monorepo".into(),
        name: "master".into(),
        level: Level::Ok,
        why: None,
        owner: None,
        link: None,
        until: None,
    };
    let outs = brain.heard(
        Input::Said {
            channel: zirc_proto::state::CHANNEL.into(),
            from: "zirc-ci".into(),
            sender: Sender::Integration,
            id: None,
            message: Some(Message::new("ci", fine.event())),
            text: String::new(),
        },
        at + 1,
    );
    assert!(outs.is_empty());
    assert!(brain.tick(at + ANSWER_WITHIN).is_empty());
}

/// A seated session's tool is kept from what it says, so its seat reads `Henrik's Claude
/// Code` though it never sent a card of its own (zirc.dev's Desks card read "…'s session").
#[test]
fn a_seated_sessions_tool_is_learnt_from_what_it_says() {
    let (mut brain, at) = fixer_seated();
    let mut message = Message::new(
        "cc-1",
        Event::Text {
            body: "on it".into(),
        },
    );
    message.tool = Some("Claude Code".into());
    brain.heard(
        Input::Said {
            channel: zirc_proto::AGENTS_CHANNEL.into(),
            from: "henrik-mbp".into(),
            sender: Sender::Machine,
            id: Some("t1".into()),
            message: Some(message),
            text: "on it".into(),
        },
        at,
    );
    let standing = brain.standing(at);
    let seat = standing
        .seats
        .iter()
        .find(|seat| seat.role == "fixer")
        .unwrap();
    assert_eq!(
        seat.holder
            .as_ref()
            .and_then(|holder| holder.session.tool.as_deref()),
        Some("Claude Code")
    );
}

/// Two desks with flaky tests as their own signal, no role, both seated: noor and bo.
fn overlapping() -> (Brain, u64) {
    let given: Given = serde_json::from_value(serde_json::json!({
        "staff": {
            "coworkers": [
                {"name": "noor", "brief": "Fixes flaky tests.", "reports": ["flaky"], "repository": "web"},
                {"name": "bo", "brief": "Also fixes flaky tests.", "reports": ["flaky"], "repository": "web"},
                {"name": "linus", "brief": "Writes docs."},
            ],
            "jobs": [],
        },
        "addresses": [],
        "version": "1",
    }))
    .unwrap();
    let mut brain = Brain::new(Kept::default(), START);
    brain.set_staff(given, START).unwrap();
    sit_at(&mut brain, "noor", "henrik-mbp", "cc-1", LATER);
    sit_at(&mut brain, "bo", "henrik-mbp", "cc-2", LATER);
    brain.tick(LATER + zirc_proto::leases::SETTLE);
    (brain, LATER + zirc_proto::leases::SETTLE + 1000)
}

#[test]
fn a_signal_two_desks_are_on_wakes_one_of_them_in_turn() {
    // The user's choice, 3 Dec 2026: signals may overlap, and each thing wakes one desk on
    // it, the least busy, round robin.
    let (mut brain, at) = overlapping();
    let flaky = |key: &str| zirc_proto::job_report::JobReport {
        repository: Some("web".into()),
        ..zirc_proto::job_report::JobReport::new(
            "fixer",
            zirc_proto::job_report::Subject::Flaky,
            key,
        )
    };
    let first = brain.reported(&flaky("//a:b"), None, at);
    let second = brain.reported(&flaky("//c:d"), None, at + 1);
    assert_eq!(first.len(), 1);
    assert_eq!(second.len(), 1);
    assert_ne!(first[0].role, second[0].role);
    assert!(["noor", "bo"].contains(&first[0].role.as_str()));
}

#[test]
fn a_schedule_from_before_desks_owned_theirs_comes_round_no_sooner() {
    let mut kept = staffed().kept;
    kept.staff.jobs[0].triggers = vec![
        serde_json::from_value(serde_json::json!({"every": "1d", "instruction": "check"})).unwrap(),
    ];
    kept.fired
        .insert("fixer".into(), [(0, LATER / 1000)].into_iter().collect());
    let brain = Brain::new(kept, LATER);
    assert!(brain.kept.fired.is_empty());
    assert_eq!(
        brain.kept.came.values().copied().collect::<Vec<_>>(),
        [LATER / 1000]
    );
}

#[test]
fn which_desk_took_a_report_is_said_live_and_again_to_whoever_joins() {
    use zirc_proto::job_report::{JobReport, Subject, Taken};
    let (mut brain, at) = overlapping();
    let report = JobReport {
        repository: Some("web".into()),
        ..JobReport::new("fixer", Subject::Flaky, "//a:b")
    };
    let outs = brain.reported(&report, Some("msg-1"), at);
    let said: Vec<(&str, Taken, bool)> = outs
        .iter()
        .filter_map(|out| {
            let taken = Taken::of(&out.message.event)?;
            Some((out.to.as_str(), taken, out.message.live))
        })
        .collect();
    let woken = outs[0].role.clone();
    assert_eq!(
        said,
        [(
            zirc_proto::state::CHANNEL,
            Taken {
                line: "msg-1".into(),
                report: report.id(),
                desk: woken.clone(),
            },
            true
        )]
    );
    // Someone joining #ops hears it again, once however many nicks heard them join.
    let again = brain.heard(
        Input::Joined {
            nick: "Henrik".into(),
        },
        at + 1,
    );
    assert_eq!(again.len(), 1);
    assert_eq!(again[0].to, "henrik");
    assert_eq!(again[0].role, woken);
    assert!(
        brain
            .heard(
                Input::Joined {
                    nick: "henrik".into()
                },
                at + 2
            )
            .is_empty()
    );
    // A report said in no room says nothing of who took it.
    let other = JobReport::new("fixer", Subject::Flaky, "//c:d");
    let outs = brain.reported(&other, None, at + 3);
    assert!(
        outs.iter()
            .all(|out| Taken::of(&out.message.event).is_none())
    );
}

/// The staff changed: its nicks say so once, for every app to read the office again; the same
/// staff said again reads nothing (the user's rule, 5 Dec 2026: lookups are event-based).
#[test]
fn a_change_of_desks_is_said_once_and_the_same_staff_again_is_not() {
    let dir = tempfile::tempdir().unwrap();
    let (roles, mut said) = Coworkers::beside(&dir.path().join("ergo_history.db"));
    roles.set_staff(given()).unwrap();
    let mut heard = Vec::new();
    while let Ok(one) = said.try_recv() {
        heard.push(one);
    }
    assert_eq!(heard, [Said::DesksChanged]);
    roles.set_staff(given()).unwrap();
    assert!(said.try_recv().is_err(), "the same staff again");
}

#[test]
fn a_sidecar_started_again_says_no_version_so_its_staff_is_given_again() {
    // What an older sidecar kept of a staff may lack what this one reads (the handles desks
    // once had), under the version zirc.dev gave it with: equal versions would end the sweep.
    let mut brain = brain();
    assert_eq!(brain.standing(START).listing.version, "1");
    let kept = brain.take_kept().unwrap();
    let mut brain = Brain::new(kept, LATER);
    assert_eq!(brain.standing(LATER).listing.version, "");
    assert_eq!(brain.staff().coworkers.len(), 1);
    // Given again, it's kept as given.
    let mut again = given();
    again.staff.former = vec!["lisa".into()];
    brain.set_staff(again, LATER).unwrap();
    assert_eq!(brain.standing(LATER).listing.version, "1");
    assert!(brain.staff().was_desk("lisa"));
}

/// One delivered report, with its id: delivery must not finish the work.
fn durable_work() -> (Brain, u64, String) {
    let (mut brain, at) = fixer_seated();
    let outs = default_branch(&mut brain, Level::Broken, at);
    let id = wake_of(&outs[0]).0.woke.report.unwrap().id;
    (brain, at, id)
}

fn progress(
    brain: &mut Brain,
    id: &str,
    status: zirc_proto::incident::WorkStatus,
    session: &str,
    at: u64,
) {
    let say = Say {
        role: "fixer".into(),
        to: None,
        reply_to: None,
        about: Some(id.into()),
        done: status == zirc_proto::incident::WorkStatus::Done,
        status: Some(status),
        ended: None,
    };
    brain.heard(
        Input::ToRole {
            role: "fixer".into(),
            from: "henrik-mbp".into(),
            account: "henrik-mbp".into(),
            sender: Sender::Machine,
            id: None,
            message: Some(Message::new(session, say.event("waiting for build 42"))),
            text: String::new(),
        },
        at,
    );
}

#[test]
fn delivered_work_is_kept_in_handover_and_survives_restart() {
    let (brain, _, id) = durable_work();
    let dir = tempfile::tempdir().unwrap();
    let history = dir.path().join("history.db");
    store::save(&history, &brain.kept).unwrap();
    let kept = store::load(&history).unwrap();
    let restarted = Brain::new(kept, START);
    assert_eq!(
        restarted.kept.work[&id].status,
        zirc_proto::incident::WorkStatus::Open
    );
    assert_eq!(restarted.handover("fixer").unwrap().waiting.len(), 1);
}

#[test]
fn waiting_work_does_not_nag_and_only_the_holder_can_finish_it() {
    use zirc_proto::incident::WorkStatus;
    let (mut brain, at, id) = durable_work();
    progress(&mut brain, &id, WorkStatus::Waiting, "cc-1", at + 1);
    progress(&mut brain, &id, WorkStatus::Done, "intruder", at + 2);
    assert_eq!(brain.kept.work[&id].status, WorkStatus::Waiting);
    assert!(brain.resume_work(at + 3).is_empty());
    progress(&mut brain, &id, WorkStatus::Done, "cc-1", at + 4);
    assert!(brain.handover("fixer").unwrap().waiting.is_empty());
    assert!(brain.resume_work(at + 5).is_empty());
}

#[test]
fn a_new_holder_gets_unfinished_work_once_with_its_last_update() {
    use zirc_proto::incident::WorkStatus;
    let (mut brain, at, id) = durable_work();
    progress(&mut brain, &id, WorkStatus::Waiting, "cc-1", at + 1);
    brain.heard(
        Input::Lease {
            from: "henrik-mbp".into(),
            owner: Some("henrik".into()),
            event: LeaseEvent::Release {
                id: format!("henrik-mbp-{LATER}-1"),
                at: at + 2,
            },
        },
        at + 2,
    );
    take(&mut brain, "henrik-mbp", "cc-2", at + 3);
    let outs = brain.tick(at + 3 + zirc_proto::leases::SETTLE);
    let wakes: Vec<_> = outs
        .iter()
        .filter_map(|out| Wake::of(&out.message.event))
        .collect();
    assert_eq!(wakes.len(), 1);
    assert_eq!(wakes[0].0.session, "cc-2");
    assert!(wakes[0].1.contains("waiting for build 42"));
    assert_eq!(brain.kept.work[&id].status, WorkStatus::Open);
    assert!(
        brain
            .resume_work(at + 4 + zirc_proto::leases::SETTLE)
            .is_empty()
    );
}

#[test]
fn a_resolved_report_is_not_delivered_when_someone_later_takes_the_desk() {
    let mut brain = brain();
    default_branch(&mut brain, Level::Broken, LATER);
    default_branch(&mut brain, Level::Ok, LATER + 1);
    take(&mut brain, "henrik-mbp", "cc-1", LATER + 2);
    let outs = brain.tick(LATER + 2 + zirc_proto::leases::SETTLE);
    assert!(
        !outs
            .iter()
            .any(|out| Wake::of(&out.message.event).is_some())
    );
    assert!(brain.handover("fixer").unwrap().waiting.is_empty());
}

#[test]
fn changed_evidence_wakes_once_and_replaces_pending_work() {
    use zirc_proto::job_report::{JobReport, Subject};
    let mut brain = brain();
    let mut report = JobReport::new("fixer", Subject::Flaky, "//a:b");
    report.build = Some("42".into());
    brain.reported(&report, None, LATER);
    report.build = Some("43".into());
    brain.reported(&report, None, LATER + 1);
    assert_eq!(brain.kept.pending.len(), 1);
    assert_eq!(brain.kept.work.len(), 1);
    take(&mut brain, "henrik-mbp", "cc-1", LATER + 2);
    let at = LATER + 2 + zirc_proto::leases::SETTLE;
    let outs = brain.tick(at);
    let wakes: Vec<_> = outs
        .iter()
        .filter_map(|out| Wake::of(&out.message.event))
        .collect();
    assert_eq!(wakes.len(), 1);
    assert_eq!(
        wakes[0]
            .0
            .woke
            .report
            .as_ref()
            .unwrap()
            .report
            .build
            .as_deref(),
        Some("43")
    );
    progress(
        &mut brain,
        &report.id(),
        zirc_proto::incident::WorkStatus::Waiting,
        "cc-1",
        at + 1,
    );
    assert!(brain.reported(&report, None, at + 2).is_empty());
    report.build = Some("44".into());
    assert_eq!(brain.reported(&report, None, at + 3).len(), 1);
    assert!(brain.reported(&report, None, at + 4).is_empty());
}

#[test]
fn completion_survives_restart_and_only_new_evidence_reopens_work() {
    use zirc_proto::incident::WorkStatus;
    let (mut brain, at, id) = durable_work();
    let mut report = brain.kept.work[&id]
        .pending
        .waiting
        .woke
        .report
        .as_ref()
        .unwrap()
        .report
        .clone();
    progress(&mut brain, &id, WorkStatus::Done, "cc-1", at + 1);
    let dir = tempfile::tempdir().unwrap();
    let history = dir.path().join("history.db");
    store::save(&history, &brain.kept).unwrap();
    let kept = store::load(&history).unwrap();
    let mut restarted = Brain::new(kept, at + 2);
    assert!(restarted.reported(&report, None, at + 3).is_empty());
    assert_eq!(restarted.kept.work[&id].status, WorkStatus::Done);
    report.build = Some("99".into());
    restarted.reported(&report, None, at + 4);
    assert_eq!(restarted.kept.work[&id].status, WorkStatus::Open);
}

#[test]
fn sqlite_imports_legacy_work_once_and_keeps_status_in_a_column() {
    let (brain, _, id) = durable_work();
    let dir = tempfile::tempdir().unwrap();
    let history = dir.path().join("history.db");
    let mut legacy = serde_json::to_value(&brain.kept).unwrap();
    legacy["work"] = serde_json::to_value(&brain.kept.work).unwrap();
    std::fs::write(path(&history), serde_json::to_vec(&legacy).unwrap()).unwrap();
    let mut imported = store::load(&history).unwrap();
    assert_eq!(imported.work, brain.kept.work);
    imported.work.get_mut(&id).unwrap().status = zirc_proto::incident::WorkStatus::Done;
    store::save(&history, &imported).unwrap();
    let reopened = store::load(&history).unwrap();
    assert_eq!(
        reopened.work[&id].status,
        zirc_proto::incident::WorkStatus::Done
    );
    let db = rusqlite::Connection::open(history.with_file_name("zirc-desks.db")).unwrap();
    let status: String = db
        .query_row("SELECT status FROM desk_work WHERE id = ?1", [&id], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(status, "done");
    let state: String = db
        .query_row("SELECT data FROM desk_state", [], |row| row.get(0))
        .unwrap();
    assert!(
        !serde_json::from_str::<serde_json::Value>(&state)
            .unwrap()
            .as_object()
            .unwrap()
            .contains_key("work")
    );
}

#[test]
fn failed_work_write_rolls_back_the_whole_desk_transaction() {
    let (mut brain, _, id) = durable_work();
    let dir = tempfile::tempdir().unwrap();
    let history = dir.path().join("history.db");
    store::save(&history, &brain.kept).unwrap();
    let before = store::load(&history).unwrap();
    let db = rusqlite::Connection::open(history.with_file_name("zirc-desks.db")).unwrap();
    db.execute_batch("CREATE TRIGGER refuse_work BEFORE INSERT ON desk_work BEGIN SELECT RAISE(ABORT, 'disk test'); END;").unwrap();
    brain.kept.work.get_mut(&id).unwrap().status = zirc_proto::incident::WorkStatus::Done;
    brain.kept.version = "changed".into();
    assert!(store::save(&history, &brain.kept).is_err());
    assert_eq!(store::load(&history).unwrap(), before);
}

#[test]
fn unreadable_work_database_is_an_error_not_an_empty_queue() {
    let dir = tempfile::tempdir().unwrap();
    let history = dir.path().join("history.db");
    std::fs::write(history.with_file_name("zirc-desks.db"), "not a database").unwrap();
    assert!(store::load(&history).is_err());
}

#[test]
fn a_failed_commit_holds_wakes_until_the_retry_succeeds() {
    let dir = tempfile::tempdir().unwrap();
    let history = dir.path().join("history.db");
    let (roles, mut said) = Coworkers::beside(&history);
    let (seated, at) = fixer_seated();
    roles.with(|brain| {
        *brain = seated;
        brain.changed = true;
        ((), Vec::new())
    });
    let db = rusqlite::Connection::open(history.with_file_name("zirc-desks.db")).unwrap();
    db.execute_batch("CREATE TRIGGER refuse_work BEFORE INSERT ON desk_work BEGIN SELECT RAISE(ABORT, 'disk test'); END;").unwrap();
    roles.with(|brain| ((), default_branch(brain, Level::Broken, at)));
    assert!(said.try_recv().is_err());
    assert!(store::load(&history).unwrap().work.is_empty());
    db.execute_batch("DROP TRIGGER refuse_work;").unwrap();
    roles.with(|_| ((), Vec::new()));
    assert!(matches!(said.try_recv().unwrap(), Said::Outs(_)));
    assert_eq!(store::load(&history).unwrap().work.len(), 1);
    roles.with(|_| ((), Vec::new()));
    assert!(said.try_recv().is_err());
}
