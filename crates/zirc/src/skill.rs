//! The zirc skill for Claude Code, Codex and Antigravity, and the guides `zirc agent-guide` and `zirc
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
    /// Write the zirc skill where each coding tool here loads it, replacing older ones.
    ///
    /// Claude Code loads it from ~/.claude/skills/zirc. Codex loads it from
    /// ~/.agents/skills/zirc, as do GitHub Copilot's CLI, Amp and Factory's Droid; it's
    /// written only once Codex is set up here (its config directory, ~/.codex unless moved,
    /// exists). Antigravity's App and CLI load it from ~/.gemini/config/skills/zirc, written
    /// once ~/.gemini exists. Run this again after installing either. Each zirc update keeps
    /// them all up to date.
    Install {
        /// Claude Code's skills directory, and none for the others. ~/.claude/skills unless set.
        #[arg(long, hide = true)]
        skills: Option<PathBuf>,
        /// Codex's skills directory, and none for the others. ~/.agents/skills unless set.
        #[arg(long, hide = true)]
        codex_skills: Option<PathBuf>,
        /// Antigravity's skills directory, and none for the others. ~/.gemini/config/skills
        /// unless set.
        #[arg(long, hide = true)]
        gemini_skills: Option<PathBuf>,
    },
    /// Remove the zirc skill from Claude Code, Codex and Antigravity.
    Uninstall {
        /// Claude Code's skills directory, and none for the others. ~/.claude/skills unless set.
        #[arg(long, hide = true)]
        skills: Option<PathBuf>,
        /// Codex's skills directory, and none for the others. ~/.agents/skills unless set.
        #[arg(long, hide = true)]
        codex_skills: Option<PathBuf>,
        /// Antigravity's skills directory, and none for the others. ~/.gemini/config/skills
        /// unless set.
        #[arg(long, hide = true)]
        gemini_skills: Option<PathBuf>,
    },
}

/// A coding tool that loads zirc's skill, each from a directory of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tool {
    ClaudeCode,
    Codex,
    Antigravity,
}

impl Tool {
    /// What people call it, by [`zirc_proto::tool_name`]: Codex's directory names the other
    /// tools that read it too.
    pub(crate) fn name(self) -> String {
        match self {
            Self::ClaudeCode => zirc_proto::tool_name(zirc_proto::CLAUDE_CODE),
            Self::Codex => format!(
                "{}, Copilot CLI, Amp and Droid",
                zirc_proto::tool_name(zirc_proto::CODEX)
            ),
            Self::Antigravity => zirc_proto::tool_name(zirc_proto::ANTIGRAVITY),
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
         concerns the session); before the first edit for a task (`zirc intend`); and when you learn \
         something the hard way about some paths that the next session changing them should \
         know (`zirc gotcha`). Also when your user asks you to set them up with Zirc \
         (`zirc setup-guide`).\"\n\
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

/// Codex's config directory: `$CODEX_HOME`, or `~/.codex`.
pub(crate) fn codex_home() -> Result<PathBuf> {
    std::env::var_os("CODEX_HOME")
        .map_or_else(|| Ok(home()?.join(".codex")), |dir| Ok(PathBuf::from(dir)))
}

fn home() -> Result<PathBuf> {
    Ok(PathBuf::from(
        std::env::var_os("HOME").context("HOME isn't set")?,
    ))
}

/// The config directories, in a person's home, of tools other than Codex that read
/// `~/.agents/skills`: GitHub Copilot's CLI (docs.github.com's add-skills), Factory's Droid
/// (docs.factory.com/docs/harness/skills) and Amp (ampcode.com's manual).
const AGENTS_TOOLS: [&str; 3] = [".copilot", ".factory", ".config/amp"];

/// Skills directories asked for by flags, each tool's or none.
#[derive(Default)]
pub(crate) struct AskedDirs {
    pub(crate) claude: Option<PathBuf>,
    pub(crate) codex: Option<PathBuf>,
    pub(crate) antigravity: Option<PathBuf>,
}

/// The skills directory of each tool zirc's skill is for: the ones asked for, when any is;
/// otherwise as [`default_skill_dirs`] finds them here.
fn skill_dirs(asked: AskedDirs, always_codex: bool) -> Result<Vec<(Tool, PathBuf)>> {
    let AskedDirs {
        claude,
        codex,
        antigravity,
    } = asked;
    if claude.is_some() || codex.is_some() || antigravity.is_some() {
        return Ok(claude
            .map(|dir| (Tool::ClaudeCode, dir))
            .into_iter()
            .chain(codex.map(|dir| (Tool::Codex, dir)))
            .chain(antigravity.map(|dir| (Tool::Antigravity, dir)))
            .collect());
    }
    Ok(default_skill_dirs(
        &home()?,
        &claude_config_dir()?,
        Some(codex_home()?),
        always_codex,
    ))
}

/// Claude Code's skills directory, in its config directory `claude_config`; the one Codex
/// shares with GitHub Copilot's CLI, Amp and Factory's Droid when any is set up in `home`
/// (Codex's config directory, `codex_home` or `~/.codex`, exists, or [`AGENTS_TOOLS`]'s); and
/// Antigravity's when `~/.gemini` exists. `always_codex` gives both whatever is set up, to
/// remove or refresh a skill, which installs none.
///
/// Codex loads a person's own skills from `~/.agents/skills` since 0.95, which other tools
/// share; its older `$CODEX_HOME/skills` still loads but is deprecated
/// (openai/codex's codex-rs/ext/skills/src/host_roots.rs). Claude Code reads only its own.
/// Antigravity's App and CLI both read `~/.gemini/config/skills` alone
/// (antigravity.google/docs/customization-discovery).
fn default_skill_dirs(
    home: &Path,
    claude_config: &Path,
    codex_home: Option<PathBuf>,
    always_codex: bool,
) -> Vec<(Tool, PathBuf)> {
    let mut dirs = vec![(Tool::ClaudeCode, claude_config.join("skills"))];
    let codex_home = codex_home.unwrap_or_else(|| home.join(".codex"));
    let agents_tool = AGENTS_TOOLS.iter().any(|dir| home.join(dir).is_dir());
    if always_codex || agents_tool || codex_home.is_dir() {
        dirs.push((Tool::Codex, home.join(".agents").join("skills")));
    }
    let gemini = home.join(".gemini");
    if always_codex || gemini.is_dir() {
        dirs.push((Tool::Antigravity, gemini.join("config").join("skills")));
    }
    dirs
}

/// Rewrites every installed zirc skill that describes an older zirc: whether any was.
pub(crate) fn refresh_skills() -> bool {
    skill_dirs(AskedDirs::default(), true).is_ok_and(|dirs| refresh_in(&dirs))
}

fn refresh_in(dirs: &[(Tool, PathBuf)]) -> bool {
    dirs.iter()
        .fold(false, |any, (_, dir)| refresh_skill(dir) || any)
}

/// Writes the zirc skill to each tool's skills directory (see [`skill_dirs`]), replacing
/// older ones, and answers where.
pub(crate) fn install_skills(asked: AskedDirs) -> Result<Vec<(Tool, PathBuf)>> {
    install_in(skill_dirs(asked, false)?)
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
            gemini_skills,
        } => {
            let asked = AskedDirs {
                claude: skills,
                codex: codex_skills,
                antigravity: gemini_skills,
            };
            for (tool, path) in install_skills(asked)? {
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
            gemini_skills,
        } => {
            let asked = AskedDirs {
                claude: skills,
                codex: codex_skills,
                antigravity: gemini_skills,
            };
            remove_from(&skill_dirs(asked, true)?, out)
        }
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
            "zirc playbook <path>",
            "zirc report <desk> --kind <kind> --key",
            // The flag a rename needs, as the core names it.
            zirc_proto::desk_edit::RENAME_FLAG,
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
            printed.contains("\ninstalled the zirc skill for Codex, Copilot CLI, Amp and Droid: "),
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

        // Copilot's CLI, Amp and Droid read the same directory.
        let other = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(other.path().join(".config/amp")).unwrap();
        assert_eq!(
            default_skill_dirs(other.path(), &claude, None, false).len(),
            2
        );

        // $CODEX_HOME counts as Codex's config directory instead of ~/.codex.
        let elsewhere = tempfile::tempdir().unwrap();
        let empty = tempfile::tempdir().unwrap();
        let codex_home =
            |dir: &Path| default_skill_dirs(empty.path(), &claude, Some(dir.into()), false);
        assert_eq!(codex_home(elsewhere.path()).len(), 2);
        assert_eq!(codex_home(&empty.path().join("none")).len(), 1);
    }

    #[test]
    fn installs_for_antigravity_only_once_gemini_is_set_up() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let claude = home.join(".claude");
        let dirs = || default_skill_dirs(home, &claude, None, false);
        assert_eq!(dirs().len(), 1);

        // Antigravity's App and CLI read ~/.gemini/config/skills, once ~/.gemini exists.
        std::fs::create_dir(home.join(".gemini")).unwrap();
        let skill_path = home.join(".gemini/config/skills/zirc/SKILL.md");
        assert_eq!(
            install_in(dirs()).unwrap()[1],
            (Tool::Antigravity, skill_path.clone())
        );
        assert_eq!(std::fs::read_to_string(&skill_path).unwrap(), skill());
        // Refreshing and removing look there whether it's set up or not.
        let empty = tempfile::tempdir().unwrap();
        let all = default_skill_dirs(empty.path(), &claude, None, true);
        assert_eq!(all.last().map(|(tool, _)| *tool), Some(Tool::Antigravity));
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
