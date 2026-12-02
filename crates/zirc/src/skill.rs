//! The zirc skill for Claude Code and Codex, and the guides `zirc agent-guide` and `zirc
//! reference` print.

use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};
use clap::Subcommand;
use zirc_proto::PROGRAM;

use crate::client::shown;

/// What coding agents should know about zirc, for their CLAUDE.md or AGENTS.md.
pub(crate) const AGENT_GUIDE: &str = include_str!("agent-guide.md");
pub(crate) const REFERENCE: &str = include_str!("reference.md");

#[derive(Debug, Subcommand)]
pub(crate) enum SkillCommand {
    /// Write the zirc skill where Claude Code and Codex load it, replacing older ones.
    ///
    /// Claude Code loads it from ~/.claude/skills/zirc. Codex loads it from
    /// ~/.agents/skills/zirc, which is written only once Codex is set up here (its config
    /// directory, ~/.codex unless moved, exists): run this again after installing Codex. Each
    /// zirc update keeps both up to date.
    Install {
        /// Claude Code's skills directory, and none for Codex. ~/.claude/skills unless set.
        #[arg(long, hide = true)]
        skills: Option<PathBuf>,
        /// Codex's skills directory, and none for Claude Code. ~/.agents/skills unless set.
        #[arg(long, hide = true)]
        codex_skills: Option<PathBuf>,
    },
    /// Remove the zirc skill from Claude Code and Codex.
    Uninstall {
        /// Claude Code's skills directory, and none for Codex. ~/.claude/skills unless set.
        #[arg(long, hide = true)]
        skills: Option<PathBuf>,
        /// Codex's skills directory, and none for Claude Code. ~/.agents/skills unless set.
        #[arg(long, hide = true)]
        codex_skills: Option<PathBuf>,
    },
}

/// A coding tool that loads zirc's skill, each from a directory of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tool {
    ClaudeCode,
    Codex,
}

impl Tool {
    /// What people call it.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::Codex => "Codex",
        }
    }
}

/// The agent guide as a Claude Code skill: the same text, under a header that says when to
/// use it and which zirc it describes.
pub(crate) fn skill() -> String {
    format!(
        "---\n\
         name: zirc\n\
         version: {version}\n\
         description: \"Coordinate with the people and other sessions working on the same \
         repository, through zirc. Use at the start of every session in a Git repository, to \
         start `zirc watch`, which says whether this machine's zirc watches it, or as its \
         CLAUDE.md or AGENTS.md says the team uses zirc; when `zirc watch` prints a line (an \
         overlap, an intent, a push or conflict to update for, or a message or post that \
         concerns the session); before editing any file for a task, and again whenever the task \
         reaches a file its intent doesn't name (`zirc intend`); and when you learn \
         something the hard way about some paths that the next session changing them should \
         know (`zirc gotcha`).\"\n\
         ---\n\n{AGENT_GUIDE}",
        version = zirc_proto::version::get(),
    )
}

/// The zirc that an installed skill's `text` says it describes: its front matter's `version:`.
pub(crate) fn skill_version(text: &str) -> Option<&str> {
    let front = text.strip_prefix("---\n")?.split("\n---").next()?;
    front
        .lines()
        .find_map(|line| line.strip_prefix("version:"))
        .map(str::trim)
}

/// `version`'s numbers, to compare: `0.1.27` as `[0, 1, 27]`; `None` for anything else.
pub(crate) fn version_numbers(version: &str) -> Option<Vec<u64>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

/// Rewrites the zirc skill in `skills` when one is installed and describes an older zirc
/// than this one, or says no version, as the first skills didn't: whether it did. Never
/// installs one that isn't there, and never writes over a newer or unreadable version.
pub(crate) fn refresh_skill(skills: &Path) -> bool {
    let path = skills.join(PROGRAM).join("SKILL.md");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return false;
    };
    let older = match skill_version(&text) {
        None => true,
        Some(installed) => version_numbers(installed)
            .zip(version_numbers(zirc_proto::version::get()))
            .is_some_and(|(installed, mine)| installed < mine),
    };
    older && std::fs::write(&path, skill()).is_ok()
}

/// Claude Code's config directory: `$CLAUDE_CONFIG_DIR`, or `~/.claude`.
pub(crate) fn claude_config_dir() -> Result<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .map_or_else(|| Ok(home()?.join(".claude")), |dir| Ok(PathBuf::from(dir)))
}

fn home() -> Result<PathBuf> {
    Ok(PathBuf::from(
        std::env::var_os("HOME").context("HOME isn't set")?,
    ))
}

/// The skills directory of each tool zirc's skill is for: the ones asked for, when either
/// is; otherwise as [`default_skill_dirs`] finds them here.
fn skill_dirs(
    claude: Option<PathBuf>,
    codex: Option<PathBuf>,
    always_codex: bool,
) -> Result<Vec<(Tool, PathBuf)>> {
    if claude.is_some() || codex.is_some() {
        return Ok(claude
            .map(|dir| (Tool::ClaudeCode, dir))
            .into_iter()
            .chain(codex.map(|dir| (Tool::Codex, dir)))
            .collect());
    }
    Ok(default_skill_dirs(
        &home()?,
        &claude_config_dir()?,
        std::env::var_os("CODEX_HOME").map(PathBuf::from),
        always_codex,
    ))
}

/// Claude Code's skills directory, in its config directory `claude_config`; and Codex's when
/// Codex is set up in `home` (its config directory, `codex_home` or `~/.codex`, exists), or
/// `always_codex`, to remove or refresh a skill, which installs none.
///
/// Codex loads a person's own skills from `~/.agents/skills` since 0.95, which other tools
/// share; its older `$CODEX_HOME/skills` still loads but is deprecated
/// (openai/codex's codex-rs/ext/skills/src/host_roots.rs). Claude Code reads only its own.
fn default_skill_dirs(
    home: &Path,
    claude_config: &Path,
    codex_home: Option<PathBuf>,
    always_codex: bool,
) -> Vec<(Tool, PathBuf)> {
    let mut dirs = vec![(Tool::ClaudeCode, claude_config.join("skills"))];
    let codex_home = codex_home.unwrap_or_else(|| home.join(".codex"));
    if always_codex || codex_home.is_dir() {
        dirs.push((Tool::Codex, home.join(".agents").join("skills")));
    }
    dirs
}

/// Rewrites every installed zirc skill that describes an older zirc: whether any was.
pub(crate) fn refresh_skills() -> bool {
    skill_dirs(None, None, true).is_ok_and(|dirs| refresh_in(&dirs))
}

fn refresh_in(dirs: &[(Tool, PathBuf)]) -> bool {
    dirs.iter()
        .fold(false, |any, (_, dir)| refresh_skill(dir) || any)
}

/// Writes the zirc skill to each tool's skills directory (see [`skill_dirs`]), replacing
/// older ones, and answers where.
pub(crate) fn install_skills(
    claude: Option<PathBuf>,
    codex: Option<PathBuf>,
) -> Result<Vec<(Tool, PathBuf)>> {
    install_in(skill_dirs(claude, codex, false)?)
}

fn install_in(dirs: Vec<(Tool, PathBuf)>) -> Result<Vec<(Tool, PathBuf)>> {
    dirs.into_iter()
        .map(|(tool, skills)| {
            let dir = skills.join(PROGRAM);
            std::fs::create_dir_all(&dir)?;
            let path = dir.join("SKILL.md");
            std::fs::write(&path, skill())?;
            Ok((tool, path))
        })
        .collect()
}

/// Removes the zirc skill from each of `dirs`, saying what it removed.
fn remove_from(dirs: &[(Tool, PathBuf)], out: &mut impl Write) -> Result<()> {
    let mut removed = false;
    for (_, skills) in dirs {
        let dir = skills.join(PROGRAM);
        if dir.join("SKILL.md").exists() {
            std::fs::remove_dir_all(&dir)?;
            writeln!(out, "removed {}", shown(&dir))?;
            removed = true;
        }
    }
    if !removed {
        writeln!(out, "the {PROGRAM} skill isn't installed")?;
    }
    Ok(())
}

/// `zirc skill`.
pub(crate) fn install_or_remove(command: SkillCommand, out: &mut impl Write) -> Result<()> {
    match command {
        SkillCommand::Install {
            skills,
            codex_skills,
        } => {
            for (tool, path) in install_skills(skills, codex_skills)? {
                let tool = tool.name();
                writeln!(
                    out,
                    "installed the {PROGRAM} skill for {tool}: {}",
                    shown(&path)
                )?;
            }
            Ok(())
        }
        SkillCommand::Uninstall {
            skills,
            codex_skills,
        } => remove_from(&skill_dirs(skills, codex_skills, true)?, out),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    use zirc_core::ipc::{Direct, Overlap};

    use crate::lines::{direct_line, overlap_line};
    use crate::{Cli, run};

    #[test]
    fn the_agent_guide_quotes_the_pause_lines() {
        let guide = AGENT_GUIDE.split_whitespace().collect::<Vec<_>>().join(" ");
        for line in [
            zirc_proto::pause::paused_line("<nick>"),
            zirc_proto::pause::resumed_line("<nick>"),
        ] {
            assert!(guide.contains(&line), "the guide doesn't quote {line}");
        }
    }

    #[test]
    fn the_agent_guide_matches_what_the_cli_prints() {
        // The guide quotes the CLI's commands and output; keep them in step.
        let sat = zirc_proto::coworkers::tell_a_session("Fixer");
        let desk = zirc_proto::coworkers::desk_command("<desk> --session <your session>");
        for quoted in [
            "zirc status",
            "zirc daemon install",
            "zirc repo add",
            "zirc watch",
            "zirc who",
            "zirc post --session",
            "zirc login",
            "zirc join --session <your session> <topic>",
            "--topic <topic>",
            "zirc repo add --session",
            "zirc watch --once --session <your session>",
            "zirc thinking --session <your session>",
            "zirc file <link> --width 1280",
            "zirc request --session <your session>",
            "zirc gotcha --session <your session>",
            "zirc reference",
            "dm from <nick>",
            "zirc ask --session <your session> --to",
            "zirc reply --session <your session> <id>",
            "zirc queries",
            "zirc desk say",
            "zirc desk leave --session <your session>",
            sat.as_str(),
            desk.as_str(),
        ] {
            // As read, with the lines' breaks and indents as spaces.
            let guide = AGENT_GUIDE.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(guide.contains(quoted), "the guide doesn't mention {quoted}");
        }
        // zircd is the person's to start: no agent is told to.
        assert!(!AGENT_GUIDE.contains("zirc daemon start"));
        assert!(!skill().contains("zirc daemon start"));
        let query = direct_line(&Direct {
            from: "mattias-mini".into(),
            from_session: Some("cc-2".into()),
            text: "which branch?".into(),
            query: Some("q1".into()),
            ..Direct::default()
        });
        assert_eq!(query, "query from mattias-mini/cc-2 [q1]: which branch?");
        assert!(AGENT_GUIDE.contains("query from <nick>/<session> [<id>]: <text>"));
        let answer = direct_line(&Direct {
            answer: Some("q1".into()),
            text: "main".into(),
            from: "mattias-mbp".into(),
            from_session: Some("cc-1".into()),
            session: Some("cc-2".into()),
            ..Direct::default()
        });
        assert_eq!(answer, "answer from mattias-mbp/cc-1 [q1]: main");
        assert!(AGENT_GUIDE.contains("answer from <nick>/<session> [<id>]: <text>"));
        let note = direct_line(&Direct {
            note: true,
            text: "landed the login page".into(),
            from: "mattias-mbp".into(),
            from_session: Some("cc-1".into()),
            session: Some("cc-2".into()),
            ..Direct::default()
        });
        assert_eq!(note, "note from mattias-mbp/cc-1: landed the login page");
        assert!(AGENT_GUIDE.contains("note from <nick>/<session>: <text>"));
        let overlap = overlap_line(&Overlap {
            channel: "#c".into(),
            nick: "n".into(),
            paths: vec!["p".into()],
            ..Default::default()
        });
        assert_eq!(overlap, "#c overlap: n is also changing p");
        assert!(AGENT_GUIDE.contains("overlap: <nick> is also changing <paths>"));
        assert!(AGENT_GUIDE.contains(
            "overlap: worktrees <path> [<branch>] and <path> [<branch>] are both changing"
        ));
        assert!(
            AGENT_GUIDE.starts_with("## Zirc"),
            "it's appended under a heading of its own"
        );
    }

    /// Runs `zirc skill <action>` with each of `dirs` as its flag says, such as
    /// `--codex-skills`, and answers what it printed.
    async fn skill_command(action: &str, dirs: &[(&str, &Path)]) -> String {
        let mut args = vec!["zirc".to_owned(), "skill".to_owned(), action.to_owned()];
        for (flag, dir) in dirs {
            args.extend([(*flag).to_owned(), dir.to_str().unwrap().to_owned()]);
        }
        let mut out = Vec::new();
        run(Cli::try_parse_from(args).unwrap(), &mut out)
            .await
            .unwrap();
        String::from_utf8(out).unwrap()
    }

    #[tokio::test]
    async fn installs_the_skill_for_claude_code_and_codex() {
        let claude = tempfile::tempdir().unwrap();
        let codex = tempfile::tempdir().unwrap();
        let both = [
            ("--skills", claude.path()),
            ("--codex-skills", codex.path()),
        ];
        let printed = skill_command("install", &both).await;
        assert!(
            printed.starts_with("installed the zirc skill for Claude Code: "),
            "{printed}"
        );
        assert!(
            printed.contains("\ninstalled the zirc skill for Codex: "),
            "{printed}"
        );
        for dir in [&claude, &codex] {
            let installed = std::fs::read_to_string(dir.path().join("zirc/SKILL.md")).unwrap();
            // Claude Code and Codex read the name and description from the header, and
            // ignore the version; the body is the guide.
            assert!(installed.starts_with("---\nname: zirc\nversion: "));
            assert!(installed.contains("\ndescription: \"Coordinate with"));
            assert!(installed.ends_with(AGENT_GUIDE));
        }
    }

    #[tokio::test]
    async fn removes_the_skill_from_each_tool_asked() {
        let claude = tempfile::tempdir().unwrap();
        let codex = tempfile::tempdir().unwrap();
        let both = [
            ("--skills", claude.path()),
            ("--codex-skills", codex.path()),
        ];
        skill_command("install", &both).await;

        // Asked for Claude Code's alone, Codex's is left as it is.
        let removed = skill_command("uninstall", &both[..1]).await;
        assert!(removed.starts_with("removed "), "{removed}");
        assert!(!claude.path().join("zirc").exists());
        assert!(codex.path().join("zirc/SKILL.md").exists());
        let removed = skill_command("uninstall", &both).await;
        assert!(removed.starts_with("removed "), "{removed}");
        assert!(!codex.path().join("zirc").exists());
        assert_eq!(
            skill_command("uninstall", &both).await,
            "the zirc skill isn't installed\n"
        );
    }

    #[test]
    fn installs_for_codex_only_once_codex_is_set_up() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let claude = home.join(".claude");
        let codex_skill = home.join(".agents/skills/zirc/SKILL.md");
        let dirs = || default_skill_dirs(home, &claude, None, false);

        // No ~/.codex: Claude Code's alone.
        assert_eq!(dirs(), [(Tool::ClaudeCode, claude.join("skills"))]);
        install_in(dirs()).unwrap();
        assert!(claude.join("skills/zirc/SKILL.md").exists());
        assert!(!codex_skill.exists());

        // Once Codex is set up, its skill goes in ~/.agents/skills.
        std::fs::create_dir(home.join(".codex")).unwrap();
        assert_eq!(
            install_in(dirs()).unwrap(),
            [
                (Tool::ClaudeCode, claude.join("skills/zirc/SKILL.md")),
                (Tool::Codex, codex_skill.clone()),
            ]
        );
        assert_eq!(std::fs::read_to_string(&codex_skill).unwrap(), skill());

        // $CODEX_HOME counts as Codex's config directory instead of ~/.codex.
        let elsewhere = tempfile::tempdir().unwrap();
        let empty = tempfile::tempdir().unwrap();
        let codex_home =
            |dir: &Path| default_skill_dirs(empty.path(), &claude, Some(dir.into()), false);
        assert_eq!(codex_home(elsewhere.path()).len(), 2);
        assert_eq!(codex_home(&empty.path().join("none")).len(), 1);
    }

    #[test]
    fn refreshes_and_removes_codexs_skill_and_leaves_other_tools_be() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let codex_skill = home.join(".agents/skills/zirc/SKILL.md");
        let theirs = home.join(".agents/skills/theirs");
        std::fs::create_dir_all(&theirs).unwrap();
        // Refreshing and removing look in Codex's directory whether it's set up or not.
        let dirs = default_skill_dirs(home, &home.join(".claude"), None, true);
        std::fs::create_dir_all(codex_skill.parent().unwrap()).unwrap();

        // An update brings an older one up to this zirc.
        std::fs::write(
            &codex_skill,
            "---\nname: zirc\nversion: 0.0.1\n---\n\nold\n",
        )
        .unwrap();
        assert!(refresh_in(&dirs));
        assert_eq!(std::fs::read_to_string(&codex_skill).unwrap(), skill());

        // Removing it takes zirc's own alone.
        let mut out = Vec::new();
        remove_from(&dirs, &mut out).unwrap();
        let out = String::from_utf8(out).unwrap();
        assert!(out.starts_with("removed "), "{out}");
        assert!(!codex_skill.exists());
        assert!(theirs.exists());
    }

    #[test]
    fn a_newer_zirc_brings_an_installed_skill_up_to_it_and_installs_none() {
        // A test's zirc says no version of its own, and none is older than that.
        zirc_proto::version::set("1.2.3");
        let skills = tempfile::tempdir().unwrap();
        let path = skills.path().join("zirc/SKILL.md");
        // None installed stays none.
        assert!(!refresh_skill(skills.path()));
        assert!(!path.exists());

        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let installed = |version: &str| {
            std::fs::write(
                &path,
                format!("---\nname: zirc\nversion: {version}\n---\n\nrun `zirc read`\n"),
            )
            .unwrap();
        };
        // An older one is rewritten with this zirc's guide.
        installed("0.0.1");
        assert!(refresh_skill(skills.path()));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), skill());
        assert_eq!(skill_version(&skill()), Some(zirc_proto::version::get()));
        // The same, a newer one, and one whose version can't be read are left as they are.
        for version in [zirc_proto::version::get(), "999.0.0", "dev"] {
            installed(version);
            assert!(!refresh_skill(skills.path()), "{version}");
            assert!(
                std::fs::read_to_string(&path)
                    .unwrap()
                    .contains("zirc read")
            );
        }
        // One from before skills said their version is older than any.
        std::fs::write(&path, "---\nname: zirc\n---\n\nold\n").unwrap();
        assert!(refresh_skill(skills.path()));
        assert_eq!(version_numbers("0.1.27"), Some(vec![0, 1, 27]));
        assert_eq!(version_numbers("0.1.27-dev"), None);
    }
}
