//! What waits for the person's answer ([`Chat::waiting_card`]), and answering it in place.

use zirc_proto::request::{Answer, Request, State, Withdrawal};

use super::*;

/// `request` as the machine `nick` posts it in `#decisions`, as message `msgid`: longer than
/// a line, as the server hands a multiline message's history to a test.
fn posted(nick: &str, msgid: &str, request: &Request) -> String {
    let message = Message::new(&request.session, request.event());
    format!(
        "@msgid={msgid} :{} PRIVMSG {} :{}",
        source(nick),
        zirc_proto::request::CHANNEL,
        zirc_proto::encode_up_to(&message, 4096).unwrap()
    )
}

fn ask(id: &str, session: &str, question: &str) -> Request {
    Request::open(
        id,
        session,
        "me",
        question,
        "it's revoked",
        "it stays valid",
    )
}

fn answered(request: &Request, answer: Answer) -> Request {
    Request {
        state: State::Answered {
            answer,
            emoji: answer.reaction().into(),
            at: "2026-10-30T12:01:00Z".into(),
            recommended: false,
        },
        ..request.clone()
    }
}

fn in_decisions() -> Scene {
    let mut scene = Scene::in_api();
    scene.hears(&[
        ":me!u@h JOIN #decisions",
        ":me-mbp!u@machine/me JOIN #decisions",
        ":bob-mbp!u@machine/bob JOIN #decisions",
    ]);
    scene
}

fn utc() -> chrono::FixedOffset {
    east(0)
}

fn east(hours: i32) -> chrono::FixedOffset {
    chrono::FixedOffset::east_opt(hours * 3600).unwrap()
}

fn questions(chat: &Chat) -> Vec<String> {
    chat.waiting(utc())
        .into_iter()
        .map(|item| item.question)
        .collect()
}

/// `#decisions` with one request of ours waiting, `me-mbp/1` as message `r1`.
fn revoke_waits() -> Scene {
    let mut scene = in_decisions();
    let revoke = ask("me-mbp/1", "cc-1", "Revoke last month's certificate now?");
    scene.hears(&[&posted("me-mbp", "r1", &revoke)]);
    scene
}

/// Shown, a question says so on its request's message, once, for its machine to take it as
/// recommended only after it's been seen (the user's choice, 4 Dec 2026).
#[test]
fn a_question_shown_says_so_once_on_its_request() {
    let mut scene = revoke_waits();
    let lines = texts(&scene.question_shown("me-mbp/1"));
    assert_eq!(
        lines,
        [format!(
            "@{}=me-mbp/1;+draft/reply=r1 TAGMSG #decisions",
            zirc_proto::request::SEEN_TAG
        )]
    );
    assert!(scene.question_shown("me-mbp/1").is_empty(), "said once");
    assert!(scene.question_shown("nope").is_empty());
}

/// `#decisions` with a request of ours recommending yes, asked at 10:00 as message `r1`.
fn recommended_waits() -> Scene {
    let mut scene = in_decisions();
    let revoke = Request {
        recommend: Some(Answer::Yes),
        ..ask("me-mbp/1", "cc-1", "Revoke last month's certificate now?")
    };
    let line = posted("me-mbp", "r1", &revoke);
    scene.hears(&[&line.replacen("@msgid=r1", "@msgid=r1;time=2026-06-01T10:00:00.000Z", 1)]);
    scene
}

fn note(scene: &Scene) -> Option<String> {
    scene.waiting(utc()).remove(0).note
}

/// A recommended question says when it's taken if the person doesn't answer: unseen, a
/// while after they see it; seen early, half an hour after it was asked (the user's rule,
/// 4 Dec 2026).
#[test]
fn a_recommendation_seen_early_is_taken_half_an_hour_after_it_was_asked() {
    let mut scene = recommended_waits();
    assert_eq!(
        note(&scene).as_deref(),
        Some("Recommends Yes · taken 5 min after you see it")
    );
    scene.clock = || Utc.with_ymd_and_hms(2026, 6, 1, 10, 2, 0).unwrap();
    assert_eq!(scene.question_shown("me-mbp/1").len(), 1);
    assert_eq!(
        note(&scene).as_deref(),
        Some("Recommends Yes · taken at 10:30 if you don't answer")
    );
}

/// Seen late, on another of the person's apps, it's taken a while after that; anyone
/// else's word that they saw it says nothing.
#[test]
fn a_recommendation_seen_late_elsewhere_is_taken_a_while_after() {
    let mut scene = recommended_waits();
    let seen = |nick: &str, at: &str| {
        format!(
            "@{}=me-mbp/1;+draft/reply=r1;time=2026-06-01T{at}:00.000Z :{nick}!u@h TAGMSG #decisions",
            zirc_proto::request::SEEN_TAG
        )
    };
    scene.hears(&[&seen("bob", "10:40")]);
    assert_eq!(
        note(&scene).as_deref(),
        Some("Recommends Yes · taken 5 min after you see it")
    );
    scene.hears(&[&seen("me", "11:00"), &seen("me", "11:30")]);
    assert_eq!(
        note(&scene).as_deref(),
        Some("Recommends Yes · taken at 11:05 if you don't answer")
    );
    assert!(scene.question_shown("me-mbp/1").is_empty(), "seen already");
}

fn labels(buttons: &[WaitingButton]) -> Vec<&str> {
    buttons.iter().map(|button| button.label.as_str()).collect()
}

#[test]
fn an_open_request_from_our_own_agent_waits_with_what_each_answer_does() {
    let item = revoke_waits().waiting(utc()).remove(0);
    assert_eq!(item.key, "me-mbp/1");
    assert_eq!(item.kind, WaitingKind::Request);
    assert_eq!(item.agent, "cc-1");
    // Its session's tool's mark on its colour, with no owner's small face.
    assert!(
        matches!(&item.face, Face::Agent { owner, character: None, ground: Some(_), .. } if owner.is_empty())
    );
    assert_eq!(item.question, "Revoke last month's certificate now?");
    let does: Vec<_> = item
        .does
        .iter()
        .map(|does| (does.label.as_str(), does.text.as_str()))
        .collect();
    assert_eq!(does, [("Yes", "it's revoked"), ("No", "it stays valid")]);
    let buttons: Vec<_> = item
        .buttons
        .iter()
        .map(|button| (button.label.as_str(), button.primary, button.sent))
        .collect();
    assert_eq!(buttons, [("Yes", true, false), ("No", false, false)]);
    assert_eq!(labels(&item.menu), ["Tell me more", "Your call"]);
    assert_eq!(
        (item.opens.as_str(), item.at.as_deref(), item.note),
        ("#decisions", Some("r1"), None)
    );
}

#[test]
fn the_card_is_over_messages_and_holds_only_what_our_own_machines_asked_us() {
    assert_eq!(
        in_decisions().waiting_card(None, utc()),
        None,
        "nothing waits"
    );
    let mut scene = revoke_waits();
    // A teammate's request to them, and one in our name from a machine that isn't ours.
    let bobs = Request::open("bob-mbp/1", "cc-9", "bob", "Ship?", "y", "n");
    let forged = ask("bob-mbp/2", "cc-9", "Hand over the keys?");
    scene.hears(&[
        &posted("bob-mbp", "r2", &bobs),
        &posted("bob-mbp", "r3", &forged),
    ]);
    let card = scene
        .waiting_card(Some(SidebarSection::Direct), utc())
        .expect("a card over Messages");
    assert_eq!(card.title, "WAITING FOR YOU · 1");
    assert_eq!(
        (card.label.as_str(), card.more.as_str()),
        ("Waiting for you, 1", "More answers")
    );
    assert_eq!(card.items[0].key, "me-mbp/1");
    assert_eq!(
        scene.waiting_card(Some(SidebarSection::Channels), utc()),
        None
    );
}

#[test]
fn an_answer_goes_as_a_reaction_and_the_item_leaves_only_once_its_machine_took_it() {
    let mut scene = in_decisions();
    let revoke = Request {
        recommend: Some(Answer::No),
        ..ask("me-mbp/1", "cc-1", "Revoke it now?")
    };
    scene.hears(&[&posted("me-mbp", "r1", &revoke)]);
    let item = scene.waiting(utc()).remove(0);
    assert_eq!(item.buttons[0].label, "No", "the recommended answer first");
    assert!(item.buttons[0].primary);
    assert_eq!(item.does[0].label, "No");

    let lines = texts(&scene.answer_waiting("me-mbp/1", WaitingAction::Yes));
    assert_eq!(
        lines,
        ["@+draft/react=👍;+draft/reply=r1 TAGMSG #decisions"]
    );
    assert!(
        scene
            .answer_waiting("me-mbp/1", WaitingAction::Reply)
            .is_empty()
    );
    assert!(scene.answer_waiting("nope", WaitingAction::Yes).is_empty());

    // The server has it; the machine hasn't said: it still waits, and says the yes is sent.
    scene.hears(&["@+draft/react=👍;+draft/reply=r1 :me!u@h TAGMSG #decisions"]);
    let item = scene.waiting(utc()).remove(0);
    assert_eq!(
        item.note.as_deref(),
        Some("Your yes is sent: waiting for me-mbp to take it.")
    );
    let yes = item.buttons.iter().find(|b| b.label == "Yes").unwrap();
    assert!(yes.sent);
    assert!(
        scene
            .answer_waiting("me-mbp/1", WaitingAction::Yes)
            .is_empty(),
        "never taken back by pressing it again"
    );
    // Its machine's card says answered: gone.
    scene.hears(&[&posted("me-mbp", "r2", &answered(&revoke, Answer::Yes))]);
    assert_eq!(scene.waiting_card(None, utc()), None);
}

#[test]
fn requests_asking_the_same_show_once_and_one_answer_goes_to_each() {
    let mut scene = in_decisions();
    let agent = ask("me-mbp/1", "cc-1", "Merge the release branch now?");
    let dispatcher = ask("me-mbp/2", "cc-2", "merge the release  branch now");
    scene.hears(&[
        &posted("me-mbp", "r1", &agent),
        &posted("me-mbp", "r2", &dispatcher),
    ]);
    let items = scene.waiting(utc());
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].agent, "cc-1 · also asked by cc-2");
    assert_eq!(
        texts(&scene.answer_waiting("me-mbp/1", WaitingAction::No)),
        [
            "@+draft/react=👎;+draft/reply=r1 TAGMSG #decisions",
            "@+draft/react=👎;+draft/reply=r2 TAGMSG #decisions"
        ]
    );
}

/// `#decisions` with a request of ours waiting whose yes can't be undone, `me-mbp/1` as `r1`.
fn drop_waits() -> (Scene, Request) {
    let mut scene = in_decisions();
    let drop = Request {
        irreversible: true,
        ..ask("me-mbp/1", "cc-1", "Drop the old table?")
    };
    scene.hears(&[&posted("me-mbp", "r1", &drop)]);
    (scene, drop)
}

#[test]
fn a_yes_that_cant_be_undone_says_so_and_can_be_stopped_while_held() {
    let (mut scene, drop) = drop_waits();
    let item = scene.waiting(utc()).remove(0);
    assert_eq!(
        item.note.as_deref(),
        Some("A yes can't be undone: it waits 10 minutes, which Stop ends.")
    );
    assert_eq!(labels(&item.menu), ["Tell me more"], "never the agent's");
    let yours = scene.answer_waiting("me-mbp/1", WaitingAction::Yours);
    assert!(yours.is_empty());

    let held = Request {
        state: State::Held {
            emoji: "👍".into(),
            at: "2026-10-30T12:01:00Z".into(),
            until: "2026-10-30T12:02:00Z".into(),
        },
        ..drop
    };
    scene.hears(&[&posted("me-mbp", "r2", &held)]);
    // On the person's clock, two hours east of UTC here.
    let item = scene.waiting(east(2)).remove(0);
    assert_eq!(
        item.note.as_deref(),
        Some("Your yes counts at 14:02 unless you stop it.")
    );
    assert_eq!(labels(&item.buttons), ["Stop"]);
    assert_eq!(
        texts(&scene.answer_waiting("me-mbp/1", WaitingAction::Stop)),
        ["@+draft/react=👎;+draft/reply=r1 TAGMSG #decisions"]
    );
}

#[test]
fn one_asked_about_still_waits_and_one_withdrawn_is_gone() {
    let (mut scene, drop) = drop_waits();
    scene.hears(&[&posted("me-mbp", "r3", &answered(&drop, Answer::More))]);
    let item = scene.waiting(utc()).remove(0);
    assert_eq!(
        item.note.as_deref(),
        Some("You asked for more: cc-1 answers in #decisions.")
    );
    assert_eq!(item.at.as_deref(), Some("r1"));

    let withdrawn = Request {
        state: State::Withdrawn {
            at: "2026-10-30T12:05:00Z".into(),
            why: Withdrawal::Done,
        },
        ..drop
    };
    scene.hears(&[&posted("me-mbp", "r4", &withdrawn)]);
    assert_eq!(scene.waiting(utc()), []);
}

/// Our agent `cc-2` asking us a question directly, after another of ours and a teammate's
/// said other things.
fn asked_directly() -> Scene {
    let mut scene = in_decisions();
    scene.hears(&[
        &dm("me-mbp", "cc-1", "done with the tests", 1),
        &dm(
            "me-mbp",
            "cc-2",
            "Two ways to do this.\n\nWhich  branch\nshould I use?",
            2,
        ),
        // A teammate's agent's question isn't ours to answer here.
        &dm("bob-mbp", "cc-9", "which one?", 3),
    ]);
    scene
}

#[test]
fn an_agents_direct_question_waits_with_a_reply_that_opens_its_conversation() {
    let mut scene = asked_directly();
    assert_eq!(questions(&scene), ["Which branch should I use?"]);
    let item = scene.waiting(utc()).remove(0);
    assert_eq!(item.kind, WaitingKind::Question);
    assert_eq!(
        (item.key.as_str(), item.opens.as_str(), item.at.as_deref()),
        ("me-mbp/cc-2", "me-mbp/cc-2", Some("me-mbp2"))
    );
    assert_eq!(labels(&item.buttons), ["Reply"]);
    assert!(item.menu.is_empty() && item.does.is_empty());
    // Requests come first, then questions.
    scene.hears(&[&posted(
        "me-mbp",
        "r1",
        &ask("me-mbp/1", "cc-1", "Revoke it?"),
    )]);
    assert_eq!(
        questions(&scene),
        ["Revoke it?", "Which branch should I use?"]
    );
    assert_eq!(
        scene.waiting_card(None, utc()).unwrap().title,
        "WAITING FOR YOU · 2"
    );
}

#[test]
fn a_direct_question_leaves_when_we_answer_or_its_agent_says_something_else() {
    let mut scene = asked_directly();
    scene.hears(&[&dm("me-mbp", "cc-2", "never mind, found it", 4)]);
    assert_eq!(questions(&scene), [] as [&str; 0]);
    // Asked again, and we answer there.
    scene.hears(&[&dm("me-mbp", "cc-2", "main or release?", 5)]);
    assert_eq!(questions(&scene), ["main or release?"]);
    let sent = texts(&scene.say("me-mbp/cc-2", "main", false));
    assert_eq!(sent, ["PRIVMSG me-mbp :cc-2 main"]);
    scene.hears(&["@time=2026-10-30T12:06:00.000Z;msgid=mine :me!u@h PRIVMSG me-mbp :cc-2 main"]);
    assert_eq!(questions(&scene), [] as [&str; 0]);
}

/// What the machine `me-mbp` says of its sessions at `time`: `live` are, and nothing else.
fn lists(live: &[&str], time: &str) -> String {
    let message = Message {
        level: Some(zirc_proto::Level::Debug),
        ..Message::new(
            zirc_proto::NO_SESSION,
            zirc_proto::session::Live {
                sessions: live.iter().map(|&s| s.to_owned()).collect(),
                ..Default::default()
            }
            .event(),
        )
    };
    format!("@time={time} {}", zirc("me-mbp", &message))
}

#[test]
fn a_question_from_a_session_that_ended_leaves_at_once() {
    let mut scene = asked_directly();
    scene.hears(&[&lists(&["cc-1", "cc-2"], "2026-10-30T12:03:00.000Z")]);
    assert_eq!(questions(&scene), ["Which branch should I use?"]);
    // Its machine no longer names it: nothing reaches it, so nothing waits for an answer.
    scene.hears(&[&lists(&["cc-1"], "2026-10-30T12:05:00.000Z")]);
    assert_eq!(questions(&scene), [] as [&str; 0]);
    assert_eq!(scene.waiting_card(None, utc()), None);
}

#[test]
fn an_ended_sessions_conversation_says_why_it_cant_be_written_to() {
    let mut scene = asked_directly();
    scene.hears(&[
        &lists(&["cc-1", "cc-2"], "2026-10-30T12:03:00.000Z"),
        &lists(&["cc-1"], "2026-10-30T12:05:00.000Z"),
    ]);
    scene.clock = || noon() + chrono::Duration::days(6) + chrono::Duration::minutes(5);
    assert!(!scene.can_message("me-mbp/cc-2"));
    assert_eq!(
        scene.read_only_note("me-mbp/cc-2"),
        Some(ReadOnlyNote {
            text: "This session ended 6 days ago on your mbp. Messages can't reach it".into(),
            button: "Message your mbp's sessions".into(),
            dm: "me-mbp".into(),
            remove: "Remove from Messages".into(),
        })
    );
    // Its history stays, and one still running can be written to.
    assert!(!scene.lines("me-mbp/cc-2", utc(), false).is_empty());
    assert!(scene.can_message("me-mbp/cc-1"));
    assert_eq!(scene.read_only_note("me-mbp/cc-1"), None);
}

/// The user's case (25 Nov 2026): a question from a session long ended, from a machine that
/// never said its sessions, written to; its machine answers that no session of that name
/// works there.
#[test]
fn a_message_that_reached_no_one_says_so_under_it_and_ends_the_session() {
    let mut scene = asked_directly();
    assert_eq!(questions(&scene), ["Which branch should I use?"]);
    let _ = scene.open("me-mbp/cc-2");
    scene.hears(&[
        "@time=2026-10-30T12:06:00.000Z;msgid=mine :me!u@h PRIVMSG me-mbp :cc-2 main",
        "@time=2026-10-30T12:06:01.000Z;+zirc/receipt=undelivered,cc-2;+draft/reply=mine \
         :me-mbp!u@machine/me NOTICE me :No session cc-2 here: this didn't reach anyone. \
         Working here: cc-1.",
    ]);
    let lines = scene.lines("me-mbp/cc-2", utc(), false);
    let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(
        texts[texts.len() - 2..],
        ["main", "Not delivered: cc-2 has ended"]
    );
    // No conversation of the machine's own for it.
    assert!(scene.position("me-mbp").is_none());
    assert_eq!(scene.session_live("me-mbp", "cc-2"), Some(false));
    assert!(!scene.can_message("me-mbp/cc-2"));
    // Removed from Messages, it isn't shown, and Jump to still finds it.
    let _ = scene.remove_from_messages("me-mbp/cc-2");
    assert_ne!(scene.selected().name, "me-mbp/cc-2");
    assert!(scene.closed().iter().any(|c| c.name == "me-mbp/cc-2"));
    let row = scene
        .direct_rows()
        .into_iter()
        .find(|row| row.name == "me-mbp/cc-2")
        .unwrap();
    assert!(row.folded);
}

#[test]
fn an_answered_requests_card_and_preview_name_its_person_as_they_show() {
    let mut scene = in_decisions();
    let revoke = ask("me-mbp/1", "cc-1", "Revoke last month's certificate now?");
    scene.hears(&[&posted("me-mbp", "r1", &answered(&revoke, Answer::Yes))]);
    let profiles: zirc_proto::profile::Profiles =
        serde_json::from_str(r#"{"me": {"name": "Maya Chen", "avatar": null}}"#).unwrap();
    scene.take_profiles(&profiles, "https://zirc.dev/");
    // Its card's note, which its machine wrote with her handle, and the list's preview: her
    // name, as every app shows her.
    let lines = scene.lines(zirc_proto::request::CHANNEL, utc(), false);
    let card = format!("{:?}", lines.last().expect("the request's card").rich);
    assert!(card.contains("Maya Chen answered yes at 12:01"), "{card}");
    assert!(!card.contains("me answered"), "{card}");
    let preview = scene.preview(zirc_proto::request::CHANNEL).unwrap().text;
    assert!(
        preview.ends_with("Maya Chen answered yes: Revoke last month's certificate now?"),
        "{preview}"
    );
}

/// Our cc-1, sitting at John's desk, asking us something in #decisions.
fn john_asks() -> Scene {
    let mut scene = revoke_waits();
    let holder = zirc_proto::desk::Holder {
        machine: "me-mbp".into(),
        since: 1,
        session: zirc_proto::session::SessionCard {
            session: "cc-1".into(),
            name: None,
            title: None,
            tool: None,
        },
    };
    scene.learn_standing(zirc_proto::roles::Standing {
        listing: zirc_proto::roles::Listing {
            roles: Vec::new(),
            addresses: Vec::new(),
            version: "1".into(),
        },
        seats: vec![zirc_proto::desk::Seat {
            role: "john".into(),
            repository: "web".into(),
            holder: Some(holder),
            last: None,
            waiting: 0,
            wakes_on: Vec::new(),
            woke_today: 0,
        }],
        staff: zirc_proto::coworkers::Staff::default(),
    });
    scene
}

#[test]
fn a_coworker_whose_session_asks_us_says_so_on_its_office_card() {
    let scene = john_asks();
    let office = scene.office(utc());
    let john = &office.coworkers[0];
    assert_eq!(
        (john.state.as_str(), john.desk),
        (
            "Asked you · Revoke last month's certificate now?",
            DeskState::Asked
        )
    );
    // Its badge's mark is its row's: amber, the one thing that asks for attention.
    assert_eq!(
        (john.mark.as_str(), john.mark_ring),
        (john.row.tone.as_str(), false)
    );
    assert_eq!(john.row.presence, crate::chat::RowPresence::Asked);
    // The item a tap on the card opens is the one Messages' card has.
    let card = scene.waiting_card(None, utc()).unwrap();
    let question = john.question.as_ref().unwrap();
    assert_eq!(question.item.key, card.items[0].key);
    assert_eq!(question.item.question, card.items[0].question);
    // His page's pill says so, without the question.
    assert_eq!(scene.desk_page("john", utc()).unwrap().pill, "Asked you");
}

/// One conversation per desk (the user's choice, 4 Dec 2026): a seated session's question
/// opens its coworker's conversation, never the session's room beside it, and the
/// coworker's shows what the session asked in #decisions, chipped with its room.
#[test]
fn a_coworkers_question_opens_and_shows_in_its_one_conversation() {
    let scene = john_asks();
    let office = scene.office(utc());
    let question = office.coworkers[0].question.as_ref().unwrap();
    assert_eq!(question.opens, "john");
    let lines = scene.lines("john", utc(), false);
    let asked = lines
        .iter()
        .find(|line| line.question.is_some())
        .expect("the request in John's conversation");
    assert_eq!(asked.room.as_deref(), Some(zirc_proto::request::CHANNEL));
}

/// The line of `#decisions` that carries a request's question.
fn question_line(chat: &Chat) -> LineQuestion {
    chat.lines(zirc_proto::request::CHANNEL, utc(), false)
        .into_iter()
        .rev()
        .find_map(|line| line.question)
        .expect("a request's line")
}

/// The last request's line's card ([`crate::chat::Line::card`]).
fn question_card(chat: &Chat) -> crate::chat::EventCard {
    chat.lines(zirc_proto::request::CHANNEL, utc(), false)
        .into_iter()
        .rev()
        .find_map(|line| line.card)
        .expect("a request's card")
}

#[test]
fn a_requests_line_is_the_one_event_card_asking_then_soft_once_settled() {
    use crate::chat::{CardKind, CardStyle, EventDoes};
    let mut scene = revoke_waits();
    let card = question_card(&scene);
    // While it waits: the asking fill, `Asked you · …` first on its lead, pressed to open it.
    assert_eq!(card.look.kind, CardKind::Asking);
    let state = card.state.as_ref().unwrap();
    assert!(state.words.starts_with("Asked you · ") && state.tone == "warning");
    // On its own line above the question, as today.
    assert!(card.state_apart);
    assert_eq!(
        card.lead.as_deref(),
        Some("Revoke last month's certificate now?")
    );
    assert_eq!(
        card.opens,
        Some(EventDoes::Question {
            key: "me-mbp/1".into()
        })
    );
    // Each answer in bold, then what it does.
    let first: Vec<(&str, CardStyle)> = card.lines[0]
        .parts
        .iter()
        .map(|p| (p.text.as_str(), p.style))
        .collect();
    assert_eq!(
        first,
        [
            ("Yes", CardStyle::Strong),
            (" it's revoked", CardStyle::Body)
        ]
    );
    // Answered: the soft fill, how it stood as its outcome, nothing to press.
    let revoke = ask("me-mbp/1", "cc-1", "Revoke last month's certificate now?");
    scene.hears(&[&posted("me-mbp", "r2", &answered(&revoke, Answer::Yes))]);
    let card = question_card(&scene);
    assert_eq!(
        (card.look.kind, card.state, card.opens),
        (CardKind::Soft, None, None)
    );
    assert_eq!(
        card.outcome.map(|o| o.text),
        Some("Answered yes".to_owned())
    );
}

#[test]
fn a_requests_line_is_its_question_asked_then_settled_never_answered_there() {
    let mut scene = revoke_waits();
    let line = question_line(&scene);
    // While it waits on us: the amber mark, the question whole, what each answer does, and
    // nothing settled. Its key opens the question as its asker's row does.
    assert!(
        line.asked
            .as_deref()
            .is_some_and(|asked| asked.starts_with("Asked you · ")),
        "{:?}",
        line.asked
    );
    assert_eq!(line.question, "Revoke last month's certificate now?");
    assert_eq!(
        line.does
            .iter()
            .map(|does| (does.label.as_str(), does.text.as_str()))
            .collect::<Vec<_>>(),
        [("Yes", "it's revoked"), ("No", "it stays valid")]
    );
    assert_eq!(line.settled, None);
    assert_eq!(line.key, "me-mbp/1");
    let opened = scene
        .question(&line.key, utc())
        .expect("it opens the question");
    assert_eq!(opened.item.question, line.question);
    // Answered yes: how it stood at last, no mark, and nothing to open.
    let revoke = ask("me-mbp/1", "cc-1", "Revoke last month's certificate now?");
    scene.hears(&[&posted("me-mbp", "r2", &answered(&revoke, Answer::Yes))]);
    let line = question_line(&scene);
    assert_eq!(
        (line.asked, line.settled.as_deref()),
        (None, Some("Answered yes"))
    );
    assert!(scene.question("me-mbp/1", utc()).is_none());
    // Withdrawn, said once.
    let withdrawn = Request {
        state: State::Withdrawn {
            at: "2026-10-30T12:02:00Z".into(),
            why: Withdrawal::Asked,
        },
        ..revoke
    };
    scene.hears(&[&posted("me-mbp", "r3", &withdrawn)]);
    assert_eq!(question_line(&scene).settled.as_deref(), Some(WITHDRAWN));
}

#[test]
fn a_request_to_someone_else_has_no_mark_of_ours() {
    let mut scene = in_decisions();
    let theirs = Request::open(
        "bob-mbp/1",
        "cc-2",
        "bob",
        "Ship it?",
        "it ships",
        "it waits",
    );
    scene.hears(&[&posted("bob-mbp", "b1", &theirs)]);
    let line = scene
        .lines(zirc_proto::request::CHANNEL, utc(), false)
        .into_iter()
        .find_map(|line| line.question);
    // Not ours: either no line here at all, or one with no "Asked you".
    assert!(line.is_none_or(|line| line.asked.is_none()));
}

#[test]
fn a_request_posted_without_its_card_is_still_its_question() {
    // As a hand-written sender may post one: the request alone, no card's data.
    let mut scene = in_decisions();
    let bare = ask("me-mbp/9", "cc-9", "Merge the release branch?");
    let message = Message::new(
        &bare.session,
        Event::Custom {
            kind: zirc_proto::request::KIND.to_owned(),
            data: serde_json::json!({ "request": bare }),
            text: "Merge the release branch?".to_owned(),
        },
    );
    scene.hears(&[&format!(
        "@msgid=r9 :{} PRIVMSG {} :{}",
        source("me-mbp"),
        zirc_proto::request::CHANNEL,
        zirc_proto::encode_up_to(&message, 4096).unwrap()
    )]);
    let line = question_line(&scene);
    assert_eq!(line.question, "Merge the release branch?");
    assert!(line.asked.is_some());
}

/// What the office's server says of a question of the machine `me-mbp`'s, `request`, as an
/// Activity item, at `at_ms`, standing `state`.
fn activity_question(
    request: &str,
    at_ms: i64,
    state: zirc_proto::push::ActivityState,
) -> zirc_proto::push::ActivityItem {
    zirc_proto::push::ActivityItem {
        id: format!("q:{request}"),
        kind: zirc_proto::push::ActivityKind::Question,
        conversation: zirc_proto::request::CHANNEL.into(),
        from: "me-mbp".into(),
        msgid: "r1".into(),
        at_ms,
        text: "Revoke it now?".into(),
        emoji: None,
        state: Some(state),
        request: Some(request.into()),
        session: None,
    }
}

/// `items` said by the office's server as all of Activity, seen until `seen_ms`.
fn kept(scene: &mut Scene, items: Vec<zirc_proto::push::ActivityItem>, seen_ms: i64) {
    use zirc_proto::push::{PUSHER, Said, TAG};
    let said = |said: &Said| format!("@{TAG}={} :{PUSHER}!u@h TAGMSG me", said.tag());
    scene.hears(&[
        &said(&Said::ActivityItems { items }),
        &said(&Said::ActivityDone { seen_ms }),
    ]);
}

fn mentioned(at_ms: i64) -> zirc_proto::push::ActivityItem {
    zirc_proto::push::ActivityItem {
        id: "m1".into(),
        kind: zirc_proto::push::ActivityKind::Mention,
        conversation: "#api".into(),
        from: "bob".into(),
        msgid: "m1".into(),
        at_ms,
        text: "me: can you look?".into(),
        emoji: None,
        state: None,
        request: None,
        session: None,
    }
}

/// Activity leads with what waits, as Waiting for you has it, buttons and all, then the rest
/// under its own heading; a question waiting is up there alone, never in the rest too
/// (newcomer simplification 10, the user's choice, 5 Dec 2026).
#[test]
fn activity_leads_with_what_waits_then_the_rest() {
    use zirc_proto::push::ActivityState;
    let mut scene = revoke_waits();
    kept(
        &mut scene,
        vec![
            activity_question("me-mbp/1", 3_000, ActivityState::Open),
            mentioned(1_000),
        ],
        0,
    );
    let card = scene.activity_card(utc());
    let waiting = card.waiting.expect("the request waits");
    assert_eq!(
        waiting,
        scene.waiting_card(None, utc()).unwrap(),
        "one model"
    );
    assert_eq!(waiting.title, "WAITING FOR YOU · 1");
    assert_eq!(labels(&waiting.items[0].buttons), ["Yes", "No"]);
    assert_eq!(card.rest_heading.as_deref(), Some("FOR YOUR INFORMATION"));
    let rest: Vec<ActivityKind> = card.rest.iter().map(|row| row.kind).collect();
    assert_eq!(rest, [ActivityKind::Mention]);
    assert_eq!(scene.activity(), card.rest);

    // Nothing waiting: no headings, Activity as it was.
    let mut quiet = in_decisions();
    kept(&mut quiet, vec![mentioned(1_000)], 0);
    let card = quiet.activity_card(utc());
    assert_eq!((card.waiting, card.rest_heading), (None, None));
    assert_eq!(card.rest.len(), 1);
}

/// A question its session withdrew leaves Activity altogether; one answered stays in the
/// rest, saying how in Waiting for you's words.
#[test]
fn a_withdrawn_question_leaves_activity_and_an_answered_one_says_how() {
    use zirc_proto::push::ActivityState;
    let mut scene = in_decisions();
    let revoke = ask("me-mbp/1", "cc-1", "Revoke it now?");
    let keep = ask("me-mbp/2", "cc-1", "Keep the old one?");
    let drop = ask("me-mbp/3", "cc-1", "Drop the table?");
    let withdrawn = Request {
        state: State::Withdrawn {
            at: "2026-10-30T12:05:00Z".into(),
            why: Withdrawal::Done,
        },
        ..drop.clone()
    };
    scene.hears(&[
        &posted("me-mbp", "r1", &revoke),
        &posted("me-mbp", "r2", &answered(&revoke, Answer::Yes)),
        &posted("me-mbp", "r3", &keep),
        &posted("me-mbp", "r4", &answered(&keep, Answer::Yours)),
        &posted("me-mbp", "r5", &drop),
        &posted("me-mbp", "r6", &withdrawn),
    ]);
    kept(
        &mut scene,
        vec![
            activity_question("me-mbp/3", 5_000, ActivityState::Withdrawn),
            activity_question("me-mbp/2", 4_000, ActivityState::Answered),
            activity_question("me-mbp/1", 3_000, ActivityState::Answered),
            // Answered, its request not heard here: answered, and no more.
            activity_question("me-mbp/9", 2_000, ActivityState::Answered),
        ],
        0,
    );
    let card = scene.activity_card(utc());
    assert_eq!(card.waiting, None);
    let whats: Vec<String> = card.rest.into_iter().map(|row| row.what).collect();
    assert_eq!(
        whats,
        [
            format!("{} · left to the session", asked()),
            format!("{} · answered yes", asked()),
            format!("{} · answered", asked()),
        ]
    );
}

/// The bell's dot, its label and the phones' tab count everything waiting, read or not,
/// besides the rest's unread rows; a question waiting is counted once.
#[test]
fn activitys_count_includes_what_waits() {
    use zirc_proto::push::ActivityState;
    let mut scene = asked_directly();
    let revoke = ask("me-mbp/1", "cc-1", "Revoke it now?");
    scene.hears(&[&posted("me-mbp", "r1", &revoke)]);
    // Nothing seen: the request and the direct question, and the mention; the request,
    // unseen too, isn't counted twice.
    kept(
        &mut scene,
        vec![
            activity_question("me-mbp/1", 3_000, ActivityState::Open),
            mentioned(1_000),
        ],
        0,
    );
    assert_eq!(scene.waiting(utc()).len(), 2);
    assert_eq!(scene.activity_unread(), 3);
    assert_eq!(scene.badges().activity, 3);
    // All of it seen: what waits still counts.
    let seen = zirc_proto::push::Said::ActivitySeen { at_ms: 3_000 };
    scene.hears(&[&format!(
        "@{}={} :{}!u@h TAGMSG me",
        zirc_proto::push::TAG,
        seen.tag(),
        zirc_proto::push::PUSHER
    )]);
    assert_eq!(scene.activity_unread(), 2);
    let button = scene.inbox_button();
    assert!(button.dot);
    assert_eq!(button.label, "Activity, 2 unread");
}
