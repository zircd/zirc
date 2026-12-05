//! What a person changes of a room through the content API ([`super::content`],
//! [`zirc_proto::rooms`]): its description, anyone's who's in it, and who it's for, an
//! owner's. The server decides both, whatever an app let through; the room's figures and its
//! deletion are beside the purge they share ([`super::room_figures`], [`super::delete_room`]).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use tracing::{info, warn};
use zirc_proto::rooms::Change;

use super::content::{Caller, Role};
use super::{Ergo, RoomAsked, ergo_failed, error};
use crate::teams::{self, Described};

/// The rooms only for who's added to them ([`teams::set_audience`]), by name in lowercase,
/// kept beside Ergo's history: the team sync reads them, to keep the voices that let their
/// people's machines back in, and so does every few minutes' pass for who was invited since.
#[derive(Debug, Default)]
pub(super) struct Added(Mutex<(Option<PathBuf>, BTreeSet<String>)>);

impl Added {
    /// What was kept beside Ergo's `history`, kept there again as it changes.
    pub(super) fn beside(history: &Path) -> Self {
        let path = history.with_file_name("zirc-rooms-added.json");
        let rooms = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self(Mutex::new((Some(path), rooms)))
    }

    /// Every one of them.
    pub(super) fn all(&self) -> BTreeSet<String> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .1
            .clone()
    }

    /// Whether `room` is one.
    pub(super) fn has(&self, room: &str) -> bool {
        let kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.1.contains(&room.to_lowercase())
    }

    /// `room` is one now, or no longer.
    pub(super) fn set(&self, room: &str, only_added: bool) {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let room = room.to_lowercase();
        let changed = if only_added {
            kept.1.insert(room)
        } else {
            kept.1.remove(&room)
        };
        if changed
            && let Some(path) = &kept.0
            && let Err(error) = crate::save_json(path, &kept.1)
        {
            warn!(%error, "couldn't keep which rooms are only for who's added");
        }
    }
}

/// `PUT /rooms?name=`, a [`Change`]: the room's description, for anyone in it, and who it's
/// for, for an owner and never of one of Zirc's own rooms. A person's, never a machine's.
/// Nothing changes unless all that's asked may.
pub(super) async fn change(
    State(ergo): State<Arc<Ergo>>,
    Extension(caller): Extension<Caller>,
    Query(asked): Query<RoomAsked>,
    Json(change): Json<Change>,
) -> Response {
    let name = asked.name;
    if let Some(why) = crate::purge::not_a_channel(&name) {
        return error(StatusCode::BAD_REQUEST, "refused", why);
    }
    if caller.machine {
        return error(
            StatusCode::FORBIDDEN,
            "role",
            "a machine acts for no one here: its person does this",
        );
    }
    let about = match change.about() {
        Ok(about) => about,
        Err(why) => return error(StatusCode::BAD_REQUEST, "refused", why),
    };
    if change.only_added.is_some() {
        if caller.role != Role::Owner {
            let why = "only the organisation's owners choose who a room is for";
            return error(StatusCode::FORBIDDEN, "role", why);
        }
        // The route's caller is an owner here; the rule, zirc-proto's.
        if !zirc_proto::rooms::may_set_audience(zirc_proto::role::Role::Owner, &name) {
            let why = format!("{name} is Zirc's own room: it's for everyone");
            return error(StatusCode::FORBIDDEN, "zircs", why);
        }
    }
    match teams::channels(&ergo.api).await {
        Ok(channels) if channels.contains(&name.to_lowercase()) => {}
        Ok(_) => return error(StatusCode::NOT_FOUND, "not-found", "no room has that name"),
        Err(failure) => return ergo_failed(failure),
    }
    if let Some(about) = &about {
        let asking = [caller.person.to_lowercase(), caller.account.to_lowercase()];
        match teams::describe(&ergo.api, &ergo.operator, &name, about, &asking).await {
            Ok(Described::Done) => info!("a room described"),
            Ok(Described::NotIn) => {
                let why = "only who's in a room changes its description";
                return error(StatusCode::FORBIDDEN, "not-in", why);
            }
            Err(failure) => return ergo_failed(failure),
        }
    }
    if let Some(only_added) = change.only_added {
        let owners = ergo.owners.lock().await.accounts.clone();
        let machines = ergo.machines.owners();
        let set = teams::set_audience(
            &ergo.api,
            &ergo.operator,
            &name,
            only_added,
            &owners,
            machines.as_ref(),
        );
        if let Err(failure) = set.await {
            return ergo_failed(failure);
        }
        ergo.added.set(&name, only_added);
        info!(only_added, "an owner chose who a room is for");
    }
    Json(Change {
        about,
        only_added: change.only_added,
    })
    .into_response()
}

/// Every few minutes, gives whoever was invited to a room only for who's added, and their
/// machines, the voice that lets them back in ([`teams::keep_added`]).
pub(super) async fn keep(ergo: &Ergo) {
    let rooms = ergo.added.all();
    if rooms.is_empty() {
        return;
    }
    let owners = ergo.owners.lock().await.accounts.clone();
    let machines = ergo.machines.owners();
    match teams::keep_added(
        &ergo.api,
        &ergo.operator,
        &rooms,
        &owners,
        machines.as_ref(),
    )
    .await
    {
        // Never which room: the sidecar's log goes to Cloud Logging.
        Ok(outcome) => {
            for problem in outcome.into_values().flatten() {
                warn!(problem, "couldn't keep a room for who's added");
            }
        }
        Err(failure) => warn!(%failure, "couldn't keep the rooms for who's added"),
    }
}
