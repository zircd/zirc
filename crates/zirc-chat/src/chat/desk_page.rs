//! A session at a hot desk as the column beside its conversation says it (the user's choices,
//! 30 Nov 2026: "the new right hand sidebar for a hot desk also needs some love"): whose it is,
//! its tool, its machine and when it was last active, in one line, never its title, which its
//! conversation's header has; then three parts, each foldable: Branch (its branch, its last
//! push, how its landing stands), Meets (the sessions changing the same files, settled or not)
//! and Recent (what it took on, committed, pushed, and what CI said of its landing). Not the
//! files it's changing, which the user left out. Every word is here; apps draw it.

use chrono::{DateTime, FixedOffset, Utc};
use serde::Serialize;
use ts_rs::TS;
use zirc_proto::{Event, ci};

use super::office::{AboutRow, CameRow, when};
use super::{Chat, EntryKind, HotDesk, fold};

/// What heads a session's branch: its name, its last push and its landing.
pub const BRANCH: &str = "Branch";
/// The branch's row's label.
pub const BRANCH_LABEL: &str = "Branch";
/// Its last push's row's label.
pub const LAST_PUSH: &str = "Last push";
/// Its landing's row's label.
pub const LANDING: &str = "Landing";
/// What heads the sessions it meets in the same files.
pub const MEETS: &str = "Meets";
/// What heads what it did lately.
pub const RECENT: &str = "Recent";
/// What copies its session's id, quiet at the actions' end.
pub const COPY_SESSION_ID: &str = "Copy session id";

/// How many of what it did lately its column shows.
const RECENT_ROWS: usize = 5;

/// A session at a hot desk, as the column beside its conversation says it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DeskPage {
    /// What leads the column: whose it is, its tool, its machine and when it was last
    /// active, `Yours · Claude Code · on m3-mac · active now`. Never its title.
    pub lead: String,
    /// Its id, which [`DeskPage::copy`] copies: `cc-1a2b3c`.
    pub session: String,
    /// [`COPY_SESSION_ID`].
    pub copy: String,
    /// [`BRANCH`].
    pub branch_heading: String,
    /// Its branch, its last push and its landing, a row each it has: none before it's heard.
    pub branch: Vec<AboutRow>,
    /// The colour its landing's row is said in, by zirc-theme's name: `warning` while it
    /// failed, `ok` once it landed, `None` otherwise.
    pub landing_tone: Option<String>,
    /// [`MEETS`].
    pub meets_heading: String,
    /// The sessions changing the same files, a row each.
    pub meets: Vec<MeetRow>,
    /// [`RECENT`].
    pub recent_heading: String,
    /// What it did lately, newest first: [`RECENT_ROWS`] at most.
    pub recent: Vec<CameRow>,
}

/// A session a hot desk's meets in the same files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct MeetRow {
    /// What it's called, as its own row names it.
    pub name: String,
    /// Whose it is: `Yours`, `Raj's`.
    pub whose: String,
    /// How the two stand, as the Office's overlap says it: `Same file, other lines`, or how
    /// it was settled.
    pub under: String,
    /// Its conversation, which a tap opens.
    pub opens: String,
}

impl Chat {
    /// What the column beside hot desk `desk`'s conversation says, times on a clock `offset`
    /// from UTC.
    pub(super) fn desk_page(&self, desk: &HotDesk, offset: FixedOffset) -> DeskPage {
        let now = (self.clock)();
        let (nick, session) = super::conversation::agent(&desk.conversation).unwrap_or_default();
        let machine = self.whose(nick).map(|(_, machine)| machine);
        let lead = [
            Some(desk.whose.clone()),
            machine.map(|machine| format!("on {machine}")),
            desk.active.as_ref().map(|ago| active_words(ago)),
        ]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
        let activity = self.agent_activity(&desk.conversation);
        let (branch, landing_tone) = self.desk_branch(nick, session, &activity, offset, now);
        DeskPage {
            lead,
            session: session.to_owned(),
            copy: COPY_SESSION_ID.to_owned(),
            branch_heading: BRANCH.to_owned(),
            branch,
            landing_tone,
            meets_heading: MEETS.to_owned(),
            meets: self.desk_meets(&desk.conversation),
            recent_heading: RECENT.to_owned(),
            recent: activity
                .iter()
                .rev()
                .filter_map(|activity| {
                    let EntryKind::Zirc(message) = &activity.entry.kind else {
                        return None;
                    };
                    let line = self.first_line(&message.event.human_text());
                    (!line.is_empty()).then(|| CameRow {
                        at: when(activity.entry.time, now, offset),
                        text: capitalised(&zirc_proto::clip_line(&line, zirc_proto::desk::SHOWN)),
                    })
                })
                .take(RECENT_ROWS)
                .collect(),
        }
    }

    /// Session `session` on machine `nick`'s branch, as its working set says it; its last
    /// push, when and its head; and how its landing stands, as CI last said, with its tone.
    fn desk_branch(
        &self,
        nick: &str,
        session: &str,
        activity: &[super::ActivityEntry],
        offset: FixedOffset,
        now: DateTime<Utc>,
    ) -> (Vec<AboutRow>, Option<String>) {
        let rooms: Vec<&str> = self
            .conversations()
            .iter()
            .filter(|c| c.joined && c.name.starts_with('#'))
            .map(|c| c.name.as_str())
            .collect();
        let branch = rooms
            .iter()
            .flat_map(|room| self.presence.members(room))
            .find(|member| {
                member.nick.eq_ignore_ascii_case(nick)
                    && member.session.as_deref().is_some_and(|s| s == session)
            })
            .and_then(|member| member.branch);
        let mut push = None;
        let mut landing = None;
        for activity in activity.iter().rev() {
            let EntryKind::Zirc(message) = &activity.entry.kind else {
                continue;
            };
            match &message.event {
                Event::Push { head, .. } if push.is_none() => {
                    let head: String = head.chars().take(7).collect();
                    push = Some(format!(
                        "{} · {head}",
                        when(activity.entry.time, now, offset)
                    ));
                }
                Event::Custom { kind, data, .. }
                    if landing.is_none() && kind == ci::LANDING_KIND =>
                {
                    let data = ci::Data::of(data);
                    let (Some(state), Some(build)) = (data.state(), data.build) else {
                        continue;
                    };
                    let Some(word) = super::view::state_label(state) else {
                        continue;
                    };
                    let tone = match state {
                        zirc_proto::card::State::Failed => Some("warning"),
                        zirc_proto::card::State::Passed => Some("ok"),
                        _ => None,
                    };
                    landing = Some((format!("Build {build} {word}"), tone));
                }
                _ => {}
            }
        }
        let row = |label: &str, text: String| AboutRow {
            label: label.to_owned(),
            text,
        };
        let tone = landing
            .as_ref()
            .and_then(|(_, tone)| tone.map(str::to_owned));
        let rows = [
            branch.map(|branch| row(BRANCH_LABEL, branch)),
            push.map(|push| row(LAST_PUSH, push)),
            landing.map(|(words, _)| row(LANDING, words)),
        ]
        .into_iter()
        .flatten()
        .collect();
        (rows, tone)
    }

    /// The sessions changing the same files as the one whose conversation is `conversation`,
    /// as the Office's overlaps say them: a row for each other side.
    fn desk_meets(&self, conversation: &str) -> Vec<MeetRow> {
        let mut rows: Vec<MeetRow> = Vec::new();
        for overlap in self.office_overlaps() {
            if !overlap
                .sides
                .iter()
                .any(|side| fold(&side.conversation) == fold(conversation))
            {
                continue;
            }
            for side in overlap
                .sides
                .iter()
                .filter(|side| fold(&side.conversation) != fold(conversation))
            {
                if rows
                    .iter()
                    .any(|row| fold(&row.opens) == fold(&side.conversation))
                {
                    continue;
                }
                rows.push(MeetRow {
                    name: side.name.clone(),
                    whose: side.whose.clone(),
                    under: overlap.said.clone(),
                    opens: side.conversation.clone(),
                });
            }
        }
        rows
    }
}

/// When a session was last active, after its machine in the column's lead: `active now`,
/// `active 4m ago`, from its row's short time.
fn active_words(ago: &str) -> String {
    if ago == "now" {
        "active now".to_owned()
    } else {
        format!("active {ago} ago")
    }
}

/// `text` with its first letter a capital: `Committed: …` from `committed: …`.
fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}
