//! The organisation's roles ([`zirc_proto::roles`]) as every app shows them: a nick the
//! server gives the host `role/<name>`, listed in the people list's Roles part rather than
//! among the people, with who holds it; our private conversation with it in Messages, its
//! header saying who holds it; and a vacant role's answer to what we wrote it, the box
//! saying how to fill it. How it stands is what the role's own lines last said: a seat taken
//! or left ([`SeatChange`]), or its vacant answer to us ([`Vacant`]). Every word is
//! `zirc_proto::roles`'; apps only draw.

use serde::Serialize;
use ts_rs::TS;
use zirc_proto::desk::{self, Holder, Seat, SeatChange, Vacant};
use zirc_proto::roles::Look;

use chrono::{DateTime, Utc};

use super::Chat;
use super::conversation::{Entry, EntryKind, fold};
use super::face::Face;
use super::woke::Callout;

/// A role in a conversation's people list, as the Roles part draws it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct CoworkerMember {
    /// Its nick, `fixer`, whose conversation a click opens.
    pub nick: String,
    /// What it's called: the name it's shown by, `John` ([`Chat::coworker_name`]), never its nick.
    pub label: String,
    /// Its row's second line: what the session at its desk is doing, `Fixing build 431`, as its
    /// Office card says; else `main-fix · Henrik's mbp`, or `Empty · 1 waiting` ([`Seat::member_line`]).
    pub line: String,
    /// Whether nobody holds it, which apps draw muted.
    pub vacant: bool,
    /// Its face: its bot.
    pub face: Face,
}

impl CoworkerMember {
    /// It as one line, where an app has one: `John · main-fix · Henrik's mbp`.
    #[must_use]
    pub fn said(&self) -> String {
        format!("{} · {}", self.label, self.line)
    }
}

pub use zirc_rules::look::coworker_hue;

/// What `event` says of a role's seat, when it's one of a role's own lines.
fn seat_of(event: &zirc_proto::Event) -> Option<Seat> {
    if let Some(vacant) = Vacant::of(event) {
        return Some(vacant.seat);
    }
    let change = SeatChange::of(event)?;
    let (holder, last) = if change.took {
        (Some(change.holder), None)
    } else {
        (None, Some(change.holder))
    };
    Some(Seat {
        role: change.role,
        repository: change.repository,
        holder,
        last,
        waiting: 0,
        wakes_on: Vec::new(),
        woke_today: 0,
    })
}

/// What `entry` says, when it's a role's seat taken or left.
#[must_use]
pub fn seat_change_of(entry: &Entry) -> Option<SeatChange> {
    match &entry.kind {
        EntryKind::Zirc(message) => SeatChange::of(&message.event),
        _ => None,
    }
}

/// What `entry` says, when it's a vacant role's answer to us.
#[must_use]
pub fn vacant_of(entry: &Entry) -> Option<Vacant> {
    match &entry.kind {
        EntryKind::Zirc(message) => Vacant::of(&message.event),
        _ => None,
    }
}

impl Chat {
    /// Whether `nick` is one of the organisation's roles, as its host says (`role/<name>`,
    /// which only the server sets).
    #[must_use]
    pub fn is_role(&self, nick: &str) -> bool {
        self.roles.contains(&fold(nick))
    }

    /// `nick`'s host, as a line from it or WHO says: whether it's a role.
    pub(super) fn role_hosted(&mut self, nick: &str, host: &str) {
        if zirc_proto::names::role_from_host(host).is_some() {
            self.roles.insert(fold(nick));
        } else {
            self.roles.remove(&fold(nick));
        }
    }

    /// Takes in what `event`, from `from` at `time`, says of the role `from` is, if it's
    /// one of its own lines and newer than what's known: history comes in any order.
    pub(super) fn learn_seat(
        &mut self,
        from: &str,
        time: DateTime<Utc>,
        event: &zirc_proto::Event,
    ) {
        let Some(seat) = seat_of(event) else {
            return;
        };
        let known = self
            .role_seats
            .entry(fold(from))
            .or_insert((time, seat.clone()));
        if known.0 <= time {
            *known = (time, seat);
        }
    }

    /// How the role `nick` stands, as the newest of its own lines heard says, in any
    /// conversation: `None` before it's said anything.
    #[must_use]
    pub fn role_seat(&self, nick: &str) -> Option<Seat> {
        self.role_seats
            .get(&fold(nick))
            .map(|(_, seat)| seat.clone())
    }

    /// The role the agent session `session` on the machine `machine` holds, as the newest
    /// line of each role heard says: `None` when it holds none.
    #[must_use]
    pub fn role_held(&self, machine: &str, session: &str) -> Option<String> {
        self.role_seats
            .values()
            .filter_map(|(_, seat)| Some((seat, seat.holder.as_ref()?)))
            .find(|(_, holder)| {
                zirc_proto::session::same(
                    &holder.machine,
                    &holder.session.session,
                    machine,
                    session,
                )
            })
            .map(|(seat, _)| seat.role.clone())
    }

    /// The role `nick`'s standing, as its dot shows it: its holder's, here while its watch is
    /// open and away once it closes, as an agent's row says; away while nobody holds it (the
    /// user's choice, 26 Nov 2026: a vacant role was drawn here, as its nick always is).
    #[must_use]
    pub fn role_standing(&self, nick: &str) -> super::Standing {
        let Some(holder) = self.role_seat(nick).and_then(|seat| seat.holder) else {
            return super::Standing::Away(String::new());
        };
        match self.listening(&holder.machine, &holder.session.session) {
            Some(super::Listening::Online) => super::Standing::Here,
            Some(super::Listening::Away { .. }) => super::Standing::Away(String::new()),
            // Its watch unknown: as its machine stands.
            Some(super::Listening::Ended { .. }) | None => self.standing(&holder.machine),
        }
    }

    /// The machine `holder` works on, as people read it: `Henrik's mbp`, `your mbp`.
    fn holder_machine(&self, holder: &Holder) -> String {
        self.machine_said(&holder.machine)
    }

    /// The line under a role's name in our conversation with it, where its desk stands first
    /// (mock M1, 29 Nov 2026): `At desk on Henrik's mbp · private to you`, `Empty, in
    /// monorepo · private to you`; `Private to you` while its seat isn't known.
    #[must_use]
    pub fn role_header(&self, nick: &str) -> Option<String> {
        if !self.is_role(nick) {
            return None;
        }
        let Some(stands) = self.desk_stands(nick) else {
            return Some(desk::PRIVATE.to_owned());
        };
        Some(format!("{stands} · {}", desk::PRIVATE_AFTER))
    }

    /// Where coworker `nick`'s desk stands, as its conversation's header and its profile
    /// sheet say it: `At desk on Henrik's mbp`, `Empty, in monorepo`. `None` while its seat
    /// isn't known.
    pub(super) fn desk_stands(&self, nick: &str) -> Option<String> {
        let seat = self.role_seat(nick)?;
        Some(match &seat.holder {
            Some(holder) => desk::at_desk_on(&self.holder_machine(holder)),
            None => seat.status(""),
        })
    }

    /// A seat taken or left as a conversation says it, the coworker by the
    /// name it's shown by and an untitled session by its tool, never an id or a nick (the
    /// design review, 1 Dec 2026): of one of our sessions, `your Claude Code sat at John's
    /// desk in monorepo` (our own conversation with the coworker says none:
    /// [`super::Conversation::shows`]); of anyone else's, whose the session is, `main-fix (Henrik's)
    /// sat at John's desk in monorepo`, or untitled, `Henrik's Claude Code sat at John's desk`.
    #[must_use]
    pub fn seat_words(&self, change: &SeatChange) -> String {
        let owner = self.whose(&change.holder.machine).map(|(owner, _)| owner);
        let ours = owner
            .as_deref()
            .is_some_and(|owner| owner.eq_ignore_ascii_case(self.me()));
        let mut said = change.clone();
        said.role = self.coworker_name(&change.role);
        // A session labelled with its desk's own name says nothing the desk doesn't: it's
        // said as an untitled one is, never `fixer (Henrik's) sat at fixer's desk` (the
        // design review, 1 Dec 2026).
        if said.holder.session.name.as_deref().is_some_and(|label| {
            label.eq_ignore_ascii_case(&change.role) || label.eq_ignore_ascii_case(&said.role)
        }) {
            said.holder.session.name = None;
        }
        let tool = said.holder.session.tool.clone();
        let untitled = said.holder.session.name.is_none();
        if ours {
            if untitled {
                said.holder.session.name = Some(zirc_proto::tool_said(tool.as_deref()));
            }
            return said.words_ours();
        }
        let owner = owner.map(|owner| self.owner_name(&owner));
        match owner {
            Some(owner) if untitled => {
                said.holder.session.name = Some(super::whose_tool(&owner, tool.as_deref()));
                said.words_with(None)
            }
            owner => said.words_with(owner.map(|owner| super::possessive(&owner)).as_deref()),
        }
    }

    /// The roles in the conversation called `name`, by name: the people list's Roles part,
    /// apart from its people.
    #[must_use]
    pub fn coworker_members(&self, name: &str) -> Vec<CoworkerMember> {
        let mut members: Vec<CoworkerMember> = self
            .people(name)
            .into_iter()
            .filter(|person| self.is_role(&person.nick))
            .map(|person| {
                let seat = self.role_seat(&person.nick);
                let holder = seat.as_ref().and_then(|seat| seat.holder.as_ref());
                let machine = holder
                    .map(|holder| self.holder_machine(holder))
                    .unwrap_or_default();
                // What the session at its desk is doing, as its Office card says, where its
                // machine says; else who sits there, which names the session.
                let doing = seat
                    .as_ref()
                    .and_then(|seat| self.coworker_doing(seat, (self.clock)()));
                CoworkerMember {
                    line: doing.unwrap_or_else(|| {
                        seat.as_ref().map_or_else(
                            || zirc_proto::desk::empty(0),
                            |seat| seat.member_line(&machine),
                        )
                    }),
                    vacant: holder.is_none(),
                    face: self.role_face(&person.nick),
                    label: self.coworker_name(&person.nick),
                    nick: person.nick,
                }
            })
            .collect();
        members.sort_by(|a, b| a.label.cmp(&b.label));
        members
    }

    /// Takes in what the server says role `nick`'s admins picked of how it looks, under
    /// [`zirc_proto::zirc_proto::roles::LOOK_KEY`]: nothing, when it says none.
    pub(super) fn role_look_said(&mut self, nick: &str, said: Option<&str>) {
        match said.filter(|said| !said.is_empty()) {
            Some(said) => self.role_looks.insert(fold(nick), Look::of(said)),
            None => self.role_looks.remove(&fold(nick)),
        };
    }

    /// The characters the office's coworkers are drawn as, by name
    /// ([`zirc_proto::characters::of_coworkers`]).
    fn coworker_characters(&self) -> Vec<(String, &'static str)> {
        let mut names: Vec<&String> = self.roles.iter().chain(self.role_looks.keys()).collect();
        names.sort();
        names.dedup();
        zirc_proto::characters::of_coworkers(names.into_iter().map(|name| {
            let picked = self
                .role_looks
                .get(name)
                .and_then(|look| look.picture.as_deref());
            (name.as_str(), picked)
        }))
    }

    /// The character the coworker `nick` is drawn as ([`Chat::coworker_characters`]).
    fn coworker_character(&self, nick: &str) -> &'static str {
        let characters = self.coworker_characters();
        characters
            .iter()
            .find(|(name, _)| *name == fold(nick))
            .map_or_else(
                || zirc_proto::characters::deal(&fold(nick), characters.iter().map(|(_, c)| *c)),
                |(_, character)| *character,
            )
    }

    /// A character for the agent session `session` at a hot desk: dealt by its id from those
    /// none of the office's coworkers has (the user's choice, 27 Nov 2026).
    pub(super) fn hot_desk_character(&self, session: &str) -> &'static str {
        zirc_proto::characters::deal(session, self.coworker_characters().iter().map(|(_, c)| *c))
    }

    /// The role `nick`'s face: its character and its colour, as picked or as its name tells
    /// ([`Chat::coworker_characters`], [`coworker_hue`]), and its holder's tool's. A role is nobody's, held or
    /// vacant, so it has no owner and every app draws no owner's face on it (the user's
    /// choice, 26 Nov 2026: a vacant role's was a blank disc).
    #[must_use]
    pub fn role_face(&self, nick: &str) -> Face {
        self.role_face_in(nick, self.role_pose(nick))
    }

    /// [`Chat::role_face`] in `pose`, for whoever knows how its desk stands already, or wants
    /// it at rest.
    #[must_use]
    pub fn role_face_in(&self, nick: &str, pose: zirc_proto::characters::Pose) -> Face {
        let picked = self
            .role_looks
            .get(&fold(nick))
            .cloned()
            .unwrap_or_default();
        let hue = coworker_hue(&fold(nick), &picked);
        let character = self.coworker_character(nick);
        let still = Some(zirc_proto::characters::still(character, pose));
        let character = Some(character.to_owned());
        let holder = self.role_seat(nick).and_then(|seat| seat.holder);
        Face::Agent {
            still,
            initials: Some(self.avatar_initials(nick)),
            tool: holder.and_then(|holder| holder.session.tool),
            hue,
            owner: String::new(),
            owner_initials: String::new(),
            owner_hue: 0,
            owner_photo: None,
            session: None,
            ground: Some(hue),
            character,
        }
    }

    /// A vacant role's answer to us, as the card every app draws ([`super::RowShape::Vacant`]):
    /// who it is that nobody is, what waits, how to fill it, and who held it last.
    #[must_use]
    pub fn vacant_callout(&self, vacant: &Vacant) -> Callout {
        let machine = vacant
            .seat
            .last
            .as_ref()
            .map(|last| self.holder_machine(last));
        Callout {
            label: vacant.title(),
            spans: vec![super::woke::text(vacant.body())],
            tone: zirc_proto::woke::Tone::Person.role().to_owned(),
            button: None,
            action: None,
            command: Some(vacant.command()),
            footer: Some(vacant.footer(machine.as_deref())),
            heads: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use zirc_proto::Message;
    use zirc_proto::desk::{Holder, SeatChange};
    use zirc_proto::session::SessionCard;

    use super::*;
    use crate::chat::lines::tests::{at, chat, feed, utc};
    use crate::chat::{RowShape, nick_degrees};

    /// The fixer, its host saying it's a role, in `#api` with us.
    fn with_fixer() -> Chat {
        let mut chat = chat();
        let host = zirc_proto::names::role_host("fixer");
        feed(&mut chat, &[&format!(":fixer!u@{host} JOIN #api")]);
        chat
    }

    fn holder() -> Holder {
        Holder {
            machine: "henrik-mbp".into(),
            since: 1,
            session: SessionCard {
                session: "cc-1".into(),
                name: Some("main-fix".into()),
                title: None,
                tool: Some(zirc_proto::CLAUDE_CODE.into()),
            },
        }
    }

    /// Puts `event`, from the fixer, in the conversation `name` at `time`.
    fn from_fixer(chat: &mut Chat, name: &str, time: &str, event: &zirc_proto::Event) {
        feed(
            chat,
            &[&at(
                time,
                Some(&format!("f{time}")),
                &format!(
                    ":fixer!u@{} PRIVMSG {name} :x",
                    zirc_proto::names::role_host("fixer")
                ),
            )],
        );
        let at = chat
            .position(if name == "me" { "fixer" } else { name })
            .unwrap();
        let entry = chat.conversations[at].entries.last_mut().unwrap();
        entry.kind = EntryKind::Zirc(Message::new("fixer", event.clone()));
        let time = entry.time;
        // Put in by hand, as the event is longer than a fed line: taken in as heard.
        chat.learn_seat("fixer", time, event);
    }

    #[test]
    fn an_untitled_session_at_a_desk_is_said_by_its_tool_never_its_id() {
        let mut chat = with_fixer();
        let untitled = SeatChange {
            role: "fixer".into(),
            repository: "monorepo".into(),
            holder: Holder {
                session: SessionCard {
                    name: None,
                    ..holder().session
                },
                ..holder()
            },
            took: true,
        };
        // Henrik's machine, by its host, so whose the session is is known.
        let host = zirc_proto::names::machine_host("henrik");
        feed(&mut chat, &[&format!(":henrik-mbp!u@{host} JOIN #api")]);
        let said = chat.seat_words(&untitled);
        assert!(!said.contains("cc-1"), "{said}");
        assert!(said.ends_with("sat at fixer's desk in monorepo"), "{said}");
        assert!(
            said.contains(&zirc_proto::tool_said(Some(zirc_proto::CLAUDE_CODE))),
            "{said}"
        );
    }

    #[test]
    fn a_session_labelled_with_its_desks_name_says_the_desk_once() {
        let mut chat = with_fixer();
        let host = zirc_proto::names::machine_host("henrik");
        feed(&mut chat, &[&format!(":henrik-mbp!u@{host} JOIN #api")]);
        let labelled = |label: &str| SeatChange {
            role: "fixer".into(),
            repository: "monorepo".into(),
            holder: Holder {
                session: SessionCard {
                    name: Some(label.into()),
                    ..holder().session
                },
                ..holder()
            },
            took: true,
        };
        for label in ["fixer", "Fixer"] {
            let said = chat.seat_words(&labelled(label));
            assert_eq!(said.matches("fixer").count(), 1, "{said}");
            assert!(said.ends_with("sat at fixer's desk in monorepo"), "{said}");
            assert!(
                said.contains(&zirc_proto::tool_said(Some(zirc_proto::CLAUDE_CODE))),
                "{said}"
            );
        }
        // Any other label is the session's own name.
        assert!(
            chat.seat_words(&labelled("main-fix"))
                .starts_with("main-fix")
        );
    }

    #[test]
    fn a_seat_taken_by_our_own_session_is_said_as_ours() {
        let mut chat = with_fixer();
        // Our machine, by its host.
        let host = zirc_proto::names::machine_host(chat.me());
        feed(&mut chat, &[&format!(":me-mbp!u@{host} JOIN #api")]);
        let change = SeatChange {
            role: "fixer".into(),
            repository: "monorepo".into(),
            holder: Holder {
                machine: "me-mbp".into(),
                ..holder()
            },
            took: true,
        };
        assert_eq!(
            chat.seat_words(&change),
            "your main-fix sat at fixer's desk in monorepo"
        );
        // Anyone else's, by whose it is.
        let theirs = SeatChange {
            holder: holder(),
            ..change
        };
        assert!(chat.seat_words(&theirs).starts_with("main-fix"));
    }

    #[test]
    fn a_role_is_listed_apart_from_the_people_with_who_holds_it() {
        let mut chat = with_fixer();
        assert!(chat.is_role("fixer"));
        assert!(
            !chat
                .people_rows("#api")
                .iter()
                .any(|row| row.person.nick == "fixer")
        );
        let members = chat.coworker_members("#api");
        assert_eq!(members.len(), 1);
        assert_eq!(
            (members[0].line.as_str(), members[0].vacant),
            ("Empty", true)
        );
        assert!(matches!(
            &members[0].face,
            Face::Agent {
                character: Some(_),
                ..
            }
        ));
        // Vacant, its dot is away's ring, though its nick is always there.
        assert_eq!(
            chat.standing("fixer").presence(),
            super::super::Presence::Away
        );

        let took = SeatChange {
            role: "fixer".into(),
            repository: "monorepo".into(),
            holder: holder(),
            took: true,
        };
        from_fixer(&mut chat, "#api", "10:00:00", &took.event());
        let members = chat.coworker_members("#api");
        assert_eq!(members[0].line, "main-fix · henrik-mbp");
        assert!(!members[0].vacant);
        // Held, its holder's: away while henrik-mbp is nowhere we are, here once it is.
        assert_ne!(
            chat.standing("fixer").presence(),
            super::super::Presence::Here
        );
        feed(&mut chat, &[":henrik-mbp!u@h JOIN #api"]);
        assert_eq!(
            chat.standing("fixer").presence(),
            super::super::Presence::Here
        );
    }

    #[test]
    fn a_coworker_is_listed_by_the_name_its_server_says_never_its_nick() {
        let mut chat = with_fixer();
        assert_eq!(chat.coworker_members("#api")[0].label, "fixer");
        // The server says the name its badge shows, as an app that asks no content API reads it.
        let params: Vec<String> = ["fixer", super::super::NAME_KEY, "*", "John"]
            .map(str::to_owned)
            .to_vec();
        chat.metadata(&params);
        let members = chat.coworker_members("#api");
        assert_eq!(
            (members[0].nick.as_str(), members[0].label.as_str()),
            ("fixer", "John")
        );
    }

    #[test]
    fn a_session_at_a_hot_desk_is_never_dealt_a_coworkers_character() {
        let mut chat = with_fixer();
        let dealt = chat.coworker_character("fixer");
        assert!(zirc_proto::characters::character(dealt).is_some());
        for n in 0..50 {
            assert_ne!(chat.hot_desk_character(&format!("cc-{n}")), dealt);
        }
        // One it picked, too.
        let params: Vec<String> = [
            "fixer",
            zirc_proto::roles::LOOK_KEY,
            "*",
            r#"{"picture":"char-03"}"#,
        ]
        .map(str::to_owned)
        .to_vec();
        chat.metadata(&params);
        assert_eq!(chat.coworker_character("Fixer"), "char-03");
        for n in 0..50 {
            assert_ne!(chat.hot_desk_character(&format!("cc-{n}")), "char-03");
        }
    }

    #[test]
    fn a_roles_face_is_what_its_admins_picked_once_the_server_says_it() {
        let mut chat = with_fixer();
        let said = |chat: &mut Chat, value: &[&str]| {
            let mut params = vec!["fixer", zirc_proto::roles::LOOK_KEY, "*"];
            params.extend(value);
            let params: Vec<String> = params.into_iter().map(str::to_owned).collect();
            chat.metadata(&params);
        };
        let look = |chat: &Chat| match chat.role_face("Fixer") {
            Face::Agent {
                character: Some(character),
                hue,
                ground,
                ..
            } => (character, hue, ground),
            other => panic!("{other:?}"),
        };
        let named = nick_degrees("fixer");
        let dealt = zirc_proto::characters::deal("fixer", []).to_owned();
        assert_eq!(look(&chat), (dealt.clone(), named, Some(named)));
        // A colour alone keeps its dealt character; a picture that's no character, too.
        said(&mut chat, &[r#"{"picture":"hologram","hue":210}"#]);
        assert_eq!(look(&chat), (dealt.clone(), 210, Some(210)));
        // A coworker's character: drawn as it.
        said(&mut chat, &[r#"{"picture":"char-07","hue":60}"#]);
        assert_eq!(look(&chat), ("char-07".to_owned(), 60, Some(60)));
        // The key deleted: nothing's picked any more.
        said(&mut chat, &[]);
        assert_eq!(look(&chat), (dealt, named, Some(named)));
    }

    /// The entry in `#api` saying `body`.
    fn said_in_api(chat: &Chat, body: &str) -> Entry {
        let at = chat.position("#api").unwrap();
        chat.conversations[at]
            .entries
            .iter()
            .find(|entry| {
                matches!(&entry.kind, EntryKind::Zirc(message)
                    if message.event == crate::chat::lines::tests::text(body))
            })
            .unwrap()
            .clone()
    }

    /// Feeds `message` from our machine to `#api` at `time`.
    fn from_our_machine(chat: &mut Chat, time: &str, id: &str, message: &Message) {
        let line = crate::chat::lines::tests::zirc("me-mbp", "#api", message);
        feed(chat, &[&at(time, Some(id), &line)]);
    }

    #[test]
    fn a_line_said_at_a_coworkers_desk_is_the_coworkers_and_stays_so_once_it_leaves() {
        use crate::chat::lines::tests::text;
        let mut chat = with_fixer();
        let seated = Message {
            name: Some("fixer".into()),
            desk: Some("fixer".into()),
            tool: Some(zirc_proto::CLAUDE_CODE.into()),
            ..Message::new("cc-1", text("on it"))
        };
        from_our_machine(&mut chat, "10:00:00", "a1", &seated);
        let speaker = chat.line_speaker(&said_in_api(&chat, "on it"));
        assert_eq!(
            (speaker.name.as_str(), speaker.detail.as_deref()),
            ("fixer", None)
        );
        // No tag: its job follows its name, here none, as the server hasn't said its staff.
        assert_eq!(speaker.tag, None);
        // Beside a message it's at rest, whatever its desk.
        assert_eq!(
            speaker.face,
            chat.role_face_in("fixer", zirc_proto::characters::Pose::Idle)
        );
        // The session's row is the coworker too, before any line of the desk's is heard.
        assert_eq!(chat.desk_of("me-mbp", "cc-1").as_deref(), Some("fixer"));
        // Left the desk: its next line is the plain session's, the one before still the
        // coworker's (the user's choice, 27 Nov 2026).
        let plain = Message {
            name: Some("main-fix".into()),
            ..Message::new("cc-1", text("back to my own"))
        };
        from_our_machine(&mut chat, "10:05:00", "a2", &plain);
        let then = chat.line_speaker(&said_in_api(&chat, "back to my own"));
        assert_eq!((then.name.as_str(), then.tag), ("main-fix", None));
        let before = chat.line_speaker(&said_in_api(&chat, "on it"));
        assert_eq!(before.name, "fixer");
        assert_eq!(chat.desk_of("me-mbp", "cc-1"), None);
    }

    #[test]
    fn a_desk_claimed_for_a_coworker_the_office_lacks_is_the_sessions_own_line() {
        use crate::chat::lines::tests::text;
        let mut chat = with_fixer();
        let unknown = Message {
            name: Some("ghost".into()),
            desk: Some("ghost".into()),
            ..Message::new("cc-2", text("boo"))
        };
        from_our_machine(&mut chat, "10:06:00", "a3", &unknown);
        let ghost = chat.line_speaker(&said_in_api(&chat, "boo"));
        assert_eq!(ghost.tag, None);
        assert_ne!(ghost.face, chat.role_face("ghost"));
        assert_eq!(chat.desk_of("me-mbp", "cc-2"), None);
    }

    #[test]
    fn a_session_that_holds_a_role_is_called_by_it_and_its_card_keeps_its_title() {
        let mut chat = with_fixer();
        let titled = SessionCard {
            title: Some("An organisation's server that couldn't be reached".into()),
            ..holder().session
        };
        let now = chrono::Utc::now();
        chat.session_titles
            .insert("cc-1".into(), (now, titled.clone()));
        assert_eq!(
            chat.agent_label("henrik-mbp", "cc-1"),
            "An organisation's server that couldn't be reached"
        );
        let took = SeatChange {
            role: "fixer".into(),
            repository: "monorepo".into(),
            holder: Holder {
                session: titled,
                ..holder()
            },
            took: true,
        };
        from_fixer(&mut chat, "#api", "10:00:00", &took.event());
        assert_eq!(
            chat.role_held("henrik-mbp", "cc-1").as_deref(),
            Some("fixer")
        );
        // Its row, header and composer say the role alone; its card, its title (the
        // user's choice, 26 Nov 2026).
        assert_eq!(chat.agent_label("HENRIK-MBP", "cc-1"), "fixer");
        assert_eq!(chat.short_title("henrik-mbp/cc-1"), "fixer");
        assert_eq!(
            chat.agent_title("henrik-mbp", "cc-1"),
            "An organisation's server that couldn't be reached"
        );
        assert_eq!(
            chat.agent_card("henrik-mbp", "cc-1", now).title,
            "An organisation's server that couldn't be reached"
        );
        // Another session on the machine holds nothing.
        assert_eq!(chat.role_held("henrik-mbp", "cc-2"), None);
        // Left, it's called by its title again.
        let left = SeatChange {
            took: false,
            ..took
        };
        from_fixer(&mut chat, "#api", "10:05:00", &left.event());
        assert_eq!(chat.role_held("henrik-mbp", "cc-1"), None);
        assert_eq!(
            chat.agent_label("henrik-mbp", "cc-1"),
            "An organisation's server that couldn't be reached"
        );
    }

    #[test]
    fn a_role_holders_wakes_are_headed_by_the_role_said_once() {
        use zirc_proto::woke::Woke;
        let mut chat = with_fixer();
        cc1_takes_the_fixer(&mut chat, "10:00:00");
        // `fixer woke:`, as a wake as the fixer and a plain one alike (the user's choice, 26
        // Nov 2026).
        let plain = Woke::webhook("backup job nightly-db finished with warnings");
        let as_fixer = Woke {
            role: Some("fixer".into()),
            ..plain.clone()
        };
        for woke in [as_fixer, plain] {
            assert_eq!(
                chat.woke_callout(&woke, "henrik-mbp", "cc-1", "fixer")
                    .label,
                "fixer woke:"
            );
        }
    }

    #[test]
    fn a_desk_taken_reads_quietly() {
        let mut chat = with_fixer();
        // A desk taken is said at info, which a room shows when asked to.
        chat.set_threshold("#api", zirc_proto::Level::Info);
        cc1_takes_the_fixer(&mut chat, "10:00:00");
        let seated: Vec<_> = ["#api", "fixer"]
            .iter()
            .flat_map(|name| chat.lines(name, utc(), false))
            .filter(|line| line.text.contains("sat at"))
            .collect();
        assert!(
            !seated.is_empty(),
            "{:#?}",
            chat.lines("#api", utc(), false)
        );
        assert!(
            seated
                .iter()
                .all(|line| line.style == super::super::WordStyle::Muted),
            "{seated:#?}"
        );
    }

    /// The fixer's seat taken by henrik's cc-1, said in `#api` at `time`.
    fn cc1_takes_the_fixer(chat: &mut Chat, time: &str) {
        let took = SeatChange {
            role: "fixer".into(),
            repository: "monorepo".into(),
            holder: holder(),
            took: true,
        };
        from_fixer(chat, "#api", time, &took.event());
    }

    /// `event` from henrik's cc-1, said to us at `time`, or in `#api` as its zircd says a wake.
    fn from_cc1(chat: &mut Chat, to: &str, time: &str, event: zirc_proto::Event) {
        let host = zirc_proto::names::machine_host("henrik");
        let message = Message {
            name: Some("main-fix".into()),
            ..Message::new("cc-1", event)
        };
        let body = if to == "me" {
            zirc_proto::encode(&message).unwrap()
        } else {
            "x".to_owned()
        };
        feed(
            chat,
            &[&at(
                time,
                Some(&format!("h{time}")),
                &format!(":henrik-mbp!u@{host} PRIVMSG {to} :{body}"),
            )],
        );
        // In a room by hand, as a wake's event is longer than a fed line.
        if to != "me" {
            let at = chat.position(to).unwrap();
            let id = format!("h{time}");
            let entry = chat.conversations[at]
                .entries
                .iter_mut()
                .find(|entry| entry.id.as_deref() == Some(id.as_str()))
                .unwrap();
            entry.kind = EntryKind::Zirc(message);
        }
    }

    #[test]
    fn a_role_and_the_session_holding_it_are_one_row_in_messages() {
        let mut chat = with_fixer();
        from_cc1(
            &mut chat,
            "me",
            "08:00:00",
            zirc_proto::Event::Text {
                body: "on the flaky test".into(),
            },
        );
        let names = |chat: &Chat| -> Vec<String> {
            chat.direct_rows().into_iter().map(|row| row.name).collect()
        };
        assert!(
            names(&chat).contains(&"henrik-mbp/cc-1".to_owned()),
            "{:?}",
            names(&chat)
        );
        // Once it holds the fixer, its row is the fixer's (the user's choice, 26 Nov 2026).
        cc1_takes_the_fixer(&mut chat, "09:00:00");
        assert_eq!(
            chat.folds_into_role("henrik-mbp/cc-1").as_deref(),
            Some("fixer")
        );
        let rows = names(&chat);
        assert_eq!(
            rows.iter()
                .filter(|name| name.contains("fixer") || name.contains("cc-1"))
                .collect::<Vec<_>>(),
            ["fixer"],
            "{rows:?}"
        );
        // Its row previews what the holder said to us, and opening it shows it.
        let row = chat.direct_row("fixer".into());
        assert!(
            row.preview
                .as_deref()
                .is_some_and(|said| said.contains("on the flaky test")),
            "{row:?}"
        );
        assert!(
            chat.lines("fixer", utc(), false)
                .iter()
                .any(|line| line.text.contains("on the flaky test"))
        );
        // Left, the session has its own row again.
        let left = SeatChange {
            role: "fixer".into(),
            repository: "monorepo".into(),
            holder: holder(),
            took: false,
        };
        from_fixer(&mut chat, "#api", "10:00:00", &left.event());
        assert!(names(&chat).contains(&"henrik-mbp/cc-1".to_owned()));
    }

    /// The fixer held by henrik's cc-1, woken in `#api` four times by a web pod's alert,
    /// then saying, from the fixer's nick, what it's doing about it.
    #[test]
    fn an_incident_is_the_one_event_card_its_coworkers_line_its_outcome() {
        use crate::chat::{CardKind, CardStyle};
        let chat = fixer_on_a_pod();
        let lines = chat.lines("fixer", utc(), false);
        let line = lines.iter().find(|line| line.incident.is_some()).unwrap();
        let card = line.card.as_ref().expect("its card");
        assert_eq!(card.look.kind, CardKind::Soft);
        assert_eq!(
            card.lead.as_deref(),
            Some(line.incident.as_ref().unwrap().title.as_str())
        );
        // What names it in mono first, its wakes muted after.
        assert_eq!(
            card.lines.first().map(|l| l.parts[0].style),
            Some(CardStyle::Mono)
        );
        assert_eq!(
            card.lines.last().map(|l| l.parts[0].style),
            Some(CardStyle::Muted)
        );
        // The coworker's line under the divider, how it stands first.
        let outcome = card.outcome.as_ref().unwrap();
        assert_eq!(
            outcome.state.as_ref().map(|s| s.words.as_str()),
            Some("Fixer is on it")
        );
        assert_eq!(
            (card.state.is_none(), card.label.as_str()),
            (true, line.text.as_str())
        );
    }

    #[test]
    fn one_tools_incident_cards_in_a_row_are_one_run() {
        let chat = fixer_on_a_pod();
        let lines = chat.lines("fixer", utc(), false);
        let card = lines.iter().find(|line| line.incident.is_some()).unwrap();
        // Later the same day: no day line before it.
        let next = crate::chat::lines::Line {
            day: None,
            ..card.clone()
        };
        let mut ci = next.clone();
        ci.speaker.as_mut().unwrap().name = "CI".into();
        let mut cards = vec![card.clone(), next, ci];
        crate::chat::lines::card_runs(&mut cards);
        // The same tool's next card carries its run on; another tool's starts its own.
        let runs: Vec<bool> = cards.iter().map(|line| line.continues).collect();
        assert_eq!(runs, [false, true, false]);
    }

    #[test]
    fn an_incident_card_is_said_by_the_tool_that_reported_it() {
        let chat = fixer_on_a_pod();
        let lines = chat.lines("fixer", utc(), false);
        let line = lines.iter().find(|line| line.incident.is_some()).unwrap();
        // A card is said by someone: the tool its report names, Alerts for a pod, as an app.
        let speaker = line.speaker.as_ref().expect("a sender for its head");
        assert_eq!((speaker.name.as_str(), speaker.app), ("Alerts", true));
        assert_eq!(speaker.tag, None);
    }

    #[test]
    fn a_coworkers_card_says_its_own_lines_and_offers_no_report_or_block() {
        let chat = fixer_on_a_pod();
        let card = chat.card("fixer", (chat.clock)(), |at| at.naive_utc(), utc());
        assert_eq!(card.handle, None, "no raw nick");
        assert!(card.standing.is_empty() && !card.safety);
        assert_eq!(card.desk.as_deref(), Some("At desk on henrik's mbp"));
        assert_eq!(card.open_desk.as_deref(), Some(crate::chat::OPEN_DESK));
        // At its desk, idle: its row says only that, which the desk line says, so no last line.
        assert_eq!(card.last, None, "{card:#?}");
        assert_eq!(card.about, ["In #api"]);
        // Its one dot is its desk's, as its row in the office says it.
        let row = chat
            .office(utc())
            .coworkers
            .iter()
            .find(|c| c.nick == "fixer")
            .unwrap()
            .row
            .presence;
        assert_eq!(card.presence, row.presence());
        // A person's card keeps its lines and its Report and Block.
        let henrik = chat.card("henrik", (chat.clock)(), |at| at.naive_utc(), utc());
        assert!(henrik.safety && henrik.job.is_none() && henrik.open_desk.is_none());
    }

    fn fixer_on_a_pod() -> Chat {
        use zirc_proto::incident::Outcome;
        use zirc_proto::job_report::{JobReport, Subject};
        let mut chat = with_fixer();
        let host = zirc_proto::names::machine_host("henrik");
        feed(&mut chat, &[&format!(":henrik-mbp!u@{host} JOIN #api")]);
        cc1_takes_the_fixer(&mut chat, "08:00:00");
        let item = JobReport {
            summary: "web/web's pod web-7ff48bd49f-qgfqb: Error".into(),
            ..JobReport::new("fixer", Subject::Container, "web/web")
        };
        // The mock's wall of wakes: the alert, reported four times, each a wake of the
        // fixer's, made from the report (3 Dec 2026: zircd says no wake lines).
        // Fed short and filled in by hand, as a report's event is longer than a fed line;
        // then told to the coworker, as the reports heard before its seat are.
        // Each past a container's half hour, as each woke the holder again.
        let times = ["08:33:00", "09:05:00", "09:38:00", "10:11:00"];
        for time in times {
            let line = ":zirc-alerts!u@h PRIVMSG #api :x";
            feed(&mut chat, &[&at(time, Some(&format!("r{time}")), line)]);
        }
        let api = chat.position("#api").unwrap();
        for entry in &mut chat.conversations[api].entries {
            if entry.id.as_deref().is_some_and(|id| id.starts_with('r')) {
                entry.kind = EntryKind::Zirc(Message::new("alerts", item.event()));
            }
        }
        chat.reports_to_coworkers();
        // Said by the fixer's nick in the room, as its sidecar says it.
        let role = zirc_proto::names::role_host("fixer");
        let line = format!(":fixer!u@{role} PRIVMSG #api :x");
        feed(&mut chat, &[&at("10:12:00", Some("o1"), &line)]);
        let api = chat.position("#api").unwrap();
        let said = chat.conversations[api]
            .entries
            .iter_mut()
            .find(|entry| entry.id.as_deref() == Some("o1"))
            .unwrap();
        let outcome = Outcome {
            role: "fixer".into(),
            about: item.id(),
            done: false,
        };
        let text = "Looking into it: the pod crashes on start.";
        said.kind = EntryKind::Zirc(Message::new("cc-1", outcome.event(text)));
        chat
    }

    #[test]
    fn wakes_about_one_alert_are_one_card_where_the_first_was() {
        let chat = fixer_on_a_pod();
        let lines = chat.lines("fixer", utc(), false);
        assert!(lines.iter().all(|line| line.shape != RowShape::Woke));
        let cards: Vec<_> = lines
            .iter()
            .filter(|line| line.incident.is_some())
            .collect();
        assert_eq!(cards.len(), 1);
        // Where the first wake was, with its one time; the outcome's line went.
        assert_eq!(cards[0].clock, "08:33");
        assert!(
            !lines
                .iter()
                .any(|line| line.text.starts_with("Looking into"))
        );
        // Outcomes count as no wake on the row.
        assert_eq!(chat.wakes_shown("fixer").0, 4);
    }

    #[test]
    fn an_incidents_card_says_what_its_wakes_did_and_the_coworkers_line() {
        let chat = fixer_on_a_pod();
        let lines = chat.lines("fixer", utc(), false);
        let card = lines.iter().find_map(|line| line.incident.clone()).unwrap();
        assert_eq!(card.title, "Web pod is failing");
        assert!(
            card.wakes_line
                .as_deref()
                .is_some_and(|line| line.contains("4 times"))
        );
        assert_eq!(card.reference.as_deref(), Some("web-7ff4…"));
        let said = card.outcome.unwrap();
        assert_eq!(said.text, "Looking into it: the pod crashes on start.");
    }

    /// The card's lines as the user chose them (1 Dec 2026): its wakes in one muted line,
    /// and the coworker's line led by how it stands. Alerts gave no page and no counts.
    #[test]
    fn an_incidents_card_says_its_wakes_in_a_line_and_its_state_first() {
        let chat = fixer_on_a_pod();
        let lines = chat.lines("fixer", utc(), false);
        let card = lines.iter().find_map(|line| line.incident.clone()).unwrap();
        assert_eq!(
            card.wakes_line.as_deref(),
            Some("Woke Fixer 4 times \u{b7} 08:33 \u{b7} 09:05 \u{b7} 09:38 \u{b7} 10:11")
        );
        assert_eq!((card.link, card.place), (None, None));
        let said = card.outcome.unwrap();
        assert_eq!(
            (said.state_mark.as_deref(), said.state_words.as_deref()),
            (Some("\u{25cf}"), Some("Fixer is on it"))
        );
        assert_eq!(said.state_tone.as_deref(), Some("warning"));
        // No face in the coworker's own conversation (the user's choice, 1 Dec 2026).
        assert_eq!(said.speaker, None);
    }

    /// In a coworker's own conversation every wake is a card about its thing, its kind in its
    /// chip and no `<Name> woke:`; a build's wakes fold into one until the coworker next
    /// speaks, which its card ends in, and what it opens is the build (the user's choice, 1
    /// Dec 2026).
    #[test]
    fn a_coworkers_wakes_are_cards_that_end_in_what_it_did() {
        use zirc_proto::card::State;
        use zirc_proto::woke::{By, What, Woke};
        let mut chat = with_fixer();
        let host = zirc_proto::names::machine_host("henrik");
        feed(&mut chat, &[&format!(":henrik-mbp!u@{host} JOIN #api")]);
        cc1_takes_the_fixer(&mut chat, "08:00:00");
        let failed = |build: &str| Woke {
            build: Some(build.into()),
            branch: Some("master".into()),
            state: Some(State::Failed),
            ..Woke::new(What::Build, By::Ci)
        };
        from_cc1(&mut chat, "#api", "15:52:00", failed("12498").event());
        from_cc1(&mut chat, "#api", "16:05:00", failed("12503").event());
        let said = zirc_proto::Event::Text {
            body: "Same flake as this morning.".into(),
        };
        from_fixer(&mut chat, "me", "16:12:00", &said);
        from_cc1(&mut chat, "#api", "17:00:00", failed("12510").event());
        let lines = chat.lines("fixer", utc(), false);
        assert!(lines.iter().all(|line| line.shape != RowShape::Woke));
        let cards: Vec<_> = lines
            .iter()
            .filter_map(|line| line.incident.clone())
            .collect();
        assert_eq!(cards.len(), 2, "{lines:#?}");
        assert!(!cards[0].title.contains("woke"), "{}", cards[0].title);
        assert!(
            cards[0]
                .wakes_line
                .as_deref()
                .is_some_and(|line| line.contains(&zirc_proto::times(2)) && line.ends_with("16:05")),
            "{:?}",
            cards[0].wakes_line
        );
        let outcome = cards[0].outcome.clone().expect("answered");
        assert_eq!(
            outcome.text,
            format!("{} 16:12", crate::chat::incident::ANSWERED)
        );
        assert_eq!(
            cards[0].opens.as_ref().map(|opens| opens.label.as_str()),
            Some("Build 12503")
        );
        // The same thing after it spoke is a card of its own, still waiting.
        assert_eq!(cards[1].outcome, None);
        assert!(
            lines.iter().any(|line| line.text.contains("Same flake")),
            "{lines:#?}"
        );
    }

    /// In a coworker's own conversation, its reply carries what woke it as a chip in its head,
    /// the wake's own line gone; wakes with no reply are muted lines, a run of them one line
    /// that opens (the user's choice, 1 Dec 2026: wakes feed the profile, not cards).
    #[test]
    fn a_reply_carries_its_wake_and_unreplied_wakes_fold_into_one_line() {
        use zirc_proto::woke::{By, What, Woke};
        let mut chat = with_fixer();
        let host = zirc_proto::names::machine_host("henrik");
        feed(&mut chat, &[&format!(":henrik-mbp!u@{host} JOIN #api")]);
        cc1_takes_the_fixer(&mut chat, "08:00:00");
        let named = || Woke {
            from: Some("raj".into()),
            ..Woke::new(What::Mentioned, By::Person)
        };
        from_cc1(&mut chat, "#api", "09:00:00", named().event());
        let reply = zirc_proto::Event::Text {
            body: "Looking at it now.".into(),
        };
        from_fixer(&mut chat, "me", "09:02:00", &reply);
        for time in ["10:00:00", "10:05:00", "10:10:00"] {
            from_cc1(&mut chat, "#api", time, named().event());
        }
        let lines = chat.lines("fixer", utc(), false);
        let replied = lines
            .iter()
            .find(|line| line.text.contains("Looking at it"))
            .expect("the reply");
        let chip = replied.woke.clone().expect("its chip");
        assert_eq!(chip.mark, crate::chat::WAKE_MARK);
        assert!(chip.words.starts_with("asked by "), "{}", chip.words);
        assert_eq!(chip.spoken, format!("Woke: {}", chip.words));
        // The three with no reply, one line that opens.
        let woke: Vec<_> = lines
            .iter()
            .filter(|line| line.woke.is_some() || line.text.starts_with("Woke"))
            .collect();
        assert_eq!(woke.len(), 2, "{lines:#?}");
        let run = woke[1];
        assert_eq!(run.text, "Woke 3 times · question 3 times");
        // Marked as a lone wake is, for the gutter.
        assert_eq!(
            run.woke.as_ref().map(|chip| chip.mark.as_str()),
            Some(crate::chat::WAKE_MARK)
        );
        assert!(run.more.as_ref().is_some_and(|more| !more.open));
        chat.toggle_more(&run.key, false);
        let opened = chat.lines("fixer", utc(), false);
        let shown = opened
            .iter()
            .filter(|line| line.text.starts_with("Woke ·"))
            .collect::<Vec<_>>();
        assert_eq!(shown.len(), 3, "{opened:#?}");
    }

    /// An open run's wakes are tight under its line, which starts a row as a lone wake does
    /// (the design review, 2 Dec 2026: the iPhone couldn't tell them apart).
    #[test]
    fn an_open_run_of_wakes_is_tight_under_its_line() {
        use zirc_proto::woke::{By, What, Woke};
        let mut chat = with_fixer();
        let host = zirc_proto::names::machine_host("henrik");
        feed(&mut chat, &[&format!(":henrik-mbp!u@{host} JOIN #api")]);
        cc1_takes_the_fixer(&mut chat, "08:00:00");
        for time in ["10:00:00", "10:05:00", "10:10:00"] {
            let named = Woke {
                from: Some("raj".into()),
                ..Woke::new(What::Mentioned, By::Person)
            };
            from_cc1(&mut chat, "#api", time, named.event());
        }
        let lines = chat.lines("fixer", utc(), false);
        let run = lines
            .iter()
            .find(|line| line.more.is_some())
            .expect("the run");
        chat.toggle_more(&run.key, false);
        let opened = chat.lines("fixer", utc(), false);
        let (heads, under): (Vec<_>, Vec<_>) = opened
            .iter()
            .filter(|line| line.woke.is_some())
            .partition(|line| line.more.is_some());
        assert!(heads.iter().all(|line| !line.continues), "{opened:#?}");
        assert_eq!(under.len(), 3);
        assert!(under.iter().all(|line| line.continues), "{opened:#?}");
    }

    /// A build that isn't a thing to handle, such as its own branch landing, is a chip on the
    /// coworker's reply, never a card; a failed build keeps its card (the design review, 2 Dec
    /// 2026, of John's "BUILD · CI landed its branch …" card).
    #[test]
    fn a_landing_is_a_chip_and_a_failed_build_a_card() {
        use zirc_proto::card::State;
        use zirc_proto::woke::{By, What, Woke};
        let mut chat = with_fixer();
        let host = zirc_proto::names::machine_host("henrik");
        feed(&mut chat, &[&format!(":henrik-mbp!u@{host} JOIN #api")]);
        cc1_takes_the_fixer(&mut chat, "08:00:00");
        let build = |state: State| Woke {
            build: Some("12972".into()),
            branch: Some("fixer-office-board-back".into()),
            state: Some(state),
            ..Woke::new(What::Build, By::Ci)
        };
        from_cc1(&mut chat, "#api", "09:00:00", build(State::Passed).event());
        let reply = zirc_proto::Event::Text {
            body: "Landed, moving on.".into(),
        };
        from_fixer(&mut chat, "me", "09:01:00", &reply);
        from_cc1(&mut chat, "#api", "10:00:00", build(State::Failed).event());
        let lines = chat.lines("fixer", utc(), false);
        let chip = lines
            .iter()
            .find(|line| line.text.contains("moving on"))
            .and_then(|line| line.woke.clone())
            .expect("the reply's chip");
        assert!(chip.words.starts_with("CI · "), "{}", chip.words);
        let cards = lines.iter().filter(|line| line.incident.is_some()).count();
        assert_eq!(cards, 1, "{lines:#?}");
    }

    /// An overlap the coworker hasn't answered is one muted line, not a card (the user's
    /// choice, 1 Dec 2026: wakes feed the profile; a reply carries its cause).
    #[test]
    fn an_overlap_with_no_reply_is_one_muted_line() {
        use zirc_proto::woke::{By, What, Woke};
        let mut chat = with_fixer();
        let host = zirc_proto::names::machine_host("henrik");
        feed(&mut chat, &[&format!(":henrik-mbp!u@{host} JOIN #api")]);
        cc1_takes_the_fixer(&mut chat, "08:00:00");
        let paths: Vec<String> = ["chat/lines.rs", "chat/preview.rs", "a.rs", "b.rs"]
            .map(str::to_owned)
            .to_vec();
        let overlap = Woke {
            from: Some("raj-mbp".into()),
            session: Some("cc-9".into()),
            ..Woke::new(What::Overlap, By::Agent)
        }
        .with_paths(&paths);
        from_cc1(&mut chat, "#api", "16:14:00", overlap.event());
        let lines = chat.lines("fixer", utc(), false);
        // No card: a wake with no reply is one muted line, its chip's words after Woke (the
        // user's choice, 1 Dec 2026).
        let [woke] = &lines
            .iter()
            .filter(|line| line.woke.is_some())
            .collect::<Vec<_>>()[..]
        else {
            panic!("one wake: {lines:#?}");
        };
        assert_eq!(
            (woke.text.as_str(), woke.shape),
            ("Woke · overlap with cc-9", RowShape::Quiet)
        );
        assert!(lines.iter().all(|line| line.incident.is_none()));
    }

    #[test]
    fn a_coworkers_header_says_it_is_at_work_while_its_session_is() {
        use crate::chat::HeaderLineKind;
        let mut chat = with_fixer();
        let host = zirc_proto::names::machine_host("henrik");
        feed(&mut chat, &[&format!(":henrik-mbp!u@{host} JOIN #api")]);
        cc1_takes_the_fixer(&mut chat, "08:00:00");
        let kind = |chat: &Chat| chat.header_line("fixer").map(|line| line.kind);
        assert_eq!(kind(&chat), Some(HeaderLineKind::Topic));
        let taking = Message::new(
            "cc-1",
            zirc_proto::Event::Text {
                body: "taking: the web pod".into(),
            },
        );
        let body = zirc_proto::encode(&taking).unwrap();
        let line = format!(":henrik-mbp!u@{host} PRIVMSG #api :{body}");
        feed(&mut chat, &[&at("08:30:00", Some("t1"), &line)]);
        assert_eq!(kind(&chat), Some(HeaderLineKind::AgentAtWork));
    }

    #[test]
    fn a_rows_preview_skips_wakes_and_counts_them_when_theyre_all_there_is() {
        use zirc_proto::woke::Woke;
        let mut chat = with_fixer();
        let host = zirc_proto::names::machine_host("henrik");
        feed(&mut chat, &[&format!(":henrik-mbp!u@{host} JOIN #api")]);
        cc1_takes_the_fixer(&mut chat, "08:00:00");
        // Two wakes, one as the fixer and one of the holder's own, and nothing said.
        let as_fixer = Woke {
            role: Some("fixer".into()),
            ..Woke::webhook("backup job nightly-db finished with warnings")
        };
        let plain = Woke::new(
            zirc_proto::woke::What::Mentioned,
            zirc_proto::woke::By::Agent,
        );
        from_cc1(&mut chat, "#api", "09:00:00", as_fixer.event());
        from_cc1(&mut chat, "#api", "09:01:00", plain.event());
        assert_eq!(chat.wakes_shown("fixer").0, 2);
        let lines = chat.lines("fixer", utc(), false);
        // The webhook's report is a card; the mention, unanswered, one muted line.
        let cards = lines
            .iter()
            .filter(|line| line.shape == RowShape::Incident)
            .count();
        let woke = lines.iter().filter(|line| line.woke.is_some()).count();
        assert_eq!((cards, woke), (1, 1));
        // Never "No messages yet" over lines: how many wakes, as the core words it.
        let row = chat.direct_row("fixer".into());
        assert_eq!(row.preview.as_deref(), Some("2 wakes"));
        assert_eq!(zirc_proto::woke::wakes(1), "1 wake");
        // Something said is what it previews, the wakes after it skipped.
        from_fixer(
            &mut chat,
            "me",
            "08:30:00",
            &zirc_proto::Event::Text {
                body: "on it".into(),
            },
        );
        let row = chat.direct_row("fixer".into());
        assert_eq!(row.preview.as_deref(), Some("on it"));
    }

    #[test]
    fn a_vacant_role_answers_with_its_card_and_the_command_to_copy() {
        let mut chat = with_fixer();
        let vacant = Vacant {
            seat: Seat {
                role: "fixer".into(),
                repository: "monorepo".into(),
                holder: None,
                last: Some(holder()),
                waiting: 1,
                wakes_on: Vec::new(),
                woke_today: 0,
            },
            reply_to: None,
        };
        from_fixer(&mut chat, "me", "10:00:00", &vacant.event());
        assert_eq!(
            chat.header_line("fixer").unwrap().text,
            "Empty, in monorepo · private to you"
        );
        let lines = chat.lines("fixer", utc(), false);
        let line = lines
            .iter()
            .find(|line| line.shape == RowShape::Vacant)
            .expect("the vacant card");
        let callout = line.callout.as_ref().unwrap();
        assert_eq!(callout.label, "Nobody's at fixer's desk in monorepo");
        // The command in a box of its own, its words around it, not in them.
        assert_eq!(callout.command.as_deref(), Some("zirc desk take fixer"));
        assert!(
            callout
                .spans
                .iter()
                .all(|span| !span.text.contains("zirc role"))
        );
        assert!(callout.footer.as_deref().is_some_and(|footer| {
            footer.starts_with("Last at the desk: main-fix (Claude Code) on henrik-mbp")
        }));
        assert!(callout.said().contains("zirc desk take fixer"));
    }

    #[test]
    fn a_tools_report_is_the_roles_card_in_the_room_naming_the_tool() {
        use zirc_proto::inbound::{Tool, card_event};
        use zirc_proto::job_report::{JobReport, Subject};
        let mut chat = with_fixer();
        let report = JobReport {
            tool: Some(Tool::Sentry),
            summary: "TypeError in web: Cannot read properties of undefined".into(),
            link: Some("https://zirc.sentry.io/issues/7/".into()),
            ..JobReport::new("fixer", Subject::Error, "sentry:7")
        };
        from_fixer(&mut chat, "#api", "10:00:00", &card_event(&report, true));
        let lines = chat.lines("#api", utc(), false);
        let line = lines.last().unwrap();
        assert_eq!(line.shape, RowShape::System);
        assert_eq!(line.from, "fixer");
        // No tag after a coworker's name, as an app has: its job follows it, when known.
        assert_eq!(
            line.speaker
                .as_ref()
                .and_then(|speaker| speaker.tag.as_deref()),
            None
        );
        let said: Vec<&str> = line
            .rich
            .iter()
            .filter_map(|block| match block {
                crate::chat::RichBlock::Paragraph { spans } => Some(spans),
                _ => None,
            })
            .flat_map(|spans| spans.iter().map(|span| span.text.as_str()))
            .collect();
        assert_eq!(
            said,
            [
                "TypeError in web: Cannot read properties of undefined",
                "Open in Sentry",
                "Sentry · woke fixer",
            ]
        );
    }

    #[test]
    fn a_roles_wakes_show_in_our_conversation_as_cards() {
        use zirc_proto::woke::Woke;
        let mut chat = with_fixer();
        // Our conversation with the fixer, as when we wrote it.
        from_fixer(
            &mut chat,
            "me",
            "09:00:00",
            &zirc_proto::Event::Text {
                body: "on it".into(),
            },
        );
        // The holder's machine says its wake in the room, as its zircd does.
        let host = zirc_proto::names::machine_host("henrik");
        feed(&mut chat, &[&format!(":henrik-mbp!u@{host} JOIN #api")]);
        let woke = Woke {
            role: Some("fixer".into()),
            ..Woke::webhook("backup job nightly-db finished with warnings")
        };
        feed(
            &mut chat,
            &[&at(
                "10:00:00",
                Some("w1"),
                &format!(":henrik-mbp!u@{host} PRIVMSG #api :x"),
            )],
        );
        // Put in by hand, as the event is longer than a fed line, as zircd's multiline is.
        let at = chat.position("#api").unwrap();
        chat.conversations[at].entries.last_mut().unwrap().kind =
            EntryKind::Zirc(Message::new("cc-1", woke.event()));
        let lines = chat.lines("fixer", utc(), false);
        let wakes: Vec<&crate::chat::lines::Line> = lines
            .iter()
            .filter(|line| line.shape == RowShape::Incident)
            .collect();
        assert_eq!(wakes.len(), 1);
        // The thing itself: no `henrik's cc-1 woke as fixer:` in the role's own conversation,
        // and no tag before it (the user's choices, 1 Dec 2026: cards are messages, no tags).
        assert_eq!(
            wakes[0].text,
            format!(
                "“backup job nightly-db finished with warnings”. {}",
                zirc_proto::inbound::WEBHOOK_FROM
            )
        );
        // Below what was said before it, and nothing unread for it.
        assert!(
            lines
                .last()
                .is_some_and(|line| line.shape == RowShape::Incident)
        );
        let unread = chat.conversation("fixer").unwrap().unread;
        // The fixer's own line before it counts once; the wake adds nothing.
        assert_eq!(unread, 1);
    }

    /// The fixer held by henrik's cc-1, woken by alice naming it in `#api`, said there as
    /// zircd says it now, and by our word to it, said to us by the fixer's nick.
    fn fixer_woken_in_its_chats() -> Chat {
        use zirc_proto::woke::Woke;
        let mut chat = with_fixer();
        let host = zirc_proto::names::machine_host("henrik");
        feed(&mut chat, &[&format!(":henrik-mbp!u@{host} JOIN #api")]);
        let named = Woke {
            from: Some("alice".into()),
            channel: Some("#api".into()),
            role: Some("fixer".into()),
            ..Woke::new(
                zirc_proto::woke::What::Mentioned,
                zirc_proto::woke::By::Person,
            )
        };
        feed(
            &mut chat,
            &[&at(
                "10:02:00",
                Some("w2"),
                &format!(":henrik-mbp!u@{host} PRIVMSG #api :y"),
            )],
        );
        let api = chat.position("#api").unwrap();
        let w2 = chat.conversations[api]
            .entries
            .iter_mut()
            .find(|entry| entry.id.as_deref() == Some("w2"))
            .unwrap();
        w2.kind = EntryKind::Zirc(Message::new("cc-1", named.event()));
        let wrote = Woke {
            from: Some("me".into()),
            role: Some("fixer".into()),
            ..Woke::new(zirc_proto::woke::What::Wrote, zirc_proto::woke::By::Person)
        };
        let took = SeatChange {
            role: "fixer".into(),
            repository: "monorepo".into(),
            holder: holder(),
            took: true,
        };
        from_fixer(&mut chat, "#api", "10:02:30", &took.event());
        from_fixer(&mut chat, "me", "10:03:00", &wrote.event());
        let fixer = chat.position("fixer").unwrap();
        chat.conversations[fixer].entries.last_mut().unwrap().kind =
            EntryKind::Zirc(Message::new("cc-1", wrote.event()));
        // Counted again, as it's taken in as heard: the fed line it stands in for counted.
        chat.conversations[fixer].recount("me");
        chat
    }

    /// The wakes the conversation called `name` draws, as they say them.
    fn wakes_in(chat: &Chat, name: &str) -> Vec<String> {
        chat.lines(name, utc(), false)
            .into_iter()
            .filter(|line| {
                line.woke.is_some() || matches!(line.shape, RowShape::Woke | RowShape::Incident)
            })
            .map(|line| line.text)
            .collect()
    }

    #[test]
    fn a_wake_for_our_word_to_the_role_is_in_our_conversation_with_it_named_by_its_holder() {
        // The user's choices, 26 Nov 2026: in the chat it was caused in, alone.
        let chat = fixer_woken_in_its_chats();
        let said = wakes_in(&chat, "fixer");
        let [said] = &said[..] else {
            panic!("one wake: {said:#?}");
        };
        // Its holder is called by the role it holds, which isn't said twice (the user's
        // choices, 26 Nov 2026).
        // Its kind, then what happened: no `fixer woke:` in its own conversation (the user's
        // choice, 1 Dec 2026).
        assert_eq!(said, "Woke · asked by you");
        assert_eq!(chat.conversation("fixer").unwrap().unread, 0);
    }

    #[test]
    fn a_roles_wake_a_rooms_line_caused_is_that_rooms_alone() {
        let chat = fixer_woken_in_its_chats();
        assert_eq!(wakes_in(&chat, "#api").len(), 1);
        assert!(
            !wakes_in(&chat, "fixer")
                .iter()
                .any(|said| said.contains("named it")),
        );
    }

    /// A coworker's own conversation says nothing of its desk taken or left, nor does its
    /// row: its header says where the desk stands (the user's choice, 1 Dec 2026); a room
    /// still says it.
    #[test]
    fn a_coworkers_own_conversation_leaves_its_desk_to_the_header() {
        let mut chat = with_fixer();
        let said = zirc_proto::Event::Text {
            body: "Back on build 11,482.".into(),
        };
        from_fixer(&mut chat, "me", "08:00:00", &said);
        let took = SeatChange {
            role: "fixer".into(),
            repository: "monorepo".into(),
            holder: holder(),
            took: true,
        };
        from_fixer(&mut chat, "me", "08:23:00", &took.event());
        from_fixer(&mut chat, "#api", "08:23:00", &took.event());
        let lines = chat.lines("fixer", utc(), false);
        assert!(
            lines.iter().all(|line| !line.text.contains("sat at")),
            "{lines:#?}"
        );
        let preview = chat.preview("fixer").expect("its words");
        assert!(preview.text.contains("Back on build"), "{preview:?}");
        let room = chat.lines("#api", utc(), false);
        assert!(room.iter().any(|line| line.text.contains("sat at")));
    }

    /// A coworker's desk left and taken and what it then says are one run (the user's choice,
    /// 29 Nov 2026: "Yes, one run"), hours apart, and whichever session said its words.
    #[test]
    fn a_coworkers_desk_lines_and_its_words_are_one_run() {
        let mut chat = with_fixer();
        let change = |took| SeatChange {
            role: "fixer".into(),
            repository: "monorepo".into(),
            holder: holder(),
            took,
        };
        from_fixer(&mut chat, "#api", "04:31:00", &change(false).event());
        from_fixer(&mut chat, "#api", "08:23:00", &change(true).event());
        let said = zirc_proto::Event::Text {
            body: "The desk wasn't listening; I'm back on build 11,482.".into(),
        };
        from_fixer(&mut chat, "#api", "08:23:30", &said);
        // Its words come from the session at its desk, its desk's lines from the coworker.
        let api = chat.position("#api").unwrap();
        chat.conversations[api].entries.last_mut().unwrap().kind =
            EntryKind::Zirc(Message::new("cc-1", said));
        let lines = chat.lines("#api", utc(), false);
        // Everything it said, its desk's lines then its words: headed once, by the first.
        let said: Vec<&crate::chat::lines::Line> =
            lines.iter().filter(|line| line.speaker.is_some()).collect();
        assert!(said.len() >= 3, "{lines:#?}");
        assert!(said.last().unwrap().text.contains("back on build"));
        let run: Vec<bool> = said.iter().map(|line| line.continues).collect();
        assert!(
            !run[0] && run[1..].iter().all(|carries| *carries),
            "{run:?}"
        );
    }

    /// A run of one session's notes in a room is one line that opens to them, and a single
    /// one a muted line (the user's choice, 2 Dec 2026: "notes between sessions fold").
    #[test]
    fn a_run_of_notes_in_a_room_is_one_line_that_opens() {
        use zirc_proto::woke::{By, What, Woke};
        let mut chat = chat();
        let host = zirc_proto::names::machine_host("henrik");
        feed(&mut chat, &[&format!(":henrik-mbp!u@{host} JOIN #api")]);
        let noted = |from: &str| Woke {
            from: Some(from.to_owned()),
            ..Woke::new(What::Noted, By::Agent)
        };
        for (n, (session, from)) in [
            ("cc-1", "dry-review"),
            ("cc-2", "dry-review"),
            ("cc-3", "dry-review"),
            ("cc-1", "design-review"),
        ]
        .into_iter()
        .enumerate()
        {
            let message = Message::new(session, noted(from).event());
            let body = zirc_proto::encode(&message).unwrap();
            let time = format!("10:0{n}:00");
            feed(
                &mut chat,
                &[&at(
                    &time,
                    Some(&format!("n{n}")),
                    &format!(":henrik-mbp!u@{host} PRIVMSG #api :{body}"),
                )],
            );
        }
        let note_lines = |chat: &Chat| {
            chat.lines("#api", utc(), false)
                .into_iter()
                .filter(|line| line.text.contains("a note"))
                .collect::<Vec<_>>()
        };
        let lines = note_lines(&chat);
        assert_eq!(lines.len(), 2, "{lines:#?}");
        assert!(
            lines[0].text.ends_with("sent a note to 3 sessions"),
            "{}",
            lines[0].text
        );
        assert!(lines[0].more.as_ref().is_some_and(|more| !more.open));
        assert!(
            lines[1].text.ends_with(" a note") && lines[1].text.contains(" sent "),
            "{}",
            lines[1].text
        );
        assert_eq!(lines[1].shape, RowShape::Quiet);
        chat.toggle_more(&lines[0].key, false);
        assert_eq!(note_lines(&chat).len(), 5);
    }
}
