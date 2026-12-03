//! The characters a coworker or a session is drawn as: zirc-cast's cast, whole (it lives
//! there so that the renderer, zirc-characters, needn't depend on all of zirc-proto), and what
//! a picture is beside the agents' bots, which are zirc-proto's ([`crate::AGENT_AVATARS`]).

pub use zirc_cast::*;

/// Whether `id` is a picture a coworker or a role may be drawn with: one of [`CHARACTERS`],
/// or one of [`crate::AGENT_AVATARS`]' bots, as they were before the characters.
#[must_use]
pub fn is_picture(id: &str) -> bool {
    CHARACTERS.iter().any(|(character, ..)| *character == id)
        || crate::AGENT_AVATARS.iter().any(|(bot, _)| *bot == id)
}

/// `id` as a picture a line may say its agent session goes by ([`crate::Message::avatar`]),
/// whatever its case: one of [`crate::AGENT_AVATARS`]' bots or a picture from before them
/// ([`crate::agent_avatar`]), or one of [`CHARACTERS`], for a coworker's; `None` for neither.
#[must_use]
pub fn session_picture(id: &str) -> Option<&'static str> {
    crate::agent_avatar(id).or_else(|| character(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_character_has_its_own_colour_from_the_picker() {
        let mut hues: Vec<u16> = CHARACTERS.iter().map(|(_, hue, _)| *hue).collect();
        for hue in &hues {
            assert!(
                crate::roles::HUES.iter().any(|(offered, _)| offered == hue),
                "{hue}"
            );
        }
        hues.truncate(12);
        hues.sort_unstable();
        hues.dedup();
        assert_eq!(hues.len(), 12, "the first twelve each their own");
    }

    #[test]
    fn a_picture_is_a_character_or_a_bot() {
        assert!(is_picture("char-12") && is_picture("fixer"));
        assert_eq!(session_picture("Char-03"), Some("char-03"));
        assert_eq!(session_picture("rocket"), Some("rocket"));
        assert_eq!(session_picture("unicorn"), None);
        assert!(!is_picture("CHAR-12") && !is_picture("unicorn"));
    }

    #[test]
    fn no_character_is_an_agents_bot() {
        for (id, ..) in CHARACTERS {
            assert!(crate::agent_avatar(id).is_none(), "{id}");
        }
    }
}
