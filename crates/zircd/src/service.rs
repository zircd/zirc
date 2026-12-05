//! Running zircd at login: a launchd agent on macOS, a systemd user service on Linux, each
//! running `zirc daemon run`. Both restart zircd if it fails, but not once it's stopped
//! (`zirc daemon stop`), and both keep it apart from any shell.
//!
//! Until 0.1.85 zircd was a binary of its own, `zircd`, and the service ran it. A zircd
//! started from a unit that still names it rewrites the unit to run `zirc daemon run`
//! ([`migrate`]), and once nothing runs it, removes the installer's `zircd` ([`retire`]).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use zirc_proto::PROGRAM;

use anyhow::{Context as _, Result, bail};

/// launchd's name for the agent.
const LABEL: &str = "dev.zirc.zircd";
/// systemd's name for the service.
const UNIT: &str = "zircd.service";
/// Seconds between restarts of a zircd that keeps failing, as with a config.toml it can't
/// read, so its log grows by a line or two a minute, not every second.
const THROTTLE: u32 = 30;

/// The arguments after zirc's path that run zircd: `zirc daemon run`.
pub const RUN: [&str; 2] = ["daemon", "run"];

/// The name zircd's binary had until 0.1.85, which a unit installed then still runs.
pub const LEGACY: &str = "zircd";

/// Installs and starts the service for this platform, running `zirc`.
///
/// # Errors
///
/// When `zirc` can't be found, the file can't be written, or launchd or systemd refuses it.
///
/// # Panics
///
/// Never: a service file's path has a directory.
pub fn install(home: &Path, zirc: &Path, out: &mut impl Write) -> Result<()> {
    let zirc = zirc
        .canonicalize()
        .with_context(|| format!("finding {}", zirc.display()))?;
    let path = service_file()?;
    std::fs::create_dir_all(path.parent().expect("a service file has a directory"))?;
    if cfg!(target_os = "macos") {
        std::fs::write(&path, launchd_plist(&zirc, home))?;
        // Replace an agent loaded earlier, then load this one.
        let _ = launchctl(&["bootout", &gui()?, &path.to_string_lossy()]);
        launchctl(&["bootstrap", &gui()?, &path.to_string_lossy()])?;
    } else {
        std::fs::write(&path, systemd_unit(&zirc, home))?;
        systemctl(&["daemon-reload"])?;
        systemctl(&["enable", "--now", UNIT])?;
    }
    writeln!(out, "installed {}; zircd now runs at login", path.display())?;
    Ok(())
}

/// Rewrites the unit installed for `home`, if it still runs the `zircd` binary, to run `zirc
/// daemon run` with the `zirc` beside it: what launchd or systemd reads the next time it
/// starts zircd. The zircd it runs now carries on. Whether it rewrote it.
///
/// # Errors
///
/// When the unit can't be written.
pub fn migrate(home: &Path) -> Result<bool> {
    let Some(legacy) = legacy_program(home) else {
        return Ok(false);
    };
    let zirc = legacy.with_file_name(zirc_proto::PROGRAM);
    if !zirc.is_file() {
        return Ok(false);
    }
    let path = service_file()?;
    if cfg!(target_os = "macos") {
        std::fs::write(&path, launchd_plist(&zirc, home))?;
    } else {
        std::fs::write(&path, systemd_unit(&zirc, home))?;
        // Read again now, rather than at the next login: nothing restarts it meanwhile.
        let _ = systemctl(&["daemon-reload"]);
    }
    tracing::info!(unit = %path.display(), "the unit runs zirc daemon run now, not zircd");
    Ok(true)
}

/// Removes the `zircd` the installer left beside `zirc` before 0.1.85, once nothing runs it:
/// not the unit for `home` ([`migrate`] first), and not this process, which `exe` is. Only
/// where the installer put zirc ([`zirc_core::update::RECEIPT`]): a `zircd` built or copied
/// elsewhere stays.
pub fn retire(home: &Path, exe: &Path) {
    let Some(dir) = exe.parent() else { return };
    let legacy = dir.join(LEGACY);
    if exe.file_name() == Some(std::ffi::OsStr::new(LEGACY))
        || !dir.join(zirc_core::update::RECEIPT).is_file()
        || !legacy.exists()
        || legacy_program(home).is_some()
    {
        return;
    }
    match std::fs::remove_file(&legacy) {
        Ok(()) => tracing::info!(path = %legacy.display(), "removed zircd: zirc runs it now"),
        Err(err) => tracing::warn!(path = %legacy.display(), "removing zircd: {err}"),
    }
}

/// The `zircd` binary the unit installed for `home` runs, if it runs one rather than `zirc
/// daemon run`.
fn legacy_program(home: &Path) -> Option<PathBuf> {
    if !installed_for(home) {
        return None;
    }
    legacy_in(&std::fs::read_to_string(service_file().ok()?).ok()?)
}

/// The `zircd` binary a unit, `installed`, runs, if it runs one.
fn legacy_in(installed: &str) -> Option<PathBuf> {
    let program = if installed.contains("<key>ProgramArguments</key>") {
        let args = installed.split_once("<key>ProgramArguments</key>")?.1;
        let first = args.split_once("<string>")?.1.split_once("</string>")?.0;
        unxml(first)
    } else {
        let line = installed
            .lines()
            .find_map(|line| line.strip_prefix("ExecStart="))?;
        // One quoted path alone, as units before 0.1.85 had it: they run zircd.
        let path = line.strip_prefix('"')?.strip_suffix('"')?;
        path.replace("$$", "$")
            .replace("%%", "%")
            .replace("\\\"", "\"")
            .replace("\\\\", "\\")
    };
    let program = PathBuf::from(program);
    (program.file_name() == Some(std::ffi::OsStr::new(LEGACY))).then_some(program)
}

/// Stops the service and removes it.
///
/// # Errors
///
/// When launchd or systemd refuses, or the file can't be removed.
pub fn uninstall(out: &mut impl Write) -> Result<()> {
    let path = service_file()?;
    if !path.exists() {
        writeln!(out, "zircd isn't installed")?;
        return Ok(());
    }
    if cfg!(target_os = "macos") {
        launchctl(&["bootout", &gui()?, &path.to_string_lossy()])?;
        std::fs::remove_file(&path)?;
    } else {
        systemctl(&["disable", "--now", UNIT])?;
        std::fs::remove_file(&path)?;
        systemctl(&["daemon-reload"])?;
    }
    writeln!(out, "removed {}", path.display())?;
    Ok(())
}

fn service_file() -> Result<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME").context("HOME isn't set")?);
    Ok(if cfg!(target_os = "macos") {
        home.join("Library/LaunchAgents")
            .join(format!("{LABEL}.plist"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map_or_else(|| home.join(".config"), PathBuf::from)
            .join("systemd/user")
            .join(UNIT)
    })
}

fn launchd_plist(zirc: &Path, home: &Path) -> String {
    // launchd appends zircd's output to it and never rotates it: zircd keeps it small itself
    // (zircd's `log` module).
    let log = zirc_core::paths::log(home);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{zirc}</string>
        <string>{run}</string>
        <string>{daemon_run}</string>
    </array>
    <key>EnvironmentVariables</key>
    <dict>
        <key>ZIRC_HOME</key>
        <string>{home}</string>
    </dict>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <dict>
        <key>SuccessfulExit</key>
        <false/>
    </dict>
    <key>ThrottleInterval</key>
    <integer>{THROTTLE}</integer>
    <key>StandardOutPath</key>
    <string>{log}</string>
    <key>StandardErrorPath</key>
    <string>{log}</string>
</dict>
</plist>
"#,
        zirc = xml(&zirc.to_string_lossy()),
        run = RUN[0],
        daemon_run = RUN[1],
        home = xml(&home.to_string_lossy()),
        log = xml(&log.to_string_lossy()),
    )
}

fn systemd_unit(zirc: &Path, home: &Path) -> String {
    format!(
        "[Unit]\n\
         Description={PROGRAM} daemon: one IRC connection for this machine\n\
         \n\
         [Service]\n\
         ExecStart=\"{zirc}\" {run}\n\
         Environment=\"ZIRC_HOME={home}\"\n\
         Restart=on-failure\n\
         RestartSec={THROTTLE}\n\
         \n\
         [Install]\n\
         WantedBy=default.target\n",
        // ExecStart expands $VARIABLES, Environment doesn't; both expand %specifiers.
        zirc = systemd_quoted(&zirc.to_string_lossy()).replace('$', "$$"),
        run = RUN.join(" "),
        home = systemd_quoted(&home.to_string_lossy()),
    )
}

/// `text` for inside a systemd unit's double quotes.
fn systemd_quoted(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%")
}

/// Whether the service installed for this platform runs zircd for `home`, so that starting
/// zircd is the service manager's to do.
#[must_use]
pub fn installed_for(home: &Path) -> bool {
    let Ok(path) = service_file() else {
        return false;
    };
    let Ok(installed) = std::fs::read_to_string(path) else {
        return false;
    };
    let ours = if cfg!(target_os = "macos") {
        format!(
            "<key>ZIRC_HOME</key>\n        <string>{}</string>",
            xml(&home.to_string_lossy())
        )
    } else {
        format!(
            "Environment=\"ZIRC_HOME={}\"",
            systemd_quoted(&home.to_string_lossy())
        )
    };
    installed.contains(&ours)
}

/// Starts the installed service's zircd, as after `zirc daemon stop`: a zircd that exits
/// cleanly stays stopped until then, or the next login.
///
/// # Errors
///
/// When launchd or systemd refuses.
pub fn start() -> Result<()> {
    if cfg!(target_os = "macos") {
        let path = service_file()?;
        // Loaded since login, unless something unloaded it.
        if launchctl(&["kickstart", &format!("{}/{LABEL}", gui()?)]).is_err() {
            launchctl(&["bootstrap", &gui()?, &path.to_string_lossy()])?;
        }
        Ok(())
    } else {
        systemctl(&["start", UNIT])
    }
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn unxml(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// launchd's domain for the logged-in user, `gui/<uid>`.
fn gui() -> Result<String> {
    let uid = Command::new("id").arg("-u").output()?;
    Ok(format!("gui/{}", String::from_utf8(uid.stdout)?.trim()))
}

fn launchctl(args: &[&str]) -> Result<()> {
    run("launchctl", args)
}

fn systemctl(args: &[&str]) -> Result<()> {
    let mut all = vec!["--user"];
    all.extend(args);
    run("systemctl", &all)
}

fn run(program: &str, args: &[&str]) -> Result<()> {
    let output = Command::new(program).args(args).output()?;
    if !output.status.success() {
        bail!(
            "{program} {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launchd_keeps_zircd_running_with_its_home() {
        let plist = launchd_plist(
            Path::new("/opt/zirc/bin/zirc"),
            Path::new("/Users/me/.zirc"),
        );
        assert!(plist.contains(
            "<array>\n        <string>/opt/zirc/bin/zirc</string>\n        \
             <string>daemon</string>\n        <string>run</string>\n    </array>"
        ));
        assert!(plist.contains("<key>ZIRC_HOME</key>\n        <string>/Users/me/.zirc</string>"));
        // Restarted when it fails, a little apart, but stopped when it's stopped.
        assert!(plist.contains(
            "<key>KeepAlive</key>\n    <dict>\n        <key>SuccessfulExit</key>\n        <false/>"
        ));
        assert!(plist.contains("<key>ThrottleInterval</key>\n    <integer>30</integer>"));
        assert!(plist.contains("<string>/Users/me/.zirc/zircd.log</string>"));
        assert_eq!(legacy_in(&plist), None);
    }

    #[test]
    fn escapes_paths_in_the_plist() {
        let plist = launchd_plist(Path::new("/a&b/<zirc>"), Path::new("/h"));
        assert!(plist.contains("/a&amp;b/&lt;zirc&gt;"));
    }

    #[test]
    fn systemd_restarts_zircd_with_its_home() {
        let unit = systemd_unit(
            Path::new("/usr/local/bin/zirc"),
            Path::new("/home/me/.zirc"),
        );
        assert!(unit.contains("ExecStart=\"/usr/local/bin/zirc\" daemon run\n"));
        assert!(unit.contains("Environment=\"ZIRC_HOME=/home/me/.zirc\""));
        assert!(unit.contains("Restart=on-failure"));
        assert!(unit.contains("RestartSec=30"));
        assert_eq!(legacy_in(&unit), None);
    }

    #[test]
    fn escapes_paths_in_the_unit() {
        let unit = systemd_unit(
            Path::new(r#"/opt/100%/"q"\$x/zirc"#),
            Path::new("/home/50%/.zirc"),
        );
        assert!(
            unit.contains(r#"ExecStart="/opt/100%%/\"q\"\\$$x/zirc" daemon run"#),
            "{unit}"
        );
        assert!(
            unit.contains(r#"Environment="ZIRC_HOME=/home/50%%/.zirc""#),
            "{unit}"
        );
    }

    /// Units as `zirc daemon install` wrote them before 0.1.85, running the zircd binary.
    #[test]
    fn finds_the_zircd_a_unit_from_before_0_1_84_runs() {
        let plist = launchd_plist(Path::new("/x"), Path::new("/Users/me/.zirc")).replace(
            "<string>/x</string>\n        <string>daemon</string>\n        <string>run</string>",
            "<string>/Users/me/.local/bin/zircd</string>",
        );
        assert_eq!(
            legacy_in(&plist),
            Some(PathBuf::from("/Users/me/.local/bin/zircd"))
        );
        let unit = "[Service]\nExecStart=\"/home/me/100%%/zircd\"\nRestart=on-failure\n";
        assert_eq!(legacy_in(unit), Some(PathBuf::from("/home/me/100%/zircd")));
    }
}
