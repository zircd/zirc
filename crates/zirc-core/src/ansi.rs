//! Colour for what a person reads at a terminal, from the `zirc` CLI and zircd's lines in its
//! tab alike: the terminal's own sixteen colours, so each follows its theme, light or dark.
//! Restrained: a colour says one thing wherever it shows (below), and the rest of a line
//! stays the terminal's own. Only where a terminal reads it and `NO_COLOR` isn't set
//! ([`wanted`]): piped, as scripts and sessions read it, every byte is what it was.

use std::io::IsTerminal as _;
use std::sync::atomic::{AtomicU8, Ordering};

/// What a style is for, each said once here and read everywhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// What to find on a line: a heading, a session's name, the lease a line is of.
    Strong,
    /// What's there to be read past: ids, times, paths, hints under a line.
    Quiet,
    /// Who: a session, a person, a machine. Bold, as what's strong: no colour of its own, so
    /// code's cyan reads as code alone, and the terminal's blue, dim on a dark ground, isn't
    /// needed.
    Who,
    /// Where: a room.
    Room,
    /// Something to type or a name in the code: what was in backticks.
    Code,
    /// A link.
    Link,
    /// Fine: connected, landed, passed, free.
    Good,
    /// Worth a look: connecting, waiting, queued.
    Warn,
    /// Wrong: failed, broken, an error.
    Bad,
}

impl Style {
    /// Its SGR parameters.
    const fn code(self) -> &'static str {
        match self {
            // Who said a line is what to find on it.
            Self::Strong | Self::Who => "1",
            Self::Quiet => "2",
            Self::Room => "35",
            Self::Code => "36",
            Self::Link => "4",
            Self::Good => "32",
            // Bold, as plain yellow is faint on a light ground.
            Self::Warn => "1;33",
            Self::Bad => "1;31",
        }
    }
}

/// `text` in `style`.
#[must_use]
pub fn styled(style: Style, text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    format!("\x1b[{}m{text}\x1b[0m", style.code())
}

/// `--color`'s choice, for this process: unset, always or never.
static CHOICE: AtomicU8 = AtomicU8::new(AUTO);
const AUTO: u8 = 0;
const ALWAYS: u8 = 1;
const NEVER: u8 = 2;

/// When to colour, as `--color` says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum When {
    /// Where a terminal reads it and nothing asked for none.
    #[default]
    Auto,
    /// Whatever reads it, as for `less -R`.
    Always,
    /// Never, as `NO_COLOR` says too.
    Never,
}

/// Says when this process colours, as `--color` asked.
pub fn choose(when: When) {
    let choice = match when {
        When::Auto => AUTO,
        When::Always => ALWAYS,
        When::Never => NEVER,
    };
    CHOICE.store(choice, Ordering::Relaxed);
}

/// Whether to colour what goes to standard output: a terminal reads it, and nothing asked for
/// none (`NO_COLOR`, `TERM=dumb`), unless `--color` said otherwise.
#[must_use]
pub fn wanted() -> bool {
    decide(std::io::stdout().is_terminal())
}

/// Whether to colour what goes to standard error, as [`wanted`] for standard output.
#[must_use]
pub fn wanted_on_stderr() -> bool {
    decide(std::io::stderr().is_terminal())
}

fn decide(terminal: bool) -> bool {
    match CHOICE.load(Ordering::Relaxed) {
        ALWAYS => true,
        NEVER => false,
        _ => {
            terminal
                && std::env::var_os("NO_COLOR").is_none_or(|it| it.is_empty())
                && std::env::var_os("TERM").is_none_or(|term| term != "dumb")
        }
    }
}

/// `text` without its styles, as a person reads it: for measuring, and for tests.
#[must_use]
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Words that say how something went, and their style.
const OUTCOMES: [(&str, Style); 16] = [
    ("failed", Style::Bad),
    ("failing", Style::Bad),
    ("broken", Style::Bad),
    ("refused", Style::Bad),
    ("error", Style::Bad),
    ("conflicts", Style::Bad),
    ("✗", Style::Bad),
    ("landed", Style::Good),
    ("passed", Style::Good),
    ("deployed", Style::Good),
    ("merged", Style::Good),
    ("fixed", Style::Good),
    ("✓", Style::Good),
    ("waiting", Style::Warn),
    ("stale", Style::Warn),
    ("queued", Style::Warn),
];

/// What ends a word that isn't the word's.
const TRAILING: [char; 5] = [',', ':', '.', ')', ';'];

/// Any line zirc writes, at a terminal: a hint under a line quiet, JSON as it is, and
/// otherwise each part in its style ([`words`]), after its indent, a time, a room and who
/// said it.
#[must_use]
pub fn line(text: &str) -> String {
    let body = text.trim_start();
    let indent = &text[..text.len() - body.len()];
    // JSON, as --json writes it: for a program, colour or not.
    if body.starts_with('{') || body.starts_with('[') {
        return text.to_owned();
    }
    // A hint under a line, `↳ hint (<layer>): …`: there to read once, past the line itself.
    if let Some(hint) = body.strip_prefix('↳') {
        return format!(
            "{indent}{}{}",
            styled(Style::Code, "↳"),
            styled(Style::Quiet, hint)
        );
    }
    // Something to type, alone on its line.
    if is_example(indent, body) {
        return format!("{indent}{}", styled(Style::Code, body));
    }
    let mut rest = body;
    let mut out = String::from(indent);
    // What a line opens with to say it went well.
    if let Some(lead) = WENT_WELL.iter().find(|lead| rest.starts_with(**lead)) {
        out.push_str(&styled(Style::Good, lead));
        rest = &rest[lead.len()..];
    }
    // `HH:MM ` first, as catchup and search start a line, or an RFC 3339 moment, as wakes.
    if let Some((time, after)) = rest.split_once(' ')
        && (is_time(time) || is_moment(time))
    {
        out.push_str(&styled(Style::Quiet, time));
        out.push(' ');
        rest = after;
    }
    // `#room ` next, as watch starts one.
    if rest.starts_with('#')
        && let Some((room, after)) = rest.split_once(' ')
        && is_room(room)
    {
        out.push_str(&styled(Style::Room, room));
        out.push(' ');
        rest = after;
    }
    // Then who said it, `<machine>/<session>: `, as messages start.
    if let Some((who, after)) = rest.split_once(": ")
        && is_who(who)
    {
        out.push_str(&styled(Style::Who, who));
        out.push_str(": ");
        rest = after;
    }
    out.push_str(&words(rest));
    out
}

/// What a line opens with when a step a person waited on went well, as signing in does.
const WENT_WELL: [&str; 2] = [
    zirc_proto::onboarding::LOGGED_IN,
    zirc_proto::onboarding::ZIRCD_RUNNING,
];

/// Whether `body`, after `indent`, is a zirc command alone on its line, there to be typed:
/// two spaces in, `zirc …` or zirc by its path, and no gap before words about it.
#[must_use]
pub fn is_example(indent: &str, body: &str) -> bool {
    let program = body.split(' ').next().unwrap_or_default();
    indent.len() == 2
        && body.contains(' ')
        && !body.contains("  ")
        && (program == "zirc" || program.ends_with("/zirc"))
}

/// `HH:MM`.
fn is_time(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 5
        && bytes[2] == b':'
        && [0, 1, 3, 4].iter().all(|at| bytes[*at].is_ascii_digit())
}

/// `2026-12-05T00:20:14.012Z`, an RFC 3339 moment, as a state or a wake says when.
#[must_use]
pub fn is_moment(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() >= 20
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[10] == b'T'
        && bytes[..4].iter().all(u8::is_ascii_digit)
}

/// `#room`: letters, digits, `-` and `_`, not a number alone (`#42`).
fn is_room(text: &str) -> bool {
    text.strip_prefix('#').is_some_and(|name| {
        !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            && !name.chars().all(|c| c.is_ascii_digit())
    })
}

/// A sender as zirc writes one: `<machine>/<session>`, with one slash, and nothing a path,
/// a sentence or a word alone has.
fn is_who(text: &str) -> bool {
    text.len() <= 48
        && text.matches('/').count() == 1
        && !text.starts_with('/')
        && !text.ends_with('/')
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '/'))
}

/// The rest of a line: what was in backticks as code (without them), `[id …]` quiet, rooms
/// and links in their colour, and words that say how something went in theirs.
#[must_use]
pub fn words(text: &str) -> String {
    spans(text, true)
}

/// As [`words`], but for words that say how something went, which stay plain: for an error,
/// whose line already opens in red.
#[must_use]
pub fn told(text: &str) -> String {
    spans(text, false)
}

fn spans(text: &str, outcomes: bool) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while !rest.is_empty() {
        // Backticks: code, shown without them.
        if let Some(after) = rest.strip_prefix('`')
            && let Some(end) = after.find('`')
            && end > 0
        {
            out.push_str(&styled(Style::Code, &after[..end]));
            rest = &after[end + 1..];
            continue;
        }
        // Markdown's bold, as a desk's brief has it: strong, shown without its asterisks.
        if let Some(after) = rest.strip_prefix("**")
            && let Some(end) = after.find("**")
            && is_bold(&out, &after[..end], &after[end + 2..])
        {
            out.push_str(&styled(Style::Strong, &after[..end]));
            rest = &after[end + 2..];
            continue;
        }
        // An id, `[id 24tcghvr]` or `[q0f28a75]`.
        if rest.starts_with('[')
            && let Some(end) = rest.find(']')
            && is_id(&rest[1..end])
        {
            out.push_str(&styled(Style::Quiet, &rest[..=end]));
            rest = &rest[end + 1..];
            continue;
        }
        let at_word = out.is_empty()
            || out
                .chars()
                .last()
                .is_some_and(|c| c.is_whitespace() || matches!(c, '(' | ',' | ':'));
        if at_word {
            let token = rest.split(char::is_whitespace).next().unwrap_or_default();
            let word = token.trim_end_matches(TRAILING);
            let style = if word.starts_with("https://") || word.starts_with("http://") {
                Some(Style::Link)
            } else if is_room(word) {
                Some(Style::Room)
            } else if outcomes {
                OUTCOMES
                    .iter()
                    .find(|(said, _)| *said == word)
                    .map(|(_, style)| *style)
            } else {
                None
            };
            if let Some(style) = style {
                out.push_str(&styled(style, word));
                rest = &rest[word.len()..];
                continue;
            }
        }
        let mut chars = rest.chars();
        if let Some(c) = chars.next() {
            out.push(c);
        }
        rest = chars.as_str();
    }
    out
}

/// Whether `inner`, between two `**`, is Markdown's bold and not what lies between two globs
/// (`src/**/*.rs, web/**`): it opens a word after `before`, starts and ends on a letter or
/// digit, and a word ends after it.
fn is_bold(before: &str, inner: &str, after: &str) -> bool {
    let edge = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    before
        .chars()
        .last()
        .is_none_or(|c| c.is_whitespace() || c == '(')
        && edge(inner.chars().next())
        && edge(inner.chars().last())
        && after
            .chars()
            .next()
            .is_none_or(|c| c.is_whitespace() || TRAILING.contains(&c))
}

/// What's between an id's brackets: `id ` and a short code, or a code alone of 8 letters and
/// digits, as zirc's message and question ids are.
fn is_id(text: &str) -> bool {
    let code = text.strip_prefix("id ").unwrap_or(text);
    (text.starts_with("id ") || code.len() == 8)
        && (4..=16).contains(&code.len())
        && code.chars().all(|c| c.is_ascii_alphanumeric())
        && code.chars().any(|c| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_and_strips() {
        let text = format!("a {} c", styled(Style::Bad, "b"));
        assert_eq!(text, "a \x1b[1;31mb\x1b[0m c");
        assert_eq!(plain(&text), "a b c");
        assert_eq!(styled(Style::Good, ""), "");
    }

    #[test]
    fn color_always_and_never_win_over_the_terminal() {
        choose(When::Always);
        assert!(decide(false));
        choose(When::Never);
        assert!(!decide(true));
        choose(When::Auto);
        assert!(!decide(false));
    }

    /// What a person reads is the same words, without backticks: colour says the rest.
    #[test]
    fn says_the_same_words_but_backticks() {
        for text in [
            "  02:25 zirc-ci/ci: cc-wend7q: build 14796 failed: run `bazel test //a:b` [id 9pr5d386]",
            "#agents m3-mac/cc-b6376b: about to change oss/crates/zirc (see https://zirc.dev/builds/1).",
            "  ↳ hint (default): Nothing to do now",
            "{\"type\":\"post\",\"failed\":true}",
            "answer from m3-mac/cc-cdxrev [q0f28a75]: elsewhere, landed",
            "2026-12-05T00:20:14.012Z #monorepo master/publish is broken: b188d27",
        ] {
            assert_eq!(plain(&line(text)), text.replace('`', ""), "{text}");
        }
    }

    #[test]
    fn paints_what_to_find_at_a_glance() {
        assert_eq!(
            line("  02:25 zirc-ci/ci: build 7 failed [id 9pr5d386]"),
            "  \x1b[2m02:25\x1b[0m \x1b[1mzirc-ci/ci\x1b[0m: build 7 \x1b[1;31mfailed\x1b[0m \
             \x1b[2m[id 9pr5d386]\x1b[0m"
        );
        assert_eq!(
            line("#agents m3-mac/cc-1: run `zirc land`, see https://x.dev/b."),
            "\x1b[35m#agents\x1b[0m \x1b[1mm3-mac/cc-1\x1b[0m: run \x1b[36mzirc land\x1b[0m, \
             see \x1b[4mhttps://x.dev/b\x1b[0m."
        );
        assert_eq!(
            line("  ↳ hint (default): carry on"),
            "  \x1b[36m↳\x1b[0m\x1b[2m hint (default): carry on\x1b[0m"
        );
        assert_eq!(
            line("2026-12-05T03:38:13.000Z #agents zirc-ci/ci: landed"),
            "\x1b[2m2026-12-05T03:38:13.000Z\x1b[0m \x1b[35m#agents\x1b[0m \x1b[1mzirc-ci/ci\x1b[0m: \
             \x1b[32mlanded\x1b[0m"
        );
        // JSON stays as it is, a path isn't a sender, and a word inside another isn't one.
        assert_eq!(line("{\"failed\":1}"), "{\"failed\":1}");
        assert_eq!(line("oss/crates/zirc: 3 files"), "oss/crates/zirc: 3 files");
        assert_eq!(line("issue #42 landed"), "issue #42 \x1b[32mlanded\x1b[0m");
        assert_eq!(line("unfailed errors"), "unfailed errors");
    }

    #[test]
    fn an_error_says_it_went_wrong_once() {
        // Its words about how it went stay plain; what to type and a link keep their colour.
        let said = told("tcp connect error: Connection refused, run `zirc status`");
        assert_eq!(
            said,
            format!(
                "tcp connect error: Connection refused, run {}",
                styled(Style::Code, "zirc status")
            )
        );
        assert_ne!(words("connect error"), "connect error");
    }
}
