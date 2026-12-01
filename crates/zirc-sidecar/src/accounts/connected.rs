//! Who's connected, remembered for a few seconds.
//!
//! Asking Ergo is one `ns/list` and then a `whois` an account. zirc.dev's office pages ask
//! several of the sidecar's endpoints that need it in one page load, and again every few
//! seconds while they're open, so an office of 26 accounts had Ergo answer dozens of calls
//! at a time, each a line of its debug log (1 Dec 2026). The answer is kept
//! [`REMEMBERED`], and callers that ask at once share one lookup.
//!
//! Nothing here stands between a client and Ergo: only the sidecar's own reads wait on it,
//! and a lookup that fails is remembered by nobody, so the next caller asks Ergo itself.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::json;

use crate::coworkers::Coworkers;
use crate::ergo::Api;

/// How long an answer is kept. Long enough that one page load's reads, and the reads of a
/// page that looks again every 3 s, share it; short enough that someone who quit is shown
/// gone within what Ergo itself takes to notice a dropped connection.
pub(super) const REMEMBERED: Duration = Duration::from_secs(5);

/// How long after a login an answer may be kept at most. Ergo tells the sidecar of a login
/// while the client is still registering, so a lookup just then may not have it on yet:
/// one made this soon after is asked again once the client has had time to be on.
pub(super) const LOGIN_SETTLES: Duration = Duration::from_secs(2);

/// Each account's lower-case name, with how many clients it has connected.
pub(super) type Sessions = Vec<(String, i64)>;

/// The last answer, and what has made it wrong since.
#[derive(Default)]
pub(super) struct Connected {
    /// How many times something has changed who's there or who's on ([`Self::forget`]).
    changes: AtomicU64,
    /// When a client last logged in.
    login: std::sync::Mutex<Option<Instant>>,
    /// Held while Ergo is asked, so those who ask meanwhile wait for that answer.
    last: tokio::sync::Mutex<Option<Remembered>>,
}

struct Remembered {
    /// [`Connected::changes`] as the lookup began.
    changes: u64,
    until: Instant,
    sessions: Sessions,
}

impl Connected {
    /// The last answer is wrong now: an account was made or erased. Waits for nothing.
    pub(super) fn forget(&self) {
        self.changes.fetch_add(1, Ordering::SeqCst);
    }

    /// A client is logging in, at `now`: the last answer hasn't got it, and one asked for
    /// within [`LOGIN_SETTLES`] may not have either.
    pub(super) fn logged_in(&self, now: Instant) {
        *self
            .login
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(now);
        self.forget();
    }

    /// Every account on the server but zirc's own, with how many clients it has connected
    /// (none if it's away, or only kept on by always-on): Ergo's answer, or the last one if
    /// it still holds at `clock`'s time.
    ///
    /// # Errors
    ///
    /// When Ergo's API doesn't answer.
    pub(super) async fn sessions(
        &self,
        api: &Api,
        roles: &Coworkers,
        clock: impl Fn() -> Instant,
    ) -> Result<Sessions, reqwest::Error> {
        let mut last = self.last.lock().await;
        let changes = self.changes.load(Ordering::SeqCst);
        let now = clock();
        if let Some(kept) = last
            .as_ref()
            .filter(|kept| kept.changes == changes && now < kept.until)
        {
            return Ok(kept.sessions.clone());
        }
        let sessions = ask(api, roles).await?;
        let login = *self
            .login
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let settled = login
            .map(|login| login + LOGIN_SETTLES)
            .filter(|settled| now < *settled);
        let until = now + REMEMBERED;
        *last = Some(Remembered {
            changes,
            until: settled.map_or(until, |settled| settled.min(until)),
            sessions: sessions.clone(),
        });
        Ok(sessions)
    }
}

/// Asks Ergo: one `ns/list`, then a `whois` an account, all at once.
async fn ask(api: &Api, roles: &Coworkers) -> Result<Sessions, reqwest::Error> {
    #[derive(Deserialize)]
    struct Whois {
        #[serde(default)]
        present: bool,
        #[serde(default)]
        account: Option<String>,
        #[serde(default)]
        session_count: Option<i64>,
    }
    // A nick is its account's (force-nick-equals-account), so whois by name says who's on.
    let lookups = super::registered(api)
        .await?
        .into_iter()
        // zirc's own, always connected, are nobody: the recorder, and the roles'.
        .filter(|name| !crate::nicks::is_zircs_own(roles, name))
        .map(|name| async move {
            let whois: Option<Whois> = api.call("whois", json!({"nickname": name})).await.ok();
            let sessions = whois
                .filter(|w| {
                    w.present
                        && w.account
                            .as_deref()
                            .is_some_and(|a| a.eq_ignore_ascii_case(&name))
                })
                .and_then(|w| w.session_count)
                .unwrap_or(0);
            (name.to_lowercase(), sessions)
        });
    Ok(futures::future::join_all(lookups).await)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;

    use axum::routing::post;

    use super::*;

    /// How many times each of Ergo's calls was made.
    #[derive(Default)]
    struct Asked {
        lists: AtomicUsize,
        whoises: AtomicUsize,
    }

    impl Asked {
        fn counts(&self) -> (usize, usize) {
            (
                self.lists.load(Ordering::SeqCst),
                self.whoises.load(Ordering::SeqCst),
            )
        }
    }

    /// An Ergo API with accounts `ada` (one client on), `ada-mbp` (two) and `bob` (away),
    /// slow enough that callers meet, and what was asked of it.
    async fn ergo() -> (Api, Arc<Asked>, Coworkers, tempfile::TempDir) {
        let asked = Arc::new(Asked::default());
        let (lists, whoises) = (asked.clone(), asked.clone());
        let fake = axum::Router::new()
            .route(
                "/v1/ns/list",
                post(move || async move {
                    lists.lists.fetch_add(1, Ordering::SeqCst);
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    axum::Json(json!({"accounts": [
                        {"accountName": "Ada"}, {"accountName": "ada-mbp"}, {"accountName": "bob"},
                    ]}))
                }),
            )
            .route(
                "/v1/whois",
                post(
                    move |axum::Json(body): axum::Json<serde_json::Value>| async move {
                        whoises.whoises.fetch_add(1, Ordering::SeqCst);
                        let name = body["nickname"].as_str().unwrap_or_default().to_owned();
                        let on = match name.as_str() {
                            "Ada" => 1,
                            "ada-mbp" => 2,
                            _ => return axum::Json(json!({"present": false})),
                        };
                        axum::Json(json!({"present": true, "account": name, "session_count": on}))
                    },
                ),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, fake).await });
        let dir = tempfile::tempdir().unwrap();
        let (roles, _said) = Coworkers::beside(&dir.path().join("ergo_history.db"));
        (
            Api::new(format!("http://{address}"), "t"),
            asked,
            roles,
            dir,
        )
    }

    fn everyone() -> Sessions {
        vec![("ada".into(), 1), ("ada-mbp".into(), 2), ("bob".into(), 0)]
    }

    #[tokio::test]
    async fn callers_at_once_share_one_lookup() {
        let (api, asked, roles, _dir) = ergo().await;
        let connected = Connected::default();
        let answers = futures::future::join_all(
            (0..8).map(|_| connected.sessions(&api, &roles, Instant::now)),
        )
        .await;
        for answer in answers {
            assert_eq!(answer.unwrap(), everyone());
        }
        assert_eq!(asked.counts(), (1, 3), "one list, and a whois an account");
    }

    #[tokio::test]
    async fn an_answer_is_kept_a_few_seconds_and_no_longer() {
        let (api, asked, roles, _dir) = ergo().await;
        let connected = Connected::default();
        let start = Instant::now();
        let at = |after: Duration| move || start + after;
        connected
            .sessions(&api, &roles, at(Duration::ZERO))
            .await
            .unwrap();
        let almost = REMEMBERED.checked_sub(Duration::from_millis(1)).unwrap();
        let kept = connected.sessions(&api, &roles, at(almost)).await.unwrap();
        assert_eq!(kept, everyone());
        assert_eq!(asked.counts(), (1, 3), "kept");
        connected
            .sessions(&api, &roles, at(REMEMBERED))
            .await
            .unwrap();
        assert_eq!(asked.counts(), (2, 6), "asked again once it's old");
    }

    #[tokio::test]
    async fn an_account_made_or_erased_is_asked_about_at_once() {
        let (api, asked, roles, _dir) = ergo().await;
        let connected = Connected::default();
        connected
            .sessions(&api, &roles, Instant::now)
            .await
            .unwrap();
        connected.forget();
        connected
            .sessions(&api, &roles, Instant::now)
            .await
            .unwrap();
        assert_eq!(asked.counts(), (2, 6));
        connected
            .sessions(&api, &roles, Instant::now)
            .await
            .unwrap();
        assert_eq!(asked.counts(), (2, 6), "and kept again after");
    }

    #[tokio::test]
    async fn a_login_is_asked_about_at_once_and_again_once_its_client_is_on() {
        let (api, asked, roles, _dir) = ergo().await;
        let connected = Connected::default();
        let start = Instant::now();
        let at = |after: Duration| move || start + after;
        connected
            .sessions(&api, &roles, at(Duration::ZERO))
            .await
            .unwrap();
        connected.logged_in(start + Duration::from_secs(1));
        // The answer from before the login hasn't got it.
        connected
            .sessions(&api, &roles, at(Duration::from_secs(1)))
            .await
            .unwrap();
        assert_eq!(asked.counts(), (2, 6));
        // While its client registers, readers share the answer made just after it.
        connected
            .sessions(&api, &roles, at(Duration::from_secs(2)))
            .await
            .unwrap();
        assert_eq!(asked.counts(), (2, 6));
        // Once it has had time to be on, Ergo is asked again, and that answer is kept whole.
        let settled = Duration::from_secs(1) + LOGIN_SETTLES;
        connected.sessions(&api, &roles, at(settled)).await.unwrap();
        assert_eq!(asked.counts(), (3, 9));
        let later = settled + REMEMBERED.checked_sub(Duration::from_millis(1)).unwrap();
        connected.sessions(&api, &roles, at(later)).await.unwrap();
        assert_eq!(asked.counts(), (3, 9));
    }

    #[tokio::test]
    async fn a_lookup_that_fails_is_remembered_by_nobody() {
        let dir = tempfile::tempdir().unwrap();
        let (roles, _said) = Coworkers::beside(&dir.path().join("ergo_history.db"));
        // Nothing listens there.
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let down = Api::new(format!("http://{}", listener.local_addr().unwrap()), "t");
        drop(listener);
        let connected = Connected::default();
        assert!(
            connected
                .sessions(&down, &roles, Instant::now)
                .await
                .is_err()
        );
        let (api, asked, roles, _dir) = ergo().await;
        assert_eq!(
            connected
                .sessions(&api, &roles, Instant::now)
                .await
                .unwrap(),
            everyone()
        );
        assert_eq!(asked.counts(), (1, 3));
    }
}
