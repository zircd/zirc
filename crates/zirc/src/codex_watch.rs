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

use anyhow::{Context as _, Result, ensure};
use tokio::process::Command;
use zirc_core::paths;

use crate::watch::{WatchArgs, watch_plain};

/// Codex delivery and reading are mutually exclusive modes of the existing watch.
#[derive(Debug, clap::Args)]
pub(crate) struct CodexArgs {
    /// Wake the current Codex chat when a one-shot batch is saved, using `codex queue`.
    /// Requires `CODEX_THREAD_ID`. Read pending output with --read-codex, then restart
    /// this watch. A failed queue is retried on the next invocation without taking more events.
    #[arg(long, requires = "once", conflicts_with_all = ["all", "json", "filter", "read_codex"])]
    pub(crate) wake_codex: bool,
    /// Read and acknowledge this Codex chat's saved watch output, without contacting zircd.
    /// Requires `CODEX_THREAD_ID` and the same --home or `ZIRC_HOME` as the watch.
    #[arg(long, conflicts_with_all = ["once", "all", "json", "filter", "seconds", "until_jq", "said", "follow", "channels", "level"])]
    pub(crate) read_codex: bool,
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

/// Hold this through publication and queue completion. No newer output can be published
/// until this producer exits, so delivery needs no batch identity or persistent counter.
struct Producer<'a> {
    batch: &'a Batch,
    _lock: BatchLock,
}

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

    fn producer(&self) -> Result<Option<Producer<'_>>> {
        let file = private_file(&self.events.with_extension("lock"))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Producer {
                batch: self,
                _lock: BatchLock(file),
            })),
            Err(std::fs::TryLockError::WouldBlock) => Ok(None),
            Err(std::fs::TryLockError::Error(err)) => Err(err.into()),
        }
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
        remove_if_present(&self.events.with_extension("summary"))?;
        Ok(())
    }

    fn read(&self, out: &mut impl Write) -> Result<()> {
        let _state = self.lock()?;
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
}

impl Producer<'_> {
    /// Publish only finished output. Recover output left by an interrupted producer too.
    fn publish(&self) -> Result<()> {
        let batch = self.batch;
        let _state = batch.lock()?;
        let writing = batch.events.with_extension("writing");
        if !batch.pending()? && writing.exists() {
            std::fs::rename(writing, &batch.events)?;
        }
        Ok(())
    }

    async fn notify(&self, executable: &Path, thread: &str, home: &Path) -> Result<()> {
        let batch = self.batch;
        let summary = {
            let _state = batch.lock()?;
            if !batch.pending()? || batch.queued.exists() {
                return Ok(());
            }
            std::fs::read_to_string(batch.events.with_extension("summary"))
                .unwrap_or_else(|_| "Update".into())
        };
        let notification = notification(home, &summary);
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
        let _state = batch.lock()?;
        // A reader may already have acknowledged this output. Our producer lock prevents
        // any newer output until we exit; only an unread batch needs a delivery marker.
        if batch.pending()? {
            paths::write_private(&batch.queued, "queued\n")?;
        }
        Ok(())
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

fn notification(home: &Path, summary: &str) -> String {
    // Encode the path as data, never shell code or received event text.
    let home = serde_json::json!(home);
    format!(
        "Zirc: {summary} · Home: {home} · Read and rearm via the Zirc skill, then act on what woke you as the skill and the hint under its line say: work for a desk you sit at is yours to do now, as its brief says, through to its end, not to summarise. Then tell the user briefly what woke you, who said it and what you did. If no output was saved, say so."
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

pub(crate) fn read(home: &Path, out: &mut impl Write) -> Result<()> {
    Batch::open(home, &thread_id()?)?.read(out)
}

pub(crate) async fn watch(
    socket: &Path,
    home: &Path,
    tool: Option<&str>,
    args: WatchArgs,
    out: &mut impl Write,
) -> Result<()> {
    let thread = thread_id()?;
    let executable = std::env::var_os("CODEX_APP_RUNTIME_CLI_PATH")
        .map_or_else(|| PathBuf::from("codex"), PathBuf::from);
    watch_for(socket, home, tool, args, out, &thread, &executable).await
}

async fn watch_for(
    socket: &Path,
    home: &Path,
    tool: Option<&str>,
    args: WatchArgs,
    out: &mut impl Write,
    thread: &str,
    executable: &Path,
) -> Result<()> {
    let batch = Batch::open(home, thread)?;
    let Some(producer) = producer(&batch).await? else {
        writeln!(out, "This Codex chat already has a watch waiting.")?;
        return Ok(());
    };
    producer.publish()?;
    if !batch.pending()? {
        check_queue(executable).await?;
        let mut events = {
            let _state = batch.lock()?;
            batch.clear()?;
            let events = private_file(&batch.events.with_extension("writing"))?;
            events.set_len(0)?;
            events
        };
        let result = watch_plain(socket, home, tool, args, &mut events).await;
        if let Err(err) = &result {
            writeln!(events, "zirc watch stopped: {err:#}")?;
        }
        {
            let _state = batch.lock()?;
            let summary = result.as_ref().map_or_else(
                |_| "Watch stopped".to_owned(),
                crate::wake_summary::Summary::text,
            );
            paths::write_private(&batch.events.with_extension("summary"), &summary)?;
        }
        events.sync_all()?;
        drop(events);
        producer.publish()?;
        if !batch.pending()? {
            let _state = batch.lock()?;
            batch.clear()?;
            return result.map(|_| ());
        }
    }
    producer.notify(executable, thread, home).await?;
    writeln!(
        out,
        "Notification queued; wait for delivery before reading."
    )?;
    Ok(())
}

async fn producer(batch: &Batch) -> Result<Option<Producer<'_>>> {
    // .writing exists only while collecting events; publish removes it under the same
    // state lock. Keep that watch, but wait for a producer still finishing delivery:
    // it will exit without listening again, so calling it an active watch loses wakes.
    let deadline = tokio::time::Instant::now() + QUEUE_TIMEOUT + Duration::from_secs(1);
    loop {
        {
            let _state = batch.lock()?;
            if let Some(file) = batch.producer()? {
                return Ok(Some(file));
            }
            if batch.events.with_extension("writing").try_exists()? {
                return Ok(None);
            }
            ensure!(
                tokio::time::Instant::now() < deadline,
                "this Codex chat's previous watch is still finishing delivery; retry --wake-codex"
            );
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[cfg(test)]
mod tests;
