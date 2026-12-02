//! The words an office's server says as the apps do: zirc.dev's pages that write as a
//! person (zirc-proto's `conversation`) and its lists of machines. Every other word the
//! apps show is zirc-chat's.

/// The composer's button that sends, and a notification's that sends a reply.
pub const SEND: &str = "Send";

/// The person's own page and its tab, and the row that stands for them. A preview's
/// speaker is zirc-chat's `Preview`'s own.
pub const YOU_PAGE: &str = "You";

/// What the composer says while empty, in the conversation shown as `short`: `Message #api`,
/// and with several organisations the one it goes to, `Message #api in Zirc`, so nothing is
/// said in the wrong one.
#[must_use]
pub fn composer_placeholder(short: &str, org: Option<&str>) -> String {
    match org {
        Some(org) => format!("Message {short} in {org}"),
        None => format!("Message {short}"),
    }
}

/// What zirc-chat's `Chat::owner_name` calls us, the person the app is for: `your agent`.
pub const YOU: &str = "you";

/// Whose something is, from its owner's name (zirc-chat's `Chat::owner_name`): `your` for us, else
/// `Ada's`. Every `… agent` and `… agents` says it this way.
#[must_use]
pub fn possessive(owner: &str) -> String {
    if owner == YOU {
        "your".to_owned()
    } else {
        zirc_proto::possessive(owner)
    }
}

/// Whose session it is and its tool, as people read it after its name, the one place it's
/// composed: `mattias's Claude Code`, `your Codex`, `Ada's session`. The apps (zirc-chat) and
/// a tenant's server, for zirc.dev's Desks card, both say it so.
#[must_use]
pub fn whose_tool(owner: &str, tool: Option<&str>) -> String {
    format!("{} {}", possessive(owner), zirc_proto::tool_said(tool))
}

/// A machine as people read it after its owner, the one place it's composed: `Henrik's mbp`,
/// `your mbp`. `owner` is the owner's nick, `name` how they show (zirc-chat's `Chat::owner_name`), and
/// `machine` the machine's nick, whose `<owner>-` the owner's name already says.
#[must_use]
pub fn machine_words(owner: &str, name: &str, machine: &str) -> String {
    let short = machine
        .strip_prefix(owner)
        .and_then(|rest| rest.strip_prefix('-'))
        .filter(|rest| !rest.is_empty())
        .unwrap_or(machine);
    format!("{} {short}", possessive(name))
}

#[cfg(test)]
mod whose_tool_tests {
    use super::*;

    /// Whose session and its tool, the one way the apps and zirc.dev's Desks card say it.
    #[test]
    fn whose_session_and_its_tool_read_as_a_name() {
        assert_eq!(
            whose_tool("Henrik", Some("Claude Code")),
            "Henrik's Claude Code"
        );
        assert_eq!(whose_tool(YOU, Some("Codex")), "your Codex");
        assert_eq!(
            zirc_proto::capitalised(&whose_tool("Ada", None)),
            "Ada's session"
        );
    }
}
