//! `zirc desk` and `zirc coworkers`: a coworker's desk sat at, left and spoken from, and how
//! the office's coworkers stand. Inside zirc a coworker's desk is still a role's one seat
//! ([`zirc_proto::roles`], [`zirc_proto::coworkers`]).

use std::io::Write;
use std::path::Path;

use anyhow::Result;
use clap::Subcommand;
use zirc_core::ipc::{Request, Response};
use zirc_proto::PROGRAM;
use zirc_proto::coworkers::Coworker;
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
        /// The coworker, by its name (John), its nick or its job (fixer).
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
        /// The coworker, by its name (John), its nick or its job (fixer).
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
        /// The coworker, by its name (John), its nick or its job (fixer).
        role: String,
    },
}

/// How long `zirc desk take` waits for the office's server to show the session at the desk
/// before it says it sits there. The lease's turn starts [`zirc_proto::leases::SETTLE`] after
/// it's asked for, and the server sees it as soon as it hears the request: a few seconds,
/// unless what this machine said before it was still going through.
const SEEN_WITHIN: std::time::Duration = std::time::Duration::from_secs(30);

/// How often `zirc desk take` asks the server how the desk stands, meanwhile.
const ASK_EVERY: std::time::Duration = std::time::Duration::from_millis(500);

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
                added_by,
            } = ask(socket, request).await?
            else {
                return Err(unexpected());
            };
            // The desk is this session's once the office's server shows it there: only then
            // does what it says as the coworker reach anyone, and only then do the apps show
            // it at the desk, so it says it sits there only then. Said once this machine had
            // asked, it was seen there 45 seconds later (1 Dec 2026).
            let seen = seen_at_desk(socket, &role.name, &session).await?;
            taken(out, &role, &seat, handover, added_by.as_deref(), seen)?;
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
            let shown = shown_of(&standing, &seat.role);
            match &seat.last {
                Some(last) => writeln!(out, "{}", last_words(shown, last))?,
                None => writeln!(out, "nobody has sat at {shown}'s desk before")?,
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

/// `zirc coworkers`: each coworker (a role, inside zirc) by its name and job, then its nick,
/// who sits at its desk, and what wakes it.
async fn roles(socket: &Path, out: &mut impl Write) -> Result<()> {
    listed(&standing(socket).await?, out)
}

/// [`roles`], from how the coworkers stand.
fn listed(standing: &Standing, out: &mut impl Write) -> Result<()> {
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
        // By the name people call it, then the nick IRC knows it by: an agent told to take
        // John's desk, or the fixer's, finds it here (30 Nov 2026).
        let coworker = standing.staff.coworker(&seat.role);
        let title = coworker.map_or_else(|| seat.role.clone(), Coworker::title);
        writeln!(out, "{title}")?;
        // A desk no session has sat at yet has no repository: the first to sit claims it.
        if seat.repository.is_empty() {
            writeln!(out, "  nick {}: {held}", seat.role)?;
        } else {
            writeln!(out, "  nick {} ({}): {held}", seat.role, seat.repository)?;
        }
        writeln!(out, "  wakes on: {}", seat.wakes_on.join("; "))?;
        if seat.holder.is_none() {
            writeln!(
                out,
                "  sit there: {}",
                zirc_proto::desk::take_command(coworker.map_or(&seat.role, Coworker::shown))
            )?;
        }
    }
    Ok(())
}

/// The name coworker `nick` is shown by, else its nick.
fn shown_of<'a>(standing: &'a Standing, nick: &'a str) -> &'a str {
    standing.staff.coworker(nick).map_or(nick, Coworker::shown)
}

/// Whether the office's server shows `session` on this machine at coworker `role`'s desk
/// within [`SEEN_WITHIN`], asking it every [`ASK_EVERY`].
async fn seen_at_desk(socket: &Path, role: &str, session: &str) -> Result<bool> {
    let Response::Status(status) = ask(socket, Request::Status).await? else {
        return Err(unexpected());
    };
    let Some(me) = status.nick else {
        return Ok(false);
    };
    let until = tokio::time::Instant::now() + SEEN_WITHIN;
    loop {
        if held_by(&standing(socket).await?, role, &me, session) {
            return Ok(true);
        }
        if tokio::time::Instant::now() + ASK_EVERY > until {
            return Ok(false);
        }
        tokio::time::sleep(ASK_EVERY).await;
    }
}

/// Whether `standing` has machine `me`'s `session` at coworker `role`'s desk.
fn held_by(standing: &Standing, role: &str, me: &str, session: &str) -> bool {
    standing
        .seats
        .iter()
        .filter(|seat| seat.role == role)
        .filter_map(|seat| seat.holder.as_ref())
        .any(|holder| holder.machine.eq_ignore_ascii_case(me) && holder.session.session == session)
}

/// How the roles stand, from the organisation's server.
async fn standing(socket: &Path) -> Result<Standing> {
    let Response::RoleStanding(standing) = ask(socket, Request::RoleStanding).await? else {
        return Err(unexpected());
    };
    Ok(standing)
}

/// The seat of the coworker meant by `role` ([`zirc_proto::coworkers::Staff::meant`]).
fn seat_of<'a>(standing: &'a Standing, role: &str) -> Result<&'a Seat> {
    let nick = if standing.staff.coworkers.is_empty() {
        role
    } else {
        standing
            .staff
            .meant(role)
            .map_err(anyhow::Error::msg)?
            .name
            .as_str()
    };
    standing
        .seats
        .iter()
        .find(|seat| seat.role == nick)
        .ok_or_else(|| {
            anyhow::anyhow!("there's no coworker {role}: `{PROGRAM} coworkers` lists them")
        })
}

/// What a session is told once it sits at the desk of the coworker shown as `name`, in
/// `repository`: `you're John, at your desk in web`.
fn sat_words(name: &str, repository: &str) -> String {
    format!("you're {name}, at your desk in {repository}")
}

/// What a session is told when its machine holds coworker `name`'s desk for it but the
/// office's server hasn't shown it there within [`SEEN_WITHIN`].
fn unseen_words(name: &str) -> String {
    format!(
        "asked for {name}'s desk, but the office doesn't show you there yet: nothing reaches \
         you as {name} until it does, which `{PROGRAM} coworkers` says"
    )
}

/// What `zirc desk take` says once the desk is the session's: whose it is (or, unless `seen`
/// by the office's server, that it isn't yet), its brief, who added it, what wakes it, who
/// sat there last and what they left.
fn taken(
    out: &mut impl Write,
    role: &zirc_proto::roles::Definition,
    seat: &zirc_proto::desk::Seat,
    handover: Option<zirc_proto::desk::Handover>,
    added_by: Option<&str>,
    seen: bool,
) -> Result<()> {
    if seen {
        writeln!(out, "{}", sat_words(role.shown(), &role.repository))?;
    } else {
        writeln!(out, "{}", unseen_words(role.shown()))?;
    }
    writeln!(out, "  ↳ brief: {}", role.brief.trim())?;
    if let Some(owner) = added_by {
        writeln!(out, "  ↳ {}", added_by_words(owner))?;
    }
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
    Ok(())
}

/// Who added the coworker, `owner` by nick, and how to tell them something as it: whom a
/// brief that says to keep its owner up to date means.
fn added_by_words(owner: &str) -> String {
    format!(
        "added by {owner}, whom you tell as the coworker with {PROGRAM} desk say --to {owner} \"…\""
    )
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
    fn a_desk_taken_says_who_added_the_coworker_and_how_to_tell_them() {
        assert_eq!(
            added_by_words("mattias"),
            format!(
                "added by mattias, whom you tell as the coworker with {PROGRAM} desk say --to mattias \"…\""
            )
        );
    }

    #[test]
    fn coworkers_are_listed_by_name_and_job_then_nick() {
        use zirc_proto::coworkers::Staff;
        let coworker = |nick: &str, shown: &str, job: &str| Coworker {
            name: nick.into(),
            shown_name: Some(shown.into()),
            jobs: vec![job.into()],
            repository: Some("monorepo".into()),
            picture: None,
            hue: None,
            added_by: None,
            hired: None,
        };
        let staff = Staff {
            coworkers: vec![
                coworker("fixer", "John", "fixer"),
                coworker("mary_jane", "Mary Jane", "oncall"),
            ],
            jobs: Vec::new(),
        };
        let seat = |role: &str, holder: Option<Holder>| Seat {
            role: role.into(),
            repository: "monorepo".into(),
            holder,
            last: None,
            waiting: 0,
            wakes_on: vec!["a direct message".into()],
            woke_today: 0,
        };
        let holder = Holder {
            machine: "m3-mac".into(),
            since: 1,
            session: zirc_proto::session::SessionCard {
                session: "cc-1".into(),
                name: None,
                title: None,
                tool: None,
            },
        };
        let standing = Standing {
            listing: zirc_proto::roles::Listing {
                roles: staff.desks(),
                ..Default::default()
            },
            seats: vec![seat("fixer", Some(holder)), seat("mary_jane", None)],
            staff,
        };
        let mut out = Vec::new();
        listed(&standing, &mut out).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "John · Fixer\n  nick fixer (monorepo): cc-1 at the desk, on m3-mac\n  wakes on: a \
             direct message\nMary Jane · On-call\n  nick mary_jane (monorepo): Desk empty, in \
             monorepo\n  wakes on: a direct message\n  sit there: zirc desk take 'Mary Jane'\n"
        );
        // `zirc desk last` finds the desk by name or job too.
        assert_eq!(seat_of(&standing, "john").unwrap().role, "fixer");
        assert_eq!(seat_of(&standing, "On-call").unwrap().role, "mary_jane");
        assert!(seat_of(&standing, "noor").is_err());
    }

    /// `zirc desk take` says a session sits there once the server shows that session, on
    /// that machine, at that desk: not another desk, machine or session.
    #[test]
    fn a_desk_is_seen_taken_by_this_machines_session_alone() {
        let seat = |role: &str, holder: Option<Holder>| Seat {
            role: role.into(),
            repository: "monorepo".into(),
            holder,
            last: None,
            waiting: 0,
            wakes_on: Vec::new(),
            woke_today: 0,
        };
        let holder = Holder {
            machine: "m3-mac".into(),
            since: 1,
            session: zirc_proto::session::SessionCard {
                session: "cc-1".into(),
                name: None,
                title: None,
                tool: None,
            },
        };
        let standing = Standing {
            seats: vec![seat("fixer", Some(holder)), seat("oncall", None)],
            ..Default::default()
        };
        assert!(held_by(&standing, "fixer", "M3-Mac", "cc-1"));
        assert!(!held_by(&standing, "oncall", "m3-mac", "cc-1"));
        assert!(!held_by(&standing, "fixer", "henrik-mbp", "cc-1"));
        assert!(!held_by(&standing, "fixer", "m3-mac", "cc-2"));
    }

    #[test]
    fn a_desk_the_office_doesnt_show_taken_yet_isnt_said_sat_at() {
        assert_eq!(
            unseen_words("Grace"),
            format!(
                "asked for Grace's desk, but the office doesn't show you there yet: nothing \
                 reaches you as Grace until it does, which `{PROGRAM} coworkers` says"
            )
        );
    }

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
