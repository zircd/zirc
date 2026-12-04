//! What a sidebar's parts say as the user chose them on 30 Nov 2026: a person in one line
//! with one last word, the rooms and the hot desks as a few rows then how many more, with
//! what's unread or asked never held back, and a folded part's count and whether it asked.

use super::office::*;
use super::*;

/// The office with henrik and his machine, and andre away at lunch.
fn peopled() -> Scene {
    let mut scene = office();
    scene.hears(&[
        ":me!u@h JOIN #agents",
        ":henrik!u@h JOIN #agents",
        ":henrik-mbp!u@machine/henrik JOIN #agents",
        ":andre!u@h JOIN #agents",
        ":andre!u@h AWAY :lunch",
    ]);
    scene
}

#[test]
fn a_persons_one_line_row_ends_with_their_sessions_never_that_theyre_away() {
    let mut scene = peopled();
    scene.hears(&[&live_away("henrik-mbp", &["cc-1", "cc-2", "cc-3"], &[])]);
    let office = scene.office(utc());
    let states: Vec<(&str, Option<&str>)> = office
        .people
        .iter()
        .map(|p| (p.nick.as_str(), p.state.as_deref()))
        .collect();
    assert_eq!(states, [("henrik", Some("3 sessions")), ("andre", None)]);
    // Away is the ring alone (the user's choice, 1 Dec 2026); the label says it in words.
    let labels: Vec<&str> = office.people.iter().map(|p| p.label.as_str()).collect();
    assert_eq!(labels, ["henrik, Here, 3 sessions", "andre, Away: lunch"]);
    // Others here: the person themself is in the foot.
    assert_eq!(office.people_count.as_deref(), Some("1 here"));
    // How each stands alone, which leads the column beside a conversation with them.
    let standing: Vec<&str> = office.people.iter().map(|p| p.standing.as_str()).collect();
    assert_eq!(standing, ["Here", "Away: lunch"]);
}

/// The hot desks' conversations.
fn conversations(desks: &[HotDesk]) -> Vec<&str> {
    desks.iter().map(|d| d.conversation.as_str()).collect()
}

#[test]
fn a_sidebar_lists_the_newest_eight_hot_desks_then_how_many_more() {
    let mut scene = office();
    let online = [
        "cc-2", "cc-3", "cc-4", "cc-5", "cc-6", "cc-7", "cc-a", "cc-b", "cc-c", "cc-d",
    ];
    scene.hears(&[&live_away("henrik-mbp", &online, &[("cc-8", -2)])]);
    let office = scene.office(utc());
    // The first eight in the office's order: none shows a time, so those connected come
    // first (the user's choices, 2 Dec 2026: "capped at 8"; 4 Dec 2026: by time).
    assert_eq!(office.hot_desks_shown.len(), SIDEBAR_HOT_DESKS);
    assert!(office.hot_desks_shown.iter().all(|desk| desk.online));
    // The other two working and the one away, last.
    assert_eq!(
        conversations(&office.hot_desks_hidden),
        ["henrik-mbp/cc-c", "henrik-mbp/cc-d", "henrik-mbp/cc-8"]
    );
    assert_eq!(office.hot_desks_more.as_deref(), Some("3 more"));
}

#[test]
fn a_sidebar_with_room_shows_one_gone_too_after_those_connected() {
    let mut scene = office();
    scene.hears(&[&live_away("henrik-mbp", &["cc-2"], &[("cc-8", -2)])]);
    let office = scene.office(utc());
    assert_eq!(
        conversations(&office.hot_desks_shown),
        ["henrik-mbp/cc-2", "henrik-mbp/cc-8"]
    );
    assert!(office.hot_desks_hidden.is_empty());
}

#[test]
fn a_sidebar_with_few_hot_desks_holds_none_back() {
    let mut scene = office();
    scene.hears(&[&live_away("henrik-mbp", &["cc-2", "cc-3"], &[])]);
    let office = scene.office(utc());
    assert_eq!(office.hot_desks_shown.len(), 2);
    assert!(office.hot_desks_hidden.is_empty());
    assert_eq!(office.hot_desks_more, None);
}

#[test]
fn a_hot_desk_that_asked_is_never_held_back_and_its_folded_part_says_so() {
    let mut scene = tls_asks();
    let online = [
        "cc-2", "cc-3", "cc-4", "cc-5", "cc-6", "cc-7", "cc-a", "cc-b", "cc-c",
    ];
    scene.hears(&[&live_away("henrik-mbp", &online, &[])]);
    let office = scene.office(utc());
    assert!(office.hot_desks.len() + office.hot_desks_folded.len() > SIDEBAR_HOT_DESKS);
    // First, wherever the office puts it (the user's choice, 2 Dec 2026), and the sidebar
    // still a few rows.
    assert_eq!(office.hot_desks_shown[0].conversation, "me-mbp/cc-9");
    assert_eq!(office.hot_desks_shown.len(), SIDEBAR_HOT_DESKS);
    assert!(office.hot_desks_hidden.iter().all(|d| d.question.is_none()));
    assert_eq!(office.folds.hot_desks.asked.as_deref(), Some("asked you"));
    assert_eq!(office.folds.hot_desks.count, office.hot_desks_count);
    assert_eq!(office.folds.coworkers.asked, None);
}

#[test]
fn a_folded_parts_count_is_what_its_heading_says_open() {
    let office = peopled().office(utc());
    assert_eq!(office.folds.coworkers.count, office.count);
    // Its short form leaves the words that say what the count is out.
    if let Some(count) = &office.count {
        let short = office.folds.coworkers.short.clone().expect("a short form");
        assert!(count.starts_with(&short) && count.len() > short.len());
    }
    // Others here: the person themself is in the foot, not counted.
    assert_eq!(office.folds.people.count.as_deref(), Some("1 here"));
    assert_eq!(office.folds.people.asked, None);
}

/// Each part's heading says what it opens, its whole row's tap, and how a screen reader
/// names and hints it, the same in every app (the design review, 1 Dec 2026).
#[test]
fn each_heading_says_what_it_opens_and_how_its_read() {
    let office = peopled().office(utc());
    let folds = &office.folds;
    assert_eq!(
        (
            folds.coworkers.opens,
            folds.people.opens,
            folds.hot_desks.opens
        ),
        (
            Some(HeadingOpens::Board),
            Some(HeadingOpens::People),
            Some(HeadingOpens::Agents)
        )
    );
    // Agents' opens a page of just them, said so (the iPhone and the Mac, 2 Dec 2026).
    assert_eq!(
        folds.hot_desks.hint.as_deref(),
        Some(HeadingOpens::Agents.hint())
    );
    assert_eq!(folds.people.label, format!("{PEOPLE}, 1 here"));
    // A count with no shorter form is its own short one.
    assert_eq!(folds.people.short, folds.people.count);
    assert_eq!(
        folds.people.hint.as_deref(),
        Some(HeadingOpens::People.hint())
    );
    let asked = SectionFold::of(
        "Hot desks",
        None,
        Some("2 working".into()),
        Some("asked you".into()),
    );
    assert_eq!(asked.label, "Hot desks, 2 working, asked you");
    assert_eq!(asked.hint, None);
}

/// In #api, #agents, #ops, #web and #zebra.
fn roomy() -> Scene {
    let mut scene = Scene::in_api();
    scene.hears(&[
        ":me!u@h JOIN #agents",
        ":me!u@h JOIN #ops",
        ":me!u@h JOIN #web",
        ":me!u@h JOIN #zebra",
    ]);
    let at = scene.position("#agents").unwrap();
    let _ = scene.select(at);
    scene
}

#[test]
fn a_sidebar_lists_the_rooms_that_matter_then_how_many_more() {
    let rooms = roomy().room_tabs();
    let names = |tabs: &[RoomTab]| tabs.iter().map(|t| t.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&rooms.shown), ["#agents", "#ops"]);
    assert_eq!(names(&rooms.hidden), ["#api", "#web", "#zebra"]);
    assert_eq!(rooms.more.as_deref(), Some("3 more rooms"));
    assert_eq!((rooms.fold.count, rooms.fold.asked), (None, None));
    assert_eq!(rooms.fold.opens, Some(HeadingOpens::Rooms));
    assert_eq!(rooms.fold.label, rooms.heading);
}

#[test]
fn a_room_with_something_unread_is_never_held_back_and_the_folded_rooms_count_it() {
    let mut scene = roomy();
    scene.hears(&["@time=2026-10-30T11:10:00.000Z :bob!u@h PRIVMSG #web :lunch?"]);
    let rooms = scene.room_tabs();
    let names = |tabs: &[RoomTab]| tabs.iter().map(|t| t.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&rooms.shown), ["#agents", "#ops", "#web"]);
    assert_eq!(names(&rooms.hidden), ["#api", "#zebra"]);
    assert_eq!(rooms.more.as_deref(), Some("2 more rooms"));
    assert_eq!(rooms.fold.count.as_deref(), Some("1 unread"));
    assert_eq!(rooms.fold.asked, None);
}

#[test]
fn one_room_held_back_is_one_more_room() {
    let mut scene = Scene::in_api();
    scene.hears(&[":me!u@h JOIN #agents"]);
    assert_eq!(scene.room_tabs().more.as_deref(), Some("1 more room"));
}

/// The sidebar's parts are the core's: the agents first, then the people and the rooms, and
/// no Hot desks part; the agents' heading counts the named ones alone (the user's choice, 1 Dec
/// 2026).
#[test]
fn the_sidebar_leads_with_the_agents_and_has_no_hot_desks_part() {
    let office = peopled().office(utc());
    assert_eq!(
        office.parts,
        [
            OfficePart::Desks,
            OfficePart::Agents,
            OfficePart::People,
            OfficePart::Rooms
        ]
    );
    assert_eq!(office.agents_heading, AGENTS);
    assert_eq!(
        office.folds.coworkers.label.split(", ").next(),
        Some(AGENTS)
    );
    assert!(
        office
            .count
            .as_deref()
            .is_some_and(|count| !count.contains(UNNAMED))
    );
}

/// The unnamed sessions are one row under the named agents: how many work and the busiest's
/// title, opening their list; none while none works (the user's choice, 1 Dec 2026).
#[test]
fn the_unnamed_sessions_are_one_row_saying_how_many_work() {
    assert_eq!(peopled().office(utc()).unnamed, None);
    let mut scene = peopled();
    scene.hears(&[&live_away("henrik-mbp", &["cc-2", "cc-3"], &[])]);
    let office = scene.office(utc());
    let row = office.unnamed.expect("the Unnamed row");
    assert_eq!(row.title, UNNAMED);
    assert!(row.line.starts_with("2 working · "), "{}", row.line);
    assert_eq!((row.tone.as_str(), row.asked), ("muted", false));
    assert_eq!(
        row.label,
        format!("{}, 2 working", super::super::office::UNNAMED_AGENTS)
    );
    assert!(!row.label.contains('·'));
}

/// While an unnamed session asks the person, its row says so in the asking tone, the question
/// there in the sidebar (the user's choice, 1 Dec 2026).
#[test]
fn an_unnamed_session_asking_turns_its_row_to_the_question() {
    let office = tls_asks().office(utc());
    let row = office.unnamed.expect("the Unnamed row");
    assert!(row.asked);
    assert_eq!(row.tone, "warning");
    assert!(row.line.starts_with("Asked you"), "{}", row.line);
    assert!(
        row.label
            .contains("Revoke last month's TLS certificate now?"),
        "{}",
        row.label
    );
}

/// Each part's heading ends in a "+" the core names and says what opens (the user's choice,
/// 2 Dec 2026, said by Lisa): Add a desk for the agents, as Rooms has New room.
#[test]
fn each_parts_heading_has_a_plus_saying_what_it_adds() {
    let office = peopled().office(utc());
    let adds: Vec<_> = office
        .adds
        .iter()
        .map(|add| (add.part, add.label.as_str(), add.opens))
        .collect();
    assert_eq!(
        adds,
        [
            (OfficePart::Desks, "Add a desk", AddOpens::AddDesk),
            (OfficePart::People, "Invite someone", AddOpens::Invite),
            (OfficePart::Rooms, "New room", AddOpens::NewRoom),
        ]
    );
}

/// Where an app with no sheet of its own for a "+" sends it on zirc.dev: Add a desk's page and
/// People's invite; a new room is every app's own.
#[test]
fn a_plus_without_a_sheet_opens_zirc_devs_page_for_it() {
    let web = "https://zirc.dev/";
    assert_eq!(
        AddOpens::AddDesk.page(web, "acme").as_deref(),
        Some("https://zirc.dev/office/acme/add")
    );
    assert_eq!(
        AddOpens::Invite.page(web, "acme").as_deref(),
        Some("https://zirc.dev/office/acme/people#invite")
    );
    assert_eq!(AddOpens::NewRoom.page(web, "acme"), None);
}

/// AGENTS › opens every agent at no desk on a page of its own, the sidebar's part unfolded:
/// the one that asked first, every row there, the count beside its title (the user's choice,
/// 2 Dec 2026).
#[test]
fn the_agents_page_lists_every_agent_the_asking_one_first() {
    let mut scene = tls_asks();
    let online = ["cc-2", "cc-3", "cc-4", "cc-5", "cc-6"];
    scene.hears(&[&live_away("henrik-mbp", &online, &[("cc-8", -180)])]);
    let office = scene.office(utc());
    let page = &office.agents_page;
    assert_eq!(page.title, "Agents");
    assert_eq!(page.rows[0].conversation, "me-mbp/cc-9");
    assert_eq!(
        page.rows.len(),
        office.hot_desks.len() + office.hot_desks_folded.len()
    );
    assert!(
        page.count
            .as_deref()
            .is_some_and(|count| count.ends_with("asked you"))
    );
    assert_eq!(page.none, None);
}

#[test]
fn an_empty_agents_page_says_how_one_comes() {
    let office = office().office(utc());
    let page = &office.agents_page;
    assert!(page.rows.is_empty());
    assert_eq!(
        page.none.as_deref(),
        Some(zirc_proto::hot_desks::AGENTS_NONE)
    );
    assert!(
        page.none_how
            .as_deref()
            .is_some_and(|how| how.contains("`zirc watch`"))
    );
}
