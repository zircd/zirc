//! `zirc desk` and `zirc coworkers`: a coworker's desk sat at, left and spoken from, and how
//! the office's coworkers stand. Inside zirc a coworker's desk is still a role's one seat
//! ([`zirc_proto::roles`], [`zirc_proto::coworkers`]).

use std::io::Write;
use std::path::Path;

use anyhow::Result;
use clap::Subcommand;
use zirc_core::ipc::{Request, Response};
use zirc_proto::PROGRAM;
use zirc_proto::desk::{Holder, Seat};
use zirc_proto::roles::Standing;

use crate::args::session_or_user;
use crate::client::{ask, unexpected};

// `zirc desk`'s commands: their doc comments are their --help.
#[derive(Debug, Subcommand)]
pub(crate) enum DeskCommand {
    /// Sit at a coworker's desk, by its name, in a checkout of its repository.
    ///
    /// Prints the coworker's job: what it does is your job from now on. You stay while your
    /// watch runs; leaving, or your session ending, frees the desk. Refused while another
    /// session sits there. The first session to sit at a new coworker's desk sets the
    /// repository it works in, from the checkout this runs in.
    Take {
        /// The coworker, by its name (John) or its nick (john).
        role: String,
        /// Your session. Defaults to $ZIRC_SESSION, then $USER.
        #[arg(long, env = "ZIRC_SESSION")]
        session: Option<String>,
    },
    /// Leave the desk you sit at.
    Leave {
        /// Your session. Defaults to $ZIRC_SESSION, then $USER.
        #[arg(long, env = "ZIRC_SESSION")]
        session: Option<String>,
    },
    /// Free a coworker's desk from a session on this machine whose watch has stopped.
    ///
    /// For a session that quit without leaving the desk, which keeps it while zircd hasn't
    /// seen its watch go. Refused while that session's watch runs (ask it to leave) or when
    /// a session on another machine sits there. Then take it with `zirc desk take`.
    Free {
        /// The coworker, by its name (John) or its nick (john).
        role: String,
        /// Your session. Defaults to $ZIRC_SESSION, then $USER.
        #[arg(long, env = "ZIRC_SESSION")]
        session: Option<String>,
    },
    /// Say something as the coworker at whose desk you sit, to someone or in #agents.
    ///
    /// With --about, it's what you did about what woke you, in one line, which people read
    /// on that wake's card: the id is the one in brackets on the wake's line.
    Say {
        /// Whom to, by nick: someone who wrote to the coworker. Without it, #agents.
        #[arg(long, conflicts_with = "about")]
        to: Option<String>,
        /// What a wake was about, by the id in brackets on its line: this says what you
        /// did about it.
        #[arg(long)]
        about: Option<String>,
        /// With --about: it's done, so a wake about it after this is a card of its own.
        #[arg(long, requires = "about")]
        done: bool,
        /// The message it answers, by the id your watch showed.
        #[arg(long)]
        reply_to: Option<String>,
        /// Your session. Defaults to $ZIRC_SESSION, then $USER.
        #[arg(long, env = "ZIRC_SESSION")]
        session: Option<String>,
        /// What to say, or - to read it from stdin.
        #[arg(required = true)]
        text: Vec<String>,
    },
    /// Say which session sat at a coworker's desk last, to ask it how things stood.
    ///
    /// Ask it with `zirc ask --to`.
    Last {
        /// The coworker, by its nick, such as john.
        role: String,
    },
}

/// How long past [`zirc_proto::leases::SETTLE`] `zirc desk take` waits, for the lease's turn
/// to have started here as the server sees it.
const SETTLE_MARGIN_MS: u64 = 500;

/// `zirc desk`.
pub(crate) async fn desk(
    socket: &Path,
    home: &Path,
    command: DeskCommand,
    out: &mut impl Write,
) -> Result<()> {
    match command {
        DeskCommand::Take { role, session } => {
            let (repo, _) = crate::gotchas::here(socket, &[]).await?;
            let session = session_or_user(session);
            let request = Request::RoleTake {
                role,
                session: session.clone(),
                repo: Some(repo.scope.trim_start_matches('#').to_owned()),
            };
            let Response::RoleTaken {
                role,
                seat,
                handover,
            } = ask(socket, request).await?
            else {
                return Err(unexpected());
            };
            // The desk is this session's once its lease settles: only then does what it says
            // as the coworker reach anyone, so it says it sits there only then.
            tokio::time::sleep(std::time::Duration::from_millis(
                zirc_proto::leases::SETTLE + SETTLE_MARGIN_MS,
            ))
            .await;
            writeln!(out, "{}", sat_words(role.shown(), &role.repository))?;
            writeln!(out, "  ↳ brief: {}", role.brief.trim())?;
            writeln!(out, "  ↳ wakes on: {}", role.wakes_on().join("; "))?;
            if let Some(last) = &seat.last {
                writeln!(out, "  ↳ {}", last_words(&role.name, last))?;
            }
            // What the last session at the desk left, so this one carries on as the coworker.
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.as_secs());
            for line in handover.map(|h| h.lines(now)).unwrap_or_default() {
                writeln!(out, "  ↳ {line}")?;
            }
            // Such as renaming the session after the coworker, so its user sees whose desk it is.
            let who = role.shown().to_owned();
            let hint =
                crate::hints::shown_once(socket, home, &session, |hints| hints.at_desk(&who));
            write!(out, "{}", hint.await)?;
            Ok(())
        }
        DeskCommand::Leave { session } => {
            let request = Request::RoleLeave {
                session: session_or_user(session),
            };
            let Response::Done = ask(socket, request).await? else {
                return Err(unexpected());
            };
            Ok(writeln!(out, "left the desk")?)
        }
        DeskCommand::Free { role, session } => {
            let request = Request::RoleFree {
                role,
                session: session_or_user(session),
            };
            let Response::RoleFreed { role, session } = ask(socket, request).await? else {
                return Err(unexpected());
            };
            writeln!(out, "freed {role}'s desk from {session}")?;
            Ok(writeln!(
                out,
                "  ↳ take it with {}",
                zirc_proto::desk::take_command(&role)
            )?)
        }
        DeskCommand::Say {
            to,
            reply_to,
            about,
            done,
            session,
            text,
        } => {
            let request = Request::RoleSay {
                session: session_or_user(session),
                to: to.clone(),
                reply_to,
                about,
                done,
                text: crate::args::words(&text)?,
            };
            let Response::Done = ask(socket, request).await? else {
                return Err(unexpected());
            };
            let to = to.as_deref().unwrap_or(zirc_proto::AGENTS_CHANNEL);
            Ok(writeln!(out, "said to {to}")?)
        }
        DeskCommand::Last { role } => {
            let standing = standing(socket).await?;
            let seat = seat_of(&standing, &role)?;
            match &seat.last {
                Some(last) => writeln!(out, "{}", last_words(&role, last))?,
                None => writeln!(out, "nobody has sat at {role}'s desk before")?,
            }
            Ok(())
        }
    }
}

/// `zirc coworkers`, or with `avatars`, `zirc avatars`: the pictures `--avatar` takes.
pub(crate) async fn list(socket: &Path, avatars: bool, out: &mut impl Write) -> Result<()> {
    if avatars {
        return Ok(write!(out, "{}", crate::avatars_text())?);
    }
    roles(socket, out).await
}

/// `zirc coworkers`: each coworker (a role, inside zirc), who sits at its desk, and what wakes
/// it.
async fn roles(socket: &Path, out: &mut impl Write) -> Result<()> {
    let standing = standing(socket).await?;
    if standing.listing.roles.is_empty() {
        writeln!(out, "no coworkers: add one on zirc.dev")?;
        return Ok(());
    }
    for seat in &standing.seats {
        let held = seat.status(
            seat.holder
                .as_ref()
                .map_or("", |holder| holder.machine.as_str()),
        );
        // A desk no session has sat at yet has no repository: the first to sit claims it.
        if seat.repository.is_empty() {
            writeln!(out, "{}: {held}", seat.role)?;
        } else {
            writeln!(out, "{} ({}): {held}", seat.role, seat.repository)?;
        }
        writeln!(out, "  wakes on: {}", seat.wakes_on.join("; "))?;
        if seat.holder.is_none() {
            writeln!(
                out,
                "  sit there: {}",
                zirc_proto::desk::take_command(&seat.role)
            )?;
        }
    }
    Ok(())
}

/// How the roles stand, from the organisation's server.
async fn standing(socket: &Path) -> Result<Standing> {
    let Response::RoleStanding(standing) = ask(socket, Request::RoleStanding).await? else {
        return Err(unexpected());
    };
    Ok(standing)
}

fn seat_of<'a>(standing: &'a Standing, role: &str) -> Result<&'a Seat> {
    standing
        .seats
        .iter()
        .find(|seat| seat.role == role)
        .ok_or_else(|| {
            anyhow::anyhow!("there's no coworker {role}: `{PROGRAM} coworkers` lists them")
        })
}

/// What a session is told once it sits at the desk of the coworker shown as `name`, in
/// `repository`: `you're John, at your desk in web`.
fn sat_words(name: &str, repository: &str) -> String {
    format!("you're {name}, at your desk in {repository}")
}

/// Which session sat at `role`'s desk last, and how to ask it.
fn last_words(role: &str, last: &Holder) -> String {
    format!(
        "{} on {} sat at {role}'s desk last: ask it with {PROGRAM} ask --to {}/{} \"…\"",
        last.who_with_tool(),
        last.machine,
        last.machine,
        last.session.session
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_how_to_ask_the_last_holder() {
        let last = Holder {
            machine: "henrik-mbp".into(),
            since: 1,
            session: zirc_proto::session::SessionCard {
                session: "cc-1".into(),
                name: Some("main-fix".into()),
                title: None,
                tool: None,
            },
        };
        assert_eq!(
            last_words("fixer", &last),
            "main-fix on henrik-mbp sat at fixer's desk last: ask it with zirc ask --to \
             henrik-mbp/cc-1 \"…\""
        );
    }
}
