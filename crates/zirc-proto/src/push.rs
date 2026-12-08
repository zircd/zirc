//! What people's apps and the tenant's pusher say to each other. The pusher (the tenant
//! sidecar, nick [`PUSHER`]) decides what reaches a person's phone while its app is closed,
//! by the rules Activity lists by (zirc-chat's `push`), and sends it encrypted for the phone
//! (RFC 8291) to the endpoint zirc.dev made for it, which relays it unread.
//!
//! Each goes as a `TAGMSG` to the pusher, or from it to the person's nick, with one tag,
//! [`TAG`], whose value is a [`Said`] as JSON in base64: never kept in a history, never shown
//! to anyone else. Ergo vouches for who sent one (its `account` tag), so a phone registers
//! only for its own account, and an app says only its own person's reads.
//!
//! - A phone registers ([`Said::Register`]) on each connect and whenever how much its
//!   conversations notify changes, and the pusher answers [`Said::Registered`]; a phone
//!   unregisters ([`Said::Unregister`]) on signing out. A registration not renewed in
//!   [`EXPIRY_DAYS`] goes.
//! - Every app says what its person read ([`Said::Read`]) as it tells the server
//!   (`MARKREAD`), so a push waiting for something already read on another device isn't
//!   sent, and the phone's notification for one already sent goes.
//! - Every app says while it's in front of its person ([`Said::Front`]): meanwhile nothing is
//!   pushed to their phones, as the app in front shows it, and a direct message isn't kept
//!   as Activity, as the sidebar says it (the user's choice, 8 Dec 2026).
//!
//! A phone reaches only the server it shows, so zirc.dev registers it with the other
//! organisations on the phone ([`ME_PUSH_PATH`], [`FanOut`]): it makes each one's endpoint
//! and hands each server's pusher the registration ([`PHONES_PATH`], [`Phone`]), as the
//! user chose on 24 Nov 2026. A phone registered with one organisation then hears every other
//! on it, and leaving one, or signing out, takes it away ([`FannedOut`]).
//!
//! What zirc.dev's relay hands the phone beside the push's alert ([`PAYLOAD_KEY`],
//! [`ENDPOINT_KEY`], [`PUSH_ID_KEY`]), and what the phone says back when one arrives
//! ([`Arrived`], to its endpoint's [`ARRIVED_PATH`]), are declared here once: the relay and
//! its route read them as TypeScript, the apps' core as Rust.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The key of a push's encrypted line, base64, in what the push service hands the app.
pub const PAYLOAD_KEY: &str = "zirc";

/// The key of the id of the endpoint a push came to, which the app maps to its organisation.
pub const ENDPOINT_KEY: &str = "ep";

/// The key of a push's own random id, on a push that notifies: what the phone says arrived.
pub const PUSH_ID_KEY: &str = "pid";

/// The header on a push that notifies, from the pusher to zirc.dev's relay: when the message
/// it's for was said, in milliseconds since the epoch by the server's clock (the message's
/// `time`). The relay keeps it beside when it handed the push on and when the phone said it
/// arrived, so a push is timed from the message to the phone, the pusher's own wait and its
/// reading of the history included. A time only, never anything of what was said.
pub const SAID_AT_HEADER: &str = "Zirc-Said-At";

/// Where under its endpoint's address a phone says a push arrived, sending an [`Arrived`] there.
/// zirc.dev's route lives at this path (`app/api/push/[id]/arrived`), as Next.js routes by
/// directory.
pub const ARRIVED_PATH: &str = "/arrived";

/// A phone saying a push arrived: its id ([`PUSH_ID_KEY`]), and when, in milliseconds since
/// the epoch by the phone's clock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Arrived {
    /// The push's id.
    pub pid: String,
    /// When it arrived, by the phone's clock.
    pub at: u64,
}

/// Where a phone asks zirc.dev to register it with the other organisations on it: `PUT` a
/// [`FanOut`], answered with [`FannedOut`]; `DELETE` a [`FanOut`] whose `orgs` name each it
/// leaves, or with none, every one, as it signs out. With HTTP Basic, the account and
/// passphrase it signs in to the organisation it shows with, as the other `/api/me` reads.
pub const ME_PUSH_PATH: &str = "/api/me/push";

/// Where zirc.dev hands a server's pusher a phone it registered there (`PUT` a [`Phone`]),
/// or takes one away (`DELETE` a [`Phone`], whose keys and settings go unread): the
/// sidecar's accounts API, which only zirc.dev reaches.
pub const PHONES_PATH: &str = "/v1/push/phones";

/// The push service a phone's token is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(rename = "PushPlatform")]
pub enum Platform {
    /// Apple's (APNs).
    Ios,
    /// Google's (FCM).
    Android,
}

impl Platform {
    /// Every one, as zirc.dev's relay takes them.
    pub const ALL: [Self; 2] = [Self::Ios, Self::Android];

    /// As the wire says it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ios => "ios",
            Self::Android => "android",
        }
    }
}

/// What a phone asks zirc.dev at [`ME_PUSH_PATH`]: its push token on its platform, its keys,
/// and each other organisation on it, by its server, with how much each of its conversations
/// notifies there. The organisation it shows isn't among them: it registers there itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "PushFanOut")]
pub struct FanOut {
    /// Its push service.
    pub platform: Platform,
    /// The push token, as the platform wrote it.
    pub token: String,
    /// APNs' sandbox, for builds signed for development.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sandbox: Option<bool>,
    /// The phone's public key, base64url; empty when it's taking registrations away.
    #[serde(default)]
    pub p256dh: String,
    /// Its auth secret, base64url; empty when it's taking registrations away.
    #[serde(default)]
    pub auth: String,
    /// The organisations, by their server.
    #[serde(default)]
    pub orgs: Vec<FanOutOrg>,
}

/// One organisation of a [`FanOut`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "PushFanOutOrg")]
pub struct FanOutOrg {
    /// Its server's host, as `zirc.irc.zirc.dev`.
    pub server: String,
    /// How much each conversation there notifies on the phone: zirc-chat's `NotifySettings`.
    #[serde(default)]
    #[ts(type = "unknown")]
    pub settings: serde_json::Value,
}

/// What zirc.dev answers a [`FanOut`]: the endpoint it made on each server it registered
/// the phone with, which the phone maps to that organisation as a push comes. A server
/// the person isn't a member of, or that doesn't push, isn't among them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "PushFannedOut")]
pub struct FannedOut {
    /// The endpoints, by server.
    pub endpoints: Vec<Endpoint>,
}

/// One server's endpoint for the phone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "PushEndpoint")]
pub struct Endpoint {
    /// The server's host.
    pub server: String,
    /// The endpoint's address, as `https://zirc.dev/api/push/<id>`.
    pub endpoint: String,
}

/// A phone zirc.dev registers with a server's pusher at [`PHONES_PATH`], as the phone's own
/// [`Said::Register`] would, for the person's `account` there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "PushPhone")]
pub struct Phone {
    /// The person's account on the server.
    pub account: String,
    /// The endpoint zirc.dev made for the phone on this server.
    pub endpoint: String,
    /// The phone's public key, base64url.
    #[serde(default)]
    pub p256dh: String,
    /// Its auth secret, base64url.
    #[serde(default)]
    pub auth: String,
    /// How much each conversation notifies on the phone.
    #[serde(default)]
    #[ts(type = "unknown")]
    pub settings: serde_json::Value,
}

/// The push contract's types and constants as TypeScript, for zirc.dev's relay.
#[must_use]
pub fn typescript(config: &ts_rs::Config) -> Vec<String> {
    vec![
        Arrived::decl(config),
        Platform::decl(config),
        format!(
            "const PUSH_PLATFORMS: readonly PushPlatform[] = {:?};",
            Platform::ALL.map(Platform::as_str)
        ),
        FanOut::decl(config),
        FanOutOrg::decl(config),
        FannedOut::decl(config),
        Endpoint::decl(config),
        Phone::decl(config),
        format!("const PUSH_ME_PATH = {ME_PUSH_PATH:?};"),
        format!("const PUSH_PHONES_PATH = {PHONES_PATH:?};"),
        format!("const PUSH_PAYLOAD_KEY = {PAYLOAD_KEY:?};"),
        format!("const PUSH_ENDPOINT_KEY = {ENDPOINT_KEY:?};"),
        format!("const PUSH_ID_KEY = {PUSH_ID_KEY:?};"),
        format!("const PUSH_ARRIVED_PATH = {ARRIVED_PATH:?};"),
        format!("const PUSH_SAID_AT_HEADER = {SAID_AT_HEADER:?};"),
    ]
}

/// The nick the tenant's pusher goes by.
pub const PUSHER: &str = "zirc-pusher";

/// The tag a [`Said`] goes in.
pub const TAG: &str = "+zirc/push";

/// The tag on a pushed line saying why it was pushed ([`Why`]).
pub const WHY_TAG: &str = "+zirc/push-why";

/// The tag on a pushed reaction carrying the start of what it reacts to.
pub const QUOTE_TAG: &str = "+zirc/push-quote";

/// The most bytes of a pushed line. The push services take 4096 bytes a push (APNs' payload,
/// FCM's data), and zirc.dev's relay sends the line encrypted (RFC 8291's header and tag),
/// in base64, beside the endpoint's id and the alert shown if the phone can't read it: a
/// longer line went without what was said, as a bare "New message", or wasn't sent at all.
pub const LINE_BYTES: usize = 2600;

/// The most characters of what was said in a line shortened to fit ([`fitted`]): more than
/// a notification shows.
const FITTED_CHARS: usize = 400;

/// `body`, what a pushed line says, as fits beside the `rest` of the line, in bytes: itself
/// when it does. Otherwise how it starts: a zirc message without its event's data, which a
/// notification doesn't show, and its words cut short, or plain words cut short. The app
/// reads it whole on opening.
#[must_use]
pub fn fitted(body: &str, rest: usize) -> String {
    let room = LINE_BYTES.saturating_sub(rest);
    if body.len() <= room {
        return body.to_owned();
    }
    let start = |words: &str| -> String {
        let mut cut: String = words.chars().take(FITTED_CHARS).collect();
        if cut.len() < words.len() {
            cut.push('…');
        }
        cut
    };
    let Ok(Some(mut message)) = crate::decode(body) else {
        return start(body);
    };
    message.event = match message.event {
        crate::Event::Custom { kind, text, .. } => crate::Event::Custom {
            kind,
            data: serde_json::Value::Null,
            text: start(&text),
        },
        event => crate::Event::Text {
            body: start(&event.human_text()),
        },
    };
    crate::encode_up_to(&message, room).unwrap_or_else(|_| start(&message.event.human_text()))
}

/// How long the pusher takes an app as in front since it last said so ([`Said::Front`]):
/// two of the minutes it says it by, and some.
pub const FRONT_FOR_SECS: u64 = 150;

/// The most characters of a [`Said::Front`]'s device the pusher takes.
pub const FRONT_DEVICE_CHARS: usize = 64;

/// How long a registration lasts without being renewed, as Ergo's did.
pub const EXPIRY_DAYS: i64 = 14;

/// What an app and the pusher say to each other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "type"
)]
pub enum Said {
    /// Push to this phone, by these settings.
    Register {
        /// The endpoint zirc.dev made for the phone's push token.
        endpoint: String,
        /// The phone's public key, the uncompressed P-256 point, base64url.
        p256dh: String,
        /// Its auth secret, 16 bytes, base64url.
        auth: String,
        /// How much each conversation notifies on the phone: zirc-chat's `NotifySettings`.
        #[serde(default)]
        settings: serde_json::Value,
    },
    /// The pusher took a registration.
    Registered {
        /// Its endpoint.
        endpoint: String,
    },
    /// Stop pushing to this endpoint.
    Unregister {
        /// The endpoint.
        endpoint: String,
    },
    /// The person read a conversation up to a time.
    Read {
        /// The channel, or the other nick.
        target: String,
        /// Up to when, RFC 3339.
        at: String,
    },
    /// Whether this app is in front of its person, its window the active one or the phone's
    /// app in the foreground, and the screen in use: said as it changes, and again every
    /// minute while it is, as one that stops saying so is taken as gone after
    /// [`FRONT_FOR_SECS`]. While any app of theirs is in front, the pusher pushes nothing to
    /// their phones, and keeps no direct message as Activity.
    Front {
        /// The app saying so, by an id it made up as it started: a person's apps each say
        /// their own.
        device: String,
        /// Whether it's in front.
        front: bool,
    },
    /// An app asks for its person's Activity, on each connect: the pusher answers with the
    /// items it keeps for them, newest first, in [`Said::ActivityItems`], then
    /// [`Said::ActivityDone`].
    ActivityAsk {},
    /// Items of the person's Activity ([`ActivityItem`]): as an app asked, or as the pusher
    /// records or updates one, to every connection of the person. One with an
    /// [`ActivityItem::id`] an app has replaces it. As many as fit a line ([`activity_lines`]).
    ActivityItems {
        /// The items.
        items: Vec<ActivityItem>,
    },
    /// The end of what an [`Said::ActivityAsk`] asked for, and until when the person has seen
    /// their Activity.
    ActivityDone {
        /// Until when they've seen it, in milliseconds since the Unix epoch: an item after it
        /// is unread.
        seen_ms: i64,
    },
    /// The person saw their Activity up to a time: from an app as they open it, and from the
    /// pusher to every connection of theirs, as it keeps the latest any app said. Opening
    /// Activity reads all of it (the user's choice, 30 Nov 2026).
    ActivitySeen {
        /// Up to when, in milliseconds since the Unix epoch.
        at_ms: i64,
    },
    /// An app asks what woke `session` on the machine `machine` lately, for that agent's
    /// page: the pusher answers [`Said::Wakes`]. No wake line says it any more (the user's
    /// choice, 3 Dec 2026: "a way of accessing recent wakes, and seeing the messages they
    /// were woken up with").
    WakesAsk {
        /// The machine's nick.
        machine: String,
        /// The session.
        session: String,
    },
    /// What woke `session` on `machine` lately, newest first, at most [`WAKES_MOST`]: what
    /// each wake's record says, never a word of what was said, which the app finds by the
    /// line's id in what it has ([`crate::activity::Wake::line`]).
    Wakes {
        /// The machine's nick.
        machine: String,
        /// The session.
        session: String,
        /// Its wakes.
        wakes: Vec<WakeSeen>,
    },
}

/// One of a session's wakes, as the pusher tells an app ([`Said::Wakes`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WakeSeen {
    /// When, in milliseconds since the Unix epoch.
    pub at_ms: i64,
    /// Its record.
    pub wake: crate::activity::Wake,
}

/// The most wakes the pusher tells an app of one session ([`Said::Wakes`]), so they fit one
/// line.
pub const WAKES_MOST: usize = 10;

/// How long the pusher keeps a person's Activity, in days (the user's choice, 30 Nov 2026),
/// unless its message goes first.
pub const ACTIVITY_DAYS: i64 = 7;

/// The most items the pusher keeps for one person: the newest.
pub const ACTIVITY_MOST: usize = 500;

/// The most characters of an [`ActivityItem::text`].
pub const ACTIVITY_TEXT: usize = 280;

/// The most bytes of JSON one [`Said::ActivityItems`] takes, so its tag stays inside the
/// 4094 bytes of client tags a line may carry once in base64.
pub const ACTIVITY_LINE_BYTES: usize = 2_800;

/// `items` as the fewest [`Said::ActivityItems`] that each fit a line
/// ([`ACTIVITY_LINE_BYTES`]), in their order: the pusher sends a person's Activity in as few
/// lines as it can, as Ergo's fakelag holds back a burst. Direct messages go after the rest,
/// in lines of their own: an app from before [`ActivityKind::Direct`] can't read a line
/// with one, and so loses nothing else.
///
/// # Panics
///
/// Never: each item serializes to JSON.
#[must_use]
pub fn activity_lines(items: Vec<ActivityItem>) -> Vec<Said> {
    let (direct, rest): (Vec<_>, Vec<_>) = items
        .into_iter()
        .partition(|item| item.kind == ActivityKind::Direct);
    let mut lines = Vec::new();
    for items in [rest, direct] {
        let mut line: Vec<ActivityItem> = Vec::new();
        let mut bytes = 0;
        for item in items {
            let size = serde_json::to_vec(&item).expect("an item serializes").len() + 1;
            if !line.is_empty() && bytes + size > ACTIVITY_LINE_BYTES {
                lines.push(Said::ActivityItems {
                    items: std::mem::take(&mut line),
                });
                bytes = 0;
            }
            bytes += size;
            line.push(item);
        }
        if !line.is_empty() {
            lines.push(Said::ActivityItems { items: line });
        }
    }
    lines
}

/// `text` cut to [`ACTIVITY_TEXT`] characters, ending in `…` where it was cut.
#[must_use]
pub fn activity_text(text: &str) -> String {
    let mut chars = text.chars();
    let cut: String = chars.by_ref().take(ACTIVITY_TEXT).collect();
    if chars.next().is_some() {
        let mut cut: String = cut.chars().take(ACTIVITY_TEXT - 1).collect();
        cut.push('…');
        return cut;
    }
    cut
}

/// What an Activity item is: what's aimed at the person (the user's choice, 30 Nov 2026).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActivityKind {
    /// An agent's question to them, answered or not ([`crate::request`], or a session's own
    /// words to them alone ending in a question mark): as Waiting for you shows it.
    Question,
    /// A channel message naming them.
    Mention,
    /// A channel message answering one of theirs.
    Reply,
    /// A reaction to one of theirs, anywhere.
    Reaction,
    /// A landing of theirs, one item for all CI says of it ([`crate::ci::Data::landing`]): one
    /// from a session on a machine of theirs that failed, or one CI's line named them in.
    Landing,
    /// A direct message, or one in a group, that came while no app of theirs was in front
    /// (the user's choice, 8 Dec 2026): one item a conversation, its newest.
    Direct,
}

/// One item of a person's Activity, as the pusher keeps and says it: who, what and where,
/// with the words read from the history as it says it, never kept beside it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityItem {
    /// Its id, the same as it updates: the line's message id; `q:<request id>` for a
    /// request; `l:<landing id>` for a landing; `d:<conversation>` for a direct message.
    pub id: String,
    /// What it is.
    pub kind: ActivityKind,
    /// The conversation: the channel, or the other's nick.
    pub conversation: String,
    /// Who: who named, answered, asked or reacted; CI's nick for a landing.
    pub from: String,
    /// The message to open it at, by the server's id: theirs, or for a reaction, the
    /// person's they reacted to.
    pub msgid: String,
    /// When it happened or last changed, in milliseconds since the Unix epoch.
    pub at_ms: i64,
    /// The words, at most [`ACTIVITY_TEXT`] characters: theirs, the person's own for a
    /// reaction, the question, or what CI last said of the landing.
    pub text: String,
    /// A reaction's emoji.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emoji: Option<String>,
    /// How a question or a landing stands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<ActivityState>,
    /// A request's id, as Waiting for you has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<String>,
    /// The session that asked a question, named us or answered one of ours, on the machine
    /// [`ActivityItem::from`]: the row names it by its title; a question opens its
    /// conversation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
}

/// How an Activity item stands: a question's request, or a landing as CI last said it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActivityState {
    /// A question waiting for an answer.
    Open,
    /// A question answered yes, the yes waiting out its time.
    Held,
    /// A question answered.
    Answered,
    /// A question its session took back.
    Withdrawn,
    /// A landing still to start, or under way.
    Running,
    /// A landing that landed.
    Landed,
    /// A landing that failed, or that CI says needs a look.
    Failed,
    /// A landing stopped before it was done.
    Cancelled,
}

impl ActivityState {
    /// How a request stands, as an item says it.
    #[must_use]
    pub const fn of_request(state: &crate::request::State) -> Self {
        match state {
            crate::request::State::Open => Self::Open,
            crate::request::State::Held { .. } => Self::Held,
            crate::request::State::Answered { .. } => Self::Answered,
            crate::request::State::Withdrawn { .. } => Self::Withdrawn,
        }
    }

    /// How a landing stands, as CI said it ([`crate::ci::state_of`]).
    #[must_use]
    pub const fn of_landing(state: crate::card::State) -> Self {
        match state {
            crate::card::State::Info
            | crate::card::State::Pending
            | crate::card::State::Running => Self::Running,
            crate::card::State::Passed => Self::Landed,
            crate::card::State::Failed | crate::card::State::Warning => Self::Failed,
            crate::card::State::Cancelled => Self::Cancelled,
        }
    }
}

impl Said {
    /// What goes in [`TAG`].
    ///
    /// # Panics
    ///
    /// Never: each serializes to JSON.
    #[must_use]
    pub fn tag(&self) -> String {
        BASE64.encode(serde_json::to_vec(self).expect("a push message serializes"))
    }

    /// What a [`TAG`]'s value says, if it's well formed.
    #[must_use]
    pub fn of(tag: &str) -> Option<Self> {
        serde_json::from_slice(&BASE64.decode(tag).ok()?).ok()
    }
}

/// Why something was pushed, as [`WHY_TAG`] says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Why {
    /// A direct message to the person.
    Direct,
    /// A channel message naming them.
    Mention,
    /// An answer to one of their messages.
    Reply,
    /// A reaction to one of their messages.
    Reaction,
    /// A message in a conversation they set to notify everything.
    All,
    /// An agent's question to them, open ([`crate::request`]): it waits on their answer.
    Question,
}

impl Why {
    /// As [`WHY_TAG`] says it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Mention => "mention",
            Self::Reply => "reply",
            Self::Reaction => "reaction",
            Self::All => "all",
            Self::Question => "question",
        }
    }

    /// From [`WHY_TAG`]'s value.
    #[must_use]
    pub fn of(tag: &str) -> Option<Self> {
        [
            Self::Direct,
            Self::Mention,
            Self::Reply,
            Self::Reaction,
            Self::All,
            Self::Question,
        ]
        .into_iter()
        .find(|why| why.as_str() == tag)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_and_reads_back() {
        let said = Said::Register {
            endpoint: "https://zirc.dev/api/push/abc".into(),
            p256dh: "BP".into(),
            auth: "au".into(),
            settings: serde_json::json!({"levels": {"#api": "all"}}),
        };
        assert_eq!(Said::of(&said.tag()), Some(said));
        assert_eq!(Said::of("not base64!"), None);
        assert_eq!(Why::of(Why::Reaction.as_str()), Some(Why::Reaction));
    }

    fn item(id: &str, text: &str) -> ActivityItem {
        ActivityItem {
            id: id.into(),
            kind: ActivityKind::Question,
            conversation: "mbp".into(),
            from: "mbp".into(),
            msgid: "abc".into(),
            at_ms: 1_800_000_000_000,
            text: text.into(),
            emoji: None,
            state: Some(ActivityState::Open),
            request: Some("mbp/1".into()),
            session: Some("cc-1".into()),
        }
    }

    #[test]
    fn activity_says_and_reads_back() {
        let items = Said::ActivityItems {
            items: vec![item("q:mbp/1", "Drop the table?")],
        };
        assert_eq!(Said::of(&items.tag()), Some(items));
        let json = serde_json::to_value(Said::ActivitySeen { at_ms: 5 }).unwrap();
        assert_eq!(json, serde_json::json!({"type": "activitySeen", "atMs": 5}));
        assert_eq!(
            Said::of(&Said::ActivityAsk {}.tag()),
            Some(Said::ActivityAsk {})
        );
    }

    #[test]
    fn activity_goes_in_as_few_lines_as_fit() {
        let long = activity_text(&"é".repeat(1_000));
        assert_eq!(long.chars().count(), ACTIVITY_TEXT);
        assert!(long.ends_with('…'));
        assert_eq!(activity_text("short"), "short");
        let items: Vec<ActivityItem> = (0..20)
            .map(|n| item(&format!("q:mbp/{n}"), &long))
            .collect();
        let lines = activity_lines(items.clone());
        assert!(lines.len() > 1 && lines.len() < 20, "{}", lines.len());
        let mut back = Vec::new();
        for line in lines {
            // Inside the client tags' 4094 bytes, with the tag's name.
            assert!(
                line.tag().len() + TAG.len() + 1 < 4_094,
                "{}",
                line.tag().len()
            );
            let Said::ActivityItems { items } = line else {
                panic!("items")
            };
            back.extend(items);
        }
        assert_eq!(back, items);
        assert!(activity_lines(Vec::new()).is_empty());
    }

    #[test]
    fn its_nick_is_reserved() {
        assert!(crate::names::RESERVED_INTEGRATION_NICKS.contains(&PUSHER));
    }
}

#[cfg(test)]
mod fitted_tests {
    use super::*;

    #[test]
    fn a_line_that_fits_goes_as_it_is() {
        assert_eq!(fitted("lunch?", 200), "lunch?");
    }

    #[test]
    fn long_words_are_cut_short() {
        let cut = fitted(&"word ".repeat(1000), 200);
        assert!(cut.ends_with('…'), "{cut}");
        assert!(cut.len() + 200 <= LINE_BYTES, "{}", cut.len());
    }

    #[test]
    fn a_long_request_keeps_how_its_question_starts_and_loses_its_data() {
        let question = format!(
            "Drop the old sessions table{}?",
            ", and its index".repeat(80)
        );
        let asked = crate::request::Request::open("mbp/1", "cc-1", "alice", question, "yes", "no");
        let message = crate::Message::new("cc-1", asked.event());
        let body = crate::encode_up_to(&message, 16_384).unwrap();
        assert!(body.len() > LINE_BYTES, "{}", body.len());

        let fits = fitted(&body, 200);
        assert!(fits.len() + 200 <= LINE_BYTES, "{}", fits.len());
        let read = crate::decode(&fits).unwrap().expect("still a zirc message");
        assert_eq!(read.session, "cc-1");
        assert!(
            read.event
                .human_text()
                .contains("Drop the old sessions table"),
            "{:?}",
            read.event
        );
    }
}
