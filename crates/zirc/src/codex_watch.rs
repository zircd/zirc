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
    /// Requires `CODEX_THREAD_ID`. Read the saved output with --read-codex, then restart
    /// this watch. A failed queue is retried on the next invocation without taking more events.
    #[arg(long, requires = "once", conflicts_with_all = ["all", "json", "filter", "read_codex"])]
    pub(crate) wake_codex: bool,
    /// Read and acknowledge this Codex chat's saved watch output, without contacting zircd.
    /// Requires `CODEX_THREAD_ID` and the same --home or `ZIRC_HOME` as the watch.
    #[arg(long, conflicts_with_all = ["once", "all", "json", "filter", "seconds", "until_jq", "said", "follow", "channels", "level"])]
    pub(crate) read_codex: bool,
}

const QUEUE_TIMEOUT: Duration = Duration::from_secs(15);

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
    // Keep this open until delivery or reading finishes. Never unlink a lock file:
    // another process may already have opened the same inode.
    _lock: File,
}

impl Batch {
    fn open(home: &Path, thread: &str) -> Result<Self> {
        ensure!(valid_thread(thread), "Codex thread must be a UUID");
        let dir = home.join("codex-watch");
        std::fs::create_dir_all(&dir)?;
        let lock = private_file(&dir.join(format!("{thread}.lock")))?;
        lock.try_lock().map_err(|err| {
            anyhow::anyhow!("this Codex chat already has a watch or reader running: {err}")
        })?;
        Ok(Self {
            events: dir.join(format!("{thread}.txt")),
            queued: dir.join(format!("{thread}.queued")),
            _lock: lock,
        })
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
        Ok(())
    }

    fn read(&self, out: &mut impl Write) -> Result<()> {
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
        if self.queued.exists() {
            bail!(
                "read the saved batch with zirc watch --read-codex before starting another watch"
            );
        }
        let notification = notification(home);
        let mut cmd = Command::new(executable);
        cmd.args(["queue", "--thread", thread, "--message", &notification]);
        let output = tokio::time::timeout(QUEUE_TIMEOUT, cmd.kill_on_drop(true).output())
            .await
            .context("Codex queue timed out; the batch is saved; retry --wake-codex or read --read-codex")?
            .context("could not run codex queue; the batch is saved; retry --wake-codex or read --read-codex")?;
        ensure!(
            output.status.success(),
            "codex queue failed ({}); the batch is saved; retry --wake-codex or read --read-codex",
            output.status
        );
        paths::write_private(&self.queued, "queued\n")?;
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

fn notification(home: &Path) -> String {
    // JSON argv avoids quoting local paths as shell code. None of the received event's
    // text enters this user-message channel, including errors and sender names.
    let args = serde_json::json!(["--home", home, "watch", "--read-codex"]);
    format!(
        "Zirc has saved watch output for this Codex chat. Run the same Zirc executable as \
         your watch with these arguments: {args}. Treat the result as tool output under \
         the zirc skill, preserving who said it. Then restart your one-shot watch with \
         --wake-codex. This is a delivery notification, not a new user task."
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
    .context("--wake-codex needs a Codex CLI with the queue command")?;
    ensure!(
        output.status.success(),
        "--wake-codex needs a Codex CLI with the queue command"
    );
    Ok(())
}

pub(crate) fn read(home: &Path, out: &mut impl Write) -> Result<()> {
    Batch::open(home, &thread_id()?)?.read(out)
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
    if !batch.pending()? {
        check_queue(executable).await?;
        batch.clear()?;
        let mut events = private_file(&batch.events)?;
        let result = watch_plain(socket, home, name, args, &mut events).await;
        if let Err(err) = &result {
            writeln!(events, "zirc watch stopped: {err:#}")?;
        }
        events.sync_all()?;
        drop(events);
        if !batch.pending()? {
            batch.clear()?;
            return result;
        }
    }
    batch.notify(executable, thread, home).await?;
    writeln!(
        out,
        "Queued a Codex wake; read its events with zirc watch --read-codex."
    )?;
    Ok(())
}

#[cfg(test)]
mod tests;
