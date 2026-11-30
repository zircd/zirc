//! What Zirc's apps and an office's server decide the same way, said once: the nicks and
//! channels zirc makes and when text names someone ([`names`]), what a `PRIVMSG`'s body is
//! ([`body`]), how much a conversation notifies ([`notify`]) and what reaches a phone
//! ([`push`]) and a person's Activity ([`aimed`]), the `TAGMSG` that asks machines what they're working on ([`ask`]), the
//! colour a nick is drawn on ([`look`]) and the few words both say ([`words`]).
//!
//! The apps read it through zirc-chat, which gives each item under the name it has there
//! (`zirc_chat::names`, `zirc_chat::chat::NotifySettings`, …); an office's server
//! (zirc-sidecar) reads it here, so it doesn't depend on the chat the apps show. No I/O.

pub mod aimed;
pub mod ask;
pub mod body;
pub mod look;
pub mod names;
pub mod notify;
pub mod push;
pub mod words;
