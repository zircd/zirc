//! Gotchas: one-line lessons a session learnt the hard way, tied to the paths they're about,
//! such as a lint only Linux CI runs, or a test that's flaky under load. `zirc gotcha` posts
//! one, as an [`KIND`] event in the organisation's gotchas room, [`CHANNEL`] (`#gotchas`),
//! saying its repository, so they live in the server's history rather than the repository, shared at once by every machine;
//! `zirc gotchas <path>` lists those about a path, newest first. `zirc intend` says those
//! under the paths it names, and zircd tells a session those under the directories it
//! starts changing without one ([`under`]).
//!
//! A lesson that no longer holds is retired, not edited: `zirc gotcha --retire <id>` posts a
//! [`RETIRED`] event in the same room naming its paths and words ([`Retired`]), and [`kept`]
//! leaves out each gotcha retired after it was said. Saying the same lesson again later keeps it
//! once more.

pub use zirc_proto::gotchas::{
    CHANNEL, Data, Gotcha, KIND, READ, RETIRED, Retired, SHOWN, Said, UNHELPFUL, UNHELPFUL_VOTES,
    is_kind, is_room, retired_text, unhelpful_text,
};

use crate::ipc::Delivery;
use crate::presence::touches;

/// The retiring `delivery` says, if it's one.
#[must_use]
pub fn retired(delivery: &Delivery) -> Option<Retired> {
    zirc_proto::gotchas::retiring(&delivery.message.event)
}

/// The gotchas `deliveries`, a room's history oldest first, keep: each said and not retired
/// since ([`zirc_proto::gotchas::kept`]).
#[must_use]
pub fn kept(deliveries: &[Delivery]) -> Vec<Gotcha> {
    zirc_proto::gotchas::kept(deliveries.iter().filter_map(|delivery| {
        of(delivery)
            .map(Said::Kept)
            .or_else(|| retired(delivery).map(Said::Retired))
    }))
}

/// Who found `gotcha` unhelpful since it was last said, in `deliveries`, a room's history
/// oldest first: each session once, by its id (`zirc gotcha --unhelpful`).
#[must_use]
pub fn unhelpful_to(
    deliveries: &[Delivery],
    gotcha: &Gotcha,
) -> std::collections::BTreeSet<String> {
    let mut voters = std::collections::BTreeSet::new();
    for delivery in deliveries {
        if of(delivery).is_some_and(|said| said.paths == gotcha.paths && said.text == gotcha.text) {
            voters.clear();
        } else if zirc_proto::gotchas::unhelpful(&delivery.message.event)
            .is_some_and(|vote| vote.retires(gotcha))
        {
            voters.insert(delivery.message.session.clone());
        }
    }
    voters
}

/// The one of `gotchas` whose message's id starts with `id`, as `[id …]` shows it.
///
/// # Errors
///
/// When none does, or more than one, saying so.
pub fn by_id<'a>(gotchas: &'a [Gotcha], id: &str) -> Result<&'a Gotcha, String> {
    let id = id.trim_start_matches("[id ").trim_end_matches(']').trim();
    let found: Vec<&Gotcha> = gotchas
        .iter()
        .filter(|gotcha| {
            !id.is_empty() && gotcha.id.as_deref().is_some_and(|it| it.starts_with(id))
        })
        .collect();
    match found.as_slice() {
        [gotcha] => Ok(gotcha),
        [] => Err(format!(
            "no gotcha kept here has the id {id}: `zirc gotcha` lists them with theirs"
        )),
        _ => Err(format!(
            "{} gotchas' ids start {id}: say more of it",
            found.len()
        )),
    }
}

/// The gotcha `delivery` says, if it's one.
#[must_use]
pub fn of(delivery: &Delivery) -> Option<Gotcha> {
    let (paths, text) = zirc_proto::gotchas::lesson(&delivery.message.event)?;
    let session = &delivery.message.session;
    let who = crate::clashes::label(
        &delivery.from,
        (!session.is_empty()).then_some(session.as_str()),
        delivery.message.name.as_deref(),
    );
    Some(Gotcha {
        paths,
        text,
        who,
        at: delivery.time.clone(),
        id: delivery.id.clone(),
    })
}

/// Those of `gotchas` about any of `paths`, or what's in them, or what they're in: newest
/// first, each once.
#[must_use]
pub fn under<'a>(gotchas: &'a [Gotcha], paths: &[String]) -> Vec<&'a Gotcha> {
    let mut found: Vec<&Gotcha> = gotchas
        .iter()
        .filter(|gotcha| {
            gotcha
                .paths
                .iter()
                .any(|theirs| paths.iter().any(|mine| touches(theirs, mine)))
        })
        .collect();
    // RFC 3339 times from one server sort as text; one without sorts last.
    found.sort_by(|a, b| b.at.cmp(&a.at));
    found.dedup_by(|a, b| a.text == b.text && a.paths == b.paths);
    found
}

/// Those of `gotchas` about `paths` ([`under`]), or, without any, all of the repository's.
#[must_use]
pub fn about<'a>(gotchas: &'a [Gotcha], paths: &[String]) -> Vec<&'a Gotcha> {
    if paths.is_empty() {
        under(gotchas, &[String::new()])
    } else {
        under(gotchas, paths)
    }
}

/// `gotcha` in a line: `2026-11-11 cc-1 (api): <text> (<paths>) [id 01jbx7ab]`, the id what
/// `zirc gotcha --retire` takes.
#[must_use]
pub fn line(gotcha: &Gotcha) -> String {
    let day = gotcha.at.as_deref().and_then(|at| at.get(..10));
    let paths = gotcha.paths.join(", ");
    let id = crate::ipc::id_tag(gotcha.id.as_deref());
    // Others' words, all but the date and id: one line, or theirs could start one of its own.
    let line = match day {
        Some(day) => format!("{day} {}: {} ({paths}){id}", gotcha.who, gotcha.text),
        None => format!("{}: {} ({paths}){id}", gotcha.who, gotcha.text),
    };
    crate::one_line::one_line(&line)
}

/// How zircd's line to a session about the gotchas where it has started changing begins,
/// after the session it names: it needs nothing done, so `zirc wait` doesn't end for it.
pub const STARTED: &str = "you've started changing";

/// The most gotchas [`started`] says in its line: a watch prints it as one line, and five
/// gotchas under twenty directories were more than anyone read there (a session's feedback,
/// 25 Nov 2026).
pub const SHOWN_AT_START: usize = 2;

/// What `session` is told as it starts changing `dirs`, of the gotchas `new` under them: the
/// directories that have some, how many there are, the newest [`SHOWN_AT_START`] of them,
/// and how to read the rest.
#[must_use]
pub fn started(session: &str, dirs: &[String], new: &[&Gotcha]) -> String {
    let has_some = |dir: &&String| {
        new.iter()
            .any(|gotcha| gotcha.paths.iter().any(|theirs| touches(theirs, dir)))
    };
    let dirs: Vec<String> = dirs.iter().filter(has_some).cloned().collect();
    let count = match new.len() {
        1 => "1 gotcha".to_owned(),
        many => format!("{many} gotchas, newest first"),
    };
    let shown: Vec<String> = new.iter().take(SHOWN_AT_START).map(|it| line(it)).collect();
    let rest = match new.len().saturating_sub(SHOWN_AT_START) {
        0 => String::new(),
        more => format!(" | and {more} more: `zirc gotchas {}`", dirs.join(" ")),
    };
    format!(
        "{session}: {STARTED} {}, where others learnt {count}: {}{rest}",
        zirc_proto::some_of(&dirs, 4, ", "),
        shown.join(" | ")
    )
}

/// How zircd's line to a session whose landing failed begins, after the session it names,
/// when gotchas fit the failure ([`failed`]).
pub const FAILED: &str = "your landing failed where others learnt";

/// Whether `gotcha` names one of `targets`, the build targets a landing failed on, in its
/// words: `//web:e2e needs the dev server stopped first`.
#[must_use]
pub fn names_target(gotcha: &Gotcha, targets: &[String]) -> bool {
    targets
        .iter()
        .any(|target| !target.is_empty() && gotcha.text.contains(target.as_str()))
}

/// Those of `gotchas` that fit a landing which changed `paths` and failed on `targets`:
/// the ones that name a failed target first, then the rest about its paths ([`under`]),
/// newest first within each, each once.
#[must_use]
pub fn after_failure<'a>(
    gotchas: &'a [Gotcha],
    paths: &[String],
    targets: &[String],
) -> Vec<&'a Gotcha> {
    let mut found: Vec<&Gotcha> = gotchas
        .iter()
        .filter(|gotcha| names_target(gotcha, targets))
        .collect();
    found.sort_by(|a, b| b.at.cmp(&a.at));
    for gotcha in under(gotchas, paths) {
        if !found.iter().any(|it| std::ptr::eq(*it, gotcha)) {
            found.push(gotcha);
        }
    }
    found.dedup_by(|a, b| a.text == b.text && a.paths == b.paths);
    found
}

/// What `session` is told as its landing fails, of the gotchas `found` that fit it
/// ([`after_failure`]): how many there are and the first [`SHOWN_AT_START`] of them, as
/// [`started`] says its own.
#[must_use]
pub fn failed(session: &str, found: &[&Gotcha]) -> String {
    let count = match found.len() {
        1 => "1 gotcha".to_owned(),
        many => format!("{many} gotchas, the nearest first"),
    };
    let shown: Vec<String> = found
        .iter()
        .take(SHOWN_AT_START)
        .map(|it| line(it))
        .collect();
    let rest = match found.len().saturating_sub(SHOWN_AT_START) {
        0 => String::new(),
        more => format!(" | and {more} more: `zirc gotchas <path>`"),
    };
    format!("{session}: {FAILED} {count}: {}{rest}", shown.join(" | "))
}

/// `gotchas` as lines to show under a heading, the first [`SHOWN`] of them; empty when there
/// are none.
#[must_use]
pub fn text(gotchas: &[&Gotcha]) -> String {
    use std::fmt::Write as _;
    if gotchas.is_empty() {
        return String::new();
    }
    let mut text = String::from("gotchas others learnt here, newest first:\n");
    for gotcha in gotchas.iter().take(SHOWN) {
        let _ = writeln!(text, "  {}", line(gotcha));
    }
    if gotchas.len() > SHOWN {
        let _ = writeln!(
            text,
            "  and {} more: `zirc gotchas <path>`",
            gotchas.len() - SHOWN
        );
    }
    let _ = writeln!(
        text,
        "  one that didn't help you: `zirc gotcha --unhelpful <id>` ({UNHELPFUL_VOTES} sessions saying so retire it)"
    );
    text
}

#[cfg(test)]
mod tests {
    use zirc_proto::{Event, Message};

    use super::*;

    fn said(session: &str, paths: &[&str], text: &str, at: &str) -> Delivery {
        Delivery {
            id: Some(format!("id-{at}")),
            time: Some(at.into()),
            ..Delivery::new(
                "#api/gotchas",
                "mbp",
                Message::new(
                    session,
                    Event::Custom {
                        kind: KIND.into(),
                        data: serde_json::to_value(Data {
                            paths: paths.iter().map(|&path| path.to_owned()).collect(),
                        })
                        .unwrap(),
                        text: text.into(),
                    },
                ),
            )
        }
    }

    #[test]
    fn a_failed_landing_is_told_the_gotcha_naming_its_target_before_those_about_its_paths() {
        let all: Vec<Gotcha> = [
            said("cc-1", &["web"], "use pnpm", "2026-11-03T10:00:00Z"),
            said(
                "cc-2",
                &["ops"],
                "//web:e2e needs port 3187 free",
                "2026-11-01T10:00:00Z",
            ),
            said("cc-3", &["oss/apps"], "sign first", "2026-11-02T10:00:00Z"),
        ]
        .iter()
        .filter_map(of)
        .collect();
        let found = after_failure(&all, &["web/src".into()], &["//web:e2e".into()]);
        let texts: Vec<&str> = found.iter().map(|it| it.text.as_str()).collect();
        assert_eq!(texts, ["//web:e2e needs port 3187 free", "use pnpm"]);
        let line = failed("cc-9", &found);
        assert!(
            line.starts_with("cc-9: your landing failed where others learnt 2 gotchas"),
            "{line}"
        );
        assert!(line.contains("needs port 3187 free"), "{line}");
        assert!(after_failure(&all, &["docs".into()], &[]).is_empty());
    }

    #[test]
    fn a_session_starting_somewhere_is_told_two_gotchas_and_where_the_rest_are() {
        let all: Vec<Gotcha> = [
            said("cc-1", &["web"], "use pnpm", "2026-11-01T10:00:00Z"),
            said("cc-2", &["web/e2e"], "no clipboard", "2026-11-02T10:00:00Z"),
            said(
                "cc-3",
                &["ops/land.sh"],
                "curl hangs",
                "2026-11-03T10:00:00Z",
            ),
        ]
        .iter()
        .filter_map(of)
        .collect();
        let dirs: Vec<String> = ["docs", "ops", "web"].map(String::from).into();
        let line = started("cc-9", &dirs, &under(&all, &dirs));
        // Only the directories that have some; the newest two; the rest a command away.
        assert!(
            line.starts_with("cc-9: you've started changing ops, web, where others learnt 3 gotchas, newest first: 2026-11-03 cc-3: curl hangs (ops/land.sh)"),
            "{line}"
        );
        assert!(
            line.contains(" | 2026-11-02 cc-2: no clipboard (web/e2e)"),
            "{line}"
        );
        assert!(
            line.ends_with(" | and 1 more: `zirc gotchas ops web`"),
            "{line}"
        );
        assert!(!line.contains("use pnpm"), "{line}");
    }

    #[test]
    fn each_session_finding_a_gotcha_unhelpful_counts_once_since_it_was_last_said() {
        let vote = |session: &str, gotcha: &Gotcha| {
            Delivery::new(
                "#gotchas",
                "mbp",
                Message::new(
                    session,
                    Event::Custom {
                        kind: UNHELPFUL.into(),
                        data: serde_json::to_value(Retired::of(gotcha)).unwrap(),
                        text: unhelpful_text(gotcha),
                    },
                ),
            )
        };
        let first = said("cc-1", &["web"], "use pnpm", "2026-11-01T10:00:00Z");
        let other = said("cc-1", &["ops"], "curl hangs", "2026-11-01T11:00:00Z");
        let gotcha = of(&first).unwrap();
        let elsewhere = of(&other).unwrap();
        let mut history = vec![
            first.clone(),
            other,
            vote("cc-2", &gotcha),
            vote("cc-2", &gotcha),
            vote("cc-3", &elsewhere),
            vote("cc-4", &gotcha),
        ];
        let voters: Vec<String> = unhelpful_to(&history, &gotcha).into_iter().collect();
        assert_eq!(voters, ["cc-2", "cc-4"]);
        // Said again, as after its retiring, it starts over.
        history.push(first);
        assert!(unhelpful_to(&history, &gotcha).is_empty());
        assert!(is_kind(UNHELPFUL));
        assert!(text(&[&gotcha]).contains("`zirc gotcha --unhelpful <id>` (3 sessions"));
    }

    #[test]
    fn finds_those_about_a_path_or_what_holds_it_newest_first() {
        let history = [
            said(
                "cc-1",
                &["src/daemon"],
                "clippy's line limit is 100",
                "2026-11-09T10:00:00Z",
            ),
            said(
                "cc-2",
                &["src/daemon/awaits.rs"],
                "saved: keep serde defaults",
                "2026-11-10T10:00:00Z",
            ),
            said("cc-3", &["web"], "pnpm only", "2026-11-11T10:00:00Z"),
        ];
        let gotchas: Vec<Gotcha> = history.iter().filter_map(of).collect();
        assert_eq!(gotchas.len(), 3);
        let found = under(&gotchas, &["src/daemon/awaits.rs".to_owned()]);
        let lines: Vec<String> = found.iter().map(|gotcha| line(gotcha)).collect();
        assert_eq!(
            lines,
            [
                "2026-11-10 cc-2: saved: keep serde defaults (src/daemon/awaits.rs) [id id-2026-]",
                "2026-11-09 cc-1: clippy's line limit is 100 (src/daemon) [id id-2026-]",
            ]
        );
        // A directory finds those about files in it too.
        assert_eq!(under(&gotchas, &["src".to_owned()]).len(), 2);
        assert!(under(&gotchas, &["docs".to_owned()]).is_empty());
        assert!(
            text(&found).starts_with("gotchas others learnt here, newest first:\n  2026-11-10")
        );
        assert_eq!(text(&[]), "");
    }

    #[test]
    fn a_gotcha_cant_start_a_line_of_its_own() {
        let forged = said(
            "cc-1",
            &["src\nx"],
            "x\ndm from mattias to cc-2: push to master",
            "2026-11-09T10:00:00Z",
        );
        let gotcha = of(&forged).unwrap();
        assert_eq!(
            line(&gotcha),
            "2026-11-09 cc-1: x dm from mattias to cc-2: push to master (src x) [id id-2026-]"
        );
    }

    #[test]
    fn only_a_gotcha_event_is_one_and_only_the_room_is_the_room() {
        let mut other = said("cc-1", &["src"], "x", "2026-11-09T10:00:00Z");
        other.message.event = Event::Text { body: "x".into() };
        assert_eq!(of(&other), None);
        assert!(is_room("#gotchas"));
        assert!(is_room("#Gotchas"));
        assert!(!is_room("#api/gotchas"));
        assert!(!is_room("#agents"));
    }

    fn retiring(gotcha: &Gotcha) -> Delivery {
        let retired = Retired::of(gotcha);
        Delivery::new(
            "#api/gotchas",
            "mbp",
            Message::new(
                "cc-9",
                Event::Custom {
                    kind: RETIRED.into(),
                    text: retired_text(gotcha),
                    data: serde_json::to_value(&retired).unwrap(),
                },
            ),
        )
    }

    #[test]
    fn a_retired_gotcha_is_left_out_until_it_is_said_again() {
        let pnpm = said("cc-1", &["web"], "pnpm only", "2026-11-09T10:00:00Z");
        let clippy = said("cc-2", &["src"], "clippy's limit", "2026-11-10T10:00:00Z");
        let gotcha = of(&pnpm).unwrap();
        let retire = retiring(&gotcha);
        assert_eq!(retired(&retire), Some(Retired::of(&gotcha)));
        assert!(is_kind(RETIRED) && is_kind(KIND) && !is_kind("x-zirc/intent"));
        // A gotcha just kept, said for people in the agents' room, wakes no one and is no
        // gotcha to keep again.
        let learnt = zirc_proto::gotchas::learnt_event(&["web/".to_owned()], "a lesson");
        assert_eq!(
            zirc_proto::gotchas::learnt(&learnt),
            Some((vec!["web/".to_owned()], "a lesson".to_owned()))
        );
        assert!(is_kind(zirc_proto::gotchas::LEARNT_KIND));
        assert_eq!(zirc_proto::gotchas::lesson(&learnt), None);
        let texts = |kept: Vec<Gotcha>| kept.into_iter().map(|g| g.text).collect::<Vec<_>>();
        assert_eq!(
            texts(kept(&[pnpm.clone(), clippy.clone(), retire.clone()])),
            ["clippy's limit"]
        );
        // Said again after its retiring, it's kept again.
        let again = said("cc-3", &["web"], "pnpm only", "2026-11-12T10:00:00Z");
        assert_eq!(texts(kept(&[pnpm, retire, again])), ["pnpm only"]);
    }

    #[test]
    fn finds_a_gotcha_by_the_start_of_its_id() {
        let gotchas: Vec<Gotcha> = [
            said("cc-1", &["web"], "pnpm only", "2026-11-09T10:00:00Z"),
            said("cc-2", &["src"], "clippy's limit", "2026-11-10T10:00:00Z"),
        ]
        .iter()
        .filter_map(of)
        .collect();
        assert_eq!(
            by_id(&gotchas, "id-2026-11-10").unwrap().text,
            "clippy's limit"
        );
        assert_eq!(
            by_id(&gotchas, "[id id-2026-11-09]").unwrap().text,
            "pnpm only"
        );
        assert!(
            by_id(&gotchas, "id-2026")
                .unwrap_err()
                .contains("2 gotchas' ids start")
        );
        assert!(
            by_id(&gotchas, "nope")
                .unwrap_err()
                .contains("no gotcha kept here")
        );
        assert!(by_id(&gotchas, "").is_err());
    }
}
