//! Incident cards, as every app draws them ([`zirc_proto::incident`]; the user's choice, 27
//! Nov 2026, mock `FixerAfter`): a coworker's wakes about one alert, build or issue as one
//! card ([`super::RowShape::Incident`]) where its first wake was, with its source chip, a
//! short title, one time, how often it woke, the coworker's line on it and a button that shows
//! the wakes themselves. Every word is the core's; apps keep only whether a card is open.

use serde::Serialize;
use ts_rs::TS;
use zirc_proto::incident::Incident;

use super::face::LineSpeaker;

/// What a wake's card ends in once its coworker next spoke: `→ answered 15:40`.
pub const ANSWERED: &str = "\u{2192} answered";

/// What a [`super::RowShape::Incident`] row draws.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct IncidentCard {
    /// The theme role its chip is drawn in ([`zirc_proto::woke::Tone::role`]).
    pub tone: String,
    /// What it is, in bold: `Web pod is failing`.
    pub title: String,
    /// What the tool said, cut to its gist, muted, under the title.
    pub detail: Option<String>,
    /// What names it, in monospace: `web-7ff4…`.
    pub reference: Option<String>,
    /// The coworker's line on it, under a rule, with its face; `None` until it said one.
    pub outcome: Option<IncidentOutcome>,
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
    /// 19:31 · 19:38 · 19:44`; always shown.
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
    /// How it stands, the line's first words, before [`IncidentOutcome::text`], in this
    /// colour, by zirc-theme's name: `ok`, `warning` (the user's choice, 1 Dec 2026: state
    /// first, no Done pill). `None` for a wake's answered line.
    pub state_tone: Option<String>,
    /// The state's mark alone, `✓` once its coworker said it's done, else `●`, which an app
    /// draws at the line's size (the iPhone, 2 Dec 2026); its words follow.
    pub state_mark: Option<String>,
    /// The state's words after its mark: `Fixed`, `Grace is on it`.
    pub state_words: Option<String>,
}

impl IncidentCard {
    /// The incident as the one card every app draws ([`super::EventCard`]), its line's `key`,
    /// said as `label` to a screen reader: the soft fill, its title, then what names it in mono, its detail,
    /// where and how often and its wakes muted, and under the divider its coworker's line,
    /// how it stands first (the incident card's lines, the user's choice of 1 Dec 2026).
    #[must_use]
    pub fn card(&self, key: &str, label: &str) -> super::EventCard {
        use super::event_card::{CardLine, CardLook, CardOutcome, CardPart, CardState, CardStyle};
        let line = |text: &Option<String>, style| {
            text.as_ref().map(|text| CardLine {
                glyph: None,
                parts: vec![CardPart::new(text, style)],
            })
        };
        let lines = [
            line(&self.reference, CardStyle::Mono),
            line(&self.detail, CardStyle::Body),
            line(&self.place, CardStyle::Muted),
            line(&self.wakes_line, CardStyle::Muted),
        ]
        .into_iter()
        .flatten()
        .collect();
        let outcome = self.outcome.as_ref().map(|outcome| CardOutcome {
            speaker: outcome.speaker.clone(),
            state: outcome.state_words.as_ref().map(|words| CardState {
                mark: outcome.state_mark.clone(),
                words: words.clone(),
                tone: outcome.state_tone.clone().unwrap_or_default(),
                aside: None,
            }),
            text: outcome.text.clone(),
        });
        super::EventCard {
            key: key.to_owned(),
            look: CardLook::soft(),
            state: None,
            state_apart: false,
            lead: Some(self.title.clone()),
            lines,
            outcome,
            actions: Vec::new(),
            opens: None,
            body: Vec::new(),
            more: None,
            progress: None,
            footer: Vec::new(),
            fold: None,
            label: label.to_owned(),
        }
    }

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
            state_tone: None,
            state_mark: None,
            state_words: None,
        });
        let state = incident.state(who);
        Self {
            tone: incident.head.tone.role().to_owned(),
            title: incident.head.title.clone(),
            detail: incident.head.detail.clone(),
            reference: incident.head.reference.clone(),
            outcome: incident
                .outcome
                .as_ref()
                .map(|(_, text)| IncidentOutcome {
                    speaker,
                    text: text.clone(),
                    state_tone: state.as_ref().map(|(.., tone)| tone.role().to_owned()),
                    state_mark: state.as_ref().map(|(mark, ..)| (*mark).to_owned()),
                    state_words: state.as_ref().map(|(_, words, _)| words.clone()),
                })
                .or(answered),
            open: !incident.done && incident.answered.is_none(),
            opens,
            link: incident
                .link()
                .map(|(label, url)| IncidentLink { label, url }),
            place: incident.place(&clock),
            wakes_line: incident.wakes_line(who, &clock),
        }
    }

    /// What it says, whole, for copying and a screen reader: its title, where and how often,
    /// its wakes, its detail and its outcome, led by how it stands.
    #[must_use]
    pub fn said(&self) -> String {
        [
            Some(self.title.clone()),
            self.place.clone(),
            self.wakes_line.clone(),
            self.detail.clone(),
            self.outcome.as_ref().map(|outcome| {
                match (&outcome.state_mark, &outcome.state_words) {
                    (Some(mark), Some(words)) => format!("{mark} {words}: {}", outcome.text),
                    _ => outcome.text.clone(),
                }
            }),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(". ")
    }
}
