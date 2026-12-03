//! One card for every event a conversation or the Office shows, its variants as data (the
//! user, 3 Dec 2026: "make sure we aren't creating lots of different cards and rules … use
//! smart mechanisms for customising different cards"). Each app has one card view, configured
//! by an [`EventCard`]: how its ground is drawn, its state, its lead and lines, the outcome
//! under a divider and its actions in one row. The head stays the line's own: its sender,
//! time and source ([`super::Line::source`]). Cards move onto it one per landing; the overlap
//! is the first. Body, fold and progress come with the cards that have them.

use serde::Serialize;
use ts_rs::TS;

use super::LineSpeaker;

/// One event card, as every app draws it with one view.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct EventCard {
    /// What tells it apart, for what folds or opens on it.
    pub key: String,
    /// How its ground is drawn.
    pub look: CardLook,
    /// How it stands, as the first words of its lead line (a branch, a question); `None` where
    /// its state leads its outcome instead ([`CardOutcome::state`]: an incident, an overlap).
    pub state: Option<CardState>,
    /// Whether [`EventCard::state`] has a line of its own above the lead (a question:
    /// `Asked you · 4m` over the question), else first on the lead's line (a branch:
    /// `● Landing Reindex …`), as each card is drawn today (design review, 3 Dec 2026), so no
    /// app decides it by the card's look.
    pub state_apart: bool,
    /// Its lead line, semibold: a subject, a question, a title.
    pub lead: Option<String>,
    /// Its lines under the lead, in order, each in parts with their own style.
    pub lines: Vec<CardLine>,
    /// Under a divider: who said what of it, its state first.
    pub outcome: Option<CardOutcome>,
    /// Its buttons, in one row under it, first the primary.
    pub actions: Vec<EventAction>,
    /// What a press on the card itself does, where the whole card is its one action (a
    /// question waiting for you opens it); `None` for a card that isn't pressed.
    pub opens: Option<EventDoes>,
    /// What a screen reader says of it.
    pub label: String,
}

/// How a card's ground is drawn, as meaning: each app draws it with the theme's own fills,
/// so none picks or mixes a colour: `Soft` with its card fill (zirc-theme's `card-fill`
/// for the ground it's on), `Asking` with its asking fill (`asking-fill-on-…`), a `Callout`
/// with the tone's callout fill and edge (`callout-<tone>-on-…`, `callout-edge-<tone>-on-…`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct CardLook {
    /// Which kind of ground it is.
    pub kind: CardKind,
    /// A callout's tone, a theme role (zirc-proto's `woke::Tone::role`): `warning`, `muted`;
    /// `None` for the others.
    pub tone: Option<String>,
}

/// The kinds of ground a card has (the user's choices, 1 and 3 Dec 2026).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
pub enum CardKind {
    /// The soft card fill, no outline.
    #[default]
    Soft,
    /// The warm asking fill, while a question waits for the reader.
    Asking,
    /// A callout: tinted by its tone, with an edge in it.
    Callout,
}

impl CardLook {
    /// The soft card fill.
    #[must_use]
    pub fn soft() -> Self {
        Self {
            kind: CardKind::Soft,
            tone: None,
        }
    }

    /// The warm asking fill.
    #[must_use]
    pub fn asking() -> Self {
        Self {
            kind: CardKind::Asking,
            tone: None,
        }
    }

    /// A callout in `tone`.
    #[must_use]
    pub fn callout(tone: zirc_proto::woke::Tone) -> Self {
        Self {
            kind: CardKind::Callout,
            tone: Some(tone.role().to_owned()),
        }
    }
}

/// How a card stands: its mark and words, in its tone, first on their line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct CardState {
    /// Its mark, drawn at the line's size: `✓`, `●`, `✕`; `None` for words alone.
    pub mark: Option<String>,
    /// Its words: `Sorted`, `Landing`, `Asked you`.
    pub words: String,
    /// The theme role the mark and words are drawn in: `ok`, `warning`, `error`, `muted`.
    pub tone: String,
}

/// One line of a card, in parts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct CardLine {
    /// Its parts, drawn one after another as they are.
    pub parts: Vec<CardPart>,
}

/// A run of a card line's words in one style.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct CardPart {
    /// Its words, as they are drawn, spaces and joiners included.
    pub text: String,
    /// How they're drawn.
    pub style: CardStyle,
}

/// How a card part is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum CardStyle {
    /// In the body's ink.
    Body,
    /// Muted.
    Muted,
    /// Monospace: a name, a path, an id; the app cuts it in the middle where it must.
    Mono,
    /// In the body's ink, semibold: a question's answer before what it does.
    Strong,
}

impl CardPart {
    /// `text` in `style`.
    #[must_use]
    pub fn new(text: impl Into<String>, style: CardStyle) -> Self {
        Self {
            text: text.into(),
            style,
        }
    }
}

/// Under a card's divider: who said what of it, its state first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct CardOutcome {
    /// Who said it, its face small before the words; `None` for none.
    pub speaker: Option<LineSpeaker>,
    /// How it stands, first: `✓ Sorted`; `None` for none.
    pub state: Option<CardState>,
    /// What was said: `Agreed: search-index lands first.`
    pub text: String,
}

/// One of a card's buttons.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct EventAction {
    /// What it says: `Message both`, `Open`.
    pub label: String,
    /// Filled, the card's one primary, or outlined.
    pub primary: bool,
    /// What a press does.
    pub does: EventDoes,
}

/// What a card's button does, as data each app carries out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(rename_all = "camelCase", tag = "kind")]
pub enum EventDoes {
    /// Opens the conversation `conversation`.
    #[serde(rename_all = "camelCase")]
    #[ts(rename_all = "camelCase")]
    Open {
        /// Its name, as the app opens conversations by.
        conversation: String,
    },
    /// Opens the question `key` asks, where its answers are ([`super::Chat::question`]).
    #[serde(rename_all = "camelCase")]
    #[ts(rename_all = "camelCase")]
    Question {
        /// The request's id.
        key: String,
    },
    /// Opens `room` with `text` in its field, to finish and send.
    #[serde(rename_all = "camelCase")]
    #[ts(rename_all = "camelCase")]
    Draft {
        /// The room.
        room: String,
        /// What its field starts with.
        text: String,
    },
}
