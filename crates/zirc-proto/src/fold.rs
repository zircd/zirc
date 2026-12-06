//! What a fold's toggle says, in every app and on every page: a long message in chat, one of
//! Zirc's hints on the Playbook. Declared here so zirc-chat and the pages read one pair. And
//! how few it may hide: never fewer than [`FOLD_AT_LEAST`] of anything, a message's lines, a
//! card's steps or a list's rows; fewer show, with no toggle or row to open them (the user's
//! rule, 5 Dec 2026: "never hide fewer than 4 items").

/// What a shut fold's toggle says where it counts nothing it hides (the Playbook's preview of
/// one of Zirc's hints); chat's counts what it hides instead, `Show 7 more lines`.
pub const SHOW_MORE: &str = "Show more";

/// What an open fold's toggle says to close it, its chevron turned down (the user's choice, 5
/// Dec 2026).
pub const SHOW_LESS: &str = "Show less";

/// A fold hides at least this many, or there's none: all of it shows, with no toggle (the
/// user's rule, 5 Dec 2026: a "Show all" that showed one more line; "never hide fewer than 4
/// items"). A line, a bullet, a step, a file, an update or a row is one each.
pub const FOLD_AT_LEAST: usize = 4;

/// Whether what hides `n`, counted as [`FOLD_AT_LEAST`] counts them, folds.
#[must_use]
pub fn folds(n: usize) -> bool {
    n >= FOLD_AT_LEAST
}

/// How many of `total` show when `shown` would, the rest folding: all of them when the rest
/// would be too few to fold ([`folds`]).
#[must_use]
pub fn shown(shown: usize, total: usize) -> usize {
    if folds(total.saturating_sub(shown)) {
        shown
    } else {
        total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fold_never_hides_fewer_than_four() {
        assert_eq!(shown(5, 5), 5);
        assert_eq!(shown(5, 8), 8);
        assert_eq!(shown(5, 9), 5);
        assert_eq!(shown(0, 3), 3);
        assert_eq!(shown(0, 4), 0);
    }
}
