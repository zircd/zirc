//! Long content, shown in part: a message whose words run over [`PROSE_LINES`] lines, or
//! whose code block runs over [`CODE_LINES`], shows its start in place, then one "Show N
//! more lines" control, as Slack and Discord do with long posts (the design lead's spec,
//! which the user approved on 5 Nov). It never hides a message: its header and first lines
//! always show, in time order, and there's no ▸/▾, so it can't read as the folds the user
//! turned down. What shows, the label and whether it's open are decided here; apps only
//! draw the control.

use std::collections::HashMap;

use super::rich::{Block, Span};

/// How many lines of words a message shows before it's cut: its summary and first bullets.
/// Code blocks don't count against it; they follow [`CODE_LINES`].
pub const PROSE_LINES: usize = 6;

/// How many lines of a code block show before it's cut.
pub const CODE_LINES: usize = 8;

/// A message's blocks as they show: all of them, or its start and a [`More`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// The blocks to draw. A cut code block is whole here, so it's highlighted and copied
    /// whole: [`More::code_lines`] says how much of it shows.
    pub blocks: Vec<Block>,
    /// The control under it, for a message long enough to have one.
    pub more: Option<More>,
}

/// What an open fold's toggle says to close it, its chevron turned down (the user's choice, 5
/// Dec 2026).
pub const SHOW_LESS: &str = "Show less";

/// A fold hides at least this many lines, or there's none: all of it shows, with no toggle
/// (the user's rule, 5 Dec 2026: a "Show all" that showed one more line). Counted as written:
/// a bullet, a step, a file, an update or a line of a paragraph is one each. Wrapping on a
/// narrow screen only adds lines, so a toggle never hides fewer than these on any screen.
pub const FOLD_AT_LEAST: usize = 4;

/// Whether what hides `lines` lines, counted as [`FOLD_AT_LEAST`] counts them, folds.
#[must_use]
pub fn folds(lines: usize) -> bool {
    lines >= FOLD_AT_LEAST
}

/// What a folded toggle says, `n` of what it hides: `7 more points`, `4 steps`; the app draws
/// the chevron after it, turned down while open, when its words are [`SHOW_LESS`].
#[must_use]
pub fn hidden_words(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// What a fold's toggle says: [`SHOW_LESS`] while `open`, else `folded`.
#[must_use]
pub fn toggle_words(open: bool, folded: String) -> String {
    if open { SHOW_LESS.to_owned() } else { folded }
}

/// The one control of a long message: "Show N more lines" while it's cut, "Show less" while
/// it's open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct More {
    /// How many lines the cut hides, code included.
    pub hidden: usize,
    /// Whether it shows all of itself, with "Show less" at its end.
    pub open: bool,
    /// While it's cut inside a code block: how many of that block's first lines show. The
    /// block is the last of [`Shown::blocks`]; its last line shown fades into the code's
    /// ground, and the control sits in the block's footer beside Copy. `None` when the cut
    /// is in its words, or it's open: the control then has a line of its own under them.
    pub code_lines: Option<usize>,
    /// Whether it folds a card's earlier updates ([`super::Landing::trail`]) rather than a
    /// long message's lines: it then says `Show 4 earlier updates`, and `hidden` counts them.
    pub updates: bool,
    /// How many steps a done card folds into one line ([`super::Landing::folds_steps`]): it
    /// then says `Show 7 steps`, and opening it shows its earlier updates too.
    pub steps: Option<usize>,
}

impl More {
    /// What the control says, the chevron the app's: `34 more lines`, `4 steps`,
    /// `5 earlier updates`, or [`SHOW_LESS`] while open.
    #[must_use]
    pub fn label(&self) -> String {
        toggle_words(
            self.open,
            match self.steps {
                Some(steps) => hidden_words(steps, "step", "steps"),
                None if self.updates => {
                    hidden_words(self.hidden, "earlier update", "earlier updates")
                }
                None => hidden_words(self.hidden, "more line", "more lines"),
            },
        )
    }

    /// What a screen reader says for it, naming whose message it is as its header does:
    /// `Show 34 more lines of Henrik Sandberg's agent's message` for `Henrik Sandberg's agent`.
    #[must_use]
    pub fn spoken(&self, whose: &str) -> String {
        let what = if self.updates || self.steps.is_some() {
            "card"
        } else {
            "message"
        };
        format!("{} of {whose}'s {what}", self.label())
    }
}

/// Which long messages the person opened or closed, by their key in the view: what isn't
/// here shows as it starts ([`super::Chat::body`]).
#[derive(Debug, Clone, Default)]
pub(super) struct Opened(HashMap<String, bool>);

impl super::Chat {
    /// A message's `blocks` as every app shows them: drawn ([`super::Chat::drawn`]), and
    /// cut when long, unless the person opened it. `key` is the message's key in the view.
    /// One that `mentions_me` starts open, so a cut never hides what concerns us; so does
    /// one opened from search or a notification ([`super::Chat::open_more`]).
    #[must_use]
    pub fn body(&self, key: &str, blocks: Vec<Block>, mentions_me: bool) -> Shown {
        let blocks = self.drawn(blocks);
        let Some((start, hidden, code_lines)) = cut(&blocks) else {
            return Shown { blocks, more: None };
        };
        let open = self.opened.0.get(key).copied().unwrap_or(mentions_me);
        if open {
            return Shown {
                blocks,
                more: Some(More {
                    hidden,
                    open,
                    code_lines: None,
                    updates: false,
                    steps: None,
                }),
            };
        }
        Shown {
            blocks: start,
            more: Some(More {
                hidden,
                open,
                code_lines,
                updates: false,
                steps: None,
            }),
        }
    }

    /// Whether the person opened what folds under the line `key`: a run of a coworker's wakes
    /// with no reply ([`super::Line::more`]).
    pub(super) fn opened(&self, key: &str) -> bool {
        self.opened.0.get(key).copied().unwrap_or(false)
    }

    /// Opens a long message, or cuts it again: its control was clicked, tapped, or Enter
    /// pressed on it. `open` is whether it was open, as its [`More`] says.
    pub fn toggle_more(&mut self, key: &str, open: bool) {
        self.opened.0.insert(key.to_owned(), !open);
    }

    /// Opens a long message: it was opened from search or a notification, which point at
    /// something in it.
    pub fn open_more(&mut self, key: &str) {
        self.opened.0.insert(key.to_owned(), true);
    }

    /// The control of a card, the card's key in the view being `key`: `None` while all its
    /// updates and steps show anyway. Its earlier updates fold away, and so do its `steps`
    /// once it's done ([`super::Landing::folds_steps`]), until the person opens them, as a
    /// long message's lines do ([`super::Chat::toggle_more`]).
    #[must_use]
    pub fn trail_more(&self, key: &str, updates: usize, steps: Option<usize>) -> Option<More> {
        // Too few to fold, all of them show ([`FOLD_AT_LEAST`]).
        let hidden = Some(updates.saturating_sub(super::UPDATES_SHOWN))
            .filter(|hidden| folds(*hidden))
            .unwrap_or_default();
        (hidden > 0 || steps.is_some()).then(|| More {
            hidden,
            open: self.opened.0.get(key).copied().unwrap_or(false),
            code_lines: None,
            updates: true,
            steps,
        })
    }
}

/// `blocks` cut to their start, when they're long: the blocks that show, how many lines are
/// hidden, and, when the cut is inside a top-level code block (the last that shows), how
/// many of its lines show. `None` when everything fits.
#[must_use]
pub fn cut(blocks: &[Block]) -> Option<(Vec<Block>, usize, Option<usize>)> {
    cut_at(blocks, PROSE_LINES)
}

/// `blocks` cut after `prose` lines of words, as [`cut`] cuts a message after
/// [`PROSE_LINES`].
#[must_use]
pub fn cut_at(blocks: &[Block], prose: usize) -> Option<(Vec<Block>, usize, Option<usize>)> {
    let mut cutter = Cutter {
        left: prose,
        hidden: 0,
        cut: false,
        code_lines: None,
    };
    let start = cutter.take(blocks, true);
    // A cut that hides too few lines is none ([`FOLD_AT_LEAST`]).
    (cutter.cut && folds(cutter.hidden)).then_some((start, cutter.hidden, cutter.code_lines))
}

/// How many lines `block` takes, as written: a paragraph's line breaks, a code block's
/// lines, a table's rows, header and all, and what a quote or list holds.
pub(super) fn lines(block: &Block) -> usize {
    match block {
        Block::Paragraph(spans) => {
            1 + spans
                .iter()
                .map(|span| span.text.matches('\n').count())
                .sum::<usize>()
        }
        Block::Code { text, .. } => text.lines().count().max(1),
        Block::Heading { .. } | Block::Rule => 1,
        Block::Table { rows, .. } => 1 + rows.len(),
        Block::Quote(inner) => inner.iter().map(lines).sum(),
        Block::List { items, .. } => items.iter().flat_map(|item| &item.blocks).map(lines).sum(),
    }
}

/// How many lines a drawn `block` takes, as written, as [`FOLD_AT_LEAST`] counts them: a
/// paragraph's line breaks, a code block's lines, a table's rows, a list's items, a card's
/// updates, and what a quote or an item holds.
#[must_use]
pub fn drawn_lines(block: &super::RichBlock) -> usize {
    use super::RichBlock;
    match block {
        RichBlock::Paragraph { spans } => {
            1 + spans
                .iter()
                .map(|span| span.text.matches('\n').count())
                .sum::<usize>()
        }
        RichBlock::Code { text, .. } => text.lines().count().max(1),
        RichBlock::Heading { .. } | RichBlock::Rule => 1,
        RichBlock::Table { rows, .. } => 1 + rows.len(),
        RichBlock::Quote { blocks } => blocks.iter().map(drawn_lines).sum(),
        RichBlock::Items { items, .. } => items
            .iter()
            .map(|item| item.blocks.iter().map(drawn_lines).sum::<usize>().max(1))
            .sum(),
        RichBlock::Trail { stubs } => stubs.len(),
    }
}

struct Cutter {
    /// Lines of words still to show.
    left: usize,
    hidden: usize,
    cut: bool,
    code_lines: Option<usize>,
}

impl Cutter {
    /// What of `blocks` shows, counting what doesn't. A code block at the `top` follows
    /// [`CODE_LINES`]; one in a quote or list counts as words, and shows whole or not at
    /// all, as only top-level blocks get a footer.
    fn take(&mut self, blocks: &[Block], top: bool) -> Vec<Block> {
        let mut shown = Vec::new();
        for block in blocks {
            let count = lines(block);
            if self.cut {
                self.hidden += count;
                continue;
            }
            match block {
                Block::Code { .. } if top => {
                    if count > CODE_LINES {
                        self.hidden += count - CODE_LINES;
                        self.code_lines = Some(CODE_LINES);
                        self.cut = true;
                    }
                    shown.push(block.clone());
                }
                Block::Paragraph(spans) if count > self.left => {
                    if self.left > 0 {
                        shown.push(Block::Paragraph(first_lines(spans, self.left)));
                    }
                    self.hidden += count - self.left;
                    self.left = 0;
                    self.cut = true;
                }
                // A table shows whole or not at all, as a code block in a quote does.
                Block::Code { .. } | Block::Table { .. } | Block::Heading { .. } | Block::Rule
                    if count > self.left =>
                {
                    self.hidden += count;
                    self.cut = true;
                }
                Block::Paragraph(_)
                | Block::Code { .. }
                | Block::Table { .. }
                | Block::Heading { .. }
                | Block::Rule => {
                    self.left -= count;
                    shown.push(block.clone());
                }
                Block::Quote(inner) => {
                    let inner = self.take(inner, false);
                    if !inner.is_empty() {
                        shown.push(Block::Quote(inner));
                    }
                }
                Block::List { start, items } => {
                    let mut kept = Vec::new();
                    for item in items {
                        let blocks = self.take(&item.blocks, false);
                        if !blocks.is_empty() {
                            kept.push(super::rich::ListItem {
                                task: item.task,
                                blocks,
                            });
                        }
                    }
                    if !kept.is_empty() {
                        shown.push(Block::List {
                            start: *start,
                            items: kept,
                        });
                    }
                }
            }
        }
        shown
    }
}

/// `spans` up to their `count`th line, without the break that ends it.
fn first_lines(spans: &[Span], count: usize) -> Vec<Span> {
    let mut left = count;
    let mut shown = Vec::new();
    for span in spans {
        let mut text = String::new();
        for (at, line) in span.text.split('\n').enumerate() {
            if at > 0 {
                left -= 1;
                if left == 0 {
                    break;
                }
                text.push('\n');
            }
            text.push_str(line);
        }
        if !text.is_empty() {
            shown.push(Span {
                text,
                ..span.clone()
            });
        }
        if left == 0 {
            break;
        }
    }
    shown
}
