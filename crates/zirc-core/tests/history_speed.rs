//! How soon connecting shows an office's history, at zirc's servers' limits: Ergo's fakelag
//! as a hosted server's sidecar sets it (a burst of 50 lines, then 20 a second), its default
//! `max-sendq`, history in SQLite as every server keeps it, and the person a phone's distance
//! away. An office shaped like zirc's own is seeded by its operator, whom fakelag doesn't hold
//! back; then the person connects with the chat core every app runs, and the test times each
//! page of history they're answered with.
//!
//! Every app connected to zirc's office paged through its rooms of machines' events, #leases
//! and #agents, ten pages each in turn, shown or not, for a screenful that never came: 14,000
//! lines and 3 MB on each connection, a round trip a page (2 Dec 2026, from 0.55 s to every
//! page on a Mac in Sweden, to over 10 s where the person saw it). Now only the conversation
//! shown pages back, in one large page, and the rest fill as they're shown.
//!
//! `--test_env=ZIRC_HISTORY_LOG=1 --test_arg=--nocapture` prints each line sent and each
//! page as it comes.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use zirc_core::chat::{Chat, Kind, Options};
use zirc_irc::{Client, Config, Credentials, Incoming, Line};
use zirc_test_ergo::Ergo;

const PERSON: &str = "alice";
const MACHINE: &str = "alice-mac";
const PASSWORD: &str = "a-long-enough-password";
const SERVER: &str = "irc.zirc.test";

/// How long each line takes each way between the person and their office's server: a phone
/// on a mobile network, where each round trip costs most.
const DELAY: Duration = Duration::from_millis(50);

/// The most it may take until every conversation's newest page is in, for its row, and the
/// conversation shown has a screenful: 0.44 s on a Mac and 1.4 s on a Linux CI agent, 0.88 s
/// on the Mac before only the one shown paged back. The pages and lines below are what keep
/// it so; the times catch what they can't count.
const FIRST_SCREEN: Duration = Duration::from_millis(2500);

/// The most it may take until all the history asked for on connecting is in: 0.45 s on a
/// Mac and 1.45 s on CI, 1.4 s on the Mac before.
const ALL_HISTORY: Duration = Duration::from_millis(3000);

/// The most pages beyond each conversation's newest it may ask for on connecting: one for
/// the conversation shown and one looking for the machine's live sessions here; 20 before.
const MORE_PAGES: usize = 3;

/// The most lines of history connecting may bring: 6,042 here, 11,083 before.
const LINES: usize = 8000;

/// An office: its channels and how many messages each holds, the people who've written to
/// the person and how many messages each, and the person's machine.
struct Shape {
    channels: Vec<(&'static str, usize)>,
    people: Vec<(String, usize)>,
    /// How many messages the machine's agents sent the person, and how many sessions it
    /// says are live, most of which never wrote to them, so the core looks back for them.
    machine: (usize, usize),
}

impl Shape {
    /// zirc's own: a dozen rooms, a few busy with machines' events, which fold away, a
    /// dozen people and coworkers who've written to the person, and their machine's agents.
    fn zircs() -> Self {
        let mut channels = vec![("#agents", 3000), ("#leases", 2000), ("#ops", 1000)];
        for name in [
            "#general",
            "#decisions",
            "#gotchas",
            "#flakes",
            "#drills",
            "#login",
            "#web",
            "#ios",
        ] {
            channels.push((name, 150));
        }
        let people = (0..12)
            .map(|n| (format!("pal{n}"), if n < 3 { 600 } else { 60 }))
            .collect();
        Self {
            channels,
            people,
            machine: (300, 15),
        }
    }
}

/// Some text a message says, of varied length as people's and agents' are: up to about
/// 1,100 characters, as an agent's longer posts are.
fn text(n: usize) -> String {
    let words = "the landing passed its checks and the office heard about it at once, ";
    format!("message {n}: {}", words.repeat(1 + n % 16))
}

/// What the busy rooms hold: machines' events, with an agent's post now and then, as zirc's
/// own #leases is all events and its #agents one post in 25.
fn busy(channel: &str, n: usize) -> zirc_proto::Message {
    let event = if channel == "#agents" && n.is_multiple_of(25) {
        zirc_proto::Event::Text { body: text(n) }
    } else {
        zirc_proto::Event::Custom {
            kind: "x-zirc/lease".to_owned(),
            data: serde_json::json!({ "lease": "build", "n": n }),
            text: text(n),
        }
    };
    zirc_proto::Message::new(format!("cc-{:06}", 100 + n % 20), event)
}

/// A port on 127.0.0.1 that passes a connection on to `port`, each way `delay` later.
async fn delayed(port: u16, delay: Duration) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let here = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((client, _)) = listener.accept().await {
            let server = tokio::net::TcpStream::connect(("127.0.0.1", port))
                .await
                .unwrap();
            let (client_read, client_write) = client.into_split();
            let (server_read, server_write) = server.into_split();
            tokio::spawn(pass(client_read, server_write, delay));
            tokio::spawn(pass(server_read, client_write, delay));
        }
    });
    here
}

/// What `from` reads, written to `to` `delay` after it was read, in order.
async fn pass(
    mut from: tokio::net::tcp::OwnedReadHalf,
    mut to: tokio::net::tcp::OwnedWriteHalf,
    delay: Duration,
) {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let (send, mut chunks) = tokio::sync::mpsc::unbounded_channel::<(Instant, Vec<u8>)>();
    tokio::spawn(async move {
        while let Some((due, chunk)) = chunks.recv().await {
            tokio::time::sleep_until(due.into()).await;
            if to.write_all(&chunk).await.is_err() {
                return;
            }
        }
    });
    let mut buffer = vec![0; 64 * 1024];
    while let Ok(read) = from.read(&mut buffer).await {
        if read == 0
            || send
                .send((Instant::now() + delay, buffer[..read].to_vec()))
                .is_err()
        {
            return;
        }
    }
}

async fn connect(port: u16, nick: &str, account: bool) -> (Client, Incoming) {
    let mut config = Config::new("127.0.0.1", port, nick);
    config.tls = false;
    if account {
        config.sasl = Some(Credentials {
            account: nick.to_owned(),
            password: PASSWORD.to_owned(),
        });
    }
    config.caps.extend(
        zirc_core::connection::APP_CAPS
            .iter()
            .map(|&cap| cap.to_owned()),
    );
    zirc_irc::connect(&config).await.unwrap()
}

/// Waits for everything sent on `client` so far to have been taken in, by an `ISON`'s
/// answer: the server answers in order, and zirc-irc keeps `PONG`s to itself.
async fn flushed(client: &Client, incoming: &mut Incoming) {
    client.send(Line::new("ISON", ["nobody"])).unwrap();
    while let Some(line) = incoming.recv().await {
        if line.command == "303" {
            return;
        }
    }
    panic!("the connection ended before what was sent was taken in");
}

/// Makes the connection the server's operator, whom fakelag doesn't hold back.
async fn oper(client: &Client, incoming: &mut Incoming) {
    let (name, password) = zirc_test_ergo::OPER;
    client.send(Line::new("OPER", [name, password])).unwrap();
    while let Some(line) = incoming.recv().await {
        match line.command.as_str() {
            "381" => return,
            "491" | "464" => panic!("OPER refused: {line:?}"),
            _ => {}
        }
    }
}

/// Seeds the office's accounts and history. Returns the person's machine, connected as
/// zircd keeps it, so the person's apps know it's theirs.
async fn seed(port: u16, shape: &Shape) -> (Client, Incoming) {
    let (op, mut op_in) = connect(port, "seeder", false).await;
    oper(&op, &mut op_in).await;
    let accounts = [PERSON, MACHINE]
        .into_iter()
        .chain(shape.people.iter().map(|(nick, _)| nick.as_str()));
    let mut asks: Vec<(&str, String)> = accounts
        .map(|nick| ("NickServ", format!("SAREGISTER {nick} {PASSWORD}")))
        .collect();
    asks.extend([
        // The person's machine, named as the sidecar names it.
        ("HostServ", format!("SET {MACHINE} machine/{PERSON}")),
        // Always-on, as the sidecar keeps people's accounts: the server keeps their
        // channels, and puts each app back in them as it connects.
        ("NickServ", format!("SASET {PERSON} ALWAYS-ON on")),
    ]);
    for (service, ask) in asks {
        op.send(Line::new("PRIVMSG", [service, ask.as_str()]))
            .unwrap();
    }
    flushed(&op, &mut op_in).await;

    let (person, mut person_in) = connect(port, PERSON, true).await;
    let channels: Vec<&str> = shape.channels.iter().map(|(channel, _)| *channel).collect();
    person
        .send(Line::new("JOIN", [channels.join(",")]))
        .unwrap();
    flushed(&person, &mut person_in).await;
    person.send(Line::new("QUIT", ["joined"])).unwrap();

    for &(channel, count) in &shape.channels {
        op.send(Line::new("JOIN", [channel])).unwrap();
        for n in 0..count {
            if count > 500 {
                zirc_core::send::send_message(&op, channel, &busy(channel, n)).unwrap();
            } else {
                op.send(Line::new("PRIVMSG", [channel, &text(n)])).unwrap();
            }
        }
        flushed(&op, &mut op_in).await;
    }
    op.send(Line::new("QUIT", ["seeded"])).unwrap();
    for (nick, count) in &shape.people {
        let (them, mut them_in) = connect(port, nick, true).await;
        oper(&them, &mut them_in).await;
        for n in 0..*count {
            them.send(Line::new("PRIVMSG", [PERSON, &text(n)])).unwrap();
        }
        flushed(&them, &mut them_in).await;
        them.send(Line::new("QUIT", ["seeded"])).unwrap();
    }

    // The machine's agents' messages to the person: five sessions wrote to them.
    let (mac, mut mac_in) = connect(port, MACHINE, true).await;
    oper(&mac, &mut mac_in).await;
    mac.send(Line::new("JOIN", ["#agents"])).unwrap();
    for n in 0..shape.machine.0 {
        let message = zirc_proto::Message::new(
            format!("cc-{:06}", n % 5),
            zirc_proto::Event::Text { body: text(n) },
        );
        zirc_core::send::send_message(&mac, PERSON, &message).unwrap();
    }
    flushed(&mac, &mut mac_in).await;
    (mac, mac_in)
}

/// What connecting brought, and when, from registration.
#[derive(Debug, Default)]
struct Connected {
    /// When each conversation's newest page of history was in, for its row.
    rows: BTreeMap<String, Duration>,
    /// When the conversation shown had a screenful, or all it has.
    shown: Option<Duration>,
    /// When the last page of history was in.
    all: Duration,
    /// The pages beyond each conversation's newest asked for.
    more_pages: usize,
    /// The lines of history that came, and their bytes.
    lines: usize,
    bytes: usize,
}

impl Connected {
    /// When every row had its newest page and the conversation shown a screenful.
    fn first_screen(&self) -> Duration {
        let rows = self.rows.values().max().copied().unwrap_or_default();
        rows.max(self.shown.unwrap_or(Duration::MAX))
    }
}

fn describe(line: &Line) -> String {
    let mut words = vec![line.command.clone()];
    words.extend(
        line.params
            .iter()
            .take(4)
            .map(|param| param.chars().take(60).collect::<String>()),
    );
    words.join(" ")
}

/// The person connects with the chat core, as every app does, a phone's distance away.
async fn connecting(port: u16, sessions: usize, log: bool) -> Connected {
    let port = delayed(port, DELAY).await;
    let (client, mut incoming) = connect(port, PERSON, true).await;
    let start = Instant::now();
    let mut chat = Chat::new(PERSON, SERVER, Vec::new(), Options::default());
    // Which of the machine's sessions are live, as zirc.dev's standing gives every app at
    // once.
    let list = zirc_proto::session::Live {
        sessions: (0..sessions).map(|n| format!("cc-{n:06}")).collect(),
        ..zirc_proto::session::Live::default()
    };
    chat.learn_sessions(&zirc_proto::working::standing(
        &BTreeMap::from([(MACHINE.to_owned(), list)]),
        &BTreeMap::new(),
        &BTreeSet::new(),
        u64::try_from(chrono::Utc::now().timestamp()).unwrap(),
    ));
    let mut connected = Connected::default();
    let send = |lines: Vec<Line>, connected: &mut Connected| {
        for line in lines {
            if log {
                eprintln!("{:>6} > {}", start.elapsed().as_millis(), describe(&line));
            }
            if line.command == "CHATHISTORY" && line.params.first().is_some_and(|p| p == "BEFORE") {
                connected.more_pages += 1;
            }
            client.send(line).unwrap();
        }
    };
    send(
        chat.connected(zirc_core::connection::link(&client)),
        &mut connected,
    );
    // Open batches of history: reference → whose.
    let mut open: BTreeMap<String, String> = BTreeMap::new();
    // Once it's quiet this long, everything asked for is in.
    while let Ok(line) = tokio::time::timeout(Duration::from_secs(2), incoming.recv()).await {
        let line = line.expect("the connection ended");
        if line
            .tag("batch")
            .is_some_and(|batch| open.contains_key(batch))
        {
            connected.lines += 1;
            connected.bytes += line.to_string().len();
        }
        if line.command == "BATCH" {
            let reference = line.params.first().map_or("", String::as_str);
            if let Some(reference) = reference.strip_prefix('+')
                && line.params.get(1).is_some_and(|kind| kind == "chathistory")
            {
                open.insert(reference.to_owned(), line.params[2].to_lowercase());
            } else if let Some(reference) = reference.strip_prefix('-')
                && let Some(target) = open.remove(reference)
            {
                let at = start.elapsed();
                if log {
                    eprintln!("{:>6} < a page of {target}", at.as_millis());
                }
                connected.all = at;
                connected.rows.entry(target).or_insert(at);
            }
        }
        let lines = chat.receive(line);
        send(lines, &mut connected);
        let shown = chat.selected();
        if connected.shown.is_none()
            && shown.kind != Kind::Server
            && !shown.entries.is_empty()
            && !chat.history_coming(&shown.name)
        {
            connected.shown = Some(start.elapsed());
        }
    }
    connected
}

#[test]
fn connecting_shows_a_busy_offices_history_quickly() {
    let overrides: Vec<(&str, &str)> = zirc_test_ergo::HISTORY
        .iter()
        .copied()
        // As long a line as a paid office's, for agents' longer posts.
        .chain([("ERGO__SERVER__MAX_LINE_LEN", "4096")])
        .collect();
    let Some(ergo) = Ergo::start_with(&overrides) else {
        eprintln!(
            "no Ergo outside Bazel: bazel test //crates/zirc-core:zirc-core_history_speed_test"
        );
        return;
    };
    let shape = Shape::zircs();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let _machine = runtime.block_on(seed(ergo.port(), &shape));
    let log = std::env::var_os("ZIRC_HISTORY_LOG").is_some();
    let connected = runtime.block_on(connecting(ergo.port(), shape.machine.1, log));

    let rooms = shape.channels.len() + shape.people.len() + 1;
    let said = format!(
        "{} rows by {} ms, the one shown by {:?} ms, all by {} ms; {} more pages; {} lines of \
         history, {} KB",
        connected.rows.len(),
        connected
            .rows
            .values()
            .max()
            .copied()
            .unwrap_or_default()
            .as_millis(),
        connected.shown.map(|at| at.as_millis()),
        connected.all.as_millis(),
        connected.more_pages,
        connected.lines,
        connected.bytes / 1024,
    );
    eprintln!("{said}");
    assert_eq!(connected.rows.len(), rooms, "{said}");
    assert!(connected.more_pages <= MORE_PAGES, "{said}");
    assert!(connected.lines <= LINES, "{said}");
    assert!(connected.first_screen() <= FIRST_SCREEN, "{said}");
    assert!(connected.all <= ALL_HISTORY, "{said}");
}
