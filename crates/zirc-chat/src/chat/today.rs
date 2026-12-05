//! What the office's room heard today, as sentences under its [`super::HEARD_TODAY`] (the
//! newcomer review's suggestion 6, the user's choices of 5 Dec 2026): CI failures fixed and
//! how fast, then how often sessions picked the same files and how that ended, each one
//! sentence with its numbers strong, and a link to Insights, which keeps every number. The
//! numbers are counted by whoever has the office's activity (zirc.dev's Insights); every word
//! and rule about them is here.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The link under the sentences, to the page that keeps every number.
pub const MORE_IN_INSIGHTS: &str = "More in Insights";

/// No build failed its first try.
const NONE_FAILED: &str = "No CI build failed today.";
/// The one that failed landed after.
const ONE_FIXED: &str = "The one **CI failure** was fixed";
/// Every one of several landed after.
const ALL_FIXED: &str = "All **{failed} CI failures** were fixed";
/// One of several landed after.
const ONE_OF_FIXED: &str = "**1 of {failed} CI failures** was fixed";
/// Some of several landed after.
const SOME_FIXED: &str = "**{fixed} of {failed} CI failures** were fixed";
/// The one that failed hasn't landed.
const ONE_NOT_FIXED: &str = "The one **CI failure** isn't fixed yet.";
/// None of several has landed.
const NONE_FIXED: &str = "None of the **{failed} CI failures** is fixed yet.";
/// How long the one fixed took.
const IN_SPAN: &str = ", in **{span}**.";
/// The median from a failed build to its landing, where every one was fixed.
const HALF_OF_THEM: &str = ", half of them within **{span}**.";
/// The same, where only some were.
const HALF_OF_THOSE: &str = ", half of those within **{span}**.";

/// No overlap.
const NO_OVERLAPS: &str = "Sessions never picked the same files today.";
/// How many overlaps.
const PICKED_TIMES: &str = "Sessions picked the same files **{n} times**";
/// One.
const PICKED_ONCE: &str = "Sessions picked the same files **once**";
/// Every one settled, of several.
const SORTED_EVERY_ONE: &str = " and sorted out every one.";
/// The one settled.
const SORTED_IT: &str = " and sorted it out.";
/// Some settled.
const SORTED_OUT: &str = ". They sorted out **{settled}**";
/// Some ended in a conflict, after some settled.
const THEN_CONFLICTS: &str = "; **{conflicts}** ended in a conflict.";
/// Some ended in a conflict, none settled.
const CONFLICTS: &str = ". **{conflicts}** ended in a conflict.";
/// None settled, none in conflict: still open, or dropped.
const NONE_SORTED: &str = ". None is sorted out yet.";

/// The last day's numbers, as the office's activity counts them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct TodayNumbers {
    /// Builds that failed their first try.
    pub failed: u32,
    /// Of those, how many landed after.
    pub fixed: u32,
    /// The median time from a failed build to its landing, in milliseconds; `None` with
    /// none fixed.
    #[ts(type = "number | null")]
    pub red_to_green_ms: Option<u64>,
    /// Times two sessions changed the same files.
    pub overlaps: u32,
    /// Of those, how many they settled: one went first, or they split the work.
    pub settled: u32,
    /// Of those, how many ended in a conflict.
    pub conflicts: u32,
}

/// What the office's room heard today, said ([`today_said`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct TodaySaid {
    /// CI's sentence, then the overlaps'.
    pub sentences: Vec<TodaySentence>,
    /// [`MORE_IN_INSIGHTS`], the link under them.
    pub more: String,
}

/// One sentence of [`TodaySaid`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct TodaySentence {
    /// Whether all's well in it, or something's left: its dot's colour.
    pub tone: TodayTone,
    /// Its words in order, the numbers strong.
    pub parts: Vec<TodayPart>,
}

/// A [`TodaySentence`]'s dot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum TodayTone {
    /// Nothing left to do: every failure fixed, no conflict.
    Fine,
    /// Something left: a failure not fixed, a conflict.
    Open,
}

/// A run of a [`TodaySentence`]'s words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct TodayPart {
    /// Its words.
    pub text: String,
    /// Whether they're strong: a number and what it counts.
    pub strong: bool,
}

/// The sentences for `numbers`.
#[must_use]
pub fn today_said(numbers: &TodayNumbers) -> TodaySaid {
    TodaySaid {
        sentences: vec![ci(numbers), overlaps(numbers)],
        more: MORE_IN_INSIGHTS.to_owned(),
    }
}

fn ci(numbers: &TodayNumbers) -> TodaySentence {
    let failed = numbers.failed;
    let fixed = numbers.fixed.min(failed);
    let span = numbers.red_to_green_ms.map(span);
    let after = |half: &str| match &span {
        Some(span) => half.replace("{span}", span),
        None => ".".to_owned(),
    };
    let text = match (failed, fixed) {
        (0, _) => NONE_FAILED.to_owned(),
        (1, 1) => ONE_FIXED.to_owned() + &after(IN_SPAN),
        (1, _) => ONE_NOT_FIXED.to_owned(),
        (_, 0) => NONE_FIXED.to_owned(),
        (_, 1) => ONE_OF_FIXED.to_owned() + &after(IN_SPAN),
        _ if fixed == failed => ALL_FIXED.to_owned() + &after(HALF_OF_THEM),
        _ => SOME_FIXED.replace("{fixed}", &fixed.to_string()) + &after(HALF_OF_THOSE),
    };
    sentence(
        &text.replace("{failed}", &failed.to_string()),
        if fixed == failed {
            TodayTone::Fine
        } else {
            TodayTone::Open
        },
    )
}

fn overlaps(numbers: &TodayNumbers) -> TodaySentence {
    let n = numbers.overlaps;
    let conflicts = numbers.conflicts.min(n);
    let settled = numbers.settled.min(n - conflicts);
    let text = if n == 0 {
        NO_OVERLAPS.to_owned()
    } else {
        let picked = if n == 1 {
            PICKED_ONCE.to_owned()
        } else {
            PICKED_TIMES.replace("{n}", &n.to_string())
        };
        let end = match (settled, conflicts) {
            (s, 0) if s == n && n == 1 => SORTED_IT.to_owned(),
            (s, 0) if s == n => SORTED_EVERY_ONE.to_owned(),
            (0, 0) => NONE_SORTED.to_owned(),
            (s, 0) => SORTED_OUT.replace("{settled}", &s.to_string()) + ".",
            (0, _) => CONFLICTS.to_owned(),
            (s, _) => SORTED_OUT.replace("{settled}", &s.to_string()) + THEN_CONFLICTS,
        };
        picked + &end.replace("{conflicts}", &conflicts.to_string())
    };
    sentence(
        &text,
        if conflicts == 0 {
            TodayTone::Fine
        } else {
            TodayTone::Open
        },
    )
}

/// `text` split at its `**` into runs, every other one strong.
fn sentence(text: &str, tone: TodayTone) -> TodaySentence {
    TodaySentence {
        tone,
        parts: text
            .split("**")
            .enumerate()
            .filter(|(_, run)| !run.is_empty())
            .map(|(i, run)| TodayPart {
                text: run.to_owned(),
                strong: i % 2 == 1,
            })
            .collect(),
    }
}

/// A time in words: `1 minute`, `32 minutes`, `2 hours`, `2 hours 5 minutes`; under a minute
/// is `1 minute`.
fn span(ms: u64) -> String {
    let minutes = ((ms + 30_000) / 60_000).max(1);
    let (hours, minutes) = (minutes / 60, minutes % 60);
    let unit = |n: u64, one: &str| {
        if n == 1 {
            format!("1 {one}")
        } else {
            format!("{n} {one}s")
        }
    };
    match (hours, minutes) {
        (0, m) => unit(m, "minute"),
        (h, 0) => unit(h, "hour"),
        (h, m) => format!("{} {}", unit(h, "hour"), unit(m, "minute")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(numbers: TodayNumbers) -> Vec<(String, TodayTone)> {
        today_said(&numbers)
            .sentences
            .into_iter()
            .map(|s| {
                let text = s
                    .parts
                    .iter()
                    .map(|p| {
                        if p.strong {
                            format!("[{}]", p.text)
                        } else {
                            p.text.clone()
                        }
                    })
                    .collect::<String>();
                (text, s.tone)
            })
            .collect()
    }

    fn ci(failed: u32, fixed: u32, ms: Option<u64>) -> (String, TodayTone) {
        said(TodayNumbers {
            failed,
            fixed,
            red_to_green_ms: ms,
            ..TodayNumbers::default()
        })
        .remove(0)
    }

    fn overlaps(overlaps: u32, settled: u32, conflicts: u32) -> (String, TodayTone) {
        said(TodayNumbers {
            overlaps,
            settled,
            conflicts,
            ..TodayNumbers::default()
        })
        .remove(1)
    }

    const MIN: u64 = 60_000;

    #[test]
    fn the_mocks_day_reads_as_two_sentences_with_their_numbers_strong() {
        let day = TodayNumbers {
            failed: 12,
            fixed: 12,
            red_to_green_ms: Some(32 * MIN),
            overlaps: 42,
            settled: 33,
            conflicts: 6,
        };
        assert_eq!(
            said(day),
            [
                (
                    "All [12 CI failures] were fixed, half of them within [32 minutes].".into(),
                    TodayTone::Fine
                ),
                (
                    "Sessions picked the same files [42 times]. They sorted out [33]; [6] ended in a conflict.".into(),
                    TodayTone::Open
                ),
            ]
        );
        assert_eq!(today_said(&day).more, "More in Insights");
    }

    #[test]
    fn ci_says_how_many_were_fixed_however_many_failed() {
        assert_eq!(
            ci(0, 0, None),
            ("No CI build failed today.".into(), TodayTone::Fine)
        );
        assert_eq!(
            ci(1, 1, Some(7 * MIN)),
            (
                "The one [CI failure] was fixed, in [7 minutes].".into(),
                TodayTone::Fine
            )
        );
        assert_eq!(
            ci(1, 0, None),
            (
                "The one [CI failure] isn't fixed yet.".into(),
                TodayTone::Open
            )
        );
        assert_eq!(
            ci(3, 0, None),
            (
                "None of the [3 CI failures] is fixed yet.".into(),
                TodayTone::Open
            )
        );
        assert_eq!(
            ci(3, 1, Some(MIN)),
            (
                "[1 of 3 CI failures] was fixed, in [1 minute].".into(),
                TodayTone::Open
            )
        );
        assert_eq!(
            ci(12, 8, Some(125 * MIN)),
            (
                "[8 of 12 CI failures] were fixed, half of those within [2 hours 5 minutes]."
                    .into(),
                TodayTone::Open
            )
        );
        // No time known: the sentence ends at what was fixed; more fixed than failed is all.
        assert_eq!(
            ci(2, 5, None),
            ("All [2 CI failures] were fixed.".into(), TodayTone::Fine)
        );
    }

    #[test]
    fn overlaps_say_settled_and_conflicts_apart_never_counting_open_ones_as_either() {
        assert_eq!(
            overlaps(0, 0, 0),
            (
                "Sessions never picked the same files today.".into(),
                TodayTone::Fine
            )
        );
        assert_eq!(
            overlaps(1, 1, 0),
            (
                "Sessions picked the same files [once] and sorted it out.".into(),
                TodayTone::Fine
            )
        );
        assert_eq!(
            overlaps(42, 42, 0),
            (
                "Sessions picked the same files [42 times] and sorted out every one.".into(),
                TodayTone::Fine
            )
        );
        assert_eq!(
            overlaps(42, 33, 0),
            (
                "Sessions picked the same files [42 times]. They sorted out [33].".into(),
                TodayTone::Fine
            )
        );
        assert_eq!(
            overlaps(3, 0, 1),
            (
                "Sessions picked the same files [3 times]. [1] ended in a conflict.".into(),
                TodayTone::Open
            )
        );
        assert_eq!(
            overlaps(2, 0, 0),
            (
                "Sessions picked the same files [2 times]. None is sorted out yet.".into(),
                TodayTone::Fine
            )
        );
    }

    #[test]
    fn a_span_is_minutes_under_an_hour_then_hours() {
        assert_eq!(span(0), "1 minute");
        assert_eq!(span(32 * MIN), "32 minutes");
        assert_eq!(span(60 * MIN - 20_000), "1 hour");
        assert_eq!(span(60 * MIN), "1 hour");
        assert_eq!(span(121 * MIN), "2 hours 1 minute");
    }
}
