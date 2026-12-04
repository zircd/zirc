//! The office's hot desks: everyone's agent sessions that sit at no coworker's desk, as the
//! apps' Office tab and zirc.dev's Coworkers tab draw them, after the coworkers' badges.
//! They're ordered by the time each one's row shows, and the newest [`SHOWN`] are shown, with
//! any asking the person; the rest fold under one line, `29 more` ([`more`]), which opens to
//! show them (the user's choices, 4 Dec 2026: by time, not by presence). What each badge says,
//! and which are shown, is decided here once ([`hot_desks`]): zirc-chat reads it for the apps,
//! and zirc.dev through zirc-media's wasm.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What heads the sessions at no desk, the sidebar's section of its own and the board's part,
/// on every app and zirc.dev (the user's choices, 1 and 2 Dec 2026: hot desks are gone; a
/// session sits at a desk, or is an agent of its own).
pub const HEADING: &str = "Agents";

/// Whose a hot desk's session is when it's the person's own.
pub const YOURS: &str = "Yours";

/// Whose a session of yours is before what it is, its tool unknown: `Your session`.
pub const YOUR: &str = "Your";

/// What a screen reader says the badge of an agent at no desk is, after its session's name
/// (no "hot desk": the user's choice, 2 Dec 2026).
pub const LABEL: &str = "an agent at no desk";

/// How many hot desks are shown before the rest fold under [`MORE`], those asking the person
/// among them, though however many ask are shown (the user's choices, 2 Dec 2026: "Working,
/// capped at 8", and 4 Dec 2026: as many as were shown, by time).
pub const SHOWN: usize = 8;

/// The line the hot desks not shown fold under, `{n}` how many: `29 more`.
pub const MORE: &str = "{n} more";

/// Between the parts of a badge's line: `Henrik's · Claude Code`.
const SEPARATOR: &str = " · ";

/// The line `n` folded hot desks are under: `29 more` ([`MORE`]), `1 more`.
#[must_use]
pub fn more(n: usize) -> String {
    MORE.replace("{n}", &n.to_string())
}

/// One session at a hot desk, as the reader knows it ([`hot_desks`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "HotDeskSeen", optional_fields)]
pub struct Seen {
    /// What the reader finds it by again, given back on its badge: its conversation,
    /// `henrik-mbp/cc-1`.
    pub key: String,
    /// The session's id, `cc-1`: what its character is dealt by.
    pub session: String,
    /// The name it goes by: `checkout-form`, or its id.
    pub name: String,
    /// Whose it is, by the name they're shown by: `Henrik`. None when unknown, or with
    /// [`Seen::mine`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// Whether it's the person's own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mine: bool,
    /// Its agent tool, as people read it: `Claude Code`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// What it's doing: `Changing the payment form`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doing: Option<String>,
    /// Whether a watch of its is open.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub online: bool,
    /// When its last watch closed, in seconds since the epoch, while it's away.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub away_since: Option<u64>,
    /// Whether one of its questions waits for the person: then it's shown however long it's
    /// been away, as its row is where the question is (the user's choice, 28 Nov 2026).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub asking: bool,
    /// The time its row shows, in seconds since the epoch: the newest line in the reader's
    /// conversation with it, or when it last said or took something on where there's none, or
    /// while it asks. What the desks are ordered by ([`last_active`]); None shows no time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<u64>,
}

/// What [`hot_desks`] is given: by zirc-chat, and by zirc.dev through zirc-media's wasm.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "HotDeskFacts")]
pub struct Facts {
    /// Each session at a hot desk.
    pub seen: Vec<Seen>,
    /// The characters the office's coworkers have, which no hot desk is dealt.
    #[serde(default)]
    pub taken: Vec<String>,
    /// Now, in seconds since the epoch.
    pub now: u64,
}

/// A hot desk's badge: dashed, [`crate::coworkers::HOT_DESK`] atop it, its name in mono,
/// [`Badge::whose`] under it and [`Badge::doing`] in the strip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "HotDeskBadge", optional_fields)]
pub struct Badge {
    /// [`Seen::key`], as given.
    pub key: String,
    /// The name it goes by, in mono: `checkout-form`.
    pub name: String,
    /// Its dealt character ([`crate::characters::deal`]), dimmed on the muted ground.
    pub character: String,
    /// Whose it is and its tool: `Henrik's · Claude Code`, `Yours · Codex`.
    pub whose: String,
    /// What it's doing, in the strip. None while nothing's said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doing: Option<String>,
    /// What a screen reader says of it: `checkout-form, an agent at no desk, Henrik's ·
    /// Claude Code, Changing the payment form`.
    pub label: String,
    /// Whether a watch of its is open: its dot.
    pub online: bool,
}

/// The hot desks, split into who's in the office and who's folded away.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "HotDesks", optional_fields)]
pub struct HotDesks {
    /// What heads them: [`HEADING`].
    pub heading: String,
    /// The newest [`SHOWN`], and every one asking the person ([`Seen::asking`]), newest first
    /// ([`last_active`]).
    pub shown: Vec<Badge>,
    /// The line the rest fold under, `29 more` ([`more`]); None while none are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub away: Option<String>,
    /// The rest, in the same order, shown once [`HotDesks::away`] is opened.
    pub folded: Vec<Badge>,
    /// Every one in the order the Agents page lists them ([`agents_page`]).
    #[serde(default)]
    pub page: Vec<PageRow>,
}

/// One row of the Agents page, in its place ([`agents_page`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "AgentsPageRow")]
pub struct PageRow {
    /// [`Seen::key`], as given.
    pub key: String,
    /// How it's drawn.
    pub look: AgentLook,
}

/// How an agent's row on the Agents page is drawn (the user's choice, 2 Dec 2026: "faded at
/// the end, after some grace period, until then muted").
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum AgentLook {
    /// As any row: online, or asking.
    #[default]
    Plain,
    /// Away within [`AWAY_GRACE_SECS`], in its place: its title and line muted, its dot grey.
    Muted,
    /// Away longer, at the list's end: faded.
    Faded,
}

/// How long a session away stays in its place on the Agents page, muted, before it moves to
/// the end of the list, faded, in seconds: 15 minutes (the user, 2 Dec 2026: "Yes, 15
/// minutes").
pub const AWAY_GRACE_SECS: u64 = 15 * 60;

/// What the Agents page says with none at work: [`AGENTS_NONE`], then [`AGENTS_NONE_HOW`].
pub const AGENTS_NONE: &str = "No agents at work without a desk.";

/// How one comes to show on an empty Agents page, under [`AGENTS_NONE`], its command in
/// backticks for code.
pub const AGENTS_NONE_HOW: &str = "A session shows here once it runs `zirc watch` in a repository of this office. Give it a desk to name it.";

/// Every session seen in the order the Agents page lists it (the user's choice, 2 Dec 2026,
/// mock a): those asking the person first; then the rest by how recently each wrote or took
/// something on, one away less than [`AWAY_GRACE_SECS`] in its place; then those away longer,
/// faded, by the same order. One list, never grouped by person or machine.
#[must_use]
pub fn agents_page(facts: &Facts) -> Vec<PageRow> {
    let faded = |s: &Seen| {
        !s.asking
            && !s.online
            && s.away_since
                .is_none_or(|since| facts.now.saturating_sub(since) >= AWAY_GRACE_SECS)
    };
    let mut rows: Vec<&Seen> = facts.seen.iter().collect();
    rows.sort_by(|a, b| {
        b.asking
            .cmp(&a.asking)
            .then_with(|| faded(a).cmp(&faded(b)))
            .then_with(|| last_active(b).cmp(&last_active(a)))
            .then_with(|| natural(&a.name, &b.name))
            .then_with(|| a.key.cmp(&b.key))
    });
    rows.into_iter()
        .map(|s| PageRow {
            key: s.key.clone(),
            look: if faded(s) {
                AgentLook::Faded
            } else if !s.asking && !s.online {
                AgentLook::Muted
            } else {
                AgentLook::Plain
            },
        })
        .collect()
}

/// Whose `seen` is and its tool: `Henrik's · Claude Code`, `Yours · Codex`; with its tool
/// unknown, `Henrik's session`, `Your session`, never a possessive left hanging (the design
/// review of 30 Nov 2026); nothing known, nothing. Capitalised, as a name is, whatever case the
/// owner's nick is in.
fn whose(seen: &Seen) -> String {
    let owner = if seen.mine {
        Some(YOURS.to_owned())
    } else {
        seen.owner.as_deref().map(crate::possessive)
    };
    let whose = match (owner, &seen.tool) {
        (Some(_), None) if seen.mine => format!("{YOUR} {}", crate::UNKNOWN_TOOL),
        (Some(owner), None) => format!("{owner} {}", crate::UNKNOWN_TOOL),
        (owner, tool) => [owner, tool.clone()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(SEPARATOR),
    };
    crate::capitalised(&whose)
}

/// `seen`'s badge, its character dealt from those not `taken`.
fn badge(seen: &Seen, taken: &[String]) -> Badge {
    let whose = whose(seen);
    let label = [
        Some(format!("{}, {LABEL}", seen.name)),
        (!whose.is_empty()).then(|| whose.clone()),
        seen.doing.clone(),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(", ");
    Badge {
        key: seen.key.clone(),
        name: seen.name.clone(),
        character: crate::characters::deal(&seen.session, taken.iter().map(String::as_str))
            .to_owned(),
        whose,
        doing: seen.doing.clone(),
        label,
        online: seen.online,
    }
}

/// `a` against `b` as people read names, a run of digits by its number: `Task 2` before
/// `Task 10` (the design review, 2 Dec 2026).
#[must_use]
pub fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let number = |chars: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut digits = String::new();
                    while let Some(c) = chars.peek().copied().filter(char::is_ascii_digit) {
                        digits.push(c);
                        chars.next();
                    }
                    let digits = digits.trim_start_matches('0').to_owned();
                    (digits.len(), digits)
                };
                let order = number(&mut a).cmp(&number(&mut b));
                if order.is_ne() {
                    return order;
                }
            }
            (Some(x), Some(y)) => {
                let order = x.cmp(&y);
                if order.is_ne() {
                    return order;
                }
                a.next();
                b.next();
            }
        }
    }
}

/// Where `seen` goes among the desks, the greater the higher (the user's choices, 4 Dec 2026):
/// by the time its row shows ([`Seen::active`]), newest first; one showing no time below every
/// one that does, those connected first, then the newest gone.
#[must_use]
pub fn last_active(seen: &Seen) -> (bool, u64) {
    match seen.active {
        Some(at) => (true, at),
        None if seen.online => (false, u64::MAX),
        None => (false, seen.away_since.unwrap_or(0)),
    }
}

/// The hot desks of the sessions `facts` says were seen: the newest [`SHOWN`] ([`last_active`])
/// and every one asking the person, then the rest folded, in the same order, by name where two
/// stand the same, then by key.
#[must_use]
pub fn hot_desks(facts: &Facts) -> HotDesks {
    let mut seen: Vec<&Seen> = facts.seen.iter().collect();
    seen.sort_by(|a, b| {
        last_active(b)
            .cmp(&last_active(a))
            .then_with(|| natural(&a.name, &b.name))
            // Then by its key, so two desks of one name and time never swap places between
            // one look and the next (the design review, 1 Dec 2026).
            .then_with(|| a.key.cmp(&b.key))
    });
    let mut room = SHOWN.saturating_sub(seen.iter().filter(|s| s.asking).count());
    let (shown, folded): (Vec<&Seen>, Vec<&Seen>) = seen.into_iter().partition(|s| {
        let shows = s.asking || room > 0;
        if !s.asking && shows {
            room -= 1;
        }
        shows
    });
    HotDesks {
        heading: HEADING.to_owned(),
        away: (!folded.is_empty()).then(|| more(folded.len())),
        shown: shown.into_iter().map(|s| badge(s, &facts.taken)).collect(),
        folded: folded.into_iter().map(|s| badge(s, &facts.taken)).collect(),
        page: agents_page(facts),
    }
}

/// The TypeScript zirc.dev reads hot desks as.
#[must_use]
pub fn typescript(config: &ts_rs::Config) -> Vec<String> {
    vec![
        Seen::decl(config),
        Facts::decl(config),
        Badge::decl(config),
        HotDesks::decl(config),
        PageRow::decl(config),
        AgentLook::decl(config),
        format!("const AGENTS_HEADING = {HEADING:?};"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(name: &str, online: bool, away_since: Option<u64>) -> Seen {
        Seen {
            key: format!("m/{name}"),
            session: format!("cc-{name}"),
            name: name.to_owned(),
            online,
            away_since,
            ..Seen::default()
        }
    }

    #[test]
    fn the_newest_shown_fold_the_rest_under_one_line_and_keep_those_asking() {
        let now = 100_000;
        let at = |name: &str, active: u64, online: bool| Seen {
            active: Some(active),
            ..seen(name, online, (!online).then_some(now - 60))
        };
        // Ten timed rows, newest `t9`, and one asking that said nothing for a day.
        let mut rows: Vec<Seen> = (0..10)
            .map(|n| at(&format!("t{n}"), now - 1000 + n, n % 2 == 0))
            .collect();
        rows.push(Seen {
            asking: true,
            ..at("asks", now - 86_400, false)
        });
        let desks = hot_desks(&Facts {
            seen: rows,
            taken: Vec::new(),
            now,
        });
        let names = |badges: &[Badge]| badges.iter().map(|b| b.name.clone()).collect::<Vec<_>>();
        assert_eq!(desks.heading, "Agents");
        assert_eq!(
            names(&desks.shown),
            ["t9", "t8", "t7", "t6", "t5", "t4", "t3", "asks"]
        );
        assert_eq!(names(&desks.folded), ["t2", "t1", "t0"]);
        assert_eq!(desks.away.as_deref(), Some("3 more"));
        assert_eq!(more(1), "1 more");
        let one = Facts {
            seen: vec![seen("a", true, None)],
            taken: Vec::new(),
            now,
        };
        assert_eq!(hot_desks(&one).away, None);
    }

    #[test]
    fn desks_of_one_name_and_time_keep_their_order_however_they_were_heard() {
        let now = 100_000;
        let twin = |key: &str| Seen {
            key: key.to_owned(),
            ..seen("Henrik's Claude Code", true, None)
        };
        let keys = |seen: Vec<Seen>| {
            hot_desks(&Facts {
                seen,
                taken: Vec::new(),
                now,
            })
            .shown
            .into_iter()
            .map(|b| b.key)
            .collect::<Vec<_>>()
        };
        assert_eq!(
            keys(vec![twin("m/cc-2"), twin("m/cc-1")]),
            ["m/cc-1", "m/cc-2"]
        );
        assert_eq!(
            keys(vec![twin("m/cc-1"), twin("m/cc-2")]),
            ["m/cc-1", "m/cc-2"]
        );
    }

    #[test]
    fn the_desks_go_by_the_time_their_rows_show_those_showing_none_last() {
        let now = 100_000;
        let desks = hot_desks(&Facts {
            seen: vec![
                Seen {
                    active: Some(now - 600),
                    ..seen("quiet", false, Some(now - 30))
                },
                seen("connected", true, None),
                Seen {
                    active: Some(now - 5),
                    ..seen("busy", true, None)
                },
                seen("left", false, Some(now - 60)),
                seen("left-long-ago", false, Some(now - 6000)),
            ],
            taken: Vec::new(),
            now,
        });
        let names: Vec<_> = desks.shown.iter().map(|b| b.name.as_str()).collect();
        // Offline or not, a row showing a time goes by it; those showing none come after,
        // connected first, then the newest gone.
        assert_eq!(
            names,
            ["busy", "quiet", "connected", "left", "left-long-ago"]
        );
    }

    #[test]
    fn a_badge_says_whose_it_is_its_tool_and_what_its_doing() {
        let henriks = Seen {
            owner: Some("Henrik".to_owned()),
            tool: Some("Claude Code".to_owned()),
            doing: Some("Changing the payment form".to_owned()),
            ..seen("checkout-form", true, None)
        };
        let badge = badge(&henriks, &[]);
        // Dealt as every app deals a session, never a character a coworker has.
        assert_eq!(
            badge.character,
            crate::characters::deal("cc-checkout-form", [])
        );
        let taken = [badge.character.clone()];
        assert_ne!(super::badge(&henriks, &taken).character, badge.character);
        assert_eq!(badge.whose, "Henrik's · Claude Code");
        assert_eq!(
            badge.label,
            "checkout-form, an agent at no desk, Henrik's · Claude Code, Changing the payment form"
        );
        let mine = super::badge(
            &Seen {
                mine: true,
                ..seen("tls", false, Some(1))
            },
            &[],
        );
        // Its tool unknown: whose session, never a possessive left hanging.
        assert_eq!(mine.whose, "Your session");
        assert_eq!(mine.label, "tls, an agent at no desk, Your session");
        let henriks = Seen {
            owner: Some("henrik".to_owned()),
            ..seen("cart", false, Some(1))
        };
        assert_eq!(super::badge(&henriks, &[]).whose, "Henrik's session");
        let yours = Seen {
            mine: true,
            tool: Some("Codex".to_owned()),
            ..seen("tls", false, Some(1))
        };
        assert_eq!(super::badge(&yours, &[]).whose, "Yours · Codex");
    }

    #[test]
    fn the_agents_page_lists_asking_first_then_by_recency_away_ones_faded_after_grace() {
        let now = 10_000;
        let active = |mut s: Seen, at: u64| {
            s.active = Some(at);
            s
        };
        let asking = Seen {
            asking: true,
            ..active(seen("asks", false, Some(now - 3_000)), 1_000)
        };
        let facts = Facts {
            seen: vec![
                active(seen("old", true, None), 5_000),
                active(seen("gone", false, Some(now - AWAY_GRACE_SECS)), 9_900),
                active(seen("new", true, None), 9_000),
                // Away 10 minutes: in its place, by when it was last active.
                active(seen("stepped-out", false, Some(now - 600)), 8_000),
                asking,
            ],
            taken: Vec::new(),
            now,
        };
        let page = agents_page(&facts);
        let order: Vec<(&str, bool)> = page
            .iter()
            .map(|row| {
                (
                    row.key.trim_start_matches("m/"),
                    row.look == AgentLook::Faded,
                )
            })
            .collect();
        // Away in its grace period: muted in its place; none other is.
        let muted: Vec<&str> = page
            .iter()
            .filter(|row| row.look == AgentLook::Muted)
            .map(|row| row.key.trim_start_matches("m/"))
            .collect();
        assert_eq!(muted, ["stepped-out"]);
        assert_eq!(
            order,
            [
                ("asks", false),
                ("new", false),
                ("stepped-out", false),
                ("old", false),
                ("gone", true)
            ]
        );
    }

    #[test]
    fn names_compare_their_numbers_as_numbers() {
        let mut names = vec!["Task number 10", "Task number 2", "Alpha", "Task number 1"];
        names.sort_by(|a, b| natural(a, b));
        assert_eq!(
            names,
            ["Alpha", "Task number 1", "Task number 2", "Task number 10"]
        );
    }
}
