//! `zirc report <role>`: something for a role's holder to do, such as a new warning in CI's
//! logs or a flaky test ([`zirc_proto::job_report`]), sent through zircd to `#ops`, where
//! the tenant's sidecar wakes the holder once for each kind and key, and not again for the
//! same within its kind's time. Nothing is kept open: the holder remembers its work.

use std::io::Write;
use std::path::Path;

use anyhow::Result;
use clap::Args;
use zirc_core::ipc::{Request, Response};
use zirc_proto::job_report::{self, JobReport, Subject};

use crate::args::{OrgArg, session_or_user};
use crate::client::{ask_in, here, org_here};

/// What `zirc report` takes.
// The doc comments on the arguments are --help text, where backticks would show.
#[derive(Debug, Args)]
pub(super) struct ReportArgs {
    /// Whom it's for: a job (fixer), or a coworker by its name (John) or nick, for the job
    /// it holds.
    #[arg(value_name = "COWORKER")]
    role: String,
    /// What it's about.
    #[arg(long, value_parser = subjects())]
    kind: Subject,
    /// What makes it the same as an earlier one: a warning's line, a test, a workload.
    /// Reported again soon after, it wakes no one again.
    #[arg(long)]
    key: String,
    /// What it says, in a line. Defaults to the key.
    #[arg(long)]
    summary: Option<String>,
    /// Where to read more, such as the build's log.
    #[arg(long)]
    link: Option<String>,
    /// More of what's known, such as a container's exit code.
    #[arg(long)]
    details: Option<String>,
    /// The CI build it was seen in.
    #[arg(long)]
    build: Option<String>,
    /// Who's saying it. Defaults to $ZIRC_SESSION, then $USER.
    #[arg(long, env = "ZIRC_SESSION")]
    session: Option<String>,
    #[command(flatten)]
    org: OrgArg,
}

/// The kinds, for clap: its --help lists them as zirc-proto has them, so a kind added there
/// is said here too.
fn subjects() -> impl clap::builder::TypedValueParser<Value = Subject> {
    use clap::builder::TypedValueParser as _;
    clap::builder::PossibleValuesParser::new(Subject::ALL.map(Subject::as_str))
        .try_map(|word: String| Subject::named(&word).ok_or_else(job_report::kinds_said))
}

/// `zirc report`.
pub(super) async fn report(socket: &Path, args: ReportArgs, out: &mut impl Write) -> Result<()> {
    let org = org_here(socket, args.org).await?;
    let session = session_or_user(args.session);
    let role = job_meant(socket, org.as_deref(), &args.role).await?;
    let report = JobReport {
        summary: args.summary.unwrap_or_default(),
        link: args.link,
        details: args.details,
        build: args.build,
        ..JobReport::new(&role, args.kind, &args.key)
    }
    .checked()?;
    let id = report.id();
    let request = Request::Report {
        repo: here(None)?,
        session,
        report: report.clone(),
    };
    let Response::Channel { channel, .. } = ask_in(socket, org.as_deref(), request).await? else {
        return Err(crate::client::unexpected());
    };
    writeln!(
        out,
        "reported to {} [{id}] in {channel}: {}",
        report.role,
        report.words()
    )?;
    Ok(())
}

/// The job a report for `said` goes to ([`zirc_proto::coworkers::Staff::job_meant`]). A
/// ready-made job's name, as CI reports to, needs no asking; where the office's server can't
/// be asked, `said` goes as it is, for the server to say whether it's a job.
async fn job_meant(socket: &Path, org: Option<&str>, said: &str) -> Result<String> {
    if zirc_proto::coworkers::JobKind::of_name(said).is_some() {
        return Ok(said.to_owned());
    }
    let Ok(Response::RoleStanding(standing)) = ask_in(socket, org, Request::RoleStanding).await
    else {
        return Ok(said.to_owned());
    };
    if standing.staff.coworkers.is_empty() && standing.staff.jobs.is_empty() {
        return Ok(said.to_owned());
    }
    standing.staff.job_meant(said).map_err(anyhow::Error::msg)
}
