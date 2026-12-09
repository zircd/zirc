//! Desk state and work commit together. JSON is an import source, never the work store.
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub(super) enum Error {
    #[error(transparent)]
    Sql(#[from] rusqlite::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("invalid stored status: {0}")]
    Status(String),
}
type Result<T> = std::result::Result<T, Error>;
use rusqlite::{Connection, OptionalExtension, params};

use super::{Kept, work::Item};

fn open(history: &Path) -> Result<Connection> {
    let connection = Connection::open(history.with_file_name("zirc-desks.db"))?;
    connection.busy_timeout(std::time::Duration::from_secs(5))?;
    connection.execute_batch(
        "PRAGMA journal_mode=WAL;
         PRAGMA synchronous=FULL;
         CREATE TABLE IF NOT EXISTS desk_state (id INTEGER PRIMARY KEY CHECK(id = 1), data TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS desk_work (
             id TEXT PRIMARY KEY,
             status TEXT NOT NULL CHECK(status IN ('open','working','waiting','done')),
             desk TEXT,
             pending TEXT NOT NULL,
             holder TEXT,
             said TEXT
         );
         CREATE INDEX IF NOT EXISTS desk_work_status ON desk_work(status, desk);",
    )?;
    Ok(connection)
}

pub(super) fn load(history: &Path) -> Result<Kept> {
    let mut connection = open(history)?;
    let transaction = connection.transaction()?;
    let data: Option<String> = transaction
        .query_row("SELECT data FROM desk_state WHERE id = 1", [], |row| {
            row.get(0)
        })
        .optional()?;
    let Some(data) = data else {
        // Import once. Once desk_state exists, an old JSON file cannot resurrect work.
        let legacy = match std::fs::read(super::path(history)) {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Kept::default(),
            Err(error) => return Err(error.into()),
        };
        save_in(&transaction, &legacy)?;
        transaction.commit()?;
        return Ok(legacy);
    };
    let mut kept: Kept = serde_json::from_str(&data)?;
    let mut statement =
        transaction.prepare("SELECT id, status, desk, pending, holder, said FROM desk_work")?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Option<String>>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, Option<String>>(4)?,
            row.get::<_, Option<String>>(5)?,
        ))
    })?;
    for row in rows {
        let (id, status, desk, pending, holder, said) = row?;
        kept.work.insert(
            id,
            Item {
                status: status.parse().map_err(Error::Status)?,
                desk,
                pending: serde_json::from_str(&pending)?,
                holder: holder
                    .map(|value| serde_json::from_str(&value))
                    .transpose()?,
                said,
            },
        );
    }
    Ok(kept)
}

pub(super) fn save(history: &Path, kept: &Kept) -> Result<()> {
    let mut connection = open(history)?;
    let transaction = connection.transaction()?;
    save_in(&transaction, kept)?;
    transaction.commit()?;
    Ok(())
}

fn save_in(connection: &Connection, kept: &Kept) -> Result<()> {
    connection.execute(
        "INSERT INTO desk_state VALUES (1, ?1) ON CONFLICT(id) DO UPDATE SET data=excluded.data",
        [serde_json::to_string(kept)?],
    )?;
    let old_ids = connection
        .prepare("SELECT id FROM desk_work")?
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for id in old_ids {
        if !kept.work.contains_key(&id) {
            connection.execute("DELETE FROM desk_work WHERE id = ?1", [id])?;
        }
    }
    let mut insert = connection.prepare("INSERT INTO desk_work (id, status, desk, pending, holder, said) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
        ON CONFLICT(id) DO UPDATE SET status=excluded.status, desk=excluded.desk,
        pending=excluded.pending, holder=excluded.holder, said=excluded.said
        WHERE status IS NOT excluded.status OR desk IS NOT excluded.desk
        OR pending IS NOT excluded.pending OR holder IS NOT excluded.holder OR said IS NOT excluded.said")?;
    for (id, item) in &kept.work {
        let status = serde_json::to_value(item.status)?;
        insert.execute(params![
            id,
            status.as_str(),
            item.desk,
            serde_json::to_string(&item.pending)?,
            item.holder
                .as_ref()
                .map(serde_json::to_string)
                .transpose()?,
            item.said
        ])?;
    }
    Ok(())
}
