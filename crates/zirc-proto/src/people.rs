//! An office's people, a row each, as zirc.dev's People tab draws them (the user's choices,
//! 28 Nov 2026, mock P1): their face with a presence dot, their name, then a line of how they
//! stand (`Here now · m3-mac · joined 3 Nov`), and their sessions as chips, each opening its
//! page, those working first. A session at a coworker's desk is that coworker's, so it's no
//! chip: the line after the chips says whose desks they sit at (`and at Lisa's, John's
//! desks`), or else how many are working (`1 session working`). What each row says is decided
//! here once ([`people`]); zirc.dev reads it through zirc-media's wasm.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How many of a person's sessions show as chips; the rest are [`more`].
pub const SESSIONS_SHOWN: usize = 5;

/// A person connected now, in their app or an IRC client.
pub const HERE: &str = "Here now";

/// A person not connected, gone a while ago or no one knows when.
pub const AWAY: &str = "Away";

/// Between the parts of a person's line: `Here now · m3-mac · joined 3 Nov`.
const SEPARATOR: &str = " · ";

/// How a person not here stands, `secs` since they left: `Away 20 min`, `Away 3 h`, `Away 4
/// days`, or [`AWAY`] under a minute or when no one knows.
#[must_use]
pub fn away(secs: Option<u64>) -> String {
    match secs.map(|s| s / 60) {
        Some(n @ 1..60) => format!("{AWAY} {n} min"),
        Some(n @ 60..1440) => format!("{AWAY} {} h", n / 60),
        Some(1440..2880) => format!("{AWAY} 1 day"),
        Some(n) if n >= 2880 => format!("{AWAY} {} days", n / 1440),
        _ => AWAY.to_owned(),
    }
}

/// The chip for the rest of a person's sessions, `n` of them: `+4 more`.
#[must_use]
pub fn more(n: usize) -> String {
    format!("+{n} more")
}

/// One agent session, as a count says it ([`sessions`]).
pub const ONE_SESSION: &str = "1 session";

/// Some other number of agent sessions, `{n}` how many ([`sessions`]).
pub const SESSIONS: &str = "{n} sessions";

/// How many agent sessions: `1 session`, `3 sessions`, wherever a count of them is said (a
/// person's row in the apps and on zirc.dev, a machine's, whom a Playbook item reached).
#[must_use]
pub fn sessions(n: usize) -> String {
    if n == 1 {
        ONE_SESSION.to_owned()
    } else {
        SESSIONS.replace("{n}", &n.to_string())
    }
}

/// How many of a person's sessions are working: `1 session working`, `3 sessions working`.
#[must_use]
pub fn working(n: usize) -> String {
    format!("{} working", sessions(n))
}

/// The coworkers whose desks a person's sessions sit at, after chips or alone: `and at
/// Lisa's, John's desks`, `at Lisa's desk`.
#[must_use]
pub fn at_desks(coworkers: &[&str], after_chips: bool) -> String {
    let whose = coworkers
        .iter()
        .map(|c| crate::possessive(c))
        .collect::<Vec<_>>()
        .join(", ");
    let desks = if coworkers.len() == 1 {
        "desk"
    } else {
        "desks"
    };
    let and = if after_chips { "and " } else { "" };
    format!("{and}at {whose} {desks}")
}

/// One of a person's sessions, as the reader knows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "PersonSessionSeen", optional_fields)]
pub struct SessionSeen {
    /// What the reader finds its page by, given back on its chip: `henrik-mbp/cc-1`.
    pub key: String,
    /// The name it goes by: `checkout-form`, or its id.
    pub name: String,
    /// Whether a watch of its is open.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub online: bool,
    /// The coworker whose desk it sits at, `Lisa`, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desk: Option<String>,
}

/// A person, as the reader knows them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "PersonSeen", optional_fields)]
pub struct PersonSeen {
    /// What the reader finds them by again, given back on their row: their handle.
    pub key: String,
    /// Whether they're connected now, in their app or an IRC client.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub here: bool,
    /// When they were last connected, in seconds since the epoch, while they're not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<u64>,
    /// The machine of theirs seen last: `m3-mac`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    /// The day they joined the office, as every day is said: `3 Nov`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joined: Option<String>,
    /// Their agent sessions the office's server knows of.
    #[serde(default)]
    pub sessions: Vec<SessionSeen>,
}

/// What [`people`] is given: by zirc.dev through zirc-media's wasm.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "PeopleFacts")]
pub struct Facts {
    /// Each person, in the order their rows go.
    pub people: Vec<PersonSeen>,
    /// Now, in seconds since the epoch.
    pub now: u64,
}

/// A session's chip on a person's row: green with its dot while working.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "PersonSessionChip")]
pub struct Chip {
    /// [`SessionSeen::key`], as given.
    pub key: String,
    /// The name it goes by.
    pub name: String,
    /// Whether a watch of its is open: its dot and green.
    pub online: bool,
}

/// A person's row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "PersonRow", optional_fields)]
pub struct Row {
    /// [`PersonSeen::key`], as given.
    pub key: String,
    /// Whether they're here: their dot.
    pub here: bool,
    /// How they stand: `Here now · m3-mac · joined 3 Nov`, `Away 20 min · henrik-mbp`.
    pub line: String,
    /// Their sessions at no coworker's desk, working first, then by name, at most
    /// [`SESSIONS_SHOWN`].
    pub chips: Vec<Chip>,
    /// The chip for the rest ([`more`]); None while all show.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<String>,
    /// After the chips: whose desks they sit at ([`at_desks`]), else how many are working
    /// ([`working`]); None when neither.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

/// `person`'s row at `now`.
fn row(person: &PersonSeen, now: u64) -> Row {
    let standing = if person.here {
        HERE.to_owned()
    } else {
        away(person.left.map(|left| now.saturating_sub(left)))
    };
    let line = [
        Some(standing),
        person.machine.clone(),
        person.joined.as_ref().map(|day| format!("joined {day}")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(SEPARATOR);
    let mut own: Vec<&SessionSeen> = person
        .sessions
        .iter()
        .filter(|s| s.desk.is_none())
        .collect();
    own.sort_by(|a, b| b.online.cmp(&a.online).then_with(|| a.name.cmp(&b.name)));
    let mut desks: Vec<&str> = person
        .sessions
        .iter()
        .filter_map(|s| s.desk.as_deref())
        .collect();
    desks.sort_unstable();
    desks.dedup();
    let chips: Vec<Chip> = own
        .iter()
        // Never fewer than four under `+4 more`: those show as chips ([`crate::fold`]).
        .take(crate::fold::shown(SESSIONS_SHOWN, own.len()))
        .map(|s| Chip {
            key: s.key.clone(),
            name: s.name.clone(),
            online: s.online,
        })
        .collect();
    let rest = own.len() - chips.len();
    let working_now = own.iter().filter(|s| s.online).count();
    let after = if !desks.is_empty() {
        Some(at_desks(&desks, !chips.is_empty()))
    } else if working_now > 0 {
        Some(working(working_now))
    } else {
        None
    };
    Row {
        key: person.key.clone(),
        here: person.here,
        line,
        chips,
        more: (rest > 0).then(|| more(rest)),
        after,
    }
}

/// The rows of the people `facts` says, in its order, at its `now`.
#[must_use]
pub fn people(facts: &Facts) -> Vec<Row> {
    facts.people.iter().map(|p| row(p, facts.now)).collect()
}

/// The TypeScript zirc.dev reads people as.
#[must_use]
pub fn typescript(config: &ts_rs::Config) -> Vec<String> {
    vec![
        format!("const ONE_SESSION = {ONE_SESSION:?};"),
        format!("const SESSIONS = {SESSIONS:?};"),
        SessionSeen::decl(config),
        PersonSeen::decl(config),
        Facts::decl(config),
        Chip::decl(config),
        Row::decl(config),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(name: &str, online: bool, desk: Option<&str>) -> SessionSeen {
        SessionSeen {
            key: format!("m3-mac/{name}"),
            name: name.to_owned(),
            online,
            desk: desk.map(str::to_owned),
        }
    }

    #[test]
    fn away_says_how_long_in_the_largest_whole_unit() {
        assert_eq!(away(None), "Away");
        assert_eq!(away(Some(30)), "Away");
        assert_eq!(away(Some(20 * 60)), "Away 20 min");
        assert_eq!(away(Some(3 * 3600 + 59)), "Away 3 h");
        assert_eq!(away(Some(30 * 3600)), "Away 1 day");
        assert_eq!(away(Some(4 * 86_400)), "Away 4 days");
    }

    #[test]
    fn a_person_here_with_sessions_and_desks_reads_as_the_mock() {
        let mut sessions: Vec<SessionSeen> =
            ["android-boards", "office-apps", "lean", "dry-review"]
                .iter()
                .map(|n| session(n, true, None))
                .collect();
        sessions.extend(
            ["journeys", "a", "b", "c", "d"]
                .iter()
                .map(|n| session(n, false, None)),
        );
        sessions.push(session("fixer", true, Some("John")));
        sessions.push(session("manager", true, Some("Lisa")));
        let rows = people(&Facts {
            people: vec![PersonSeen {
                key: "mattias".into(),
                here: true,
                machine: Some("m3-mac".into()),
                joined: Some("3 Nov".into()),
                sessions,
                ..PersonSeen::default()
            }],
            now: 1_000_000,
        });
        let row = &rows[0];
        assert_eq!(row.line, "Here now · m3-mac · joined 3 Nov");
        let names: Vec<&str> = row.chips.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            ["android-boards", "dry-review", "lean", "office-apps", "a"]
        );
        assert_eq!(row.more.as_deref(), Some("+4 more"));
        assert_eq!(row.after.as_deref(), Some("and at John's, Lisa's desks"));
    }

    #[test]
    fn a_person_away_says_since_when_and_how_many_are_working() {
        let now = 1_000_000;
        let rows = people(&Facts {
            people: vec![PersonSeen {
                key: "henrik".into(),
                left: Some(now - 20 * 60),
                machine: Some("henrik-mbp".into()),
                sessions: vec![session("dash-board", true, None)],
                ..PersonSeen::default()
            }],
            now,
        });
        assert_eq!(rows[0].line, "Away 20 min · henrik-mbp");
        assert_eq!(rows[0].after.as_deref(), Some("1 session working"));
        assert!(rows[0].more.is_none());
    }

    #[test]
    fn sessions_only_at_desks_say_whose_without_and() {
        let rows = people(&Facts {
            people: vec![PersonSeen {
                key: "raj".into(),
                sessions: vec![session("x", true, Some("Lisa"))],
                ..PersonSeen::default()
            }],
            now: 0,
        });
        assert!(rows[0].chips.is_empty());
        assert_eq!(rows[0].after.as_deref(), Some("at Lisa's desk"));
        assert_eq!(rows[0].line, "Away");
    }
}
