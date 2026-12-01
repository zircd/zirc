//! The next step of getting started, as a command says it when it ends: one bold `Next:` line,
//! which zirc.dev decides from how the machine's person stands
//! ([`zirc_proto::onboarding::Progress`]), so the terminal, the dashboard and the apps never
//! disagree; and, for an agent's first watch, the hint for that step (`next.<step>`).
//!
//! Best effort, and never in a command's way: with zirc.dev out of reach, or a step this zirc
//! doesn't know, nothing is said.

use std::io::Write;
use std::path::Path;
use std::time::Duration;

use zirc_proto::onboarding::{Outcome, Progress, PromptSeen, State, Step, Surface};

use crate::search::Team;

/// How long a command waits for zirc.dev to say what's next.
const WITHIN: Duration = Duration::from_secs(4);

/// The next step for the person whose machine this is, in the organisation `org` names or
/// this repository's, and the account that asked: `None` when there's none, or nobody says.
pub(crate) async fn step(
    home: &Path,
    socket: &Path,
    org: Option<&str>,
) -> Option<(&'static Step, Team, Progress)> {
    let asked = async {
        let org = crate::search::one_org(home, socket, org).await.ok()?;
        let team = crate::search::team(&org)?;
        let progress = team.client.steps(&team.account).await.ok()??;
        // By its id in this zirc's own list, where its words are declared: a step this zirc
        // doesn't know, from a zirc.dev newer than it, says nothing.
        let next = progress.steps.iter().find(|step| step.next)?;
        let step = zirc_proto::onboarding::STEPS
            .iter()
            .find(|step| step.id == next.id)?;
        Some((step, team, progress))
    };
    tokio::time::timeout(WITHIN, asked).await.ok()?
}

/// `Next: <what to do>`, bold where a terminal reads it.
pub(crate) fn line(step: &Step) -> String {
    // The command line doesn't know which coworker setup is about: the step says "your
    // coworker".
    let line = format!(
        "{} {}",
        zirc_proto::onboarding::NEXT_PREFIX,
        zirc_proto::onboarding::words(step.next_line, None)
    );
    if crate::paint::wanted() {
        format!("\x1b[1m{line}\x1b[0m")
    } else {
        line
    }
}

/// Ends a command with the person's next step, after a blank line, and tells zirc.dev the
/// prompt was shown in a terminal. `did` is the step the command itself does, by its id: once
/// zirc.dev has it reached, the command says the person's Get started page ticked it off.
pub(crate) async fn say(
    home: &Path,
    socket: &Path,
    org: Option<&str>,
    did: Option<&str>,
    out: &mut impl Write,
) -> std::io::Result<()> {
    let Some((step, team, progress)) = step(home, socket, org).await else {
        return Ok(());
    };
    writeln!(out)?;
    writeln!(out, "{}", line(step))?;
    let ticked = progress
        .steps
        .iter()
        .any(|it| Some(it.id.as_str()) == did && it.state == State::Done);
    if ticked {
        writeln!(
            out,
            "  Your Get started page has ticked this step off: {}{}",
            team.client.web(),
            zirc_proto::profile::office_page_path(&team.name)
        )?;
    }
    let seen = PromptSeen {
        prompt: step.id.to_owned(),
        surface: Surface::Terminal,
        outcome: Outcome::Shown,
    };
    let _ = tokio::time::timeout(WITHIN, team.client.prompt(&team.account, &seen)).await;
    Ok(())
}

/// `zirc repo`, which for a person adding a repository, not an agent's session, ends on their
/// next step.
pub(crate) async fn repo(
    home: &Path,
    socket: &Path,
    command: crate::repo::RepoCommand,
    out: &mut (impl Write + Send),
) -> anyhow::Result<()> {
    let person_adds = matches!(
        &command,
        crate::repo::RepoCommand::Add { session: None, .. }
    );
    crate::setup::repo_first(home, socket, command, out).await?;
    if person_adds {
        say(
            home,
            socket,
            None,
            Some(zirc_proto::onboarding::id::SEAT),
            out,
        )
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use zirc_core::paths;

    use super::*;

    fn signed_in(web: &str) -> tempfile::TempDir {
        let home = tempfile::tempdir().unwrap();
        let config = format!(
            "web = \"{web}\"\n[server]\nhost = \"zirc.irc.zirc.dev\"\n[account]\nname = \"ada-mbp\"\npassword = \"pw\"\n"
        );
        std::fs::write(paths::config(home.path()), config).unwrap();
        home
    }

    /// What `say` writes, for a person who reached steps 1 and 2, the command having done
    /// `did`, and the requests zirc.dev's stand-in was sent.
    async fn said_after(did: Option<&str>) -> (String, String, Vec<String>) {
        let progress = serde_json::to_string(&zirc_proto::onboarding::progress(&[1, 2])).unwrap();
        let (web, served) = zirc_test_ergo::web::serve(vec![(200, progress), (204, String::new())]);
        let home = signed_in(&web);
        let mut out = Vec::new();
        let socket = home.path().join("no-socket");
        say(home.path(), &socket, None, did, &mut out)
            .await
            .unwrap();
        (String::from_utf8(out).unwrap(), web, served.join().unwrap())
    }

    #[tokio::test]
    async fn says_the_step_zirc_dev_says_is_next_and_that_it_was_shown() {
        let (out, _, requests) = said_after(None).await;
        let seat = zirc_proto::onboarding::step(3).unwrap();
        let said = zirc_proto::onboarding::words(seat.next_line, None);
        assert_eq!(out, format!("\nNext: {said}\n"));
        assert!(
            said.contains(zirc_proto::onboarding::SOME_COWORKER)
                && !said.contains(zirc_proto::onboarding::SENTENCE),
            "{said}"
        );
        assert!(
            requests[0].to_lowercase().starts_with("get /api/me/steps "),
            "{}",
            requests[0]
        );
        assert!(
            requests[1]
                .to_lowercase()
                .starts_with("post /api/me/prompts "),
            "{}",
            requests[1]
        );
        assert!(
            requests[1].contains(r#""prompt":"seat","surface":"terminal","outcome":"shown""#),
            "{}",
            requests[1]
        );
    }

    #[tokio::test]
    async fn says_the_page_ticked_off_the_step_the_command_did() {
        let (out, web, _) = said_after(Some(zirc_proto::onboarding::id::SIGN_UP)).await;
        assert!(
            out.ends_with(&format!(
                "  Your Get started page has ticked this step off: {web}/office/zirc\n"
            )),
            "{out}"
        );
    }

    #[tokio::test]
    async fn says_nothing_when_every_step_is_reached_or_nobody_answers() {
        let done =
            serde_json::to_string(&zirc_proto::onboarding::progress(&[1, 2, 3, 4, 5, 6])).unwrap();
        let (web, _served) = zirc_test_ergo::web::serve(vec![(200, done)]);
        let home = signed_in(&web);
        let mut out = Vec::new();
        say(
            home.path(),
            &home.path().join("no-socket"),
            None,
            None,
            &mut out,
        )
        .await
        .unwrap();
        assert!(out.is_empty());
        let refused = signed_in("http://127.0.0.1:9");
        say(
            refused.path(),
            &refused.path().join("no-socket"),
            None,
            None,
            &mut out,
        )
        .await
        .unwrap();
        assert!(out.is_empty());
    }
}
