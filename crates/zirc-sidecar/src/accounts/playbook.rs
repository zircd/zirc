//! The Playbook page's routes on the content API ([`super::content`]): the page as every app
//! draws it, built here from what the server keeps ([`zirc_proto::playbook::page`]), so a
//! lesson's words go from this server to the person's app and nowhere else; and what a person
//! does in an opened row.
//!
//! - anyone: `GET /playbook?sort=last|most&filter=` (a `zirc_proto::playbook::Page`);
//!   `PUT /hints/<id>` (`{"scope", "hint", "session"}`, as `POST /hints` takes it), which puts
//!   that hint in the place of the one `id` names, said to every machine as its removal and
//!   addition; and `DELETE /gotchas/<message id>`, which retires a gotcha as `zirc gotcha
//!   --retire` does, said in the gotchas room by zirc's own account with whose it was.
//! - a person, never a machine: `POST /playbook/suggestions/<id>` (`"keep"` or `"mute"`), as
//!   their 👍 or 👎 to its proposal would be ([`crate::suggestions::decide`]); and `POST
//!   /playbook/seen`, which says the new lessons look right, for the whole office: kept beside
//!   the history ([`SEEN`]), so no lesson kept before then is new.

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use serde::Deserialize;
use tracing::warn;
use zirc_proto::playbook::{Decision, Facts, Sort};

use super::content::Caller;
use super::{Ergo, ergo_failed, error, gotchas_for, say_as_zirc, usage_now};

/// Where the server keeps when someone last said the new lessons look right, beside Ergo's
/// history: `{"at": "<RFC 3339>", "by": "<person>"}`.
const SEEN: &str = "playbook-seen.json";

/// When someone last said the new lessons look right, if anyone has.
fn seen(history: &std::path::Path) -> Option<String> {
    let bytes = std::fs::read(history.with_file_name(SEEN)).ok()?;
    let kept: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    kept["at"].as_str().map(str::to_owned)
}

/// `POST /playbook/seen`: a person says the new lessons look right, for the whole office.
pub(super) async fn looks_right(
    State(ergo): State<Arc<Ergo>>,
    Extension(caller): Extension<Caller>,
) -> Response {
    if caller.machine {
        return error(
            StatusCode::FORBIDDEN,
            "role",
            "only a person says the new lessons look right, never a machine",
        );
    }
    let at = jiff::Timestamp::now().to_string();
    let path = ergo.history.with_file_name(SEEN);
    match crate::save_json(&path, &serde_json::json!({ "at": at, "by": caller.person })) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(failure) => ergo_failed(failure),
    }
}

/// What `GET /playbook` is asked.
#[derive(Deserialize)]
pub(super) struct Asked {
    #[serde(default)]
    sort: Sort,
    #[serde(default)]
    filter: String,
}

/// `GET /playbook`: the page.
pub(super) async fn page(
    State(ergo): State<Arc<Ergo>>,
    headers: HeaderMap,
    Query(asked): Query<Asked>,
) -> Response {
    let hints = ergo.hints.listing().await;
    let gotchas = match gotchas_for(&ergo, &headers).await {
        Ok(listing) => listing,
        Err(response) => return *response,
    };
    let usage = match usage_now(&ergo).await {
        Ok(usage) => usage,
        Err(response) => return *response,
    };
    let seen = seen(&ergo.history);
    let now = jiff::Timestamp::now();
    let week = std::time::Duration::from_hours(24 * u64::from(zirc_proto::playbook::NEW_DAYS));
    let new_days_ago = now.checked_sub(week).unwrap_or(now).to_string();
    let history = ergo.history.clone();
    let suggestions =
        match tokio::task::spawn_blocking(move || crate::suggestions::listed(&history)).await {
            Ok(suggestions) => suggestions,
            Err(failure) => return ergo_failed(failure),
        };
    let facts = Facts {
        hints: &hints.hints,
        gotchas: &gotchas.gotchas,
        usage: &usage,
        suggestions: &suggestions,
        sort: asked.sort,
        filter: &asked.filter,
        new_days_ago: &new_days_ago,
        seen: seen.as_deref(),
    };
    Json(zirc_proto::playbook::page(&facts)).into_response()
}

/// `DELETE /gotchas/<message id>`: retires the gotcha, said in the gotchas room for every
/// machine, as `zirc gotcha --retire` says it, with who retired it.
pub(super) async fn retire_gotcha(
    State(ergo): State<Arc<Ergo>>,
    Extension(caller): Extension<Caller>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    use zirc_proto::gotchas::{self, RETIRED, Retired};
    let listing = match gotchas_for(&ergo, &headers).await {
        Ok(listing) => listing,
        Err(response) => return *response,
    };
    let Some(listed) = listing
        .gotchas
        .into_iter()
        .find(|listed| listed.gotcha.id.as_deref() == Some(id.as_str()))
    else {
        return error(StatusCode::NOT_FOUND, "not-found", "no gotcha has that id");
    };
    let event = zirc_proto::Event::Custom {
        kind: RETIRED.to_owned(),
        data: serde_json::to_value(Retired::of(&listed.gotcha)).unwrap_or_default(),
        text: format!(
            "{} {}",
            caller.person,
            gotchas::retired_text(&listed.gotcha)
        ),
    };
    match say_as_zirc(&ergo, gotchas::CHANNEL, event, Some(listed.repository)).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(failure) => {
            warn!(%failure, "couldn't retire a gotcha");
            error(StatusCode::BAD_GATEWAY, "say", failure)
        }
    }
}

/// `POST /playbook/suggestions/<id>`: a person keeps or mutes a suggested lesson, as their
/// reaction to its proposal would; each step said as zirc's own account, as a round says it.
pub(super) async fn decide(
    State(ergo): State<Arc<Ergo>>,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
    Json(decision): Json<Decision>,
) -> Response {
    if caller.machine {
        return error(
            StatusCode::FORBIDDEN,
            "role",
            "only a person keeps or mutes a suggestion, never a machine",
        );
    }
    let history = ergo.history.clone();
    let now = u64::try_from(jiff::Timestamp::now().as_second()).unwrap_or_default();
    let keep = decision == Decision::Keep;
    let person = caller.person.clone();
    let decided = tokio::task::spawn_blocking(move || {
        crate::suggestions::decide(&history, &id, keep, &person, now)
    })
    .await;
    let says = match decided {
        Ok(Ok(says)) => says,
        Ok(Err(failure)) => return ergo_failed(failure),
        Err(failure) => return ergo_failed(failure),
    };
    if says.is_empty() {
        return error(
            StatusCode::NOT_FOUND,
            "not-found",
            "no suggestion with that id waits for a decision",
        );
    }
    for say in says {
        if let Err(failure) = say_as_zirc(&ergo, &say.channel, say.event, say.repo).await {
            warn!(%failure, "couldn't say a suggestion");
        }
    }
    StatusCode::NO_CONTENT.into_response()
}
