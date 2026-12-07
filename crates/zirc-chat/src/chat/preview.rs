//! The last thing said in a conversation, as every app's lists show it under the title,
//! as Discord does: `You: quick sync?`, `bob: yeah exactly`, `bob: 2 images`.

use std::collections::HashMap;

use chrono::{DateTime, FixedOffset, Utc};
use zirc_proto::Event;

use super::conversation::{Entry, EntryKind, agent, is_channel};
use super::file::{Shape, shape};
use super::{Chat, fold};

/// What a list row previews: the last thing said, and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    /// One line: who said it and what, `You: quick sync?`, `bob: 1 image`; an action as it
    /// reads, `bob waves`.
    pub text: String,
    /// When it was said.
    pub at: DateTime<Utc>,
}

impl Chat {
    /// What the list previews of the conversation called `name`: its last message, action,
    /// notice, file or agent event, by whoever said it, sent or received, in a direct message
    /// too. Our own read `You: …` where others speak too; anyone else's by the name their
    /// rows head them with ([`Chat::speaker`]). In a one-to-one conversation neither side is
    /// named: not the person or agent it's with, whom its title names already, `lunch at
    /// noon?`, as a narrow row has no room for both, nor us, whose words are the text alone
    /// (the user's choice, 6 Dec 2026: a row previews the newest message either way). An
    /// action keeps its name, as it reads as a sentence. Files by how many, `1 image`, `2 files`; an agent's event by
    /// its headline. `None` before anything's said.
    #[must_use]
    pub fn preview(&self, name: &str) -> Option<Preview> {
        self.preview_of(name, false)
    }

    /// What the list previews of the conversation called `name` when nothing in it is worth
    /// its row ([`super::Conversation::notable`]): its newest line of any level, which its
    /// row says quietly, never bold (the design review, 1 Dec 2026: "john-desk pushed to
    /// main-fix"). `None` when something is, or nothing's said.
    #[must_use]
    pub fn quiet_preview(&self, name: &str) -> Option<Preview> {
        if self.preview(name).is_some() {
            return None;
        }
        self.preview_of(name, true)
    }

    /// [`Chat::preview`], of a line of any level when `any_level`.
    fn preview_of(&self, name: &str, any_level: bool) -> Option<Preview> {
        let conversation = self.conversation(name)?;
        let entries = &conversation.entries;
        let at = entries.iter().rposition(|entry| {
            conversation.lists(entry)
                || any_level && entry.is_shown_in_list() && conversation.shows(entry)
        })?;
        let entry = &entries[at];
        let mine = fold(&entry.from) == fold(&self.me);
        let who = if mine {
            "You".to_owned()
        } else {
            self.speaker(entry).name
        };
        let line = |text: &str| self.first_line(text);
        // Neither side of a one-to-one conversation is named: its title names who it's with,
        // as an agent's own conversation names it, and what's left is ours. A machine's own
        // conversation holds its agents', so each is named.
        let theirs = !is_channel(name)
            && match agent(name) {
                Some((nick, _)) => mine || fold(&entry.from) == fold(nick),
                None => self.machine(name).is_none() && (mine || fold(&entry.from) == fold(name)),
            };
        let named = |what: String| {
            if theirs {
                what
            } else {
                format!("{who}: {what}")
            }
        };
        // What someone did, as the conversation says it after their name: `is taking …`.
        let acted = |what: String| {
            if theirs {
                what
            } else {
                format!("{who} {what}")
            }
        };
        let text = match &entry.kind {
            EntryKind::Message(text) | EntryKind::Notice(text) => named(line(text)),
            EntryKind::Action(text) => format!("{who} {}", line(text)),
            EntryKind::Zirc(message) => match &message.event {
                Event::File(_) => named(files(&entries[..=at])),
                // As the conversation draws it ([`super::view::event_parts`]): a status line
                // by what it does, `is taking Rotate the certificates`, never its wire words,
                // `taking: …`; any other post by its words.
                Event::Text { body } => {
                    let parts = self.with_names(|names| {
                        super::view::event_parts(
                            &entry.from,
                            entry.owner.as_deref(),
                            message,
                            entry.time,
                            names,
                        )
                    });
                    if parts.verb.is_empty() {
                        named(line(body))
                    } else if parts.icon == super::Icon::Taking && Self::is_agents_room(name) {
                        // The agents' room says a start in its own words, which its row
                        // quotes: `replay-index: Started Rotate the certificates`.
                        let started = super::agents_room::STARTED;
                        let task = line(&parts.details);
                        let task = super::agents_room::task_said(&who, &task);
                        named(format!("{started} {task}").trim_end().to_owned())
                    } else {
                        acted(format!("{} {}", parts.verb, line(&parts.details)))
                    }
                }
                // A desk taken or left as the conversation says it ([`Chat::seat_words`]), never
                // its wire words with a session's id and the coworker's nick (the design review, 1
                // Dec 2026: `cc-cd8470 sat at oncall's desk in …`).
                event if let Some(change) = zirc_proto::desk::SeatChange::of(event) => {
                    self.seat_words(&change)
                }
                // A vacant role's answer by its card's heading, whatever its plain words.
                event if let Some(vacant) = zirc_proto::desk::Vacant::of(event) => {
                    named(vacant.title())
                }
                // A request that waits on the person as its line in the conversation says it
                // ([`Chat::line_question`]) and Activity names it: `asked you: Revoke …?`;
                // once it doesn't, by its words, its person named as they show, as its card does.
                event if let Some(request) = zirc_proto::request::Request::of(event) => {
                    let utc = FixedOffset::east_opt(0).unwrap_or_else(|| unreachable!());
                    let question = self.line_question(&request, entry.time, utc);
                    if question.asked.is_some() {
                        acted(format!(
                            "{}: {}",
                            super::activity::asked(),
                            line(&question.question)
                        ))
                    } else {
                        named(line(&self.request_named(request).text()))
                    }
                }
                // An integration's post as its row says it, without the session it's addressed
                // to: `CI: build 14991's Apple apps failed …`, never `CI: cc-3: …` (the design
                // review, 5 Dec 2026).
                _ if let Some(landing) = super::view::landing(entry, message, false) => {
                    named(line(landing.said()))
                }
                event => named(super::describe::describe(event).headline),
            },
            _ => return None,
        };
        Some(Preview {
            text,
            at: entry.time,
        })
    }

    /// `text`'s first line as Activity's excerpt reads ([`Chat::shown_text`]): Markdown's
    /// marks and IRC's codes gone, each mention by the name it shows as. What a preview and a
    /// session's last words say.
    pub(super) fn first_line(&self, text: &str) -> String {
        self.shown_text(text)
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or_default()
            .to_owned()
    }

    /// What every agent session last wrote, in any room or conversation the person can read,
    /// and when, by its machine's nick folded and its id: its newest text a conversation
    /// lists. Never an event, such as a push or a working set (the user's choice, 29 Nov
    /// 2026), nor a status line, `taking: …`, `done: …`, which `zirc intend` and its landing
    /// say for it, its task its title already. The sessions' second lines, in one pass over
    /// what's been said, as asking for each desk's would be a pass each ([`Chat::tasks`]).
    pub(super) fn last_words(&self) -> HashMap<(String, String), (DateTime<Utc>, &str)> {
        let mut words: HashMap<(String, String), (DateTime<Utc>, &str)> = HashMap::new();
        for conversation in &self.conversations {
            for entry in &conversation.entries {
                let EntryKind::Zirc(message) = &entry.kind else {
                    continue;
                };
                let Event::Text { body } = &message.event else {
                    continue;
                };
                if zirc_proto::is_status(body) || !conversation.lists(entry) {
                    continue;
                }
                let key = (fold(&entry.from), message.session.clone());
                if words.get(&key).is_none_or(|(at, _)| *at <= entry.time) {
                    words.insert(key, (entry.time, body.as_str()));
                }
            }
        }
        words
    }

    /// The previews of the conversations called `names`: the newest of them, as a row
    /// holding several, a person and their agents', previews.
    #[must_use]
    pub fn newest_preview<'a>(&self, names: impl IntoIterator<Item = &'a str>) -> Option<Preview> {
        names
            .into_iter()
            .filter_map(|name| self.preview(name))
            .max_by_key(|preview| preview.at)
    }
}

/// The files `entries` end with, from the last one's sender, as a preview counts them:
/// `1 image`, `3 images`, `2 files` (any that isn't an image makes them files).
fn files(entries: &[Entry]) -> String {
    let Some(last) = entries.last() else {
        return String::new();
    };
    let shapes: Vec<Shape> = entries
        .iter()
        .rev()
        .take_while(|entry| fold(&entry.from) == fold(&last.from))
        .map_while(|entry| match &entry.kind {
            EntryKind::Zirc(message) => match &message.event {
                Event::File(file) => Some(shape(file)),
                _ => None,
            },
            _ => None,
        })
        .collect();
    let images = shapes.iter().all(|shape| *shape == Shape::Image);
    match (shapes.len(), images) {
        (1, true) => "1 image".to_owned(),
        (1, false) => "1 file".to_owned(),
        (n, true) => format!("{n} images"),
        (n, false) => format!("{n} files"),
    }
}
