//! The phones' You tab, under the person's own header (the user's choice, 28 Nov 2026, review
//! board 6 "You: your machines first"): their machines, each with its zircd's version, its
//! sessions and the desk one sits at, and a line to update when its zircd found a newer
//! release; then the coworkers whose desks are empty, each with the sentence that seats a
//! session. Their account is Settings'. Every word is here; apps only draw.

use serde::Serialize;
use ts_rs::TS;

use super::face::Face;
use super::office::COPY;
use super::{Chat, fold};

/// What heads the person's machines.
pub const YOUR_MACHINES: &str = "Your machines";

/// What heads the empty desks.
pub const SEAT_A_COWORKER: &str = "Seat a coworker";

/// Before the sentence that seats a session.
pub const SAY_TO_A_SESSION: &str = "Say to a session:";

/// The You tab's parts under the person's header ([`Chat::you_page`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct YouPage {
    /// [`YOUR_MACHINES`].
    pub machines_heading: String,
    /// A row per machine of the person's that has said how its sessions stand.
    pub machines: Vec<YourMachine>,
    /// Under them while one's zircd found a newer release: what to run, to copy.
    pub update: Option<CopyLine>,
    /// [`SEAT_A_COWORKER`].
    pub seat_heading: String,
    /// A row per coworker whose desk is empty.
    pub seats: Vec<SeatRow>,
}

/// One of the person's machines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct YourMachine {
    /// Its nick, in mono: `henrik-mbp`.
    pub nick: String,
    /// Under it: `zirc 0.1.73 · 3 sessions · John's desk`.
    pub under: String,
    /// In the warning colour, while its zircd found a newer release: `update to 0.1.74`.
    pub update: Option<String>,
    /// Whether it's on the server: its dot, filled, or a ring.
    pub online: bool,
}

/// Something to copy and its button.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct CopyLine {
    /// What's copied, in mono: `zirc update`.
    pub text: String,
    /// [`COPY`].
    pub copy: String,
}

/// A coworker whose desk is empty, and how to seat a session there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SeatRow {
    /// Its nick, `noor`.
    pub nick: String,
    /// Its character, dimmed.
    pub face: Face,
    /// Its name, in bold: `Noor`.
    pub name: String,
    /// After it, muted: `Triage · Desk empty`.
    pub under: String,
    /// [`SAY_TO_A_SESSION`].
    pub say: String,
    /// What to copy: `You're Noor. Take your desk.`
    pub sentence: CopyLine,
}

/// How many sessions a machine has: `1 session`, `3 sessions`.
fn sessions(n: usize) -> String {
    if n == 1 {
        "1 session".to_owned()
    } else {
        format!("{n} sessions")
    }
}

impl Chat {
    /// The You tab's parts under the person's header: see [`YouPage`].
    #[must_use]
    pub fn you_page(&self) -> YouPage {
        let coworkers = self.coworker_nicks();
        let mut machines: Vec<YourMachine> = self
            .live
            .values()
            .filter(|known| self.ours(&known.nick))
            .map(|known| {
                let desks: Vec<String> = coworkers
                    .iter()
                    .filter(|nick| {
                        self.role_seat(nick)
                            .and_then(|seat| seat.holder)
                            .is_some_and(|holder| holder.machine.eq_ignore_ascii_case(&known.nick))
                    })
                    .map(|nick| format!("{}'s desk", self.coworker_name(nick)))
                    .collect();
                let count = known.live.sessions.len() + known.live.away.len();
                let under = [
                    known
                        .live
                        .version
                        .as_ref()
                        .map(|v| format!("{} {v}", zirc_proto::PROGRAM)),
                    Some(sessions(count)),
                ]
                .into_iter()
                .flatten()
                .chain(desks)
                .collect::<Vec<_>>()
                .join(" · ");
                YourMachine {
                    nick: fold(&known.nick),
                    under,
                    update: known
                        .live
                        .newer
                        .as_deref()
                        .map(zirc_proto::session::update_line),
                    online: known.is_here(),
                }
            })
            .collect();
        machines.sort_by(|a, b| a.nick.cmp(&b.nick));
        let update = machines
            .iter()
            .any(|machine| machine.update.is_some())
            .then(|| CopyLine {
                text: zirc_proto::session::update_command(),
                copy: COPY.to_owned(),
            });
        let seats = coworkers
            .iter()
            .filter(|nick| {
                self.role_seat(nick)
                    .is_none_or(|seat| seat.holder.is_none())
            })
            .map(|nick| {
                let name = self.coworker_name(nick);
                let under = [
                    self.coworker_job(nick),
                    Some(zirc_proto::desk::EMPTY.to_owned()),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ");
                SeatRow {
                    nick: fold(nick),
                    face: self.role_face(nick),
                    sentence: CopyLine {
                        text: zirc_proto::coworkers::tell_a_session(&name),
                        copy: COPY.to_owned(),
                    },
                    name,
                    under,
                    say: SAY_TO_A_SESSION.to_owned(),
                }
            })
            .collect();
        YouPage {
            machines_heading: YOUR_MACHINES.to_owned(),
            machines,
            update,
            seat_heading: SEAT_A_COWORKER.to_owned(),
            seats,
        }
    }
}
