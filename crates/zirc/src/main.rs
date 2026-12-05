//! The zirc CLI's entry point, and zircd's: `zirc daemon run`, or this binary run as `zircd`,
//! the name zircd's own binary had until 0.1.85 (`zircd::service::LEGACY`). See [`zirc::run`].

use std::ffi::OsString;
use std::path::Path;

use clap::{CommandFactory as _, FromArgMatches as _};
use zirc_proto::PROGRAM;

fn main() -> std::process::ExitCode {
    // This file alone is compiled with zirc's version (bazel/rust.bzl).
    let version = env!("CARGO_PKG_VERSION");
    zirc_proto::version::set(version);
    // Found now: once an update renames a new binary over this one, Linux names this
    // process's "(deleted)".
    let exe = std::env::current_exe();
    let mut args = std::env::args_os();
    let name = args.next().unwrap_or_default();
    let rest: Vec<OsString> = args.collect();
    // Run as zircd by a unit or a terminal from before 0.1.85.
    if Path::new(&name).file_name() == Some(zircd::service::LEGACY.as_ref()) {
        let matches = zircd::Cli::command()
            .version(version)
            .get_matches_from(std::iter::once(name).chain(rest.clone()));
        let cli = zircd::Cli::from_arg_matches(&matches).unwrap_or_else(|err| err.exit());
        return zircd::main(cli, exe, rest);
    }
    let matches = match zirc::session_defaults(zirc::Cli::command())
        .version(version)
        .styles(zirc::help_styles())
        .try_get_matches_from(std::iter::once(name).chain(rest.clone()))
    {
        Ok(matches) => matches,
        // --help at a terminal, its headings and commands painted as `zirc help`'s.
        Err(err) if err.kind() == clap::error::ErrorKind::DisplayHelp && zirc::paint::wanted() => {
            print!(
                "{}",
                zirc::paint::help_text(&err.render().ansi().to_string())
            );
            return std::process::ExitCode::SUCCESS;
        }
        // A mistake in the command line, its error in red at a terminal.
        Err(err) if !err.use_stderr() || !zirc_core::ansi::wanted_on_stderr() => err.exit(),
        Err(err) => {
            eprint!("{}", err.render().ansi());
            return std::process::ExitCode::from(u8::try_from(err.exit_code()).unwrap_or(2));
        }
    };
    let cli = zirc::Cli::from_arg_matches(&matches).unwrap_or_else(|err| err.exit());
    if let Some(daemon) = zirc::daemon_run(&cli) {
        return zircd::main(daemon, exe, rest);
    }
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("starting tokio's runtime")
        .block_on(async {
            zirc::telemetry::command_started(&matches).await;
            match zirc::run(cli, &mut std::io::stdout()).await {
                Ok(()) => std::process::ExitCode::SUCCESS,
                // Whatever read what it printed stopped reading, as `zirc status | head` does:
                // nothing went wrong here.
                Err(err) if zirc::stopped_reading(&err) => std::process::ExitCode::SUCCESS,
                Err(err) => {
                    eprintln!("{}", zirc::paint::error(PROGRAM, &format!("{err:#}")));
                    std::process::ExitCode::FAILURE
                }
            }
        })
}
