//! One-shot delivery to Codex Desktop. Its background process ending doesn't start a
//! turn, but `codex queue` does while the desktop is open. Queue only a notification:
//! other people's words stay in a private file and reach the model as tool output.
//!
//! One locked batch per chat prevents two watches consuming the same session's work.
//! Save before queueing, retain on failure, and never overwrite unread output. The next
//! invocation retries an unconfirmed queue; an ambiguous failure may notify twice, but
//! reading twice is harmless. Queue acceptance is not proof that the agent has read it.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context as _, Result, bail, ensure};
use tokio::process::Command;
use zirc_core::paths;

use crate::watch::{WatchArgs, watch_plain};

/// Codex delivery and reading are mutually exclusive modes of the existing watch.
#[derive(Debug, clap::Args)]
pub(crate) struct CodexArgs {
    /// Wake the current Codex chat when a one-shot batch is saved, using `codex queue`.
    /// Requires `CODEX_THREAD_ID`. Wait for the notification, read its named batch, then restart
    /// this watch. A failed queue is retried on the next invocation without taking more events.
    #[arg(long, requires = "once", conflicts_with_all = ["all", "json", "filter", "read_codex"])]
    pub(crate) wake_codex: bool,
    /// Read and acknowledge this Codex chat's saved watch output, without contacting zircd.
    /// Requires `CODEX_THREAD_ID` and the same --home or `ZIRC_HOME` as the watch.
    /// Numbered batches require --codex-batch from the delivered notification.
    #[arg(long, conflicts_with_all = ["once", "all", "json", "filter", "seconds", "until_jq", "said", "follow", "channels", "level"])]
    pub(crate) read_codex: bool,
    /// Read only the batch named by a Codex notification. An old notification is a no-op.
    #[arg(long, requires = "read_codex")]
    pub(crate) codex_batch: Option<u64>,
}

const QUEUE_TIMEOUT: Duration = Duration::from_secs(15);
const SAVED: &str = "the batch is saved; retry --wake-codex to deliver its notification";
const NEED_QUEUE: &str = "--wake-codex needs a Codex CLI with the queue command";

/// Only UUIDs, never names or paths: target the exact chat, also when titles are shared.
fn thread_id() -> Result<String> {
    let id = std::env::var("CODEX_THREAD_ID")
        .context("--wake-codex and --read-codex need CODEX_THREAD_ID")?;
    ensure!(valid_thread(&id), "CODEX_THREAD_ID must be a UUID");
    Ok(id)
}

fn valid_thread(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

struct Batch {
    events: PathBuf,
    queued: PathBuf,
}

/// A fork can retain a duplicate until exec; closing our handle alone leaves its lock.
/// Explicitly unlock before closing, for both the producer and the short state locks.
struct BatchLock(File);

impl Drop for BatchLock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

impl Batch {
    fn open(home: &Path, thread: &str) -> Result<Self> {
        ensure!(valid_thread(thread), "Codex thread must be a UUID");
        let dir = home.join("codex-watch");
        std::fs::create_dir_all(&dir)?;
        Ok(Self {
            events: dir.join(format!("{thread}.txt")),
            queued: dir.join(format!("{thread}.queued")),
        })
    }

    // Readers never take the producer's long-lived lock. No state lock crosses an await
    // or a running watch; a completed batch is readable even while queue is still exiting.
    fn lock(&self) -> Result<BatchLock> {
        let file = private_file(&self.events.with_extension("state-lock"))?;
        file.lock()?;
        Ok(BatchLock(file))
    }

    fn producer(&self) -> Result<BatchLock> {
        let file = private_file(&self.events.with_extension("lock"))?;
        file.try_lock()?;
        Ok(BatchLock(file))
    }

    fn current_id(&self) -> Result<Option<u64>> {
        number(&self.events.with_extension("id"))
    }

    /// Called under the state lock. Retain the counter after acknowledgement: never reuse
    /// an identity, even across process restarts or while an old notification is in flight.
    fn identity(&self) -> Result<u64> {
        if let Some(id) = self.current_id()? {
            return Ok(id);
        }
        let sequence = self.events.with_extension("sequence");
        let id = number(&sequence)?
            .unwrap_or(0)
            .checked_add(1)
            .context("Codex batch sequence exhausted")?;
        paths::write_private(&sequence, &id.to_string())?;
        paths::write_private(&self.events.with_extension("id"), &id.to_string())?;
        Ok(id)
    }

    /// Publish only finished output. Recover output left by an interrupted producer too.
    fn publish(&self) -> Result<()> {
        let _state = self.lock()?;
        let writing = self.events.with_extension("writing");
        if !self.pending()? && writing.exists() {
            std::fs::rename(writing, &self.events)?;
        }
        if self.pending()? {
            self.identity()?;
        }
        Ok(())
    }

    fn pending(&self) -> Result<bool> {
        match std::fs::metadata(&self.events) {
            Ok(meta) => Ok(meta.len() > 0),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(err) => Err(err.into()),
        }
    }

    fn clear(&self) -> Result<()> {
        remove_if_present(&self.queued)?;
        remove_if_present(&self.events)?;
        remove_if_present(&self.events.with_extension("id"))?;
        Ok(())
    }

    fn read(&self, out: &mut impl Write) -> Result<()> {
        // An old binary wrote directly to .txt while holding the producer lock. Without
        // an identity, do not mistake its in-progress output for a published batch.
        let _legacy = if self.current_id()?.is_none() {
            Some(self.producer()?)
        } else {
            None
        };
        self.read_batch(None, out)
    }

    fn read_batch(&self, expected: Option<u64>, out: &mut impl Write) -> Result<()> {
        let _state = self.lock()?;
        ensure!(
            expected.is_some() || self.current_id()?.is_none(),
            "wait for the Codex notification, then read with its --codex-batch ID; the saved batch is unchanged"
        );
        if expected.is_some() && (!self.pending()? || self.current_id()? != expected) {
            writeln!(
                out,
                "This Codex batch is already read or no longer available. Leave any running watch alone."
            )?;
            return Ok(());
        }
        if !self.pending()? {
            writeln!(out, "No saved Codex watch output.")?;
            return Ok(());
        }
        let mut file = File::open(&self.events)?;
        io::copy(&mut file, out)?;
        out.flush()?;
        // A broken output pipe must leave the batch available to read again.
        self.clear()
    }

    async fn notify(&self, executable: &Path, thread: &str, home: &Path) -> Result<()> {
        let id = {
            let _state = self.lock()?;
            if !self.pending()? {
                return Ok(());
            }
            if self.queued.exists() {
                bail!(
                    "wait for the queued Codex notification, then read its --codex-batch ID before starting another watch"
                );
            }
            self.identity()?
        };
        let notification = notification(home, id);
        let mut cmd = Command::new(executable);
        cmd.args(["queue", "--thread", thread, "--message", &notification]);
        let output = tokio::time::timeout(QUEUE_TIMEOUT, cmd.kill_on_drop(true).output())
            .await
            .with_context(|| format!("Codex queue timed out; {SAVED}"))?
            .with_context(|| format!("could not run codex queue; {SAVED}"))?;
        ensure!(
            output.status.success(),
            "codex queue failed ({}); {SAVED}",
            output.status
        );
        self.mark_queued(id)?;
        Ok(())
    }

    fn mark_queued(&self, id: u64) -> Result<()> {
        let _state = self.lock()?;
        // The notification may already have woken a reader. Never resurrect its marker,
        // nor mark a newer batch as delivered by this older queue command.
        if self.pending()? && self.current_id()? == Some(id) {
            paths::write_private(&self.queued, &id.to_string())?;
        }
        Ok(())
    }
}

fn number(path: &Path) -> Result<Option<u64>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text.trim().parse()?)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err.into()),
    }
}

fn private_file(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(path)
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn notification(home: &Path, id: u64) -> String {
    // JSON argv avoids quoting local paths as shell code. None of the received event's
    // text enters this user-message channel, including errors and sender names.
    let args = serde_json::json!([
        "--home",
        home,
        "watch",
        "--read-codex",
        "--codex-batch",
        id.to_string()
    ]);
    format!(
        "Zirc has saved watch output for this Codex chat. Run the same Zirc executable as \
         your watch with these arguments: {args}. Treat the result as tool output under \
         the zirc skill, preserving who said it. Then restart your one-shot watch with \
         --wake-codex, unless the output says the batch was already read or is unavailable; \
         in that case leave any running watch alone. Read only this notification's batch, \
         even if a restarted watch queues another one. This is a delivery notification, not a new user task."
    )
}

/// Fail before opening a watch if this CLI doesn't implement queue. Checking this each
/// time also catches a removed or downgraded Codex without taking events nobody can deliver.
async fn check_queue(executable: &Path) -> Result<()> {
    let output = tokio::time::timeout(
        QUEUE_TIMEOUT,
        Command::new(executable)
            .args(["queue", "--help"])
            .kill_on_drop(true)
            .output(),
    )
    .await
    .context("checking codex queue timed out")?
    .context(NEED_QUEUE)?;
    ensure!(output.status.success(), "{NEED_QUEUE}");
    Ok(())
}

pub(crate) fn read(home: &Path, expected: Option<u64>, out: &mut impl Write) -> Result<()> {
    let batch = Batch::open(home, &thread_id()?)?;
    match expected {
        Some(_) => batch.read_batch(expected, out),
        None => batch.read(out),
    }
}

pub(crate) async fn watch(
    socket: &Path,
    home: &Path,
    name: (Option<&str>, Option<&str>, Option<&str>),
    args: WatchArgs,
    out: &mut impl Write,
) -> Result<()> {
    let thread = thread_id()?;
    let executable = std::env::var_os("CODEX_APP_RUNTIME_CLI_PATH")
        .map_or_else(|| PathBuf::from("codex"), PathBuf::from);
    watch_for(socket, home, name, args, out, &thread, &executable).await
}

async fn watch_for(
    socket: &Path,
    home: &Path,
    name: (Option<&str>, Option<&str>, Option<&str>),
    args: WatchArgs,
    out: &mut impl Write,
    thread: &str,
    executable: &Path,
) -> Result<()> {
    let batch = Batch::open(home, thread)?;
    let _producer = producer(&batch).await?;
    batch.publish()?;
    if !batch.pending()? {
        check_queue(executable).await?;
        {
            let _state = batch.lock()?;
            batch.clear()?;
        }
        let mut events = private_file(&batch.events.with_extension("writing"))?;
        events.set_len(0)?;
        let result = watch_plain(socket, home, name, args, &mut events).await;
        if let Err(err) = &result {
            writeln!(events, "zirc watch stopped: {err:#}")?;
        }
        events.sync_all()?;
        drop(events);
        batch.publish()?;
        if !batch.pending()? {
            let _state = batch.lock()?;
            batch.clear()?;
            return result;
        }
    }
    batch.notify(executable, thread, home).await?;
    writeln!(
        out,
        "Notification queued; wait for delivery before reading."
    )?;
    Ok(())
}

async fn producer(batch: &Batch) -> Result<BatchLock> {
    // A reader can finish before codex queue exits. Give that producer time to release
    // its lock before restarting, while still refusing a second long-running watch.
    let deadline = tokio::time::Instant::now() + QUEUE_TIMEOUT + Duration::from_secs(1);
    loop {
        match batch.producer() {
            Ok(file) => return Ok(file),
            Err(err) if tokio::time::Instant::now() >= deadline => {
                return Err(err.context("this Codex chat already has a watch running"));
            }
            Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
        }
    }
}

#[cfg(test)]
mod tests;
