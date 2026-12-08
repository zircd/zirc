//! Each person's Activity: what's aimed at them (the user's choice, 30 Nov 2026), kept here
//! beside the history rather than made by each app from what it loaded of it, where it was
//! always empty: an app loads a little of each room, and Activity left out questions.
//!
//! The pusher asks zirc-rules' `aimed` of each line it reads, for each person it could be
//! aimed at, and keeps an item for each in its store: who, what, where and when, and which
//! message's words it shows, never the words. Those are read from the history as the item is
//! said ([`said`]), so an item whose message was trimmed, or is past what the organisation
//! keeps, goes with it. An item is kept [`ACTIVITY_DAYS`], the newest [`ACTIVITY_MOST`] a
//! person, and one channel's only while they're in it. A direct message is one only when it
//! came while no app of the person's was in front ([`super::Fronts`]).
//!
//! Beside them, until when each person has seen their Activity: opening it on any app reads
//! all of it.

use std::collections::BTreeSet;
use std::path::Path;

use rusqlite::{Connection, params};
use zirc_proto::push::{ACTIVITY_DAYS, ACTIVITY_MOST, ActivityItem, ActivityKind};
use zirc_rules::aimed::{aimed, session, words};
use zirc_rules::push::{Heard, REPLY};

use super::kept::{self, Kept, Place};
use crate::exporter::Said;

/// What the store keeps of Activity, made with the rest of it ([`super::store::open`]).
pub(super) const TABLES: &str = "
    CREATE TABLE IF NOT EXISTS activity (
        account TEXT NOT NULL,
        id TEXT NOT NULL,
        kind TEXT NOT NULL,
        conversation TEXT NOT NULL,
        sender TEXT NOT NULL,
        msgid TEXT NOT NULL,
        words_msgid TEXT NOT NULL,
        emoji TEXT,
        state TEXT,
        request TEXT,
        session TEXT,
        at INTEGER NOT NULL,
        PRIMARY KEY (account, id)
    );
    CREATE INDEX IF NOT EXISTS activity_at ON activity (at);
    CREATE TABLE IF NOT EXISTS activity_seen (account TEXT PRIMARY KEY, at INTEGER NOT NULL);";

/// A day, in milliseconds.
const DAY_MS: i64 = 86_400_000;

/// [`ACTIVITY_MOST`], as SQLite takes it.
#[expect(
    clippy::cast_possible_wrap,
    reason = "500 fits; a const can't use try_from"
)]
const MOST: i64 = ACTIVITY_MOST as i64;

/// One item noted for a person, before it's checked that they're in its channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Noted {
    /// The person's account, folded.
    pub account: String,
    /// The channel it was said in, which they must be in.
    pub channel: Option<String>,
    /// The item, with its words.
    pub item: ActivityItem,
    /// The message whose words it shows.
    pub words_msgid: String,
}

/// What `kept` is in the Activity of whomever it's aimed at, among `people` (accounts,
/// folded), the person whose message it answers or reacts to (`answered`), and the one it was
/// said to directly. Those `in_front` have an app in front of them, which shows them a direct
/// message: only for the others is one Activity.
#[must_use]
pub fn note(
    kept: &Kept,
    answered: Option<&Said>,
    people: &BTreeSet<String>,
    in_front: &BTreeSet<String>,
) -> Vec<Noted> {
    let sender = kept.said.account.to_lowercase();
    let mut candidates = people.clone();
    candidates.extend(answered.map(|said| said.account.to_lowercase()));
    if let Place::Direct(to) = &kept.place {
        candidates.insert(to.clone());
    }
    let mut noted = Vec::new();
    for account in candidates.iter().filter(|account| **account != sender) {
        let (conversation, target, channel) = match &kept.place {
            Place::Channel(channel) => (channel.as_str(), channel.as_str(), Some(channel)),
            Place::Direct(to) if to == account => (kept.said.nick.as_str(), account.as_str(), None),
            Place::Direct(_) => continue,
        };
        let Some(line) = super::line_of(kept, target) else {
            return noted;
        };
        let theirs = answered.is_some_and(|said| said.account.eq_ignore_ascii_case(account));
        let heard = Heard::of(&line, conversation, theirs);
        let Some(aimed) = aimed(account, &heard, !in_front.contains(account)) else {
            continue;
        };
        // A reaction opens at, and shows, the message it's to.
        let (msgid, text) = match (aimed.kind, answered) {
            (ActivityKind::Reaction, Some(said)) => (
                line.tag(REPLY).unwrap_or_default().to_owned(),
                words(&said.text),
            ),
            _ => (kept.msgid.clone(), words(&kept.said.text)),
        };
        noted.push(Noted {
            account: account.clone(),
            channel: channel.cloned(),
            words_msgid: msgid.clone(),
            item: ActivityItem {
                id: aimed.id.unwrap_or_else(|| kept.msgid.clone()),
                kind: aimed.kind,
                conversation: conversation.to_owned(),
                from: kept.said.nick.clone(),
                msgid,
                at_ms: kept.nanotime / 1_000_000,
                text,
                emoji: aimed.emoji,
                state: aimed.state,
                request: aimed.request,
                session: aimed.session,
            },
        });
    }
    noted
}

/// A kind's or state's name, as zirc-proto says it: what the store keeps.
fn name_of(said: impl serde::Serialize) -> Option<String> {
    serde_json::to_value(said)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
}

/// The kind or state the store keeps as `name`: `None` for one from a newer pusher, after a
/// rollback.
fn named<T: serde::de::DeserializeOwned>(name: Option<String>) -> Option<T> {
    serde_json::from_value(serde_json::Value::String(name?)).ok()
}

/// Keeps `noted`, in place of any item of its person's with its id, and what's past
/// [`ACTIVITY_DAYS`] before `now_ms` or past their newest [`ACTIVITY_MOST`] goes.
///
/// # Errors
///
/// When the store can't be written.
pub fn keep(connection: &Connection, noted: &Noted, now_ms: i64) -> rusqlite::Result<()> {
    let item = &noted.item;
    connection.execute(
        "INSERT OR REPLACE INTO activity \
         (account, id, kind, conversation, sender, msgid, words_msgid, emoji, state, request, \
          session, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            noted.account,
            item.id,
            name_of(item.kind),
            item.conversation,
            item.from,
            item.msgid,
            noted.words_msgid,
            item.emoji,
            item.state.and_then(name_of),
            item.request,
            item.session,
            item.at_ms
        ],
    )?;
    connection.execute(
        "DELETE FROM activity WHERE at < ?1",
        [now_ms - ACTIVITY_DAYS * DAY_MS],
    )?;
    connection.execute(
        "DELETE FROM activity WHERE account = ?1 AND id NOT IN \
         (SELECT id FROM activity WHERE account = ?1 ORDER BY at DESC LIMIT ?2)",
        params![noted.account, MOST],
    )?;
    Ok(())
}

/// `account`'s items, newest first, each with the message whose words it shows and no words
/// yet.
///
/// # Errors
///
/// When the store can't be read.
pub fn kept_for(
    connection: &Connection,
    account: &str,
    now_ms: i64,
) -> rusqlite::Result<Vec<(ActivityItem, String)>> {
    let mut statement = connection.prepare(
        "SELECT id, kind, conversation, sender, msgid, words_msgid, emoji, state, request, at, \
         session FROM activity WHERE account = ?1 AND at >= ?2 ORDER BY at DESC LIMIT ?3",
    )?;
    let rows = statement.query_map(
        params![account, now_ms - ACTIVITY_DAYS * DAY_MS, MOST],
        |row| {
            Ok((
                named(row.get(1)?),
                ActivityItem {
                    id: row.get(0)?,
                    kind: ActivityKind::Mention,
                    conversation: row.get(2)?,
                    from: row.get(3)?,
                    msgid: row.get(4)?,
                    at_ms: row.get(9)?,
                    text: String::new(),
                    emoji: row.get(6)?,
                    state: named(row.get(7)?),
                    request: row.get(8)?,
                    session: row.get(10)?,
                },
                row.get::<_, String>(5)?,
            ))
        },
    )?;
    let mut items = Vec::new();
    for row in rows {
        // A kind from a newer pusher, after a rollback, is left out.
        if let (Some(kind), item, words_msgid) = row? {
            items.push((ActivityItem { kind, ..item }, words_msgid));
        }
    }
    Ok(items)
}

/// Forgets `account`'s item `id`, as when its message is gone.
///
/// # Errors
///
/// When the store can't be written.
pub fn forget(connection: &Connection, account: &str, id: &str) -> rusqlite::Result<()> {
    connection.execute(
        "DELETE FROM activity WHERE account = ?1 AND id = ?2",
        params![account, id],
    )?;
    Ok(())
}

/// Forgets all of `account`'s Activity, as when the account is erased.
///
/// # Errors
///
/// When the store can't be written.
pub fn forget_account(connection: &Connection, account: &str) -> rusqlite::Result<()> {
    connection.execute("DELETE FROM activity WHERE account = ?1", [account])?;
    connection.execute("DELETE FROM activity_seen WHERE account = ?1", [account])?;
    Ok(())
}

/// Until when `account` has seen their Activity, in milliseconds since the Unix epoch: 0 when
/// never.
///
/// # Errors
///
/// When the store can't be read.
pub fn seen(connection: &Connection, account: &str) -> rusqlite::Result<i64> {
    use rusqlite::OptionalExtension as _;
    Ok(connection
        .query_row(
            "SELECT at FROM activity_seen WHERE account = ?1",
            [account],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or(0))
}

/// Keeps that `account` has seen their Activity up to `at_ms`, unless an app said later
/// already; says until when they have.
///
/// # Errors
///
/// When the store can't be written.
pub fn see(connection: &Connection, account: &str, at_ms: i64) -> rusqlite::Result<i64> {
    connection.execute(
        "INSERT INTO activity_seen (account, at) VALUES (?1, ?2) \
         ON CONFLICT (account) DO UPDATE SET at = max(at, excluded.at)",
        params![account, at_ms],
    )?;
    seen(connection, account)
}

/// `account`'s Activity as it's said to their apps, newest first, each item with its words
/// from the history at `history`, and until when they've seen it. An item whose message the
/// history no longer has goes.
///
/// # Errors
///
/// When the store or the history can't be read.
pub fn said(
    store: &Connection,
    history: &Path,
    account: &str,
    now_ms: i64,
) -> rusqlite::Result<(Vec<ActivityItem>, i64)> {
    let seen = seen(store, account)?;
    if !history.exists() {
        return Ok((Vec::new(), seen));
    }
    let history = crate::trim::open(history)?;
    let mut items = Vec::new();
    for (mut item, words_msgid) in kept_for(store, account, now_ms)? {
        match kept::by_msgid(&history, &words_msgid)? {
            Some(said) => {
                item.text = words(&said.text);
                // One kept before items kept their session: its own line says it. Never for
                // a reaction, whose words are the message reacted to, another's.
                if item.session.is_none() && item.kind != ActivityKind::Reaction {
                    item.session = session(&said.text);
                }
                items.push(item);
            }
            None => forget(store, account, &item.id)?,
        }
    }
    Ok((items, seen))
}

#[cfg(test)]
mod tests;
