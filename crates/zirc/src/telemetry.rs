//! What the CLI tells analytics: each command's name and who ran it, counted in the day's
//! tally and never sent one by one. See [`zirc_core::telemetry`].

use std::io::IsTerminal as _;
use std::time::Duration;

use clap::ArgMatches;
use zirc_core::telemetry::Telemetry;
use zirc_proto::telemetry::{CALLER_ENV, Caller, Client};

/// How long a command may take to send a day's count itself, when zircd isn't there to.
const SEND_WITHIN: Duration = Duration::from_secs(2);

/// The command `matches` ran, by name only, such as `repo add`, and whether it ran with
/// `--session`, as an agent's commands do.
#[must_use]
pub fn command(matches: &ArgMatches) -> (String, bool) {
    let mut names = Vec::new();
    let mut deepest = matches;
    while let Some((name, sub)) = deepest.subcommand() {
        names.push(name);
        deepest = sub;
    }
    let name = names.join(" ");
    let name = crate::RENAMED
        .iter()
        .find(|(old, _)| *old == name)
        .map_or(name, |(_, new)| (*new).to_owned());
    (name, matches!(deepest.try_get_raw("session"), Ok(Some(_))))
}

/// Counts the command `matches` ran, and, at a terminal, says once that analytics is on.
/// The first command after a day with commands queues that day's count, which zircd sends;
/// when zircd isn't running, the command sends it itself, giving up after [`SEND_WITHIN`].
pub async fn command_started(matches: &ArgMatches) {
    let home = zirc_core::paths::home();
    let telemetry = Telemetry::load(&home, Client::Cli);
    let interactive = std::io::stdout().is_terminal() && std::io::stderr().is_terminal();
    telemetry.notice(interactive, &mut std::io::stderr());
    let (command, session) = self::command(matches);
    // Someone is there when the command can ask them or tell them something.
    let terminal = std::io::stdin().is_terminal() || std::io::stderr().is_terminal();
    let caller = Caller::of(std::env::var(CALLER_ENV).ok().as_deref(), session, terminal);
    if telemetry.count(&command, caller)
        && tokio::net::UnixStream::connect(zirc_core::paths::socket(&home))
            .await
            .is_err()
        && let Some(http) = zirc_core::telemetry::http()
    {
        let _ = tokio::time::timeout(SEND_WITHIN, telemetry.send(&http)).await;
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory as _;

    use super::*;

    fn run(args: &[&str]) -> (String, bool) {
        let matches = crate::Cli::command()
            .try_get_matches_from(std::iter::once("zirc").chain(args.iter().copied()))
            .unwrap();
        command(&matches)
    }

    #[test]
    fn names_the_command_without_its_arguments() {
        let (command, session) = run(&["post", "--session", "cc-1", "taking: the secret plan"]);
        assert_eq!(command, "post");
        assert!(session);
        let (command, session) = run(&["repo", "add", "/Users/ada/secret-repo"]);
        assert_eq!(command, "repo add");
        assert!(!session);
        assert_eq!(run(&["who"]).0, "who");
    }

    #[test]
    fn a_command_run_by_its_old_name_is_counted_under_its_new_one() {
        assert_eq!(run(&["coworkers"]).0, "desks");
        assert_eq!(run(&["agents"]).0, "desks");
        assert_eq!(run(&["desks"]).0, "desks");
        assert_eq!(run(&["agents", "queries", "mine"]).0, "queries");
        assert_eq!(run(&["queries"]).0, "queries");
    }
}
