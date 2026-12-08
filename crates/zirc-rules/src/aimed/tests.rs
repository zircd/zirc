use super::*;

fn said<'a>(conversation: &'a str, body: &'a str) -> Heard<'a> {
    Heard {
        conversation,
        command: "PRIVMSG",
        body,
        reaction: None,
        to_theirs: false,
        session: None,
    }
}

fn zirc(event: zirc_proto::Event) -> String {
    zirc_proto::encode_up_to(&Message::new("cc-1", event), 16_384).unwrap()
}

/// What `heard` is in `me`'s Activity while an app of theirs is in front.
fn aimed(me: &str, heard: &Heard<'_>) -> Option<Aimed> {
    super::aimed(me, heard, false)
}

fn kind(aimed: Option<Aimed>) -> Option<ActivityKind> {
    aimed.map(|aimed| aimed.kind)
}

#[test]
fn mentions_and_replies_in_channels_only() {
    assert_eq!(
        kind(aimed("ada", &said("#api", "ada: look?"))),
        Some(ActivityKind::Mention)
    );
    assert_eq!(kind(aimed("ada", &said("#api", "adam: look?"))), None);
    let reply = Heard {
        to_theirs: true,
        ..said("#api", "agreed")
    };
    assert_eq!(kind(aimed("ada", &reply)), Some(ActivityKind::Reply));
    // A person's direct message, a reply in one included, is the sidebar's.
    assert_eq!(kind(aimed("ada", &said("bob", "ada, lunch?"))), None);
    let direct_reply = Heard {
        to_theirs: true,
        ..said("bob", "agreed")
    };
    assert_eq!(kind(aimed("ada", &direct_reply)), None);
}

#[test]
fn a_sessions_mention_or_reply_says_which_session() {
    let body = zirc(zirc_proto::Event::Text {
        body: "ada: look?".into(),
    });
    let got = aimed("ada", &said("#agents", &body)).unwrap();
    assert_eq!(got.kind, ActivityKind::Mention);
    assert_eq!(got.session.as_deref(), Some("cc-1"), "named by its title");
    let reply = Heard {
        to_theirs: true,
        ..said("#agents", &body)
    };
    assert_eq!(
        aimed("ada", &reply).unwrap().session.as_deref(),
        Some("cc-1")
    );
    // A person's mention names no session.
    assert_eq!(
        aimed("ada", &said("#api", "ada: look?")).unwrap().session,
        None
    );
}

#[test]
fn reactions_to_theirs_anywhere() {
    let reaction = Heard {
        command: "TAGMSG",
        body: "",
        reaction: Some("👍"),
        to_theirs: true,
        conversation: "bob",
        session: None,
    };
    let got = aimed("ada", &reaction).unwrap();
    assert_eq!(got.kind, ActivityKind::Reaction);
    assert_eq!(got.emoji.as_deref(), Some("👍"));
    assert_eq!(got.session, None);
    // A machine's session that reacted is named, as its machine says which.
    let by_session = Heard {
        session: Some("cc-1"),
        ..reaction.clone()
    };
    assert_eq!(
        aimed("ada", &by_session).unwrap().session.as_deref(),
        Some("cc-1")
    );
    let elsewhere = Heard {
        to_theirs: false,
        ..reaction
    };
    assert_eq!(aimed("ada", &elsewhere), None);
}

#[test]
fn an_agents_question_answered_or_not() {
    let mut asked = Request::open("mbp/1", "cc-1", "ada", "Drop it?", "drops it", "keeps it");
    let body = zirc(asked.event());
    let got = aimed("ada", &said("#decisions", &body)).unwrap();
    assert_eq!(got.kind, ActivityKind::Question);
    assert_eq!(got.id.as_deref(), Some("q:mbp/1"));
    assert_eq!(got.state, Some(ActivityState::Open));
    assert_eq!(got.session.as_deref(), Some("cc-1"));
    assert_eq!(words(&body), "Drop it?");
    assert_eq!(aimed("bob", &said("#decisions", &body)), None);

    asked.state = zirc_proto::request::State::Withdrawn {
        at: "2026-11-30T10:00:00Z".into(),
        why: zirc_proto::request::Withdrawal::Asked,
    };
    let body = zirc(asked.event());
    let got = aimed("ada", &said("#decisions", &body)).unwrap();
    assert_eq!(got.state, Some(ActivityState::Withdrawn));
}

#[test]
fn a_sessions_own_question_to_them_alone() {
    let body = zirc(zirc_proto::Event::Text {
        body: "Shall I land it?".into(),
    });
    let got = aimed("ada", &said("mbp", &body)).unwrap();
    assert_eq!(got.kind, ActivityKind::Question);
    assert_eq!(
        got.session.as_deref(),
        Some("cc-1"),
        "its conversation opens"
    );
    let told = zirc(zirc_proto::Event::Text {
        body: "Landed it.".into(),
    });
    assert_eq!(aimed("ada", &said("mbp", &told)), None);
    // A person asking is a direct message.
    assert_eq!(aimed("ada", &said("bob", "Shall I land it?")), None);
}

fn landing(state: &str, machine: &str, text: &str) -> String {
    zirc(zirc_proto::Event::Custom {
        kind: LANDING_KIND.into(),
        data: serde_json::to_value(Data {
            landing: Some("monorepo/12".into()),
            state: Some(state.into()),
            machine: Some(machine.into()),
            session: Some("cc-1".into()),
            ..Data::default()
        })
        .unwrap(),
        text: text.into(),
    })
}

#[test]
fn a_landing_failing_is_no_item_but_one_naming_them_is() {
    // Theirs failing is no item (the user's choice, 1 Dec 2026: "Drop them"): its session
    // wakes for it, and #agents and its row say it.
    let failed = landing("failed", "ada-mbp", "cc-1: monorepo/12 failed");
    assert_eq!(aimed("ada", &said("#agents", &failed)), None);
    assert_eq!(words(&failed), "cc-1: monorepo/12 failed");
    let passed = landing("passed", "ada-mbp", "cc-1: monorepo/12 landed");
    assert_eq!(aimed("ada", &said("#agents", &passed)), None);
    // CI naming them is the landing's item, not a mention of its own.
    let named = landing("running", "bob-mbp", "cc-1: monorepo/12 needs ada's review");
    let got = aimed("ada", &said("#agents", &named)).unwrap();
    assert_eq!(got.kind, ActivityKind::Landing);
    assert_eq!(got.id.as_deref(), Some("l:monorepo/12"));
}

#[test]
fn a_question_ends_in_a_question_mark() {
    assert_eq!(words("\x01ACTION waves\x01"), "waves");
    assert_eq!(words(&"word ".repeat(100)).chars().count(), 280);
    assert!(asks_in_words("ready?"));
    assert!(!asks_in_words("ready."));
}

#[test]
fn a_zirc_lines_session_is_read_from_its_body() {
    let body = zirc(zirc_proto::Event::Text {
        body: "taking: the login page".into(),
    });
    assert_eq!(session(&body).as_deref(), Some("cc-1"));
    // A person's words say none.
    assert_eq!(session("ada: look?"), None);
}

#[test]
fn a_direct_message_is_activity_only_while_they_are_away() {
    let hello = said("bob", "are you there?");
    assert_eq!(super::aimed("ada", &hello, false), None);
    let got = super::aimed("ada", &hello, true).unwrap();
    assert_eq!(got.kind, ActivityKind::Direct);
    // One item for the conversation, which its next message takes the place of.
    assert_eq!(got.id.as_deref(), Some("d:bob"));
    assert_eq!(
        super::aimed("ada", &said("Bob", "still there?"), true)
            .unwrap()
            .id
            .as_deref(),
        Some("d:bob")
    );
    // A session's question to them is a question either way.
    let asks = zirc(zirc_proto::Event::Text {
        body: "Shall I land it?".into(),
    });
    assert_eq!(
        kind(super::aimed("ada", &said("mbp", &asks), true)),
        Some(ActivityKind::Question)
    );
    // Away changes nothing of a channel: only what names or answers them is aimed at them.
    assert_eq!(super::aimed("ada", &said("#api", "lunch?"), true), None);
}
