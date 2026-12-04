//! zircd updating itself: when a `zirc` command reaches it and the last check was
//! [`update::EVERY`] ago or more, it checks for a newer release and, where zirc's installer
//! put it, installs it, then asks the daemon to restart from the new binary. A machine
//! nobody uses checks nothing. See [`zirc_core::update`].
//!
//! Driven by commands, not a timer: a timer's sleep doesn't count the hours a Mac sleeps, so
//! a laptop's zircd came round to its daily check only when restarted (3 Dec 2026).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use zirc_proto::PROGRAM;

use tokio::sync::mpsc;
use zirc_core::telemetry;
use zirc_core::update::{self, Install, State, Version};
use zirc_proto::telemetry::{Event, UpdateInstalled, UpdateOffered};

use crate::router::Call;

/// What starts a check when a command comes and one is due: nothing, for binaries the
/// installer didn't put somewhere writable, which don't update themselves.
pub struct Updater {
    install: Option<Arc<Install>>,
    path: PathBuf,
    calls: mpsc::UnboundedSender<Call>,
    /// Set while a check runs, so commands meanwhile start no second one.
    checking: Arc<AtomicBool>,
}

impl Updater {
    /// One for the binaries running now, with its state in `home`, telling `calls` when it
    /// has installed a release.
    pub fn new(home: &Path, calls: mpsc::UnboundedSender<Call>) -> Self {
        let install = std::env::current_exe()
            .map_err(|err| err.to_string())
            .and_then(|exe| Install::find(&exe).map_err(|err| err.to_string()));
        if let Err(why) = &install {
            tracing::debug!("not updating: {why}");
        }
        Self {
            install: install.ok().map(Arc::new),
            path: update::state(home),
            calls,
            checking: Arc::default(),
        }
    }

    /// A command came: checks, in `tasks`, if the last check, by this zircd or one before
    /// it, was [`update::EVERY`] ago or more.
    pub fn command_came(&self, tasks: &mut tokio::task::JoinSet<()>) {
        let Some(install) = &self.install else { return };
        let due = State::load(&self.path).checked + update::EVERY.as_secs();
        if State::checked_now().checked < due || self.checking.swap(true, Ordering::SeqCst) {
            return;
        }
        let (install, path, calls, checking) = (
            install.clone(),
            self.path.clone(),
            self.calls.clone(),
            self.checking.clone(),
        );
        tasks.spawn(async move {
            if let Some(version) = check(&install, &path).await {
                // Restarting: this zircd checks no more.
                let _ = calls.send(Call::Updated(version));
            } else {
                checking.store(false, Ordering::SeqCst);
            }
        });
    }
}

/// Checks once, saying what it found in `path`: the release it installed, if it did.
async fn check(install: &Install, path: &Path) -> Option<Version> {
    let mut state = State::checked_now();
    let installed = match install.latest().await {
        // Not worth a notice: the next check will likely get through.
        Err(err) => {
            tracing::warn!("checking for an update: {err}");
            None
        }
        Ok(latest) if latest <= Version::current() => {
            tracing::debug!("{PROGRAM} {} is up to date", Version::current());
            None
        }
        Ok(latest) => {
            tracing::info!(
                "installing {PROGRAM} {latest} in {}",
                install.dir().display()
            );
            telemetry::record(&Event::UpdateOffered(UpdateOffered {
                to: latest.to_string(),
            }));
            match install.install(latest).await {
                Ok(()) => {
                    telemetry::record(&Event::UpdateInstalled(UpdateInstalled {
                        from: Version::current().to_string(),
                        to: latest.to_string(),
                    }));
                    Some(latest)
                }
                Err(err) => {
                    tracing::warn!("couldn't install {PROGRAM} {latest}: {err}");
                    state.newer = Some(latest.to_string());
                    state.problem = Some(err.to_string());
                    None
                }
            }
        }
    };
    if let Err(err) = state.save(path) {
        tracing::warn!("saving {}: {err}", path.display());
    }
    installed
}
