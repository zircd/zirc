//! How much each conversation notifies, the same in every app and in push: all new
//! messages, mentions only, or nothing, as Slack and Discord ask it, and muted for a while
//! or until turned back on. Direct messages are meant for the person, so at Mentions they
//! notify as a mention does. The apps keep the settings per organisation (zirc-chat's
//! `Chat::notify_settings`), and a phone tells its office's pusher its own.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::names::fold;

/// How much a conversation notifies.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
#[ts(rename = "NotifyLevel", rename_all = "lowercase")]
pub enum Level {
    /// Every new message: what Watch was.
    All,
    /// Messages that mention the person, and in a direct message every message. The default.
    #[default]
    Mentions,
    /// Nothing but what mentions the person in a channel, which counts in the badge too.
    Nothing,
}

impl Level {
    /// Every level, in the order a menu offers them.
    pub const ALL: [Self; 3] = [Self::All, Self::Mentions, Self::Nothing];

    /// What a conversation's menu calls it.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All messages",
            Self::Mentions => "Mentions",
            Self::Nothing => "Nothing",
        }
    }
}

/// How long a conversation is muted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "until")]
pub enum Muted {
    /// Until this time, such as an hour or eight from when it was muted.
    Time {
        /// When it notifies again, in seconds since the Unix epoch.
        at: i64,
    },
    /// Until the person turns it back on.
    Off,
}

/// Every conversation's notification settings, as an app keeps them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotifySettings {
    /// Folded conversation name → its level, where it isn't the default.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub levels: BTreeMap<String, Level>,
    /// Folded conversation name → how long it's muted.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub muted: BTreeMap<String, Muted>,
}

impl NotifySettings {
    /// How much the conversation called `name` notifies.
    #[must_use]
    pub fn level(&self, name: &str) -> Level {
        self.levels.get(&fold(name)).copied().unwrap_or_default()
    }

    /// Whether the conversation called `name` is muted at `now`, in seconds since the Unix
    /// epoch: until a time still to come, or until turned back on.
    #[must_use]
    pub fn is_muted(&self, name: &str, now: i64) -> bool {
        match self.muted.get(&fold(name)) {
            Some(Muted::Off) => true,
            Some(Muted::Time { at }) => *at > now,
            None => false,
        }
    }

    /// Whether something someone else said in the conversation called `name` notifies at
    /// `now`, by its level and whether it's muted: `direct` for a direct message or a group,
    /// `aimed` when it names the person (or, for the pusher, answers them). A channel message
    /// aimed at them always does, even at [`Level::Nothing`] or muted, as one that names them
    /// is meant for them; a direct message keeps to its own level and mute.
    #[must_use]
    pub fn notifies(&self, name: &str, direct: bool, aimed: bool, now: i64) -> bool {
        let named = aimed && !direct;
        if self.is_muted(name, now) && !named {
            return false;
        }
        match self.level(name) {
            Level::All => true,
            Level::Mentions => direct || aimed,
            Level::Nothing => named,
        }
    }
}
