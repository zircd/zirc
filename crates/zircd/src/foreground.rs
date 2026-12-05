//! Running zircd in this process, as `zirc daemon run` does: logging, then [`crate::run`]
//! until SIGINT or SIGTERM, starting again from zirc's binary when it ends to restart, as
//! after an update, once every child it started has ended ([`crate::children`]).

use std::ffi::OsString;
use std::io::IsTerminal as _;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use tokio::signal::unix::{SignalKind, signal};
use tracing_subscriber::EnvFilter;

use crate::{Cli, service};

/// How long a restart waits for the runtime's tasks to stop, and then for the children they
/// started, killed as their tasks were dropped, to end.
const WINDING_DOWN: Duration = Duration::from_secs(5);

/// Runs zircd as `cli` says until it's stopped, in a terminal or under a service manager.
/// `exe` is this process's binary and `args` what it was run with after its name, both found
/// as it started: once an update renames a new binary over it, Linux names this process's
/// `(deleted)`. A restart runs `exe` with `args` again ([`again`]).
///
/// # Panics
///
/// When tokio's runtime can't start.
#[must_use]
pub fn main(cli: Cli, exe: std::io::Result<PathBuf>, args: Vec<OsString>) -> ExitCode {
    // Dead children a zircd that started this one by exec left unreaped, as one without
    // zircd::children did: nothing else of this process waits for a child yet.
    let _ = crate::children::reap(Duration::ZERO);
    let filter = match EnvFilter::try_new(&cli.log) {
        Ok(filter) => filter,
        Err(err) => {
            eprintln!("zircd: --log {}: {err}", cli.log);
            return ExitCode::FAILURE;
        }
    };
    let home = cli.home.unwrap_or_else(zirc_core::paths::home);
    // In a terminal, the terminal shows only what zircd does, a line each
    // (zircd's `activity`), and its log goes to the file it goes to under launchd.
    if std::io::stderr().is_terminal() {
        let log = match crate::log::open(&home) {
            Ok(log) => log,
            Err(err) => {
                eprintln!("zircd: opening its log in {}: {err}", home.display());
                return ExitCode::FAILURE;
            }
        };
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_ansi(false)
            .with_writer(std::sync::Mutex::new(log))
            .init();
        println!(
            "{}",
            banner(
                zirc_proto::version::get(),
                &zirc_core::paths::log(&home).display().to_string(),
                zirc_core::ansi::wanted()
            )
        );
    } else {
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_ansi(false)
            .init();
    }
    if let Err(err) = service::migrate(&home) {
        tracing::warn!("rewriting the unit that runs zircd: {err:#}");
    }
    if let Ok(exe) = &exe {
        service::retire(&home, exe);
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("starting tokio's runtime");
    let ended = runtime.block_on(crate::run(home, stopped()));
    // Its tasks dropped, and with them the children they ran, killed (`kill_on_drop`).
    runtime.shutdown_timeout(WINDING_DOWN);
    match ended {
        Ok(crate::Ended::Stopped) => ExitCode::SUCCESS,
        Ok(crate::Ended::Restart) => {
            // Reaped now: once this process is another binary, nothing would.
            let reaped = crate::children::reap(WINDING_DOWN);
            tracing::info!(reaped, "starting again");
            // The same process, so launchd, systemd or whoever started it keeps it.
            let err = match exe {
                Ok(exe) => {
                    let (program, args) = again(&exe, args);
                    std::process::Command::new(program).args(args).exec()
                }
                Err(err) => err,
            };
            eprintln!("zircd: starting again: {err}");
            ExitCode::FAILURE
        }
        Err(err) => {
            eprintln!("zircd: {err:#}");
            ExitCode::FAILURE
        }
    }
}

/// What zircd says first in a terminal: what it is, and where the rest goes.
fn banner(version: &str, log: &str, paint: bool) -> String {
    use zirc_core::ansi::{Style, styled};
    if !paint {
        return format!(
            "zircd {version}: a line here for each thing it does; its log is {log}. Ctrl-C stops it."
        );
    }
    format!(
        "{} {}: a line here for each thing it does; its log is {}. {} stops it.",
        styled(Style::Strong, "zircd"),
        styled(Style::Quiet, version),
        styled(Style::Code, log),
        styled(Style::Strong, "Ctrl-C"),
    )
}

/// What a restart runs: `exe` with `args` again; but when it was started as `zircd`
/// ([`service::LEGACY`]), which an update may remove, the zirc binary beside it with `daemon
/// run` first.
fn again(exe: &Path, args: Vec<OsString>) -> (PathBuf, Vec<OsString>) {
    let zirc = exe.with_file_name(zirc_proto::PROGRAM);
    if exe.file_name() == Some(std::ffi::OsStr::new(service::LEGACY)) && zirc.is_file() {
        let run = service::RUN.iter().map(OsString::from);
        (zirc, run.chain(args).collect())
    } else {
        (exe.to_owned(), args)
    }
}

async fn stopped() {
    let mut terminate = signal(SignalKind::terminate()).expect("listening for SIGTERM");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = terminate.recv() => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_it_is_in_the_same_words_painted_or_not() {
        let plain = banner("0.1.85", "~/.zirc/zircd.log", false);
        assert_eq!(
            plain,
            "zircd 0.1.85: a line here for each thing it does; its log is ~/.zirc/zircd.log. \
             Ctrl-C stops it."
        );
        assert_eq!(
            zirc_core::ansi::plain(&banner("0.1.85", "~/.zirc/zircd.log", true)),
            plain
        );
    }

    #[test]
    fn starts_again_as_zirc_daemon_run_when_started_as_zircd() {
        let dir = tempfile::tempdir().unwrap();
        let zircd = dir.path().join("zircd");
        let args = vec![OsString::from("--home"), OsString::from("/h")];
        // No zirc beside it, as in a build of its own: itself again.
        assert_eq!(again(&zircd, args.clone()), (zircd.clone(), args.clone()));
        std::fs::write(dir.path().join("zirc"), "").unwrap();
        assert_eq!(
            again(&zircd, args.clone()),
            (
                dir.path().join("zirc"),
                ["daemon", "run", "--home", "/h"]
                    .map(OsString::from)
                    .to_vec()
            )
        );
        // zirc daemon run: itself, with the same arguments.
        let zirc = dir.path().join("zirc");
        let run = ["daemon", "run"].map(OsString::from).to_vec();
        assert_eq!(again(&zirc, run.clone()), (zirc, run));
    }
}
