//! Who is here - people and their machines, agent sessions, and who is away.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use super::{
    BACKGROUND_AWAY, BTreeMap, Chat, DateTime, Entry, EntryKind, IDLE_AFTER_SECS, IDLE_AWAY, Kind,
    LOCKED_AWAY, Line, Message, Person, PersonRow, Presence, PresenceMap, Utc, agent, away_line,
    conversation, fold, for_agent, nick_of, people, view,
};

impl Chat {
    /// The people in the conversation called `name`, as every app names them: see
    /// [`Person`].
    #[must_use]
    pub fn people(&self, name: &str) -> Vec<Person> {
        self.conversation(name)
            .map_or_else(Vec::new, |conversation| {
                people::people(
                    conversation,
                    &self.me,
                    |nick| self.machine_owner(nick).map(str::to_owned),
                    |nick| self.away(nick).map(str::to_owned),
                    |nick| self.shown_name(nick),
                    |nick| self.app_of(nick),
                )
            })
    }

    /// The people in the conversation called `name`, one row each, with their machines and
    /// those machines' agent sessions under them: `alice` and `alice · mbp` are one row. See
    /// [`PersonRow`].
    #[must_use]
    pub fn people_rows(&self, name: &str) -> Vec<PersonRow> {
        // zirc's apps and the roles have parts of their own: see [`Chat::app_rows`] and
        // [`Chat::coworker_members`].
        let people = self
            .people(name)
            .into_iter()
            .filter(|person| person.app.is_none() && !self.is_role(&person.nick))
            .collect();
        let mut rows = people::rows(
            people,
            &self.me,
            |nick| self.away(nick).map(str::to_owned),
            |nick| self.shown_name(nick),
        );
        let sessions = self.sessions(|nick| {
            rows.iter()
                .flat_map(|row| &row.machines)
                .any(|machine| machine.person.nick.eq_ignore_ascii_case(nick))
        });
        for machine in rows.iter_mut().flat_map(|row| &mut row.machines) {
            let Some((_, machine_name)) = machine.person.machine.clone() else {
                continue;
            };
            machine.sessions = sessions
                .iter()
                .filter_map(|name| conversation::agent(name))
                .filter(|(nick, _)| nick.eq_ignore_ascii_case(&machine.person.nick))
                .filter(|(nick, session)| self.session_live(nick, session) != Some(false))
                .map(|(nick, session)| self.session_row(nick, session, machine_name.clone()))
                .collect();
        }
        // Who's here first, then who's away, then who's gone, each part in the order
        // [`people::people`] gives, as every app's people list has them.
        rows.sort_by_key(|row| match row.standing().presence() {
            Presence::Here => 0,
            Presence::Away => 1,
            Presence::Gone => 2,
        });
        rows
    }

    /// What `message`, said at `at`, says of the agent session that sent it: the name it
    /// goes by, its tool, and its title as its card would ([`Chat::learn_title`]), so a
    /// session whose card we never heard, one that ended or one a push is from, has it.
    pub(super) fn learn_session(&mut self, message: &Message, at: DateTime<Utc>) {
        let session = &message.session;
        if let Some(title) = &message.title {
            let known = self.session_titles.get(session).map(|(_, card)| card);
            let card = zirc_proto::session::SessionCard {
                session: session.clone(),
                // Seated, a line's name is its desk's, never the session's own.
                name: (message.name.clone().filter(|_| message.desk.is_none()))
                    .or_else(|| known.and_then(|card| card.name.clone())),
                title: Some(title.clone()),
                tool: (message.tool.clone()).or_else(|| known.and_then(|card| card.tool.clone())),
            };
            self.learn_title(card, at);
        }
        if let Some(name) = message.name.as_deref().and_then(zirc_proto::session_name) {
            self.session_names.insert(session.clone(), name);
        }
        if let Some(tool) = &message.tool {
            self.session_tools.insert(session.clone(), tool.clone());
        }
    }

    /// Whether `session` is an agent session we know: one that said the name it goes by, or
    /// registered its card.
    #[must_use]
    pub fn knows_session(&self, session: &str) -> bool {
        self.session_names.contains_key(session) || self.session_titles.contains_key(session)
    }

    /// What every line, chip and notification calls the agent session `session`, such as one
    /// a message names by its id (`cc-598aa1`): the one name its row has
    /// ([`Chat::session_called`]), on the machine that runs it. Never the short name a
    /// message was stamped with, nor its branch (the user's choice, 6 Dec 2026, one name per
    /// actor). Where many are named at once, work the names out once and ask
    /// [`Chat::session_label_in`].
    #[must_use]
    pub fn session_label(&self, session: &str) -> String {
        self.session_label_in(&self.sessions_called(), session, None)
    }

    /// [`Chat::session_label`] among the names `called` worked out, for a session last heard
    /// from the machine `seen`. One no machine is known to run goes by its card's title, else
    /// its id, until the office keeps gone sessions' last titles.
    #[must_use]
    pub fn session_label_in(&self, called: &Called, session: &str, seen: Option<&str>) -> String {
        let seen = (self.session_from.get(session).map(String::as_str)).or(seen);
        self.session_named(called, session, seen)
            .unwrap_or_else(|| {
                (self.session_titles.get(session))
                    .and_then(|(_, card)| card.title.clone())
                    .unwrap_or_else(|| session.to_owned())
            })
    }

    /// What every row, line and chip calls the agent session `session` on the machine
    /// `machine`, before [`Chat::sessions_called`] numbers it: the desk it sits at, else its
    /// title, else the task it took on, else what its intent says it's on (the user's choice,
    /// 5 Dec 2026, "Its task"), else whose it is and its tool, `Your session`, `Henrik
    /// Sandberg's Claude Code`. Never its id (the design review, 5 Dec 2026).
    pub(super) fn session_base(&self, machine: &str, session: &str) -> String {
        let label = self.agent_label(machine, session);
        if label != session {
            return label;
        }
        if let Some(on) = self.doing_words(machine, session, (self.clock)()) {
            return on;
        }
        let owner = self.owner_name(self.owner_of(machine));
        let tool = (self.session_tools.get(session).cloned())
            .or_else(|| self.presence.tool_of(machine, session));
        let (whose, _) = super::agent_name(None, &owner, tool.as_deref());
        zirc_proto::capitalised(&whose)
    }

    /// What every row, line and chip calls each agent session its machines name, by its
    /// conversation, `henrik-mbp/cc-2` ([`Chat::session_base`]), no two alike: the second and
    /// later of a name by their conversations' order, which a session keeps all its life,
    /// carry a number, `Henrik's session 2` (the user's choice, 5 Dec 2026: no two rows read
    /// the same), on lines as on rows (6 Dec 2026, "Same number everywhere"). Ids are
    /// random, so `2` isn't always the younger.
    ///
    /// Working them out is a pass over every session, so what draws many rows does it once:
    /// while a [`Naming`] is held ([`Chat::naming`]) the first answer is every later one's.
    #[must_use]
    pub fn sessions_called(&self) -> Called {
        if let Some(called) = self.naming.held().1.clone() {
            return called;
        }
        // Worked out with nothing held: what it asks may ask for names itself.
        let called = self.work_out_called();
        let mut held = self.naming.held();
        if held.0 > 0 {
            held.1 = Some(called.clone());
        }
        called
    }

    /// Holds every session's name ([`Chat::sessions_called`]) as first worked out, until
    /// it's dropped: for a view of many rows, and for an app's whole refresh. It borrows the
    /// chat, so nothing can change while the names are held, and they're never out of date.
    #[must_use]
    pub fn naming(&self) -> Naming<'_> {
        self.naming.held().0 += 1;
        Naming(self)
    }

    fn work_out_called(&self) -> Called {
        let keyed = |(nick, session): (String, String)| {
            let base = self.session_base(&nick, &session);
            (super::agent_channel(&nick, &session), base)
        };
        let mut named: Vec<(String, String)> =
            self.named_sessions().into_iter().map(keyed).collect();
        named.sort();
        // Then those only heard, which no machine lists now: numbered after the listed, so
        // a row's number never moves for what history holds.
        let listed: HashSet<String> = (named.iter())
            .map(|(key, _)| key.to_ascii_lowercase())
            .collect();
        let mut heard: Vec<(String, String)> = (self.session_from.iter())
            .map(|(session, nick)| keyed((nick.clone(), session.clone())))
            .filter(|(key, _)| !listed.contains(key))
            .collect();
        heard.sort();
        let mut count: HashMap<String, usize> = HashMap::new();
        let called = named
            .iter()
            .chain(&heard)
            .cloned()
            .map(|(key, base)| {
                let had = count.entry(base.clone()).or_default();
                *had += 1;
                let kept = (*had > 1).then(|| format!(" {had}"));
                (key, (base, kept))
            })
            .collect();
        Called(Arc::new(called))
    }

    /// What the agent session `session` on the machine `nick` is called, as its row in the
    /// office's list names it ([`Chat::sessions_called`]): what its header, its cards and
    /// its composer say too, never its id (the design review, 6 Dec 2026).
    #[must_use]
    pub fn session_called(&self, nick: &str, session: &str) -> String {
        self.sessions_called().of(self, nick, session)
    }

    /// What the cards of the agent session `session` on the machine `nick` are titled: its
    /// title even when it holds a role ([`Chat::agent_title`]), else what its row calls it
    /// ([`Chat::session_called`]), `Henrik's session`, never its id, which goes under it (the
    /// design review, 6 Dec 2026).
    #[must_use]
    pub fn card_title(&self, nick: &str, session: &str) -> String {
        let title = self.agent_title(nick, session);
        if title == session {
            self.session_called(nick, session)
        } else {
            title
        }
    }

    /// What a line says the agent session `session` is, as `called` names it, never its id:
    /// `None` for a session the office knows nothing of. Its machine is the one zircd says
    /// runs it, else `seen`, where it was last heard.
    #[must_use]
    pub fn session_named(
        &self,
        called: &Called,
        session: &str,
        seen: Option<&str>,
    ) -> Option<String> {
        let machine = self
            .session_machine(session, None)
            .or_else(|| seen.map(str::to_owned))?;
        Some(called.of(self, &machine, session))
    }

    /// What the agent session `session` on the machine `nick` is called on its row, header
    /// and composer: the role it holds, `oncall`, alone (the user's choice, 26 Nov 2026),
    /// else its title ([`Chat::agent_title`]); its handle goes under it
    /// ([`Chat::agent_handle`]).
    #[must_use]
    pub fn agent_label(&self, nick: &str, session: &str) -> String {
        let task = self.claim(nick, session).map(|(task, _)| task);
        self.agent_label_on(nick, session, task.as_deref())
    }

    /// [`Chat::agent_label`], the task it's on known as `task`.
    pub(super) fn agent_label_on(&self, nick: &str, session: &str, task: Option<&str>) -> String {
        self.desk_of(nick, session).map_or_else(
            || self.agent_title_on(session, task),
            |desk| self.coworker_name(&desk),
        )
    }

    /// The coworker whose desk the agent session `session` on the machine `nick` sits at:
    /// as the newest line of each coworker heard says ([`Chat::role_held`]), else, for a
    /// coworker the office has whose desk no line has said yet, as the session's own latest
    /// line says ([`zirc_proto::Message::desk`]).
    #[must_use]
    pub fn desk_of(&self, nick: &str, session: &str) -> Option<String> {
        self.role_held(nick, session).or_else(|| {
            self.presence
                .desk_of(nick, session)
                .filter(|desk| self.is_role(desk) && self.role_seat(desk).is_none())
        })
    }

    /// What the agent session `session` on the machine `nick` is titled on its card, which
    /// says it even when it holds a role: its card's title (as given, else as its tool shows
    /// it, else its first task), else the task it's on, else its id
    /// ([`zirc_proto::session::agent_title`]). Never the short name its watch made up
    /// (`--name`), which no row, header or menu shows (the user's choice, 29 Nov 2026: "title
    /// only"): a line in a conversation still says it ([`Chat::session_label`]), as a mention
    /// addresses it.
    #[must_use]
    pub fn agent_title(&self, nick: &str, session: &str) -> String {
        let task = self.claim(nick, session).map(|(task, _)| task);
        self.agent_title_on(session, task.as_deref())
    }

    /// [`Chat::agent_title`], the task it's on known as `task`.
    fn agent_title_on(&self, session: &str, task: Option<&str>) -> String {
        let card = self.session_titles.get(session);
        zirc_proto::session::agent_title(
            card.and_then(|(_, card)| card.title.as_deref()),
            task,
            None,
            session,
        )
    }

    /// The small second line under the agent session's title (`title`, as
    /// [`Chat::agent_label`] says it): its id; `None` when the title is that already
    /// ([`zirc_proto::session::agent_handle`]).
    #[must_use]
    pub fn agent_handle(&self, session: &str, title: &str) -> Option<String> {
        zirc_proto::session::agent_handle(title, None, session)
    }

    /// Which of zirc's apps `nick` is, `alerts`, by its nick, `zirc-alerts`, or else by the
    /// account the server says it's logged in to, as before it's posted anything: `None`
    /// for anyone else. Every count of people leaves these out.
    #[must_use]
    pub fn app_of(&self, nick: &str) -> Option<String> {
        view::app_label(nick, None).or_else(|| {
            let account = self.accounts.get(&fold(nick))?.as_deref()?;
            view::app_label(account, None)
        })
    }

    /// Whether `nick` is one of zirc's apps ([`Chat::app_of`]).
    #[must_use]
    pub fn is_app(&self, nick: &str) -> bool {
        self.app_of(nick).is_some()
    }

    /// Who is changing which files, from the working sets heard live.
    #[must_use]
    pub fn presence(&self) -> &PresenceMap {
        &self.presence
    }

    /// `nick`'s IRC real name, once the server has said it: for a machine, its owner.
    #[must_use]
    pub fn realname(&self, nick: &str) -> Option<&str> {
        self.realnames.get(&fold(nick)).map(String::as_str)
    }

    /// Whether `nick` is a machine rather than a person: its host says whose it is.
    pub(super) fn is_machine(&self, nick: &str) -> bool {
        self.machine_owner(nick).is_some()
    }

    /// Whose machine `nick` is, its owner's handle, as its host says (`machine/<owner>`, which
    /// only the server sets); None for a person, or a machine whose host hasn't said.
    #[must_use]
    pub fn machine_owner(&self, nick: &str) -> Option<&str> {
        self.machines.get(&fold(nick)).map(String::as_str)
    }

    /// `nick`'s host, as a line from it or WHO says: whose machine it is, when it says.
    pub(super) fn hosted(&mut self, nick: &str, host: &str) {
        self.role_hosted(nick, host);
        match zirc_proto::names::owner_from_host(host) {
            Some(owner) => {
                self.machines.insert(fold(nick), owner.to_owned());
            }
            None => {
                self.machines.remove(&fold(nick));
            }
        }
    }

    /// What WHOX says of `nick`: its flags, its account (`0` for none) and its real name.
    pub(super) fn whox(&mut self, nick: &str, flags: &str, account: &str, realname: &str) {
        self.realnames.insert(fold(nick), realname.to_owned());
        let account = Some(account).filter(|account| *account != "0");
        self.accounts.insert(fold(nick), account.map(str::to_owned));
        self.flagged(nick, flags);
    }

    /// The agent sessions on our own machines we can talk to, each as its conversation is
    /// named, `<machine>/<session>`, sorted: those working, taking something on or about
    /// to, in the channels we're in, and those we have a conversation with.
    #[must_use]
    pub fn agents(&self) -> Vec<String> {
        self.sessions(|nick| self.ours(nick))
    }

    /// Our own machines that are online, by nick, sorted: those in a channel we're in, as
    /// zircd is in its repositories' channels and `zirc-remote` in those its config names.
    /// A machine that joins no channel we're in isn't known to be online.
    #[must_use]
    pub fn our_machines(&self) -> Vec<String> {
        let mut machines: BTreeMap<String, String> = BTreeMap::new();
        for conversation in &self.conversations {
            if conversation.kind != Kind::Channel {
                continue;
            }
            for member in conversation.members.values() {
                let nick = &member.nick;
                if !nick.eq_ignore_ascii_case(&self.me)
                    && self.whose(nick).is_some()
                    && self.ours(nick)
                {
                    machines.entry(fold(nick)).or_insert_with(|| nick.clone());
                }
            }
        }
        machines.into_values().collect()
    }

    /// The agent sessions of the machines `keep` keeps, as [`Chat::agents`] finds ours:
    /// those live ([`Chat::session_live`]), those we have a conversation with, and, unless
    /// their machine says they've ended, those working, taking something on or about to.
    pub(super) fn sessions(&self, keep: impl Fn(&str) -> bool) -> Vec<String> {
        let now = u64::try_from((self.clock)().timestamp()).unwrap_or_default();
        let mut agents: BTreeMap<String, String> = BTreeMap::new();
        for name in self.live_sessions(&keep) {
            agents.entry(fold(&name)).or_insert(name);
        }
        let mut add = |nick: &str, session: &str, ended_too: bool| {
            if keep(nick)
                && !session.is_empty()
                && session != zirc_proto::NO_SESSION
                && (ended_too || self.session_live(nick, session) != Some(false))
            {
                let name = super::agent_channel(nick, session);
                agents.entry(fold(&name)).or_insert(name);
            }
        };
        for conversation in &self.conversations {
            let channel = &conversation.name;
            if let Some((nick, session)) = agent(channel) {
                add(nick, session, true);
            }
            if conversation.kind != Kind::Channel {
                continue;
            }
            for member in self.presence.members(channel) {
                if let Some(session) = &member.session {
                    add(&member.nick, session, false);
                }
            }
            for claim in self.presence.claims(channel) {
                add(&claim.nick, &claim.session, false);
            }
            for intent in self.presence.intents(channel, now) {
                add(&intent.nick, &intent.session, false);
            }
        }
        agents.into_values().collect()
    }

    /// Whose machine `nick` is and its own name, its nick, as its host says
    /// ([`super::Chat::machine_owner`]).
    pub(super) fn machine(&self, nick: &str) -> Option<(String, String)> {
        self.machine_owner(nick)
            .map(|owner| (owner.to_owned(), nick.to_owned()))
    }

    /// Whether `nick` is one of our own machines, whose agents talk to us.
    pub(super) fn ours(&self, nick: &str) -> bool {
        self.machine(nick)
            .is_some_and(|(owner, _)| owner.eq_ignore_ascii_case(&self.me))
    }

    /// What we said to the agent `session` on our machine `nick` while it had no
    /// conversation, kept with the machine's own, moves to one of its own
    /// ([`Chat::ensure_agent`]) once we know the session runs there. A session we wrote to is
    /// listed though it never answered, as it was before the app started again and the
    /// history gave what we said back to the machine's conversation.
    pub(super) fn adopt_agent(&mut self, nick: &str, session: &str) {
        if session.is_empty() || session == zirc_proto::NO_SESSION || !self.ours(nick) {
            return;
        }
        let name = super::agent_channel(nick, session);
        if self.position(&name).is_some() {
            return;
        }
        let Some(plain) = self.position(nick) else {
            return;
        };
        let wrote = self.conversations[plain].entries.iter().any(|entry| {
            entry.from.eq_ignore_ascii_case(&self.me)
                && matches!(&entry.kind, EntryKind::Message(text) if for_agent(text, session).is_some())
        });
        if wrote {
            self.ensure_agent(nick, session);
        }
    }

    /// The conversation with the agent `session` on our machine `nick`, made if there isn't
    /// one. What we said to that session before it was made, kept with the machine's own
    /// conversation, as history from before it answered, moves to it.
    pub(super) fn ensure_agent(&mut self, nick: &str, session: &str) -> usize {
        let name = super::agent_channel(nick, session);
        if let Some(at) = self.position(&name) {
            return at;
        }
        let at = self.ensure(&name, Kind::Query);
        let Some(plain) = self.position(nick) else {
            return at;
        };
        let me = self.me.clone();
        let taken = self.conversations[plain].take(|entry| {
            entry.from.eq_ignore_ascii_case(&me)
                && matches!(&entry.kind, EntryKind::Message(text) if for_agent(text, session).is_some())
        });
        let max = self.options.max_entries;
        for mut entry in taken {
            if let EntryKind::Message(text) = &entry.kind
                && let Some(rest) = for_agent(text, session)
            {
                entry.kind = EntryKind::Message(rest.to_owned());
            }
            self.conversations[at].insert(entry, max);
        }
        at
    }

    /// Why `nick` is away, when they are: their away message, which may be empty. For us
    /// too, only as the server says: a person is away once each of their apps is (Ergo's
    /// auto-away), so asking from one while another is connected leaves them here, and
    /// [`Status::away_here`] says what this app asked. A person's account stays on the
    /// server while none of their apps is connected, and is away then.
    #[must_use]
    pub fn away(&self, nick: &str) -> Option<&str> {
        self.away.get(&fold(nick)).map(String::as_str)
    }

    /// Says this app is away, with `message`, or with `None` that it's back. Returns what to
    /// send. [`Status::away_here`] says it at once; [`Chat::away`] once the server agrees.
    pub fn set_away(&mut self, message: Option<&str>) -> Vec<Line> {
        self.auto_away = false;
        self.asked_away = Some(message.is_some());
        self.status.away_here = message.map(|message| {
            if message.is_empty() {
                super::BARE_AWAY
            } else {
                message
            }
            .to_owned()
        });
        away_line(self.status.away_here.as_deref())
    }

    /// Under an app's own Away switch and its why: what it does ([`super::AWAY_NOTE`]), or
    /// when it said we're away but the server still shows us here, because another of our
    /// apps is connected and not away, [`super::AWAY_ELSEWHERE_NOTE`].
    #[must_use]
    pub fn away_note(&self) -> &'static str {
        if self.status.away_here.is_some() && self.away(&self.me).is_none() {
            super::AWAY_ELSEWHERE_NOTE
        } else {
            super::AWAY_NOTE
        }
    }

    /// The computer's state, from the app that sees it: seconds since the last input
    /// anywhere on it, and whether the screen is locked. Idle for [`IDLE_AFTER_SECS`], or
    /// locked, this app goes away on its own, saying [`IDLE_AWAY`], and comes back at the
    /// next input. Away by hand stays as the person asked, whatever this says. Returns what
    /// to send, which is nothing while nothing changes; call it as often as is cheap.
    pub fn set_idle(&mut self, idle_secs: u64, locked: bool) -> Vec<Line> {
        let why = if locked { LOCKED_AWAY } else { IDLE_AWAY };
        // Nothing's read behind a locked screen ([`Chat::reads`]).
        let was = self.reads();
        self.locked = locked;
        let mut lines = self.go_away_by_itself(locked || idle_secs >= IDLE_AFTER_SECS, why);
        lines.extend(self.read_again(was));
        lines.extend(self.say_front());
        lines
    }

    /// A phone's app went to the background, or came back in front: away by itself,
    /// saying [`BACKGROUND_AWAY`], and here again in front. Away by hand stays as asked.
    /// Returns what to send.
    pub fn set_background(&mut self, background: bool) -> Vec<Line> {
        let mut lines = self.go_away_by_itself(background, BACKGROUND_AWAY);
        lines.extend(self.say_front());
        lines
    }

    /// Away by itself, saying `why`, when `away` and this app isn't away already; back when
    /// it isn't and it went away by itself.
    fn go_away_by_itself(&mut self, away: bool, why: &str) -> Vec<Line> {
        self.out_of_use = away;
        // The person left, the app idle, locked or in the background: their visit's over, and
        // the sessions they opened fold with the rest (the design review, 5 Dec 2026).
        if away {
            self.opened_unread.clear();
        }
        if away && self.status.away_here.is_none() {
            self.auto_away = true;
            self.status.away_here = Some(why.to_owned());
            return away_line(self.status.away_here.as_deref());
        }
        if !away && self.auto_away {
            self.auto_away = false;
            self.status.away_here = None;
            return away_line(None);
        }
        Vec::new()
    }

    /// The messages that arrived live since the last call, oldest first, with their
    /// conversation's name: what might notify.
    pub fn take_fresh(&mut self) -> Vec<(String, Entry)> {
        std::mem::take(&mut self.fresh)
    }

    /// The ids of the messages in `name` whose reactions changed since the last call.
    pub fn take_touched(&mut self, name: &str) -> Vec<String> {
        self.position(name)
            .map(|at| self.conversations[at].take_touched())
            .unwrap_or_default()
    }

    /// `old` is now called `new`, in every conversation they're in.
    pub(super) fn renamed(&mut self, old: &str, new: &str, time: DateTime<Utc>) {
        if old.eq_ignore_ascii_case(&self.me) {
            new.clone_into(&mut self.me);
            self.status.notice(time, "", format!("you are now {new}"));
        }
        if let Some(account) = self.accounts.remove(&fold(old)) {
            self.accounts.insert(fold(new), account);
        }
        if let Some(realname) = self.realnames.remove(&fold(old)) {
            self.realnames.insert(fold(new), realname);
        }
        if let Some(whois) = self.whois.remove(&fold(old)) {
            self.whois.insert(fold(new), whois);
        }
        if let Some(owner) = self.machines.remove(&fold(old)) {
            self.machines.insert(fold(new), owner);
        }
        if let Some(message) = self.away.remove(&fold(old)) {
            self.away.insert(fold(new), message);
        }
        self.presence.renamed(old, new);
        for at in 0..self.conversations.len() {
            let conversation = &mut self.conversations[at];
            let prefix = conversation.members.get(&fold(old)).map(|m| m.prefix);
            if let Some(prefix) = prefix {
                conversation.remove_member(old);
                let shown: String = prefix.into_iter().chain(new.chars()).collect();
                conversation.add_member(&shown);
            } else if conversation.kind == Kind::Query && conversation.is(old) {
                new.clone_into(&mut conversation.name);
                self.reindex();
            } else {
                continue;
            }
            let entry = Entry {
                from: old.to_owned(),
                owner: None,
                kind: EntryKind::Nick(new.to_owned()),
                ..Entry::info(time, String::new())
            };
            self.push(at, entry);
        }
    }

    /// Someone went away, saying why, or came back (`away-notify`).
    pub(super) fn away_changed(&mut self, line: &Line) -> Vec<Line> {
        let nick = fold(nick_of(line));
        match line.params.first() {
            Some(message) if !message.is_empty() => {
                // They were last active when they went, or ten minutes before an app says
                // they were idle that long. Told again, it keeps the first time.
                if self.away.get(&nick) != Some(message) {
                    let at = self.time_of(line);
                    let at = if message == IDLE_AWAY {
                        at - chrono::Duration::seconds(
                            i64::try_from(IDLE_AFTER_SECS).unwrap_or_default(),
                        )
                    } else {
                        at
                    };
                    self.last_active.entry(nick.clone()).or_insert(at);
                }
                self.away.insert(nick, message.clone());
            }
            _ => {
                self.away.remove(&nick);
                self.last_active.remove(&nick);
            }
        }
        Vec::new()
    }
}

/// Each agent session's name, by its conversation ([`Chat::sessions_called`]), worked out once
/// for all that read it.
#[derive(Debug, Clone, Default)]
pub struct Called(Arc<HashMap<String, (String, Option<String>)>>);

/// The names a [`Naming`] holds, and how many hold them.
#[derive(Debug, Default)]
pub(super) struct Named(Mutex<(usize, Option<Called>)>);

impl Named {
    fn held(&self) -> std::sync::MutexGuard<'_, (usize, Option<Called>)> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Every session's name, held as first worked out while this lives ([`Chat::naming`]).
#[derive(Debug)]
pub struct Naming<'a>(&'a Chat);

impl Drop for Naming<'_> {
    fn drop(&mut self) {
        let mut held = self.0.naming.held();
        held.0 = held.0.saturating_sub(1);
        if held.0 == 0 {
            held.1 = None;
        }
    }
}

impl Called {
    /// What the session `session` on `machine` is called: as worked out, else, for one its
    /// machine doesn't name, [`Chat::session_base`].
    #[must_use]
    pub fn of(&self, chat: &Chat, machine: &str, session: &str) -> String {
        self.0
            .get(&super::agent_channel(machine, session))
            .map_or_else(
                || chat.session_base(machine, session),
                |(base, kept)| format!("{base}{}", kept.as_deref().unwrap_or_default()),
            )
    }

    /// The number the session whose conversation is `key` carries after its name, as its
    /// name ends, ` 2`: what a row keeps whole when it cuts the rest of the name, so two never
    /// read the same however narrow (the design review, 6 Dec 2026). `None` for the first of a
    /// name.
    #[must_use]
    pub fn kept(&self, key: &str) -> Option<&str> {
        self.0.get(key)?.1.as_deref()
    }
}
