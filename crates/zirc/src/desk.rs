//! `zirc desk` and `zirc coworkers`: a coworker's desk sat at, left and spoken from, and how
//! the office's coworkers stand. Inside zirc a coworker's desk is still a role's one seat
//! ([`zirc_proto::roles`], [`zirc_proto::coworkers`]).

use std::io::Write;
use std::path::Path;

use anyhow::{Result, bail};
use clap::Subcommand;
use zirc_core::desk_edit;
use zirc_core::ipc::{Request, Response, Target};
use zirc_proto::PROGRAM;
use zirc_proto::coworkers::Coworker;
use zirc_proto::desk::Seat;
use zirc_proto::desk_edit::Change;
use zirc_proto::roles::Standing;

use crate::args::session_or_user;
use crate::client::{ask, unexpected};

// `zirc desk`'s commands: their doc comments are their --help.
#[derive(Debug, Subcommand)]
pub(crate) enum DeskCommand {
    /// Take a desk, by its name, in a checkout of its repository.
    ///
    /// You're then the session at the desk. Prints what the desk is for: that's yours to do from
    /// now on. You stay while your watch runs; leaving, or your session ending, frees the desk. Refused while another
    /// session sits there. The first session to sit at a new desk sets the
    /// repository it works in, from the checkout this runs in.
    Take {
        /// The desk, by its name, such as Fixer.
        role: String,
        /// Your session. Defaults to $ZIRC_SESSION, then your tool's session, then $USER.
        #[arg(long, env = "ZIRC_SESSION")]
        session: Option<String>,
    },
    /// Leave the desk you sit at, with a note for the next session there.
    ///
    /// The note is said in #agents as the desk, and the next session to take it reads it
    /// first. --no-note leaves with none.
    Leave {
        /// What the next session at the desk should know: what's half done, what's next.
        #[arg(long, value_name = "TEXT", conflicts_with = "no_note")]
        note: Option<String>,
        /// Leave no note.
        #[arg(long)]
        no_note: bool,
        /// Your session. Defaults to $ZIRC_SESSION, then your tool's session, then $USER.
        #[arg(long, env = "ZIRC_SESSION")]
        session: Option<String>,
    },
    /// Free a desk from a session on this machine whose watch has stopped.
    ///
    /// For a session that quit without leaving the desk, which keeps it while zircd hasn't
    /// seen its watch go. Refused while that session's watch runs (ask it to leave) or when
    /// a session on another machine sits there. Then take it with `zirc desk take`.
    Free {
        /// The desk, by its name, such as Fixer.
        role: String,
        /// Your session. Defaults to $ZIRC_SESSION, then your tool's session, then $USER.
        #[arg(long, env = "ZIRC_SESSION")]
        session: Option<String>,
    },
    /// Say something as the desk you sit at, to someone or in #agents.
    ///
    /// With --about, it's what you did about what woke you, in one line, which people read
    /// on that wake's card: the id is the one in brackets on the wake's line.
    Say {
        /// Whom to, by nick: someone who wrote to the desk. Without it, #agents.
        #[arg(long, conflicts_with = "about")]
        to: Option<String>,
        /// What a wake was about, by the id in brackets on its line: this says what you
        /// did about it.
        #[arg(long)]
        about: Option<String>,
        /// With --about: it's done, so a wake about it after this is a card of its own.
        #[arg(long, requires = "about")]
        done: bool,
        /// With --about: open, working, waiting or done. Open hands work back.
        #[arg(long, requires = "about", conflicts_with = "done")]
        status: Option<zirc_proto::incident::WorkStatus>,
        /// With --about: it's done, fixed by what landed in this build, by number.
        #[arg(long, requires = "about", conflicts_with_all = ["status", "handed", "nothing"])]
        landed: Option<String>,
        /// With --about: it's done here, as this session or desk took it.
        #[arg(long, requires = "about", conflicts_with_all = ["status", "nothing"])]
        handed: Option<String>,
        /// With --about: it's done, and needed nothing.
        #[arg(long, requires = "about", conflicts_with = "status")]
        nothing: bool,
        /// The message it answers, by the id your watch showed.
        #[arg(long)]
        reply_to: Option<String>,
        /// Your session. Defaults to $ZIRC_SESSION, then your tool's session, then $USER.
        #[arg(long, env = "ZIRC_SESSION")]
        session: Option<String>,
        /// What to say, or - to read it from stdin: the fact, in a line of at most 140
        /// characters. Not needed when --landed, --handed, --nothing or --status says it.
        #[arg(required_unless_present_any = ["landed", "handed", "nothing", "status"])]
        text: Vec<String>,
    },
    /// Say which session sat at a desk last, to ask it how things stood.
    ///
    /// Ask it with `zirc ask --to`.
    Last {
        /// The desk, by its name, such as Fixer.
        role: String,
    },
    /// Add a desk to the office: its name, what it's for and what wakes it, its own.
    ///
    /// A name is enough; --from fills the rest in from a template, a ready-made role such as
    /// fixer or one of the office's own, and what else you give replaces what it fills in.
    /// Said in #agents, with any desk it now shares a signal with, and kept in the office's
    /// changes on zirc.dev. A session takes it with `zirc desk take`, and the first to sit
    /// there sets its repository.
    Add {
        /// What people call it, such as Fixer.
        name: String,
        /// The template it starts from, such as fixer.
        #[arg(long, value_name = "TEMPLATE")]
        from: Option<String>,
        /// What it does, given to each session that sits there.
        #[arg(long = "does", alias = "brief", value_name = "TEXT")]
        brief: Option<String>,
        #[command(flatten)]
        wakes: Wakes,
        /// Your session. Defaults to $ZIRC_SESSION, then your tool's session, then $USER.
        #[arg(long, env = "ZIRC_SESSION")]
        session: Option<String>,
    },
    /// Change a desk's name, what it's for or what wakes it.
    ///
    /// It changes that desk alone. Signals may overlap: the line in #agents names any desk it
    /// now shares one with, and what comes wakes one of them. `zirc desks` shows each desk as
    /// it stands.
    Edit {
        /// The desk, by its name, such as Fixer.
        role: String,
        /// Its new name. Its handle changes with it, which needs --delete-messages and is
        /// refused while a session sits at the desk.
        #[arg(long)]
        name: Option<String>,
        /// With --name: delete everyone's direct messages with the desk, which go with the
        /// handle it has.
        #[arg(long, requires = "name")]
        delete_messages: bool,
        /// What it does, in place of what it says now.
        #[arg(long = "does", alias = "brief", value_name = "TEXT")]
        brief: Option<String>,
        #[command(flatten)]
        wakes: Wakes,
        /// Your session. Defaults to $ZIRC_SESSION, then your tool's session, then $USER.
        #[arg(long, env = "ZIRC_SESSION")]
        session: Option<String>,
    },
    /// Remove a desk from the office, unless a session sits there.
    ///
    /// Refused while one does, naming it to ask to leave.
    Remove {
        /// The desk, by its name, such as Fixer.
        role: String,
        /// Your session. Defaults to $ZIRC_SESSION, then your tool's session, then $USER.
        #[arg(long, env = "ZIRC_SESSION")]
        session: Option<String>,
    },
}

/// What wakes a desk, besides a direct message: each given replaces what it had.
#[derive(Debug, clap::Args)]
pub(crate) struct Wakes {
    /// What wakes it, one trigger each time it's given, as TOML: `{ said = "refund" }`,
    /// `{ landed = ["server"] }`, `{ failed = ["."] }`, `{ reaction = "🐛" }`,
    /// `{ state = "master", level = "broken" }`,
    /// `{ every = "1d", at = "09:00", instruction = "post the day's notes" }`. A schedule says
    /// what to do. `none` for nothing.
    #[arg(long = "wakes", value_name = "TRIGGER")]
    triggers: Vec<String>,
    /// The kinds of report that wake it, comma-separated, such as `error,incident`; a kind
    /// that isn't one is answered with those that are. `none` for none.
    #[arg(long, value_name = "KINDS")]
    reports: Option<String>,
}

impl Wakes {
    /// Sets in `change` the triggers and kinds of report given, leaving what isn't.
    fn set(&self, change: &mut Change) -> Result<()> {
        if !self.triggers.is_empty() {
            change.triggers =
                Some(desk_edit::triggers(&self.triggers).map_err(anyhow::Error::msg)?);
        }
        if let Some(reports) = &self.reports {
            change.reports = Some(desk_edit::reports(reports).map_err(anyhow::Error::msg)?);
        }
        Ok(())
    }
}

/// `zirc desk add`, `edit` or `remove`: zircd asked to make the change, and the line it said
/// in #agents printed.
async fn change_desk(socket: &Path, command: DeskCommand, out: &mut impl Write) -> Result<()> {
    let (how, mut change, wakes) = match command {
        DeskCommand::Add {
            name,
            from,
            brief,
            wakes,
            session,
        } => {
            let change = Change {
                name: Some(name),
                from,
                brief,
                session: session_or_user(session),
                ..Change::default()
            };
            (desk_edit::How::Add, change, Some(wakes))
        }
        DeskCommand::Edit {
            role,
            name,
            delete_messages,
            brief,
            wakes,
            session,
        } => {
            let change = Change {
                desk: Some(role),
                name,
                delete_messages,
                brief,
                session: session_or_user(session),
                ..Change::default()
            };
            (desk_edit::How::Edit, change, Some(wakes))
        }
        DeskCommand::Remove { role, session } => {
            let change = Change {
                desk: Some(role),
                session: session_or_user(session),
                ..Change::default()
            };
            (desk_edit::How::Remove, change, None)
        }
        _ => return Err(unexpected()),
    };
    if let Some(wakes) = wakes {
        wakes.set(&mut change)?;
    }
    let repo = std::env::current_dir()?;
    let request = Request::DeskChange { repo, how, change };
    let Response::DeskChanged { line } = ask(socket, request).await? else {
        return Err(unexpected());
    };
    Ok(writeln!(out, "{line}")?)
}

/// How long `zirc desk take` waits for the office's server to show the session at the desk
/// before it says it sits there. The lease's turn starts [`zirc_proto::leases::SETTLE`] after
/// it's asked for, and the server sees it as soon as it hears the request: a few seconds,
/// unless what this machine said before it was still going through.
const SEEN_WITHIN: std::time::Duration = std::time::Duration::from_secs(30);

/// How often `zirc desk take` asks the server how the desk stands, meanwhile.
const ASK_EVERY: std::time::Duration = std::time::Duration::from_millis(500);

/// What `zirc desk leave` says given neither --note nor --no-note: it asks for a note.
const LEAVE_NOTE: &str = "leave a note for the next session at the desk, what's half done and \
    what's next: zirc desk leave --note \"…\" (or --no-note)";

/// `zirc desk leave`: says the session's `note` for the next session at the desk as the
/// desk, in `#agents`, where the office's server keeps it ([`zirc_proto::desk::HANDOVER`]),
/// then leaves; with neither a note nor `no_note`, asks for one ([`LEAVE_NOTE`]).
async fn leave(
    socket: &Path,
    note: Option<String>,
    no_note: bool,
    session: String,
    out: &mut impl Write,
) -> Result<()> {
    let note = match note {
        Some(note) => Some(crate::args::words(&[note])?),
        None if no_note => None,
        None => bail!(LEAVE_NOTE),
    };
    if let Some(note) = &note {
        let request = Request::Post {
            repo: std::env::current_dir()?,
            session: session.clone(),
            text: zirc_proto::desk::handover(note),
            to: Target::Agents,
            app: None,
            everyone: false,
            reply: None,
        };
        let Response::Channel { .. } = ask(socket, request).await? else {
            return Err(unexpected());
        };
    }
    let Response::Done = ask(socket, Request::RoleLeave { session }).await? else {
        return Err(unexpected());
    };
    if note.is_some() {
        writeln!(out, "left the desk, and a note for the next session there")?;
    } else {
        writeln!(out, "left the desk")?;
    }
    Ok(())
}

/// What `zirc desk say` says, from its words: none when its data says it; about a report,
/// one line, as its card shows it. Refused when it's hard to read
/// ([`crate::post::hard_to_read`]).
fn said(text: &[String], about: bool) -> Result<String> {
    let text = if text.is_empty() {
        String::new()
    } else {
        crate::args::words(text)?
    };
    let line = about.then(|| text.split_whitespace().collect::<Vec<_>>().join(" "));
    anyhow::ensure!(
        !crate::post::hard_to_read(line.as_deref().unwrap_or(&text)),
        crate::post::PROSE_REFUSED
    );
    Ok(text)
}

/// How `zirc desk say` says a report ended, from `--landed`, `--handed` and `--nothing`,
/// of which clap lets one through. A build said as `build 15819` is its number.
fn ending(
    landed: Option<String>,
    handed: Option<String>,
    nothing: bool,
) -> Option<zirc_proto::incident::Ending> {
    use zirc_proto::incident::Ending;
    match (landed, handed, nothing) {
        (Some(build), ..) => Some(Ending::Landed {
            build: build.trim_start_matches("build ").trim().to_owned(),
        }),
        (_, Some(to), _) => Some(Ending::Handed { to }),
        (.., true) => Some(Ending::Nothing),
        _ => None,
    }
}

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
            taken(
                out,
                &role,
                &seat,
                handover.as_ref(),
                added_by.as_deref(),
                seen,
            )?;
            // Such as renaming the session after the coworker, so its user sees whose desk it is.
            let who = role.shown().to_owned();
            let hint =
                crate::hints::shown_once(socket, home, &session, |hints| hints.at_desk(&who));
            write!(out, "{}", hint.await)?;
            Ok(())
        }
        DeskCommand::Leave {
            note,
            no_note,
            session,
        } => leave(socket, note, no_note, session_or_user(session), out).await,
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
            status,
            landed,
            handed,
            nothing,
            session,
            text,
        } => {
            let ended = ending(landed, handed, nothing);
            let request = Request::RoleSay {
                session: session_or_user(session),
                to: to.clone(),
                reply_to,
                text: said(&text, about.is_some())?,
                about,
                done: done
                    || ended.is_some()
                    || status == Some(zirc_proto::incident::WorkStatus::Done),
                status,
                ended,
            };
            let Response::Done = ask(socket, request).await? else {
                return Err(unexpected());
            };
            let to = to.as_deref().unwrap_or(zirc_proto::AGENTS_CHANNEL);
            Ok(writeln!(out, "said to {to}")?)
        }
        command @ (DeskCommand::Add { .. }
        | DeskCommand::Edit { .. }
        | DeskCommand::Remove { .. }) => change_desk(socket, command, out).await,
        DeskCommand::Last { role } => {
            let standing = standing(socket).await?;
            let seat = seat_of(&standing, &role)?;
            let shown = shown_of(&standing, &seat.role);
            match &seat.last {
                Some(last) => writeln!(out, "{}", zirc_proto::desk::last_words(shown, last))?,
                None => writeln!(out, "nobody has sat at {shown}'s desk before")?,
            }
            Ok(())
        }
    }
}

/// `zirc desks`.
pub(crate) async fn list(socket: &Path, out: &mut impl Write) -> Result<()> {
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
        writeln!(
            out,
            "no desks: add one with {PROGRAM} desk add, or on zirc.dev"
        )?;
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
        // What it's for, so an agent reads it before it changes it with `zirc desk edit`.
        if let Some(role) = standing.listing.roles.iter().find(|r| r.name == seat.role) {
            writeln!(
                out,
                "  what it does: {}",
                role.brief.trim().replace('\n', "\n    ")
            )?;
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

/// What a session's first watch in a repository says of the office's desks, so it knows
/// which names it's asked about are desks (`zirc dm --to <desk>`): none for an office with
/// none, or a zircd that can't say.
pub(crate) async fn names_line(socket: &Path, org: Option<&str>) -> Option<String> {
    let Ok(Response::RoleStanding(standing)) =
        crate::client::ask_in(socket, org, Request::RoleStanding).await
    else {
        return None;
    };
    names_of(&standing)
}

/// [`names_line`], from how the desks stand.
fn names_of(standing: &Standing) -> Option<String> {
    let mut names: Vec<&str> = standing
        .seats
        .iter()
        .map(|seat| shown_of(standing, &seat.role))
        .collect();
    names.dedup();
    (!names.is_empty()).then(|| {
        format!(
            "{PROGRAM}: this office's desks: {}. Ask one with {PROGRAM} dm --to <desk>",
            names.join(", ")
        )
    })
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
        .ok_or_else(|| anyhow::anyhow!("there's no desk {role}: `{PROGRAM} desks` lists them"))
}

/// What `zirc desk take` says once the desk is the session's ([`zirc_proto::desk::take_lines`]).
fn taken(
    out: &mut impl Write,
    role: &zirc_proto::roles::Definition,
    seat: &zirc_proto::desk::Seat,
    handover: Option<&zirc_proto::desk::Handover>,
    added_by: Option<&str>,
    seen: bool,
) -> Result<()> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let lines = zirc_proto::desk::take_lines(role, seat, handover, added_by, seen, now);
    for line in lines {
        writeln!(out, "{line}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zirc_proto::desk::Holder;

    /// John at the fixer's desk, and Mary Jane's desk empty.
    fn two_desks() -> Standing {
        use zirc_proto::coworkers::Staff;
        let coworker = |nick: &str, shown: &str, job: &str| Coworker {
            brief: None,
            triggers: Vec::new(),
            reports: Vec::new(),
            template: None,
            name: nick.into(),
            shown_name: Some(shown.into()),
            jobs: vec![job.into()],
            repository: Some("monorepo".into()),
            picture: None,
            hue: None,
            added_by: None,
            hired: None,
            seats: 1,
        };
        let staff = Staff {
            former: Vec::new(),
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
        Standing {
            listing: zirc_proto::roles::Listing {
                roles: staff.desks(),
                ..Default::default()
            },
            seats: vec![seat("fixer", Some(holder)), seat("mary_jane", None)],
            staff,
        }
    }

    #[test]
    fn a_first_watch_names_the_desks_to_ask() {
        assert_eq!(
            names_of(&two_desks()).unwrap(),
            "zirc: this office's desks: John, Mary Jane. Ask one with zirc dm --to <desk>"
        );
        assert_eq!(names_of(&Standing::default()), None);
    }

    #[test]
    fn desks_are_listed_by_their_one_name_then_nick() {
        let mut out = Vec::new();
        listed(&two_desks(), &mut out).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "John\n  nick fixer (monorepo): cc-1 at the desk, on m3-mac\n  what it does: Nothing \
             yet: does what it's asked in a direct message.\n  wakes on: a direct message\nMary \
             Jane\n  nick mary_jane (monorepo): Empty, in monorepo\n  what it does: Nothing yet: does \
             what it's asked in a direct message.\n  wakes on: a direct message\n  sit there: \
             zirc desk take 'Mary Jane'\n"
        );
    }

    /// `zirc desk last` finds the desk by its one name or nick, never a role.
    #[test]
    fn desks_are_found_by_their_one_name_or_nick() {
        let standing = two_desks();
        assert_eq!(seat_of(&standing, "john").unwrap().role, "fixer");
        assert_eq!(seat_of(&standing, "Mary Jane").unwrap().role, "mary_jane");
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
}
