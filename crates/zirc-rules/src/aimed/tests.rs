use super::*;

fn said<'a>(conversation: &'a str, body: &'a str) -> Heard<'a> {
    Heard {
        conversation,
        command: "PRIVMSG",
        body,
        reaction: None,
        to_theirs: false,
    }
}

fn zirc(event: zirc_proto::Event) -> String {
    zirc_proto::encode_up_to(&Message::new("cc-1", event), 16_384).unwrap()
}

fn nobodys(_: &str) -> bool {
    false
}

fn kind(aimed: Option<Aimed>) -> Option<ActivityKind> {
    aimed.map(|aimed| aimed.kind)
}

#[test]
fn mentions_and_replies_in_channels_only() {
    assert_eq!(
        kind(aimed("ada", nobodys, &said("#api", "ada: look?"))),
        Some(ActivityKind::Mention)
    );
    assert_eq!(
        kind(aimed("ada", nobodys, &said("#api", "adam: look?"))),
        None
    );
    let reply = Heard {
        to_theirs: true,
        ..said("#api", "agreed")
    };
    assert_eq!(
        kind(aimed("ada", nobodys, &reply)),
        Some(ActivityKind::Reply)
    );
    // A person's direct message, a reply in one included, is the sidebar's.
    assert_eq!(
        kind(aimed("ada", nobodys, &said("bob", "ada, lunch?"))),
        None
    );
    let direct_reply = Heard {
        to_theirs: true,
        ..said("bob", "agreed")
    };
    assert_eq!(kind(aimed("ada", nobodys, &direct_reply)), None);
}

#[test]
fn reactions_to_theirs_anywhere() {
    let reaction = Heard {
        command: "TAGMSG",
        body: "",
        reaction: Some("👍"),
        to_theirs: true,
        conversation: "bob",
    };
    let got = aimed("ada", nobodys, &reaction).unwrap();
    assert_eq!(got.kind, ActivityKind::Reaction);
    assert_eq!(got.emoji.as_deref(), Some("👍"));
    let elsewhere = Heard {
        to_theirs: false,
        ..reaction
    };
    assert_eq!(aimed("ada", nobodys, &elsewhere), None);
}

#[test]
fn an_agents_question_answered_or_not() {
    let mut asked = Request::open("mbp/1", "cc-1", "ada", "Drop it?", "drops it", "keeps it");
    let body = zirc(asked.event());
    let got = aimed("ada", nobodys, &said("#decisions", &body)).unwrap();
    assert_eq!(got.kind, ActivityKind::Question);
    assert_eq!(got.id.as_deref(), Some("q:mbp/1"));
    assert_eq!(got.state, Some(ActivityState::Open));
    assert_eq!(got.session.as_deref(), Some("cc-1"));
    assert_eq!(words(&body), "Drop it?");
    assert_eq!(aimed("bob", nobodys, &said("#decisions", &body)), None);

    asked.state = zirc_proto::request::State::Withdrawn {
        at: "2026-11-30T10:00:00Z".into(),
        why: zirc_proto::request::Withdrawal::Asked,
    };
    let body = zirc(asked.event());
    let got = aimed("ada", nobodys, &said("#decisions", &body)).unwrap();
    assert_eq!(got.state, Some(ActivityState::Withdrawn));
}

#[test]
fn a_sessions_own_question_to_them_alone() {
    let body = zirc(zirc_proto::Event::Text {
        body: "Shall I land it?".into(),
    });
    let got = aimed("ada", nobodys, &said("mbp", &body)).unwrap();
    assert_eq!(got.kind, ActivityKind::Question);
    assert_eq!(
        got.session.as_deref(),
        Some("cc-1"),
        "its conversation opens"
    );
    let told = zirc(zirc_proto::Event::Text {
        body: "Landed it.".into(),
    });
    assert_eq!(aimed("ada", nobodys, &said("mbp", &told)), None);
    // A person asking is a direct message.
    assert_eq!(
        aimed("ada", nobodys, &said("bob", "Shall I land it?")),
        None
    );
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
fn a_landing_from_their_machine_failing_is_one_item() {
    let mine = |machine: &str| machine == "ada-mbp";
    let failed = landing("failed", "ada-mbp", "cc-1: monorepo/12 failed");
    let got = aimed("ada", mine, &said("#agents", &failed)).unwrap();
    assert_eq!(got.kind, ActivityKind::Landing);
    assert_eq!(got.id.as_deref(), Some("l:monorepo/12"));
    assert_eq!(got.state, Some(ActivityState::Failed));
    assert_eq!(words(&failed), "cc-1: monorepo/12 failed");

    // Someone else's machine, or one of theirs that didn't fail, isn't theirs to hear.
    assert_eq!(aimed("bob", nobodys, &said("#agents", &failed)), None);
    let passed = landing("passed", "ada-mbp", "cc-1: monorepo/12 landed");
    assert_eq!(aimed("ada", mine, &said("#agents", &passed)), None);
    let named = landing("passed", "bob-mbp", "cc-1: monorepo/12 landed, thanks ada");
    let got = aimed("ada", mine, &said("#agents", &named)).unwrap();
    assert_eq!(got.state, Some(ActivityState::Landed));

    // CI naming them is the landing's item too, not a mention of its own.
    let named = landing("running", "bob-mbp", "cc-1: monorepo/12 needs ada's review");
    let got = aimed("ada", mine, &said("#agents", &named)).unwrap();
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
