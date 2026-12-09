//! Tools reaching a role at its address ([`zirc_proto::inbound`]): `POST /in/<role>/<secret>`
//! on the server's own host, so nothing a tool posts passes zirc.dev. The address is a job's
//! ([`zirc_proto::coworkers::Given::addresses`]), `<role>` being the job's name, as a role was
//! its own job: whoever holds the job takes what's posted, and a tool isn't set up again when
//! the job moves. "Role" below is that job.
//!
//! The secret opens the role's address when its digest is the one zirc.dev gave with the staff
//! ([`zirc_proto::roles::Address::opens`], compared in constant time); a rotated one stops at
//! once, as the next staff replaces it. A post to a role that isn't one, or with a secret
//! that doesn't open it, is answered 404 alike, so the answer says nothing of which. Each role
//! takes [`A_MINUTE`] posts a minute (429 beyond), each at most [`MAX_BODY`] bytes (413).
//!
//! What the known tools post is read into reports ([`senders`]), which the role's nick says in
//! `#ops`, where the sidecar hears them ([`crate::reports`]), or, for a kind never said there,
//! which go straight to the job's holder: keyed by the upstream issue, so the same Sentry issue
//! firing 40 times wakes the holder once ([`crate::coworkers::Brain::reported`]). A tool
//! saying it's resolved changes nothing: nothing is open here to close. An unknown tool's post
//! is an alert ([`zirc_proto::job_report::Subject::Alert`]), keyed by its first line, said in
//! `#ops` as Sentry's errors are (the user's choices, 3 Dec 2026). When each role last heard each tool is kept beside the
//! history ([`Store`]), each known tool heard org-wide ([`Tool::org_wide`]), and read by zirc.dev ([`zirc_proto::inbound::HEARD_PATH`]).
//!
//! Only counts and outcomes are logged: which tool, and what came of it; never a word it
//! sent, nor which role.

pub mod senders;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use axum::Router;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path as UrlPath, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use serde::{Deserialize, Serialize};
use tracing::info;
use zirc_proto::inbound::{A_MINUTE, Heard, HeardState, HeardTool, MAX_BODY, Tool};

use crate::coworkers::Coworkers;
use senders::{Read, Refused, Signing};

/// When each role last heard each tool, kept beside the history.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// By role, then tool.
    #[serde(default)]
    pub roles: BTreeMap<String, BTreeMap<Tool, HeardTool>>,
}

/// The file beside the history it's kept in.
pub const KEPT: &str = "zirc_inbound.json";

/// What the endpoint keeps: when each tool was heard, and how many posts each role took this
/// minute.
#[derive(Clone)]
pub struct Store {
    kept: Arc<Mutex<Kept>>,
    path: PathBuf,
    minutes: Arc<Mutex<HashMap<String, (u64, u32)>>>,
}

impl Store {
    /// The store beside the history at `history`.
    #[must_use]
    pub fn beside(history: &Path) -> Self {
        let path = history.with_file_name(KEPT);
        let kept = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            kept: Arc::new(Mutex::new(kept)),
            path,
            minutes: Arc::default(),
        }
    }

    /// Whether `role` may take another post at `now` (unix seconds): [`A_MINUTE`] a minute.
    fn admits(&self, role: &str, now: u64) -> bool {
        let mut minutes = self.minutes.lock().unwrap_or_else(PoisonError::into_inner);
        let minute = now / 60;
        minutes.retain(|_, (at, _)| *at == minute);
        let count = minutes.entry(role.to_owned()).or_insert((minute, 0));
        count.1 = count.1.saturating_add(1);
        count.1 <= A_MINUTE
    }

    /// Notes that `role` heard `tool` at `now`, a test or not, and keeps it.
    fn heard(&self, role: &str, tool: Tool, now: u64, test: bool) {
        let kept = {
            let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
            kept.roles
                .entry(role.to_owned())
                .or_default()
                .entry(tool)
                .or_insert_with(|| HeardTool::new(tool))
                .heard(now, test);
            kept.clone()
        };
        if let Err(error) = crate::save_json(&self.path, &kept) {
            tracing::warn!(%error, "couldn't keep when tools were heard");
        }
    }

    /// Notes that what `role` just heard from `tool` at `now` was a report, taken by a desk
    /// or by none, and keeps it: whether that began a stretch no desk takes
    /// ([`HeardTool::reported`]).
    fn reported(&self, role: &str, tool: Tool, now: u64, taken: bool) -> bool {
        let (began, kept) = {
            let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
            let began = kept
                .roles
                .entry(role.to_owned())
                .or_default()
                .entry(tool)
                .or_insert_with(|| HeardTool::new(tool))
                .reported(now, taken);
            (began, kept.clone())
        };
        if let Err(error) = crate::save_json(&self.path, &kept) {
            tracing::warn!(%error, "couldn't keep when tools were heard");
        }
        began
    }

    /// Notes that `role` refused `tool`'s post at `now` for `why`, and keeps it: when and why
    /// alone.
    fn refused(&self, role: &str, tool: Tool, now: u64, why: Refused) {
        let kept = {
            let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
            kept.roles
                .entry(role.to_owned())
                .or_default()
                .entry(tool)
                .or_insert_with(|| HeardTool::new(tool))
                .refused(now, why);
            kept.clone()
        };
        if let Err(error) = crate::save_json(&self.path, &kept) {
            tracing::warn!(%error, "couldn't keep when tools were heard");
        }
    }

    /// Forgets when `role` heard `tool`, and keeps that: whether it had.
    pub fn forget(&self, role: &str, tool: Tool) -> bool {
        let kept = {
            let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
            let Some(tools) = kept.roles.get_mut(role) else {
                return false;
            };
            if tools.remove(&tool).is_none() {
                return false;
            }
            if tools.is_empty() {
                kept.roles.remove(role);
            }
            kept.clone()
        };
        if let Err(error) = crate::save_json(&self.path, &kept) {
            tracing::warn!(%error, "couldn't keep when tools were heard");
        }
        true
    }

    /// What `role` heard, as zirc.dev reads it now ([`HeardTool::as_of`]): each known tool as
    /// the organisation heard it, at any role's address ([`Tool::org_wide`]), with this role's
    /// own times and words where it heard it too; any tool as this role heard it.
    #[must_use]
    pub fn of(&self, role: &str) -> Heard {
        let now = crate::now();
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let own = kept.roles.get(role);
        let tools = Tool::ALL
            .iter()
            .filter_map(|&tool| {
                let mine = own
                    .and_then(|tools| tools.get(&tool))
                    .map(|heard| heard.as_of(role, now));
                if !tool.org_wide() {
                    return mine;
                }
                // Heard nowhere: listed only for what this role refused of it.
                let Some(last) = kept
                    .roles
                    .values()
                    .filter_map(|tools| tools.get(&tool))
                    .filter_map(|heard| heard.last.max(heard.last_test))
                    .max()
                else {
                    return mine;
                };
                let mut shown = mine.unwrap_or_else(|| HeardTool::new(tool));
                shown.heard = Some(HeardState::of(Some(last), now));
                Some(shown)
            })
            .collect();
        Heard {
            role: role.to_owned(),
            tools,
        }
    }
}

/// What the endpoint answers with.
#[derive(Clone)]
pub struct Inbound {
    /// The organisation's roles, whose addresses open and whose nicks say what came.
    pub roles: Coworkers,
    /// When each tool was heard.
    pub store: Store,
    /// Where a tool that began reporting what no desk takes is said, once a stretch, for
    /// the office's owners to be told ([`zirc_proto::inbound::no_desk_told`]).
    pub no_desk: Option<tokio::sync::mpsc::UnboundedSender<Tool>>,
}

/// The endpoint's route, `POST /in/{role}/{secret}`, its bodies held to [`MAX_BODY`].
pub fn router(inbound: Inbound) -> Router {
    Router::new()
        .route(
            zirc_proto::roles::INBOUND_PATH,
            post(posted).layer(DefaultBodyLimit::max(MAX_BODY)),
        )
        .with_state(inbound)
}

/// What came of a post, as it's logged and answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// A report, for the role's holder.
    Reported,
    /// A test, heard.
    Test,
    /// Nothing to wake anyone for.
    Ignored,
    /// A report no desk takes: heard, and said on the tool's row, waking no one.
    NoDesk,
}

impl Outcome {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Reported => "reported",
            Self::Test => "test",
            Self::Ignored => "ignored",
            Self::NoDesk => "no-desk",
        }
    }
}

/// A plain answer, `status` with nothing more: an error says nothing of why to whoever asks.
fn answer(status: StatusCode) -> Response {
    status.into_response()
}

async fn posted(
    State(inbound): State<Inbound>,
    UrlPath((role, secret)): UrlPath<(String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let now = crate::now();
    match take(&inbound, &role, &secret, &headers, &body, now) {
        Ok((tool, outcome)) => {
            info!(
                tool = tool.as_str(),
                outcome = outcome.as_str(),
                "a tool posted to a role"
            );
            answer(StatusCode::ACCEPTED)
        }
        Err(status) => {
            info!(
                status = status.as_u16(),
                "a post to a role's address was refused"
            );
            answer(status)
        }
    }
}

/// Takes `body`, posted to `role`'s address with `secret` at `now`, and says which tool sent
/// it and what came of it.
///
/// # Errors
///
/// The status it's refused with.
pub fn take(
    inbound: &Inbound,
    role: &str,
    secret: &str,
    headers: &HeaderMap,
    body: &[u8],
    now: u64,
) -> Result<(Tool, Outcome), StatusCode> {
    let Some(tools) = inbound.roles.opened(role, secret) else {
        return Err(StatusCode::NOT_FOUND);
    };
    if !inbound.store.admits(role, now) {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    let header = |name: &str| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
    };
    // The tools' own signing secrets, as the role's admins gave them; GitHub's is the
    // address's.
    let signing = Signing {
        address: secret,
        tools: &tools,
    };
    // Refused with its address's secret right: kept, so Connect a tool says it and why.
    let (tool, read) = senders::read(role, &header, body, signing).map_err(|(tool, refused)| {
        inbound.store.refused(role, tool, now, refused);
        match refused {
            Refused::Signature => StatusCode::UNAUTHORIZED,
            Refused::Unreadable => StatusCode::UNPROCESSABLE_ENTITY,
        }
    })?;
    // What the office's desks take of what a tool sends: of GitHub's, their own kinds alone
    // ([`zirc_proto::coworkers::takes_from`]).
    let takes = |kind| inbound.roles.takes(role, kind, tool);
    let outcome = match read {
        Read::Report(report) if !takes(report.kind) => Outcome::Ignored,
        Read::Report(report) if !inbound.roles.has_desk_for(&report) => Outcome::NoDesk,
        Read::Report(report) => {
            // Said in `#ops` by a coworker's nick; with no coworker to say it, or for a kind
            // never said there, straight to the job's holder.
            if !(report.kind.in_ops() && inbound.roles.report(&report)) {
                inbound.roles.reported(&report, None);
            }
            Outcome::Reported
        }
        Read::Test => Outcome::Test,
        Read::Ignored => Outcome::Ignored,
    };
    inbound
        .store
        .heard(role, tool, now, outcome == Outcome::Test);
    if matches!(outcome, Outcome::Reported | Outcome::NoDesk)
        && inbound
            .store
            .reported(role, tool, now, outcome == Outcome::Reported)
        && let Some(no_desk) = &inbound.no_desk
    {
        let _ = no_desk.send(tool);
    }
    Ok((tool, outcome))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;
    use zirc_proto::coworkers::{Given, Staff};
    use zirc_proto::inbound::{HEARD_FOR, HeardRefused};
    use zirc_proto::roles::Address;

    const SECRET: &str = "k7Qp2vXe9LmR0aBcDeFgHiJk";

    fn inbound(
        dir: &Path,
    ) -> (
        Inbound,
        tokio::sync::mpsc::UnboundedReceiver<crate::coworkers::Said>,
    ) {
        let history = dir.join("history.db");
        let (roles, mut said) = Coworkers::beside(&history);
        let staff: Staff = serde_json::from_value(serde_json::json!({
            "coworkers": [{"name": "oncall", "jobs": ["oncall"], "repository": "server"}],
            "jobs": [{"name": "oncall", "brief": "Owns errors and incidents in production."}],
        }))
        .unwrap();
        roles
            .set_staff(Given {
                office: None,
                staff,
                addresses: vec![Address {
                    role: "oncall".into(),
                    digest: Address::digest_of(SECRET),
                    signing: BTreeMap::new(),
                }],
                version: "1".into(),
            })
            .unwrap();
        desks_changed(&mut said);
        (
            Inbound {
                roles,
                store: Store::beside(&history),
                no_desk: None,
            },
            said,
        )
    }

    /// Takes what a change of staff says first, [`crate::coworkers::Said::DesksChanged`],
    /// so a test reads what comes after it.
    fn desks_changed(said: &mut tokio::sync::mpsc::UnboundedReceiver<crate::coworkers::Said>) {
        assert_eq!(
            said.try_recv().ok(),
            Some(crate::coworkers::Said::DesksChanged)
        );
    }

    fn headers(pairs: &[(&'static str, &'static str)]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for (name, value) in pairs {
            headers.insert(*name, HeaderValue::from_static(value));
        }
        headers
    }

    #[test]
    fn a_wrong_secret_or_role_is_not_found_alike_and_says_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (inbound, _said) = inbound(dir.path());
        let none = HeaderMap::new();
        for (role, secret) in [
            ("oncall", "k7Qp2vXe9LmR0aBcDeFgHiJ0"),
            ("triage", SECRET),
            ("oncall", ""),
        ] {
            assert_eq!(
                take(&inbound, role, secret, &none, b"hello", 0),
                Err(StatusCode::NOT_FOUND)
            );
        }
        assert!(inbound.store.of("oncall").tools.is_empty());
    }

    /// The office's own address, with `staff` as its desks, and what it says of a tool no
    /// desk takes.
    fn office(
        dir: &Path,
        staff: serde_json::Value,
    ) -> (Inbound, tokio::sync::mpsc::UnboundedReceiver<Tool>) {
        let history = dir.join("history.db");
        let (roles, _said) = Coworkers::beside(&history);
        let given = Given {
            office: None,
            staff: serde_json::from_value(staff).unwrap(),
            addresses: vec![Address {
                role: zirc_proto::roles::OFFICE_ROLE.into(),
                digest: Address::digest_of(SECRET),
                signing: BTreeMap::new(),
            }],
            version: "1".into(),
        };
        roles.set_staff(given).unwrap();
        let store = Store::beside(&history);
        let (told, no_desk) = tokio::sync::mpsc::unbounded_channel();
        let inbound = Inbound {
            roles,
            store,
            no_desk: Some(told),
        };
        (inbound, no_desk)
    }

    #[test]
    fn a_report_to_the_office_with_no_desk_to_take_it_is_heard_and_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let (inbound, mut no_desk) = office(dir.path(), serde_json::json!({}));
        let role = zirc_proto::roles::OFFICE_ROLE;
        let taken = take(&inbound, role, SECRET, &HeaderMap::new(), b"disk full", 50);
        assert_eq!(taken, Ok((Tool::Other, Outcome::NoDesk)));
        let heard = inbound.store.of(role).tools;
        assert_eq!((heard[0].last, heard[0].no_desk), (Some(50), Some(50)));
        // Said for the owners once, not again for the next report no desk takes.
        assert_eq!(no_desk.try_recv().ok(), Some(Tool::Other));
        let again = take(&inbound, role, SECRET, &HeaderMap::new(), b"disk full", 60);
        assert_eq!(again, Ok((Tool::Other, Outcome::NoDesk)));
        assert!(no_desk.try_recv().is_err());
    }

    #[test]
    fn a_report_to_the_office_goes_to_a_desk_that_takes_its_kind() {
        let dir = tempfile::tempdir().unwrap();
        let staff = serde_json::json!({
            "coworkers": [{"name": "oncall", "reports": ["alert"], "repository": "server"}],
        });
        let (inbound, mut no_desk) = office(dir.path(), staff);
        let role = zirc_proto::roles::OFFICE_ROLE;
        let taken = take(&inbound, role, SECRET, &HeaderMap::new(), b"disk full", 50);
        assert_eq!(taken, Ok((Tool::Other, Outcome::Reported)));
        assert_eq!(inbound.store.of(role).tools[0].no_desk, None);
        assert!(no_desk.try_recv().is_err());
    }

    #[test]
    fn a_rotated_secret_stops_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let (inbound, _said) = inbound(dir.path());
        let none = HeaderMap::new();
        assert!(take(&inbound, "oncall", SECRET, &none, b"hello", 0).is_ok());
        let staff = inbound.roles.standing().staff;
        let addresses = vec![Address {
            role: "oncall".into(),
            digest: Address::digest_of("aNewSecretAfterRotation0"),
            signing: BTreeMap::new(),
        }];
        inbound
            .roles
            .set_staff(Given {
                office: None,
                staff,
                addresses,
                version: "2".into(),
            })
            .unwrap();
        assert_eq!(
            take(&inbound, "oncall", SECRET, &none, b"hello", 1),
            Err(StatusCode::NOT_FOUND)
        );
        assert!(
            take(
                &inbound,
                "oncall",
                "aNewSecretAfterRotation0",
                &none,
                b"hello",
                1
            )
            .is_ok()
        );
    }

    #[test]
    fn each_role_takes_so_many_a_minute() {
        let dir = tempfile::tempdir().unwrap();
        let (inbound, _said) = inbound(dir.path());
        let none = HeaderMap::new();
        for _ in 0..A_MINUTE {
            assert!(take(&inbound, "oncall", SECRET, &none, b"x", 60).is_ok());
        }
        assert_eq!(
            take(&inbound, "oncall", SECRET, &none, b"x", 61),
            Err(StatusCode::TOO_MANY_REQUESTS)
        );
        assert!(take(&inbound, "oncall", SECRET, &none, b"x", 120).is_ok());
    }

    #[test]
    fn what_each_tool_posts_comes_to_its_outcome_and_is_heard() {
        let dir = tempfile::tempdir().unwrap();
        let (inbound, _said) = inbound(dir.path());
        let sentry = headers(&[("sentry-hook-resource", "issue")]);
        let body = include_bytes!("inbound/testdata/sentry_issue_created.json");
        assert_eq!(
            take(&inbound, "oncall", SECRET, &sentry, body, 100),
            Ok((Tool::Sentry, Outcome::Reported))
        );
        let ping = headers(&[("x-github-event", "ping")]);
        assert_eq!(
            take(
                &inbound,
                "oncall",
                SECRET,
                &ping,
                include_bytes!("inbound/testdata/github_ping.json"),
                101
            ),
            Ok((Tool::Github, Outcome::Test))
        );
        assert_eq!(
            take(
                &inbound,
                "oncall",
                SECRET,
                &HeaderMap::new(),
                b"backup done",
                102
            ),
            Ok((Tool::Other, Outcome::Reported))
        );
        let heard = inbound.store.of("oncall");
        let tools: Vec<(Tool, Option<u64>, Option<u64>)> = heard
            .tools
            .iter()
            .map(|t| (t.tool, t.last, t.last_test))
            .collect();
        assert_eq!(
            tools,
            vec![
                (Tool::Sentry, Some(100), None),
                (Tool::Github, None, Some(101)),
                (Tool::Other, Some(102), None),
            ]
        );
        // Kept across a restart.
        let again = Store::beside(&dir.path().join("history.db"));
        assert_eq!(again.of("oncall"), heard);
    }

    #[test]
    fn a_known_tool_is_heard_on_every_role_once_one_heard_it_and_any_tool_only_on_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::beside(&dir.path().join("history.db"));
        let now = crate::now();
        store.heard("oncall", Tool::Github, now - 60, false);
        store.heard("oncall", Tool::Other, now - 60, false);
        store.heard("oncall", Tool::Sentry, now - HEARD_FOR - 60, false);
        store.heard("fixer", Tool::Sentry, now - 30, true);
        // A role that heard nothing at its own address, made after.
        let shown = |role: &str| -> Vec<(Tool, Option<HeardState>, bool)> {
            store
                .of(role)
                .tools
                .iter()
                .map(|t| (t.tool, t.heard, t.said.is_some()))
                .collect()
        };
        assert_eq!(
            shown("triage"),
            vec![
                (Tool::Sentry, Some(HeardState::Heard), false),
                (Tool::Github, Some(HeardState::Heard), false),
            ]
        );
        // Its own words stay its own: oncall's last Sentry post was days ago, fixer's a test.
        assert_eq!(
            shown("oncall"),
            vec![
                (Tool::Sentry, Some(HeardState::Heard), true),
                (Tool::Github, Some(HeardState::Heard), true),
                (Tool::Other, Some(HeardState::Heard), true),
            ]
        );
        let oncall = store.of("oncall");
        let said = oncall.tools[0].said.as_ref().unwrap();
        assert!(said.lead.starts_with("Last heard from Sentry"), "{said:?}");
        let triage = store.of("triage");
        assert_eq!((triage.tools[1].last, triage.tools[1].today), (None, 0));

        // Forgotten, as an operator drops a test post's, and kept so.
        assert!(store.forget("oncall", Tool::Github));
        assert!(!store.forget("oncall", Tool::Github));
        assert!(!store.forget("triage", Tool::Github));
        let again = Store::beside(&dir.path().join("history.db"));
        assert!(
            again
                .of("triage")
                .tools
                .iter()
                .all(|t| t.tool != Tool::Github)
        );
    }

    #[test]
    fn a_tools_report_is_said_in_ops_and_its_card_in_the_agents_room() {
        let dir = tempfile::tempdir().unwrap();
        let (inbound, mut said) = inbound(dir.path());
        let sentry = headers(&[("sentry-hook-resource", "issue")]);
        let body = include_bytes!("inbound/testdata/sentry_issue_created.json");
        take(&inbound, "oncall", SECRET, &sentry, body, 0).unwrap();
        let outs = said.try_recv().unwrap().outs();
        assert_eq!(outs[0].to, "#ops");
        // An error, said so by the sender (the user's table).
        assert_eq!(outs[0].message.level, Some(zirc_proto::Level::Error));
        let report = zirc_proto::job_report::JobReport::of(&outs[0].message.event).unwrap();
        assert_eq!(report.tool, Some(Tool::Sentry));
        // It wakes the role, which nobody holds: its card says it waits.
        inbound.roles.reported(&report, None);
        let outs = said.try_recv().unwrap().outs();
        assert_eq!(outs.len(), 1);
        assert_eq!(outs[0].to, zirc_proto::AGENTS_CHANNEL);
        assert_eq!(outs[0].message.repo.as_deref(), Some("server"));
        assert_eq!(
            outs[0].message.event,
            zirc_proto::inbound::card_event(&report, false)
        );
        assert_eq!(inbound.roles.standing().seats[0].waiting, 1);
        // Reported again, it adds nothing while its wake waits.
        inbound.roles.reported(&report, None);
        assert!(said.try_recv().is_err());
        assert_eq!(inbound.roles.standing().seats[0].waiting, 1);
    }

    /// The report of the card said in the agents' room among `outs`, if one is.
    fn carded(outs: &[crate::coworkers::Out]) -> Option<zirc_proto::job_report::JobReport> {
        outs.iter()
            .filter(|out| out.to == zirc_proto::AGENTS_CHANNEL)
            .find_map(|out| zirc_proto::job_report::JobReport::of(&out.message.event))
    }

    #[test]
    fn a_new_issue_goes_straight_to_its_role_never_to_ops() {
        let dir = tempfile::tempdir().unwrap();
        let (inbound, mut said) = inbound(dir.path());
        let github = headers(&[("x-github-event", "issues")]);
        let body = include_bytes!("inbound/testdata/github_issues_opened.json");
        assert_eq!(
            take(&inbound, "oncall", SECRET, &github, body, 0),
            Ok((Tool::Github, Outcome::Reported))
        );
        let outs = said.try_recv().unwrap().outs();
        assert!(
            outs.iter().all(|out| out.to != "#ops"),
            "nothing said in #ops"
        );
        let report = carded(&outs).expect("its card in the agents' room");
        assert_eq!(report.kind, zirc_proto::job_report::Subject::Issue);
    }

    #[test]
    fn a_tools_resolving_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (inbound, mut said) = inbound(dir.path());
        let sentry = headers(&[("sentry-hook-resource", "issue")]);
        let body = include_bytes!("inbound/testdata/sentry_issue_resolved.json");
        assert_eq!(
            take(&inbound, "oncall", SECRET, &sentry, body, 0),
            Ok((Tool::Sentry, Outcome::Ignored))
        );
        assert!(said.try_recv().is_err());
    }

    /// The inbound endpoint with a reviewer and an upkeep job, sharing GitHub's webhook, and
    /// what their nicks say.
    fn reviewer_and_upkeep(
        dir: &Path,
    ) -> (
        Inbound,
        tokio::sync::mpsc::UnboundedReceiver<crate::coworkers::Said>,
    ) {
        let (inbound, mut said) = inbound(dir);
        let staff: Staff = serde_json::from_value(serde_json::json!({
            "coworkers": [
                {"name": "luca", "jobs": ["reviewer"], "repository": "server"},
                {"name": "ada", "jobs": ["upkeep"], "repository": "server"},
            ],
            "jobs": [
                {"name": "reviewer", "brief": "Reviews each pull request.", "reports": ["pull-request"]},
                {"name": "upkeep", "brief": "Keeps dependencies up to date.", "reports": ["dependency"]},
            ],
        }))
        .unwrap();
        let addresses = ["reviewer", "upkeep"]
            .map(|role| Address {
                role: role.into(),
                digest: Address::digest_of(SECRET),
                signing: BTreeMap::new(),
            })
            .to_vec();
        inbound
            .roles
            .set_staff(Given {
                office: None,
                staff,
                addresses,
                version: "2".into(),
            })
            .unwrap();
        desks_changed(&mut said);
        (inbound, said)
    }

    #[test]
    fn each_job_on_githubs_webhook_takes_its_own_kinds() {
        let dir = tempfile::tempdir().unwrap();
        let (inbound, mut direct) = reviewer_and_upkeep(dir.path());
        let pull = headers(&[("x-github-event", "pull_request")]);
        let body = include_bytes!("inbound/testdata/github_pull_request_opened.json");
        // A person's pull request: the reviewer's, straight to it; upkeep's not.
        assert_eq!(
            take(&inbound, "reviewer", SECRET, &pull, body, 0),
            Ok((Tool::Github, Outcome::Reported))
        );
        let report = carded(&direct.try_recv().unwrap().outs()).expect("the reviewer's card");
        assert_eq!(report.kind, zirc_proto::job_report::Subject::PullRequest);
        assert_eq!(
            take(&inbound, "upkeep", SECRET, &pull, body, 0),
            Ok((Tool::Github, Outcome::Ignored))
        );
        assert!(direct.try_recv().is_err());
        // Dependabot's: upkeep's alone.
        let mut json: serde_json::Value = serde_json::from_slice(body).unwrap();
        json["pull_request"]["user"]["login"] = "dependabot[bot]".into();
        let bump = serde_json::to_vec(&json).unwrap();
        assert_eq!(
            take(&inbound, "reviewer", SECRET, &pull, &bump, 0),
            Ok((Tool::Github, Outcome::Ignored))
        );
        assert_eq!(
            take(&inbound, "upkeep", SECRET, &pull, &bump, 0),
            Ok((Tool::Github, Outcome::Reported))
        );
        assert!(carded(&direct.try_recv().unwrap().outs()).is_some());
    }

    #[test]
    fn a_review_wakes_no_ready_made_job_and_a_merge_nobody() {
        let dir = tempfile::tempdir().unwrap();
        let (inbound, mut direct) = reviewer_and_upkeep(dir.path());
        let pull = headers(&[("x-github-event", "pull_request")]);
        let body = include_bytes!("inbound/testdata/github_pull_request_opened.json");
        take(&inbound, "reviewer", SECRET, &pull, body, 0).unwrap();
        assert!(carded(&direct.try_recv().unwrap().outs()).is_some());
        // Pushed to: the same pull request, which woke the reviewer already.
        let pushed = include_bytes!("inbound/testdata/github_pull_request_opened.json");
        take(&inbound, "reviewer", SECRET, &pull, pushed, 0).unwrap();
        assert!(direct.try_recv().is_err());
        // A review wakes neither: no job takes it unless its admin says so.
        let review = headers(&[("x-github-event", "pull_request_review")]);
        let reviewed = include_bytes!("inbound/testdata/github_pull_request_review_submitted.json");
        assert_eq!(
            take(&inbound, "reviewer", SECRET, &review, reviewed, 0),
            Ok((Tool::Github, Outcome::Ignored))
        );
        // Merged: nothing to wake anyone for.
        let closed = include_bytes!("inbound/testdata/github_pull_request_closed.json");
        assert_eq!(
            take(&inbound, "reviewer", SECRET, &pull, closed, 0),
            Ok((Tool::Github, Outcome::Ignored))
        );
        assert!(direct.try_recv().is_err());
    }

    #[test]
    fn a_job_that_takes_none_of_githubs_kinds_takes_its_issues_as_before() {
        let dir = tempfile::tempdir().unwrap();
        let (inbound, mut direct) = inbound(dir.path());
        let issue = headers(&[("x-github-event", "issues")]);
        let body = include_bytes!("inbound/testdata/github_issues_opened.json");
        assert_eq!(
            take(&inbound, "oncall", SECRET, &issue, body, 0),
            Ok((Tool::Github, Outcome::Reported))
        );
        assert!(carded(&direct.try_recv().unwrap().outs()).is_some());
        let pull = headers(&[("x-github-event", "pull_request")]);
        let body = include_bytes!("inbound/testdata/github_pull_request_opened.json");
        assert_eq!(
            take(&inbound, "oncall", SECRET, &pull, body, 0),
            Ok((Tool::Github, Outcome::Ignored))
        );
        assert!(direct.try_recv().is_err());
    }

    #[test]
    fn a_tool_whose_signing_secret_was_given_must_sign_with_it() {
        let dir = tempfile::tempdir().unwrap();
        let (inbound, _said) = inbound(dir.path());
        let staff = inbound.roles.standing().staff;
        // What zirc.dev gives, which the standing leaves out.
        let addresses = vec![Address {
            role: "oncall".into(),
            digest: Address::digest_of(SECRET),
            signing: BTreeMap::from([(Tool::Sentry, "sentry-client-secret".to_owned())]),
        }];
        inbound
            .roles
            .set_staff(Given {
                office: None,
                staff,
                addresses,
                version: "2".into(),
            })
            .unwrap();
        let body = include_bytes!("inbound/testdata/sentry_issue_created.json");
        let unsigned = headers(&[("sentry-hook-resource", "issue")]);
        assert_eq!(
            take(&inbound, "oncall", SECRET, &unsigned, body, 0),
            Err(StatusCode::UNAUTHORIZED)
        );
        let signature = zirc_proto::sign_hex("sentry-client-secret", body);
        let mut signed = unsigned.clone();
        signed.insert(
            "sentry-hook-signature",
            HeaderValue::from_str(&signature).unwrap(),
        );
        assert_eq!(
            take(&inbound, "oncall", SECRET, &signed, body, 0),
            Ok((Tool::Sentry, Outcome::Reported))
        );
    }

    #[test]
    fn a_bad_signature_is_refused_and_said_until_a_post_is_heard() {
        let dir = tempfile::tempdir().unwrap();
        let (inbound, _said) = inbound(dir.path());
        let signed = headers(&[
            ("x-github-event", "issues"),
            ("x-hub-signature-256", "sha256=00"),
        ]);
        assert_eq!(
            take(
                &inbound,
                "oncall",
                SECRET,
                &signed,
                include_bytes!("inbound/testdata/github_issues_opened.json"),
                50
            ),
            Err(StatusCode::UNAUTHORIZED)
        );
        // Not heard, but said: when and why, for Connect a tool.
        let tools = inbound.store.of("oncall").tools;
        assert_eq!(tools.len(), 1);
        assert_eq!((tools[0].last, tools[0].last_test), (None, None));
        assert_eq!(tools[0].heard, Some(HeardState::Never));
        assert_eq!(
            tools[0].refused,
            Some(HeardRefused {
                at: 50,
                why: Refused::Signature
            })
        );
        assert_eq!(
            tools[0].said.as_ref().map(|said| said.lead.as_str()),
            Some("Refused a post from GitHub")
        );
        // A wrong address is nobody's to keep; a post heard after ends it.
        assert_eq!(
            take(&inbound, "oncall", "guess", &signed, b"{}", 51),
            Err(StatusCode::NOT_FOUND)
        );
        let ping = headers(&[("x-github-event", "ping")]);
        assert_eq!(
            take(&inbound, "oncall", SECRET, &ping, b"{}", 60),
            Ok((Tool::Github, Outcome::Test))
        );
        assert_eq!(inbound.store.of("oncall").tools[0].refused, None);
    }
}
