//! A desk added, changed or removed by an agent ([`zirc_proto::desk_edit`]): what wakes it read
//! from the command line, and zirc.dev asked to make the change on the machine's account.

use reqwest::{Method, StatusCode};
use zirc_proto::desk_edit::{Change, Changed, PATH};
use zirc_proto::job_report::Subject;
use zirc_proto::login::Account;
use zirc_proto::trigger::Trigger;

use crate::login::{Client, Error};

/// What `--wakes` and `--reports` take to clear them.
pub const NONE: &str = "none";

/// The triggers `said` writes, each one trigger as TOML, as a role's file writes it
/// ([`zirc_proto::trigger`]): `{ said = "refund" }`, or without its braces; [`NONE`] alone
/// for none.
///
/// # Errors
///
/// What's wrong with one, in words for the agent that wrote it.
pub fn triggers(said: &[String]) -> Result<Vec<Trigger>, String> {
    if matches!(said, [one] if one.trim() == NONE) {
        return Ok(Vec::new());
    }
    said.iter()
        .map(|one| {
            let wrong = |why: &dyn std::fmt::Display| format!("--wakes {one}: {why}");
            let text = one.trim();
            // TOML reads `{ … }` only as a value: such a one is read as a key's.
            let trigger: Trigger = if text.starts_with('{') {
                format!("t = {text}")
                    .parse::<toml::Table>()
                    .map_err(|err| wrong(&err.message()))?
                    .remove("t")
                    .ok_or_else(|| wrong(&"not a trigger"))?
                    .try_into()
                    .map_err(|err: toml::de::Error| wrong(&err.message()))?
            } else {
                toml::from_str(text).map_err(|err| wrong(&err.message()))?
            };
            trigger.check().map_err(|why| wrong(&why))?;
            Ok(trigger)
        })
        .collect()
}

/// The kinds of report `said` names, comma-separated as [`Subject::as_str`] writes them;
/// [`NONE`] for none.
///
/// # Errors
///
/// A kind that isn't one, saying which are.
pub fn reports(said: &str) -> Result<Vec<Subject>, String> {
    if said.trim() == NONE {
        return Ok(Vec::new());
    }
    said.split(',')
        .map(str::trim)
        .filter(|kind| !kind.is_empty())
        .map(|kind| {
            Subject::named(kind).ok_or_else(|| {
                let kinds: Vec<&str> = Subject::ALL.iter().map(|k| k.as_str()).collect();
                format!("--reports takes {} or {NONE}, not {kind}", kinds.join(", "))
            })
        })
        .collect()
}

/// What wakes a desk with `triggers` and `reports`, as people read it after "wakes on".
#[must_use]
pub fn wakes_words(triggers: &[Trigger], reports: &[Subject]) -> String {
    let words: Vec<String> = triggers
        .iter()
        .map(Trigger::words)
        .chain(reports.iter().map(|kind| kind.label().to_owned()))
        .collect();
    if words.is_empty() {
        zirc_proto::coworkers::NO_ROLE_WAKES.to_owned()
    } else {
        words.join("; ")
    }
}

/// How a desk is changed.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum How {
    /// Added.
    Add,
    /// Changed.
    Edit,
    /// Removed.
    Remove,
}

impl How {
    /// The method zirc.dev takes it with at [`PATH`].
    const fn method(self) -> Method {
        match self {
            Self::Add => Method::POST,
            Self::Edit => Method::PATCH,
            Self::Remove => Method::DELETE,
        }
    }
}

impl Client {
    /// Asks the web app to make `change` to a desk of the office whose machine `account` is.
    /// `None` when it doesn't take that account and passphrase.
    ///
    /// # Errors
    ///
    /// When the web app can't be reached or refuses, saying why: a desk someone sits at, say.
    pub async fn desk(
        &self,
        account: &Account,
        how: How,
        change: &Change,
    ) -> Result<Option<Changed>, Error> {
        let response = self
            .http
            .request(how.method(), format!("{}{PATH}", self.web))
            .basic_auth(&account.name, Some(&account.password))
            .json(change)
            .send()
            .await?;
        if response.status() == StatusCode::UNAUTHORIZED {
            return Ok(None);
        }
        Ok(Some(self.checked(response).await?.json().await?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wakes_are_read_as_toml_with_or_without_braces() {
        let read = triggers(&[
            r#"{ said = "refund" }"#.to_owned(),
            r#"every = "1d", at = "09:00", instruction = "post the notes""#.to_owned(),
        ]);
        // Without braces, a line holds one key: two need the braces.
        assert!(read.is_err());
        let read = triggers(&[
            r#"{ said = "refund" }"#.to_owned(),
            r#"{ every = "1d", at = "09:00", instruction = "post the notes" }"#.to_owned(),
            r#"landed = ["server", "web"]"#.to_owned(),
        ])
        .unwrap();
        assert_eq!(
            read.iter().map(Trigger::words).collect::<Vec<_>>(),
            [
                "someone says \"refund\"",
                "every day at 09:00 UTC",
                "a landing changes server, web"
            ]
        );
        assert_eq!(triggers(&[NONE.to_owned()]).unwrap(), Vec::new());
    }

    #[test]
    fn a_wake_that_isnt_one_says_why() {
        let why = triggers(&[r#"{ reaction = "👍" }"#.to_owned()]).unwrap_err();
        assert!(why.contains("👍 and 👎 answer an approval"), "{why}");
        let why = triggers(&[r#"{ sad = "x" }"#.to_owned()]).unwrap_err();
        assert!(why.starts_with("--wakes { sad"), "{why}");
    }

    #[test]
    fn reports_are_named_kinds() {
        assert_eq!(
            reports("error, incident").unwrap(),
            [Subject::Error, Subject::Incident]
        );
        assert_eq!(reports(NONE).unwrap(), Vec::new());
        assert!(
            reports("bugs")
                .unwrap_err()
                .starts_with("--reports takes warning")
        );
    }

    #[test]
    fn wakes_are_said_in_words() {
        assert_eq!(wakes_words(&[], &[]), "a direct message");
        let said = triggers(&[r#"{ said = "release" }"#.to_owned()]).unwrap();
        assert_eq!(
            wakes_words(&said, &[Subject::Error]),
            format!("someone says \"release\"; {}", Subject::Error.label())
        );
    }
}
