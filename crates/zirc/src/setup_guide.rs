//! `zirc setup-guide`: setting a person up with Zirc in a conversation with their agent, in
//! place of zirc.dev's pages (the user's choices of 5 Dec 2026: the installer names it, one
//! browser page with the office's name filled in, the agent that asked takes the first desk,
//! and setup ends once the person has said hi; of 6 Dec: the agent asks before the repository
//! is watched, and recommends Get started's later steps at the end, CI first, on a yes).
//!
//! The guide's words are `setup-guide.md`'s; what the core declares (the roles, what seats a
//! session, the say-hi step) is filled in from it, never copied.

use zirc_proto::coworkers::{DESK_COMMAND, JobKind};
use zirc_proto::login::NEW_OFFICE_MAX;
use zirc_proto::onboarding::{self, SETUP_SENTENCE, STEPS, TELL_YOUR_AGENT};

/// What `zirc setup-guide` prints: the guide, or with `--next` only the installer's lines.
pub(crate) fn text(next: bool) -> String {
    if next { self::next() } else { guide() }
}

/// The guide, for an agent to follow.
pub(crate) fn guide() -> String {
    let roles = JobKind::ALL
        .iter()
        .map(|kind| {
            format!(
                "   - {} (`{}`): {}",
                kind.label(),
                kind.as_str(),
                kind.line()
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let say_hi = STEPS
        .iter()
        .find(|step| step.id == onboarding::id::SAY_HI)
        .map_or_else(String::new, |step| {
            capitalised(&onboarding::words(
                step.next_line,
                Some("<the desk's name>"),
            ))
        });
    // What Get started has after the hi, but for its last step, which only says it's over.
    let next_steps = STEPS
        .iter()
        .skip_while(|step| step.id != onboarding::id::SAY_HI)
        .skip(1)
        .filter(|step| step.id != onboarding::id::DONE)
        .map(|step| {
            format!(
                "   - {}",
                capitalised(&onboarding::words(step.next_line, None))
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    include_str!("setup-guide.md")
        .replace("{roles}", &roles)
        .replace("{next_steps}", &next_steps)
        .replace("{say_hi}", &say_hi)
        .replace("{desk_take}", DESK_COMMAND)
        .replace("{office_max}", &NEW_OFFICE_MAX.to_string())
        .replace(
            "{office}",
            &crate::setup::office_address(zirc_core::login::WEB),
        )
}

/// What the installer says comes next: the sentence to tell an agent first, then
/// `zirc repo add`'s way by hand (the user's choice, 5 Dec 2026: the agent's way first, and
/// "your agent", naming no tool).
pub(crate) fn next() -> String {
    format!(
        "Next, in a repository you work in, {TELL_YOUR_AGENT}:\n  {SETUP_SENTENCE}\nOr by hand (it signs you in at zirc.dev the first time):\n  zirc repo add\n"
    )
}

fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guide_has_no_placeholder_left_and_names_each_role() {
        let guide = guide();
        // An opening brace, written so the test's own braces still pair up for what counts
        // its lines (ops/test_shape.py).
        assert!(!guide.contains('\u{7b}'), "{guide}");
        for kind in JobKind::ALL {
            assert!(guide.contains(&format!("(`{}`)", kind.as_str())), "{guide}");
        }
        assert!(
            guide.contains("Say hi to <the desk's name> from"),
            "{guide}"
        );
        assert!(guide.contains("zirc desk take \"<name>\""), "{guide}");
    }

    #[test]
    fn the_guide_gives_the_office_its_address() {
        let guide = guide();
        // To say hi from, and again to end on.
        assert!(guide.contains("https://zirc.dev/office unless"), "{guide}");
        assert!(guide.contains("End on the office's address"), "{guide}");
    }

    #[test]
    fn the_guide_asks_before_the_repository_is_watched() {
        // The user's word, 6 Dec 2026: watching a repository shares it with the office, so
        // the person says yes before any `zirc repo add`.
        let guide = guide();
        let (asks, adds) = (
            guide.find("Ask before watching the repository"),
            guide.find("zirc repo add"),
        );
        assert!(asks.is_some() && asks < adds, "{guide}");
    }

    #[test]
    fn the_guide_names_commands_the_cli_has() {
        use clap::CommandFactory as _;
        let cli = crate::Cli::command();
        let guide = guide();
        for (command, flag) in [
            (&["repo", "add"][..], Some("new-office")),
            (&["desk", "add"][..], Some("from")),
            (&["desk", "take"][..], None),
            (&["desk", "say"][..], None),
            (&["status"][..], None),
            (&["ci", "connect"][..], Some("yes")),
            (&["request"][..], None),
        ] {
            let mut at = &cli;
            for name in command {
                at = at
                    .find_subcommand(name)
                    .unwrap_or_else(|| panic!("zirc has no {}", command.join(" ")));
            }
            assert!(
                guide.contains(&format!("zirc {}", command.join(" "))),
                "{guide}"
            );
            if let Some(flag) = flag {
                assert!(
                    at.get_arguments().any(|arg| arg.get_long() == Some(flag)),
                    "zirc {} has no --{flag}",
                    command.join(" ")
                );
            }
        }
    }

    #[test]
    fn the_installer_says_the_sentence() {
        // The agent's way first, then by hand.
        let next = next();
        let (agent, by_hand) = (next.find(SETUP_SENTENCE), next.find("zirc repo add"));
        assert!(agent.is_some() && agent < by_hand, "{next}");
        // The sentence names no command: the skill says what it means, where it loads.
        let skill = crate::skill::skill();
        let description = skill.split("\n---").next().unwrap_or_default();
        assert!(description.contains("set them up with Zirc (`zirc setup-guide`)"));
        assert!(skill.contains("(\"set up Zirc\"): run `zirc setup-guide`"));
    }
}
