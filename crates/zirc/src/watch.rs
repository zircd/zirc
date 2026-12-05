//! `zirc watch`: what concerns a session, as it comes.

use std::io::Write;
use std::path::Path;
use std::time::Duration;

use anyhow::{Result, bail};
use clap::Args;
use zirc_core::filter::Filter;
use zirc_core::ipc::{self, Delivery, Heard, Request, Response};
use zirc_proto::session::Ended;
use zirc_proto::{Event, Level, PROGRAM};

use crate::client::{ask, ask_in, shown, watch_not_running};
use crate::daemon::{SocketId, socket_id};
use crate::decide::answered_line;
use crate::hints::{hint_line, watch_hints};
use crate::lines::{direct_line, line, local_overlap_line, one_line, overlap_line, reaction_line};
use crate::repo::{main_checkout, repo_here, unregistered};
use crate::sessions::{name_session, waiting, waiting_line};
use crate::status::stuck_channelless;

/// How long `zirc watch` waits for a zircd that stopped to be back, as one updating itself
/// is in moments, or one launchd starts again is within ten seconds or so.
pub(crate) const REWATCH_WAIT: Duration = Duration::from_secs(60);

/// How long `zirc watch --once` waits for zircd to be back, quietly: it ending wakes the
/// session for nothing but to start it again, which cost sessions 19 wakes on 5 Nov 2026
/// while zircd was stopped or updated. A watch printing as it goes keeps [`REWATCH_WAIT`],
/// so a tool following its lines soon hears it stopped.
pub(crate) const ONCE_REWATCH_WAIT: Duration = Duration::from_mins(30);

/// How long a watch waits for zircd to be back, as `once` says.
pub(crate) fn rewatch_wait(once: bool) -> Duration {
    if once {
        ONCE_REWATCH_WAIT
    } else {
        REWATCH_WAIT
    }
}

/// What `zirc watch` prints: everything or what concerns the session, as lines or JSON, or
/// what a filter makes of it.
#[derive(Clone, Copy)]
pub(crate) struct How<'a> {
    pub(crate) all: bool,
    pub(crate) json: bool,
    pub(crate) filter: Option<&'a Filter>,
    /// What ends the watch, besides --once and --for: the first event it picks out.
    pub(crate) stop_at: Option<&'a Filter>,
    /// Other sessions whose posts, and posts naming them, are printed too.
    pub(crate) follow: &'a [String],
    /// Rooms everything said in is printed too.
    pub(crate) channels: &'a [String],
    /// The least level a line said in `channels` is printed at; what concerns the session
    /// is printed whatever its level.
    pub(crate) level: Option<Level>,
    /// Stop after the first burst of lines.
    pub(crate) once: bool,
    /// The hints for what wakes the session, and which it's seen already.
    pub(crate) hints: &'a std::sync::Mutex<zirc_core::hints::Watch>,
}

/// What `zirc watch` says when its output is thrown away, as `zirc watch > /dev/null` or
/// `&> /dev/null &` does: what it takes is lost, and the agent never wakes for it.
pub(crate) const THROWN_AWAY: &str = "this watch's output goes to /dev/null, so what it \
takes is lost and nothing wakes you: run it as a background command your tool tells you of \
when it ends (in Claude Code, Bash with run_in_background), with its output kept";

/// Whether `out` is `/dev/null`, where nothing written is kept.
pub(crate) fn thrown_away(out: &std::fs::File) -> bool {
    use std::os::unix::fs::MetadataExt;
    let (Ok(out), Ok(null)) = (out.metadata(), std::fs::metadata("/dev/null")) else {
        return false;
    };
    (out.dev(), out.ino()) == (null.dev(), null.ino())
}

/// Refuses to watch while this process's stdout is `/dev/null` ([`THROWN_AWAY`]).
pub(crate) fn kept() -> Result<()> {
    use std::os::fd::AsFd;
    let stdout = std::io::stdout().as_fd().try_clone_to_owned()?;
    if thrown_away(&std::fs::File::from(stdout)) {
        bail!(THROWN_AWAY);
    }
    Ok(())
}

/// How long after a line `zirc watch --once` waits for more that come with it, such as the
/// rest of what was missed, before it stops.
pub(crate) const ONCE_BURST: Duration = Duration::from_millis(200);

/// How a watch ended, beyond failing.
enum Stop {
    /// Its `--for` ran out.
    TimedOut,
    /// It found no repository watched for the session.
    Unwatched,
    /// It printed what woke the session: done.
    Done,
    /// The process that started it is gone ([`orphaned`]).
    Orphaned,
    /// By this signal.
    Signal(i32),
}

/// How long a watch's last word to zircd may take, as it ends.
const ENDED_WAIT: Duration = Duration::from_secs(1);

pub(crate) async fn watch_as(
    socket: &Path,
    how: &How<'_>,
    session: Option<&str>,
    until: Option<tokio::time::Instant>,
    out: &mut impl Write,
) -> Result<crate::wake_summary::Summary> {
    let mut summary = crate::wake_summary::Summary::default();
    let stop = watch_until(socket, how, session, until, out, &mut summary).await;
    let ended = match &stop {
        Ok(Stop::TimedOut) => Ended::TimedOut,
        Ok(Stop::Unwatched) => Ended::Unwatched,
        Ok(Stop::Done) => Ended::Done,
        Ok(Stop::Orphaned) => Ended::Orphaned,
        Ok(Stop::Signal(_)) => Ended::Interrupted,
        Err(_) => Ended::Failed,
    };
    // Said just before it closes, for its Away entry, best effort: a zircd from before it,
    // or gone, doesn't hold the watch up.
    if let Some(session) = session {
        let ended = Request::WatchEnded {
            session: session.to_owned(),
            ended,
        };
        let _ = tokio::time::timeout(ENDED_WAIT, ask(socket, ended)).await;
    }
    match stop? {
        // As the signal would have ended it, had it not been caught.
        Stop::Signal(signal) => {
            let _ = out.flush();
            std::process::exit(128 + signal)
        }
        _ => Ok(summary),
    }
}

/// Ends once this process is sent SIGINT, SIGTERM or SIGHUP, with which.
async fn signalled() -> i32 {
    use tokio::signal::unix::{SignalKind, signal};
    let (int, term, hup) = (
        SignalKind::interrupt(),
        SignalKind::terminate(),
        SignalKind::hangup(),
    );
    let (Ok(mut ints), Ok(mut terms), Ok(mut hups)) = (signal(int), signal(term), signal(hup))
    else {
        return std::future::pending().await;
    };
    tokio::select! {
        _ = ints.recv() => int.as_raw_value(),
        _ = terms.recv() => term.as_raw_value(),
        _ = hups.recv() => hup.as_raw_value(),
    }
}

async fn watch_until(
    socket: &Path,
    how: &How<'_>,
    session: Option<&str>,
    until: Option<tokio::time::Instant>,
    out: &mut impl Write,
    summary: &mut crate::wake_summary::Summary,
) -> Result<Stop> {
    let mut watching = ipc::watch(socket, session)
        .await
        .map_err(|err| watch_not_running(socket, err))?;
    in_channels(socket, how.channels, session).await?;
    let starting = starting(socket, session).await;
    for line in &starting.lines {
        aside(how.once, out, line)?;
    }
    if let Some(line) = starting.unwatched {
        if how.once {
            writeln!(out, "{line}")?;
            return Ok(Stop::Unwatched);
        }
        aside(how.once, out, &line)?;
    }
    let mut watched = socket_id(socket);
    let started_by = std::os::unix::process::parent_id();
    let ending = async {
        match until {
            Some(until) => tokio::time::sleep_until(until).await,
            None => std::future::pending().await,
        }
    };
    tokio::pin!(ending);
    let signalled = signalled();
    tokio::pin!(signalled);
    // Once --once has printed, when the burst it's printing ends.
    let mut burst: Option<tokio::time::Instant> = None;
    loop {
        let bursting = async {
            match burst {
                Some(at) => tokio::time::sleep_until(at).await,
                None => std::future::pending().await,
            }
        };
        let next = tokio::select! {
            next = watching.next() => next,
            // Quietly: a line would wake the session to say nothing.
            () = &mut ending => return Ok(Stop::TimedOut),
            () = bursting => return Ok(Stop::Done),
            () = orphaned(started_by) => return Ok(Stop::Orphaned),
            signal = &mut signalled => return Ok(Stop::Signal(signal)),
        };
        let heard = match next {
            Ok(Some(heard)) => Some(heard),
            // As after an update, or a zircd that stopped and is started again, as launchd
            // or a session does: watch the new one once it's there.
            Ok(None) | Err(ipc::Error::Io(_)) => None,
            Err(ipc::Error::Daemon(message)) if message == ipc::RESTARTING => None,
            Err(err) => return Err(err.into()),
        };
        let Some(heard) = heard else {
            watching = rewatch(socket, watched, session, rewatch_wait(how.once)).await?;
            watched = socket_id(socket);
            aside(how.once, out, "zircd restarted; watching again")?;
            continue;
        };
        let reason = crate::wake_summary::reason(&heard);
        let stop = picks(how.stop_at, &heard);
        let printed = if stop {
            // Printed however it would be, and the watch ends with the burst it's in.
            print_heard(heard, &How { all: true, ..*how }, out)?
        } else {
            print_heard(heard, how, out)?
        };
        if printed {
            summary.add(reason);
        }
        record_hints(socket, how, session).await;
        // Recording can take longer than the quiet interval. Give the rest of the
        // burst its interval after that work, not while we cannot read its next line.
        if stop {
            burst.get_or_insert(tokio::time::Instant::now() + ONCE_BURST);
        } else if printed && how.once {
            burst = Some(tokio::time::Instant::now() + ONCE_BURST);
        }
    }
}

/// Tells the recorder of each hint the watch just showed `session`, by its id.
async fn record_hints(socket: &Path, how: &How<'_>, session: Option<&str>) {
    let shown = how
        .hints
        .lock()
        .map(|mut hints| hints.take_shown())
        .unwrap_or_default();
    let Some(session) = session else {
        return;
    };
    for shown in shown {
        let record = zirc_proto::activity::HintShown {
            hint: shown.id,
            kind: shown.kind,
            layer: shown.layer.name().to_owned(),
        };
        crate::playbook::used(socket, session, &record).await;
    }
}

/// Ends once this process is an orphan, `started_by` its parent no longer: the process that
/// started it gone, and itself handed to `init`, launchd or a subreaper. Nobody reads it then,
/// as a watch an agent started with `&` inside a command that has ended: what it took would be
/// lost, so it stops before taking anything, and zircd keeps what comes for the session's next
/// watch. Checked every second: at every 30 s, an answer to an agent's request reached such a
/// watch first and was never read (the agent evals' S4, 16 Nov 2026).
pub(crate) async fn orphaned(started_by: u32) {
    let mut every = tokio::time::interval(Duration::from_secs(1));
    loop {
        every.tick().await;
        if is_orphan(started_by, std::os::unix::process::parent_id()) {
            return;
        }
    }
}

/// Whether a process started by `started_by` and whose parent is now `parent` was orphaned.
pub(crate) fn is_orphan(started_by: u32, parent: u32) -> bool {
    parent == 1 || parent != started_by
}

/// What a watch says once, at the start ([`starting`]).
#[derive(Debug, Default)]
pub(crate) struct Starting {
    /// What isn't news: that it registered the session, or that this machine is in no
    /// rooms, which makes a watch look quiet; and what the session waits on, which zircd
    /// keeps and no process shows otherwise.
    pub(crate) lines: Vec<String>,
    /// That the session works in a Git repository this machine doesn't watch, and the fix:
    /// news, as it decides whether the session uses zirc at all, which ends a `--once`
    /// watch at once rather than leaving it to hear only what names the session.
    pub(crate) unwatched: Option<String>,
}

/// What a watch says once, at the start. A session registered in no repository is
/// registered in the watched one it runs in, as `zirc repo here --session` would, so its
/// watch is all it starts with (the agent evals, 16 Nov 2026, counted a turn a session
/// for `repo here`); where that's none, it's said.
pub(crate) async fn starting(socket: &Path, session: Option<&str>) -> Starting {
    let mut starting = Starting::default();
    if let Some(session) = session
        && let Ok(Response::Repos { repos }) = ask(socket, Request::RepoList).await
    {
        let cwd = std::env::current_dir().unwrap_or_default();
        let cwd = cwd.canonicalize().unwrap_or(cwd);
        if !repos
            .iter()
            .any(|repo| repo.sessions.iter().any(|it| it.session == session))
        {
            let main = main_checkout(&cwd);
            let here = repo_here(&repos, &cwd).or_else(|| repo_here(&repos, main.as_deref()?));
            // Said where the session will read it: what it's missing and the fix.
            let missing = unregistered(session, &repos, &cwd);
            match here {
                Some(repo) => starting.lines.push(
                    register(socket, session, repo, &cwd)
                        .await
                        .unwrap_or(missing),
                ),
                None if main.is_some() => starting.unwatched = Some(missing),
                None => starting.lines.push(missing),
            }
            // A session's first watch here: the desks it may be asked to ask.
            if starting.unwatched.is_none() {
                let org = repo_here(&repos, &cwd).and_then(|repo| repo.org.as_deref());
                starting
                    .lines
                    .extend(crate::desk::names_line(socket, org).await);
            }
        }
        // In the organisation `zirc wait-for` run here would ask.
        let org = repo_here(&repos, &cwd).and_then(|repo| repo.org.as_deref());
        if let Ok(on) = waiting(socket, org, session).await {
            starting.lines.extend(waiting_line(&on));
        }
    }
    if let Ok(Response::Status(status)) = ask(socket, Request::Status).await {
        starting
            .lines
            .extend(stuck_channelless(socket, &status).await);
    }
    starting
}

/// Registers `session` in `cwd`, in the watched `repo` or a worktree of it, and says so;
/// `None` when zircd wouldn't.
async fn register(socket: &Path, session: &str, repo: &ipc::Repo, cwd: &Path) -> Option<String> {
    let request = Request::RepoAdd {
        path: cwd.to_owned(),
        session: Some(session.to_owned()),
    };
    let Ok(Response::Repos { .. }) = ask_in(socket, repo.org.as_deref(), request).await else {
        return None;
    };
    Some(format!(
        "{PROGRAM}: registered {session} in {}, watched as {}",
        shown(cwd),
        crate::client::watched_in(repo, None)
    ))
}

/// Prints `line`, which isn't news, to `out`, or with --once (`once`) to stderr: printed
/// there, it would wake the session only for it to start the watch again and be woken
/// again.
pub(crate) fn aside(once: bool, out: &mut impl Write, line: &str) -> Result<()> {
    if once {
        eprintln!("{line}");
    } else {
        writeln!(out, "{line}")?;
        out.flush()?;
    }
    Ok(())
}

/// The jq filter `jq`, given as `flag`, unless it names a kind zirc never sends, which would
/// make it wait forever for nothing.
fn filter_of(jq: &str, flag: &str) -> Result<Filter> {
    if let Some(kind) = zirc_proto::unknown_zirc_kind(jq) {
        bail!(
            "{flag} names {kind}, a kind zirc never sends, so it would never match. zirc's own \
             events go by .message.event.type: {}, such as `.message.event.type == \"push\"`; \
             the rest by .message.event.kind: {}",
            zirc_proto::MACHINE_EVENTS.join(", "),
            zirc_proto::ZIRC_KINDS.join(", ")
        );
    }
    Ok(Filter::new(jq)?)
}

/// Whether `filter` picks out `heard`: it outputs anything but `false` or `null`. A filter
/// that fails on it, as on an event without the fields it reads, picks nothing.
pub(crate) fn picks(filter: Option<&Filter>, heard: &Heard) -> bool {
    let Some(filter) = filter else {
        return false;
    };
    let Ok(json) = heard_json(heard) else {
        return false;
    };
    filter
        .run(&json)
        .is_ok_and(|lines| lines.iter().any(|line| line != "false" && line != "null"))
}

/// Prints `heard` as `how` says, if it's to be printed: whether it was.
pub(crate) fn print_heard(heard: Heard, how: &How<'_>, out: &mut impl Write) -> Result<bool> {
    let &How {
        all,
        json,
        filter,
        follow,
        channels,
        level,
        ..
    } = how;
    if !all && is_noise(&heard) {
        return Ok(false);
    }
    // A filter sees everything and decides for itself.
    if let Some(filter) = filter {
        let mut printed = false;
        match filter.run(&heard_json(&heard)?) {
            Ok(lines) => {
                for line in lines {
                    writeln!(out, "{line}")?;
                    printed = true;
                }
            }
            Err(err) => writeln!(out, "{PROGRAM}: {err}")?,
        }
        out.flush()?;
        return Ok(printed);
    }
    // Lines wake whoever reads them: only what concerns this session, unless asked for
    // everything. JSON has everything, saying why each line is there.
    let heard = in_channel(heard, channels, level);
    if !all && !json && why(&heard).is_none() && !follows(&heard, follow) {
        return Ok(false);
    }
    // With --once, JSON wakes only for what concerns the session, as lines do.
    if json && !all && why(&heard).is_none() && !follows(&heard, follow) && how.once {
        return Ok(false);
    }
    // A hint, only under what wakes the session.
    let hint = why(&heard)
        .is_some()
        .then(|| how.hints.lock().ok()?.new_for(&heard))
        .flatten();
    match (&heard, json) {
        (heard, true) => {
            let mut value = heard_json(heard)?;
            if let (Some(hint), Some(object)) = (&hint, value.as_object_mut()) {
                object.insert("hint".to_owned(), serde_json::to_value(hint)?);
            }
            writeln!(out, "{value}")?;
        }
        (heard, false) => writeln!(out, "{}", heard_line(heard))?,
    }
    if let Some(hint) = hint.filter(|_| !json) {
        writeln!(out, "{}", hint_line(&hint))?;
    }
    out.flush()?;
    Ok(true)
}

/// `heard` as one line, as `zirc watch` prints it.
pub(crate) fn heard_line(heard: &Heard) -> String {
    one_line(&match heard {
        Heard::Message(delivery) => line(delivery),
        Heard::Direct(direct) => direct_line(direct),
        Heard::Overlap(overlap) => overlap_line(overlap),
        Heard::LocalOverlap(overlap) => local_overlap_line(overlap),
        Heard::Reaction(reaction) => reaction_line(reaction),
        Heard::Answered(answered) => answered_line(answered),
    })
}

/// A watch again, once a restarting zircd is back: on a socket other than `before`, the old
/// zircd's, which may take a connection in its last moments and then drop it.
pub(crate) async fn rewatch(
    socket: &Path,
    before: Option<SocketId>,
    session: Option<&str>,
    wait: Duration,
) -> Result<ipc::Watching> {
    let start = tokio::time::Instant::now();
    let deadline = start + wait;
    loop {
        let again = if socket_id(socket) == before {
            None
        } else {
            ipc::watch(socket, session).await.ok()
        };
        match again {
            Some(watching) => return Ok(watching),
            // Often at first, as an update restarts zircd in moments; then every few seconds.
            None if tokio::time::Instant::now() < deadline => {
                let every = if start.elapsed() < REWATCH_WAIT {
                    Duration::from_millis(100)
                } else {
                    Duration::from_secs(5)
                };
                tokio::time::sleep(every).await;
            }
            None => bail!(
                "zircd stopped, and no zircd started again within {} minutes",
                wait.as_secs() / 60
            ),
        }
    }
}

/// What `zirc watch --json` prints for `heard`, and what `--filter` runs on.
pub(crate) fn heard_json(heard: &Heard) -> Result<serde_json::Value> {
    Ok(match heard {
        Heard::Message(delivery) => serde_json::to_value(delivery)?,
        Heard::Direct(direct) => serde_json::to_value(direct)?,
        Heard::Overlap(overlap) => serde_json::to_value(overlap)?,
        Heard::LocalOverlap(overlap) => serde_json::to_value(overlap)?,
        Heard::Reaction(reaction) => serde_json::to_value(reaction)?,
        Heard::Answered(answered) => serde_json::to_value(answered)?,
    })
}

/// Working-set updates arrive with every edit anywhere; what they mean for you arrives as
/// overlaps, so by default they're left out.
/// Why zircd says `heard` concerns the session watching, if it does.
pub(crate) fn why(heard: &Heard) -> Option<ipc::Why> {
    match heard {
        Heard::Message(delivery) => delivery.why,
        Heard::Direct(direct) => direct.why,
        Heard::Overlap(overlap) => overlap.why,
        Heard::LocalOverlap(overlap) => overlap.why,
        Heard::Reaction(reaction) => reaction.why,
        Heard::Answered(answered) => answered.why,
    }
}

/// `heard`, marked as said in one of `channels` when it is, at `level` or above if one is
/// given, and is what people, agents or CI said there rather than one of zircd's events,
/// unless it concerns the session already.
pub(crate) fn in_channel(heard: Heard, channels: &[String], level: Option<Level>) -> Heard {
    match heard {
        Heard::Message(delivery)
            if delivery.why.is_none()
                && channels
                    .iter()
                    .any(|channel| channel.eq_ignore_ascii_case(&delivery.channel))
                && level.is_none_or(|least| delivery.message.level_or_info() >= least)
                && !matches!(
                    delivery.message.event,
                    Event::Working { .. } | Event::Commit { .. } | Event::Push { .. }
                ) =>
        {
            Heard::Message(Delivery {
                why: Some(ipc::Why::Channel),
                ..delivery
            })
        }
        heard => heard,
    }
}

/// Whether this machine is in each of `channels`, as `zirc watch --room` needs: an error
/// saying how to join the first it isn't in.
pub(crate) async fn in_channels(
    socket: &Path,
    channels: &[String],
    session: Option<&str>,
) -> Result<()> {
    if channels.is_empty() {
        return Ok(());
    }
    let Response::Status(status) = ask(socket, Request::Status).await? else {
        return Err(crate::client::unexpected());
    };
    not_in(&status, channels, session)
}

/// An error naming the first of `channels` this machine isn't in, by `status`, saying how to
/// join it.
pub(crate) fn not_in(
    status: &ipc::Status,
    channels: &[String],
    session: Option<&str>,
) -> Result<()> {
    let joined: Vec<&String> = status
        .channels
        .iter()
        .chain(status.orgs.iter().flat_map(|org| &org.channels))
        .collect();
    let Some(missing) = channels
        .iter()
        .find(|channel| !joined.iter().any(|it| it.eq_ignore_ascii_case(channel)))
    else {
        return Ok(());
    };
    let session = session.map_or_else(String::new, |session| format!(" --session {session}"));
    let join = match missing.trim_start_matches('#').split_once('/') {
        Some((_, topic)) => format!("zirc join{session} {topic}, in that repository"),
        None => format!("zirc join{session} {}", missing.trim_start_matches('#')),
    };
    bail!("this machine isn't in {missing}: {join} joins it")
}

/// Whether `heard` is a post by one of the sessions `followed`, or one that names one.
pub(crate) fn follows(heard: &Heard, followed: &[String]) -> bool {
    let Heard::Message(delivery) = heard else {
        return false;
    };
    let text = delivery.message.event.human_text();
    followed.iter().any(|session| {
        delivery.message.session == *session || zirc_core::names::mentions(&text, session)
    })
}

pub(crate) fn is_noise(heard: &Heard) -> bool {
    matches!(heard, Heard::Message(delivery) if matches!(delivery.message.event, Event::Working { .. }))
}

// `zirc watch`'s arguments: their doc comments are its --help.
#[derive(Debug, Args)]
pub(crate) struct WatchArgs {
    /// Print everything, whether it concerns you or not, working-set updates included,
    /// which come with each edit anywhere.
    #[arg(long)]
    pub(crate) all: bool,
    /// Print JSON: a line for everything but working-set updates, each with `why` it
    /// concerns you, or null.
    #[arg(long)]
    pub(crate) json: bool,
    /// The session watching: what concerns it is judged by the repositories added with
    /// its name, and messages for this machine's other sessions are left out. Defaults
    /// to $ZIRC_SESSION, then your tool's session.
    #[arg(long, env = "ZIRC_SESSION")]
    pub(crate) session: Option<String>,
    /// A jq filter, run on the JSON of everything heard, whether it concerns you or
    /// not, working-set updates only with --all: what it outputs is printed, a line of
    /// JSON each. Such as: --filter 'select(.message.event.kind == "x-fjord/deploy")'.
    #[arg(long, value_name = "JQ", conflicts_with = "json")]
    pub(crate) filter: Option<String>,
    /// Stop after this long, such as 30m or 2h, quietly: start it again then.
    #[arg(long = "for", value_name = "TIME", value_parser = crate::args::duration_arg)]
    pub(crate) seconds: Option<u64>,
    /// Also stop at the first event this jq filter picks out, printing it, whether it
    /// concerns you or not; what concerns you still prints and wakes you meanwhile.
    /// Such as, to wait for a landing: --until 'select(.message.event.kind ==
    /// "x-zirc/landing" and (.message.event.text | test("landed api-auth ")))'. A filter
    /// that outputs anything but false or null picks the event.
    #[arg(long = "until", value_name = "JQ", conflicts_with = "filter")]
    pub(crate) until_jq: Option<String>,
    /// Also stop at the first message saying just this, in any case, printing it: such as
    /// `zirc watch --said ping && zirc post pong`. --until does the same with a jq filter.
    #[arg(long, value_name = "TEXT", conflicts_with_all = ["filter", "until_jq"])]
    pub(crate) said: Option<String>,
    /// Wait quietly for the first thing that concerns you, print it and what comes with
    /// it, then stop: run it in the background and start it again after each wake.
    #[arg(long)]
    pub(crate) once: bool,
    #[command(flatten)]
    pub(crate) codex: crate::codex_watch::CodexArgs,
    /// Also print what another session says or what names it, such as how its landings
    /// went. Repeat for more.
    #[arg(long, value_name = "SESSION")]
    pub(crate) follow: Vec<String>,
    /// Also print everything people, sessions and CI say in a room this machine is in,
    /// such as #ops or #general, to keep an eye on it. Repeat for more.
    #[arg(long = "room", alias = "channel", value_name = "ROOM")]
    pub(crate) channels: Vec<String>,
    /// With --room, print only what's said there at this level or above, as in most
    /// logging libraries: debug, info, warn or error. Such as --room '#ops' --level warn,
    /// for what needs someone. What concerns you still prints whatever its level.
    #[arg(long, value_name = "LEVEL", value_parser = level, requires = "channels")]
    pub(crate) level: Option<Level>,
}

/// The level `word` names, in any case, as --level takes it.
fn level(word: &str) -> Result<Level, String> {
    match word.to_ascii_lowercase().as_str() {
        "debug" => Ok(Level::Debug),
        "info" => Ok(Level::Info),
        "warn" | "warning" => Ok(Level::Warn),
        "error" => Ok(Level::Error),
        _ => Err(format!("{word}: say debug, info, warn or error")),
    }
}

/// `zirc watch`.
pub(crate) async fn watch(
    socket: &Path,
    home: &Path,
    tool: Option<&str>,
    args: WatchArgs,
    out: &mut impl Write,
) -> Result<()> {
    if args.codex.read_codex {
        return crate::codex_watch::read(home, out);
    }
    if args.codex.wake_codex {
        return crate::codex_watch::watch(socket, home, tool, args, out).await;
    }
    watch_plain(socket, home, tool, args, out).await.map(|_| ())
}

/// The normal watch, also used to collect a Codex batch with identical filtering and hints.
pub(crate) async fn watch_plain(
    socket: &Path,
    home: &Path,
    tool: Option<&str>,
    args: WatchArgs,
    out: &mut impl Write,
) -> Result<crate::wake_summary::Summary> {
    let WatchArgs {
        all,
        json,
        session,
        filter,
        seconds,
        until_jq,
        said,
        once,
        follow,
        channels,
        level,
        ..
    } = args;
    // The title its tool shows, read each time a watch starts: so it keeps in step.
    let tool_title = crate::tool_title::here(tool);
    name_session(socket, session.as_deref(), tool, tool_title).await?;
    let filter = filter
        .as_deref()
        .map(|jq| filter_of(jq, "--filter"))
        .transpose()?;
    let stop_at = match said {
        Some(said) => Some(Filter::said(&said)),
        None => until_jq
            .as_deref()
            .map(|jq| filter_of(jq, "--until"))
            .transpose()?,
    };
    let until = seconds.map(|seconds| tokio::time::Instant::now() + Duration::from_secs(seconds));
    // The repositories watched here, for their own hints: none if zircd can't say.
    let repos = match ask(socket, Request::RepoList).await {
        Ok(Response::Repos { repos }) => repos,
        _ => Vec::new(),
    };
    let hints = std::sync::Mutex::new(watch_hints(home, session.as_deref(), &repos));
    let how = How {
        all,
        json,
        filter: filter.as_ref(),
        stop_at: stop_at.as_ref(),
        follow: &follow,
        channels: &channels,
        level,
        once,
        hints: &hints,
    };
    // An agent's watch ends at once with what to tell its person of a new next step:
    // it's read when the watch ends, and the agent starts the next as after any wake.
    if once
        && !json
        && let Some(session) = session.as_deref()
        && said_next(home, socket, &how, session, out).await?
    {
        return Ok(crate::wake_summary::Summary::default());
    }
    watch_as(socket, &how, session.as_deref(), until, out).await
}

/// As a session's watch starts, says its person's next step of getting started with the hint
/// for it, the first time that step is next ([`zirc_core::hints::Watch::at_next`]): whether it
/// said one. A watch starts again after each wake, so a step the person reached since, such as
/// the phone once the agent answered them there, brings the next one's hint at the next start
/// (the user's choice, 24 Nov 2026: "Hint each new next step"), with nobody polling zirc.dev.
/// Once every step's hint has been shown, it doesn't ask.
async fn said_next(
    home: &Path,
    socket: &Path,
    how: &How<'_>,
    session: &str,
    out: &mut impl Write,
) -> Result<bool> {
    if !how.hints.lock().is_ok_and(|hints| hints.nexts_left()) {
        return Ok(false);
    }
    let Some((step, _, _)) = crate::next::step(home, socket, None).await else {
        return Ok(false);
    };
    let Some(hint) = how
        .hints
        .lock()
        .ok()
        .and_then(|mut hints| hints.at_next(step.id))
    else {
        return Ok(false);
    };
    writeln!(
        out,
        "{PROGRAM}: your user's next step with Zirc: {}",
        step.title
    )?;
    writeln!(out, "{}", hint_line(&hint))?;
    record_hints(socket, how, Some(session)).await;
    Ok(true)
}

#[cfg(test)]
#[path = "watch_burst_tests.rs"]
mod burst_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use zirc_proto::Message;

    use crate::lines::tests::delivery;

    #[test]
    fn a_watch_into_dev_null_is_refused_and_one_into_a_file_is_not() {
        let null = std::fs::File::options()
            .write(true)
            .open("/dev/null")
            .unwrap();
        assert!(super::thrown_away(&null));
        let dir = std::env::temp_dir().join(format!("zirc-watch-kept-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = std::fs::File::create(dir.join("out")).unwrap();
        assert!(!super::thrown_away(&file));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_waking_line_shows_its_hint_once_and_json_carries_it() {
        let home = tempfile::tempdir().unwrap();
        let hints = std::sync::Mutex::new(watch_hints(home.path(), Some("cc-1"), &[]));
        let how = How {
            all: false,
            json: false,
            filter: None,
            stop_at: None,
            follow: &[],
            channels: &[],
            level: None,
            once: false,
            hints: &hints,
        };
        let failed = || {
            let mut it = delivery(Event::Custom {
                kind: zirc_proto::ci::LANDING_KIND.into(),
                data: serde_json::json!({"state": "failed", "build": "7", "branch": "fix-login"}),
                text: "cc-1: build 7 of fix-login failed: //web:e2e".into(),
            });
            it.why = Some(ipc::Why::Mention);
            Heard::Message(it)
        };
        let printed = |how: &How<'_>| {
            let mut out = Vec::new();
            print_heard(failed(), how, &mut out).unwrap();
            String::from_utf8(out).unwrap()
        };
        let first = printed(&how);
        // zirc's default for a failed landing of yours, its branch filled in.
        let hint = zirc_core::hints::defaults()
            .into_iter()
            .find(|hint| hint.kind == "landing.yours.failed")
            .unwrap()
            .text
            .replace("{branch}", "`fix-login`");
        assert!(
            first.ends_with(&format!("\n  \u{21b3} hint (default): {hint}\n")),
            "{first}"
        );
        // Once per kind, even across --once watches.
        let again = std::sync::Mutex::new(watch_hints(home.path(), Some("cc-1"), &[]));
        assert!(
            !printed(&How {
                hints: &again,
                ..how
            })
            .contains("hint")
        );
        // A fresh session's JSON carries it.
        let fresh = std::sync::Mutex::new(watch_hints(home.path(), Some("cc-2"), &[]));
        let json = printed(&How {
            json: true,
            hints: &fresh,
            ..how
        });
        let json: serde_json::Value = serde_json::from_str(json.trim()).unwrap();
        assert_eq!(json["hint"]["kind"], "landing.yours.failed");
        assert_eq!(json["hint"]["layer"], "default");
    }

    #[test]
    fn a_once_watch_waits_quietly_for_zircd_to_be_back() {
        // Ending wakes the session only to start the watch again.
        assert!(rewatch_wait(true) >= Duration::from_mins(30));
        assert_eq!(rewatch_wait(false), REWATCH_WAIT);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let home = tempfile::tempdir().unwrap();
        let socket = home.path().join("zircd.sock");
        let gone = runtime
            .block_on(rewatch(
                &socket,
                None,
                Some("cc-1"),
                Duration::from_millis(300),
            ))
            .err()
            .unwrap()
            .to_string();
        assert!(gone.starts_with("zircd stopped"), "{gone}");
    }

    #[test]
    fn a_watch_whose_session_is_gone_ends() {
        let parent = std::os::unix::process::parent_id();
        assert!(is_orphan(parent, 1));
        assert!(is_orphan(parent, parent + 1), "handed to a subreaper");
        assert!(!is_orphan(parent, parent));
    }

    #[test]
    fn follows_another_sessions_posts_and_what_names_it() {
        let post = |session: &str, body: &str| {
            let mut delivery = delivery(Event::Text { body: body.into() });
            delivery.message.session = session.into();
            Heard::Message(delivery)
        };
        let followed = ["cc-2".to_owned()];
        assert!(follows(&post("cc-2", "taking: login"), &followed));
        assert!(follows(
            &post("ci", "cc-2: landed login as 1a2b3c (build 7)"),
            &followed
        ));
        assert!(!follows(&post("cc-3", "cc-22: landed"), &followed));
    }

    #[test]
    fn keeps_an_eye_on_a_channel_for_what_is_said_there() {
        let mut said = delivery(Event::Text {
            body: "deploying".into(),
        });
        said.channel = "#ops".into();
        let channels = ["#OPS".to_owned()];
        let Heard::Message(marked) = in_channel(Heard::Message(said.clone()), &channels, None)
        else {
            unreachable!()
        };
        assert_eq!(marked.why, Some(ipc::Why::Channel));
        let working = Delivery {
            message: Message::new(
                "watcher",
                Event::Working {
                    paths: vec!["a.rs".into()],
                    continued: false,
                    worktree: None,
                    branch: None,
                    part: None,
                    base: None,
                    committed: Vec::new(),
                },
            ),
            ..said.clone()
        };
        let Heard::Message(left) = in_channel(Heard::Message(working), &channels, None) else {
            unreachable!()
        };
        assert_eq!(left.why, None, "zircd's own events stay out");
        let Heard::Message(elsewhere) =
            in_channel(Heard::Message(said), &["#zirc".to_owned()], None)
        else {
            unreachable!()
        };
        assert_eq!(elsewhere.why, None);
    }

    #[test]
    fn a_channels_lines_below_the_level_asked_for_stay_out() {
        let at = |level: Option<Level>| {
            let mut said = delivery(Event::Text {
                body: "deploying".into(),
            });
            said.channel = "#ops".into();
            said.message.level = level;
            Heard::Message(said)
        };
        let channels = ["#ops".to_owned()];
        let why = |heard: Heard, least: Level| why(&in_channel(heard, &channels, Some(least)));
        // As in logging libraries: warn lets warn and error through.
        assert_eq!(
            why(at(Some(Level::Warn)), Level::Warn),
            Some(ipc::Why::Channel)
        );
        assert_eq!(
            why(at(Some(Level::Error)), Level::Warn),
            Some(ipc::Why::Channel)
        );
        assert_eq!(why(at(Some(Level::Info)), Level::Warn), None);
        // A post that says no level is info, as its kind says.
        assert_eq!(why(at(None), Level::Warn), None);
        assert_eq!(why(at(None), Level::Info), Some(ipc::Why::Channel));
        // What concerns the session already stays, whatever its level.
        let Heard::Message(mut mention) = at(Some(Level::Info)) else {
            unreachable!()
        };
        mention.why = Some(ipc::Why::Mention);
        assert_eq!(
            why(Heard::Message(mention), Level::Error),
            Some(ipc::Why::Mention)
        );
        assert_eq!(level("WARN"), Ok(Level::Warn));
        assert!(level("loud").is_err());
    }

    #[test]
    fn leaves_working_sets_out_unless_asked() {
        let working = delivery(Event::Working {
            paths: vec!["a.rs".into()],
            continued: false,
            worktree: None,
            branch: None,
            part: None,
            base: None,
            committed: Vec::new(),
        });
        assert!(is_noise(&Heard::Message(working)));
        let text = delivery(Event::Text { body: "hi".into() });
        assert!(!is_noise(&Heard::Message(text)));
    }

    #[test]
    fn refuses_a_filter_naming_a_kind_zirc_never_sends() {
        let refused = filter_of(r#"select(.message.event.kind == "x-zirc/push")"#, "--until")
            .err()
            .unwrap()
            .to_string();
        assert!(refused.starts_with("--until names x-zirc/push, a kind zirc never sends"));
        assert!(
            refused.contains(r#".message.event.type == "push""#),
            "{refused}"
        );
        assert!(filter_of(r#"select(.message.event.type == "push")"#, "--until").is_ok());
    }

    #[test]
    fn until_picks_out_the_event_its_filter_selects() {
        let landing = |text: &str| {
            Heard::Message(Delivery::new(
                "#monorepo/landings",
                "zirc-alerts",
                zirc_proto::Message::new(
                    "ci",
                    Event::Custom {
                        kind: "x-zirc/landing".into(),
                        data: serde_json::Value::Null,
                        text: text.into(),
                    },
                ),
            ))
        };
        let select = Filter::new(
            r#"select(.message.event.kind == "x-zirc/landing" and (.message.event.text | test("landed api-auth ")))"#,
        )
        .unwrap();
        let boolean = Filter::new(r#".message.event.text | contains("api-auth")"#).unwrap();
        let landed = landing("cc-1: landed api-auth as 81009e3 (build 1365)");
        let other = landing("cc-2: landed web-login as 1234567 (build 1366)");
        assert!(picks(Some(&select), &landed));
        assert!(!picks(Some(&select), &other));
        assert!(picks(Some(&boolean), &landed));
        assert!(!picks(Some(&boolean), &other), "false picks nothing");
        assert!(!picks(None, &landed));
        // A filter that fails on an event picks nothing, rather than ending the watch.
        let failing = Filter::new(".message.event.data.branch | test(\"x\")").unwrap();
        assert!(!picks(Some(&failing), &landed));
    }
}
