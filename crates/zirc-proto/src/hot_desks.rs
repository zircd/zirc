//! The office's hot desks: everyone's agent sessions that sit at no coworker's desk, as the
//! apps' Office tab and zirc.dev's Coworkers tab draw them, after the coworkers' badges. A
//! session is in the office while a watch of its is open, and for [`AWAY_SHOWN_SECS`] after
//! (the user's choice, 27 Nov 2026: "remove from view when offline for more than 5 minutes");
//! the rest fold under one line, `29 away` ([`away`]), which opens to show them. What each
//! badge says, and which are shown, is decided here once ([`hot_desks`]): zirc-chat reads it
//! for the apps, and zirc.dev through zirc-media's wasm.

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

/// How long a session is still shown at its hot desk once no watch of its is open, in
/// seconds: 5 minutes (the user's choice, 27 Nov 2026). Most watches restart within seconds.
pub const AWAY_SHOWN_SECS: u64 = 5 * 60;

/// The line the hot desks no longer shown fold under, `{n}` how many: `29 away`.
pub const AWAY: &str = "{n} away";

/// Between the parts of a badge's line: `Henrik's · Claude Code`.
const SEPARATOR: &str = " · ";

/// Whether a session is in the office at `now` (seconds since the epoch): a watch of its is
/// open (`online`), or its last closed (`away_since`) less than [`AWAY_SHOWN_SECS`] ago. One
/// away since no one knows when is not.
#[must_use]
pub fn in_office(online: bool, away_since: Option<u64>, now: u64) -> bool {
    online || away_since.is_some_and(|since| now.saturating_sub(since) < AWAY_SHOWN_SECS)
}

/// The line `n` folded hot desks are under: `29 away` ([`AWAY`]), `1 away`.
#[must_use]
pub fn away(n: usize) -> String {
    AWAY.replace("{n}", &n.to_string())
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
    /// When it was last heard from, in seconds since the epoch: what it last said or took on,
    /// as the reader's chat knows it. What the desks are ordered by ([`last_active`]).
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
    /// Those in the office ([`in_office`]) or asking the person ([`Seen::asking`]), online
    /// first, then by name.
    pub shown: Vec<Badge>,
    /// The line the rest fold under, `29 away` ([`away`]); None while none are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub away: Option<String>,
    /// The rest, by name, shown once [`HotDesks::away`] is opened.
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
            .then_with(|| last_active(b, facts.now).cmp(&last_active(a, facts.now)))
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

/// When `seen` was last active, at `now`, for ordering the desks (the user's choice, 28 Nov
/// 2026: newest activity first, in every app): when it was last heard from, else when its
/// watch closed, else now while one is open; never, for one with none of these.
#[must_use]
pub fn last_active(seen: &Seen, now: u64) -> u64 {
    seen.active
        .or(seen.away_since)
        .unwrap_or(if seen.online { now } else { 0 })
}

/// The hot desks of the sessions `facts` says were seen, at its `now`: those in the office,
/// then the rest folded, each the most recently active first, by name where that's the same,
/// then by key.
#[must_use]
pub fn hot_desks(facts: &Facts) -> HotDesks {
    let (mut shown, mut folded): (Vec<&Seen>, Vec<&Seen>) = facts
        .seen
        .iter()
        .partition(|s| s.asking || in_office(s.online, s.away_since, facts.now));
    let newest = |a: &&Seen, b: &&Seen| {
        last_active(b, facts.now)
            .cmp(&last_active(a, facts.now))
            .then_with(|| natural(&a.name, &b.name))
            // Then by its key, so two desks of one name and time never swap places between
            // one look and the next (the design review, 1 Dec 2026).
            .then_with(|| a.key.cmp(&b.key))
    };
    shown.sort_by(newest);
    folded.sort_by(newest);
    HotDesks {
        heading: HEADING.to_owned(),
        away: (!folded.is_empty()).then(|| away(folded.len())),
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
    fn a_session_is_in_the_office_while_online_and_five_minutes_after() {
        let now = 10_000;
        assert!(in_office(true, None, now));
        assert!(in_office(false, Some(now - 60), now));
        assert!(in_office(false, Some(now - AWAY_SHOWN_SECS + 1), now));
        assert!(!in_office(false, Some(now - AWAY_SHOWN_SECS), now));
        assert!(!in_office(false, None, now));
    }

    #[test]
    fn those_away_longer_fold_under_one_line() {
        let now = 100_000;
        let desks = hot_desks(&Facts {
            seen: vec![
                seen("zeta", false, Some(now - 3600)),
                seen("beta", false, Some(now - 30)),
                seen("gamma", true, None),
                seen("alpha", false, Some(now - 50_000)),
                seen("delta", false, None),
            ],
            taken: Vec::new(),
            now,
        });
        let names = |badges: &[Badge]| badges.iter().map(|b| b.name.clone()).collect::<Vec<_>>();
        assert_eq!(desks.heading, "Agents");
        assert_eq!(names(&desks.shown), ["gamma", "beta"]);
        assert_eq!(names(&desks.folded), ["zeta", "alpha", "delta"]);
        assert_eq!(desks.away.as_deref(), Some("3 away"));
        assert_eq!(away(1), "1 away");
        let one = Facts {
            seen: vec![seen("a", true, None)],
            taken: Vec::new(),
            now,
        };
        assert_eq!(hot_desks(&one).away, None);
        // One asking the person stays, however long it's been away.
        let asking = Facts {
            seen: vec![Seen {
                asking: true,
                ..seen("tls", false, Some(now - 3600))
            }],
            taken: Vec::new(),
            now,
        };
        assert_eq!(names(&hot_desks(&asking).shown), ["tls"]);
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
    fn the_desks_are_the_most_recently_active_first() {
        let now = 100_000;
        let desks = hot_desks(&Facts {
            seen: vec![
                Seen {
                    active: Some(now - 600),
                    ..seen("quiet", true, None)
                },
                Seen {
                    active: Some(now - 5),
                    ..seen("busy", true, None)
                },
                seen("left", false, Some(now - 60)),
            ],
            taken: Vec::new(),
            now,
        });
        let names: Vec<_> = desks.shown.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["busy", "left", "quiet"]);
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
