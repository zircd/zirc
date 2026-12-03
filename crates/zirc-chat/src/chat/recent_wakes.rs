//! What woke an agent session lately, each with the message that woke it, for its page: the
//! office's server reads them from the wake records zircd sends it ([`Said::Wakes`]), and the
//! message is found here, by its id, in what this app has. No wake line says it any more (the
//! user's choice, 3 Dec 2026: "a way of accessing recent wakes, and seeing the messages they
//! were woken up with").

use std::collections::HashMap;

use serde::Serialize;
use ts_rs::TS;
use zirc_proto::push::{Said, WakeSeen};

use super::{Chat, agent, fold};
use crate::presence::Why;

/// What a session's page lists of one of its wakes ([`Chat::recent_wakes`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RecentWake {
    /// When, in milliseconds since the Unix epoch.
    #[ts(type = "number")]
    pub at_ms: i64,
    /// What woke it, in a few words: `Named in a post`, `Its lines met another's`.
    pub why: String,
    /// The message that woke it, as one line, when this app has it.
    pub said: Option<String>,
    /// The conversation that message is in, to open there.
    pub opens: Option<String>,
}

/// Each session's wakes, as the office's server last said them, by its machine (folded) and
/// session.
#[derive(Debug, Default)]
pub(super) struct Heard(pub(super) HashMap<(String, String), Vec<WakeSeen>>);

/// What `why`, a wake's reason as zircd records it, says on a page.
#[must_use]
pub fn why_words(why: &str) -> &'static str {
    let why: Why =
        serde_json::from_value(serde_json::Value::String(why.to_owned())).unwrap_or(Why::Other);
    match why {
        Why::Overlap => "Its lines met another session's",
        Why::Direct => "Written to",
        Why::Mention => "Named in a post",
        Why::Paths => "Its files changed elsewhere",
        Why::Intent => "Another's plan for its files",
        Why::Topic => "A post in its topic",
        Why::Landing => "A landing in its files",
        Why::StackedOn => "A branch built on its own",
        Why::Channel | Why::Other => "News",
        Why::Decision => "A decision",
        Why::Reacted => "A reaction to what it said",
        Why::Awaited => "What it waited for",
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
    /// lately, newest first, each with its message where this app has it.
    #[must_use]
    pub fn recent_wakes(&self, name: &str) -> Vec<RecentWake> {
        let Some((machine, session)) = self.session_of_page(name) else {
            return Vec::new();
        };
        let Some(wakes) = self.kept_activity.wakes.0.get(&(fold(&machine), session)) else {
            return Vec::new();
        };
        wakes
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
                RecentWake {
                    at_ms: seen.at_ms,
                    why: why_words(&seen.wake.why).to_owned(),
                    said: found
                        .as_ref()
                        .map(|(_, entry)| super::describe::entry_text(entry)),
                    opens: found.map(|(name, _)| name),
                }
            })
            .collect()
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
