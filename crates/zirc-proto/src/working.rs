//! How each machine's agent sessions stand now, for a reader that isn't in the organisation's
//! channels, zirc.dev's dashboard, through the tenant's sidecar, and for an app that has just
//! joined them, through its content API ([`Standing::machines`]). A machine says which of its
//! sessions are online and which away ([`crate::session::Live`]) in the channels, live only;
//! it tells the tenant's recorder the same ([`crate::activity::RECORDER`]), again every
//! [`TELL_EVERY_SECS`], and the sidecar answers what it last heard at [`PATH`]: each session
//! online or away, in words, which for one away with messages waiting are the ones every
//! app says ([`crate::session::not_listening`]), with what its card says it's working on and
//! its tool, which the machine tells the recorder too. Nothing a session said in a message.
//!
//! What each worktree is changing is kept there too ([`Kept`]): a machine tells the recorder
//! each worktree's working set as it changes, and its whole sets again every
//! [`TELL_EVERY_SECS`], and says only what changed in the channels, never everything again to
//! whoever joins. Re-said to every newcomer, a busy machine's sets were some 250 lines, 12 s at
//! the 20 a second a server lets one connection send, and the in-flight tree waited for the
//! last (the user's choice, 2 Dec 2026). An app takes them with the sessions, in one request;
//! a machine whose session starts changing files asks for the others' then.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::session::{Live, SessionCard};

/// The sidecar's endpoint for how the sessions stand now: `GET`, a [`Standing`].
pub const PATH: &str = "/v1/sessions";

/// How often a machine tells the recorder its live list again though nothing changed, in
/// seconds: a recorder that started since hears it within this.
pub const TELL_EVERY_SECS: u64 = 5 * 60;

/// How long what a machine last told the recorder is taken as how it stands, in seconds:
/// two tellings and a little. After that its sessions aren't said to be anything.
pub const STALE_SECS: u64 = 2 * TELL_EVERY_SECS + 60;

/// One agent session as its machine last said it stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "SessionStanding")]
pub struct Session {
    /// Its machine's account.
    pub machine: String,
    /// The session's id.
    pub session: String,
    /// Its short name, as its card says: `tls-rotation`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// What it's working on, as its card says: the title its agent tool shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    /// The agent tool it runs in, as people read it ([`crate::tool_said`]): `Claude Code`,
    /// or `agent` where its machine can't tell.
    pub tool: String,
    /// What it's called, leading wherever it's shown ([`crate::session::agent_title`]): its
    /// title, else its short name, else its id.
    pub called: String,
    /// Its handle, the small second line under [`Session::called`]
    /// ([`crate::session::agent_handle`]): `tls-rotation`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub handle: Option<String>,
    /// Whether a `zirc watch` of its is open: a message reaches it at once.
    pub online: bool,
    /// How many messages from people wait for it, when it's away.
    pub waiting: u32,
    /// When its last watch closed, in seconds since the epoch, while it's away: what the
    /// office's hot desks fold it by ([`crate::hot_desks::in_office`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub away_since: Option<u64>,
    /// Whether a request of its waits for its person's answer ([`crate::request::waiting`]).
    pub asking: bool,
    /// How it stands in words: [`ONLINE`], [`AWAY`], or, away with messages waiting, what
    /// every app says ([`crate::session::not_listening`]): `Not listening for 17 min · 1
    /// message waiting`.
    pub says: String,
    /// It in one line, where a line names it ([`line`]): `Rotate the TLS certificates · Claude Code ·
    /// listening`.
    pub line: String,
}

/// What a session with a watch open is said to be.
pub const ONLINE: &str = "Online";

/// What a session online is said to be while a request of its waits for its person's answer
/// ([`crate::request::waiting`]), in place of [`ONLINE`].
pub const WAITING_FOR_ANSWER: &str = "Waiting for your answer";

/// What a session with no watch open, and nothing waiting for it, is said to be.
pub const AWAY: &str = "Away";

/// What a person's agent is said to be doing while a watch of its is open, where a line names
/// it rather than a column: `tls-rotation · Claude Code · listening`.
pub const LISTENING: &str = "listening";

/// A session in a line, where a line names it: what it's called ([`Session::called`]), its
/// tool and, online, [`LISTENING`], or how it stands away: `Rotate the TLS certificates ·
/// Claude Code · listening`.
#[must_use]
pub fn line(session: &Session) -> String {
    let standing = if session.online {
        LISTENING
    } else {
        session.says.as_str()
    };
    [session.called.as_str(), session.tool.as_str(), standing].join(" · ")
}

/// What [`PATH`] answers: every session the machines connected now said online or away.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "SessionsStanding")]
pub struct Standing {
    /// Each session, by machine, then by session.
    pub sessions: Vec<Session>,
    /// Each worktree's working set as its machine last told the recorder, by machine, then
    /// repository and worktree.
    #[serde(default)]
    pub working: Vec<Kept>,
}

/// One worktree's working set as its machine last told the recorder ([`crate::Event::Working`],
/// said alone, [`crate::ALONE`]): what it changes, and its own commits that haven't landed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(optional_fields, rename = "KeptWorkingSet")]
pub struct Kept {
    /// The machine's account, which is its nick.
    pub machine: String,
    /// The repository it's of ([`crate::Message::repo`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    /// Whose it is: a session, or [`crate::NO_SESSION`].
    pub session: String,
    /// The worktree's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<String>,
    /// Its branch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// What its work is built on, as a working set says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    /// The paths with uncommitted changes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<String>,
    /// The paths its own commits change, beyond [`Kept::paths`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub committed: Vec<String>,
}

impl Kept {
    /// Takes in `message`, a part of a worktree's set `machine` told the recorder, into `kept`:
    /// one not `continued` replaces that worktree's set, one `continued` adds to it, and one
    /// that leaves it nothing removes it. Anything but a set said alone is left out.
    pub fn take(kept: &mut Vec<Self>, machine: &str, message: &crate::Message) {
        let crate::Event::Working {
            paths,
            continued,
            worktree,
            branch,
            part,
            base,
            committed,
        } = &message.event
        else {
            return;
        };
        if *part != Some(crate::ALONE) {
            return;
        }
        let at = kept.iter().position(|set| {
            set.machine.eq_ignore_ascii_case(machine)
                && set.repo == message.repo
                && set.worktree == *worktree
                && set.branch == *branch
        });
        let at = match at {
            Some(at) if *continued => at,
            _ => {
                let fresh = Self {
                    machine: machine.to_lowercase(),
                    repo: message.repo.clone(),
                    session: message.session.clone(),
                    worktree: worktree.clone(),
                    branch: branch.clone(),
                    ..Self::default()
                };
                if let Some(at) = at {
                    kept[at] = fresh;
                    at
                } else {
                    kept.push(fresh);
                    kept.len() - 1
                }
            }
        };
        let set = &mut kept[at];
        set.paths.extend(paths.iter().cloned());
        set.committed.extend(committed.iter().cloned());
        if base.is_some() {
            set.base.clone_from(base);
        }
        // One that says only what it's built on has its paths in the parts that follow.
        kept.retain(|set| !set.paths.is_empty() || !set.committed.is_empty() || set.base.is_some());
    }

    /// The working set it is, said alone, as its machine said it: what a reader takes in as
    /// though it heard it in the channels.
    #[must_use]
    pub fn message(&self) -> crate::Message {
        crate::Message {
            repo: self.repo.clone(),
            ..crate::Message::new(
                self.session.clone(),
                crate::Event::Working {
                    paths: self.paths.clone(),
                    continued: false,
                    worktree: self.worktree.clone(),
                    branch: self.branch.clone(),
                    part: Some(crate::ALONE),
                    base: self.base.clone(),
                    committed: self.committed.clone(),
                },
            )
        }
    }
}

/// How the sessions stand at `now` (seconds since the epoch), by what each machine last said
/// (`machines`, by account), with what each card says (`cards`) and those with a request
/// waiting for their person (`asking`, by machine and session). A session in neither of a machine's lists has been away longer
/// than an app keeps it, and isn't here.
#[must_use]
pub fn standing(
    machines: &BTreeMap<String, Live>,
    cards: &BTreeMap<(String, String), SessionCard>,
    asking: &BTreeSet<(String, String)>,
    now: u64,
) -> Standing {
    let asks =
        |machine: &str, session: &str| asking.contains(&(machine.to_owned(), session.to_owned()));
    let named = |machine: &str, session: &str| {
        let card = cards.get(&(machine.to_owned(), session.to_owned()));
        (
            card.and_then(|card| card.title.clone()),
            crate::tool_said(card.and_then(|card| card.tool.as_deref())),
            card.and_then(|card| card.name.clone()),
        )
    };
    let mut sessions = Vec::new();
    for (machine, live) in machines {
        let mut of_machine: BTreeMap<&str, Session> = BTreeMap::new();
        for session in &live.sessions {
            if live.online(session) {
                of_machine.insert(
                    session,
                    Session {
                        machine: machine.clone(),
                        session: session.clone(),
                        name: named(machine, session).2,
                        title: named(machine, session).0,
                        tool: named(machine, session).1,
                        called: String::new(),
                        handle: None,
                        online: true,
                        waiting: 0,
                        away_since: None,
                        asking: asks(machine, session),
                        says: if asks(machine, session) {
                            WAITING_FOR_ANSWER
                        } else {
                            ONLINE
                        }
                        .to_owned(),
                        line: String::new(),
                    },
                );
            }
        }
        for (session, away) in &live.away {
            let says = if away.waiting > 0 {
                crate::session::not_listening(now.saturating_sub(away.since), away.waiting)
            } else {
                AWAY.to_owned()
            };
            of_machine.insert(
                session,
                Session {
                    machine: machine.clone(),
                    session: session.clone(),
                    name: named(machine, session).2,
                    title: named(machine, session).0,
                    tool: named(machine, session).1,
                    called: String::new(),
                    handle: None,
                    online: false,
                    waiting: away.waiting,
                    away_since: Some(away.since),
                    asking: asks(machine, session),
                    says,
                    line: String::new(),
                },
            );
        }
        sessions.extend(of_machine.into_values().map(|mut session| {
            // Called as every app calls an agent (session::agent_title), no task heard here.
            let name = session.name.as_deref();
            session.called =
                crate::session::agent_title(session.title.as_deref(), None, name, &session.session);
            session.handle = crate::session::agent_handle(&session.called, name, &session.session);
            session.line = line(&session);
            session
        }));
    }
    Standing {
        sessions,
        working: Vec::new(),
    }
}

impl Standing {
    /// Each machine's list and its sessions' cards, as [`standing`] read them, by account: what
    /// an app connecting takes in before each machine says its list again in the channels,
    /// which it says only live. What the list had beyond who's online and who's away (who's
    /// paused, the grace, its zircd's version) waits for the machine's own.
    #[must_use]
    pub fn machines(&self) -> BTreeMap<String, (Live, Vec<SessionCard>)> {
        let mut machines: BTreeMap<String, (Live, Vec<SessionCard>)> = BTreeMap::new();
        for session in &self.sessions {
            let (live, cards) = machines.entry(session.machine.clone()).or_default();
            match session.away_since {
                Some(since) if !session.online => {
                    let away = crate::session::Away {
                        since,
                        waiting: session.waiting,
                        ended: None,
                    };
                    live.away.insert(session.session.clone(), away);
                }
                _ => live.sessions.push(session.session.clone()),
            }
            let tool = crate::TOOL_NAMES
                .iter()
                .find(|(_, name)| *name == session.tool)
                .map(|(id, _)| (*id).to_owned());
            if session.name.is_some() || session.title.is_some() || tool.is_some() {
                cards.push(SessionCard {
                    session: session.session.clone(),
                    name: session.name.clone(),
                    title: session.title.clone(),
                    tool,
                });
            }
        }
        machines
    }
}

/// These as TypeScript, for the web app's generated file.
#[must_use]
pub fn typescript(config: &ts_rs::Config) -> Vec<String> {
    vec![
        Session::decl(config),
        Kept::decl(config),
        Standing::decl(config),
        format!("const SESSIONS_STANDING_PATH = {PATH:?};"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A worktree's set told the recorder in parts: the first replaces what was kept, the rest
    /// add to it, one saying only what it's built on keeps it for the paths that follow, and
    /// one that leaves it nothing removes it.
    #[test]
    fn the_office_keeps_each_worktrees_set_as_its_parts_say() {
        let part = |paths: &[&str], continued: bool, base: Option<&str>| crate::Message {
            repo: Some("app".into()),
            ..crate::Message::new(
                "cc-1",
                crate::Event::Working {
                    paths: paths.iter().map(|&path| path.to_owned()).collect(),
                    continued,
                    worktree: Some("fix".into()),
                    branch: Some("fix-login".into()),
                    part: Some(crate::ALONE),
                    base: base.map(str::to_owned),
                    committed: Vec::new(),
                },
            )
        };
        let mut kept = Vec::new();
        Kept::take(&mut kept, "Ada-MBP", &part(&[], false, Some("abc")));
        assert_eq!(kept.len(), 1, "what it's built on, its paths to follow");
        Kept::take(&mut kept, "ada-mbp", &part(&["a.rs"], true, None));
        Kept::take(&mut kept, "ada-mbp", &part(&["b.rs"], true, None));
        assert_eq!(kept[0].machine, "ada-mbp");
        assert_eq!(kept[0].paths, ["a.rs", "b.rs"]);
        assert_eq!(kept[0].base.as_deref(), Some("abc"));
        // Said again, it replaces what was kept, and as the machine said it.
        Kept::take(&mut kept, "ada-mbp", &part(&["c.rs"], false, Some("def")));
        assert_eq!(kept[0].paths, ["c.rs"]);
        assert_eq!(kept[0].message(), part(&["c.rs"], false, Some("def")));
        // Gone: nothing changed there now.
        Kept::take(&mut kept, "ada-mbp", &part(&[], false, None));
        assert!(kept.is_empty());
    }
    use crate::session::Away;

    /// Ada's machine: cc-a online with a card, cc-b away with a message waiting though still
    /// within the grace, cc-c away with nothing waiting; said 17 minutes after cc-b went.
    fn adas() -> Standing {
        let away = |since, waiting| Away {
            since,
            waiting,
            ended: None,
        };
        let live = Live {
            sessions: vec!["cc-a".into(), "cc-b".into(), "cc-d".into()],
            away: [
                ("cc-b".to_owned(), away(1_000, 1)),
                ("cc-c".to_owned(), away(400, 0)),
            ]
            .into(),
            ..Live::default()
        };
        let card = SessionCard {
            session: "cc-a".into(),
            name: Some("tls-rotation".into()),
            title: Some("Rotate the server's TLS certificates".into()),
            tool: Some(crate::CLAUDE_CODE.into()),
        };
        let machines = [("ada-mbp".to_owned(), live)].into();
        let cards = [(("ada-mbp".to_owned(), "cc-a".to_owned()), card)].into();
        let asking = [("ada-mbp".to_owned(), "cc-d".to_owned())].into();
        standing(&machines, &cards, &asking, 1_000 + 17 * 60)
    }

    #[test]
    fn a_session_is_online_or_away_with_what_waits_in_the_apps_words() {
        let said = adas();

        let lines: Vec<String> = said
            .sessions
            .iter()
            .map(|s| format!("{} {} {}", s.session, s.online, s.says))
            .collect();
        assert_eq!(
            lines,
            [
                "cc-a true Online",
                // Within the grace a session is still in `sessions`, and away all the same.
                "cc-b false Not listening for 17 min · 1 message waiting",
                "cc-c false Away",
                // A request of its waits for Ada's answer.
                "cc-d true Waiting for your answer",
            ]
        );
    }

    #[test]
    fn a_session_carries_its_cards_words_and_its_line() {
        let said = adas();

        let online = &said.sessions[0];
        assert_eq!(
            online.title.as_deref(),
            Some("Rotate the server's TLS certificates")
        );
        assert_eq!(online.tool, "Claude Code");
        assert_eq!(online.name.as_deref(), Some("tls-rotation"));
        // The title leads, the short name under it (the user's choice, 25 Nov 2026).
        assert_eq!(online.called, "Rotate the server's TLS certificates");
        assert_eq!(online.handle.as_deref(), Some("tls-rotation"));
        assert_eq!(
            online.line,
            "Rotate the server's TLS certificates · Claude Code · listening"
        );
        // No card heard: called by its id, its tool unknown.
        assert_eq!(said.sessions[1].title, None);
        assert_eq!(said.sessions[1].called, "cc-b");
        assert_eq!(said.sessions[1].handle, None);
        assert_eq!(
            said.sessions[1].line,
            "cc-b · session · Not listening for 17 min · 1 message waiting"
        );
    }

    #[test]
    fn a_standing_reads_back_as_each_machines_list_and_cards() {
        let machines = adas().machines();

        let (live, cards) = &machines["ada-mbp"];
        // Online, asking or not; away, each since its watch closed with what waits.
        assert_eq!(live.sessions, ["cc-a", "cc-d"]);
        assert_eq!(
            live.away["cc-b"],
            Away {
                since: 1_000,
                waiting: 1,
                ended: None
            }
        );
        assert_eq!(
            live.away["cc-c"],
            Away {
                since: 400,
                waiting: 0,
                ended: None
            }
        );
        // Only cc-a has a card, its tool by its id again.
        assert_eq!(
            cards,
            &[SessionCard {
                session: "cc-a".into(),
                name: Some("tls-rotation".into()),
                title: Some("Rotate the server's TLS certificates".into()),
                tool: Some(crate::CLAUDE_CODE.into()),
            }]
        );
    }
}
