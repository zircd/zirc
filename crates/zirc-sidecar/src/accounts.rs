//! The tenant's account endpoint, which zirc.dev's web app uses to manage the server's IRC
//! accounts: people's and machines' (docs/accounts.md). It runs in the sidecar beside Ergo,
//! on the pod network, behind a per-tenant token (secret `ergo-accounts`) and a network
//! policy that lets in only the environment's web app.
//!
//! - `PUT /v1/accounts/<name>` `{"passphrase"}`: registers the account (201), or sets the
//!   passphrase of one that exists (200). It's in force when this answers.
//! - `DELETE /v1/accounts/<name>`: erases the account (`NickServ ERASE`): its connections are
//!   dropped, its passphrase and every record of it go, and its name is free to register
//!   again (200, also when there was no such account). zirc.dev does this when a handle
//!   changes, a member leaves and a machine is revoked: accounts are never locked
//!   (docs/accounts.md).
//! - `PUT /v1/accounts/<name>/keys/<key>` `{"label"}`: lets a device sign in to the account
//!   with its key (`crate::signin`; `<key>` is its public key, `zirc_proto::device_key`): 201
//!   when it's new, and the person is told by a message from the server, 200 when it was
//!   there (its label set): `{"key", "active"}`. Where the server doesn't take device keys
//!   (`accounts.deviceKeys` off), 200 with `active` false, and nothing is kept. 404 for no such account, 409 `too-many` past
//!   `signin::MAX_KEYS`. `DELETE` takes it away: `{"removed"}` (200); connections it made
//!   stay until they end. `GET /v1/accounts/<name>/keys`: `{"keys": [{"key", "label",
//!   "addedAt", "lastUsed"}]}`. Erasing the account takes its keys too.
//! - `GET /v1/accounts`: `{"accounts": [{"name", "connected", "sessions", "lastSeen"}]}`
//!   (`sessions` is 1 for an account that's connected, however many clients it has: [`sessions`]),
//!   `lastSeen` when it was last seen connected, sampled every few minutes over 90 days, or
//!   `null` for never.
//! - `PUT /v1/accounts/<name>/profile` `{"name", "avatar"}`: the account's name and picture
//!   (an https URL, or `null`), as IRC METADATA `display-name` and `avatar`
//!   (`crate::profiles`): `{"applied"}`, false when it's a machine that isn't on, which gets
//!   them as it comes on.
//! - `GET /v1/messages?q=<text>&channel=<#channel>`: the newest channel messages containing
//!   the text, for the organisation's owners to find one to remove: `{"messages": [{"msgid",
//!   "channel", "time", "nick", "account", "text"}]}`. Never direct messages.
//! - `DELETE /v1/messages/<msgid>`: removes a channel message from the history, telling the
//!   clients that take `draft/message-redaction`, and scrubs Ergo's disk of it
//!   (`crate::trim`): `{"removed", "channel", "scrubbed"}` (200).
//!
//! - `POST /v1/say` `{"nick", "channel", "kind", "text", "data"}`: posts a custom event into
//!   a channel as an integration, `zirc-<name>` (`crate::say`), for what zirc.dev posts as one:
//!   `{"posted"}` (200), 400 for what can't be said, 502 when the server won't take it.
//!
//! - `GET /v1/activity?since=<nanoseconds>&after=<id>&limit=<n>`: the organisation's activity
//!   (`crate::activity`), oldest first, for zirc.dev's dashboard of how its team works
//!   together: `{"rows": [{"id", "nanotime", "kind", "channel", "account", "session", "level",
//!   "task", "data", …}]}`, metadata only, never what anyone said; page with the last `id`.
//!   With `&collapse=true`, a session's working set said again in the same hour is left out.
//! - `GET /v1/firsts`: the first time each onboarding signal the activity store sees was seen
//!   from each account (`zirc_proto::onboarding::Firsts`), for zirc.dev to record the steps its
//!   members reached: `{"firsts": [{"signal", "account", "at"}]}`, never what anyone said.
//!
//! - `GET /v1/push`: `{"vapidKey"}`, the key the pusher signs its pushes with
//!   (`crate::pusher`), for zirc.dev to check the pushes it relays to phones; `null` while
//!   push is off.
//! - `PUT /v1/push/phones` (`zirc_proto::push::PHONES_PATH`) with a `zirc_proto::push::Phone`:
//!   registers a phone with the pusher for an account, as zirc.dev does for each organisation
//!   on a phone other than the one it shows (204; 404 while push is off). `DELETE` with the
//!   same takes it away again. Erasing an account forgets its phones too.
//! - `GET /v1/server`: how the server is now, for its Server tab: `{"version", "startedAt",
//!   "connections": {"people", "agents", "other"}, "storage": {"usedBytes", "sizeBytes"}}`.
//!   People and agents are those connected now; `other`, every other client: whoever has
//!   only the gate password.
//! - `GET /v1/channels`: the server's channels for its members' dashboard, busiest first:
//!   `{"channels": [{"name", "users", "messagesLastHour"}]}` (`crate::exporter::channels`).
//!   Read-only. Channels' names are served from here, never put in metrics: nothing about a
//!   conversation goes to Google.
//! - `GET /v1/channels/purge`: the channels that look like a repository's from before 20 Nov
//!   2026, which `//ops:purge-channels` offers to purge: `{"channels": ["#monorepo", …]}`
//!   (`crate::purge::old_rooms`). `POST` with `{"channels": […]}` purges those, history and
//!   all, never the organisation's own rooms (`crate::purge`).
//!
//! The same content routes, with people's own tokens rather than this endpoint's, are served at
//! the server's host name, where the server's desired state turns them on ([`content`]).
//!
//! Errors are `{"error", "message"}`: 400 `invalid`, 401, 404 `not-found`, 409 `reserved`
//! (a name once unregistered rather than erased, which Ergo doesn't give out again), 502 `ergo`, 503 `starting`
//! (Ergo is still starting: try again in a moment). Passphrases are never logged or echoed.

use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Path, Query, Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use tracing::{debug, info, warn};

use crate::ergo::{Api, Operator, OperatorError};
use crate::history::{self, Conversation, Viewer};
use crate::{profiles, say, signin, teams, trim, usage};
use zirc_proto::colleagues::Colleagues;
use zirc_proto::desired::Visibility;

mod connected;
pub mod content;
mod playbook;
mod rooms;

// The sidecar flattens this beside the exporter's `Options`: each needs a group of its own.
#[derive(Clone, Debug, clap::Args)]
#[group(id = "accounts")]
/// The sidecar's options for its account endpoint, flattened beside the others.
pub struct Options {
    /// Where to serve the account endpoint.
    #[arg(long, default_value = "0.0.0.0:9101")]
    pub accounts_listen: SocketAddr,

    /// The token callers must present, from the tenant's `ergo-accounts` secret.
    #[arg(long, env = "ACCOUNTS_TOKEN", hide_env_values = true)]
    pub accounts_token: String,

    /// Ergo's loopback IRC listener, for the operator.
    #[arg(long, default_value = "127.0.0.1:6668")]
    pub irc: SocketAddr,

    /// The operator's password, from the tenant's `ergo-oper` secret.
    #[arg(long, env = "OPER_PASSWORD", hide_env_values = true)]
    pub oper_password: String,

    /// The gate password, while the server has one.
    #[arg(long, env = "GATE_PASSWORD", hide_env_values = true)]
    pub gate_password: Option<String>,

    /// The token the controller presents to set the server's teams (`PUT /v1/teams`), from
    /// the tenant's `ergo-controller` secret. Without it, teams can't be set.
    #[arg(long, env = "CONTROLLER_TOKEN", hide_env_values = true)]
    pub controller_token: Option<String>,

    /// Where to serve the content API ([`content`]), which the edge sends the server's host
    /// name to.
    #[arg(long, default_value = "0.0.0.0:9102")]
    pub content_listen: SocketAddr,

    /// The server's host name, which devices' tokens must be for (`crate::signin`). Without
    /// it, no device key signs in.
    #[arg(long, env = "SERVER_NAME")]
    pub server_name: Option<String>,

    /// Where to answer Ergo's logins; beside its history when left out.
    #[arg(long)]
    pub auth_socket: Option<PathBuf>,

    /// Who sends people's pushes, as their VAPID signature says: zirc.dev's address, which
    /// relays them to phones. Without it, nothing is pushed (`crate::pusher`).
    #[arg(long, env = "PUSH_SUBSCRIBER")]
    pub push_subscriber: Option<String>,
}

struct Ergo {
    api: Api,
    operator: Operator,
    token: String,
    controller_token: Option<String>,
    /// The owners the controller last asked for, and the channels they have ops in.
    owners: tokio::sync::Mutex<Owners>,
    /// Whose each machine is, as zirc.dev says.
    machines: crate::machines::Machines,
    /// The rooms only for who's added to them ([`rooms::Added`]).
    added: rooms::Added,
    /// The invite-only team channels the controller last asked for, to let a new account in
    /// at once if it's one of theirs ([`admit`]).
    invite_only: tokio::sync::Mutex<Vec<teams::Channel>>,
    /// Ergo's loopback listener and its gate password, where integrations connect to say
    /// something (`crate::say`).
    irc: SocketAddr,
    gate: Option<String>,
    /// Posts being made now: a few at once, and the rest told to come back.
    says: tokio::sync::Semaphore,
    /// Ergo's history database.
    history: PathBuf,
    /// When each account last had a client connected (`usage`).
    seen: tokio::sync::Mutex<usage::Seen>,
    /// The integrations' and zirc's own nicks known to have their account
    /// ([`integration_account`]), so a post doesn't ask Ergo to make it again.
    integrations: std::sync::Mutex<BTreeSet<String>>,
    /// Who's connected, as Ergo says it when it changes (`crate::presence`).
    presence: Arc<crate::presence::Presence>,
    /// Who's connected, as Ergo last said when asked, where that isn't known ([`sessions`]).
    connected: connected::Connected,
    /// Who may read what, as the controller last said (`history`); until it says, each
    /// person only their own.
    visibility: tokio::sync::Mutex<Option<Visibility>>,
    /// Searches running now: a few at once, and the rest told to come back.
    searches: tokio::sync::Semaphore,
    /// People's and machines' names and pictures (`crate::profiles`).
    profiles: tokio::sync::Mutex<profiles::Profiles>,
    /// Devices' keys, and the login log (`crate::signin`).
    signin: Arc<signin::Signin>,
    /// The content API's settings, as the controller last said; `None` while it's off
    /// ([`content`]).
    content: tokio::sync::Mutex<Option<teams::Content>>,
    /// The keys zirc.dev signs browser logins with, as the controller last said (PEM).
    token_keys: tokio::sync::Mutex<Vec<String>>,
    /// The content API's access log ([`content::Access`]).
    access: signin::Log<content::Access>,
    /// What members' agents may do with other members and theirs, as last said in `#ops`
    /// since the sidecar started ([`tell_colleagues`]).
    colleagues: tokio::sync::Mutex<Option<Colleagues>>,
    /// The team's own hints (`crate::hints`).
    hints: crate::hints::Store,
    /// The relay the pusher pushes through, while it runs (`crate::pusher`).
    push_subscriber: Option<String>,
    /// The organisation's roles (`crate::coworkers`).
    roles: crate::coworkers::Coworkers,
    /// When each role last heard each tool at its address (`crate::inbound`).
    inbound: crate::inbound::Store,
    /// What each worktree is changing, as machines tell the recorder (`crate::recorder`).
    working: Arc<crate::recorder::WorkingSets>,
    /// What the roles' nicks are to say, until [`run`] starts their host.
    roles_said:
        std::sync::Mutex<Option<tokio::sync::mpsc::UnboundedReceiver<crate::coworkers::Said>>>,
}

#[derive(Default)]
struct Owners {
    accounts: BTreeSet<String>,
    done: BTreeSet<String>,
}

/// How often the sidecar looks for channels made since, to give the owners ops in.
const SWEEP: Duration = Duration::from_secs(30);

/// How many sweeps pass between looks at the rooms only for who's added ([`rooms::keep`]):
/// five minutes, as each look logs the founder in.
const KEEP_ADDED_EVERY: u32 = 10;

/// Serves the account endpoint until the process ends, and meanwhile keeps the people's
/// accounts made before it set them always-on ([`keep_people_on`]).
///
/// # Errors
///
/// When it can't listen.
pub async fn run(options: Options, api: Api, history: PathBuf) -> std::io::Result<()> {
    let listen = options.accounts_listen;
    tokio::spawn(keep_people_on(api.clone()));
    let ergo = ergo(&options, api, history);
    tokio::spawn(sweep(ergo.clone()));
    tokio::spawn(note_connected(ergo.clone()));
    tokio::spawn(keep_profiles(ergo.clone()));
    tokio::spawn(suggest(ergo.clone()));
    tokio::spawn(announce_firsts(ergo.clone()));
    // The recorder of machines' activity records, beside the history (crate::recorder).
    let recorder = crate::recorder::Recorder {
        host: ergo.irc.ip().to_string(),
        port: ergo.irc.port(),
        gate: ergo.gate.clone(),
        token: ergo.token.clone(),
        history: ergo.history.clone(),
        presence: Some((ergo.presence.clone(), ergo.api.clone())),
        working: ergo.working.clone(),
    };
    let keeper = ergo.clone();
    tokio::spawn(recorder.run(move |reset| {
        let ergo = keeper.clone();
        async move {
            integration_account(&ergo, zirc_proto::activity::RECORDER, reset)
                .await
                .is_ok()
        }
    }));
    // What reaches people's phones, decided here (crate::pusher), where pushes go somewhere.
    if let Some(subscriber) = options.push_subscriber.clone() {
        let pusher = crate::pusher::Pusher {
            host: ergo.irc.ip().to_string(),
            port: ergo.irc.port(),
            gate: ergo.gate.clone(),
            token: ergo.token.clone(),
            history: ergo.history.clone(),
            api: ergo.api.clone(),
            subscriber,
            delay: crate::pusher::DELAY,
            machines: ergo.machines.clone(),
            roles: ergo.roles.clone(),
        };
        let keeper = ergo.clone();
        tokio::spawn(pusher.run(move |reset| {
            let ergo = keeper.clone();
            async move {
                integration_account(&ergo, zirc_proto::push::PUSHER, reset)
                    .await
                    .is_ok()
            }
        }));
    }
    spawn_roles(&ergo);
    tokio::spawn(retire_workflow_accounts(ergo.clone()));
    // What's reported in #ops (crate::reports): each wakes the job's holder once a kind's
    // time, through the coworker's nick, or waits for the next.
    tokio::spawn(crate::reports::follow(
        ergo.history.clone(),
        ergo.roles.clone(),
    ));
    // Ergo's logins: when the socket can't be had, passphrases still work, as Ergo checks
    // them itself when the sidecar doesn't answer, and everything else here goes on.
    let socket = options
        .auth_socket
        .clone()
        .unwrap_or_else(|| signin::socket_beside(&ergo.history));
    let answering = ergo.signin.clone();
    tokio::spawn(async move {
        if let Err(error) = signin::serve(socket, answering).await {
            warn!(%error, "can't answer Ergo's logins");
        }
    });
    // The listener the edge sends the server's host name to: the content API, and roles'
    // addresses (crate::inbound).
    let public = tokio::net::TcpListener::bind(options.content_listen).await?;
    let (no_desk, began) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(tell_no_desk(ergo.clone(), began));
    let inbound = crate::inbound::router(crate::inbound::Inbound {
        roles: ergo.roles.clone(),
        store: ergo.inbound.clone(),
        no_desk: Some(no_desk),
    });
    tokio::spawn(axum::serve(public, content::router(ergo.clone()).merge(inbound)).into_future());
    axum::serve(tokio::net::TcpListener::bind(listen).await?, routes(ergo)).await
}

/// Tells the office's owners, as zirc's own account, of each tool that began reporting what no
/// desk takes, once a stretch (the user's choices, 9 Dec 2026): with a link to its
/// Integrations page where zirc.dev said where the office is. Told whether or not they're on,
/// as a new device is: their accounts are always-on, and it reaches their phones as a push. A
/// failure to tell is logged; the tool's row on Integrations says so either way.
async fn tell_no_desk(
    ergo: Arc<Ergo>,
    mut began: tokio::sync::mpsc::UnboundedReceiver<zirc_proto::inbound::Tool>,
) {
    while let Some(tool) = began.recv().await {
        let owners: Vec<String> = ergo.owners.lock().await.accounts.iter().cloned().collect();
        if owners.is_empty() {
            continue;
        }
        let text = zirc_proto::inbound::no_desk_told(tool, ergo.roles.office().as_deref());
        if let Err(failure) = ergo
            .operator
            .direct(zirc_proto::names::SYSTEM, &owners, &text)
            .await
        {
            warn!(%failure, tool = tool.as_str(), "couldn't tell the owners of a tool no desk takes");
        }
    }
}

/// The accounts the retired workflows ran as, on the one server that ran them (zirc's own
/// organisation's): their host and each workflow's nick. Workflows went whole on 24 Nov 2026,
/// and the user chose to erase these with them rather than leave them counted as accounts;
/// this goes once every tenant's sidecar has run it.
const RETIRED_WORKFLOW_ACCOUNTS: [&str; 6] = [
    "zirc-workflows",
    "master_bot",
    "flake_bot",
    "warn_bot",
    "k8s_bot",
    "drill_bot",
];

/// How often erasing the retired accounts is tried before it's left to the next start.
const RETIRE_TRIES: u32 = 10;

/// Erases those of [`RETIRED_WORKFLOW_ACCOUNTS`] the server still has, once Ergo answers:
/// their past messages stay in its history under their names.
async fn retire_workflow_accounts(ergo: Arc<Ergo>) {
    for _ in 0..RETIRE_TRIES {
        match registered(&ergo.api).await {
            Ok(accounts) => {
                for name in accounts.iter().filter(|name| {
                    RETIRED_WORKFLOW_ACCOUNTS.contains(&name.to_lowercase().as_str())
                }) {
                    match ergo.operator.erase(name).await {
                        Ok(()) => info!(account = %name, "erased a retired workflow's account"),
                        Err(failure) => {
                            warn!(account = %name, %failure, "couldn't erase a retired workflow's account");
                        }
                    }
                }
                return;
            }
            Err(failure) => {
                debug!(%failure, "Ergo isn't answering yet: erasing the retired accounts waits");
            }
        }
        tokio::time::sleep(SWEEP).await;
    }
}

/// Every so often, gives the owners ops in the channels made since (`teams::sweep`).
async fn sweep(ergo: Arc<Ergo>) {
    let mut every = tokio::time::interval(SWEEP);
    let mut ticks = 0_u32;
    loop {
        every.tick().await;
        ticks = ticks.wrapping_add(1);
        if ticks.is_multiple_of(KEEP_ADDED_EVERY) {
            rooms::keep(&ergo).await;
        }
        let mut owners = ergo.owners.lock().await;
        match teams::sweep(&ergo.api, &ergo.operator, &owners.accounts, &owners.done).await {
            Ok(outcome) => {
                // Never which channel: the sidecar's log goes to Cloud Logging, and nothing
                // about a conversation goes to Google.
                for (channel, problem) in outcome {
                    match problem {
                        None => {
                            info!("owners given ops");
                            owners.done.insert(channel);
                        }
                        Some(problem) => warn!(problem, "couldn't give owners ops"),
                    }
                }
            }
            Err(failure) => warn!(%failure, "couldn't look for new channels"),
        }
    }
}

/// Every so often, notes who's connected, for the usage the controller asks for.
async fn note_connected(ergo: Arc<Ergo>) {
    let mut every = tokio::time::interval(usage::SAMPLE);
    loop {
        every.tick().await;
        match sessions(&ergo).await {
            Ok(accounts) => {
                let connected = accounts.iter().filter(|(_, n)| *n > 0).map(|(a, _)| a);
                let now = jiff::Timestamp::now().as_second();
                ergo.seen.lock().await.note(connected, now);
            }
            Err(failure) if failure.is_connect() => {}
            Err(failure) => warn!(%failure, "couldn't note who's connected"),
        }
    }
}

/// The endpoint's routes, `/healthz` unauthenticated.
pub fn router(options: &Options, api: Api, history: PathBuf) -> Router {
    routes(ergo(options, api, history))
}

fn ergo(options: &Options, api: Api, history: PathBuf) -> Arc<Ergo> {
    let (roles, roles_said) = crate::coworkers::Coworkers::beside(&history);
    Arc::new(Ergo {
        roles,
        inbound: crate::inbound::Store::beside(&history),
        roles_said: std::sync::Mutex::new(Some(roles_said)),
        working: Arc::default(),
        api,
        operator: Operator {
            host: options.irc.ip().to_string(),
            port: options.irc.port(),
            server_password: options.gate_password.clone().filter(|p| !p.is_empty()),
            password: options.oper_password.clone(),
            founder: crate::ergo::FounderTurn::default(),
        },
        token: options.accounts_token.clone(),
        controller_token: options.controller_token.clone().filter(|t| !t.is_empty()),
        irc: options.irc,
        gate: options.gate_password.clone().filter(|p| !p.is_empty()),
        says: tokio::sync::Semaphore::new(SAYS),
        owners: tokio::sync::Mutex::default(),
        machines: crate::machines::Machines::beside(&history),
        added: rooms::Added::beside(&history),
        invite_only: tokio::sync::Mutex::default(),
        seen: tokio::sync::Mutex::new(usage::Seen::beside(&history)),
        integrations: std::sync::Mutex::default(),
        presence: Arc::default(),
        connected: connected::Connected::default(),
        profiles: tokio::sync::Mutex::new(profiles::Profiles::beside(&history)),
        signin: Arc::new(signin::Signin::beside(
            &history,
            options.server_name.clone(),
            jiff::Timestamp::now().as_second(),
        )),
        visibility: tokio::sync::Mutex::new(None),
        content: tokio::sync::Mutex::new(None),
        token_keys: tokio::sync::Mutex::default(),
        access: content::access_log(&history, jiff::Timestamp::now().as_second()),
        colleagues: tokio::sync::Mutex::new(None),
        hints: crate::hints::Store::beside(&history),
        searches: tokio::sync::Semaphore::new(SEARCHES),
        history,
        push_subscriber: options.push_subscriber.clone(),
    })
}

fn routes(ergo: Arc<Ergo>) -> Router {
    // Teams are the controller's to set, from the ZircServer's spec, and usage its to count;
    // neither is the web app's. Roles are the web app's: its admins define them on zirc.dev.
    let teams = Router::new()
        .route("/v1/teams", put(set_teams))
        .route("/v1/settings", put(set_settings))
        .route("/v1/usage", get(count_usage))
        .route_layer(middleware::from_fn_with_state(
            ergo.clone(),
            authorize_controller,
        ));
    Router::new()
        .route(zirc_proto::roles::ACCOUNTS_PATH, get(roles_shown))
        .route("/v1/accounts", get(list))
        .route("/v1/accounts/{name}", put(upsert).delete(erase))
        .route("/v1/accounts/{name}/profile", put(set_profile))
        .route("/v1/accounts/{name}/role", get(account_role))
        .route("/v1/accounts/{name}/keys", get(list_keys))
        .route(
            "/v1/accounts/{name}/keys/{key}",
            put(add_key).delete(remove_key),
        )
        .route("/v1/messages", get(find_messages))
        .route("/v1/activity", get(read_activity))
        .route(
            zirc_proto::onboarding::FIRSTS_PATH,
            get(read_firsts).post(first_heard),
        )
        .route(zirc_proto::working::PATH, get(sessions_standing))
        .route("/v1/say", post(say))
        .route("/v1/push", get(push_key))
        .route(
            zirc_proto::push::PHONES_PATH,
            put(add_phone).delete(remove_phone),
        )
        .route("/v1/server", get(describe))
        .route(zirc_proto::coworkers::ACCOUNTS_PATH, put(set_staff))
        .route(zirc_proto::job_report::WAKES_PATH, get(role_wakes))
        .route(zirc_proto::inbound::HEARD_PATH, get(role_heard))
        .route("/v1/roles/{role}/heard/{tool}", delete(forget_heard))
        .route("/v1/channels", get(list_channels))
        .route("/v1/channels/purge", get(old_channels).post(purge_channels))
        .route("/v1/history", get(read_history))
        .route("/v1/conversations", get(list_conversations))
        .route(
            "/v1/messages/{msgid}",
            axum::routing::delete(remove_message),
        )
        .route_layer(middleware::from_fn_with_state(ergo.clone(), authorize))
        .merge(teams)
        .route("/healthz", get(|| async { "ok" }))
        .with_state(ergo)
}

/// The person `name` is, a machine's being its owner's, and their role by the owners and admins
/// the server was last told of: for the server's own services, such as a self-hosted server's
/// files (who may remove one). 404 for an account that's nobody's, such as an integration's.
async fn account_role(State(ergo): State<Arc<Ergo>>, Path(name): Path<String>) -> Response {
    let Some(person) = content::person_of(&name, &ergo.machines) else {
        return error(
            StatusCode::NOT_FOUND,
            "not_found",
            "no person has that account",
        );
    };
    let owners = ergo.owners.lock().await.accounts.clone();
    let role = match ergo.content.lock().await.as_ref() {
        Some(told) => content::role_of(&person, &owners, told),
        None if owners.contains(&person) => content::Role::Owner,
        None => content::Role::Member,
    };
    Json(json!({"person": person, "role": role})).into_response()
}

async fn authorize(State(ergo): State<Arc<Ergo>>, request: Request, next: Next) -> Response {
    let presented = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));
    match presented {
        Some(token) if same(token.as_bytes(), ergo.token.as_bytes()) => next.run(request).await,
        _ => error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "a valid bearer token is needed",
        ),
    }
}

async fn authorize_controller(
    State(ergo): State<Arc<Ergo>>,
    request: Request,
    next: Next,
) -> Response {
    let presented = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));
    match (presented, &ergo.controller_token) {
        (Some(token), Some(expected)) if same(token.as_bytes(), expected.as_bytes()) => {
            next.run(request).await
        }
        _ => error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "only the controller sets teams",
        ),
    }
}

/// Makes the server's team channels as the controller asks, and says how each came out:
/// `{"channels": {"#name": null | "what went wrong"}}`.
/// Starts the organisation's roles' nicks (`crate::coworkers`), each as its own account, refused
/// where the name is someone's.
fn spawn_roles(ergo: &Arc<Ergo>) {
    let said = ergo
        .roles_said
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    if let Some(said) = said {
        let host = crate::coworkers::Host {
            host: ergo.irc.ip().to_string(),
            port: ergo.irc.port(),
            gate: ergo.gate.clone(),
            token: ergo.token.clone(),
            machines: ergo.machines.clone(),
            roles: ergo.roles.clone(),
        };
        let keeper = ergo.clone();
        tokio::spawn(host.run(
            move |nick| {
                let ergo = keeper.clone();
                async move {
                    if someones(&ergo, &nick).await
                        || integration_account(&ergo, &nick, false).await.is_err()
                    {
                        return false;
                    }
                    // Its host says it's a role, as a machine's says whose it is.
                    let host = zirc_proto::names::role_host(&nick);
                    match ergo
                        .operator
                        .hostserv(&[format!("SET {nick} {host}")])
                        .await
                    {
                        Ok(answers) if answers.first().is_some_and(|a| hosts_set(a)) => {}
                        Ok(answers) => debug!(nick, ?answers, "couldn't set a role's host yet"),
                        Err(failure) => warn!(%failure, nick, "couldn't set a role's host"),
                    }
                    tokio::spawn(role_look_on_connect(ergo.clone(), nick));
                    true
                }
            },
            said,
        ));
    }
    tokio::spawn(erase_left_roles_each_change(ergo.clone()));
}

/// How often the server looks for a removed role's nick when no role changes: what finds one
/// left from before the sidecar looked at all, or whose erasing failed.
const LEFT_ROLES_EVERY: Duration = Duration::from_mins(10);

/// Erases removed roles' nicks ([`erase_left_roles`]) each time the roles change, and once a
/// [`LEFT_ROLES_EVERY`] besides.
async fn erase_left_roles_each_change(ergo: Arc<Ergo>) {
    let mut names = ergo.roles.names();
    loop {
        erase_left_roles(&ergo).await;
        tokio::select! {
            changed = names.changed() => if changed.is_err() { return },
            () = tokio::time::sleep(LEFT_ROLES_EVERY) => {}
        }
    }
}

/// Erases each account whose host says it's a role's nick (`role/<name>`) where the server
/// has no such role now: a job removed on zirc.dev took its role's connection, but its
/// account stayed on (always-on, as every name without a hyphen is), and every app went on
/// showing it under Coworkers (`testrole`, 28 Nov 2026). Only the server's operator gives an
/// account a role's host, so no person's or machine's reads as one.
async fn erase_left_roles(ergo: &Ergo) {
    let registered = match registered(&ergo.api).await {
        Ok(names) => names,
        Err(failure) => {
            debug!(%failure, "couldn't list Ergo's accounts to look for removed roles");
            return;
        }
    };
    let registered: BTreeSet<String> = registered
        .into_iter()
        .map(|name| name.to_lowercase())
        .collect();
    let mut gone: Vec<String> = Vec::new();
    let candidates: Vec<String> = registered
        .iter()
        .filter(|name| {
            *name != teams::FOUNDER
                && !ergo.roles.is_coworker(name)
                && ergo.machines.owner(name).is_none()
        })
        .cloned()
        .collect();
    let hosts = match ergo.operator.hosts(&candidates).await {
        Ok(hosts) => hosts,
        Err(failure) => {
            warn!(%failure, "couldn't read accounts' hosts to look for removed roles");
            return;
        }
    };
    for (name, host) in candidates.iter().zip(hosts) {
        let left = host
            .as_deref()
            .and_then(zirc_proto::names::role_from_host)
            .is_some();
        // A role made again since the look began keeps its nick.
        if !left || ergo.roles.is_coworker(name) {
            continue;
        }
        match erase_account(ergo, name).await {
            Ok(()) => {
                info!(account = name, "erased a removed role's nick");
                gone.push(name.clone());
            }
            Err(failure) => warn!(%failure, account = name, "couldn't erase a removed role's nick"),
        }
    }
    // What was said with a desk goes with it (the user's choice, 5 Dec 2026: "let's delete
    // the history"): one erased just now, and each handle zirc.dev says a desk once had, where
    // no account has it now, so one a person has since taken is left alone.
    for was in ergo.roles.former() {
        if !gone.contains(&was) && !registered.contains(&was) && ergo.machines.owner(&was).is_none()
        {
            gone.push(was);
        }
    }
    let mut deleted = 0;
    for name in &gone {
        deleted += forget_direct(ergo, name).await;
    }
    if deleted > 0 {
        scrub_purged(ergo).await;
    }
}

/// Deletes every direct message Ergo's history keeps with `account`, a desk's handle that's
/// gone ([`trim::direct_msgids`]): how many went. Nothing said in a room is touched.
async fn forget_direct(ergo: &Ergo, account: &str) -> usize {
    let history = ergo.history.clone();
    let name = account.to_owned();
    let ids = match tokio::task::spawn_blocking(move || trim::direct_msgids(&history, &name)).await
    {
        Ok(Ok(ids)) => ids,
        Ok(Err(failure)) => {
            warn!(%failure, account, "couldn't read a gone desk's direct messages");
            return 0;
        }
        Err(failure) => {
            warn!(%failure, account, "couldn't read a gone desk's direct messages");
            return 0;
        }
    };
    if ids.is_empty() {
        return 0;
    }
    match ergo.operator.delete_messages(&ids).await {
        Ok(deleted) => {
            info!(account, deleted, "deleted a gone desk's direct messages");
            deleted
        }
        Err(failure) => {
            warn!(%failure, account, "couldn't delete a gone desk's direct messages");
            0
        }
    }
}

/// `GET /v1/roles/<role>/heard`: when the role last heard each tool at its address
/// ([`zirc_proto::inbound::Heard`]).
async fn role_heard(State(ergo): State<Arc<Ergo>>, Path(role): Path<String>) -> Response {
    Json(ergo.inbound.of(&role)).into_response()
}

/// `DELETE /v1/roles/<role>/heard/<tool>`: forgets when the role's address heard the tool, for
/// an operator to drop what a test post left, through the account endpoint; `{"forgot": false}` where
/// it hadn't heard it.
async fn forget_heard(
    State(ergo): State<Arc<Ergo>>,
    Path((role, tool)): Path<(String, zirc_proto::inbound::Tool)>,
) -> Response {
    let forgot = ergo.inbound.forget(&role, tool);
    info!(
        tool = tool.as_str(),
        forgot, "forgot when a role heard a tool"
    );
    Json(json!({"forgot": forgot})).into_response()
}

/// `PUT /v1/staff`: the organisation's coworkers and jobs, whole
/// ([`zirc_proto::coworkers::Given`]), as zirc.dev keeps them, from its changes and its sweep.
/// Refused when it breaks a rule, or a coworker is named as someone's account is: a
/// coworker's nick is never a person's or a machine's.
async fn set_staff(
    State(ergo): State<Arc<Ergo>>,
    Json(given): Json<zirc_proto::coworkers::Given>,
) -> Response {
    let names = given.staff.coworkers.iter().map(|c| &c.name);
    if let Some(refused) = someones_name(&ergo, names, "desk").await {
        return refused;
    }
    staff_set(ergo.clone(), ergo.roles.set_staff(given))
}

/// The refusal when one of `names`, each a `what`'s, is someone's account here.
async fn someones_name(
    ergo: &Ergo,
    names: impl Iterator<Item = &String>,
    what: &str,
) -> Option<Response> {
    for name in names {
        if someones(ergo, name).await {
            return Some(error(
                StatusCode::CONFLICT,
                "taken",
                format!("{name} is someone's name here: name the {what} another way"),
            ));
        }
    }
    None
}

/// The answer to zirc.dev's word for the staff, as it was `taken`.
fn staff_set(ergo: Arc<Ergo>, taken: Result<(), String>) -> Response {
    match taken {
        Ok(()) => {
            // Apps hear a picture or colour picked as it's picked; a new coworker's nick
            // isn't on yet, and is given its own as it connects (`spawn_roles`).
            tokio::spawn(async move { say_role_looks(&ergo, None).await });
            StatusCode::NO_CONTENT.into_response()
        }
        Err(why) => error(StatusCode::BAD_REQUEST, "invalid", &why),
    }
}

/// Says what each role's admins picked of how it looks ([`zirc_proto::roles::Look`]) on its
/// nick, as METADATA [`zirc_proto::roles::LOOK_KEY`], and the name its coworker's badge
/// shows, as [`profiles::NAME`] (`John` on `fixer`), which apps follow as they do people's
/// names and pictures ([`profiles`]): so every app names a coworker as zirc.dev does, the
/// web chat too, which asks no content API. Nothing picked deletes the key. `only` is the one role
/// to say it of, else every role. A role whose nick isn't on is passed over: Ergo keeps
/// METADATA only while an account has a client, so it's said again as the nick connects, and
/// every [`profiles::EVERY`].
async fn say_role_looks(ergo: &Ergo, only: Option<&str>) {
    let names = ergo.roles.badge_names();
    let looks: Vec<(String, Option<String>, Option<String>)> = ergo
        .roles
        .standing()
        .listing
        .roles
        .iter()
        .filter(|role| only.is_none_or(|only| role.name.eq_ignore_ascii_case(only)))
        .map(|role| {
            let nick = role.name.to_lowercase();
            let name = names
                .iter()
                .find(|(coworker, _)| *coworker == nick)
                .map(|(_, name)| name.clone());
            (nick, role.look().said(), name)
        })
        .collect();
    let keys: Vec<(String, crate::ergo::Metadata<'_>)> = looks
        .iter()
        .map(|(role, said, name)| {
            (
                role.clone(),
                vec![
                    (zirc_proto::roles::LOOK_KEY, said.as_deref()),
                    (profiles::NAME, name.as_deref()),
                ],
            )
        })
        .collect();
    if let Err(failure) = ergo.operator.set_metadata(&keys).await {
        warn!(%failure, "couldn't say the roles' looks");
    }
}

/// Role `nick`'s nick is connecting: once it's on, or the looks for it run out
/// ([`profiles::ON_LOGIN`]), says its look ([`say_role_looks`]).
async fn role_look_on_connect(ergo: Arc<Ergo>, nick: String) {
    for _ in 0..profiles::ON_LOGIN.as_secs() {
        tokio::time::sleep(Duration::from_secs(1)).await;
        if whois(&ergo.api, &nick).await.is_some() {
            break;
        }
    }
    say_role_looks(&ergo, Some(&nick)).await;
}

/// `GET /v1/roles`: how the organisation's roles stand, each seat as zirc.dev's Roles tab
/// draws it ([`zirc_proto::roles::StandingShown`]): its picture and colour as the apps draw
/// a role's face, and its holders' machines as they name them.
async fn roles_shown(State(ergo): State<Arc<Ergo>>) -> Response {
    let standing = ergo.roles.standing();
    let profiles = ergo.profiles.lock().await;
    // Whose session sits there and its tool, as the apps' rows say it.
    let sitting = |holder: &zirc_proto::desk::Holder| {
        let owner = ergo.machines.owner(&holder.machine)?;
        let name = profiles
            .said
            .get(&owner)
            .map_or(owner.as_str(), |profile| profile.name.as_str());
        Some(zirc_proto::capitalised(&zirc_rules::words::whose_tool(
            name,
            holder.session.tool.as_deref(),
        )))
    };
    let machine = |holder: &zirc_proto::desk::Holder| {
        let owner = ergo.machines.owner(&holder.machine)?;
        let name = profiles
            .said
            .get(&owner)
            .map_or(owner.as_str(), |profile| profile.name.as_str());
        Some(zirc_rules::words::machine_words(
            &owner,
            name,
            &holder.machine,
        ))
    };
    // Each coworker's character, as every app draws it.
    let characters = zirc_proto::characters::of_coworkers(standing.seats.iter().map(|seat| {
        let picked = standing.listing.role(&seat.role);
        (
            seat.role.as_str(),
            picked.and_then(|role| role.picture.as_deref()),
        )
    }));
    let seats = standing
        .seats
        .into_iter()
        .map(|seat| {
            let holder_machine = seat.holder.as_ref().and_then(&machine);
            let sitting = seat.holder.as_ref().and_then(&sitting);
            let held = seat.member_line(
                holder_machine
                    .as_deref()
                    .or(seat.holder.as_ref().map(|holder| holder.machine.as_str()))
                    .unwrap_or_default(),
            );
            let picked = standing
                .listing
                .role(&seat.role)
                .map(zirc_proto::roles::Definition::look)
                .unwrap_or_default();
            let hue = zirc_rules::look::coworker_hue(&seat.role, &picked);
            let picture = characters
                .iter()
                .find(|(name, _)| *name == seat.role)
                .map_or_else(String::new, |(_, character)| (*character).to_owned());
            zirc_proto::roles::SeatShown {
                picture,
                hue,
                holder_machine,
                sitting,
                last_machine: seat.last.as_ref().and_then(&machine),
                day: seat.day(),
                held,
                seat,
            }
        })
        .collect();
    drop(profiles);
    Json(zirc_proto::roles::StandingShown {
        listing: standing.listing,
        signals: zirc_proto::signals::of(&standing.staff),
        staff: standing.staff,
        seats,
        reporters: reporters_heard(&ergo).await,
    })
    .into_response()
}

/// Each of [`zirc_proto::job_report::Subject::reporters`] as the Roles tab shows it on every
/// role that takes its kinds, from the activity store ([`crate::activity::reporters_heard`]):
/// none where the store can't be read, which is logged.
async fn reporters_heard(ergo: &Ergo) -> Vec<zirc_proto::inbound::HeardReporter> {
    let path = crate::activity::path_for(&ergo.history);
    let read = tokio::task::spawn_blocking(move || {
        crate::activity::reporters_heard(&crate::activity::open(&path)?)
    })
    .await;
    let heard = match read {
        Ok(Ok(heard)) => heard,
        Ok(Err(failure)) => {
            warn!(%failure, "couldn't read when each reporter was last heard");
            return Vec::new();
        }
        Err(failure) => {
            warn!(%failure, "reading when each reporter was last heard stopped");
            return Vec::new();
        }
    };
    let now = jiff::Timestamp::now()
        .as_second()
        .try_into()
        .unwrap_or_default();
    zirc_proto::job_report::Subject::reporters()
        .into_iter()
        .map(|reporter| {
            zirc_proto::inbound::HeardReporter::new(reporter, heard.get(reporter).copied(), now)
        })
        .collect()
}

async fn set_teams(
    State(ergo): State<Arc<Ergo>>,
    Json(mut desired): Json<teams::Desired>,
) -> Response {
    let mut owners = ergo.owners.lock().await;
    *ergo.invite_only.lock().await = desired
        .channels
        .iter()
        .filter(|c| c.invite_only)
        .cloned()
        .collect();
    let was = ergo.visibility.lock().await.replace(desired.visibility);
    *ergo.content.lock().await = desired.content.clone();
    *ergo.token_keys.lock().await = if desired.public.keys.is_empty() {
        desired.public.key.iter().cloned().collect()
    } else {
        desired.public.keys.clone()
    };
    // Whose machines are, as zirc.dev says now; a controller from before them says nothing, and
    // what was said before stands.
    match &desired.machines {
        Some(machines) => ergo.machines.set(machines),
        None => desired.machines = ergo.machines.owners(),
    }
    if let Some(clients) = &desired.clients {
        ergo.machines.set_clients(clients);
    }
    if was.is_some_and(|was| was != desired.visibility) {
        announce(&ergo, desired.visibility).await;
    }
    let added = ergo.added.all();
    match teams::reconcile_with(&ergo.api, &ergo.operator, &desired, &added).await {
        Ok(outcome) => {
            info!(channels = outcome.len(), "teams set");
            *owners = Owners {
                accounts: desired.owners.clone(),
                done: outcome
                    .iter()
                    .filter(|(_, problem)| problem.is_none())
                    .map(|(channel, _)| channel.clone())
                    .collect(),
            };
            Json(json!({"channels": outcome})).into_response()
        }
        Err(failure) => ergo_failed(failure),
    }
}

/// How many history searches run at once; one more is told to come back shortly.
const SEARCHES: usize = 2;

/// Posts by integrations (`crate::say`) made at once.
const SAYS: usize = 4;

/// Tells #general, if there is one, who may now read what, when an owner changes it.
async fn announce(ergo: &Ergo, visibility: Visibility) {
    let covers = match visibility {
        Visibility::Participant => "their own rooms and direct messages only",
        Visibility::Channels => {
            "every room on this server, private ones too; direct messages stay with the people in them"
        }
        Visibility::Everything => {
            "every room and every direct message on this server, between anyone"
        }
    };
    let text = format!(
        "Who may read what here has changed: members, and the agents they use through zirc.dev, \
         can now search {covers}."
    );
    match ergo.operator.notice("#general", &text).await {
        Ok(()) => info!(?visibility, "visibility announced"),
        Err(failure) => warn!(%failure, "couldn't announce the visibility"),
    }
}

/// The history page someone asks for: `X-Zirc-As` is who, as the web app says, which only
/// it can (its bearer token).
#[derive(Deserialize)]
struct HistoryQuery {
    conversation: Option<String>,
    sender: Option<String>,
    q: Option<String>,
    since: Option<String>,
    until: Option<String>,
    limit: Option<usize>,
    cursor: Option<String>,
    /// `messages` (the default: what people and agents say) or `all` (zircd's events too).
    kinds: Option<String>,
    /// `new` (the default: newest first) or `best` (the best matches first, for text the
    /// search index can find; otherwise newest first).
    sort: Option<String>,
    /// `1` for how many messages the text finds in each conversation the viewer may read,
    /// beside the page (`history::counts`).
    counts: Option<String>,
    /// Comma-separated message ids: those the viewer may read, oldest first, whatever else
    /// is asked (`history::by_ids`), for the lines behind a number on zirc.dev's Insights.
    ids: Option<String>,
}

/// The longest a page may read back, beyond which Ergo's retention has usually gone anyway.
const REACH: std::time::Duration = std::time::Duration::from_hours(24 * 400);

/// A request refused, with the answer to give (boxed, as a `Response` is large).
type Refused = Box<Response>;

/// Who's asking, with the channels Ergo has them or their machines in, and what they may
/// see; or why not.
async fn viewer(ergo: &Ergo, headers: &axum::http::HeaderMap) -> Result<Viewer, Refused> {
    #[derive(Deserialize)]
    struct Whois {
        #[serde(default)]
        present: bool,
        // null for an account that isn't on.
        #[serde(default)]
        channels: Option<Vec<Joined>>,
    }
    #[derive(Deserialize)]
    struct Joined {
        name: String,
    }
    let account = headers
        .get("x-zirc-as")
        .and_then(|v| v.to_str().ok())
        .map(str::to_lowercase)
        .filter(|a| valid_name(a))
        .ok_or_else(|| {
            Box::new(error(
                StatusCode::BAD_REQUEST,
                "caller",
                "X-Zirc-As must name the account asking",
            ))
        })?;
    // Their machines, as the server was told whose each is.
    let machines = ergo.machines.owners().unwrap_or_default();
    let machines = machines
        .into_iter()
        .filter(|(_, owner)| owner.eq_ignore_ascii_case(&account))
        .map(|(machine, _)| machine)
        .collect();
    let mut viewer = Viewer {
        account,
        machines,
        channels: BTreeSet::new(),
        policy: ergo.visibility.lock().await.unwrap_or_default(),
    };
    // Their channels, and their machines', whose agents act for them.
    let accounts = sessions(ergo)
        .await
        .map_err(|failure| Box::new(api_failed(failure)))?;
    let theirs: Vec<String> = accounts
        .into_iter()
        .map(|(name, _)| name)
        .filter(|name| viewer.owns(name))
        .collect();
    for name in theirs {
        // One account Ergo can't say about doesn't stop the rest.
        match ergo
            .api
            .call::<Whois>("whois", json!({"nickname": name}))
            .await
        {
            Ok(whois) if whois.present => {
                let names = whois.channels.into_iter().flatten();
                viewer.channels.extend(names.map(|c| c.name.to_lowercase()));
            }
            Ok(_) => {}
            Err(failure) => warn!(account = name, %failure, "couldn't ask Ergo whose channels"),
        }
    }
    Ok(viewer)
}

/// The query a request asks for, or why it can't be one.
fn history_query(
    asked: &HistoryQuery,
    viewer: &Viewer,
    limit: usize,
) -> Result<history::Query, Refused> {
    let bad = |what: &str| Box::new(error(StatusCode::BAD_REQUEST, "query", what.to_owned()));
    let time = |text: &Option<String>| -> Result<Option<jiff::Timestamp>, Refused> {
        text.as_deref()
            .map(|t| {
                t.parse()
                    .map_err(|_| bad("since and until are RFC 3339 times"))
            })
            .transpose()
    };
    let until = time(&asked.until)?.unwrap_or_else(jiff::Timestamp::now);
    let since = time(&asked.since)?.unwrap_or_else(|| {
        until
            .checked_sub(std::time::Duration::from_hours(24))
            .unwrap_or(until)
    });
    let reach = until.checked_sub(REACH).unwrap_or(since);
    let nanos = |t: jiff::Timestamp| i64::try_from(t.as_nanosecond()).unwrap_or(i64::MAX);
    let conversation = match &asked.conversation {
        None => None,
        Some(text) => Some(
            Conversation::parse(text, &viewer.account)
                .ok_or_else(|| bad("conversation is #channel, @account or @a,@b"))?,
        ),
    };
    let best = match asked.sort.as_deref() {
        None | Some("new") => false,
        Some("best") => true,
        Some(_) => return Err(bad("sort is new or best")),
    };
    // A best-first page goes on from how many it skipped; newest first, from a point in time.
    let (before, skip) = match asked.cursor.as_deref() {
        None => (None, 0),
        Some(text) => match text.strip_prefix('b') {
            Some(skip) if best => (
                None,
                skip.parse()
                    .map_err(|_| bad("cursor isn't one this gave"))?,
            ),
            _ => (
                Some(
                    text.parse()
                        .map_err(|()| bad("cursor isn't one this gave"))?,
                ),
                0,
            ),
        },
    };
    let events = match asked.kinds.as_deref() {
        None | Some("messages") => false,
        Some("all") => true,
        Some(_) => return Err(bad("kinds is messages or all")),
    };
    Ok(history::Query {
        conversation,
        sender: asked.sender.clone(),
        text: asked.q.clone().filter(|q| !q.trim().is_empty()),
        since: nanos(since.max(reach)),
        until: nanos(until),
        limit,
        before,
        events,
        best,
        skip,
    })
}

async fn read_history(
    State(ergo): State<Arc<Ergo>>,
    headers: axum::http::HeaderMap,
    Query(asked): Query<HistoryQuery>,
) -> Response {
    let Ok(_running) = ergo.searches.try_acquire() else {
        return busy();
    };
    let viewer = match viewer(&ergo, &headers).await {
        Ok(viewer) => viewer,
        Err(response) => return *response,
    };
    if let Some(ids) = &asked.ids {
        let ids: Vec<String> = ids.split(',').map(|id| id.trim().to_owned()).collect();
        let (path, policy) = (ergo.history.clone(), viewer.policy);
        return match tokio::task::spawn_blocking(move || history::by_ids(&path, &viewer, &ids))
            .await
        {
            Ok(Ok(messages)) => {
                Json(json!({ "policy": policy, "messages": messages })).into_response()
            }
            Ok(Err(failure)) => ergo_failed(failure),
            Err(failure) => ergo_failed(failure),
        };
    }
    let limit = asked.limit.unwrap_or(50).clamp(1, 200);
    let query = match history_query(&asked, &viewer, limit) {
        Ok(query) => query,
        Err(response) => return *response,
    };
    if let Some(conversation) = &query.conversation
        && !viewer.may_see(conversation)
    {
        return error(
            StatusCode::FORBIDDEN,
            "visibility",
            format!("{conversation} isn't one you may read here"),
        );
    }
    let path = ergo.history.clone();
    let policy = viewer.policy;
    let with_counts = asked.counts.as_deref() == Some("1");
    let found = tokio::task::spawn_blocking(move || {
        let page = history::search(&path, &viewer, &query)?;
        let counts = if with_counts {
            history::counts(&path, &viewer, &query)?
        } else {
            None
        };
        Ok::<_, rusqlite::Error>((page, counts))
    });
    match found.await {
        Ok(Ok((page, counts))) => Json(json!({
            "policy": policy,
            "messages": page.messages,
            "next": page.next,
            "indexed": page.indexed,
            "counts": counts,
        }))
        .into_response(),
        Ok(Err(failure)) => ergo_failed(failure),
        Err(failure) => ergo_failed(failure),
    }
}

/// The conversations someone may read, each with its newest message's time and how many
/// messages it had since `since`: a catch-up's overview.
/// The team's gotchas, for any member (`GET /gotchas` on the content API): those kept in
/// the gotchas room and not retired since ([`zirc_proto::gotchas::kept`]), each
/// repository's apart, as a [`zirc_proto::gotchas::Listing`], newest first.
async fn list_gotchas(State(ergo): State<Arc<Ergo>>, headers: axum::http::HeaderMap) -> Response {
    match gotchas_for(&ergo, &headers).await {
        Ok(listing) => Json(listing).into_response(),
        Err(response) => *response,
    }
}

/// The team's gotchas the person `headers` names may read, as [`list_gotchas`] lists them.
async fn gotchas_for(
    ergo: &Ergo,
    headers: &axum::http::HeaderMap,
) -> Result<zirc_proto::gotchas::Listing, Refused> {
    let Ok(_running) = ergo.searches.try_acquire() else {
        return Err(Box::new(busy()));
    };
    let viewer = viewer(ergo, headers).await?;
    let now = jiff::Timestamp::now();
    let nanos = |t: jiff::Timestamp| i64::try_from(t.as_nanosecond()).unwrap_or(i64::MAX);
    let since = nanos(now.checked_sub(REACH).unwrap_or(now));
    let path = ergo.history.clone();
    let read =
        tokio::task::spawn_blocking(move || history::gotchas(&path, &viewer, since, nanos(now)))
            .await;
    match read {
        Ok(Ok(listing)) => Ok(listing),
        Ok(Err(failure)) => Err(Box::new(ergo_failed(failure))),
        Err(failure) => Err(Box::new(ergo_failed(failure))),
    }
}

/// How many days back the Playbook page's counts go.
const PLAYBOOK_DAYS: u32 = 90;

/// How often each hint was shown and each gotcha told in the last [`PLAYBOOK_DAYS`] (`GET
/// /playbook/usage` on the content API), from the activity store: a
/// [`zirc_proto::gotchas::Usage`], which says the days it counts.
async fn playbook_usage(State(ergo): State<Arc<Ergo>>) -> Response {
    match usage_now(&ergo).await {
        Ok(usage) => Json(usage).into_response(),
        Err(response) => *response,
    }
}

/// How often each hint was shown and each gotcha told lately, as [`playbook_usage`] says.
async fn usage_now(ergo: &Ergo) -> Result<zirc_proto::gotchas::Usage, Refused> {
    use zirc_proto::gotchas::{REACHED_DAYS, Usage, Used};
    let now = jiff::Timestamp::now();
    let back = |days: u32| {
        let window = std::time::Duration::from_hours(24 * u64::from(days));
        i64::try_from(now.checked_sub(window).unwrap_or(now).as_nanosecond()).unwrap_or_default()
    };
    let (since, reached_since) = (back(PLAYBOOK_DAYS), back(REACHED_DAYS));
    let path = crate::activity::path_for(&ergo.history);
    let read = tokio::task::spawn_blocking(move || {
        let connection = crate::activity::open(&path)?;
        crate::activity::playbook_usage(&connection, since, reached_since)
    })
    .await;
    let said = |used: std::collections::BTreeMap<String, crate::activity::Used>| {
        used.into_iter()
            .map(|(id, used)| {
                (
                    id,
                    Used {
                        count: used.count,
                        last: rfc3339(used.last),
                        reached: used.reached,
                        names: used.names,
                        after: used.after,
                        failed: used.failed,
                    },
                )
            })
            .collect()
    };
    match read {
        Ok(Ok((hints, gotchas))) => Ok(Usage {
            days: PLAYBOOK_DAYS,
            hints: said(hints),
            gotchas: said(gotchas),
        }),
        Ok(Err(failure)) => Err(Box::new(ergo_failed(failure))),
        Err(failure) => Err(Box::new(ergo_failed(failure))),
    }
}

/// A time in nanoseconds since the Unix epoch, in RFC 3339.
fn rfc3339(nanotime: i64) -> String {
    jiff::Timestamp::from_nanosecond(i128::from(nanotime))
        .map(|t| t.to_string())
        .unwrap_or_default()
}

/// How many of an item's uses [`playbook_uses`] gives a page.
const PLAYBOOK_USES_PAGE: usize = 50;

/// Which item `GET /playbook/uses` lists: `hint=<id>` or `gotcha=<message id>`, and the page
/// before `before`, which a page's `older` gives.
#[derive(Deserialize)]
struct UsesQuery {
    hint: Option<String>,
    gotcha: Option<String>,
    before: Option<String>,
}

/// One hint's or gotcha's uses in the last [`PLAYBOOK_DAYS`] (`GET /playbook/uses` on the
/// content API), from the activity store: how many each day, and a page of them, newest first,
/// as a [`zirc_proto::gotchas::Uses`].
async fn playbook_uses(State(ergo): State<Arc<Ergo>>, Query(asked): Query<UsesQuery>) -> Response {
    use zirc_proto::gotchas::{Use, Uses};
    let bad = |what: &str| error(StatusCode::BAD_REQUEST, "query", what.to_owned());
    let (hint, gotcha) = match (asked.hint, asked.gotcha) {
        (Some(hint), None) => (Some(hint), None),
        (None, Some(gotcha)) => (None, Some(gotcha)),
        _ => return bad("name one hint or one gotcha"),
    };
    let before = match asked.before.as_deref().map(str::parse::<i64>) {
        None => None,
        Some(Ok(before)) => Some(before),
        Some(Err(_)) => return bad("before is what a page's older says"),
    };
    let now = i64::try_from(jiff::Timestamp::now().as_nanosecond()).unwrap_or(i64::MAX);
    let path = crate::activity::path_for(&ergo.history);
    let read = tokio::task::spawn_blocking(move || {
        let connection = crate::activity::open(&path)?;
        let item = match (&hint, &gotcha) {
            (Some(hint), _) => crate::activity::Item::Hint(hint),
            (_, gotcha) => crate::activity::Item::Gotcha(gotcha.as_deref().unwrap_or_default()),
        };
        // One more than a page, to know whether there are older ones.
        crate::activity::playbook_uses(
            &connection,
            item,
            now,
            PLAYBOOK_DAYS,
            before,
            PLAYBOOK_USES_PAGE + 1,
        )
    })
    .await;
    match read {
        Ok(Ok((daily, mut uses))) => {
            let more = uses.len() > PLAYBOOK_USES_PAGE;
            uses.truncate(PLAYBOOK_USES_PAGE);
            let older = more
                .then(|| uses.last().map(|last| last.nanotime.to_string()))
                .flatten();
            Json(Uses {
                days: PLAYBOOK_DAYS,
                daily,
                uses: uses
                    .into_iter()
                    .map(|used| Use {
                        at: rfc3339(used.nanotime),
                        machine: used.account,
                        session: used.session,
                        name: used.name,
                        tool: used.tool,
                        how: used.how,
                    })
                    .collect(),
                older,
            })
            .into_response()
        }
        Ok(Err(failure)) => ergo_failed(failure),
        Err(failure) => ergo_failed(failure),
    }
}

async fn list_conversations(
    State(ergo): State<Arc<Ergo>>,
    headers: axum::http::HeaderMap,
    Query(asked): Query<HistoryQuery>,
) -> Response {
    let Ok(_running) = ergo.searches.try_acquire() else {
        return busy();
    };
    let viewer = match viewer(&ergo, &headers).await {
        Ok(viewer) => viewer,
        Err(response) => return *response,
    };
    let query = match history_query(&asked, &viewer, history::SCAN) {
        Ok(query) => query,
        Err(response) => return *response,
    };
    let (path, policy) = (ergo.history.clone(), viewer.policy);
    let page =
        match tokio::task::spawn_blocking(move || history::search(&path, &viewer, &query)).await {
            Ok(Ok(page)) => page,
            Ok(Err(failure)) => return ergo_failed(failure),
            Err(failure) => return ergo_failed(failure),
        };
    // Newest first, so a conversation's first message met is its newest.
    let mut seen: Vec<(String, String, usize)> = Vec::new();
    for message in page.messages {
        match seen.iter_mut().find(|(c, _, _)| *c == message.conversation) {
            Some((_, _, count)) => *count += 1,
            None => seen.push((message.conversation, message.time, 1)),
        }
    }
    let conversations: Vec<Value> = seen
        .into_iter()
        .map(|(conversation, last, count)| {
            let kind = if conversation.starts_with('#') {
                "channel"
            } else {
                "dm"
            };
            json!({"conversation": conversation, "kind": kind, "last": last, "count": count})
        })
        .collect();
    Json(json!({
        "policy": policy,
        "conversations": conversations,
        "complete": page.next.is_none(),
    }))
    .into_response()
}

/// Too many searches at once: come back in a moment.
fn busy() -> Response {
    let mut response = error(
        StatusCode::TOO_MANY_REQUESTS,
        "busy",
        "other searches are running; try again shortly",
    );
    response.headers_mut().insert(
        header::RETRY_AFTER,
        axum::http::HeaderValue::from_static("2"),
    );
    response
}

/// How many messages a search returns at most.
const FOUND: usize = 50;

#[derive(Deserialize)]
struct Search {
    #[serde(default)]
    q: String,
    channel: Option<String>,
}

async fn find_messages(State(ergo): State<Arc<Ergo>>, Query(search): Query<Search>) -> Response {
    let history = ergo.history.clone();
    let channel = search.channel.filter(|c| !c.is_empty());
    let found = tokio::task::spawn_blocking(move || {
        trim::find(&history, channel.as_deref(), &search.q, FOUND)
    })
    .await;
    match found {
        Ok(Ok(messages)) => Json(json!({"messages": messages})).into_response(),
        Ok(Err(failure)) => history_failed(failure),
        Err(failure) => history_failed(failure),
    }
}

/// `GET /v1/roles/<role>/wakes`: what woke the job's holders in the last day, and what they
/// said back ([`crate::reports::recent`]), for its page on the dashboard.
async fn role_wakes(State(ergo): State<Arc<Ergo>>, Path(role): Path<String>) -> Response {
    let work = ergo.roles.work_for(&role);
    let history = ergo.history.clone();
    let recent =
        tokio::task::spawn_blocking(move || crate::reports::recent(&history, &role, crate::now()))
            .await;
    match recent {
        Ok(Ok(mut recent)) => {
            recent
                .wakes
                .retain(|wake| !work.iter().any(|item| item.id == wake.id));
            recent.wakes.extend(work);
            recent
                .wakes
                .sort_by_key(|wake| (wake.done, std::cmp::Reverse(wake.at)));
            Json(recent).into_response()
        }
        Ok(Err(failure)) => history_failed(failure),
        Err(failure) => history_failed(failure),
    }
}

/// What `GET /v1/activity` is asked.
#[derive(Deserialize)]
struct ActivityQuery {
    /// From when, in nanoseconds since the Unix epoch.
    #[serde(default)]
    since: i64,
    /// After which row, when paging.
    #[serde(default)]
    after: i64,
    /// How many rows at most.
    #[serde(default)]
    limit: Option<usize>,
    /// Whether to leave out a session's working sets that repeat one in the same hour
    /// ([`crate::activity::rows`]); `?collapse=true`. A reader that doesn't ask gets every row.
    #[serde(default)]
    collapse: bool,
}

async fn read_activity(
    State(ergo): State<Arc<Ergo>>,
    Query(query): Query<ActivityQuery>,
) -> Response {
    let store = crate::activity::path_for(&ergo.history);
    let read = tokio::task::spawn_blocking(move || {
        let connection = crate::activity::open(&store)?;
        crate::activity::rows(
            &connection,
            query.since,
            query.after,
            query.limit.unwrap_or(crate::activity::MOST),
            query.collapse,
        )
    })
    .await;
    match read {
        Ok(Ok(rows)) => Json(json!({"rows": rows})).into_response(),
        Ok(Err(failure)) => history_failed(failure),
        Err(failure) => history_failed(failure),
    }
}

/// `GET /v1/firsts`: the activity store's firsts, with a desk held now or last as seated
/// ([`zirc_proto::onboarding::Firsts::with_desks`]).
async fn read_firsts(State(ergo): State<Arc<Ergo>>) -> Response {
    let store = crate::activity::path_for(&ergo.history);
    let read = tokio::task::spawn_blocking(move || {
        crate::activity::firsts(&crate::activity::open(&store)?)
    })
    .await;
    match read {
        Ok(Ok(firsts)) => Json(zirc_proto::onboarding::Firsts::with_desks(
            firsts,
            &ergo.roles.standing().seats,
        ))
        .into_response(),
        Ok(Err(failure)) => history_failed(failure),
        Err(failure) => history_failed(failure),
    }
}

/// `POST /v1/firsts`: zirc.dev reached a first it keeps itself for a member (a phone signed
/// in), to be said with the server's own ([`crate::activity::heard`]): only a nudge for Get
/// started to look again, so nothing is kept here.
async fn first_heard(Json(first): Json<zirc_proto::onboarding::FirstHeard>) -> Response {
    if !valid_name(&first.account) {
        return error(StatusCode::BAD_REQUEST, "invalid", "not an account name");
    }
    crate::activity::heard(first.signal, &first.account.to_lowercase());
    StatusCode::NO_CONTENT.into_response()
}

/// `GET /v1/sessions`: how each machine's agent sessions stand now, online or away, and what
/// each of its worktrees is changing, by what the machines connected now last told the
/// recorder ([`zirc_proto::working`]). A machine that isn't connected says nothing here,
/// whatever it said last.
async fn sessions_standing(State(ergo): State<Arc<Ergo>>) -> Response {
    let connected: std::collections::BTreeSet<String> = match sessions(&ergo).await {
        Ok(accounts) => accounts
            .into_iter()
            .filter(|(_, clients)| *clients > 0)
            .map(|(name, _)| name)
            .collect(),
        Err(failure) => {
            return error(
                StatusCode::BAD_GATEWAY,
                "ergo",
                format!("Ergo didn't say who's connected: {failure}"),
            );
        }
    };
    let now = jiff::Timestamp::now().as_second().unsigned_abs();
    let mut machines = crate::recorder::live(now);
    machines.retain(|account, _| connected.contains(account));
    let cards = crate::recorder::cards();
    let mut working = ergo.working.fresh(now);
    working.retain(|set| connected.contains(&set.machine));
    // Those waiting for their person's answer, from #decisions as every app reads it; a
    // history that can't be read says nobody is, rather than failing the rest.
    let (history, owners) = (ergo.history.clone(), ergo.machines.clone());
    let asking = tokio::task::spawn_blocking(move || {
        crate::history::asking(&history, |account| owners.owner(account))
    })
    .await
    .ok()
    .and_then(Result::ok)
    .unwrap_or_default();
    Json(zirc_proto::working::Standing {
        working,
        ..zirc_proto::working::standing(&machines, &cards, &asking, now)
    })
    .into_response()
}

async fn remove_message(State(ergo): State<Arc<Ergo>>, Path(msgid): Path<String>) -> Response {
    let history = ergo.history.clone();
    let lookup = msgid.clone();
    let channel =
        match tokio::task::spawn_blocking(move || trim::channel_of(&history, &lookup)).await {
            Ok(Ok(Some(channel))) => channel,
            Ok(Ok(None)) => {
                return error(
                    StatusCode::NOT_FOUND,
                    "not-found",
                    "no room message has that id",
                );
            }
            Ok(Err(failure)) => return history_failed(failure),
            Err(failure) => return history_failed(failure),
        };
    // Out of the search index first, so a crash before Ergo's redaction leaves the message
    // unfindable rather than findable (`crate::index`).
    let index = crate::index::path_for(&ergo.history);
    let forgotten = msgid.clone();
    match tokio::task::spawn_blocking(move || {
        crate::index::open(&index)
            .and_then(|mut index| crate::index::forget(&mut index, &forgotten))
    })
    .await
    {
        Ok(Ok(())) => {}
        Ok(Err(failure)) => return history_failed(failure),
        Err(failure) => return history_failed(failure),
    }
    match ergo.operator.redact(&channel, &msgid).await {
        Ok(()) => {}
        Err(OperatorError::Failed { code, .. }) if code == "UNKNOWN_MSGID" => {
            return error(
                StatusCode::NOT_FOUND,
                "not-found",
                "no room message has that id",
            );
        }
        Err(failure) => return ergo_failed(failure),
    }
    info!(msgid, "message removed");
    // At once, rather than at the next round of `trim::keep_scrubbed`, which would also catch it.
    let history = ergo.history.clone();
    let scrubbed = match tokio::task::spawn_blocking(move || trim::scrub(&history)).await {
        Ok(Ok(())) => true,
        Ok(Err(failure)) => {
            warn!(error = %failure, "couldn't scrub Ergo's history; it's tried again shortly");
            false
        }
        Err(failure) => {
            warn!(error = %failure, "the scrub didn't finish; it's tried again shortly");
            false
        }
    };
    Json(json!({"removed": msgid, "channel": channel, "scrubbed": scrubbed})).into_response()
}

/// The server's channels that look like a repository's from before 20 Nov 2026
/// (`GET /v1/channels/purge`).
async fn old_channels(State(ergo): State<Arc<Ergo>>) -> Response {
    match crate::exporter::channels(&ergo.api, ergo.history.clone()).await {
        Ok(channels) => {
            let old = crate::purge::old_rooms(channels.iter().map(|c| c.name.as_str()));
            Json(json!({"channels": old})).into_response()
        }
        Err(failure) => api_failed(failure),
    }
}

/// What `POST /v1/channels/purge` asks: the channels to purge, by name.
#[derive(Deserialize)]
struct PurgeAsked {
    channels: Vec<String>,
}

/// Purges each of the channels asked for, with all their history ([`crate::purge`]): none if
/// any is the organisation's own room. Says what each purge did; on a failure, what was done
/// before it and why it stopped. The history is scrubbed and the search index pruned after, so
/// no copy of a deleted message is left.
async fn purge_channels(State(ergo): State<Arc<Ergo>>, Json(asked): Json<PurgeAsked>) -> Response {
    if let Some(why) = asked.channels.iter().find_map(|c| crate::purge::refused(c)) {
        return error(StatusCode::BAD_REQUEST, "refused", why);
    }
    let mut purged = Vec::new();
    let mut failed = None;
    for channel in &asked.channels {
        match purge_one(&ergo, channel).await {
            Ok(done) => purged.push(done),
            Err(Stopped::History(why)) => return history_failed(why),
            Err(Stopped::Ergo(why)) => {
                failed = Some(format!("{channel}: {why}"));
                break;
            }
        }
    }
    let scrubbed = scrub_purged(&ergo).await;
    let status = if failed.is_some() {
        StatusCode::BAD_GATEWAY
    } else {
        StatusCode::OK
    };
    (
        status,
        Json(json!({"purged": purged, "failed": failed, "scrubbed": scrubbed})),
    )
        .into_response()
}

/// Why purging a channel stopped.
enum Stopped {
    /// Ergo's history couldn't be read, with nothing purged: why ([`history_failed`]).
    History(String),
    /// The operator couldn't log in, or a service refused: what it said.
    Ergo(String),
}

/// Purges `channel` with all its history ([`crate::purge::purge`]): every message Ergo's
/// history keeps under it, then the channel itself. The caller has checked it may go
/// ([`crate::purge::refused`]), and scrubs after ([`scrub_purged`]).
async fn purge_one(ergo: &Ergo, channel: &str) -> Result<crate::purge::Purged, Stopped> {
    let history = ergo.history.clone();
    let target = channel.to_owned();
    let ids = match tokio::task::spawn_blocking(move || trim::msgids_in(&history, &target)).await {
        Ok(Ok(ids)) => ids,
        Ok(Err(failure)) => return Err(Stopped::History(failure.to_string())),
        Err(failure) => return Err(Stopped::History(failure.to_string())),
    };
    match crate::purge::purge(&ergo.operator, channel, ids).await {
        Ok(done) => {
            info!(channel, deleted = done.deleted, "channel purged");
            Ok(done)
        }
        Err(failure) => {
            warn!(channel, error = %failure, "couldn't purge a channel");
            Err(Stopped::Ergo(failure.to_string()))
        }
    }
}

/// Scrubs the history and prunes the search index after a purge, so no copy of a deleted
/// message is left; whether it could. Where it couldn't, it's tried again shortly.
async fn scrub_purged(ergo: &Ergo) -> bool {
    let history = ergo.history.clone();
    let cleaned = tokio::task::spawn_blocking(move || {
        trim::scrub(&history)?;
        let mut index = crate::index::open(&crate::index::path_for(&history))?;
        crate::index::prune(&mut index, &history)
    })
    .await;
    let scrubbed = matches!(cleaned, Ok(Ok(_)));
    if !scrubbed {
        warn!("couldn't scrub the history after a purge; it's tried again shortly");
    }
    scrubbed
}

/// Which room a rooms route is asked about ([`zirc_proto::rooms::PATH`]).
#[derive(Deserialize)]
struct RoomAsked {
    name: String,
}

/// `GET /rooms?name=`, an owner's: what the server keeps of the room, for the prompt that
/// asks before it's deleted ([`zirc_proto::rooms::Figures`]).
async fn room_figures(State(ergo): State<Arc<Ergo>>, Query(asked): Query<RoomAsked>) -> Response {
    if let Some(why) = crate::purge::not_a_channel(&asked.name) {
        return error(StatusCode::BAD_REQUEST, "refused", why);
    }
    let history = ergo.history.clone();
    let name = asked.name;
    let target = name.clone();
    match tokio::task::spawn_blocking(move || trim::said_in(&history, &target)).await {
        Ok(Ok((messages, first, last))) => Json(zirc_proto::rooms::Figures {
            only_added: ergo.added.has(&name),
            name,
            messages,
            first,
            last,
        })
        .into_response(),
        Ok(Err(failure)) => history_failed(failure),
        Err(failure) => history_failed(failure),
    }
}

/// `DELETE /rooms?name=`, an owner's: the room goes with everything said in it, for everyone,
/// and its name can't be used again ([`crate::purge`]). Never one of Zirc's own rooms
/// ([`zirc_proto::rooms::may_delete`]), nor one the server doesn't have: purging a name
/// nobody made would only keep it from ever being made. The history is scrubbed after, so no
/// copy of what was said is left but the server's snapshots.
async fn delete_room(State(ergo): State<Arc<Ergo>>, Query(asked): Query<RoomAsked>) -> Response {
    let name = asked.name;
    if let Some(why) = crate::purge::not_a_channel(&name) {
        return error(StatusCode::BAD_REQUEST, "refused", why);
    }
    // The route is the owners' (`content::router`); the rule, zirc-proto's.
    if !zirc_proto::rooms::may_delete(zirc_proto::role::Role::Owner, &name) {
        return error(
            StatusCode::FORBIDDEN,
            "zircs",
            format!("{name} is Zirc's own room: it's never deleted"),
        );
    }
    match crate::teams::channels(&ergo.api).await {
        Ok(channels) if channels.contains(&name.to_lowercase()) => {}
        Ok(_) => return error(StatusCode::NOT_FOUND, "not-found", "no room has that name"),
        Err(failure) => return ergo_failed(failure),
    }
    match purge_one(&ergo, &name).await {
        Ok(done) => {
            let scrubbed = scrub_purged(&ergo).await;
            ergo.added.set(&name, false);
            // Never which room: the sidecar's log goes to Cloud Logging.
            info!(scrubbed, "an owner deleted a room");
            Json(zirc_proto::rooms::Deleted {
                name,
                messages: u64::try_from(done.deleted).unwrap_or(u64::MAX),
            })
            .into_response()
        }
        Err(Stopped::History(why)) => history_failed(why),
        Err(Stopped::Ergo(why)) => {
            // Some of its messages may have gone before it stopped: none is left on disk.
            scrub_purged(&ergo).await;
            ergo_failed(why)
        }
    }
}

fn history_failed(failure: impl std::fmt::Display) -> Response {
    warn!(error = %failure, "couldn't read Ergo's history");
    error(StatusCode::BAD_GATEWAY, "history", failure.to_string())
}

use crate::secrets::same;

fn error(status: StatusCode, code: &str, message: impl Into<String>) -> Response {
    (
        status,
        Json(json!({"error": code, "message": message.into()})),
    )
        .into_response()
}

fn ergo_failed(failure: impl std::fmt::Display) -> Response {
    warn!(error = %failure, "Ergo failed");
    error(StatusCode::BAD_GATEWAY, "ergo", failure.to_string())
}

/// Ergo's API didn't answer as asked. While Ergo is still starting (the sidecar starts
/// beside it, and callers don't wait), that's expected: 503, and no warning in the log.
fn api_failed(failure: reqwest::Error) -> Response {
    if failure.is_connect() {
        info!("Ergo isn't up yet");
        return error(
            StatusCode::SERVICE_UNAVAILABLE,
            "starting",
            "the server is starting; try again in a moment",
        );
    }
    ergo_failed(failure)
}

/// Account names Ergo will take as nicks, as zirc-proto says them.
#[must_use]
pub fn valid_name(name: &str) -> bool {
    zirc_proto::names::is_account_name(name)
}

#[derive(Deserialize)]
struct Registering {
    passphrase: String,
    /// Whose machine the account is, its owner's handle, when it's a machine's: zirc.dev says
    /// so as it's made, before the controller next does ([`crate::machines`]).
    #[serde(default)]
    owner: Option<String>,
    /// Whether it's no machine but `owner`'s own client under another name, such as their
    /// IRC client: its host then says so (`zirc_proto::names::client_host`).
    #[serde(default)]
    client: bool,
}

#[derive(Deserialize)]
struct Outcome {
    success: bool,
    #[serde(default, rename = "errorCode")]
    error_code: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

/// Whether the server knows `name` as a person's or a machine's, as zirc.dev last told it: an
/// owner, an admin, a machine or client, or the owner of one. A role's nick is never one of
/// them: named as one, it would take that account before zirc.dev registers it.
async fn someones(ergo: &Ergo, name: &str) -> bool {
    let name = name.to_lowercase();
    if ergo.owners.lock().await.accounts.contains(&name)
        || ergo
            .content
            .lock()
            .await
            .as_ref()
            .is_some_and(|content| content.admins.contains(&name))
        || ergo.machines.clients().contains(&name)
    {
        return true;
    }
    ergo.machines.owners().is_some_and(|owners| {
        owners.contains_key(&name) || owners.values().any(|owner| *owner == name)
    })
}

/// Makes sure the integration `nick` has an account whose passphrase is the one derived from
/// the endpoint's token, which it logs in with. An account that exists is left as it is, as
/// its passphrase is the derived one already, unless `reset` says it isn't (the token changed):
/// then it's set again.
///
/// Ergo is asked once a nick, while the sidecar runs: every post by a tool's nick asked it
/// to register the account again, 7.6 times a minute on zirc's own server (1 Dec 2026),
/// each a line of its log. An account gone since, as one erased by hand, is found by its
/// login being refused, which asks again with `reset`.
async fn integration_account(ergo: &Ergo, nick: &str, reset: bool) -> Result<(), Box<Response>> {
    let known = || {
        ergo.integrations
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    };
    if !reset && known().contains(nick) {
        return Ok(());
    }
    made_integration_account(ergo, nick, reset).await?;
    known().insert(nick.to_owned());
    Ok(())
}

/// [`integration_account`], asking Ergo.
async fn made_integration_account(
    ergo: &Ergo,
    nick: &str,
    reset: bool,
) -> Result<(), Box<Response>> {
    let request = json!({"accountName": nick, "passphrase": say::passphrase(&ergo.token, nick)});
    let registered: Outcome = register(ergo, request.clone())
        .await
        .map_err(|e| Box::new(api_failed(e)))?;
    if registered.success {
        return Ok(());
    }
    if registered.error_code.as_deref() != Some("ACCOUNT_EXISTS") {
        return Err(Box::new(ergo_failed(
            registered
                .error
                .unwrap_or_else(|| "registration failed".into()),
        )));
    }
    if !reset {
        return Ok(());
    }
    let changed: Outcome = ergo
        .api
        .call("ns/passwd", request)
        .await
        .map_err(|e| Box::new(api_failed(e)))?;
    if changed.success {
        Ok(())
    } else {
        Err(Box::new(ergo_failed(changed.error.unwrap_or_else(|| {
            "changing the passphrase failed".into()
        }))))
    }
}

/// Person `name`'s account, made now when the server has none yet, as for someone whose only
/// sign-in so far is a machine's: what a page that writes as them signs in to
/// (`content::write_to`). Its passphrase is random and kept nowhere, as the server signs in to
/// it with a pass of its own; zirc.dev sets the person's own at their first sign-in from an app.
/// An account there already is never touched.
async fn person_account(ergo: &Ergo, name: &str) -> Result<(), Box<Response>> {
    if unsettable(ergo, name).is_some() || exists(ergo, name).await? {
        return Ok(());
    }
    let mut bytes = [0u8; 24];
    ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut bytes)
        .map_err(|_| Box::new(ergo_failed("no random numbers")))?;
    let request = json!({"accountName": name, "passphrase": zirc_proto::hex(&bytes)});
    let registered: Outcome = register(ergo, request)
        .await
        .map_err(|e| Box::new(api_failed(e)))?;
    if !registered.success && registered.error_code.as_deref() != Some("ACCOUNT_EXISTS") {
        return Err(Box::new(ergo_failed(
            registered
                .error
                .unwrap_or_else(|| "registration failed".into()),
        )));
    }
    stays_on(ergo, name).await?;
    admit(ergo, name).await;
    info!(account = name, "registered, for a page to write as");
    Ok(())
}

/// `POST /v1/say`: an integration's post, as `crate::say` says.
async fn say(State(ergo): State<Arc<Ergo>>, Json(body): Json<say::Say>) -> Response {
    let message = match body.message() {
        Ok(message) => message,
        Err(why) => return error(StatusCode::BAD_REQUEST, "invalid", why),
    };
    let Ok(_permit) = ergo.says.try_acquire() else {
        return error(StatusCode::TOO_MANY_REQUESTS, "busy", "try again shortly");
    };
    if let Err(response) = integration_account(&ergo, &body.nick, false).await {
        return *response;
    }
    let config = say::config(
        &ergo.irc.ip().to_string(),
        ergo.irc.port(),
        ergo.gate.as_deref(),
        &ergo.token,
        &body.nick,
    );
    let mut posted = say::post(&config, &body.channel, &message).await;
    if matches!(posted, Err(say::Failed::Auth(_))) {
        // The login was refused, as when the token changed: set the passphrase, once more. A
        // timeout or another failure never touches the account.
        if let Err(response) = integration_account(&ergo, &body.nick, true).await {
            return *response;
        }
        posted = say::post(&config, &body.channel, &message).await;
    }
    match posted {
        Ok(()) => {
            info!(
                nick = body.nick,
                kind = body.kind,
                "an integration said something"
            );
            // It may be a first, CI's, said once the store has it, not 15 s on.
            crate::activity::catch_up_soon();
            (StatusCode::OK, Json(json!({"posted": true}))).into_response()
        }
        Err(failure) => {
            warn!(nick = body.nick, kind = body.kind, %failure, "an integration couldn't say it");
            error(StatusCode::BAD_GATEWAY, "say", failure.to_string())
        }
    }
}

/// Why zirc.dev may not set an account called `name`, if it may not.
fn unsettable(ergo: &Ergo, name: &str) -> Option<Response> {
    if !valid_name(name) {
        return Some(error(
            StatusCode::BAD_REQUEST,
            "invalid",
            "names are [a-z][a-z0-9_-], at most 32 characters",
        ));
    }
    // A name zirc's own account has, the recorder's or a role's, made by the server: never
    // taken for a person or a machine, whose messages would then be zirc's and whose sign-ins
    // would join its connection.
    crate::nicks::is_zircs_own(&ergo.roles, name).then(|| {
        error(
            StatusCode::CONFLICT,
            "taken",
            "zirc's own account has that name",
        )
    })
}

async fn upsert(
    State(ergo): State<Arc<Ergo>>,
    Path(name): Path<String>,
    Json(body): Json<Registering>,
) -> Response {
    if let Some(refused) = unsettable(&ergo, &name) {
        return refused;
    }
    // Whose it is, first: what lets it into its owner's team channels (`admit`), and what it
    // may read, go by it.
    if let Some(owner) = body
        .owner
        .as_deref()
        .filter(|o| zirc_proto::names::is_handle(o))
    {
        if body.client {
            ergo.machines.add_client(&name, owner);
        } else {
            ergo.machines.add(&name, owner);
        }
    }
    let request = json!({"accountName": name, "passphrase": body.passphrase});
    let mut registered: Outcome = match register(&ergo, request.clone()).await {
        Ok(outcome) => outcome,
        Err(failure) => return api_failed(failure),
    };
    // A name Ergo has but can't load is suspended or unregistered: left from when zirc.dev
    // locked accounts, before it freed names (docs/accounts.md). zirc.dev sets only names its
    // records give to this person or machine, so what's left of it is erased, and it's
    // registered afresh.
    if registered.error_code.as_deref() == Some("ACCOUNT_EXISTS") {
        match exists(&ergo, &name).await {
            Ok(true) => {}
            Ok(false) => {
                if let Err(failure) = ergo.operator.erase(&name).await {
                    return ergo_failed(failure);
                }
                info!(account = name, "erased what was left of it");
                registered = match register(&ergo, request.clone()).await {
                    Ok(outcome) => outcome,
                    Err(failure) => return api_failed(failure),
                };
            }
            Err(response) => return *response,
        }
    }
    if registered.success {
        if let Err(response) = stays_on(&ergo, &name).await {
            return *response;
        }
        admit(&ergo, &name).await;
        // A new account has no host, whatever one under its name had: however that one went.
        ergo.machines.unhosted_now(&name);
        host_machines(&ergo).await;
        info!(account = name, "registered");
        return (StatusCode::CREATED, Json(json!({"name": name}))).into_response();
    }
    match registered.error_code.as_deref() {
        Some("ACCOUNT_EXISTS") => {}
        Some("INVALID_PASSPHRASE") => {
            return error(
                StatusCode::BAD_REQUEST,
                "invalid",
                "Ergo refused the passphrase",
            );
        }
        _ => {
            return ergo_failed(
                registered
                    .error
                    .unwrap_or_else(|| "registration failed".into()),
            );
        }
    }
    let changed: Outcome = match ergo.api.call("ns/passwd", request).await {
        Ok(outcome) => outcome,
        Err(failure) => return api_failed(failure),
    };
    match (changed.success, changed.error_code.as_deref()) {
        (true, _) => {
            if let Err(response) = stays_on(&ergo, &name).await {
                return *response;
            }
            info!(account = name, "passphrase set");
            (StatusCode::OK, Json(json!({"name": name}))).into_response()
        }
        // A name unregistered once rather than erased: Ergo keeps it from everyone.
        (false, Some("ACCOUNT_DOES_NOT_EXIST")) => error(
            StatusCode::CONFLICT,
            "reserved",
            "the name was registered once and can't be again",
        ),
        (false, Some("INVALID_PASSPHRASE")) => error(
            StatusCode::BAD_REQUEST,
            "invalid",
            "Ergo refused the passphrase",
        ),
        (false, _) => ergo_failed(
            changed
                .error
                .unwrap_or_else(|| "changing the passphrase failed".into()),
        ),
    }
}

/// Lets a new account into the invite-only team channels it belongs in, a member's or one of
/// their machines, before it's told it exists, so it can join them at once rather than after
/// the controller next sets the teams. Anything that goes wrong waits for that.
async fn admit(ergo: &Ergo, name: &str) {
    let handle = ergo.machines.owner(name).unwrap_or_else(|| name.to_owned());
    let channels: Vec<teams::Channel> = ergo
        .invite_only
        .lock()
        .await
        .iter()
        .filter(|c| c.accounts.contains(&handle))
        .cloned()
        .collect();
    if channels.is_empty() {
        return;
    }
    let desired = teams::Desired {
        channels,
        machines: ergo.machines.owners(),
        ..teams::Desired::default()
    };
    match teams::reconcile(&ergo.api, &ergo.operator, &desired).await {
        Ok(outcome) => {
            for (_, problem) in outcome {
                if let Some(problem) = problem {
                    warn!(account = name, problem, "couldn't let in");
                }
            }
        }
        Err(failure) => warn!(account = name, %failure, "couldn't let into its team channels"),
    }
}

/// Keeps a person's account on the server while all their apps are closed, marked away, so
/// how far they've read (`draft/read-marker`) and what's said to them are there when they
/// come back. A machine's account (`<handle>-<machine>`: handles have no `-`) comes and goes
/// with its zircd, so it shows only while it's there.
async fn stays_on(ergo: &Ergo, name: &str) -> Result<(), Box<Response>> {
    if !is_person(name) {
        return Ok(());
    }
    match set_always_on(&ergo.api, name).await {
        Ok(None) => Ok(()),
        Ok(Some(failure)) => Err(Box::new(ergo_failed(failure))),
        Err(failure) => Err(Box::new(api_failed(failure))),
    }
}

/// Whether `name` is a person's account: not a machine's (`<handle>-<machine>`; handles
/// have no `-`), nor the one team channels are registered to.
pub(crate) fn is_person(name: &str) -> bool {
    !name.contains('-') && name != teams::FOUNDER
}

/// Makes `name` always-on and auto-away. What Ergo said went wrong, if it refused.
pub(crate) async fn set_always_on(api: &Api, name: &str) -> reqwest::Result<Option<String>> {
    let set: Outcome = api
        .call(
            "ns/saset",
            json!({"accountName": name, "alwaysOn": "on", "autoAway": "on"}),
        )
        .await?;
    Ok((!set.success).then(|| {
        set.error
            .or(set.error_code)
            .unwrap_or_else(|| "keeping the account on failed".into())
    }))
}

/// Makes every person's account always-on and auto-away, as [`stays_on`] does for each one
/// the endpoint sets: for those registered before it did. Waits for Ergo, which starts
/// beside the sidecar; harmless to repeat, so it runs each time the sidecar starts. Returns
/// how many it set.
pub async fn keep_people_on(api: Api) -> usize {
    #[derive(Deserialize)]
    struct Listed {
        accounts: Vec<Account>,
    }
    #[derive(Deserialize)]
    struct Account {
        #[serde(rename = "accountName")]
        name: String,
    }
    let listed: Listed = loop {
        match api.call("ns/list", json!({})).await {
            Ok(listed) => break listed,
            Err(failure) if failure.is_connect() => {
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
            Err(failure) => {
                warn!(error = %failure, "couldn't list accounts to keep people's on");
                return 0;
            }
        }
    };
    let mut set = 0;
    for name in listed
        .accounts
        .into_iter()
        .map(|a| a.name)
        .filter(|n| is_person(n))
    {
        match set_always_on(&api, &name).await {
            Ok(None) => set += 1,
            Ok(Some(failure)) => warn!(account = name, error = failure, "not kept on"),
            Err(failure) => warn!(account = name, error = %failure, "not kept on"),
        }
    }
    info!(people = set, "people's accounts kept on");
    set
}

async fn exists(ergo: &Ergo, name: &str) -> Result<bool, Box<Response>> {
    let info: Outcome = ergo
        .api
        .call("ns/info", json!({"accountName": name}))
        .await
        .map_err(|failure| Box::new(api_failed(failure)))?;
    Ok(info.success)
}

async fn push_key(State(ergo): State<Arc<Ergo>>) -> Response {
    if ergo.push_subscriber.is_none() {
        return Json(json!({"vapidKey": null})).into_response();
    }
    let history = ergo.history.clone();
    let key = tokio::task::spawn_blocking(move || crate::pusher::public_key(&history))
        .await
        .map_err(|error| error.to_string())
        .and_then(|key| key);
    match key {
        Ok(key) => Json(json!({"vapidKey": key})).into_response(),
        Err(why) => {
            warn!(%why, "the pusher's key can't be read");
            error(
                StatusCode::SERVICE_UNAVAILABLE,
                "starting",
                "the pusher's key can't be read",
            )
        }
    }
}

/// Registers a phone with the pusher, as zirc.dev does for an organisation on the phone
/// other than the one it shows (`crate::pusher::add_phone`). 404 while push is off.
async fn add_phone(
    State(ergo): State<Arc<Ergo>>,
    Json(phone): Json<zirc_proto::push::Phone>,
) -> Response {
    let Some(subscriber) = &ergo.push_subscriber else {
        return error(StatusCode::NOT_FOUND, "not-found", "push is off");
    };
    match crate::pusher::add_phone(&ergo.history, subscriber, phone).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(why) => refused(why),
    }
}

/// What a phone the pusher didn't keep or take away answers.
fn refused(why: crate::pusher::PhoneRefused) -> Response {
    match why {
        crate::pusher::PhoneRefused::Invalid(why) => error(StatusCode::BAD_REQUEST, "invalid", why),
        crate::pusher::PhoneRefused::Store => error(
            StatusCode::SERVICE_UNAVAILABLE,
            "starting",
            "the pusher's store can't be written",
        ),
    }
}

/// Takes a phone zirc.dev registered away from its account (`crate::pusher::remove_phone`).
async fn remove_phone(
    State(ergo): State<Arc<Ergo>>,
    Json(phone): Json<zirc_proto::push::Phone>,
) -> Response {
    match crate::pusher::remove_phone(&ergo.history, &phone.account, &phone.endpoint).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(why) => refused(why),
    }
}

/// Erases an account, which frees its name. Never the founder, which the server's channels
/// need.
async fn erase(State(ergo): State<Arc<Ergo>>, Path(name): Path<String>) -> Response {
    if !valid_name(&name) || name == teams::FOUNDER {
        return error(StatusCode::BAD_REQUEST, "invalid", "not an account name");
    }
    match erase_account(&ergo, &name).await {
        Ok(()) => {
            info!(account = name, "erased");
            (StatusCode::OK, Json(json!({"name": name}))).into_response()
        }
        Err(failure) => ergo_failed(failure),
    }
}

/// Erases account `name` (`NickServ ERASE`), and what the sidecar keeps of it: its device
/// keys, its phones and the host it gave it.
async fn erase_account(ergo: &Ergo, name: &str) -> Result<(), OperatorError> {
    ergo.operator.erase(name).await?;
    ergo.connected.forget();
    ergo.presence.remove(name);
    ergo.integrations
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(name);
    ergo.signin.keys.lock().await.forget(name);
    if ergo.push_subscriber.is_some() {
        crate::pusher::forget_phones(&ergo.history, name).await;
    }
    ergo.machines.unhosted_now(name);
    Ok(())
}

#[derive(Deserialize)]
struct Label {
    label: String,
}

/// What the person is told when a device can sign in as them.
#[must_use]
pub fn new_device(label: &str) -> String {
    format!(
        "A new device, {label}, can now sign in as you. If it isn't yours, tell your \
         organisation's owners at once."
    )
}

async fn add_key(
    State(ergo): State<Arc<Ergo>>,
    Path((name, key)): Path<(String, String)>,
    Json(body): Json<Label>,
) -> Response {
    if !valid_name(&name) {
        return error(StatusCode::BAD_REQUEST, "invalid", "not an account name");
    }
    match exists(&ergo, &name).await {
        Ok(true) => {}
        Ok(false) => return error(StatusCode::NOT_FOUND, "not-found", "no such account"),
        Err(response) => return *response,
    }
    // Where the server doesn't take device keys, none is kept, and nobody's told of one that
    // can't sign in: zirc.dev registers a device's keys again each time it gives it
    // credentials, so they come, and are told of, once it does.
    if ergo.signin.server_name.is_none() {
        return Json(json!({"key": key, "active": false})).into_response();
    }
    let active = true;
    let now = jiff::Timestamp::now().as_second();
    let added = ergo
        .signin
        .keys
        .lock()
        .await
        .add(&name, &key, &body.label, now);
    match added {
        Ok(true) => {
            info!(account = name, "device key added");
            // Told whether or not the person's on now: their account is always-on, and the
            // message reaches their phones as a push. A failure to tell doesn't undo the key.
            let text = new_device(body.label.trim());
            if let Err(failure) = ergo
                .operator
                .direct(
                    zirc_proto::names::SYSTEM,
                    std::slice::from_ref(&name),
                    &text,
                )
                .await
            {
                warn!(%failure, account = name, "couldn't tell of a new device");
            }
            (
                StatusCode::CREATED,
                Json(json!({"key": key, "active": active})),
            )
                .into_response()
        }
        Ok(false) => (StatusCode::OK, Json(json!({"key": key, "active": active}))).into_response(),
        Err(signin::Refused::NotAKey) => error(
            StatusCode::BAD_REQUEST,
            "invalid",
            "not a P-256 public key (base64url of its 65-byte point)",
        ),
        Err(signin::Refused::Label) => error(
            StatusCode::BAD_REQUEST,
            "invalid",
            "a label is 1 to 64 printable characters",
        ),
        Err(signin::Refused::TooMany) => error(
            StatusCode::CONFLICT,
            "too-many",
            "the account has as many device keys as it may",
        ),
    }
}

async fn remove_key(
    State(ergo): State<Arc<Ergo>>,
    Path((name, key)): Path<(String, String)>,
) -> Response {
    let removed = ergo.signin.keys.lock().await.remove(&name, &key);
    if removed {
        info!(account = name, "device key removed");
    }
    Json(json!({"removed": removed})).into_response()
}

async fn list_keys(State(ergo): State<Arc<Ergo>>, Path(name): Path<String>) -> Response {
    let keys: Vec<Value> = ergo
        .signin
        .keys
        .lock()
        .await
        .of(&name)
        .into_iter()
        .map(|(key, k)| {
            json!({"key": key, "label": k.label, "addedAt": k.added_at, "lastUsed": k.last_used})
        })
        .collect();
    Json(json!({"keys": keys})).into_response()
}

async fn list(State(ergo): State<Arc<Ergo>>) -> Response {
    match sessions(&ergo).await {
        Ok(accounts) => {
            let last = ergo.seen.lock().await.last();
            let accounts: Vec<Value> = accounts
                .into_iter()
                .map(|(name, sessions)| {
                    // When it was last seen connected, sampled every few minutes; null never.
                    let seen = last
                        .get(&name)
                        .and_then(|s| jiff::Timestamp::from_second(*s).ok())
                        .map(|t| t.to_string());
                    json!({"name": name, "connected": sessions > 0, "sessions": sessions, "lastSeen": seen})
                })
                .collect();
            Json(json!({"accounts": accounts})).into_response()
        }
        Err(failure) => api_failed(failure),
    }
}

/// Puts the server's config file and MOTD in force (`crate::config::apply`), as the controller
/// asks: `{"config", "motd"}`, answered with `{"pending": [field]}`, the settings that wait
/// for a restart.
async fn set_settings(State(ergo): State<Arc<Ergo>>, Json(given): Json<Settings>) -> Response {
    let dir = ergo.history.parent().unwrap_or(std::path::Path::new("."));
    match crate::config::apply(dir, &ergo.operator, &given.config, &given.motd).await {
        Ok(pending) => {
            info!(?pending, "settings in force");
            if let Some(colleagues) = given.colleagues {
                tell_colleagues(&ergo, colleagues).await;
            }
            Json(json!({"pending": pending})).into_response()
        }
        Err(failure) => ergo_failed(failure),
    }
}

#[derive(Deserialize)]
struct Settings {
    config: String,
    motd: String,
    /// From a controller since there were these.
    #[serde(default)]
    colleagues: Option<Colleagues>,
}

/// Says in `#ops`, as zirc's own account, what members' agents may do with other members
/// and theirs, for each machine's zircd to take: once after the sidecar starts, as what was
/// said before may have been, and whenever it changes. A failure is logged and said again
/// with the next settings the controller gives.
async fn tell_colleagues(ergo: &Ergo, colleagues: Colleagues) {
    let mut said = ergo.colleagues.lock().await;
    if *said == Some(colleagues) {
        return;
    }
    match say_as_zirc(ergo, zirc_proto::state::CHANNEL, colleagues.event(), None).await {
        Ok(()) => {
            info!(?colleagues, "said what colleagues' agents may do");
            *said = Some(colleagues);
        }
        Err(failure) => warn!(%failure, "couldn't say what colleagues' agents may do"),
    }
}

/// Keeps the playbook's suggestions going ([`crate::suggestions`]): what the history shows of
/// replies and reactions to them every [`crate::suggestions::EVERY`], what the activity store
/// shows worth suggesting every [`crate::suggestions::LOOK`], each step said as zirc's own
/// account. A person here is a person's account or one of their own clients, never a machine.
async fn suggest(ergo: Arc<Ergo>) {
    use crate::suggestions::{EVERY, LOOK, round};
    let mut every = tokio::time::interval(EVERY);
    let mut looked: Option<tokio::time::Instant> = None;
    loop {
        every.tick().await;
        let look = looked.is_none_or(|at| at.elapsed() >= LOOK);
        if look {
            looked = Some(tokio::time::Instant::now());
        }
        let (history, clients) = (ergo.history.clone(), ergo.machines.clients());
        let now = u64::try_from(jiff::Timestamp::now().as_second()).unwrap_or_default();
        let person = move |account: &str| is_person(account) || clients.contains(account);
        let says = tokio::task::spawn_blocking(move || round(&history, person, look, now)).await;
        match says {
            Ok(Ok(says)) => {
                for say in says {
                    if let Err(failure) =
                        say_as_zirc(&ergo, &say.channel, say.event, say.repo).await
                    {
                        warn!(%failure, "couldn't say a suggestion");
                    }
                }
            }
            Ok(Err(error)) => warn!(%error, "couldn't read for suggestions"),
            Err(_) => {}
        }
    }
}

/// How often the announcer looks for firsts newly kept ([`announce_firsts`]).
const ANNOUNCE_EVERY: std::time::Duration = std::time::Duration::from_millis(500);

/// The most firsts one announcement names: it's a nudge to look again, whatever it names, and
/// fits a live event's tag however many a store's upgrade notes at once.
const ANNOUNCE_MOST: usize = 20;

/// Says each first the server keeps as it's kept (`crate::activity::heard`), live in
/// `#agents` as zirc's own account ([`zirc_proto::onboarding::FIRST_KIND`]): those of a moment
/// in one event. Lost if it can't be said: it's only a nudge to look again.
async fn announce_firsts(ergo: Arc<Ergo>) {
    let mut every = tokio::time::interval(ANNOUNCE_EVERY);
    loop {
        every.tick().await;
        let mut firsts = crate::activity::take_heard();
        if firsts.is_empty() {
            continue;
        }
        firsts.truncate(ANNOUNCE_MOST);
        let heard = zirc_proto::onboarding::FirstsHeard { firsts };
        match say_as_zirc(&ergo, zirc_proto::AGENTS_CHANNEL, heard.event(), None).await {
            Ok(()) => info!(firsts = heard.firsts.len(), "said the firsts just kept"),
            Err(failure) => warn!(%failure, "couldn't say the firsts just kept"),
        }
    }
}

/// Says `event` in `channel` as zirc's own account ([`zirc_proto::names::SYSTEM`]), which no
/// person or machine holds: what each machine's zircd takes as the server's word.
async fn say_as_zirc(
    ergo: &Ergo,
    channel: &str,
    event: zirc_proto::Event,
    repo: Option<String>,
) -> Result<(), String> {
    let nick = zirc_proto::names::SYSTEM;
    if integration_account(ergo, nick, false).await.is_err() {
        return Err("zirc's own account couldn't be made".to_owned());
    }
    let config = say::config(
        &ergo.irc.ip().to_string(),
        ergo.irc.port(),
        ergo.gate.as_deref(),
        &ergo.token,
        nick,
    );
    let message = zirc_proto::Message {
        repo,
        ..zirc_proto::Message::new("server", event)
    };
    say::post(&config, channel, &message)
        .await
        .map_err(|failure| failure.to_string())
}

/// Says a change to the team's hints, as zirc's own account, in `#agents` saying its
/// repository, or `#ops` for the organisation's: what each machine's zircd takes to read them
/// again, and what people see of who changed what. A failure is logged; machines read them
/// again when they next connect.
async fn tell_hints_changed(ergo: Arc<Ergo>, change: zirc_proto::hints::Change) {
    let (channel, repo) = if change.hint.scope == zirc_proto::hints::ORG {
        (zirc_proto::state::CHANNEL, None)
    } else {
        let repo = change.hint.scope.trim_start_matches('#').to_owned();
        (zirc_proto::AGENTS_CHANNEL, Some(repo))
    };
    let changed = zirc_proto::hints::Changed::of_change(&change);
    if let Err(failure) = say_as_zirc(&ergo, channel, changed.event(&change), repo).await {
        warn!(%failure, channel, "couldn't say the hints changed");
    }
}

/// Sets an account's name and picture (`PUT /v1/accounts/<name>/profile`).
async fn set_profile(
    State(ergo): State<Arc<Ergo>>,
    Path(name): Path<String>,
    Json(profile): Json<profiles::Profile>,
) -> Response {
    let name = name.to_lowercase();
    if !valid_name(&name) {
        return error(StatusCode::BAD_REQUEST, "invalid", "not an account's name");
    }
    if let Some(why) = profile.invalid() {
        return error(StatusCode::BAD_REQUEST, "invalid", why);
    }
    let mut profiles = ergo.profiles.lock().await;
    if let Err(failure) = profiles.keep(&name, profile.clone()) {
        return ergo_failed(failure);
    }
    let keys = vec![(name.clone(), profile.keys().to_vec())];
    match ergo.operator.set_metadata(&keys).await {
        Ok(set) => {
            let applied = set.contains(&name);
            profiles.set.extend(set);
            Json(json!({"applied": applied})).into_response()
        }
        Err(failure) => ergo_failed(failure),
    }
}

/// Gives accounts that come on what zirc.dev last said of them: a machine's as it logs in, which
/// Ergo tells the sidecar of ([`signin::Signin::logins`]), and every [`profiles::EVERY`] every
/// account that's on, for a login missed and anything that couldn't be set before. Who's on is
/// Ergo's API's to say, which opens no IRC session; setting them takes the operator's one.
async fn keep_profiles(ergo: Arc<Ergo>) {
    let mut every = tokio::time::interval(profiles::EVERY);
    let mut logins = ergo.signin.logins();
    loop {
        tokio::select! {
            _ = every.tick() => look_for_profiles(&ergo).await,
            login = logins.recv() => match login {
                Ok(account) => {
                    ergo.connected.logged_in(std::time::Instant::now());
                    tokio::spawn(profile_on_login(ergo.clone(), account));
                }
                // Logins missed: the next look catches them.
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                    ergo.connected.logged_in(std::time::Instant::now());
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            },
        }
    }
    loop {
        every.tick().await;
        look_for_profiles(&ergo).await;
    }
}

/// Sets every account that's on its profile, again: once a [`profiles::EVERY`], where logins
/// set each as it comes ([`profile_on_login`]).
async fn look_for_profiles(ergo: &Ergo) {
    // Only an account Ergo has can be on. `said` keeps every account zirc.dev ever named,
    // machines long gone too: a whois each was some thousand calls every 30 s, nearly all of
    // Ergo's API's work, where it had 26 accounts (24 Nov 2026). Which accounts there are,
    // and which machines are on, is read from what Ergo has said as it changed
    // (`crate::presence`), where that's known: the whois a machine here was the last Ergo
    // was asked on a timer for who's on, a dozen every ten minutes (1 Dec 2026).
    let heard: Option<BTreeMap<String, bool>> = ergo
        .presence
        .known()
        .map(|known| known.into_iter().collect());
    let registered: BTreeSet<String> = match &heard {
        Some(heard) => heard.keys().cloned().collect(),
        None => match registered(&ergo.api).await {
            Ok(names) => names.iter().map(|name| name.to_lowercase()).collect(),
            Err(failure) => {
                warn!(%failure, "couldn't list Ergo's accounts");
                host_machines(ergo).await;
                return;
            }
        },
    };
    let (said, set) = {
        let profiles = ergo.profiles.lock().await;
        (profiles.said.clone(), profiles.set.clone())
    };
    let mut due = Vec::new();
    for (account, profile) in said {
        // A person's always-on account keeps them once set; a machine's goes when it does.
        if set.contains(&account) && is_person(&account) {
            continue;
        }
        // A person's account not yet set is asked about, as it's there with no app on.
        let on = registered.contains(&account)
            && match crate::presence::machine_on(heard.as_ref(), &account) {
                Some(on) => on,
                None => whois(&ergo.api, &account).await.is_some(),
            };
        if on {
            due.push((account, profile));
        } else {
            ergo.profiles.lock().await.set.remove(&account);
        }
    }
    set_profiles(ergo, &due).await;
    say_role_looks(ergo, None).await;
    host_machines(ergo).await;
}

/// `account` is logging in: once its new client is on, gives it its host if it has none yet,
/// and what zirc.dev last said of it. Nothing for a person's account already set, which is
/// always-on and keeps it, nor for an account zirc.dev said nothing of.
async fn profile_on_login(ergo: Arc<Ergo>, account: String) {
    let profile = {
        let profiles = ergo.profiles.lock().await;
        if profiles.set.contains(&account) && is_person(&account) {
            return;
        }
        profiles.said.get(&account).cloned()
    };
    let Some(profile) = profile else {
        return;
    };
    // A machine already on with another client is on now: wait for one more client, which
    // is this login's, or for the looks to run out, when it's set on what there is.
    let before = whois(&ergo.api, &account).await.unwrap_or(0);
    let mut on = false;
    // Ergo asks the sidecar while the client is still registering, before Ergo has it on.
    for _ in 0..profiles::ON_LOGIN.as_secs() {
        tokio::time::sleep(Duration::from_secs(1)).await;
        match whois(&ergo.api, &account).await {
            Some(clients) if clients > before => {
                on = true;
                break;
            }
            Some(_) => on = true,
            None => on = false,
        }
    }
    if on {
        host_machines(&ergo).await;
        set_profiles(&ergo, &[(account, profile)]).await;
    }
}

/// Sets each of `due` its profile, as Ergo's operator, in one login.
async fn set_profiles(ergo: &Ergo, due: &[(String, profiles::Profile)]) {
    if due.is_empty() {
        return;
    }
    let keys: Vec<(String, crate::ergo::Metadata<'_>)> = due
        .iter()
        .map(|(account, profile)| (account.clone(), profile.keys().to_vec()))
        .collect();
    match ergo.operator.set_metadata(&keys).await {
        Ok(set) => ergo.profiles.lock().await.set.extend(set),
        Err(failure) => warn!(%failure, "couldn't set profiles"),
    }
}

/// How many clients `account` has on, if it's on: none for an always-on account that's
/// away. `None` when it isn't on, or Ergo doesn't answer.
pub(crate) async fn whois(api: &Api, account: &str) -> Option<i64> {
    #[derive(Deserialize)]
    struct Whois {
        #[serde(default)]
        present: bool,
        #[serde(default)]
        session_count: Option<i64>,
    }
    let whois: Whois = api.call("whois", json!({"nickname": account})).await.ok()?;
    whois.present.then(|| whois.session_count.unwrap_or(0))
}

/// Gives each machine whose host doesn't say whose it is yet its host, `machine/<owner>`, or
/// `client/<owner>` for a person's own client (`crate::machines`), as Ergo's operator: what
/// tells the apps and zircd what it is and whose. One whose account isn't made yet is tried
/// again next time.
async fn host_machines(ergo: &Ergo) {
    let due = ergo.machines.unhosted();
    if due.is_empty() {
        return;
    }
    let commands: Vec<String> = due
        .iter()
        .map(|(account, host)| format!("SET {account} {host}"))
        .collect();
    match ergo.operator.hostserv(&commands).await {
        Ok(answers) => {
            for ((account, host), answer) in due.iter().zip(answers) {
                if hosts_set(&answer) {
                    ergo.machines.hosted(account, host);
                } else {
                    debug!(account, answer, "couldn't set a machine's host yet");
                }
            }
        }
        Err(failure) => warn!(%failure, "couldn't set machines' hosts"),
    }
}

/// Whether `HostServ`'s answer to `SET` says it set the host.
fn hosts_set(answer: &str) -> bool {
    answer.to_ascii_lowercase().contains("success")
}

/// How the server is now (`GET /v1/server`).
async fn describe(State(ergo): State<Arc<Ergo>>) -> Response {
    #[derive(Deserialize)]
    struct Status {
        version: String,
        start_time: String,
        users: Users,
    }
    #[derive(Deserialize)]
    struct Users {
        total: i64,
    }
    let status: Status = match ergo.api.call("status", json!({})).await {
        Ok(status) => status,
        Err(failure) => return api_failed(failure),
    };
    let accounts = match sessions(&ergo).await {
        Ok(accounts) => accounts,
        Err(failure) => return api_failed(failure),
    };
    let on = |person: bool| -> i64 {
        accounts
            .iter()
            .filter(|(name, sessions)| *sessions > 0 && is_person(name) == person)
            .count()
            .try_into()
            .unwrap_or(i64::MAX)
    };
    let (people, agents) = (on(true), on(false));
    // Every person's account keeps a client while they're away (always-on), so Ergo's count
    // has them all; the rest are the gate's.
    let kept: i64 = accounts
        .iter()
        .filter(|(name, _)| is_person(name))
        .count()
        .try_into()
        .unwrap_or(i64::MAX);
    let other = (status.users.total - kept - agents).max(0);
    let dir = ergo.history.parent().unwrap_or(std::path::Path::new("."));
    Json(json!({
        "version": status.version,
        "startedAt": status.start_time,
        "connections": {"people": people, "agents": agents, "other": other},
        // Whether who's connected is heard from Ergo as it changes (`crate::presence`), or
        // asked of it at each read: for whoever looks into the server's own calls.
        "watching": ergo.presence.known().is_some(),
        "storage": {
            "usedBytes": used(dir),
            "sizeBytes": u64::from(crate::limits::DISK_GIB) << 30,
        },
    }))
    .into_response()
}

/// The server's channels, for its dashboard (`GET /v1/channels`).
async fn list_channels(State(ergo): State<Arc<Ergo>>) -> Response {
    match crate::exporter::channels(&ergo.api, ergo.history.clone()).await {
        Ok(channels) => Json(json!({"channels": channels})).into_response(),
        Err(failure) => api_failed(failure),
    }
}

/// The bytes the files in `dir` take: Ergo's databases, its config and the sidecar's own.
fn used(dir: &std::path::Path) -> u64 {
    std::fs::read_dir(dir).map_or(0, |entries| {
        entries
            .filter_map(Result::ok)
            .filter_map(|entry| entry.metadata().ok())
            .filter(std::fs::Metadata::is_file)
            .map(|metadata| metadata.len())
            .sum()
    })
}

/// The server's usage, in counts only (`usage`), for the controller.
async fn count_usage(State(ergo): State<Arc<Ergo>>) -> Response {
    match sessions(&ergo).await {
        Ok(accounts) => {
            let seen = ergo.seen.lock().await;
            let now = jiff::Timestamp::now();
            Json(usage::usage(&accounts, &seen, &ergo.history, now)).into_response()
        }
        Err(failure) => api_failed(failure),
    }
}

/// Every account on the server but zirc's own (the recorder's and the roles', no one's
/// member), by its lower-case name, with how many clients it has connected (none if it's
/// away, or only kept on by always-on). Read from what Ergo has said as it changed
/// (`crate::presence`), which knows on and off and so says one client for an account that's
/// on, however many it has; nothing here or on zirc.dev reads more than whether it's none.
/// Where that isn't known, as before the recorder has connected, it's as Ergo says now, or
/// said in the last few seconds ([`connected`]).
///
/// # Errors
///
/// When Ergo's API doesn't answer.
async fn sessions(ergo: &Ergo) -> Result<connected::Sessions, reqwest::Error> {
    if let Some(known) = ergo.presence.known() {
        return Ok(known
            .into_iter()
            .filter(|(name, _)| !crate::nicks::is_zircs_own(&ergo.roles, name))
            .map(|(name, on)| (name, i64::from(on)))
            .collect());
    }
    ergo.connected
        .sessions(&ergo.api, &ergo.roles, std::time::Instant::now)
        .await
}

/// Registers the account `request` names (`ns/saregister`). One made now is asked about
/// anew when who's connected is next read ([`connected`]); one Ergo has already changes
/// nothing, as when a tool's nick posts or zirc.dev sets a passphrase again: 85 in ten
/// minutes on zirc's own server (1 Dec 2026), each of which would drop the answer.
async fn register(ergo: &Ergo, request: Value) -> reqwest::Result<Outcome> {
    let name = request["accountName"].as_str().map(str::to_owned);
    let outcome: Outcome = ergo.api.call("ns/saregister", request).await?;
    if outcome.success {
        ergo.connected.forget();
        if let Some(name) = name {
            ergo.presence.add(&name);
        }
    }
    Ok(outcome)
}

/// Every account Ergo has, by its name as registered: one call, where a whois is one an
/// account.
///
/// # Errors
///
/// When Ergo's API doesn't answer.
pub(crate) async fn registered(api: &Api) -> Result<Vec<String>, reqwest::Error> {
    #[derive(Deserialize)]
    struct Listed {
        accounts: Vec<Account>,
    }
    #[derive(Deserialize)]
    struct Account {
        #[serde(rename = "accountName")]
        name: String,
    }
    let listed: Listed = api.call("ns/list", json!({})).await?;
    Ok(listed
        .accounts
        .into_iter()
        .map(|account| account.name)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_ergo_takes() {
        for good in ["mattias", "mattias-mbp", "a_b-c9", &"a".repeat(32)] {
            assert!(valid_name(good), "{good}");
        }
        for bad in [
            "",
            "Mattias",
            "9lives",
            "-x",
            "a b",
            "a.b",
            "é",
            &"a".repeat(33),
        ] {
            assert!(!valid_name(bad), "{bad}");
        }
    }

    #[test]
    fn tokens_compare_whole() {
        assert!(same(b"secret", b"secret"));
        assert!(!same(b"secret", b"secreT"));
        assert!(!same(b"secret", b"secret2"));
        assert!(!same(b"", b"x"));
    }
}
