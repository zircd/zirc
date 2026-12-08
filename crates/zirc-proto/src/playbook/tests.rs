use std::collections::BTreeMap;

use super::*;
use crate::gotchas::{Gotcha, Listed};
use crate::hints::Hint;
use crate::suggestions::State;

fn stored(kind: &str, level: Level, required: bool, text: &str) -> Stored {
    let hint = Hint {
        kind: kind.into(),
        when: When::default(),
        level,
        text: text.into(),
        required,
    };
    Stored {
        id: hint.id(),
        scope: "org".into(),
        hint,
        by: "ada".into(),
        session: None,
        at: "2026-12-01T00:00:00Z".into(),
    }
}

fn listed(repository: &str, paths: &[&str], text: &str, id: &str) -> Listed {
    let gotcha = Gotcha {
        paths: paths.iter().map(|&p| p.to_owned()).collect(),
        text: text.into(),
        who: "cc-1".into(),
        at: Some("2026-12-01T00:00:00Z".into()),
        id: Some(id.into()),
    };
    Listed::new(repository, gotcha)
}

fn used(count: u64, last: &str) -> Used {
    Used {
        count,
        last: last.into(),
        reached: 0,
        names: Vec::new(),
        after: 0,
        failed: 0,
    }
}

#[test]
fn every_hint_kind_has_one_moment() {
    for kind in kind::ALL {
        assert_eq!(
            MOMENTS.iter().filter(|m| m.kind == kind).count(),
            1,
            "{kind}"
        );
    }
    assert_eq!(MOMENTS.len(), kind::ALL.len());
}

#[test]
fn an_area_is_the_directory_its_paths_share_at_most_two_deep() {
    let area_of = |paths: &[&str]| area(&paths.iter().map(|&p| p.to_owned()).collect::<Vec<_>>());
    assert_eq!(area_of(&["web/src/app/components/ui.tsx"]), "web/src/");
    assert_eq!(area_of(&["web/src/app/", "web/e2e/home.spec.ts"]), "web/");
    assert_eq!(area_of(&["ops/land.sh"]), "ops/");
    assert_eq!(area_of(&["Cargo.lock", "web/"]), "");
    assert_eq!(area_of(&["oss/crates/zircd"]), "oss/crates/");
}

#[test]
fn hints_are_rows_by_moment_in_their_family_with_their_levels() {
    let broken = stored(kind::DEFAULT_BROKEN, Level::Act, true, "This is yours now");
    let hints = [
        stored(kind::LANDED, Level::Act, false, "Tell the user it landed"),
        broken.clone(),
        stored(
            kind::DEFAULT_BROKEN,
            Level::Tell,
            false,
            "Master is broken and doesn't name you",
        ),
    ];
    let usage = Usage {
        days: 90,
        hints: BTreeMap::from([(broken.id.clone(), used(17, "2026-12-05T10:00:00Z"))]),
        gotchas: BTreeMap::new(),
    };
    let facts = Facts {
        hints: &hints,
        gotchas: &[],
        usage: &usage,
        suggestions: &[],
        sort: Sort::Last,
        filter: "",
        new_days_ago: "2026-11-28T00:00:00Z",
        seen: None,
        off: &[],
        quiet: &[],
        now: 0,
    };
    let page = page(&facts);
    let names: Vec<&str> = page.families.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["Your landing", "The default branch"]);
    let row = &page.families[1].moments[0];
    assert_eq!(
        (
            row.words.as_str(),
            row.levels.as_str(),
            row.required,
            row.count
        ),
        (
            "When the default branch is broken",
            "Required · Tell",
            true,
            17
        )
    );
    assert_eq!(page.summary[0].words, "hints for 2 moments");
    assert_eq!(page.hints_count, "3 hints");
    // Two hints nobody used wait for a person.
    assert_eq!(page.needs[0].words, "2 hints haven't been used in 90 days");
    assert_eq!(page.needs[0].hints.len(), 2);
}

#[test]
fn gotchas_are_rows_by_area_folded_after_three() {
    let gotchas: Vec<Listed> = (0..5)
        .map(|i| {
            listed(
                "api",
                &[&format!("web/src/{i}.ts")],
                &format!("lesson {i}"),
                &format!("m{i}"),
            )
        })
        .collect();
    let usage = Usage {
        days: 90,
        hints: BTreeMap::new(),
        gotchas: BTreeMap::from([("m3".to_owned(), used(4, "2026-12-05T10:00:00Z"))]),
    };
    let facts = Facts {
        hints: &[],
        gotchas: &gotchas,
        usage: &usage,
        suggestions: &[],
        sort: Sort::Most,
        filter: "",
        new_days_ago: "2026-11-28T00:00:00Z",
        seen: None,
        off: &[],
        quiet: &[],
        now: 0,
    };
    let page = page(&facts);
    let area = &page.areas[0];
    assert_eq!(
        (area.area.as_str(), area.lessons_words.as_str(), area.count),
        ("web/src/", "5 lessons", 4)
    );
    assert_eq!(area.more.as_deref(), Some("2 more lessons"));
    // The most used first.
    assert_eq!(area.lessons[0].listed.gotcha.text, "lesson 3");
    assert_eq!(page.summary[1].words, "gotchas in 1 area of the code");
    assert_eq!(
        page.summary[2].words,
        "times a session heard one in the last 90 days"
    );
}

#[test]
fn a_filter_narrows_the_rows_and_an_office_of_two_repositories_names_them() {
    let gotchas = [
        listed("api", &["web/src/a.ts"], "pnpm only", "m1"),
        listed("ops", &["ops/land.sh"], "never --replace", "m2"),
    ];
    let usage = Usage {
        days: 90,
        ..Usage::default()
    };
    let facts = Facts {
        hints: &[],
        gotchas: &gotchas,
        usage: &usage,
        suggestions: &[],
        sort: Sort::Last,
        filter: "REPLACE",
        new_days_ago: "2026-11-28T00:00:00Z",
        seen: None,
        off: &[],
        quiet: &[],
        now: 0,
    };
    let page = page(&facts);
    let areas: Vec<&str> = page.areas.iter().map(|a| a.area.as_str()).collect();
    assert_eq!(areas, ["ops · ops/"]);
    // The section still counts every gotcha; the hints' says the team has none.
    assert_eq!(page.gotchas_count, "2 gotchas");
    assert_eq!(page.hints_empty.as_deref(), Some(WORDS.no_hints));
}

#[test]
fn a_proposed_suggestion_waits_for_a_person_and_others_dont() {
    let suggestion = |id: &str, state| Suggestion {
        id: id.into(),
        state,
        target: "//web:unit".into(),
        sessions: vec!["a".into(), "b".into(), "c".into()],
        paths: vec!["web/".into()],
        text: None,
        by: None,
    };
    let suggestions = [
        suggestion("s1", State::Proposed),
        suggestion("s2", State::Asked),
        suggestion("s3", State::Kept),
    ];
    let usage = Usage {
        days: 90,
        ..Usage::default()
    };
    let facts = Facts {
        hints: &[],
        gotchas: &[],
        usage: &usage,
        suggestions: &suggestions,
        sort: Sort::Last,
        filter: "",
        new_days_ago: "2026-11-28T00:00:00Z",
        seen: None,
        off: &[],
        quiet: &[],
        now: 0,
    };
    let page = page(&facts);
    assert_eq!(page.needs.len(), 1);
    assert_eq!(page.needs[0].words, "1 suggested lesson to keep or mute");
    assert_eq!(page.needs[0].suggested[0].id, "s1");
    assert!(
        page.needs[0].suggested[0]
            .text
            .starts_with("//web:unit failed")
    );
}

#[test]
fn conditions_are_said_in_words() {
    let when = When {
        names_me: Some(true),
        branch: Some("api-*".into()),
        ..When::default()
    };
    assert_eq!(
        when_words(&when).as_deref(),
        Some("when it names you, on branches api-*")
    );
    assert_eq!(when_words(&When::default()), None);
}

#[test]
fn the_facts_read_from_json_build_the_same_page() {
    let given: Given = serde_json::from_value(serde_json::json!({
        "hints": [stored(kind::LANDED, Level::Act, false, "Tell the user")],
        "usage": {"days": 90, "hints": {}, "gotchas": {}},
        "sort": "most",
    }))
    .unwrap();
    let page = page(&given.facts());
    assert_eq!(
        (page.sort, page.hints_count.as_str()),
        (Sort::Most, "1 hint")
    );
    assert_eq!(page.families[0].moments[0].words, "When your landing lands");
}

#[test]
fn lessons_kept_this_week_are_new_until_someone_says_they_look_right() {
    let gotchas = [
        listed("api", &["web/a.ts"], "kept lately", "m1"),
        listed("api", &["web/b.ts"], "kept long ago", "m2"),
    ];
    let mut old = gotchas[1].clone();
    old.gotcha.at = Some("2026-11-01T00:00:00Z".into());
    let gotchas = [gotchas[0].clone(), old];
    let usage = Usage {
        days: 90,
        ..Usage::default()
    };
    let mut facts = Facts {
        hints: &[],
        gotchas: &gotchas,
        usage: &usage,
        suggestions: &[],
        sort: Sort::Last,
        filter: "",
        new_days_ago: "2026-11-28T00:00:00Z",
        seen: None,
        off: &[],
        quiet: &[],
        now: 0,
    };
    let page = page(&facts);
    let need = page.needs.iter().find(|n| n.kind == NeedKind::New).unwrap();
    assert_eq!(
        (need.words.as_str(), need.lessons.as_slice()),
        ("1 new lesson this week", &["m1".to_owned()][..])
    );
    assert_eq!(need.confirm.as_deref(), Some(WORDS.looks_right));
    let lessons = &page.areas[0].lessons;
    assert_eq!(lessons.iter().filter(|l| l.new.is_some()).count(), 1);
    // Said to look right after it was kept, it isn't new.
    facts.seen = Some("2026-12-02T00:00:00.5Z");
    assert!(
        super::page(&facts)
            .needs
            .iter()
            .all(|n| n.kind != NeedKind::New)
    );
}

#[test]
fn zircs_hints_fold_at_the_foot_and_a_quiet_lesson_says_until_when() {
    let usage = Usage::default();
    let defaults = crate::hints::defaults();
    let off = [defaults[0].id()];
    let stored = stored(kind::FAILED, Level::Act, false, "Read the log");
    let quiet = [Quiet {
        id: stored.id.clone(),
        until: 1_798_416_000, // 28 Dec 2026
        by: "ada".into(),
        session: None,
    }];
    let hints = [stored];
    let mut facts = Facts {
        hints: &hints,
        gotchas: &[],
        usage: &usage,
        suggestions: &[],
        sort: Sort::Last,
        filter: "",
        new_days_ago: "2026-11-28T00:00:00Z",
        seen: None,
        off: &off,
        quiet: &quiet,
        now: 1_796_000_000,
    };
    let page = page(&facts);
    let zircs = page.defaults.unwrap();
    assert_eq!(zircs.count, format!("{} hints · 1 off", defaults.len()));
    assert_eq!(zircs.families[0].name, "Starting work");
    assert!(!zircs.families[0].hints[0].on);
    let starting = zircs.families[0].hints.len();
    assert_eq!(zircs.families[0].count, format!("{starting} hints · 1 off"));
    assert!(!zircs.families[0].opened);
    let lockfile = &zircs.families[1].hints[1];
    assert_eq!(
        lockfile.heading,
        "When someone else changes your files · when every path is a lockfile"
    );
    let row = &page.families[0].moments[0];
    assert_eq!(row.quiet.as_deref(), Some("1 snoozed"));
    assert_eq!(row.hints[0].quiet.as_deref(), Some("Snoozed until 28 Dec"));
    // Once its quiet ends it's told again, and a filter Zirc's hints don't match folds them away.
    facts.now = 1_798_416_000;
    facts.filter = "nothing-matches-this";
    let later = super::page(&facts);
    assert!(later.defaults.is_none());
    facts.filter = "";
    assert!(
        super::page(&facts).families[0].moments[0].hints[0]
            .quiet
            .is_none()
    );
}

#[test]
fn a_gotcha_says_the_landings_since_and_how_many_failed_on_the_test_it_names() {
    let followed = |after, failed| Used {
        after,
        failed,
        ..used(3, "2026-12-02T00:00:00Z")
    };
    assert_eq!(after_words(&followed(0, 0), true), None);
    assert_eq!(
        after_words(&followed(1, 0), false).as_deref(),
        Some("1 landing there since")
    );
    assert_eq!(
        after_words(&followed(12, 0), true).as_deref(),
        Some("12 landings there since, none failed on its test")
    );
    assert_eq!(
        after_words(&followed(12, 2), true).as_deref(),
        Some("12 landings there since, 2 failed on its test")
    );
    assert!(gotchas::names_a_target("run `//web:e2e` first"));
    assert!(!gotchas::names_a_target("see https://zirc.dev/docs"));
}
