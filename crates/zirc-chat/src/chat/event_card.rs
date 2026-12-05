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

/// What joins a field's label to its value on a card's row of fields, so the pair wraps
/// whole: a no-break space.
pub const PAIR_JOIN: &str = "\u{a0}";

/// What stands between a card's pairs on its row of fields, and between its failed targets:
/// an em space, where the row may wrap (the user's choice, 5 Dec 2026: fields on one wrapping
/// row of label–value pairs).
pub const PAIRS_APART: &str = "\u{2003}";

/// The label of the last pair on a posted card's row of fields: the session it's about.
pub const SESSION_LABEL: &str = "session";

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
    /// Under them, Markdown drawn: a commit's message.
    pub body: Vec<super::RichBlock>,
    /// Under the body, what shows the rest or folds it again.
    pub more: Option<CardMore>,
    /// How far a landing has got, with its steps behind their own control.
    pub progress: Option<super::BranchProgress>,
    /// Lines under the body and progress, before the outcome: a failed build's targets.
    pub footer: Vec<CardLine>,
    /// A count at the end of its first line that opens its items in place, one muted line
    /// each, closed until pressed: a push's commits, `3 commits`, the app drawing the chevron after (the user's choice, 3 Dec
    /// 2026, "Count that opens"). `None` for one item or none.
    pub fold: Option<CardFold>,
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
/// with the tone's callout fill and edge (`callout-<tone>-on-…`, `callout-edge-<tone>-on-…`),
/// a `Wash` with the tone's colour at zirc-theme's `wash`, as a chip or banner is.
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
    /// No surface: a one-line event, said as a line ("Cards are messages" rule 3).
    Plain,
    /// Its tone's wash, zirc-theme's `wash` of the tone's colour, with no edge: a landing
    /// that failed or is held for a fix (the user's choice, 5 Dec 2026).
    Wash,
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

    /// No surface.
    #[must_use]
    pub fn plain() -> Self {
        Self {
            kind: CardKind::Plain,
            tone: None,
        }
    }

    /// `tone`'s wash.
    #[must_use]
    pub fn wash(tone: zirc_proto::woke::Tone) -> Self {
        Self {
            kind: CardKind::Wash,
            tone: Some(tone.role().to_owned()),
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
    /// Muted after its words, after a `·`: how long a landing took, `1:40`; `None` for none.
    pub aside: Option<String>,
}

/// One line of a card, in parts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct CardLine {
    /// A theme glyph before it, by name, in its first part's colour: a commit's mark.
    pub glyph: Option<String>,
    /// Its parts, drawn one after another as they are.
    pub parts: Vec<CardPart>,
}

impl CardLine {
    /// A line of `parts`, no glyph.
    #[must_use]
    pub fn of(parts: Vec<CardPart>) -> Self {
        Self { glyph: None, parts }
    }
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
    /// Where they open, in a new tab: a failed target's log; `None` for plain words.
    pub url: Option<String>,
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
    /// In the body's ink, medium, never bold: a commit's or a push's subject.
    Subject,
}

impl CardPart {
    /// `text` in `style`.
    #[must_use]
    pub fn new(text: impl Into<String>, style: CardStyle) -> Self {
        Self {
            text: text.into(),
            style,
            url: None,
        }
    }

    /// `text` in `style`, opening `url`.
    #[must_use]
    pub fn link(text: impl Into<String>, style: CardStyle, url: impl Into<String>) -> Self {
        Self {
            url: Some(url.into()),
            ..Self::new(text, style)
        }
    }
}

/// What shows the rest of a card's body, or folds it again ([`super::Chat::toggle_more`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct CardMore {
    /// What it says: `7 more points`, `4 steps`, or [`super::SHOW_LESS`] while open; the app
    /// draws the chevron after it, turned down while open.
    pub label: String,
    /// What `toggle_more` takes.
    pub key: String,
    /// Whether the body shows whole now.
    pub open: bool,
}

/// A count that opens its items in place ([`EventCard::fold`]), as Steps open a landing's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct CardFold {
    /// What stands before it where it follows a line's words inline: [`super::branch::QUIET_APART`], ` · `,
    /// on a branch's muted line, so the line's own parts end on its sha; empty on a card,
    /// whose line it ends after a gap. An app that puts the fold on a line of its own skips
    /// it (Design's review, 5 Dec 2026).
    pub lead: String,
    /// What it says: `3 commits`.
    pub label: String,
    /// What [`super::Chat::toggle_more`] takes.
    pub key: String,
    /// Whether its items show.
    pub open: bool,
    /// Its items, oldest first: the commits' subjects.
    pub items: Vec<String>,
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
    /// Presses the button `action` of the card `card` that `sender` posted, as its version
    /// `key` showed it, asking `confirm` first when it has one (a CI card's Retry).
    #[serde(rename_all = "camelCase")]
    #[ts(rename_all = "camelCase")]
    Press {
        /// Who posted the card.
        sender: String,
        /// The card's id.
        card: String,
        /// Its version, as shown.
        key: String,
        /// The button's id.
        action: String,
        /// What to ask before pressing; `None` to press at once.
        confirm: Option<String>,
    },
}

impl EventCard {
    /// The event card for `card`, a card an integration or a desk posted ([`zirc_proto::card`]),
    /// keyed `key` and said as `label`: its title the lead, each field a line (its label
    /// muted, its value in mono where it's code), and its note muted under them, as a tool's
    /// report to a desk says which tool and whom it woke (`Sentry · woke oncall`). Its first
    /// link is the line's source, in its head ([`posted_source`]).
    #[must_use]
    pub fn posted(card: &zirc_proto::card::Card, key: &str, label: &str) -> Self {
        let lines = card
            .fields
            .iter()
            .map(|field| {
                let value = field.value.trim();
                let (text, style) = match value.strip_prefix('`').and_then(|v| v.strip_suffix('`'))
                {
                    Some(code) if !code.contains('`') => (code, CardStyle::Mono),
                    _ => (value, CardStyle::Body),
                };
                CardLine::of(vec![
                    CardPart::new(format!("{} ", field.label), CardStyle::Muted),
                    CardPart::new(text, style),
                ])
            })
            .collect();
        Self {
            key: key.to_owned(),
            look: CardLook::soft(),
            lead: Some(card.title.clone()),
            lines,
            footer: card
                .note
                .iter()
                .map(|note| CardLine::of(vec![CardPart::new(note.clone(), CardStyle::Muted)]))
                .collect(),
            label: label.to_owned(),
            ..Self::default()
        }
    }
}

impl EventCard {
    /// The event card of `report`, a tool's report to a desk, from `card`, the card the desk's
    /// nick posted of it ([`zirc_proto::inbound::card`]): as [`EventCard::posted`], but its
    /// details (a file and line) a mono line of their own and its footer only which tool and
    /// whom it woke, `Sentry · woke oncall` (design review, 3 Dec 2026: the details sat in the
    /// muted footer's sans).
    #[must_use]
    pub fn reported(
        card: &zirc_proto::card::Card,
        report: &zirc_proto::job_report::JobReport,
        key: &str,
        label: &str,
    ) -> Self {
        let mut event = Self::posted(card, key, label);
        let held = !card
            .fields
            .iter()
            .any(|field| field.label == zirc_proto::inbound::TAKE_IT);
        let details = report
            .details
            .iter()
            .map(|details| CardLine::of(vec![CardPart::new(details.clone(), CardStyle::Mono)]));
        event.lines = details.chain(event.lines).collect();
        event.footer = vec![CardLine::of(vec![CardPart::new(
            zirc_proto::inbound::card_head(report, held),
            CardStyle::Muted,
        )])];
        event
    }
}

/// The link a posted `card` opens from its line's head: its first, as `Sentry ↗`.
#[must_use]
pub fn posted_source(card: &zirc_proto::card::Card) -> Option<super::IncidentLink> {
    card.links.first().map(|link| super::IncidentLink {
        label: format!("{} {}", link.label, zirc_proto::incident::OPENS),
        url: link.url.clone(),
    })
}

/// A posted card's fields as one row of label and value, then `session`, the session it's
/// about, as a last pair, each pair kept whole as the row wraps: the label muted, the value in
/// mono, a link where the field's Markdown makes it one (the user's choice, 5 Dec 2026).
#[must_use]
pub fn fields_row(card: &zirc_proto::card::Card, session: Option<String>) -> Vec<CardPart> {
    let mut pairs: Vec<Vec<CardPart>> = card
        .fields
        .iter()
        .map(|field| {
            let mut pair = vec![CardPart::new(
                format!("{}{PAIR_JOIN}", field.label),
                CardStyle::Muted,
            )];
            for block in super::rich(&field.value) {
                let super::Block::Paragraph(spans) = block else {
                    continue;
                };
                pair.extend(spans.into_iter().map(|span| match span.kind {
                    super::SpanKind::Link(url) => CardPart::link(span.text, CardStyle::Mono, url),
                    _ => CardPart::new(span.text, CardStyle::Mono),
                }));
            }
            pair
        })
        .collect();
    if let Some(session) = session {
        pairs.push(vec![
            CardPart::new(format!("{SESSION_LABEL}{PAIR_JOIN}"), CardStyle::Muted),
            CardPart::new(session, CardStyle::Mono),
        ]);
    }
    let mut row = Vec::new();
    for pair in pairs {
        if !row.is_empty() {
            row.push(CardPart::new(PAIRS_APART, CardStyle::Muted));
        }
        row.extend(pair);
    }
    row
}

/// A posted card's buttons, those it shows us, as the event card's actions: each a press of
/// its sender's button, which every app presses as it always pressed a card's buttons.
#[must_use]
pub fn presses(buttons: &super::CardButtons) -> Vec<EventAction> {
    buttons
        .actions
        .iter()
        .map(|action| EventAction {
            label: action.label.clone(),
            primary: action.primary,
            does: EventDoes::Press {
                sender: buttons.sender.clone(),
                card: buttons.card.clone(),
                key: buttons.key.clone(),
                action: action.id.clone(),
                confirm: action.confirm.clone(),
            },
        })
        .collect()
}
