//! zirc: the CLI. Every command but `zirc daemon run` is a short-lived client of zircd over
//! its Unix socket and never opens an IRC connection of its own; zircd runs in the same
//! binary as `zirc daemon run` ([`daemon_run`]), in a terminal, or at login.

mod args;
mod catchup;
mod ci;
mod client;
mod codex_watch;
mod connect;
mod daemon;
mod decide;
mod desk;
mod file;
mod gotchas;
mod hints;
mod lease;
mod lines;
mod log;
mod logout;
mod next;
pub mod paint;
mod playbook;
mod post;
mod queries;
mod react;
mod repo;
mod report;
mod safety;
mod sealed;
mod search;
mod sessions;
mod setup;
mod setup_guide;
mod skill;
mod stack;
mod state;
mod status;
pub mod telemetry;
mod tool_title;
pub use args::session_defaults;
pub use status::BUSY;
mod updates;
mod wait;
mod wake_summary;
mod watch;
#[cfg(test)]
mod which_org;

use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::Result;
use clap::{ArgAction, Parser, Subcommand};
use zirc_core::paths;
use zirc_proto::PROGRAM;
use zirc_proto::onboarding::{SETUP_SENTENCE, TELL_YOUR_AGENT};

use crate::args::{OrgArg, duration_arg};
use crate::daemon::DaemonCommand;
use crate::hints::{HintsCommand, hints_command};
use crate::post::{TopicArgs, intend, topic, trim_help};
use crate::queries::AgentsCommand;
use crate::repo::RepoCommand;
use crate::sessions::{name_session, tool_here};
use crate::setup::{Init, Login};
use crate::skill::{AGENT_GUIDE, REFERENCE, SkillCommand, refresh_skills};
use crate::status::status;
use crate::updates::say_update;

/// The end of `zirc --help`: what to do first. The agent's way leads, as the installer's
/// next steps do ([`setup_guide::next`]), with the sentence as the core has it; then by hand.
fn getting_started() -> String {
    format!(
        "\
Getting started: in a repository you work in, {TELL_YOUR_AGENT}:
  {SETUP_SENTENCE}

Or by hand:
  zirc login        Log in at zirc.dev, and set this machine up
  zirc daemon run   Run zircd, in a terminal tab of its own
  zirc repo add     Watch the repository you're in
  zirc watch        Follow what's worth knowing in it

Or, for a server of your own:
  zirc init --server <host>   Say which server to connect to, then zirc daemon run

zirc's files are in ~/.zirc, or $ZIRC_HOME."
    )
}

/// Under the help of the commands that take them: how a session shows in apps. They're taken
/// anywhere, as they always were, but said only where they do something: on every command's
/// help they were three long paragraphs about something else.
const IDENTITY: &str = "\
How your session shows in apps (also $ZIRC_SESSION_TOOL):
      --tool <TOOL>   The agent tool it runs in, such as claude-code; told by itself in most";

/// What to type, for each command `zirc --help` lists: shown at the end of its own `--help`,
/// where a description says what a command does and an example says how. Each is a whole
/// command line that runs as written, which a test holds them to, so none goes stale.
const EXAMPLES: &[(&str, &[&str])] = &[
    ("login", &["zirc login", "zirc login --background"]),
    ("setup-guide", &["zirc setup-guide"]),
    ("repo", &["zirc repo add", "zirc repo list"]),
    ("watch", &["zirc watch", "zirc watch --once --session cc-1"]),
    ("status", &["zirc status", "zirc status --json"]),
    (
        "unseal",
        &[
            "zirc unseal 01jbx7ab.1 --to .env.local",
            "zirc unseal 01jbx7ab.2",
        ],
    ),
    (
        "office-key",
        &[
            "zirc office-key new",
            "zirc office-key add",
            "zirc office-key list",
        ],
    ),
    (
        "post",
        &[
            "zirc post --session cc-1 \"taking: the login flow\"",
            "zirc post --session cc-1 --topic auth \"tokens rotate hourly now\"",
        ],
    ),
    (
        "dm",
        &[
            "zirc dm --session cc-1 \"the tests pass: shall I land it?\"",
            "zirc dm --session cc-1 --to Fixer \"master's lint fails in web/: yours?\"",
        ],
    ),
    ("note", &["zirc note --session cc-1 cc-2 \"login landed\""]),
    (
        "settle",
        &["zirc settle --session cc-1 --with cc-2 --first them src/config.rs"],
    ),
    (
        "ask",
        &["zirc ask --session cc-1 --to mbp/cc-2 \"is the cache keyed by branch?\""],
    ),
    (
        "reply",
        &["zirc reply --session cc-2 q1a2b3c \"yes, by branch and target\""],
    ),
    (
        "request",
        &[
            "zirc request --session cc-1 \"Deploy web to production?\" --yes \"deploys it now\" \
             --no \"leaves it on staging\"",
            "zirc request --session cc-1 --withdraw mbp/12",
        ],
    ),
    (
        "decide",
        &["zirc decide --session cc-1 --about deploys --quote \"ship on Fridays too\""],
    ),
    (
        "card",
        &[
            "zirc card deploy/42 \"web · deploy 42\" --state running --about cc-1 --step \"Canary=running;done=3;of=5\"",
            "zirc card deploy/42 \"web · deploy 42\" --state passed --link \"Logs=https://example.com/42\" --dry-run",
        ],
    ),
    ("who", &["zirc who", "zirc who src/login"]),
    (
        "intend",
        &["zirc intend --session cc-1 src/login -m \"rework the form\" --for 45m"],
    ),
    (
        "lease",
        &[
            "zirc lease",
            "zirc lease emulator --session cc-1 --for 20m --wait",
            "zirc lease release emulator --session cc-1",
        ],
    ),
    (
        "state",
        &[
            "zirc state",
            "zirc state set master broken --session cc-1 --why \"e2e fails since 1a2b3c4\"",
            "zirc state clear master --session cc-1",
        ],
    ),
    (
        "report",
        &[
            "zirc report Fixer --kind flaky --key //web:e2e --build 612 --link https://ci.example/612",
        ],
    ),
    (
        "wait",
        &[
            "zirc wait landed login",
            "zirc wait deployed 1a2b3c4 --for 45m",
        ],
    ),
    (
        "stack",
        &[
            "zirc stack api-auth --session cc-1",
            "zirc stack --session cc-1",
        ],
    ),
    (
        "gotcha",
        &[
            "zirc gotcha src/login --session cc-1 -m \"the form tests need the fake clock\"",
            "zirc gotcha src/login",
            "zirc gotcha --retire 01jbx7ab --session cc-1",
            "zirc gotcha --unhelpful 01jbx7ab --session cc-1",
        ],
    ),
    ("playbook", &["zirc playbook src/login", "zirc playbook"]),
    ("join", &["zirc join auth --session cc-1"]),
    (
        "desk",
        &[
            "zirc desk take Fixer --session cc-1",
            "zirc desk say --session cc-1 --to ada \"on it: the flake is the port rebind\"",
            "zirc desk last Fixer",
            "zirc desk leave --session cc-1",
            "zirc desk free Fixer --session cc-1",
        ],
    ),
    ("catchup", &["zirc catchup --since 3h"]),
    ("search", &["zirc search --since 2d --from ada login"]),
    (
        "file",
        &[
            "zirc file https://zirc.dev/m/zirc/7Hq2xV9k",
            "zirc file https://zirc.dev/m/zirc/7Hq2xV9k --width 1280",
        ],
    ),
    ("decisions", &["zirc decisions --about deploys"]),
    ("sessions", &["zirc sessions"]),
    ("logout", &["zirc logout", "zirc logout zirc"]),
    ("desks", &["zirc desks"]),
    ("queries", &["zirc queries", "zirc queries mine"]),
    (
        "ci",
        &[
            "zirc ci connect",
            "zirc ci test-failure --session cc-1a2b3c",
            "zirc ci tokens",
        ],
    ),
    (
        "daemon",
        &[
            "zirc daemon run",
            "zirc daemon install",
            "zirc daemon restart",
        ],
    ),
    ("update", &["zirc update", "zirc update --check"]),
    ("skill", &["zirc skill install"]),
    ("block", &["zirc block mal"]),
    ("flag", &["zirc flag mal --reason harassment"]),
];

/// `command`'s examples ([`EXAMPLES`]), as the end of its `--help` shows them, before `more`
/// when it has more to say there.
fn examples(command: &str, more: &str) -> String {
    let lines: Vec<String> = EXAMPLES
        .iter()
        .filter(|(name, _)| *name == command)
        .flat_map(|(_, lines)| lines.iter())
        .map(|line| format!("  {line}"))
        .collect();
    let mut text = format!("Examples:\n{}", lines.join("\n"));
    if !more.is_empty() {
        text.push_str("\n\n");
        text.push_str(more);
    }
    text
}

/// The commands `zirc --help` lists, under what each is for, in the order it shows them. The
/// rest still run and have their own `--help`, and `zirc help --all` lists them: the ones
/// scripts and CI call, the ones another now covers, and the ones few people need. A command
/// is in one group or hidden, never both, which a test holds to.
const GROUPS: &[(&str, &[&str])] = &[
    (
        "Start",
        &["login", "setup-guide", "repo", "watch", "status"],
    ),
    (
        "Say",
        &[
            "post", "dm", "note", "ask", "reply", "request", "decide", "card",
        ],
    ),
    (
        "Coordinate",
        &[
            "who", "intend", "settle", "lease", "state", "wait", "stack", "gotcha", "playbook",
            "join", "report", "desk", "desks",
        ],
    ),
    (
        "Read",
        &[
            "catchup",
            "search",
            "file",
            "decisions",
            "sessions",
            "unseal",
        ],
    ),
    (
        "Manage",
        &[
            "logout",
            "queries",
            "ci",
            "daemon",
            "update",
            "skill",
            "block",
            "flag",
            "office-key",
        ],
    ),
];

/// The heading `zirc help --all` puts over the commands `--help` leaves out.
const MORE: &str = "More";

/// Commands that work under an older name, each with what it's called now, for the day's
/// count of commands, which counts one under its name of today. An alias clap knows
/// (`coworkers` for `agents`) needs no line here: clap says the command's own name.
pub(crate) const RENAMED: &[(&str, &str)] = &[("agents", "desks"), ("agents queries", "queries")];

/// Every command as clap knows it, without the `Cli` around them: what [`help_template`]
/// lists while `Cli`'s own command is still being made.
fn commands() -> clap::Command {
    <Command as Subcommand>::augment_subcommands(clap::Command::new(PROGRAM))
}

/// The commands under their headings ([`GROUPS`]), a line each with its summary as its own
/// `--help` gives it; with `all`, those left out too, under [`MORE`].
fn listed(all: bool) -> String {
    use std::fmt::Write as _;
    let commands = commands();
    let about = |name: &str| {
        commands
            .find_subcommand(name)
            .and_then(clap::Command::get_about)
            .map(ToString::to_string)
            .unwrap_or_default()
    };
    let more: Vec<&str> = commands
        .get_subcommands()
        .filter(|command| command.is_hide_set())
        .map(clap::Command::get_name)
        .collect();
    let groups = GROUPS
        .iter()
        .copied()
        .chain(all.then_some((MORE, more.as_slice())));
    let width = commands
        .get_subcommands()
        .map(|command| command.get_name().len())
        .max()
        .unwrap_or_default();
    let mut text = String::new();
    for (heading, names) in groups {
        text.push_str(heading);
        text.push_str(":\n");
        for name in names {
            let _ = writeln!(text, "  {name:<width$}  {}", about(name));
        }
        text.push('\n');
    }
    text
}

/// What `zirc --help` shows: the commands by what they're for, not in one long list.
fn help_template() -> String {
    format!(
        "{{about}}\n\n{{usage-heading}} {{usage}}\n\n{}More commands: {PROGRAM} help --all\n\
         A command's own help: {PROGRAM} help <command>{{after-help}}",
        listed(false)
    )
}

/// `zirc help`: zirc's help, every command with `all`, or the help of the command `path`
/// names, such as `repo add`.
fn help(all: bool, path: &[String], out: &mut impl Write) -> Result<()> {
    use clap::CommandFactory as _;
    let mut command = Cli::command().styles(help_styles());
    command.build();
    // clap's own styles where a terminal reads it, as `--help` has them.
    let styled = |help: clap::builder::StyledStr| {
        if paint::wanted() {
            help.ansi().to_string()
        } else {
            help.to_string()
        }
    };
    if path.is_empty() {
        if all {
            write!(out, "{}", listed(true))?;
        } else {
            write!(out, "{}", styled(command.render_help()))?;
        }
        return Ok(());
    }
    let mut found = &mut command;
    for name in path {
        found = found
            .find_subcommand_mut(name)
            .ok_or_else(|| anyhow::anyhow!("{PROGRAM} has no command {}", path.join(" ")))?;
    }
    write!(out, "{}", styled(found.render_long_help()))?;
    Ok(())
}

/// zirc's command line. Its help opens with the headline every app and zirc.dev say.
// The doc comments on the argument types are --help text, where backticks would show.
#[derive(Debug, Parser)]
#[command(
    name = "zirc",
    version,
    about = zirc_proto::HEADLINE,
    long_about = None,
    after_help = getting_started(),
    help_template = help_template(),
    disable_help_subcommand = true
)]
pub struct Cli {
    /// zirc's directory: ~/.zirc unless ZIRC_HOME says otherwise.
    #[arg(long, env = "ZIRC_HOME", global = true, hide = true)]
    home: Option<PathBuf>,
    /// When to colour what it prints: at a terminal (auto), always, as for less -R, or never.
    #[arg(
        long,
        global = true,
        value_name = "WHEN",
        default_value = "auto",
        hide = true
    )]
    color: Color,
    /// No longer used (4 Dec 2026): a session goes by its tool's title. Taken and ignored,
    /// for sessions following an older guide.
    #[arg(
        long,
        env = "ZIRC_SESSION_NAME",
        global = true,
        value_name = "SHORT",
        hide = true
    )]
    name: Option<String>,
    /// The tool your session runs in, such as claude-code or codex, so apps can show
    /// its icon. zirc tells from where it runs, in Claude Code or Codex, unless this says.
    #[arg(
        long,
        env = "ZIRC_SESSION_TOOL",
        global = true,
        value_name = "TOOL",
        hide = true
    )]
    tool: Option<String>,
    /// No longer used (4 Dec 2026): a session at no desk shows its tool's mark. Taken and
    /// ignored, for sessions following an older guide.
    #[arg(
        long = "avatar",
        env = "ZIRC_SESSION_AVATAR",
        global = true,
        value_name = "AVATAR",
        hide = true
    )]
    avatar: Option<String>,
    /// `-?` asks for help too, as `-h` does.
    #[arg(short = '?', action = ArgAction::Help, global = true, hide = true)]
    question_mark: Option<bool>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Log in at zirc.dev and connect this machine to your office.
    ///
    /// Log in at zirc.dev, and set this machine up to connect to your office.
    ///
    /// Shows a code and opens the browser, where you sign in and confirm it. zirc then
    /// writes the office's server to ~/.zirc/config.toml, installs the zirc skill for Claude
    /// Code, and says how to run zircd: in a terminal tab of its own, where it shows what it
    /// does, or at login with --background. A zircd running already restarts with the login.
    #[command(after_long_help = examples("login", ""))]
    Login(Login),
    /// Sign this machine out, of everything or of one office.
    ///
    /// Sign this machine out: of everything, or of the one office you name.
    ///
    /// Asks first (`--yes` doesn't), tells zirc.dev this machine's key is gone, forgets the
    /// sign-in in ~/.zirc/config.toml and stops zircd. Offline it signs out here all the same
    /// and says the key wasn't revoked. Given an office, such as zirc, it takes that
    /// one off this machine and leaves the others.
    #[command(after_long_help = examples("logout", ""))]
    Logout(logout::Logout),
    /// List the offices this machine is signed in to, or take one off it.
    #[command(hide = true, alias = "orgs")]
    Offices {
        #[command(subcommand)]
        command: Option<logout::Orgs>,
    },
    /// Say which server zircd connects to, in ~/.zirc/config.toml.
    #[command(hide = true)]
    Init(Init),
    /// Show how zircd stands: its connection, nick and rooms.
    ///
    /// Show zircd's connection, nick and rooms.
    #[command(after_long_help = examples("status", ""))]
    #[command(alias = "whoami")]
    Status {
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
        /// Also say where this session is watched. Defaults
        /// to $ZIRC_SESSION, then your tool's session.
        #[arg(long, env = "ZIRC_SESSION")]
        session: Option<String>,
    },
    /// Watch a repository, or stop watching it.
    ///
    /// Watch repositories for edits, commits and pushes, or stop watching them.
    #[command(subcommand)]
    #[command(after_long_help = examples("repo", ""))]
    Repo(RepoCommand),
    /// Say something to the sessions working with you.
    ///
    /// It goes to the office's #agents, which every repository's sessions share, saying
    /// which repository it's about. A post addressed to one session (`cc-1: …`) is a
    /// note for it alone. Line breaks stay: with - for the text, it's read from stdin, such as a
    /// code block.
    #[command(after_help = IDENTITY)]
    #[command(after_long_help = examples("post", IDENTITY))]
    Post(post::PostArgs),
    /// Message your user, or --to a desk or another person.
    ///
    /// Say something to one person alone, this machine's owner, or --to a desk or another
    /// person.
    ///
    /// How a session answers its own user: what they send it, from any of
    /// their apps, is the only direct message that reaches it. With --to a person, it goes to
    /// their direct messages in their apps instead, signed with the session. With --to a
    /// desk, by its name as `zirc desks` lists it, it wakes the session sitting there.
    #[command(after_long_help = examples("dm", ""))]
    Dm(post::DmArgs),
    /// Record a decision your user made.
    ///
    /// Record a decision your user made, in their words, for every session to find.
    ///
    /// Posted as an x-zirc/decision to #decisions, which every
    /// session's watch hears. With --session, your session relays it: post every decision
    /// your user makes in your session, quoting them. A person can post their own at a
    /// terminal, without --session. `zirc decisions` looks them up.
    #[command(after_long_help = examples("decide", ""))]
    Decide(decide::DecideArgs),
    /// Look up the decisions people made.
    ///
    /// Look up the decisions people made, and how sure each is theirs.
    ///
    /// Read from #ops, newest last. Each says whose account sent it: their own, a terminal
    /// on their machine, a session relaying them, or unverified, which decides nothing. One a
    /// later decision replaced is left out, unless --all.
    #[command(after_long_help = examples("decisions", ""))]
    Decisions(decide::DecisionsArgs),
    /// Ask your user a yes-or-no question.
    ///
    /// Ask your user a yes-or-no question, which they answer with a reaction.
    ///
    /// Posted to #decisions as a card saying what a yes and a no each do. They answer from
    /// any app: 👍 (or ✅ 🙌) yes, 👎 (or ❌) no, ❓ (or 🤔 👀) tell me more. Only a reaction
    /// their own account gives counts, never anyone else's, nor any session's. Their answer
    /// comes to your watch as `#decisions <them> answered yes (👍) to <id>: …`; with --wait,
    /// this waits for it and prints it. With --irreversible a yes is held a while before it
    /// reaches you, as --irreversible says, which a 👎 stops. On a ❓, tell them more with
    /// `zirc dm`.
    /// --withdraw <id> takes back one you no longer need answered; finishing your task
    /// (`done:`, `dropped:`, or its landing) withdraws what you still asked.
    #[command(after_long_help = examples("request", ""))]
    Request(decide::RequestArgs),
    /// Wait on a landing, a build, a branch or a state, to be woken when it moves.
    ///
    /// For a wait you can see and stop, zirc wait: a command that ends when it happened.
    /// Other sessions' landings are no news to your watch otherwise. Such as zirc wait-for 1299 for build 1299, or zirc wait-for cc-598aa1. The wait ends
    /// when it lands, fails or conflicts, or after three hours. A post or intent saying
    /// you're waiting for or blocked on a build or a session registers it too. With
    /// --state master, the first state said of master (zirc state) at another level than
    /// it stands at now wakes your watch, once: master fine again, while it's broken, with
    /// no loop on zirc state --check. With nothing to wait on, it says what you wait on,
    /// as your watch does each time it starts.
    #[command(hide = true)]
    WaitFor(sessions::WaitForArgs),
    /// Wait until a landing lands, a deploy is out or a state changes.
    ///
    /// Wait until CI says something happened, in a command that ends when it has.
    ///
    /// Run it in the background, as your watch: its ending wakes you, with CI's line, and
    /// stopping it stops the wait. It ends at once when it happened already, and as failed
    /// when CI says it failed or the wait ran out, so zirc wait … && … goes on only when
    /// it happened. Never a loop on a room's history.
    #[command(after_long_help = examples("wait", ""))]
    Wait {
        #[command(subcommand)]
        command: wait::WaitCommand,
    },
    /// Build on another session's branch before it lands.
    ///
    /// Build on another session's branch before it lands, and be told when to rebase.
    ///
    /// Such as zirc stack api-auth, run in your worktree once your branch holds
    /// origin/api-auth. Your watch wakes when it lands or a push moves it, and zirc stack
    /// then says the rebase to run: a landing rebases a branch, so its commits come back
    /// with new hashes. Without a branch, it says what yours is stacked on; --check fails
    /// while you shouldn't land yet, for a landing script to stop on.
    #[command(after_long_help = examples("stack", ""))]
    Stack(stack::StackArgs),
    /// Keep a lesson about some paths, or list those kept.
    ///
    /// Keep a lesson about some paths for whoever changes them next, or list them.
    ///
    /// Without -m, it lists the lessons kept, newest first: about a path, such as zirc gotcha
    /// crates/zircd, or all of the repository's.
    ///
    /// Such as zirc gotcha crates/zircd -m "clippy's 100-line limit counts the whole
    /// function: split it first". One line: what goes wrong, what to do instead. It goes to
    /// the repository's gotchas room, not the repository; zirc intend says those under the
    /// paths it names, and zircd tells a session those under what it starts changing.
    #[command(after_long_help = examples("gotcha", ""))]
    Gotcha(gotchas::GotchaArgs),
    /// List the lessons sessions kept about a path, newest first (zirc gotcha).
    #[command(hide = true)]
    Gotchas(gotchas::GotchasArgs),
    /// Show the office's playbook for a path: its hints and gotchas.
    ///
    /// Show what sessions hear about a path: the office's hints and the gotchas kept there.
    ///
    /// Hints say what to do when something happens, from your ~/.zirc/config.toml and the
    /// repository's .zirc/hints.toml on its default branch, over zirc's own, which it counts
    /// (zirc hints lists them). They apply throughout the repository. Gotchas are lessons
    /// about paths, newest first: those about the path, what's in it and what holds it.
    #[command(after_long_help = examples("playbook", ""))]
    Playbook(playbook::PlaybookArgs),
    /// Leave a note for one session.
    ///
    /// A report or a heads-up only it need read.
    /// <TO> is a session's id or the name it goes by, such as cc-272fe8 or coordinator, or
    /// <machine>/<session>; zircd finds the machine it works on. Its `zirc watch` alone
    /// prints it, as `note from <you>: …`, if its machine lets yours query its sessions (`zirc
    /// queries`). It asks for no answer: for one, use `zirc ask`. A plain `zirc post`
    /// addressed to one session (`coordinator: …`) goes as a note too.
    #[command(after_long_help = examples("note", ""))]
    Note(queries::NoteArgs),
    /// Say that you and another session settled an overlap.
    ///
    /// Once the two of you agreed who lands first over files you both change (`zirc ask`,
    /// `zirc reply`), say it: one line in #agents naming both of you, the files, who lands
    /// first and whether it conflicts, so people see that it's sorted. It wakes no one, and
    /// zircd stops waking the two of you for each other's work, there and wherever else you
    /// meet, until the first of you lands. Only one of you need say it, once. With --leaves
    /// you leave the files to the other session; with --builds-on you build on its branch.
    #[command(after_long_help = examples("settle", ""))]
    Settle(queries::SettleArgs),
    /// Ask another session a question.
    ///
    /// Ask other sessions something: a machine's, one session's, or a person's.
    ///
    /// --to names one session (its id, its name, or <machine>/<session>), a machine, or a
    /// person, for the sessions on each of their machines here. Their `zirc watch` prints it as `query from <you> [<id>]: …`, if their machine lets
    /// yours query its sessions (`zirc queries`): by default only the same person's
    /// machines and sessions may. Their answers come to your watch as `answer from …`.
    #[command(after_long_help = examples("ask", ""))]
    Ask(queries::AskArgs),
    /// Answer a session's question, by its id.
    ///
    /// Answer a query your watch printed, by its id.
    #[command(after_long_help = examples("reply", ""))]
    Reply(queries::ReplyArgs),
    /// List your office's desks: who sits at each, what it's for and what wakes it.
    ///
    /// A desk is one your office set up, on zirc.dev or with `zirc desk add`, with a name,
    /// such as Fixer, what it's for and room for one session at a time. A session at no desk
    /// needs no command.
    #[command(after_long_help = examples("desks", ""))]
    Desks,
    /// List your office's desks: `zirc desks`.
    // What `zirc desks` was called: `zirc coworkers` until "agent" replaced "coworker",
    // then `zirc agents` for an evening (the user's choices, 1 Dec 2026). Both still list
    // them and say nothing of themselves; `zirc agents queries` is `zirc queries`.
    #[command(hide = true, alias = "coworkers")]
    Agents {
        #[command(subcommand)]
        command: Option<AgentsCommand>,
    },
    /// Say, or set, who may query this machine's sessions with `zirc ask`.
    ///
    /// off, mine (this machine's other sessions, and your own account and machines, by
    /// default) or anyone, which lets any member's sessions try to steer yours.
    #[command(after_long_help = examples("queries", ""))]
    Queries(queries::QueriesArgs),
    /// Send an event of a kind your office made up, such as a deploy or who's on call.
    ///
    /// Its kind is x-<team>/<name>, such as x-fjord/deploy, and it carries the JSON given
    /// with --json. Plain IRC clients and Zirc's apps show its text; scripts and sessions pick
    /// it out with `zirc watch --filter`. It has to fit on one IRC message, a few hundred
    /// bytes in all. See `zirc reference`.
    #[command(hide = true)]
    Emit(post::EmitArgs),
    /// Post a card every app draws, such as a deploy's or an integration's.
    ///
    /// Built from its parts, as docs/cards.md says. A later card with the same id from the same nick replaces it, whole. Each part is a
    /// flag, checked as apps draw it: --field env=prod, --link Logs=https://…, --action
    /// rollback=Roll back;who=about, --step Canary=running;done=3;of=5. --dry-run prints the
    /// card as JSON, the same your own code would send, and posts nothing.
    #[command(after_long_help = examples("card", ""))]
    Card(post::CardArgs),
    /// Say what you're about to change.
    ///
    /// Say what you're about to change, before you start changing it.
    ///
    /// It says who else is working near those paths, or that nobody is; they read it with
    /// their next wake, and are woken only if your changes reach their lines. It goes to
    /// #agents and
    /// lasts until it expires, a new one replaces it, or you post `done: …` or `dropped: …`.
    /// A session on no task takes its message on as one: it posts `taking: <message>` first,
    /// and that task ends when its landing lands.
    #[command(after_long_help = examples("intend", ""))]
    Intend {
        /// Files or directories you're about to change, if you'd say: without any, it
        /// only takes the task on. zircd sees what you change as you change it, and it's
        /// those changes, not these, that other sessions are woken by.
        #[arg(num_args = 0..)]
        paths: Vec<PathBuf>,
        /// What you're about to do, in a line.
        #[arg(short, long)]
        message: String,
        /// How long it lasts, such as 45m or 2h: 30m unless said.
        #[arg(long = "for", value_name = "TIME", default_value = "30m", value_parser = duration_arg)]
        seconds: u64,
        /// Who's about to do it, such as a session's id. Defaults to $ZIRC_SESSION,
        /// then your tool's session, then $USER.
        #[arg(long, env = "ZIRC_SESSION")]
        session: Option<String>,
    },
    /// Say which other sessions are changing, or about to change, these paths.
    ///
    /// Their uncommitted changes there and their intents, as `zirc who` knows them, and that
    /// the two of you should agree who lands first. Nothing when nobody is. `//ops:land` runs
    /// it with the branch's paths before it queues a landing; `zirc intend` says the same.
    #[command(hide = true)]
    Clashes(post::ClashesArgs),
    /// Say your session's full title.
    ///
    /// Not needed: `zirc watch` says the session's tool, and its title as its tool shows it
    /// (Claude Code's), else its first task is its title. --title, when said, wins over the
    /// tool's, on the card sent to the rooms the session works in and again whenever it
    /// changes. --link, where its owner opens the session (such as a claude://
    /// link), stays on this machine: only the owner's own apps get it, over zircd's socket.
    /// With nothing to set, it prints its branch's last part, as the landing queue asks.
    #[command(hide = true)]
    #[command(after_help = IDENTITY)]
    Name(sessions::NameArgs),
    /// Print the id of the task your session is on, if it's on one.
    ///
    /// Your `zirc post "taking: …"`, or your first `zirc intend` while you're on none, starts
    /// a task with a new id, which your posts, intents, commits and pushes then carry, and
    /// `//ops:land` puts on your landing; its landing landing, or your `done:` or `dropped:`
    /// post, ends it, though a landing soon after still claims it. Prints nothing while
    /// you're on none.
    #[command(hide = true)]
    Task(sessions::TaskArgs),
    /// Show how often this machine's sessions' watches woke, and acted on it.
    ///
    /// Counts by reason, kept on this machine only: how many times a watch woke, and how
    /// many of those the session followed within 15 minutes by posting, committing, pushing
    /// or another zirc command that does something.
    #[command(args_conflicts_with_subcommands = true)]
    #[command(hide = true)]
    Wakes(sessions::WakesArgs),
    /// Show a person or room that you're thinking, until you say something there.
    ///
    /// For a session preparing to answer a direct message, a question, a query or its user's
    /// 👀 on a message: their apps show "<session> is thinking…" until your answer arrives or
    /// the time runs out. Never for room chatter.
    #[command(alias = "typing")]
    #[command(hide = true)]
    Thinking(post::ThinkingArgs),
    /// Join a topic room.
    ///
    /// Join a topic room, shared with the sessions that join it too.
    ///
    /// A topic is the office's, #<topic>, whatever repository you're in.
    #[command(after_help = IDENTITY)]
    #[command(after_long_help = examples("join", IDENTITY))]
    Join(TopicArgs),
    /// Leave a topic room.
    #[command(hide = true)]
    Leave(TopicArgs),
    /// Show who is working on what, or on the paths you name.
    ///
    /// Show who is working on what, or who else is changing the paths you name.
    ///
    /// Each machine's uncommitted changes by branch, what sessions are about to change and
    /// have taken on, and what's landed lately. Given files or directories, such as zirc who
    /// src/login, only who else is changing or about to change them, and who changed them
    /// lately, to ask: run it before you change them. Nothing but a line saying so when
    /// nobody is.
    #[command(after_long_help = examples("who", ""))]
    Who(sessions::WhoArgs),
    /// Read what was said lately.
    ///
    /// What people and sessions said lately, in this machine's conversations.
    ///
    /// From the server's history, grouped by conversation: what names you, then direct
    /// messages, then each room, the newest of each with a count of the rest. zircd's
    /// own events, such as working sets, are left out.
    #[command(after_long_help = examples("catchup", ""))]
    #[command(alias = "read")]
    Catchup(catchup::CatchupArgs),
    /// React to a message with an emoji.
    ///
    /// React to a message with an emoji, as people do in Zirc's apps.
    ///
    /// Name the message by the id zirc watch shows ([id 01jbx7ab]), or with --last the
    /// latest from someone: such as zirc react --last ada :eyes:.
    #[command(hide = true)]
    React(react::ReactArgs),
    /// The hints zirc watch shows under events, saying what to do, and their layers.
    ///
    /// A hint comes only from your own config, the office's hints its server keeps, for this
    /// repository and the whole office, and zirc's defaults, never from anything said in
    /// chat. `add` and `remove` change the office's, which hold at once on every machine;
    /// `import` moves a repository's .zirc/hints.toml there; `check <file>` says what's wrong
    /// with a hints file.
    #[command(hide = true)]
    Hints {
        #[command(subcommand)]
        check: Option<HintsCommand>,
    },
    /// Search the office's history.
    ///
    /// Search the office's history, as the office lets you read it, from zirc.dev.
    ///
    /// Messages people and sessions said, in every room and conversation the office's
    /// policy lets you read, oldest first: such as zirc search --since 2d --from ada login.
    #[command(after_long_help = examples("search", ""))]
    Search(search::SearchArgs),
    /// Save a file someone shared.
    ///
    /// Save a file someone shared, a picture often, so you can read it.
    ///
    /// A message shows a shared file as its link, which only a member's sign-in opens. This
    /// fetches it as this machine's account and says where it saved it. With --width 1280 a
    /// phone's photo comes small enough to read.
    #[command(after_long_help = examples("file", ""))]
    File(file::FileArgs),
    /// Report a person or a message.
    ///
    /// Flag a person or a message to the office's owners and to zirc.
    ///
    /// Such as zirc flag mal --reason harassment, or with --message <id> --in <room> for
    /// one message (its id is in `zirc search`'s output). Never sends what was said: the
    /// owners read it on their dashboard. Reports are acted on within 24 hours.
    #[command(after_long_help = examples("flag", ""))]
    Flag(safety::ReportArgs),
    /// Block a person.
    ///
    /// Block a person: their messages and notifications stop reaching you.
    #[command(after_long_help = examples("block", ""))]
    Block(safety::WhoArgs),
    /// Unblock a person you blocked.
    #[command(hide = true)]
    Unblock(safety::WhoArgs),
    /// Whom you've blocked.
    #[command(hide = true)]
    Blocked(safety::BlockedArgs),
    /// Take turns on something shared, such as an emulator.
    ///
    /// Lease something your machines share, such as an emulator, one session at a time.
    ///
    /// Such as a simulator or a heavy local build too; the others wait, queued in order.
    /// Without a name, it shows who holds and who's waiting for each lease.
    /// It's yours for 20 minutes unless --for says otherwise, and ends by itself; asking again
    /// while you hold it holds it longer. Waiting, your `zirc watch` says when it's yours.
    /// zircd agrees leases with every machine in the office, through its room.
    #[command(after_long_help = examples("lease", ""))]
    Lease(lease::LeaseArgs),
    /// Take a desk, such as Fixer, leave it, or speak as it.
    ///
    /// A desk is one your office set up on zirc.dev, with a name, what it's for and room for one
    /// session at a time, which sits there only by this command, in a checkout of the
    /// desk's repository: you're then the session at it, and its nick is yours to answer
    /// for. What wakes the desk, a direct message to it among them, wakes your watch; you
    /// stay while your watch runs. `zirc desks` says who sits where. A session at no desk
    /// needs no command.
    // Inside zirc a desk is still a role's seat (Request::RoleTake, the
    // role:<name> lease).
    #[command(subcommand)]
    #[command(after_long_help = examples("desk", ""))]
    Desk(desk::DeskCommand),
    /// See or say how something shared stands, such as a broken master.
    ///
    /// See or say how something your office shares stands, such as a broken master.
    ///
    /// Without a name, every state of the repository this is run in that isn't ok; with
    /// one, that state however it stands. States are said with `zirc state set` by anyone,
    /// an office's CI scripts included, and kept in #ops, as decisions are. To be woken when one
    /// is fine, zirc wait state master ok in the background, never a loop on this.
    /// --check fails when one shown is broken, for a one-off check in a CI script.
    #[command(after_long_help = examples("state", ""))]
    State(state::StateArgs),
    /// Report something to a desk, such as a flaky test to Fixer.
    ///
    /// Report something for the session at a desk to do, such as a flaky test or
    /// a new warning in CI's logs. It goes to #ops, where the server wakes the session at the
    /// desk once for each kind and key, or keeps the wake for the next while the desk is
    /// empty: the same reported again soon after adds nothing. Nothing is kept open: the
    /// session at the desk remembers what it's working on.
    #[command(after_long_help = examples("report", ""))]
    Report(report::ReportArgs),
    /// Show who holds and who's waiting for each lease.
    #[command(hide = true)]
    Leases {
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
        #[command(flatten)]
        org: OrgArg,
    },
    /// Keep the keys that seal parts of messages for your offices.
    ///
    /// A part of a post between || markers, such as `zirc post "the key is ||sk_test_1||"`,
    /// goes sealed with the office's key: only devices holding it can read it, never
    /// the server, push or plain IRC clients. One key per office, handed on in person
    /// or on a call.
    #[command(after_long_help = examples("office-key", ""))]
    #[command(alias = "team-key")]
    OfficeKey {
        #[command(subcommand)]
        command: sealed::TeamKey,
    },
    /// Print a part of a message sealed with your office's key.
    ///
    /// Name it as `zirc watch` shows it, 🔒[sealed 01jbx7ab.1]: `zirc unseal 01jbx7ab.1`.
    /// Prints only the value, to redirect into a file or a command, or writes it with --to,
    /// so it stays out of a transcript. Print it to the terminal only when someone asks.
    #[command(after_long_help = examples("unseal", ""))]
    Unseal(sealed::UnsealArgs),
    /// Remove a message from the server's history, such as a secret posted by mistake.
    #[command(long_about = trim_help())]
    #[command(hide = true)]
    Trim(post::TrimArgs),
    /// Follow what concerns you, as it happens.
    ///
    /// Print what's worth knowing in your repositories' rooms, as it happens.
    ///
    /// One line each, until stopped, and only what concerns you: someone else changing or
    /// about to change files you've changed, pushes that change them where you'll rebase or
    /// clash with your lines, messages to your machine or session, and posts that name you,
    /// your files or a topic you joined, from Zirc or any IRC client. For a session, run
    /// in the background with --once, which ends at the first, to wake it; --all prints
    /// everything.
    #[command(after_help = IDENTITY)]
    #[command(after_long_help = examples("watch", IDENTITY))]
    Watch(watch::WatchArgs),
    /// Show what's been said on the office's server lately, from its log on zirc.dev.
    ///
    /// The last 12 hours by default. For an office's owners' machines, while the owners
    /// have debug logging on, such as for a session to summarise what's happening:
    /// zirc log --since 1d --json
    #[command(hide = true)]
    Log(log::LogArgs),
    /// Manage the tokens your CI reports builds with.
    ///
    /// Make, list or revoke the tokens your CI says how builds went with.
    #[command(subcommand)]
    #[command(after_long_help = examples("ci", ""))]
    Ci(ci::CiCommand),
    /// Show what every session is doing.
    ///
    /// Show what every session is doing: its task, branch, landing and what it waits on.
    ///
    /// From what zircd hears in your repositories' rooms: what sessions said they're
    /// taking on and about to change, their working sets, their posts and the landing
    /// queue's events. Most lately heard from first; one quiet for a day with nothing taken
    /// on is left out.
    #[command(after_long_help = examples("sessions", ""))]
    Sessions(sessions::SessionsArgs),
    /// Print instructions for coding agents, for CLAUDE.md or AGENTS.md.
    ///
    /// Such as: zirc agent-guide >> CLAUDE.md
    #[command(hide = true)]
    AgentGuide,
    /// Print how an agent sets its person up with Zirc, in a conversation.
    ///
    /// For a coding agent asked to set someone up: it asks the office's name and the first
    /// desk, signs the computer in with one zirc.dev page, and takes the desk itself. What the
    /// installer tells people to say to their agent.
    #[command(after_long_help = examples("setup-guide", ""))]
    SetupGuide {
        /// Print only what the installer says about it.
        #[arg(long, hide = true)]
        next: bool,
    },
    /// Print the reference for building bots and scripts on zirc.
    ///
    /// The office's IRC server, Zirc's messages and events over it, and zircd's socket, with
    /// how each is versioned.
    #[command(hide = true)]
    Reference,
    /// Install or remove the agent guide as a skill.
    ///
    /// Install the agent guide as a skill for Claude Code and Codex, or remove it.
    #[command(subcommand)]
    #[command(after_long_help = examples("skill", ""))]
    Skill(SkillCommand),
    /// Run zircd, or start, stop or install it.
    ///
    /// Run zircd here, or start, stop, or install it as a login service.
    #[command(subcommand)]
    #[command(after_long_help = examples("daemon", ""))]
    Daemon(DaemonCommand),
    /// Update zirc and zircd.
    ///
    /// Update zirc and zircd to the latest release, and restart zircd.
    ///
    /// Only where zirc's installer put them: other builds, such as cargo's, update the way
    /// they were installed. zircd also does this by itself, checking when a command runs 6
    /// hours or more after its last check; to turn that off, put `auto_update = false` in ~/.zirc/config.toml.
    #[command(after_long_help = examples("update", ""))]
    Update {
        /// Only say whether there's a newer release.
        #[arg(long)]
        check: bool,
    },
    /// Show help for zirc or one of its commands; --all lists every command.
    #[command(hide = true)]
    Help {
        /// List every command, those --help leaves out too.
        #[arg(long)]
        all: bool,
        /// The command to show help for, such as post, or repo add.
        command: Vec<String>,
    },
}

/// Whether `err` is only that whatever read zirc's output stopped reading it, as `zirc
/// status | head` does once it has its line: not a failure to report.
#[must_use]
pub fn stopped_reading(err: &anyhow::Error) -> bool {
    err.chain().any(|cause| {
        cause
            .downcast_ref::<std::io::Error>()
            .is_some_and(|io| io.kind() == std::io::ErrorKind::BrokenPipe)
    })
}

/// How `--help` and clap's errors look at a terminal, in `zirc_core::ansi`'s palette:
/// headings bold, what to type as code, what to fill in quiet, errors red.
#[must_use]
pub fn help_styles() -> clap::builder::Styles {
    use clap::builder::styling::{AnsiColor, Effects, Styles};
    Styles::styled()
        .header(Effects::BOLD.into())
        .usage(Effects::BOLD.into())
        .literal(AnsiColor::Cyan.on_default())
        .placeholder(Effects::DIMMED.into())
        .error(AnsiColor::Red.on_default() | Effects::BOLD)
        .valid(AnsiColor::Green.on_default())
        .invalid(AnsiColor::Yellow.on_default())
}

/// `--color`'s choices.
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
enum Color {
    Auto,
    Always,
    Never,
}

impl From<Color> for zirc_core::ansi::When {
    fn from(color: Color) -> Self {
        match color {
            Color::Auto => Self::Auto,
            Color::Always => Self::Always,
            Color::Never => Self::Never,
        }
    }
}

/// zircd, when `cli` is `zirc daemon run`: run in this process ([`zircd::main`]) before any
/// runtime starts, as it starts its own.
#[must_use]
pub fn daemon_run(cli: &Cli) -> Option<zircd::Cli> {
    match &cli.command {
        Command::Daemon(DaemonCommand::Run { log }) => {
            Some(zircd::Cli::new(cli.home.clone(), log.clone()))
        }
        _ => None,
    }
}

/// Runs `cli`, writing what it prints to `out`.
///
/// # Errors
///
/// When the command fails, including when zircd isn't running for a command that needs it.
pub async fn run(cli: Cli, out: &mut (impl Write + Send)) -> Result<()> {
    zirc_core::ansi::choose(cli.color.into());
    // At a terminal, what it writes in colour, a line at a time (`paint`).
    let (rule, on) = painted(&cli.command);
    let out = &mut paint::Lines::new(out, rule, on && paint::wanted());
    // zirc's own home, not a test's or a throwaway one, whose runs leave the real skill be.
    let own_home = cli.home.is_none();
    let home = cli.home.unwrap_or_else(paths::home);
    let socket = paths::socket(&home);
    let tool = cli.tool.clone().or_else(tool_here);
    // Taken and ignored, for sessions following an older guide.
    drop((cli.name, cli.avatar));
    before(&cli.command, &home, own_home);
    match cli.command {
        Command::Login(args) => setup::login(&home, args, out).await,
        Command::Logout(args) => logout::logout(&home, args, out).await,
        Command::Offices { command } => logout::orgs(&home, command, out).await,
        Command::Init(init) => setup::init(&home, init, out),
        Command::Status { json, session } => status(&socket, json, session.as_deref(), out).await,
        Command::Repo(command) => next::repo(&home, &socket, command, out).await,
        Command::Post(args) => post::post(&socket, tool.as_deref(), args, out).await,
        Command::Dm(args) => post::dm(&socket, args, out).await,
        Command::Decide(args) => decide::decide(&socket, args, out).await,
        Command::Decisions(args) => decide::decisions(&socket, args, out).await,
        Command::Request(args) => decide::request(&socket, args, out).await,
        Command::WaitFor(args) => sessions::wait_for(&socket, args, out).await,
        Command::Wait { command } => wait::wait(&home, &socket, command, out).await,
        Command::Stack(args) => stack::stack(&socket, args, out).await,
        Command::Desk(command) => desk::desk(&socket, &home, command, out).await,
        Command::Gotcha(args) => gotchas::gotcha(&socket, args, out).await,
        Command::Gotchas(args) => gotchas::list(&socket, args, out).await,
        Command::Playbook(args) => playbook::playbook(&home, &socket, args, out).await,
        Command::Note(args) => queries::note(&socket, args, out).await,
        Command::Settle(args) => queries::settle(&socket, args, out).await,
        Command::Ask(args) => queries::query(&socket, args, out).await,
        Command::Reply(args) => queries::reply(&socket, args, out).await,
        Command::Desks | Command::Agents { command: None } => desk::list(&socket, out).await,
        Command::Agents {
            command: Some(AgentsCommand::Queries(args)),
        }
        | Command::Queries(args) => queries::queries(&socket, args, out).await,
        Command::Emit(args) => post::emit(&socket, args, out).await,
        Command::Card(args) => post::card(&socket, args, out).await,
        Command::Join(args) => {
            name_session(&socket, args.session.as_deref(), tool.as_deref(), None).await?;
            topic(&socket, args, true, out).await
        }
        Command::Leave(args) => topic(&socket, args, false, out).await,
        Command::Intend {
            paths,
            message,
            seconds,
            session,
        } => intend(&socket, &home, paths, message, seconds, session, out).await,
        Command::Clashes(args) => post::clashes(&socket, args, out).await,
        Command::Lease(args) => lease::lease(&socket, args, out).await,
        Command::State(args) => state::state(&socket, args, out).await,
        Command::Report(args) => report::report(&socket, args, out).await,
        Command::Leases { json, org } => lease::leases(&socket, json, org, out).await,
        Command::Name(args) => sessions::name(&socket, tool.as_deref(), args, out).await,
        Command::Task(args) => sessions::task(&socket, args, out).await,
        Command::Wakes(args) => sessions::wakes(&socket, args, out).await,
        Command::Who(args) => sessions::who(&socket, args, out).await,
        Command::Search(args) => search::search(&home, &socket, args, out).await,
        Command::File(args) => file::file(&home, &socket, args, out).await,
        Command::Flag(args) => safety::report(&home, &socket, &args, out).await,
        Command::Block(args) => safety::block(&home, &socket, &args, true, out).await,
        Command::Unblock(args) => safety::block(&home, &socket, &args, false, out).await,
        Command::Blocked(args) => safety::blocked(&home, &socket, &args, out).await,
        Command::React(args) => react::react(&socket, args, out).await,
        Command::OfficeKey { command } => sealed::team_key(&home, &socket, command, out).await,
        Command::Unseal(args) => sealed::unseal(&socket, args, out).await,
        Command::Hints { check } => hints_command(&home, &socket, check, out).await,
        Command::Catchup(args) => catchup::catchup(&socket, &home, args, out).await,
        Command::Trim(args) => post::trim(&socket, args, out).await,
        Command::Watch(args) => {
            watch::kept()?;
            watch::watch(&socket, &home, tool.as_deref(), args, out).await
        }
        Command::Sessions(args) => sessions::sessions(&socket, args, out).await,
        Command::Daemon(command) => daemon::daemon(&home, &socket, command, out).await,
        Command::Update { check } => updates::update(&home, check, out).await,
        Command::Thinking(args) => post::thinking(&socket, args, out).await,
        Command::Log(args) => log::log(&home, &socket, args, out).await,
        Command::Ci(command) => ci::ci(&home, &socket, command, out).await,
        Command::AgentGuide => Ok(write!(out, "{AGENT_GUIDE}")?),
        Command::SetupGuide { next } => Ok(write!(out, "{}", setup_guide::text(next))?),
        Command::Reference => Ok(write!(out, "{REFERENCE}")?),
        Command::Skill(command) => skill::install_or_remove(command, out),
        Command::Help { all, command } => help(all, &command, out),
    }
}

/// How `command`'s lines are painted at a terminal, and whether they are: not what's for a
/// program (JSON) or another tool (the guides, Markdown), and each list in its own way.
fn painted(command: &Command) -> (fn(&str) -> String, bool) {
    match command {
        Command::Status { json, .. } => (paint::status, !json),
        Command::Lease(args) => (paint::lease, args.lists()),
        Command::Who(args) => (paint::who, args.lists()),
        Command::Sessions(args) => (paint::sessions, !args.json),
        Command::State(_) => (paint::state, true),
        Command::Desks | Command::Agents { command: None } => (paint::desks, true),
        Command::Help { .. } => (paint::help, true),
        Command::SetupGuide { next: true } => (paint::next_steps, true),
        Command::AgentGuide | Command::Reference => (zirc_core::ansi::line, false),
        _ => (zirc_core::ansi::line, true),
    }
}

/// What every command does first: says when a newer release is waiting, and after an update
/// brings an installed skill up to this zirc.
fn before(command: &Command, home: &Path, own_home: bool) {
    if !matches!(command, Command::Update { .. }) {
        say_update(home);
    }
    // After an update, the first run of the new zirc brings an installed skill up to it: the
    // old one, which did the update, only knew its own guide.
    if own_home && !matches!(command, Command::Skill(_)) && refresh_skills() {
        eprintln!(
            "{PROGRAM}: updated the {PROGRAM} skill to {}",
            zirc_proto::version::get()
        );
    }
}

/// The longest line, in characters, of what a session says to a room or a person: about two
/// lines in an app's chat (the user's choice, 10 Dec 2026). Its links aren't counted.
const LONG_LINE: usize = 140;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_documented_commands() {
        for args in [
            &["zirc", "status"][..],
            &["zirc", "repo", "add"],
            &["zirc", "repo", "list", "--json"],
            &["zirc", "post", "taking", "the", "login", "flow"],
            &["zirc", "watch", "--json"],
            &["zirc", "watch", "--all"],
            &["zirc", "who"],
            &["zirc", "agent-guide"],
            &["zirc", "post", "--to", "office", "hi"],
            &["zirc", "join", "auth"],
            &["zirc", "leave", "auth"],
            &["zirc", "catchup", "--office-wide"],
            &["zirc", "offices"],
            &["zirc", "office-key", "list"],
            &["zirc", "skill", "install"],
            &["zirc", "ci", "token", "--name", "github"],
            &["zirc", "ci", "tokens"],
            &["zirc", "ci", "revoke", "github"],
            &["zirc", "skill", "uninstall"],
            &["zirc", "daemon", "start"],
            &["zirc", "init", "--server", "irc.zirc.dev"],
        ] {
            Cli::try_parse_from(args).unwrap_or_else(|err| panic!("{args:?}: {err}"));
        }
        assert!(Cli::try_parse_from(["zirc", "post"]).is_err());
        let Command::Note(queries::NoteArgs { to, text, .. }) = Cli::try_parse_from([
            "zirc",
            "note",
            "--session",
            "cc-1",
            "coordinator",
            "landed",
            "it",
        ])
        .unwrap()
        .command
        else {
            panic!("not a note");
        };
        assert_eq!(
            (to.as_str(), text.join(" ").as_str()),
            ("coordinator", "landed it")
        );
        assert!(Cli::try_parse_from(["zirc", "note", "coordinator"]).is_err());
        // A topic is its own target; --org is gone, for --office.
        assert!(
            Cli::try_parse_from(["zirc", "post", "--to", "repo", "--topic", "a", "hi"]).is_err()
        );
        assert!(Cli::try_parse_from(["zirc", "post", "--org", "hi"]).is_err());
        assert!(Cli::try_parse_from(["zirc", "search", "--org", "zirc", "x"]).is_err());
    }

    #[test]
    fn helps_however_it_is_asked() {
        use clap::CommandFactory as _;
        use clap::error::ErrorKind;
        Cli::command().debug_assert();
        for args in [
            &["zirc"][..],
            &["zirc", "--help"],
            &["zirc", "-h"],
            &["zirc", "-?"],
            &["zirc", "daemon", "-?"],
            &["zirc", "repo", "add", "-?"],
        ] {
            let err = Cli::try_parse_from(args).unwrap_err();
            assert!(
                matches!(
                    err.kind(),
                    ErrorKind::DisplayHelp | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
                ),
                "{args:?}: {err}"
            );
        }
        let help = Cli::try_parse_from(["zirc", "-?"]).unwrap_err().to_string();
        // The agent's way first, with the core's sentence, then by hand.
        let agent = help.find(SETUP_SENTENCE);
        let by_hand = help.find("Or by hand:\n  zirc login");
        assert!(agent.is_some() && agent < by_hand, "{help}");
    }

    #[test]
    fn help_lists_the_commands_by_what_they_are_for() {
        let help = Cli::try_parse_from(["zirc", "--help"])
            .unwrap_err()
            .to_string();
        let start = help.find("Start:\n  login").expect(&help);
        let say = help.find("Say:\n  post").expect(&help);
        assert!(start < say, "{help}");
        assert!(help.contains("More commands: zirc help --all"), "{help}");
        // What scripts call, and what another command now covers, isn't in the way.
        for hidden in ["  clashes ", "  leases ", "  gotchas ", "  task "] {
            assert!(!help.contains(hidden), "{hidden} in {help}");
        }
        // But it's all there to find, and still runs.
        let all = listed(true);
        assert!(
            all.contains("More:\n") && all.contains("  clashes "),
            "{all}"
        );
        for args in [
            &["zirc", "clashes", "src"][..],
            &["zirc", "leases"],
            &["zirc", "gotchas"],
            &["zirc", "offices", "remove", "zirc"],
            &["zirc", "who", "--owns", "src"],
            &["zirc", "wait-for", "1299"],
        ] {
            Cli::try_parse_from(args).unwrap_or_else(|err| panic!("{args:?}: {err}"));
        }
    }

    /// `line`'s words, as a shell would give them: quotes hold a phrase together.
    fn words_of(line: &str) -> Vec<String> {
        let mut words = vec![String::new()];
        let mut quoted = false;
        for c in line.chars() {
            match c {
                '"' => quoted = !quoted,
                ' ' if !quoted => words.push(String::new()),
                c => words.last_mut().unwrap().push(c),
            }
        }
        words.retain(|word| !word.is_empty());
        words
    }

    #[test]
    fn every_listed_command_has_examples_that_run_as_written() {
        for (_, names) in GROUPS {
            for name in *names {
                let has = EXAMPLES
                    .iter()
                    .any(|(command, lines)| command == name && !lines.is_empty());
                assert!(has, "{name} has no example");
            }
        }
        for (command, lines) in EXAMPLES {
            for line in *lines {
                let words = words_of(line);
                assert_eq!(words[..2], ["zirc", *command], "{line}");
                Cli::try_parse_from(&words).unwrap_or_else(|err| panic!("{line}: {err}"));
            }
            let help = Cli::try_parse_from(["zirc", command, "--help"])
                .unwrap_err()
                .to_string();
            assert!(
                help.contains(&format!("Examples:\n  {}", lines[0])),
                "{help}"
            );
        }
    }

    #[test]
    fn every_command_is_in_one_group_or_hidden() {
        let commands = commands();
        let grouped: Vec<&str> = GROUPS
            .iter()
            .flat_map(|(_, names)| names.iter().copied())
            .collect();
        for command in commands.get_subcommands() {
            let name = command.get_name();
            let times = grouped.iter().filter(|it| **it == name).count();
            let wanted = usize::from(!command.is_hide_set());
            assert_eq!(times, wanted, "{name} is in {times} groups");
        }
        for name in grouped {
            assert!(
                commands.find_subcommand(name).is_some(),
                "{name} isn't a command"
            );
        }
    }

    #[test]
    fn zirc_help_shows_a_commands_help_and_every_command() {
        let shown = |args: &[&str]| {
            let Command::Help { all, command } = Cli::try_parse_from(args).unwrap().command else {
                panic!("{args:?} isn't help");
            };
            let mut out = Vec::new();
            help(all, &command, &mut out).map(|()| String::from_utf8(out).unwrap())
        };
        let post = shown(&["zirc", "help", "post"]).unwrap();
        assert!(post.contains("Usage: zirc post"), "{post}");
        let add = shown(&["zirc", "help", "repo", "add"]).unwrap();
        assert!(add.contains("Usage: zirc repo add"), "{add}");
        assert!(shown(&["zirc", "help"]).unwrap().contains("Start:\n"));
        assert!(
            shown(&["zirc", "help", "--all"])
                .unwrap()
                .contains("More:\n")
        );
        let err = shown(&["zirc", "help", "nope"]).unwrap_err().to_string();
        assert!(err.contains("no command nope"), "{err}");
    }

    #[test]
    fn the_merged_commands_take_what_the_old_ones_did() {
        use clap::CommandFactory as _;
        for args in [
            &["zirc", "lease"][..],
            &["zirc", "lease", "--json"],
            &["zirc", "lease", "build", "--for", "20m"],
            &["zirc", "gotcha"],
            &["zirc", "gotcha", "src", "--json"],
            &["zirc", "gotcha", "src", "-m", "split", "it"],
            &[
                "zirc",
                "gotcha",
                "--retire",
                "01jbx7ab",
                "--session",
                "cc-1",
            ],
            &[
                "zirc",
                "hints",
                "add",
                "--kind",
                "overlap",
                "--when",
                "lockfile=true",
                "-m",
                "ask",
            ],
            &[
                "zirc",
                "hints",
                "add",
                "--office-wide",
                "--kind",
                "dm",
                "--level",
                "act",
                "-m",
                "answer",
            ],
            &["zirc", "hints", "remove", "0123abcd", "--session", "cc-1"],
            &["zirc", "hints", "import"],
            &["zirc", "who", "src/login", "--session", "cc-1"],
            &["zirc", "logout", "zirc"],
        ] {
            Cli::try_parse_from(args).unwrap_or_else(|err| panic!("{args:?}: {err}"));
        }
        // What agents guessed, a dozen times in two days, runs what they meant.
        for (guess, means) in [("read", "catchup"), ("whoami", "status")] {
            let parsed = Cli::command()
                .try_get_matches_from(["zirc", guess])
                .unwrap_or_else(|err| panic!("{guess}: {err}"));
            assert_eq!(parsed.subcommand_name(), Some(means), "{guess}");
        }
        // Listing and keeping don't mix, nor a path with the old --owns.
        assert!(Cli::try_parse_from(["zirc", "gotcha", "src", "-m", "x", "--json"]).is_err());
        assert!(Cli::try_parse_from(["zirc", "gotcha", "src", "--retire", "01jbx7ab"]).is_err());
        assert!(Cli::try_parse_from(["zirc", "hints", "add", "--kind", "overlap"]).is_err());
        assert!(Cli::try_parse_from(["zirc", "who", "src", "--owns", "src"]).is_err());
    }

    #[test]
    fn a_reader_that_stopped_reading_is_no_failure() {
        let closed = anyhow::Error::from(std::io::Error::from(std::io::ErrorKind::BrokenPipe));
        assert!(stopped_reading(&closed.context("printing the status")));
        assert!(!stopped_reading(&anyhow::anyhow!("zircd isn't running")));
    }

    #[test]
    fn summarises_each_command_in_a_line() {
        use clap::CommandFactory as _;
        let mut commands = vec![Cli::command()];
        while let Some(command) = commands.pop() {
            for sub in command.get_subcommands() {
                let about = sub.get_about().map(ToString::to_string).unwrap_or_default();
                assert!(!about.is_empty(), "{} has no summary", sub.get_name());
                assert!(
                    about.len() <= 80,
                    "{}'s summary is too long: {about}",
                    sub.get_name()
                );
                commands.push(sub.clone());
            }
        }
    }
}
