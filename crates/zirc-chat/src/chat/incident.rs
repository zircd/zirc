//! Incident cards, as every app draws them ([`zirc_proto::incident`]; the user's choice, 27
//! Nov 2026, mock `FixerAfter`): a coworker's wakes about one alert, build or issue as one
//! card ([`super::RowShape::Incident`]) where its first wake was, with its source chip, a
//! short title, one time, how often it woke, the coworker's line on it and a button that shows
//! the wakes themselves. Every word is the core's; apps keep only whether a card is open.

use serde::Serialize;
use ts_rs::TS;
use zirc_proto::incident::{self, Incident};

use super::face::LineSpeaker;

/// What a wake's card ends in once its coworker next spoke: `→ answered 15:40`.
pub const ANSWERED: &str = "\u{2192} answered";

/// What a [`super::RowShape::Incident`] row draws.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct IncidentCard {
    /// Where it came from, in its chip: `ALERTS`, `CI`, `SENTRY`.
    pub source: String,
    /// The theme role its chip is drawn in ([`zirc_proto::woke::Tone::role`]).
    pub tone: String,
    /// What it is, in bold: `Web pod is failing`.
    pub title: String,
    /// How often it woke its coworker, muted, under the title: `woke fixer 4 times, last
    /// 20:41`; none for one that woke it once.
    pub status: Option<String>,
    /// What the tool said, cut to its gist, muted, under the status.
    pub detail: Option<String>,
    /// What names it, in monospace after the status: `web-7ff4…`.
    pub reference: Option<String>,
    /// The coworker's line on it, under a rule, with its face; `None` until it said one.
    pub outcome: Option<IncidentOutcome>,
    /// Its wakes, oldest first, shown under it while it's open.
    pub wakes: Vec<IncidentWake>,
    /// What its button says to show them: `Show the 4 wakes`.
    pub show: String,
    /// What it says while they're shown: [`zirc_proto::incident::HIDE`].
    pub hide: String,
    /// Whether its coworker hasn't said it's done, for a screen reader's label.
    pub open: bool,
    /// What its link at the end opens, in a coworker's own conversation: the line that woke
    /// it, or the build ([`super::WakeOpens`]). `None` for a report's, whose tool has it.
    pub opens: Option<super::WakeOpens>,
    /// Its tool's page, at its head's end after the time: `Sentry ↗` (the user's choice, 1
    /// Dec 2026: cards are messages, the source opens from the head, no tag). `None` where
    /// the report gave no page.
    pub link: Option<IncidentLink>,
    /// Where and how often it happened, muted, after its title and detail: `Web · 3 times
    /// since 19:31 · in 0.1.75`. `None` where its tool said none of it.
    pub place: Option<String>,
    /// Its wakes in one muted line where there was more than one: `Woke Grace 3 times ·
    /// 19:31 · 19:38 · 19:44`; always shown, in place of [`IncidentCard::show`]'s button.
    pub wakes_line: Option<String>,
}

/// An incident card's link to its tool's page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct IncidentLink {
    /// What it says: `Sentry ↗`.
    pub label: String,
    /// Where it goes.
    pub url: String,
}

/// The coworker's line on an incident.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct IncidentOutcome {
    /// Who said it: its face, small, before the words.
    pub speaker: Option<LineSpeaker>,
    /// What it said.
    pub text: String,
    /// In a pill after the words, `Done` once the coworker said so; none before.
    pub pill: Option<String>,
    /// How it stands, the line's first word, before [`IncidentOutcome::text`]: `✓ Fixed`
    /// once its coworker said it's done, else `● Grace is on it` (the user's choice, 1 Dec
    /// 2026: state first, no Done pill). `None` for a wake's answered line.
    pub state: Option<String>,
    /// [`IncidentOutcome::state`]'s colour, by zirc-theme's name: `ok`, `warning`.
    pub state_tone: Option<String>,
    /// [`IncidentOutcome::state`]'s mark alone, `✓` or `●`, which an app draws at the line's
    /// size (the iPhone, 2 Dec 2026); its words follow, [`IncidentOutcome::state_words`].
    pub state_mark: Option<String>,
    /// [`IncidentOutcome::state`]'s words after its mark: `Fixed`, `Grace is on it`.
    pub state_words: Option<String>,
}

/// One wake of an incident, as its card shows it opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct IncidentWake {
    /// When: `20:41`.
    pub clock: String,
    /// What its line said, whole.
    pub text: String,
}

impl IncidentCard {
    /// The card of `incident`, its coworker called `who`, times said by `clock`, and the
    /// face of whoever said its outcome.
    pub(super) fn of(
        incident: &Incident,
        who: &str,
        clock: impl Fn(i64) -> String,
        speaker: Option<LineSpeaker>,
        opens: Option<super::WakeOpens>,
    ) -> Self {
        // A wake that's no report ends in when its coworker next spoke (the user's choice, 1
        // Dec 2026: "→ answered 15:40"), until it says more about it.
        let answered = incident.answered.map(|at| IncidentOutcome {
            speaker: None,
            text: format!("{ANSWERED} {}", clock(at)),
            pill: None,
            state: None,
            state_tone: None,
            state_mark: None,
            state_words: None,
        });
        let state = incident.state(who);
        Self {
            source: incident.head.source.clone(),
            tone: incident.head.tone.role().to_owned(),
            title: incident.head.title.clone(),
            status: incident.status(who, &clock),
            detail: incident.head.detail.clone(),
            reference: incident.head.reference.clone(),
            outcome: incident
                .outcome
                .as_ref()
                .map(|(_, text)| IncidentOutcome {
                    speaker,
                    text: text.clone(),
                    pill: incident.pill(),
                    state: state
                        .as_ref()
                        .map(|(mark, words, _)| format!("{mark} {words}")),
                    state_tone: state.as_ref().map(|(.., tone)| tone.role().to_owned()),
                    state_mark: state.as_ref().map(|(mark, ..)| (*mark).to_owned()),
                    state_words: state.as_ref().map(|(_, words, _)| words.clone()),
                })
                .or(answered),
            wakes: incident
                .seen
                .iter()
                .map(|seen| IncidentWake {
                    clock: clock(seen.at_ms),
                    text: seen.words.clone(),
                })
                .collect(),
            show: incident.show(),
            hide: incident::HIDE.to_owned(),
            open: !incident.done && incident.answered.is_none(),
            opens,
            link: incident
                .link()
                .map(|(label, url)| IncidentLink { label, url }),
            place: incident.place(&clock),
            wakes_line: incident.wakes_line(who, &clock),
        }
    }

    /// What it says, whole, for copying and a screen reader: its source, title, status,
    /// detail and outcome.
    #[must_use]
    pub fn said(&self) -> String {
        [
            Some(format!("{}: {}", self.source, self.title)),
            self.status.clone(),
            self.detail.clone(),
            self.outcome.as_ref().map(|outcome| outcome.text.clone()),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(". ")
    }
}
