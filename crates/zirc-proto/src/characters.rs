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
        assert!(!is_picture("CHAR-12") && !is_picture("unicorn"));
    }

    #[test]
    fn no_character_is_an_agents_bot() {
        for (id, ..) in CHARACTERS {
            assert!(crate::agent_avatar(id).is_none(), "{id}");
        }
    }
}
