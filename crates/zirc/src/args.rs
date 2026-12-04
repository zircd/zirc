//! Arguments several commands take: an office, a moment, where a post goes, its words.

use std::path::PathBuf;

use anyhow::{Context as _, Result, bail};
use clap::Args;
use zirc_core::ipc::Target;
use zirc_proto::PROGRAM;

use crate::catchup;

/// Which office a command is for, on a machine signed in to several. Hidden from `--help`,
/// as every `--office <name>` is: someone in one office sees no change.
#[derive(Debug, Default, Args)]
pub(crate) struct OrgArg {
    /// The office, on a machine signed in to several. Defaults to the one the watched
    /// repository this is run in belongs to.
    #[arg(long = "office", value_name = "NAME", hide = true)]
    pub(crate) name: Option<String>,
}

/// The moment `text`, given as `flag`, names ([`zirc_core::time::moment`]); a bare number is
/// minutes ago, as zirc has always taken it.
pub(crate) fn moment_arg(text: &str, flag: &str) -> Result<u64> {
    let minutes;
    let text = if !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()) {
        minutes = format!("{text}m");
        &minutes
    } else {
        text
    };
    zirc_core::time::moment(text, catchup::now()).with_context(|| {
        format!(
            "{flag} {text:?} isn't a time such as 30m, 2h, 3d, 2w, 2026-11-05 or \
             2026-11-05T08:00:00Z"
        )
    })
}

/// How long `text` says, in seconds, for a flag such as `--for` ([`zirc_core::time::duration`]):
/// `90s`, `20m`, `2h`, `3d` or `2w`; a bare number is minutes, as zirc has always taken it.
pub(crate) fn duration_arg(text: &str) -> Result<u64, String> {
    let minutes;
    let said = if !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()) {
        minutes = format!("{text}m");
        &minutes
    } else {
        text
    };
    zirc_core::time::duration(said)
        .ok_or_else(|| format!("{text}: say how long, such as 90s, 20m, 2h, 3d or 2w"))
}

/// Where a post goes, other than `#agents`.
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub(crate) enum Scope {
    /// The office's room, #general.
    Office,
}

/// Which room a post or event goes to: the office's `#agents`, unless one of these
/// says otherwise.
#[derive(Debug, Args)]
pub(crate) struct Destination {
    /// The repository it's about. Defaults to the current directory.
    #[arg(long)]
    repo: Option<PathBuf>,
    /// Post to the office's room (#general) rather than #agents.
    #[arg(long, value_enum, conflicts_with = "topic")]
    to: Option<Scope>,
    /// Post to a topic you've joined, the office's #<topic>.
    #[arg(long)]
    topic: Option<String>,
}

impl Destination {
    /// The repository, and which room.
    pub(crate) fn target(self) -> (Option<PathBuf>, Target) {
        let target = match (self.to, self.topic) {
            (_, Some(name)) => Target::Topic { name },
            (Some(Scope::Office), None) => Target::Org,
            (None, None) => Target::Agents,
        };
        (self.repo, target)
    }
}

/// What `text`, a command's words, says: them, a space apart, or read from stdin for `-`,
/// line breaks and all.
pub(crate) fn words(text: &[String]) -> Result<String> {
    if let [dash] = text
        && dash == "-"
    {
        let mut read = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut read)
            .context("couldn't read what to say from stdin")?;
        let read = read.trim_end();
        if read.trim().is_empty() {
            bail!("nothing to say on stdin");
        }
        return Ok(read.to_owned());
    }
    Ok(text.join(" "))
}

/// `--app`'s name as apps show it, or why it can't be one.
pub(crate) fn app_named(app: Option<String>) -> Result<Option<String>> {
    app.map(|name| {
        zirc_proto::app_label(&name).with_context(|| {
            format!("--app {name}: say it with letters, digits or -, such as ci or deploy")
        })
    })
    .transpose()
}

/// The session whose watch `command` wakes, as said. With none it's an error that says how
/// to say one: such a command once went by the user's name, registered what no watch would
/// ever hear, and said it had worked.
pub(crate) fn session_watched(session: Option<String>, command: &str) -> Result<String> {
    session
        .filter(|session| !session.is_empty())
        .with_context(|| {
            format!(
                "{PROGRAM} {command} wakes a session's watch, so it needs to know whose: add \
             --session <id>, the one your `{PROGRAM} watch --session` runs as, or set \
             ZIRC_SESSION"
            )
        })
}

/// `session`, or else the user's name, or `zirc` when the machine says neither.
pub(crate) fn session_or_user(session: Option<String>) -> String {
    session
        .or_else(|| std::env::var("USER").ok())
        .unwrap_or_else(|| "zirc".to_owned())
}

/// A variable of this process's environment, as zirc-proto's readers of it take one.
pub(crate) fn env(key: &str) -> Option<String> {
    std::env::var(key).ok()
}

/// `command` with every --session that `$ZIRC_SESSION` sets defaulting, past it, to the
/// session made from the agent tool's own id for the one zirc runs in
/// ([`zirc_proto::session_from_env`]), so a session in Claude Code or Codex needn't say it
/// (the user's choice, 4 Dec 2026). As it was in a tool that gives none.
#[must_use]
pub fn session_defaults(command: clap::Command) -> clap::Command {
    match zirc_proto::session_from_env(env) {
        // Once a run: clap takes a default only as long as the program.
        Some(session) => with_session(command, Box::leak(session.into_boxed_str())),
        None => command,
    }
}

/// [`session_defaults`], with the tool's `session`.
fn with_session(command: clap::Command, session: &'static str) -> clap::Command {
    command
        .mut_args(|arg| {
            if arg.get_id() == "session"
                && arg.get_env() == Some(std::ffi::OsStr::new("ZIRC_SESSION"))
            {
                arg.default_value(session)
            } else {
                arg
            }
        })
        .mut_subcommands(|sub| with_session(sub, session))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_in_a_tool_goes_by_the_tools_id_unless_it_says_its_own() {
        use clap::{CommandFactory as _, FromArgMatches as _};
        let parse = |line: &[&str]| {
            let matches = with_session(crate::Cli::command(), "cc-e007b5")
                .try_get_matches_from(line)
                .unwrap();
            let crate::Cli { command, .. } = crate::Cli::from_arg_matches(&matches).unwrap();
            match command {
                crate::Command::Post(post) => post.session,
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(parse(&["zirc", "post", "hi"]).as_deref(), Some("cc-e007b5"));
        assert_eq!(
            parse(&["zirc", "post", "--session", "cc-1", "hi"]).as_deref(),
            Some("cc-1")
        );
    }

    #[test]
    fn reads_moments_and_bare_minutes() {
        // The moment is counted back from a clock read after this one, so it's at most
        // that long ago, and less by any second that ticks between the two.
        let now = crate::catchup::now();
        let ago = |text: &str| now - super::moment_arg(text, "--since").unwrap();
        assert!((1795..=1800).contains(&ago("30m")));
        assert!(
            (1795..=1800).contains(&ago("30")),
            "a bare number is minutes"
        );
        assert!((7195..=7200).contains(&ago("2h")));
        assert_eq!(
            super::moment_arg("2026-11-05T08:00:00Z", "--until").unwrap(),
            zirc_core::time::seconds_at("2026-11-05T08:00:00Z").unwrap()
        );
        assert!(super::moment_arg("soon", "--since").is_err());
        assert!((1_814_395..=1_814_400).contains(&ago("3w")));
        assert!(super::moment_arg("3y", "--since").is_err());
        // How long, for --for: the same units, and a bare number is minutes.
        for (said, seconds) in [("90s", 90), ("20m", 1200), ("15", 900), ("2h", 7200)] {
            assert_eq!(duration_arg(said), Ok(seconds), "{said}");
        }
        assert_eq!(duration_arg("3d"), Ok(259_200));
        assert_eq!(duration_arg("2w"), Ok(1_209_600));
        let err = duration_arg("soon").unwrap_err();
        assert!(err.contains("such as 90s, 20m, 2h, 3d or 2w"), "{err}");
    }

    #[test]
    fn an_integrations_name_is_its_short_label() {
        assert_eq!(app_named(Some("CI".into())).unwrap().as_deref(), Some("ci"));
        assert_eq!(app_named(None).unwrap(), None);
        let err = app_named(Some("!!".into())).unwrap_err().to_string();
        assert!(err.contains("such as ci or deploy"), "{err}");
        assert_eq!(words(&["a".into(), "b".into()]).unwrap(), "a b");
    }

    #[test]
    fn a_command_that_wakes_a_watch_needs_a_session_and_says_how_to_give_one() {
        assert_eq!(
            session_watched(Some("cc-1".into()), "stack").unwrap(),
            "cc-1"
        );
        for none in [None, Some(String::new())] {
            let err = session_watched(none, "wait-for").unwrap_err().to_string();
            assert!(
                err.contains("zirc wait-for wakes a session's watch"),
                "{err}"
            );
            assert!(err.contains("--session <id>"), "{err}");
        }
    }
}
