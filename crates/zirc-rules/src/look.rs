//! The colour a nick, a session or a coworker is drawn on, the same in every app and on
//! zirc.dev, whose pages an office's server tells it.

use zirc_proto::roles::Look;

/// A nick's hue in whole degrees, from 0 up to 359, the same every time for the same nick,
/// so each person's colour is the same in every app. Every app's colour for a nick or an
/// agent session is this one.
#[must_use]
pub fn nick_degrees(nick: &str) -> u16 {
    let hash = nick.bytes().fold(2_166_136_261_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16_777_619)
    });
    u16::try_from(hash % 360).unwrap_or_default()
}

/// The colour, a hue in degrees, the coworker named `role` is drawn on everywhere, in every
/// app as on zirc.dev: what was `picked`, else its name's ([`nick_degrees`]).
#[must_use]
pub fn coworker_hue(role: &str, picked: &Look) -> u16 {
    picked.hue.unwrap_or_else(|| nick_degrees(role))
}
