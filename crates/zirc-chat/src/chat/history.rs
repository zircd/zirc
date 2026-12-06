//! Asking the server for history, and taking it in.

use super::{
    Ask, Chat, DateTime, EntryKind, Event, Gap, Kind, Line, Page, Utc, fold, is_channel, is_service,
};

/// How long before the newest message held a catch-up asks from, so that message, and any
/// said in the same instant, comes back with what's new: a page that has one held already
/// is known to have met what's held.
const CATCH_UP_OVERLAP: chrono::Duration = chrono::Duration::seconds(1);

/// How far back the conversations with history are asked for on connecting
/// (`CHATHISTORY TARGETS`), and so how far back a live agent session is looked for.
pub(super) const TARGETS_SPAN: chrono::Duration = chrono::Duration::days(30);

/// The most messages a server gives for one `CHATHISTORY` request: Ergo's
/// `chathistory-maxmessages`, its default. A page looking for live agent sessions asks for
/// this many, as zirc-core's reads of a range do (`zirc_core::history::PAGE`).
pub const CHATHISTORY_MOST: usize = 1000;

/// How many such pages each machine's history is looked through, at most.
const CHATHISTORY_MOSTS: usize = 5;

impl Chat {
    pub(super) fn next_batch(&mut self) -> String {
        self.sent_batches += 1;
        format!("{}{}", self.options.batch_prefix, self.sent_batches)
    }

    /// Asks for what's been said in `target` since the newest message we have of it, or
    /// for its latest history when we have none. The first page is [`Options::history`]
    /// messages, newest first; while one comes back full, the page before it follows, as
    /// many as a server gives at once ([`CHATHISTORY_MOST`]): one round trip, not five.
    ///
    /// Since its time, a little before ([`CATCH_UP_OVERLAP`]), not its id: a server answers
    /// an id it no longer has (the message trimmed, past what it keeps, its history lost)
    /// with nothing, as it does when nothing was said, and what was said since would never
    /// show. From a time it answers whatever it has, and what's held already is known by
    /// its id.
    pub(super) fn catch_up(&mut self, target: &str) -> Line {
        // A machine's history holds what was said with each of its agents too.
        let newest = self
            .conversations
            .iter()
            .filter(|c| super::target(&c.name).eq_ignore_ascii_case(target))
            .filter_map(|c| c.entries.iter().rev().find(|entry| entry.id.is_some()))
            .max_by_key(|entry| entry.time)
            .and_then(|entry| Some((entry.id.clone()?, entry.time)));
        let Some((newest, said)) = newest else {
            return self.latest(target);
        };
        let line = Line::new(
            "CHATHISTORY",
            [
                "LATEST",
                target,
                &format!("timestamp={}", super::stamp(said - CATCH_UP_OVERLAP)),
                &self.options.history.to_string(),
            ],
        );
        let count = self.options.history;
        self.gaps.insert(
            fold(target),
            Gap {
                since: Some(newest),
                count,
                fetched: 0,
                ask: Ask::Catch,
            },
        );
        line
    }

    /// A page filling a gap ended: ask for the one before it, unless the gap's closed or
    /// it's been filled with as much as a conversation keeps.
    pub(super) fn filled(&mut self, page: Page) -> Option<Line> {
        let folded = fold(&page.target);
        let gap = self.gaps.get(&folded)?;
        // A page with fewer than asked for is the last there is.
        let full = page.count >= gap.count;
        let (since, fetched, ask) = (gap.since.is_some(), gap.fetched, gap.ask.clone());
        match ask {
            Ask::Around(id) => {
                self.gaps.remove(&folded);
                self.around(&page, &id);
                return None;
            }
            Ask::Newer => {
                self.gaps.remove(&folded);
                // A short page reached what's newest; one with a message held met it.
                let closed = page.known || !full;
                self.set_hole(&page.target, page.newest.as_deref().filter(|_| !closed));
                return None;
            }
            Ask::Agents => {
                self.gaps.remove(&folded);
                if !full {
                    self.began(&page.target);
                }
                return self.seek_agents(&page.target);
            }
            Ask::Catch | Ask::Older => {}
        }
        // A short page of the newest or of older history: there's none before it.
        if !since && !full {
            self.began(&page.target);
        }
        if ask == Ask::Older {
            self.gaps.remove(&folded);
            return None;
        }
        // What was said while we were away is filled in to what's held. A fresh
        // conversation's goes on only while it's shown and there's too little to read: the
        // others' first pages are all their rows need, and each fills as it's shown
        // ([`Chat::fill_screen`]), so a room of machines' events, which fold away, isn't
        // paged through to as much as it keeps on every connection, shown or not.
        let wanted = since || self.wants_screenful(&page.target);
        let room = self
            .options
            .max_entries
            .saturating_sub(fetched + page.count);
        let more = wanted && full && !page.reached && room > 0;
        let Some(oldest) = page.oldest.clone().filter(|_| more) else {
            self.gaps.remove(&folded);
            self.loaded.insert(folded, page.oldest.filter(|_| !since));
            return self.seek_agents(&page.target);
        };
        let count = self.page_most().min(room);
        let gap = self.gaps.get_mut(&folded)?;
        gap.fetched += page.count;
        gap.count = count;
        Some(page_line("BEFORE", &page.target, &oldest, count))
    }

    /// Whether `target` is shown with too little of what people said to read, short of a
    /// screenful ([`Options::screenful`]), and may have more.
    fn wants_screenful(&self, target: &str) -> bool {
        let shown = self.selected();
        shown.kind != Kind::Server
            && super::target(&shown.name).eq_ignore_ascii_case(target)
            && !shown.beginning
            && self.shown(target) < self.options.screenful
    }

    /// Asks for the history before what the conversation at `at` holds, as it's shown, when
    /// it holds too little of what people said to read ([`Chat::wants_screenful`]): once
    /// its newest history is in on this connection, as many as a server gives at once
    /// ([`CHATHISTORY_MOST`]), page after page while it's shown and still too little.
    pub(super) fn fill_screen(&mut self, at: usize) -> Option<Line> {
        let conversation = self.conversations.get(at)?;
        if conversation.kind == Kind::Server || !self.has_older(&conversation.name) {
            return None;
        }
        let target = super::target(&conversation.name).to_owned();
        let folded = fold(&target);
        let reached = self.loaded.get(&folded)?.clone();
        if self.gaps.contains_key(&folded) || !self.wants_screenful(&target) {
            return None;
        }
        // From the oldest its pages reached, else the oldest held, from before.
        let oldest = reached.or_else(|| Some(self.oldest_held(&target)?.0))?;
        let held = self
            .conversations
            .iter()
            .filter(|c| super::target(&c.name).eq_ignore_ascii_case(&target))
            .map(|c| c.entries.len())
            .sum::<usize>();
        let count = self
            .page_most()
            .min(self.options.max_entries.saturating_sub(held));
        if count == 0 {
            return None;
        }
        self.gaps.insert(
            folded,
            Gap {
                since: None,
                count,
                fetched: held,
                ask: Ask::Catch,
            },
        );
        Some(page_line("BEFORE", &target, &oldest, count))
    }

    /// Asks for an older page of our machine `nick`'s history while it lists a live agent
    /// session that nothing loaded is with: after starting again, one that answered us long
    /// ago, further back than the latest page (the user's choice, 23 Nov 2026). It stops at
    /// the start of the history, at [`TARGETS_SPAN`] back, or after [`CHATHISTORY_MOSTS`] pages.
    pub(super) fn seek_agents(&mut self, nick: &str) -> Option<Line> {
        let folded = fold(nick);
        if !self.link.as_ref().is_some_and(|link| link.chathistory)
            || !self.ours(nick)
            || self.gaps.contains_key(&folded)
            || self.sought.get(&folded).copied().unwrap_or_default() >= CHATHISTORY_MOSTS
        {
            return None;
        }
        let missing = self
            .live_sessions(|machine| machine.eq_ignore_ascii_case(nick))
            .iter()
            .any(|name| self.position(name).is_none());
        if !missing {
            return None;
        }
        // From the oldest message held of it, once its history has started coming.
        let began = self
            .conversations
            .iter()
            .any(|c| c.beginning && super::target(&c.name).eq_ignore_ascii_case(nick));
        if began {
            return None;
        }
        let (oldest, at) = self.oldest_held(nick)?;
        if (self.clock)() - at > TARGETS_SPAN {
            return None;
        }
        *self.sought.entry(folded).or_default() += 1;
        let count = self.page_most();
        Some(self.ask_page("BEFORE", nick, &oldest, count, Ask::Agents))
    }

    /// The most messages to ask for in one page: [`CHATHISTORY_MOST`], or fewer when the
    /// server says it gives fewer, so a page it fills is never taken for the last.
    fn page_most(&self) -> usize {
        self.history_most
            .map_or(CHATHISTORY_MOST, |most| most.min(CHATHISTORY_MOST))
    }

    /// The oldest message with a server id held of `target`'s history, and when it was said:
    /// a machine's holds what was said with each of its agents too.
    fn oldest_held(&self, target: &str) -> Option<(String, DateTime<Utc>)> {
        self.conversations
            .iter()
            .filter(|c| super::target(&c.name).eq_ignore_ascii_case(target))
            .filter_map(|c| c.entries.iter().find(|entry| entry.id.is_some()))
            .min_by_key(|entry| entry.time)
            .and_then(|entry| Some((entry.id.clone()?, entry.time)))
    }

    /// Asks for one page of `target`'s history, `count` messages `verb` (`BEFORE`, `AFTER`,
    /// `AROUND`) the message whose server id is `id`, for `ask`: its gap stays open until
    /// the page is in ([`Chat::filled`]).
    pub(super) fn ask_page(
        &mut self,
        verb: &str,
        target: &str,
        id: &str,
        count: usize,
        ask: Ask,
    ) -> Line {
        self.gaps.insert(
            fold(target),
            Gap {
                since: None,
                count,
                fetched: 0,
                ask,
            },
        );
        page_line(verb, target, id, count)
    }

    /// Asks for the page of history before the oldest message the conversation called `name`
    /// holds, as the person scrolls to the top of what's loaded: `None` while a page of it
    /// is on its way, once it goes back to the start ([`super::Conversation::beginning`]) or
    /// holds as much as a conversation keeps, or without the server's history.
    pub fn older(&mut self, name: &str) -> Option<Line> {
        if !self.has_older(name) {
            return None;
        }
        let target = super::target(&self.conversation(name)?.name).to_owned();
        if self.gaps.contains_key(&fold(&target)) {
            return None;
        }
        let (oldest, _) = self.oldest_held(&target)?;
        let count = self.options.history;
        Some(self.ask_page("BEFORE", &target, &oldest, count, Ask::Older))
    }

    /// Whether a page of the history of the conversation called `name` is on its way: what
    /// it holds may not be all there is to show yet.
    #[must_use]
    pub fn history_coming(&self, name: &str) -> bool {
        self.gaps.contains_key(&fold(super::target(name)))
    }

    /// Whether the conversation called `name` may have older history than it holds, which
    /// [`Chat::older`] asks for: until a page comes back short, short of as much as a
    /// conversation keeps, with the server's history.
    #[must_use]
    pub fn has_older(&self, name: &str) -> bool {
        self.link.as_ref().is_some_and(|link| link.chathistory)
            && self.conversation(name).is_some_and(|conversation| {
                !conversation.beginning && conversation.entries.len() < self.options.max_entries
            })
    }

    /// Whether a batch of history is still coming in: its lines are in their conversations as
    /// they arrive, so an app that draws once the batch is in draws a page as one.
    #[must_use]
    pub fn receiving_history(&self) -> bool {
        !self.history.is_empty()
    }

    /// No conversation's history goes back further than what it holds, so none asks for
    /// older: a showcase's, whose lines are all there are, with no server to answer.
    pub fn all_began(&mut self) {
        for conversation in &mut self.conversations {
            conversation.beginning = true;
        }
    }

    /// `target`'s history goes back no further than what its conversations hold.
    fn began(&mut self, target: &str) {
        for conversation in &mut self.conversations {
            if super::target(&conversation.name).eq_ignore_ascii_case(target) {
                conversation.beginning = true;
            }
        }
    }

    /// Asks for the latest history of `target`, and, while it's shown, the pages before it
    /// while too little of it is what people said ([`Options::screenful`]).
    pub(super) fn latest(&mut self, target: &str) -> Line {
        let count = self.options.history;
        self.gaps.insert(
            fold(target),
            Gap {
                since: None,
                count,
                fetched: 0,
                ask: Ask::Catch,
            },
        );
        Line::new("CHATHISTORY", ["LATEST", target, "*", &count.to_string()])
    }

    /// How much of what's kept of `target`'s conversations is what people said: messages,
    /// actions, notices, and agents' posts and files, not machines' events or joins.
    pub(super) fn shown(&self, target: &str) -> usize {
        self.conversations
            .iter()
            .filter(|c| super::target(&c.name).eq_ignore_ascii_case(target))
            .flat_map(|c| &c.entries)
            .filter(|entry| match &entry.kind {
                EntryKind::Message(_) | EntryKind::Action(_) | EntryKind::Notice(_) => true,
                EntryKind::Zirc(message) => {
                    matches!(message.event, Event::Text { .. } | Event::File(_))
                }
                _ => false,
            })
            .count()
    }

    /// Batches of history, and the conversations that have some.
    pub(super) fn batch(&mut self, line: &Line) -> Vec<Line> {
        let param = |i: usize| line.params.get(i).map_or("", String::as_str);
        match line.command.as_str() {
            "BATCH" => {
                let reference = param(0);
                if let Some(reference) = reference.strip_prefix('+') {
                    match param(1) {
                        "chathistory" => {
                            self.history.insert(reference.to_owned());
                            if let Some(gap) = self.gaps.get(&fold(param(2))) {
                                self.filling.insert(
                                    reference.to_owned(),
                                    Page {
                                        target: param(2).to_owned(),
                                        since: gap.since.clone(),
                                        count: 0,
                                        oldest: None,
                                        reached: false,
                                        newest: None,
                                        known: false,
                                    },
                                );
                            }
                        }
                        "draft/chathistory-targets" => {
                            self.targets.insert(reference.to_owned());
                        }
                        _ => {}
                    }
                } else if let Some(reference) = reference.strip_prefix('-') {
                    self.history.remove(reference);
                    self.targets.remove(reference);
                    if let Some(page) = self.filling.remove(reference) {
                        let target = page.target.clone();
                        // Once the history asked for is in, a message looked for may be too.
                        return self
                            .filled(page)
                            .or_else(|| self.seek(&target))
                            .into_iter()
                            .collect();
                    }
                }
                Vec::new()
            }
            "CHATHISTORY" if param(0) == "TARGETS" => {
                let target = param(1);
                // When something was last said there, for the list's order.
                if let Ok(at) = DateTime::parse_from_rfc3339(param(2))
                    && !target.is_empty()
                {
                    self.said_at(target, at.with_timezone(&Utc));
                }
                if is_channel(target) || target.is_empty() || is_service(target) {
                    return Vec::new();
                }
                let fresh = !self
                    .conversations
                    .iter()
                    .any(|c| super::target(&c.name).eq_ignore_ascii_case(target));
                // Our machines' history is mostly their agents', each with a conversation
                // of its own, made as it arrives.
                if !self.ours(target) {
                    self.ensure(target, Kind::Query);
                }
                if fresh {
                    // How far it's been read first, to know the invitations in it we've seen.
                    let mut lines: Vec<Line> = self.ask_read(target).into_iter().collect();
                    lines.push(self.latest(target));
                    lines
                } else {
                    Vec::new()
                }
            }
            _ => Vec::new(),
        }
    }

    /// A message trimmed from the server's history, by us or anyone: it goes, with its
    /// reactions, wherever it is, and doesn't come back with history. One trimmed before it
    /// arrived stays away too.
    pub(super) fn trimmed(&mut self, line: &Line) -> Vec<Line> {
        let Some(crate::trim::Outcome::Trimmed { target, id, by }) = crate::trim::outcome(line)
        else {
            return Vec::new();
        };
        // As for reactions: a private one is ours with whoever isn't us.
        let name = if is_channel(&target) || by.eq_ignore_ascii_case(&self.me) {
            target
        } else {
            by
        };
        let named = self.position(&name);
        for (at, conversation) in self.conversations.iter_mut().enumerate() {
            if Some(at) == named || conversation.holds(&id) {
                conversation.trim(&id, &self.me);
            }
        }
        self.fresh
            .retain(|(_, entry)| entry.id.as_deref() != Some(id.as_str()));
        Vec::new()
    }
}

/// `CHATHISTORY <verb> <target> msgid=<id> <count>`: a page of `target`'s history around the
/// message whose server id is `id`.
fn page_line(verb: &str, target: &str, id: &str, count: usize) -> Line {
    Line::new(
        "CHATHISTORY",
        [verb, target, &format!("msgid={id}"), &count.to_string()],
    )
}
