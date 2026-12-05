//! What woke an agent session lately, each with the message that woke it, for its page: the
//! office's server reads them from the wake records zircd sends it ([`Said::Wakes`]), and the
//! message is found here, by its id, in what this app has. No wake line says it any more (the
//! user's choice, 3 Dec 2026: "a way of accessing recent wakes, and seeing the messages they
//! were woken up with").

use std::collections::HashMap;

use serde::Serialize;
use ts_rs::TS;
use zirc_proto::push::{Said, WakeSeen};

use super::{Chat, Entry, agent, fold};
use crate::presence::Why;

/// What a session's page lists of one of its wakes ([`Chat::recent_wakes`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RecentWake {
    /// When, in milliseconds since the Unix epoch.
    #[ts(type = "number")]
    pub at_ms: i64,
    /// When, as a list from several days says it ([`super::profile::list_when`]): `14:05`
    /// today, `Mon 14:05` this week, `3 Nov` before.
    pub when: String,
    /// Why it woke, in words a person reads: `You wrote to it`, `Mentioned in #ops`, `Its
    /// lines met another session's`.
    pub why: String,
    /// `when` and `why` as one line, as a phone's sheet heads the wake: `14:05 · Mentioned in
    /// #ops`. A wide page that keeps the time in a column of its own reads the two apart.
    pub head: String,
    /// The message that woke it, when this app has it: who said it as their messages' heads
    /// name them, then its first line, less the session's own address it starts with
    /// (`Rajesh Iyer: which port?`).
    pub said: Option<String>,
    /// The conversation that message is in, to open there.
    pub opens: Option<String>,
}

/// The heading over an agent's recent wakes on its page (newcomer simplification 3, the
/// user's choice, 5 Dec 2026: it says why, once each row does).
pub const RECENT_WAKES: &str = "Why it woke";

/// An agent's recent wakes as its page lists them ([`Chat::recent_wakes`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RecentWakes {
    /// The section's heading: [`RECENT_WAKES`].
    pub heading: String,
    /// The wakes, newest first.
    pub wakes: Vec<RecentWake>,
    /// The first-wake note, over the wakes, while our person hasn't seen it and the page
    /// is one of their own agents' ([`Chat::first_wake_note`]): what a wake is, with Got it.
    pub note: Option<super::woke::Callout>,
}

/// Each session's wakes, as the office's server last said them, by its machine (folded) and
/// session.
#[derive(Debug, Default)]
pub(super) struct Heard(pub(super) HashMap<(String, String), Vec<WakeSeen>>);

/// What woke a session, as zircd records it ([`Why`]); `Other` for what this app doesn't know.
fn why_of(why: &str) -> Why {
    serde_json::from_value(serde_json::Value::String(why.to_owned())).unwrap_or(Why::Other)
}

/// What `why`, a wake's reason as zircd records it, says on a page when nothing more is known
/// of the message that woke it: who wrote, or where.
#[must_use]
pub fn why_words(why: &str) -> &'static str {
    match why_of(why) {
        Why::Overlap => "Its lines met another session's",
        Why::Direct => "A message to it",
        Why::Mention => "Mentioned in a post",
        Why::Paths => "Its files changed elsewhere",
        Why::Intent => "Another's plan for its files",
        Why::Topic => "A post in its topic",
        Why::Landing => "A landing in its files",
        Why::StackedOn => "A branch built on its own",
        Why::Channel | Why::Other => "News",
        Why::Decision => "A decision",
        Why::Reacted => "A reaction to what it said",
        Why::Awaited => "What it waited for came",
        Why::BranchLanded => "A branch it follows landed",
        Why::StateChanged => "How something it waits on stands",
        Why::ReactionAwaited => "The reaction it waited for",
        Why::DefaultMoved => "Landings since its work was built",
    }
}

impl Chat {
    /// The line asking the office's server what woke the agent session of the conversation
    /// `name` lately, a session's or a coworker's, its holder's: when it has one.
    #[must_use]
    pub fn ask_recent_wakes(&self, name: &str) -> Option<zirc_line::Line> {
        let (machine, session) = self.session_of_page(name)?;
        Some(super::activity::to_pusher(&Said::WakesAsk {
            machine,
            session,
        }))
    }

    /// What the office's server said woke the agent session of the conversation `name`
    /// lately, newest first, each with its message where this app has it, times on a clock
    /// `offset` from UTC.
    #[must_use]
    pub fn recent_wakes(&self, name: &str, offset: chrono::FixedOffset) -> RecentWakes {
        // A list that may reach back days, worded as every such list is (the user's choice,
        // 17 Nov 2026).
        let now = (self.clock)().with_timezone(&offset).naive_local();
        let page = self.session_of_page(name);
        let session = page.clone().unwrap_or_default().1;
        let wakes = page
            .and_then(|(machine, session)| {
                self.kept_activity.wakes.0.get(&(fold(&machine), session))
            })
            .map(Vec::as_slice)
            .unwrap_or_default();
        let wakes: Vec<RecentWake> = wakes
            .iter()
            .map(|seen| {
                let found = seen.wake.line.as_deref().and_then(|id| {
                    self.conversations.iter().find_map(|conversation| {
                        conversation
                            .entries
                            .iter()
                            .find(|entry| entry.id.as_deref() == Some(id))
                            .map(|entry| (conversation.name.clone(), entry))
                    })
                });
                let at = chrono::DateTime::from_timestamp_millis(seen.at_ms)
                    .unwrap_or_default()
                    .with_timezone(&offset)
                    .naive_local();
                let when = super::profile::list_when(at, now);
                let why = self.why_woke(&seen.wake.why, found.as_ref());
                RecentWake {
                    at_ms: seen.at_ms,
                    head: format!("{when}{}{why}", super::office_row::SEPARATOR),
                    when,
                    why,
                    said: found
                        .as_ref()
                        .and_then(|(_, entry)| self.wake_said(entry, &session)),
                    opens: found.map(|(name, _)| name),
                }
            })
            .collect();
        let note = wakes.first().and_then(|first| {
            let (machine, session) = self.session_of_page(name)?;
            self.first_wake_note(&machine, &session, &first.why)
        });
        RecentWakes {
            heading: RECENT_WAKES.to_owned(),
            wakes,
            note,
        }
    }

    /// Why a session woke, `why` as zircd records it, in words a person reads, with who wrote
    /// or where when this app has the message, `found` in its conversation (newcomer
    /// simplification 3, the user's choice, 5 Dec 2026): `You wrote to it`, `Rajesh Iyer
    /// wrote to it`, `Mentioned in #ops`; else as [`why_words`] says it.
    fn why_woke(&self, why: &str, found: Option<&(String, &Entry)>) -> String {
        match (why_of(why), found) {
            (Why::Direct, Some((_, entry))) if fold(&entry.from) == fold(self.me()) => {
                "You wrote to it".to_owned()
            }
            (Why::Direct, Some((_, entry))) => {
                format!("{} wrote to it", self.speaker(entry).name)
            }
            (Why::Mention, Some((conversation, _))) if conversation.starts_with('#') => {
                format!("Mentioned in {conversation}")
            }
            _ => why_words(why).to_owned(),
        }
    }

    /// The message `entry` as a recent wake of `session` says it: who said it
    /// and their words, as a reply quotes them ([`super::conversation::quote_of`]), less the
    /// session's own address it starts with, as its page is that session's
    /// (`Rajesh Iyer: which port?`, never `<raj> mbp/cc-1: which port?`).
    fn wake_said(&self, entry: &Entry, session: &str) -> Option<String> {
        let unaddressed = |text: &str| {
            let words = super::rich::addressed(text)
                .filter(|(to, _)| *to == session)
                .map_or(text, |(_, rest)| rest);
            self.shown_text(words)
        };
        let quote = self.quote_of(entry, &unaddressed)?;
        Some(format!("{}: {}", quote.name, quote.text))
    }

    /// Keeps what the office's server said woke `session` on `machine`.
    pub(super) fn recent_wakes_said(
        &mut self,
        machine: &str,
        session: String,
        wakes: Vec<WakeSeen>,
    ) {
        self.kept_activity
            .wakes
            .0
            .insert((fold(machine), session), wakes);
    }

    /// How many of the wakes the office's server said of the agent session of the conversation
    /// `name` came today, on a clock `offset` from UTC: the same records its page's
    /// [`Chat::recent_wakes`] lists, so its day's count and that list agree (design review,
    /// 3 Dec 2026). `None` before the server has said any.
    pub(super) fn wakes_today(
        &self,
        name: &str,
        offset: chrono::FixedOffset,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Option<u32> {
        let (machine, session) = self.session_of_page(name)?;
        let wakes = self.kept_activity.wakes.0.get(&(fold(&machine), session))?;
        let today = now.with_timezone(&offset).date_naive();
        let count = wakes
            .iter()
            .filter_map(|seen| chrono::DateTime::from_timestamp_millis(seen.at_ms))
            .filter(|at| at.with_timezone(&offset).date_naive() == today)
            .count();
        Some(u32::try_from(count).unwrap_or(u32::MAX))
    }

    /// The machine and session of the conversation `name`: an agent session's own, or the
    /// session holding a coworker's desk.
    fn session_of_page(&self, name: &str) -> Option<(String, String)> {
        if let Some((nick, session)) = agent(name) {
            return Some((nick.to_owned(), session.to_owned()));
        }
        let holder = self.role_seat(name)?.holder?;
        Some((holder.machine, holder.session.session))
    }
}
