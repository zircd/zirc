//! The terminals zirc.dev shows (fixtures/home/terminals.json): the morning of the team on zirc.dev's home page (fixtures/home), run with
//! the real CLI and zircd against a real Ergo, as Henrik's and Raj's machines would run it, then
//! made the same each run: the server's address, the scratch directories and message ids
//! read as the team's. The test fails when what zirc prints has changed, and leaves what it
//! printed now in its outputs: `bazel run //fixtures/home:terminals` copies that in.

use std::fmt::Write as _;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use clap::Parser as _;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::mpsc;
use zirc::Cli;
use zirc_test_ergo::{Ergo, require_ergo};

const WAIT: Duration = Duration::from_secs(15);

/// How long a machine's working set may take to reach another's zircd: a channel hears a
/// machine's changed set no sooner than [`zircd::UPDATE_EVERY`] after it last heard one, then
/// the scan and the server add a little, which a loaded CI machine makes seconds.
const SETS: Duration = zircd::UPDATE_EVERY.saturating_add(WAIT);

/// The passphrase of an account a machine signs in to here.
const PASSPHRASE: &str = "a-passphrase";

/// How long a watch is given to say nothing more after what it was waited for.
const QUIET: Duration = Duration::from_millis(800);

/// One machine of the team's: its zirc directory and its clone of zirc/backend.
struct Machine {
    home: TempDir,
    repo: TempDir,
}

impl Machine {
    /// `owner`'s machine `nick`, whose decisions are theirs, as `zirc login` sets it up.
    async fn new(ergo: &Ergo, nick: &str, owner: &str) -> Self {
        let home = tempfile::Builder::new()
            .prefix("zirc")
            .tempdir_in("/tmp")
            .unwrap();
        let port = ergo.port().to_string();
        let args = [
            "init",
            "--server",
            "127.0.0.1",
            "--port",
            &port,
            "--no-tls",
            "--nick",
            nick,
        ];
        run(home.path(), &args).await.unwrap();
        let config = home.path().join("config.toml");
        // At the top, before any table.
        let text = std::fs::read_to_string(&config).unwrap();
        std::fs::write(&config, format!("owner = \"{owner}\"\n{text}")).unwrap();
        let repo = zirc_test_ergo::git::clone("https://github.com/zirc/backend.git");
        let machine = Self { home, repo };
        // The harness two of them go on to change, in every clone and on its origin's main
        // as far as each knows: a file both change is compared by its lines, which takes a
        // commit both have and are built on.
        machine.edit("tests/e2e/harness.rs", "pub const RETRIES: u32 = 1;\n");
        let git = |args: &[&str]| zirc_test_ergo::git::git(machine.repo.path(), args);
        git(&["add", "tests"]);
        zirc_test_ergo::git::commit(machine.repo.path(), "The e2e harness");
        git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
        machine
    }

    /// `zirc <args>` in the machine's clone, as a person types it, less what this machine's
    /// load adds: `zirc status` says when zircd was busy ([`zirc::BUSY`]), which a loaded CI
    /// machine made it say in the home page's terminals (build 3413).
    async fn zirc(&self, args: &[&str]) -> String {
        std::env::set_current_dir(self.repo.path()).unwrap();
        match run(self.home.path(), args).await {
            Ok(out) => out
                .split_inclusive('\n')
                .filter(|line| !line.starts_with(zirc::BUSY))
                .collect(),
            Err(err) => format!("zirc: {err:#}\n"),
        }
    }

    /// Registers the machine's account and has its zircd sign in to it, as `zirc login`
    /// leaves one: the server then says whose a direct message is, and its owner's own
    /// reach its sessions (the morning).
    async fn signs_in(&self, ergo: &Ergo) {
        let config = self.home.path().join("config.toml");
        let text = std::fs::read_to_string(&config).unwrap();
        let nick = text
            .lines()
            .find_map(|line| line.strip_prefix("nick = "))
            .unwrap()
            .trim_matches('"')
            .to_owned();
        zirc_test_irc::register(ergo, &nick, PASSPHRASE).await;
        let account = format!("\n[account]\nname = \"{nick}\"\npassword = \"{PASSPHRASE}\"\n");
        std::fs::write(&config, text + &account).unwrap();
    }

    fn edit(&self, path: &str, text: &str) {
        let file = self.repo.path().join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
}

async fn run(home: &Path, args: &[&str]) -> anyhow::Result<String> {
    let mut out = Vec::new();
    let mut all = vec!["zirc", "--home", home.to_str().unwrap()];
    all.extend(args);
    zirc::run(Cli::try_parse_from(all)?, &mut out).await?;
    Ok(String::from_utf8(out)?)
}

async fn until(machine: &Machine, args: &[&str], has: &str) {
    until_within(WAIT, machine, args, has).await;
}

async fn until_within(within: Duration, machine: &Machine, args: &[&str], has: &str) {
    tokio::time::timeout(within, async {
        while !machine.zirc(args).await.contains(has) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("zirc {args:?} never said {has:?}"));
}

/// Until `machine`'s zircd knows `session`'s working set, its change to the e2e harness, which
/// may take [`SETS`].
async fn until_knows(machine: &Machine, session: &str) {
    let set = format!("main ({session}): tests/e2e/harness.rs");
    until_within(SETS, machine, &["who"], &set).await;
}

/// What a watch prints, a line at a time.
struct Lines(mpsc::UnboundedSender<String>, Vec<u8>);

impl Write for Lines {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.1.extend_from_slice(bytes);
        while let Some(end) = self.1.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.1.drain(..=end).collect();
            let _ = self
                .0
                .send(String::from_utf8_lossy(&line).trim_end().to_owned());
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The lines a watch prints from now until it's quiet, waiting for the first.
async fn heard(lines: &mut mpsc::UnboundedReceiver<String>) -> Vec<String> {
    let mut all = vec![match tokio::time::timeout(WAIT, lines.recv()).await {
        Ok(Some(line)) => line,
        _ => return vec!["(nothing)".to_owned()],
    }];
    while let Ok(Some(line)) = tokio::time::timeout(QUIET, lines.recv()).await {
        all.push(line);
    }
    all
}

/// A terminal: what was typed, and what came back.
#[derive(Default)]
struct Terminal {
    title: &'static str,
    lines: Vec<Value>,
}

impl Terminal {
    fn new(title: &'static str) -> Self {
        Self {
            title,
            lines: Vec::new(),
        }
    }

    fn typed(&mut self, command: &str, output: &str) {
        self.lines.push(json!({ "command": command }));
        for line in output.lines() {
            self.lines.push(json!({ "output": line }));
        }
    }

    fn printed(&mut self, lines: &[String]) {
        for line in lines {
            self.lines.push(json!({ "output": line }));
        }
    }
}

#[tokio::test]
async fn the_terminals_are_as_stored() {
    let ergo = require_ergo!();
    // Absolute: the commands below run in each machine's clone.
    let Some(stored) =
        std::env::var_os("ZIRC_TERMINALS").map(|path| std::env::current_dir().unwrap().join(path))
    else {
        eprintln!("ZIRC_TERMINALS isn't set: run this with bazel test");
        return;
    };
    let henrik = Machine::new(&ergo, "henrik-mbp", "henrik").await;
    let raj = Machine::new(&ergo, "raj-studio", "raj").await;
    raj.signs_in(&ergo).await;
    let ci = Machine::new(&ergo, "ci-runner", "ci").await;
    // Raj's zircd runs in a terminal tab of its own, as the home page's hero shows it.
    let (tab, mut raj_tab) = mpsc::unbounded_channel();
    for machine in [&henrik, &raj, &ci] {
        let home = machine.home.path().to_owned();
        let hooks = zircd::Hooks {
            activity: (machine.home.path() == raj.home.path()).then(|| tab.clone()),
            ..zircd::Hooks::default()
        };
        tokio::spawn(zircd::run_with(home, std::future::pending(), hooks));
    }
    until(&henrik, &["status"], "connected").await;
    until(&raj, &["status"], "connected").await;
    until(&ci, &["status"], "connected").await;
    let mut terminals: Vec<(&str, Terminal)> = Vec::new();

    terminals.push(("repo-watch", watching_repo(&henrik).await));

    terminals.push(("repo-add", adding_repos(&henrik, &raj, &ci).await));

    // Raj's agent has been in the e2e harness a while; it watches for what concerns it.
    raj.edit("tests/e2e/harness.rs", "pub const RETRIES: u32 = 3;\n");
    // Raj's working set itself, not the intent zircd says for it, which names the file too
    // and could come first: Henrik's intend then didn't know the set (flaky-73 to 80).
    until_knows(&henrik, "cc-91b7").await;
    let mut lines = watching(&raj, "cc-91b7").await;
    let mut watch = Terminal::new("zirc watch --session cc-91b7");
    watch
        .lines
        .push(json!({ "command": "zirc watch --session cc-91b7" }));

    // Henrik's agent says what it's about to change, and Raj's hears it.
    let mut coordinate = Terminal::new("~/src/backend");
    let intent = [
        "intend",
        "--session",
        "cc-7d3a",
        "tests/e2e/reconnect.rs",
        "tests/e2e/harness.rs",
        "-m",
        "reconnect test: bind port 0",
    ];
    let said = henrik.zirc(&intent).await;
    coordinate.typed(
        "zirc intend --session cc-7d3a tests/e2e/reconnect.rs tests/e2e/harness.rs -m \"reconnect test: bind port 0\"",
        &said,
    );
    // The plan wakes no one: Raj's watch says it with the overlap, which does.
    henrik.edit("tests/e2e/harness.rs", "pub const RETRIES: u32 = 2;\n");
    // Raj's watch hears the overlap once Raj's zircd has Henrik's set, which her machine holds
    // till UPDATE_EVERY after it last told #backend one, at `repo add`: some 12 s from now.
    // Unwaited, CI's landing below came first on a loaded CI machine (5715189a4).
    until_knows(&raj, "cc-7d3a").await;
    watch.printed(&heard(&mut lines).await);
    coordinate.typed("zirc who", &henrik.zirc(&["who"]).await);
    terminals.push(("coordinate", coordinate));

    // Raj's agent needs main-fix to land first: it says so, then watches, and is called back
    // when it does.
    let mut callback = Terminal::new("~/src/backend");
    callback.typed(
        "zirc wait-for --session cc-91b7 main-fix",
        &raj.zirc(&["wait-for", "--session", "cc-91b7", "main-fix"])
            .await,
    );
    callback
        .lines
        .push(json!({ "command": "zirc watch --session cc-91b7" }));

    // CI says the landing went in, naming the session that asked for it.
    let mut landing = Terminal::new("ci");
    let landed = [
        "emit",
        "x-build/landing",
        "--session",
        "ci",
        "--json",
        r#"{"branch":"main-fix","commit":"9c1e2ab","build":1419}"#,
        "cc-91b7: main-fix landed as 9c1e2ab (build 1419): rebase onto it",
    ];
    let sent = ci.zirc(&landed).await;
    landing.typed(
        "zirc emit x-build/landing --session ci --json '{\"branch\":\"main-fix\",\"commit\":\"9c1e2ab\",\"build\":1419}' \"cc-91b7: main-fix landed as 9c1e2ab (build 1419): rebase onto it\"",
        &sent,
    );
    let called_back = heard(&mut lines).await;
    watch.printed(&called_back);
    callback.printed(&called_back);
    terminals.push(("ci", landing));
    terminals.push(("callback", callback));

    terminals.push(("decide", deciding(&henrik).await));
    terminals.push(("watch", watch));
    terminals.push(("zircd", zircd_tab(&mut raj_tab)));
    morning(&ergo, [&henrik, &raj, &ci], &mut lines, &mut terminals).await;

    let mut now = serde_json::Map::new();
    for (name, terminal) in terminals {
        let lines: Vec<Value> = terminal
            .lines
            .into_iter()
            .map(|line| as_the_teams(line, &ergo, &[&henrik, &raj, &ci]))
            .collect();
        now.insert(
            name.to_owned(),
            json!({ "title": terminal.title, "lines": lines }),
        );
    }
    let now = serde_json::to_string_pretty(&Value::Object(now)).unwrap() + "\n";
    same_as_stored(&stored, &now);
}

/// The overlap Raj's watch printed, from the terminal that has it.
fn called_back_overlap(terminals: &[(&str, Terminal)]) -> String {
    let (_, watch) = terminals.iter().find(|(name, _)| *name == "watch").unwrap();
    watch
        .lines
        .iter()
        .filter_map(|line| line["output"].as_str())
        .find(|line| line.contains(" overlap: "))
        .expect("the watch printed an overlap")
        .to_owned()
}

/// One session's morning, the home page's What it does: each line Raj's session read as
/// zirc woke it or told it, in the morning's order. Her own message from her phone; the
/// lesson Henrik's session kept, told as hers names its task; the `overlap` her watch
/// printed earlier, from `terminals`, which it's added to; her turn at the build, as `zirc
/// lease` says it; then CI on her landing, red and
/// landed. Run after the hero's tab is read, as it adds to what Raj's zircd did.
async fn morning(
    ergo: &Ergo,
    [henrik, raj, ci]: [&Machine; 3],
    lines: &mut mpsc::UnboundedReceiver<String>,
    terminals: &mut Vec<(&str, Terminal)>,
) {
    let overlap = called_back_overlap(terminals);
    let mut morning = Terminal::new("cc-91b7");
    let first = |heard: Vec<String>| heard.into_iter().take(1).collect::<Vec<_>>();
    let (owner, _owner_in) = zirc_test_irc::integration(ergo, "raj").await;
    owner
        .privmsg("raj-studio", "cc-91b7: rotate the staging certificates")
        .unwrap();
    morning.printed(&first(heard(lines).await));
    let lesson = [
        "gotcha",
        "tests/e2e",
        "--session",
        "cc-7d3a",
        "-m",
        "bind port 0 in tests: 6697 is taken on CI",
    ];
    henrik.zirc(&lesson).await;
    until(raj, &["gotchas", "tests/e2e"], "bind port 0").await;
    let task = [
        "intend",
        "--session",
        "cc-91b7",
        "tests/e2e/certs.rs",
        "-m",
        "rotate the staging certificates",
    ];
    let told = raj.zirc(&task).await;
    let learnt: Vec<String> = told
        .lines()
        .skip_while(|line| !line.starts_with("gotchas others learnt"))
        .take(2)
        .map(same_day)
        .collect();
    assert_eq!(learnt.len(), 2, "{told}");
    morning.printed(&learnt);
    morning.printed(&[overlap]);
    let turn = raj.zirc(&["lease", "build", "--session", "cc-91b7"]).await;
    let turn: Vec<String> = turn.lines().take(1).map(str::to_owned).collect();
    assert_eq!(turn.len(), 1, "no line from zirc lease");
    morning.printed(&turn);
    for (json, text) in [
        (
            r#"{"branch":"staging-certs","build":1420}"#,
            "cc-91b7: //tests/e2e:reconnect is the first test to fail, while build 1420 still runs",
        ),
        (
            r#"{"branch":"staging-certs","commit":"4be07d1","build":1421}"#,
            "cc-91b7: landed staging-certs as 4be07d1 (build 1421)",
        ),
    ] {
        let said = [
            "emit",
            "x-build/landing",
            "--session",
            "ci",
            "--json",
            json,
            text,
        ];
        ci.zirc(&said).await;
        morning.printed(&first(heard(lines).await));
    }
    terminals.push(("morning", morning));
}

/// A gotcha's line with its day, the day the test ran, as the morning's.
fn same_day(line: &str) -> String {
    let at = line.len() - line.trim_start().len();
    let (indent, rest) = line.split_at(at);
    let dated = rest.len() > 10
        && rest.as_bytes()[..10].iter().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                *b == b'-'
            } else {
                b.is_ascii_digit()
            }
        });
    if dated {
        format!("{indent}2026-11-05{}", &rest[10..])
    } else {
        line.to_owned()
    }
}

/// Raj's zircd's tab: `zircd`, then each line it printed of what it did all morning, at the
/// morning's time.
fn zircd_tab(tab: &mut mpsc::UnboundedReceiver<String>) -> Terminal {
    let mut terminal = Terminal::new("zircd");
    terminal.lines.push(json!({ "command": "zircd" }));
    let mut lines = Vec::new();
    while let Ok(line) = tab.try_recv() {
        // `09:41 what it did`: the time is when the test ran.
        let what = line.split_once(' ').map_or(line.as_str(), |(_, what)| what);
        lines.push(format!("09:33 {what}"));
    }
    terminal.printed(&lines);
    terminal
}

/// Getting started: Henrik watches the repository from her clone, as zirc.dev's home page shows
/// it, and zircd says where.
async fn watching_repo(henrik: &Machine) -> Terminal {
    let mut watched = Terminal::new("~/src/backend");
    watched.typed("zirc repo add", &henrik.zirc(&["repo", "add"]).await);
    until(henrik, &["status"], "#agents").await;
    watched.typed("zirc status", &henrik.zirc(&["status"]).await);
    watched
}

/// Henrik's agent adds the repository as its own session's, as Raj's and CI do theirs.
async fn adding_repos(henrik: &Machine, raj: &Machine, ci: &Machine) -> Terminal {
    let mut start = Terminal::new("~/src/backend");
    let added = henrik.zirc(&["repo", "add", "--session", "cc-7d3a"]).await;
    start.typed("zirc repo add --session cc-7d3a", &added);
    raj.zirc(&["repo", "add", "--session", "cc-91b7"]).await;
    ci.zirc(&["repo", "add"]).await;
    until(henrik, &["status"], "#agents").await;
    start.typed("zirc status", &henrik.zirc(&["status"]).await);
    start
}

/// Raj's machine's `zirc watch --session <session>`, once zircd has it: what it prints.
async fn watching(machine: &Machine, session: &'static str) -> mpsc::UnboundedReceiver<String> {
    let (sender, lines) = mpsc::unbounded_channel();
    let home = machine.home.path().to_owned();
    tokio::spawn(async move {
        let args = [
            "zirc",
            "--home",
            home.to_str().unwrap(),
            "watch",
            "--session",
            session,
        ];
        let cli = Cli::try_parse_from(args).unwrap();
        let _ = zirc::run(cli, &mut Lines(sender, Vec::new())).await;
    });
    until(machine, &["status"], session).await;
    lines
}

/// Henrik decides, and her agent records it in her words.
async fn deciding(henrik: &Machine) -> Terminal {
    let mut decide = Terminal::new("~/src/backend");
    let decided = [
        "decide",
        "--session",
        "cc-7d3a",
        "--quote",
        "land it ahead of the queue",
        "--about",
        "the fix for main",
    ];
    decide.typed(
        "zirc decide --session cc-7d3a --quote \"land it ahead of the queue\" --about \"the fix for main\"",
        &henrik.zirc(&decided).await,
    );
    decide.typed("zirc decisions", &henrik.zirc(&["decisions"]).await);
    decide
}

/// Fails, leaving `now` in the test's outputs, when it isn't what's `stored`.
fn same_as_stored(stored: &Path, now: &str) {
    let before = std::fs::read_to_string(stored).unwrap();
    if now != before {
        if let Some(out) = std::env::var_os("TEST_UNDECLARED_OUTPUTS_DIR") {
            std::fs::write(Path::new(&out).join("terminals.json"), now).unwrap();
        }
        let mut diff = String::new();
        let (old, new): (Vec<_>, Vec<_>) = (before.lines().collect(), now.lines().collect());
        for i in (0..old.len().max(new.len()))
            .filter(|&i| old.get(i) != new.get(i))
            .take(10)
        {
            writeln!(
                diff,
                "- {}\n+ {}",
                old.get(i).unwrap_or(&""),
                new.get(i).unwrap_or(&"")
            )
            .unwrap();
        }
        panic!(
            "zirc prints something else now than oss/fixtures/home/terminals.json says:\n{diff}\n\
             bring it up to date with: bazel run //fixtures/home:terminals"
        );
    }
}

/// A line as the team's: the test server's address as the team's, scratch directories as the paths
/// people have, message ids as one id, times as the morning of the team on zirc.dev's home page (fixtures/home), and zirc's version as
/// `<version>`, which the page fills in.
fn as_the_teams(line: Value, ergo: &Ergo, machines: &[&Machine]) -> Value {
    let Value::Object(mut fields) = line else {
        return line;
    };
    for text in fields.values_mut() {
        let Value::String(s) = text else { continue };
        let mut out = s.replace(
            &format!("127.0.0.1:{}", ergo.port()),
            "zirc.irc.zirc.dev:6697",
        );
        for machine in machines {
            for (dir, as_shown) in [
                (machine.repo.path(), "~/src/backend"),
                (machine.home.path(), "~/.zirc"),
            ] {
                // macOS's /tmp is /private/tmp, which the CLI may print either way.
                let dir = dir.to_string_lossy();
                out = out
                    .replace(&format!("/private{dir}"), as_shown)
                    .replace(dir.as_ref(), as_shown);
            }
        }
        let version = format!("zircd {}", zirc_proto::version::get());
        *s = same_times(&same_ids(&out)).replace(&version, "zircd <version>");
    }
    Value::Object(fields)
}

/// `[id 1a2b3c]` as `[id 7f3a2c]`: a message's id is the server's, new each run.
fn same_ids(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find("[id ") {
        out.push_str(&rest[..at + 4]);
        rest = &rest[at + 4..];
        let end = rest.find(']').unwrap_or(rest.len());
        out.push_str("7f3a2c");
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// A time, `2026-11-08T17:17:23.534Z`, as the morning's `2026-11-05T09:33:00.000Z`, and an
/// intent's `(29m left)` as `(30m left)`: both are when the test ran.
fn same_times(line: &str) -> String {
    const MORNING: &str = "2026-11-05T09:33:00.000Z";
    let shape = |c: u8, want: u8| match want {
        b'9' => c.is_ascii_digit(),
        _ => c == want,
    };
    let bytes = line.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let long = b"9999-99-99T99:99:99.999Z";
        let short = b"9999-99-99T99:99:99Z";
        let matches = |pattern: &[u8]| {
            bytes.len() >= i + pattern.len()
                && pattern.iter().zip(&bytes[i..]).all(|(&p, &c)| shape(c, p))
        };
        if let Some(len) = [long.len(), short.len()]
            .into_iter()
            .find(|&len| matches(if len == long.len() { long } else { short }))
        {
            out.push_str(MORNING);
            i += len;
        } else {
            let c = line[i..].chars().next().unwrap();
            out.push(c);
            i += c.len_utf8();
        }
    }
    let mut left = String::new();
    let mut rest = out.as_str();
    while let Some(at) = rest.find("m left)") {
        let start = rest[..at].rfind('(').map_or(at, |p| p + 1);
        if rest[start..at].bytes().all(|b| b.is_ascii_digit()) && start < at {
            left.push_str(&rest[..start]);
            left.push_str("30");
        } else {
            left.push_str(&rest[..at]);
        }
        left.push_str("m left)");
        rest = &rest[at + "m left)".len()..];
    }
    left.push_str(rest);
    left
}
