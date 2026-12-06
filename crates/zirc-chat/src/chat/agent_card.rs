//! An agent session's card, as every app opens it from the session's name or face: its full
//! title, whose agent it is, where it runs, what it's doing now and when it was last heard
//! (the design lead's STEP-SESSION-CARD spec; the user's decision that an agent's visible
//! name stays its short handle, and the full picture lives here). Every word on it comes
//! from here; apps only draw it.
//!
//! "Open session" is the one thing not decided here: the link to open a session is its
//! owner's alone, kept on their machine and served over its zircd's socket. The card says
//! whether the session is [`AgentCard::mine`]; the desktop app asks its zircd for the link
//! and draws the button only when it gets one.

use chrono::{DateTime, Utc};
use zirc_proto::Event;
use zirc_proto::session::SessionCard;

use super::conversation::{EntryKind, Kind, fold};
use super::profile::ago_short;

/// What the Message button says.
pub const MESSAGE: &str = "Message";

/// What the button that opens the session in its tool says, on the owner's desktop app.
pub const OPEN_SESSION: &str = "Open session";

/// What an agent session's card shows, top to bottom ([`super::Chat::agent_card`]).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct AgentCard {
    /// The session's id, `cc-4e21`, in mono and muted, for copying.
    pub session: String,
    /// What it's titled, leading ([`super::Chat::card_title`]), even when it holds a role:
    /// its title as given or as its tool names it, `Fix the coupon field's layout shift on
    /// phones`, at most two lines, else its task; with neither, what its row calls it,
    /// `Henrik's session`, never its handle.
    pub title: String,
    /// Whether [`Self::title`] is other than its handle. When it isn't, the title is the
    /// handle, set in mono, and the card leaves out where it runs, what it's doing and when
    /// it was heard.
    pub titled: bool,
    /// Its short handle, `checkout`, in mono, or its id when it has none.
    pub handle: String,
    /// Whose session it is, and its tool: `Henrik Sandberg's Claude Code`, `your session`
    /// ([`super::whose_tool`]). `None` when its owner isn't known.
    pub whose: Option<String>,
    /// [`Self::whose`] as it follows the handle, muted, when the card is titled: ` · Henrik
    /// Chen's Claude Code`, its separator first. Untitled, the title is the handle, and `whose`
    /// shows alone.
    pub after_handle: Option<String>,
    /// The tool it runs in, `claude-code`, for the tool's icon.
    pub tool: Option<String>,
    /// Where it runs, after the tool's icon: `Claude Code · mbp`.
    pub place: Option<String>,
    /// What it's doing now, from its latest intent or taking, marker first: `✎ about to
    /// change web/src/checkout/Coupon.tsx · 4m`, `⟶ the login bug · 12m`, or `Nothing in
    /// progress`.
    pub now: Option<String>,
    /// [`Self::now`] in parts, for apps that set its paths in mono and its age muted, drawn
    /// one after another as they are: its marker and words, `✎ about to change`, `⟶ the
    /// login bug`, or `Nothing in progress`.
    pub now_lead: Option<String>,
    /// The paths [`Self::now`] names after its lead, in mono: ` src/auth, src/login`, a
    /// space first.
    pub now_paths: Option<String>,
    /// How long ago it said so, muted, last: ` · 4m`, its separator first.
    pub now_ago: Option<String>,
    /// The task under [`Self::now`], when an intent says one: `refactor login`.
    pub task: Option<String>,
    /// When it was last heard, in a caption: `Last heard 3m ago`, or `Active now` with the
    /// here dot while [`Self::active`].
    pub heard: Option<String>,
    /// Whether it's at work right now: taking something on, or about to change something.
    pub active: bool,
    /// Whether it's the viewer's own agent: only then may the desktop app, on the machine
    /// it runs on, offer [`OPEN_SESSION`].
    pub mine: bool,
    /// What its Message button says: [`MESSAGE`], so apps hold no wording.
    pub message_label: String,
    /// Its sheet's one muted line under the title, each thing said once (the profile sheet,
    /// 3 Dec 2026): whose and its tool, its machine, its id, `your Claude Code · mattias-mbp ·
    /// cc-t1s0rt`; its id left out where it's the title already.
    pub head_line: String,
    /// Whether a watch of the session's is open, as a dot ([`super::Chat::session_presence`]):
    /// until every app draws [`AgentCard::mark`] instead, when it goes.
    pub presence: super::Presence,
    /// The mark on its picture, as its row in the office's list and its header mark it,
    /// amber while it asks the person something ([`super::Chat::session_mark`]): what apps
    /// draw there, in place of [`AgentCard::presence`]'s dot.
    pub mark: super::HeaderMark,
    /// Its picture, as every list draws the session ([`super::Chat::session_face`]): its
    /// coworker's while it sits at a desk, else its tool's mark on its colour.
    pub face: super::Face,
}

impl super::Chat {
    /// The card of the agent session `session` on the machine `nick`, at `now`: see
    /// [`AgentCard`].
    #[must_use]
    pub fn agent_card(&self, nick: &str, session: &str, now: DateTime<Utc>) -> AgentCard {
        // Its title first, its id under it: the short name its watch made up is shown nowhere
        // (the user's choice, 29 Nov 2026: "title only").
        // Its title even when it holds a role, which its row and header say instead; untitled,
        // what its row calls it.
        let title = self.card_title(nick, session);
        let handle = session.to_owned();
        let titled = self.agent_handle(session, &title).is_some();
        let whose_parts = self.whose(nick);
        let mine = whose_parts
            .as_ref()
            .is_some_and(|(owner, _)| owner.eq_ignore_ascii_case(self.me()));
        let owner = whose_parts
            .as_ref()
            .map(|(owner, _)| self.owner_name(owner));
        let tool = self.presence.tool_of(nick, session);
        let whose = owner
            .as_deref()
            .map(|owner| super::whose_tool(owner, tool.as_deref()));
        // When it was heard and whether it's online, titled or not, as its header says.
        let doing = self.doing_now(nick, session, now);
        let (heard, active) = self.heard_line(nick, session, now);
        // Whose, unless its title says so already, `Henrik's session` (the design review, 6 Dec
        // 2026: a line under the title never says it again).
        let whose_under = whose.clone().filter(|whose| !says_again(&title, whose));
        let head_line = [
            whose_under.clone(),
            whose_parts.as_ref().map(|(_, machine)| machine.clone()),
            titled.then(|| session.to_owned()),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(SEPARATOR);
        let presence = self
            .session_presence(nick, session)
            .unwrap_or(super::Presence::Gone);
        let face = self.session_face(nick, session);
        let mark = self.session_mark(nick, session);
        let registered = self.session_titles.get(session).map(|(_, card)| card);
        // One that never registered and says nothing it's doing: its title, its id and when it
        // was heard, nothing more, though its row's name titles it (`Raj's session`, never
        // `Nothing in progress`).
        if registered.is_none() && !doing.active {
            return AgentCard {
                session: session.to_owned(),
                title,
                titled,
                handle,
                whose,
                after_handle: None,
                tool: None,
                place: None,
                now: None,
                now_lead: None,
                now_paths: None,
                now_ago: None,
                task: None,
                heard: Some(heard),
                active,
                mine,
                message_label: MESSAGE.to_owned(),
                head_line,
                presence,
                mark,
                face,
            };
        }
        let tool = registered
            .and_then(|card| card.tool.clone())
            .or_else(|| self.session_tools.get(session).cloned());
        let place: Vec<String> = tool
            .as_deref()
            .map(zirc_proto::tool_name)
            .into_iter()
            .chain(whose_parts.map(|(_, machine)| machine))
            .collect();
        // Its Now line, unless it only says the title again, as a session named by its task's
        // would (the design review, 6 Dec 2026): its header leaves it out too.
        let shown = !doing.says(&title);
        let task = doing.task.clone().filter(|task| !says_again(&title, task));
        AgentCard {
            session: session.to_owned(),
            title,
            titled,
            handle,
            after_handle: whose_under
                .as_ref()
                .filter(|_| titled)
                .map(|whose| format!("{SEPARATOR}{whose}")),
            whose,
            tool,
            place: (!place.is_empty()).then(|| place.join(SEPARATOR)),
            now: shown.then(|| doing.line()),
            now_lead: shown.then(|| doing.lead.clone()),
            now_paths: doing.paths_text().filter(|_| shown),
            now_ago: doing.ago_text().filter(|_| shown),
            task,
            heard: Some(heard),
            active,
            mine,
            message_label: MESSAGE.to_owned(),
            head_line,
            presence,
            mark,
            face,
        }
    }

    /// The title `card` registers for its session, when it's newer than the one known: as
    /// its machine said it at `at`.
    pub(super) fn learn_title(&mut self, card: SessionCard, at: DateTime<Utc>) {
        let newer = self
            .session_titles
            .get(&card.session)
            .is_none_or(|(known, _)| *known <= at);
        if newer {
            self.session_titles.insert(card.session.clone(), (at, card));
        }
    }

    /// What the session is doing at `now`: its live intent, else what it's taking on, with
    /// how long ago it said so; `Nothing in progress` when neither.
    pub(super) fn doing_now(&self, nick: &str, session: &str, now: DateTime<Utc>) -> Doing {
        let seconds = u64::try_from(now.timestamp()).unwrap_or_default();
        let intent = self
            .conversations
            .iter()
            .filter(|c| c.kind == Kind::Channel)
            .find_map(|c| self.presence.intent_of(&c.name, nick, session, seconds));
        let ago = |at: DateTime<Utc>| ago_short(at, now);
        if let Some(intent) = intent {
            let said = self.said_last(nick, session, |event| matches!(event, Event::Intent { .. }));
            let glyph = super::Icon::Intent.glyph();
            let summary = super::strip_formatting(&intent.summary);
            let (lead, task) = if intent.paths.is_empty() {
                (format!("{glyph} {summary}"), None)
            } else {
                (
                    format!("{glyph} about to change"),
                    Some(summary).filter(|task| !task.is_empty()),
                )
            };
            return Doing {
                lead,
                paths: intent.paths,
                ago: said.map(ago),
                task,
                auto: intent.auto,
                active: true,
            };
        }
        if let Some((task, at)) = self.claim(nick, session) {
            return Doing {
                lead: format!("{} {task}", super::Icon::Taking.glyph()),
                paths: Vec::new(),
                ago: Some(ago(at)),
                task: None,
                auto: false,
                active: true,
            };
        }
        Doing {
            lead: "Nothing in progress".to_owned(),
            paths: Vec::new(),
            ago: None,
            task: None,
            auto: false,
            active: false,
        }
    }

    /// When the session last said anything, anywhere we are.
    pub(super) fn heard(&self, nick: &str, session: &str) -> Option<DateTime<Utc>> {
        self.said_last(nick, session, |_| true)
    }

    /// [`Chat::heard`] for every session at once, in one pass over what's held rather than
    /// one a session, for a list of them.
    pub(super) fn heard_all(&self) -> Heard {
        let mut heard = Heard::new();
        for entry in self.conversations.iter().flat_map(|c| &c.entries) {
            if let EntryKind::Zirc(message) = &entry.kind {
                let at = heard
                    .entry((fold(&entry.from), message.session.clone()))
                    .or_insert(entry.time);
                *at = (*at).max(entry.time);
            }
        }
        heard
    }

    /// When the session `session` on `nick` last said an event that's `wanted`, anywhere
    /// we are.
    fn said_last(
        &self,
        nick: &str,
        session: &str,
        wanted: impl Fn(&Event) -> bool,
    ) -> Option<DateTime<Utc>> {
        self.conversations
            .iter()
            .filter_map(|conversation| {
                conversation
                    .entries
                    .iter()
                    .rev()
                    .find_map(|entry| match &entry.kind {
                        EntryKind::Zirc(message)
                            if message.session == session
                                && entry.from.eq_ignore_ascii_case(nick)
                                && wanted(&message.event) =>
                        {
                            Some(entry.time)
                        }
                        _ => None,
                    })
            })
            .max()
    }
}

/// When each agent session was last heard, by its machine's nick, folded, and its id
/// ([`Chat::heard_all`]).
pub(super) type Heard = std::collections::HashMap<(String, String), DateTime<Utc>>;

/// Between the parts of a card's line: `Claude Code · mbp`, `checkout · Henrik Sandberg's agent`.
pub(super) const SEPARATOR: &str = " · ";

/// What a session's header says before how many files it's changing, with no task of its
/// own: `Changing 3 files` ([`Doing::headline`]).
const CHANGING: &str = "Changing";
/// One file, counted: `1 file`.
const FILE: &str = "file";
/// Files, counted: `3 files`.
const FILES: &str = "files";

/// What a session is doing, in the parts its card's Now line draws.
pub(super) struct Doing {
    /// Its marker and words: `✎ about to change`, `⟶ the login bug`.
    pub(super) lead: String,
    /// The paths after them, in mono.
    pub(super) paths: Vec<String>,
    /// How long ago it said so: `4m`.
    pub(super) ago: Option<String>,
    /// An intent's task, under the line.
    pub(super) task: Option<String>,
    /// Whether that intent is zircd's own, said from what it saw the session change.
    pub(super) auto: bool,
    /// Whether it's at work.
    pub(super) active: bool,
}

impl Doing {
    /// The line as one string: `✎ about to change
    /// src/auth · 8m`.
    pub(super) fn line(&self) -> String {
        format!(
            "{}{}{}",
            self.lead,
            self.paths_text().unwrap_or_default(),
            self.ago_text().unwrap_or_default()
        )
    }

    /// What a session's header says it's doing, in words, never paths (newcomer
    /// simplification 4, the user's choice, 5 Dec 2026): its task and how many files it's
    /// about to change, `Changing desk words · 3 files`, or `Changing 3 files` with no task of
    /// its own (zircd's, said from what it saw change, lists paths); else what it's on, `The
    /// login bug`, with no marker and no age. The paths are its Details' Files.
    pub(super) fn headline(&self) -> String {
        if !self.active {
            return self.lead.clone();
        }
        let files = zirc_proto::counted(self.paths.len(), FILE, FILES);
        if self.paths.is_empty() {
            let words = self
                .lead
                .split_once(' ')
                .map_or(self.lead.as_str(), |(_, words)| words);
            return zirc_proto::capitalised(words);
        }
        match self.task.as_deref().filter(|_| !self.auto) {
            Some(task) => format!("{}{SEPARATOR}{files}", zirc_proto::capitalised(task)),
            None => format!("{CHANGING} {files}"),
        }
    }

    /// [`Doing::headline`] under the header's title `title`, never saying its words again (the
    /// design review, 5 Dec 2026): a session named by its task says only how many files it's
    /// changing, `Changing 3 files`, and `None` with none, for the header to say when it was
    /// heard instead.
    pub(super) fn headline_under(&self, title: &str) -> Option<String> {
        let line = self.headline();
        let words = line.split(SEPARATOR).next().unwrap_or_default();
        if !says_again(title, words) {
            return Some(line);
        }
        (!self.paths.is_empty()).then(|| {
            let files = zirc_proto::counted(self.paths.len(), FILE, FILES);
            format!("{CHANGING} {files}")
        })
    }

    /// Whether the line says no more than `title` does: words that say it again
    /// ([`says_again`]), past its marker, and no paths.
    pub(super) fn says(&self, title: &str) -> bool {
        let words = self.lead.split_once(' ').map_or("", |(_, words)| words);
        self.paths.is_empty() && says_again(title, words)
    }

    /// The paths as they follow the lead: ` src/auth, src/login`.
    fn paths_text(&self) -> Option<String> {
        (!self.paths.is_empty()).then(|| format!(" {}", self.paths.join(", ")))
    }

    /// How long ago, as it follows the rest: ` · 8m`.
    fn ago_text(&self) -> Option<String> {
        self.ago.as_ref().map(|ago| format!("{SEPARATOR}{ago}"))
    }
}

/// Whether `words` say again what `title` says, or the other way round, whatever their
/// capitals: the shorter's words run whole in the longer, and are at least half of them
/// (the design review, 5 Dec 2026). `Reconnect_resumes_history on main` says `Fix
/// reconnect_resumes_history on main` again; `Fix the login form` doesn't say `Fix` again.
pub(super) fn says_again(title: &str, words: &str) -> bool {
    let split =
        |text: &str| -> Vec<String> { text.split_whitespace().map(str::to_lowercase).collect() };
    let (title, words) = (split(title), split(words));
    let (short, long) = if title.len() <= words.len() {
        (title, words)
    } else {
        (words, title)
    };
    !short.is_empty()
        && short.len() * 2 >= long.len()
        && long.windows(short.len()).any(|run| run == short.as_slice())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_line_says_its_title_again_only_in_most_of_its_words() {
        let again = super::says_again;
        assert!(again(
            "Fix reconnect_resumes_history on main",
            "Reconnect_resumes_history on main"
        ));
        assert!(again("the login page", "The login page"));
        assert!(!again("Fix", "Fix the login form"));
        assert!(!again("login", "Logging in"));
        assert!(!again("", "Active now"));
    }
}
