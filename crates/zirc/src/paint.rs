//! Colour for what a person reads at a terminal, in the palette `zirc_core::ansi` says once.
//! Only when the output is a terminal and nothing asked for none ([`wanted`]): piped, as
//! scripts and sessions read it, every byte is what it was. The commands write as before;
//! what they wrote is painted a line at a time on its way out ([`Lines`]), so no command
//! knows about colour.
//!
//! Every command's lines get `zirc_core::ansi::line`: rooms, who said a line, ids and times,
//! what was in backticks, links, and words that say how something went. `zirc who`,
//! `status`, `sessions`, `lease`, `state` and `desks` lay theirs out as lists, and have rules
//! of their own on top.

use std::io::Write;

use zirc_core::ansi::{Style, line, styled, words};

/// Whether to paint what goes to standard output.
#[must_use]
pub fn wanted() -> bool {
    zirc_core::ansi::wanted()
}

/// `text` in bold where a terminal reads it, as it is otherwise.
pub(crate) fn strong(text: &str) -> String {
    if wanted() {
        styled(Style::Strong, text)
    } else {
        text.to_owned()
    }
}

/// A line of `zirc who`: a room, a machine under it in bold, a heading quiet, and who an entry
/// is of in cyan, its paths quiet. A room nobody changes anything in says so plainly.
pub(crate) fn who(text: &str) -> String {
    let indent = text.len() - text.trim_start().len();
    match indent {
        0 if text.starts_with('#') => styled(Style::Room, text),
        2 if text.ends_with(':') => styled(Style::Quiet, text),
        2 if text.trim_start() == crate::sessions::NOBODY => text.to_owned(),
        2 => styled(Style::Strong, text),
        4 => {
            let (space, entry) = text.split_at(indent);
            match entry.split_once(": ") {
                Some((whose, what)) => format!(
                    "{space}{}: {}",
                    styled(Style::Who, whose),
                    styled(Style::Quiet, what)
                ),
                None => format!("{space}{}", words(entry)),
            }
        }
        _ => line(text),
    }
}

/// A line of `zirc setup-guide --next`, what the installer ends on: each thing to do next,
/// two spaces in, as something to type or say.
pub(crate) fn next_steps(text: &str) -> String {
    match text.strip_prefix("  ") {
        Some(what) if !what.starts_with(' ') => format!("  {}", styled(Style::Code, what)),
        _ => line(text),
    }
}

/// A line of `zirc status`: connected in green, what needs a look in yellow, and each line's
/// field quiet.
pub(crate) fn status(text: &str) -> String {
    // With several organisations, each line starts with its organisation's name.
    let said = text.split_once(": ").map_or(text, |(_, said)| said);
    if said.starts_with("connected to") {
        text.replacen("connected", &styled(Style::Good, "connected"), 1)
    } else if said.starts_with("connecting to")
        || said.starts_with("not connecting to")
        || text.starts_with("zircd was busy")
        || text.starts_with("wakes paused")
    {
        styled(Style::Warn, text)
    } else if let Some(state) = text.strip_prefix("state: ") {
        format!("{} {}", styled(Style::Quiet, "state:"), state_line(state))
    } else if let Some((field, value)) = text.split_once(' ')
        && matches!(field, "nick" | "rooms" | "zircd" | "watching")
    {
        format!("{} {}", styled(Style::Quiet, field), words(value))
    } else {
        line(text)
    }
}

/// A line of `zirc sessions`: a session in bold, and a landing that failed in red.
pub(crate) fn sessions(text: &str) -> String {
    if text.starts_with(' ') {
        if text.contains(" failed") {
            styled(Style::Bad, text)
        } else {
            line(text)
        }
    } else {
        match text.split_once(' ') {
            Some((session, rest)) => format!("{} {}", styled(Style::Strong, session), words(rest)),
            None => styled(Style::Strong, text),
        }
    }
}

/// A line of `zirc lease`: the lease in bold, and `free` in green.
pub(crate) fn lease(text: &str) -> String {
    match text.split_once(": ") {
        Some((name, "free")) => format!(
            "{}: {}",
            styled(Style::Strong, name),
            styled(Style::Good, "free")
        ),
        Some((name, rest)) if !name.contains(' ') => {
            format!("{}: {}", styled(Style::Strong, name), words(rest))
        }
        _ => line(text),
    }
}

/// A line of `zirc state`: its time, an RFC 3339 one, quiet, and the rest as [`line`].
pub(crate) fn state(text: &str) -> String {
    if text.starts_with(' ') {
        line(text)
    } else {
        state_line(text)
    }
}

fn state_line(text: &str) -> String {
    match text.split_once(' ') {
        Some((at, rest)) if zirc_core::ansi::is_moment(at) => {
            format!("{} {}", styled(Style::Quiet, at), line(rest))
        }
        _ => line(text),
    }
}

/// A line of `zirc desks`: a desk's name in bold, its fields' names quiet.
pub(crate) fn desks(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    if !text.starts_with(' ') {
        return styled(Style::Strong, text);
    }
    let body = text.trim_start();
    let indent = &text[..text.len() - body.len()];
    match body.split_once(": ") {
        Some((field, rest))
            if indent.len() == 2 && (!field.contains(' ') || field == "wakes on") =>
        {
            format!("{indent}{}: {}", styled(Style::Quiet, field), words(rest))
        }
        _ => line(text),
    }
}

/// A line of zirc's help: a heading of its own (`Start:`, `Examples:`) in bold, and a command
/// it lists, `  <name>  <what it does>`, in cyan. What clap styled itself is left as it is.
pub(crate) fn help(text: &str) -> String {
    if text.contains('\x1b') || text.is_empty() {
        return text.to_owned();
    }
    let body = text.trim_start();
    let indent = &text[..text.len() - body.len()];
    if indent.is_empty()
        && body.ends_with(':')
        && body.chars().next().is_some_and(char::is_uppercase)
        && body.len() < 40
    {
        return styled(Style::Strong, text);
    }
    if indent.len() == 2
        && let Some((command, about)) = body.split_once("  ")
        && !command.is_empty()
        && command.starts_with(|c: char| c.is_ascii_lowercase())
    {
        let gap = about.len() - about.trim_start().len();
        return format!(
            "{indent}{}  {}{}",
            styled(Style::Code, command),
            &about[..gap],
            about.trim_start()
        );
    }
    // An example alone on its line.
    if zirc_core::ansi::is_example(indent, body) {
        return format!("{indent}{}", styled(Style::Code, body));
    }
    text.to_owned()
}

/// zirc's help, whole, painted a line at a time by [`help`].
#[must_use]
pub fn help_text(text: &str) -> String {
    text.split_inclusive('\n')
        .map(|line| match line.strip_suffix('\n') {
            Some(line) => format!("{}\n", help(line)),
            None => help(line),
        })
        .collect()
}

/// What a command writes, painted a line at a time by `rule` on its way to `out`, when
/// `on`; passed through untouched otherwise.
pub(crate) struct Lines<'a, W: Write> {
    out: &'a mut W,
    rule: fn(&str) -> String,
    on: bool,
    /// The start of a line not ended yet.
    held: Vec<u8>,
}

impl<'a, W: Write> Lines<'a, W> {
    pub(crate) fn new(out: &'a mut W, rule: fn(&str) -> String, on: bool) -> Self {
        Self {
            out,
            rule,
            on,
            held: Vec::new(),
        }
    }
}

impl<W: Write> Write for Lines<'_, W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if !self.on {
            return self.out.write(buf);
        }
        self.held.extend_from_slice(buf);
        while let Some(end) = self.held.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = self.held.drain(..=end).collect();
            let line = String::from_utf8_lossy(&line[..end]);
            writeln!(self.out, "{}", (self.rule)(&line))?;
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if !self.held.is_empty() {
            let rest = std::mem::take(&mut self.held);
            write!(self.out, "{}", (self.rule)(&String::from_utf8_lossy(&rest)))?;
        }
        self.out.flush()
    }
}

impl<W: Write> Drop for Lines<'_, W> {
    fn drop(&mut self) {
        // What the command's last line left without a newline still goes out.
        let _ = self.flush();
    }
}

/// An error as `zirc` says it on standard error, `<program>: <err>`: at a terminal, the
/// program's name in red, and in what it says only what to type, rooms and links: the name
/// says it went wrong, once, however often the error's own words do.
#[must_use]
pub fn error(program: &str, err: &str) -> String {
    if !zirc_core::ansi::wanted_on_stderr() {
        return format!("{program}: {err}");
    }
    let mut lines = err.lines();
    let mut said = format!(
        "{}: {}",
        styled(Style::Bad, program),
        zirc_core::ansi::told(lines.next().unwrap_or_default())
    );
    for rest in lines {
        said.push('\n');
        said.push_str(&line(rest));
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;
    use zirc_core::ansi::plain;

    #[test]
    fn a_room_nobody_changes_anything_in_says_so_plainly() {
        let empty = format!("  {}", crate::sessions::NOBODY);
        assert_eq!(who(&empty), empty);
        // A machine's name, at the same indent, stays bold.
        assert_ne!(who("  mbp"), "  mbp");
    }

    #[test]
    fn piped_every_byte_is_what_the_command_wrote() {
        let mut out = Vec::new();
        {
            let mut lines = Lines::new(&mut out, who, false);
            write!(lines, "#api\n  about to change:\n    mbp/cc-1: src").unwrap();
        }
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "#api\n  about to change:\n    mbp/cc-1: src"
        );
    }

    #[test]
    fn at_a_terminal_each_line_is_painted_however_it_was_written() {
        let mut out = Vec::new();
        {
            let mut lines = Lines::new(&mut out, who, true);
            // A line written in two halves, and a last one without its newline.
            write!(lines, "#a").unwrap();
            write!(lines, "pi\n  about to change:\n").unwrap();
            write!(lines, "    mbp/cc-1 (login): src: the form").unwrap();
        }
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "\x1b[35m#api\x1b[0m\n\x1b[2m  about to change:\x1b[0m\n    \
             \x1b[1mmbp/cc-1 (login)\x1b[0m: \x1b[2msrc: the form\x1b[0m"
        );
    }

    /// A state's line says the same words.
    #[test]
    fn says_a_states_words() {
        let text = "2026-12-05T00:20:14.012Z #monorepo master/publish is broken: `b188d27`";
        assert_eq!(plain(&state(text)), text.replace('`', ""));
    }

    #[test]
    fn paints_what_to_type_and_what_went_well() {
        assert_eq!(next_steps("  Set up Zirc"), "  \x1b[36mSet up Zirc\x1b[0m");
        assert_eq!(
            next_steps("Or by hand (it signs you in):"),
            "Or by hand (it signs you in):"
        );
        assert_eq!(
            line("  /opt/bin/zirc daemon run"),
            "  \x1b[36m/opt/bin/zirc daemon run\x1b[0m"
        );
        assert_eq!(
            line("Logged in: this machine connects"),
            "\x1b[32mLogged in\x1b[0m: this machine connects"
        );
        assert_eq!(
            line("- **Never** silences a test"),
            "- \x1b[1mNever\x1b[0m silences a test"
        );
        // Two globs aren't bold.
        let globs = "about to change src/**/*.rs, web/**";
        assert_eq!(line(globs), globs);
        // A message, not a room.
        assert_eq!(
            who("not watching any repositories: run `zirc repo add`"),
            "not watching any repositories: run \x1b[36mzirc repo add\x1b[0m"
        );
    }

    #[test]
    fn paints_zircs_help() {
        assert_eq!(help("Start:"), "\x1b[1mStart:\x1b[0m");
        assert_eq!(
            help("  login        Log in"),
            "  \x1b[36mlogin\x1b[0m        Log in"
        );
        assert_eq!(
            help("  zirc daemon run   Run zircd"),
            "  \x1b[36mzirc daemon run\x1b[0m   Run zircd"
        );
        assert_eq!(
            help("  zirc daemon install"),
            "  \x1b[36mzirc daemon install\x1b[0m"
        );
        assert_eq!(help("Ambient awareness"), "Ambient awareness");
        assert_eq!(help("\x1b[1mUsage:\x1b[0m"), "\x1b[1mUsage:\x1b[0m");
    }

    #[test]
    fn paints_status_and_sessions() {
        assert_eq!(
            status("connected to irc.example:6697"),
            "\x1b[32mconnected\x1b[0m to irc.example:6697"
        );
        assert_eq!(
            status("zirc: connecting to irc.example:6697"),
            "\x1b[1;33mzirc: connecting to irc.example:6697\x1b[0m"
        );
        assert_eq!(status("nick mbp"), "\x1b[2mnick\x1b[0m mbp");
        assert_eq!(
            sessions("cc-1 on mbp · 2m ago"),
            "\x1b[1mcc-1\x1b[0m on mbp · 2m ago"
        );
        assert_eq!(
            sessions("  landing: build 7 of login failed: //a:b"),
            "\x1b[1;31m  landing: build 7 of login failed: //a:b\x1b[0m"
        );
    }

    #[test]
    fn paints_leases_states_and_desks() {
        assert_eq!(
            lease("build: free"),
            "\x1b[1mbuild\x1b[0m: \x1b[32mfree\x1b[0m"
        );
        assert_eq!(
            lease("build: cc-1 for 12m more"),
            "\x1b[1mbuild\x1b[0m: cc-1 for 12m more"
        );
        assert_eq!(
            lease("no leases held or waited for"),
            "no leases held or waited for"
        );
        assert_eq!(
            state("2026-12-05T00:20:14.012Z #monorepo master is broken"),
            "\x1b[2m2026-12-05T00:20:14.012Z\x1b[0m \x1b[35m#monorepo\x1b[0m master is \
             \x1b[1;31mbroken\x1b[0m"
        );
        assert_eq!(desks("Fixer"), "\x1b[1mFixer\x1b[0m");
        assert_eq!(
            desks("  wakes on: master is broken"),
            "  \x1b[2mwakes on\x1b[0m: master is \x1b[1;31mbroken\x1b[0m"
        );
    }
}
