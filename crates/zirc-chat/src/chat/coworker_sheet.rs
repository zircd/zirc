//! A profile card as every app opens it on a tap on a name or a face, and a coworker's, which
//! says the coworker's own lines, never an IRC account's (the profile sheet, the user's choice
//! of 3 Dec 2026, look A): its job after its name, where its desk stands, what it last did,
//! Message and Open desk, its role's brief, and the rooms it's in and when it joined. No raw
//! nick, no account or idle line, and no Report or Block: a coworker of your own office is
//! removed on its page.

use chrono::{DateTime, FixedOffset, NaiveDateTime, Utc};

use super::{Card, Chat, fold};

/// Beside Message on a coworker's profile card, what opens its page.
pub const OPEN_DESK: &str = "Open desk";

impl Chat {
    /// What the card shown for `nick` says at `now`, `wall` saying a moment on the app's
    /// clock and `offset` its zone: a person's or a machine's as [`super::Profile::card`]
    /// says it, a coworker's in the coworker's own lines.
    #[must_use]
    pub fn card(
        &self,
        nick: &str,
        now: DateTime<Utc>,
        wall: impl Fn(DateTime<Utc>) -> NaiveDateTime,
        offset: FixedOffset,
    ) -> Card {
        let card = self.profile(nick).card(now, wall);
        if self.coworker_nicks().contains(&fold(nick)) {
            self.coworker_sheet(nick, card, offset, now)
        } else {
            card
        }
    }

    /// `card`, coworker `nick`'s, in the coworker's own lines.
    fn coworker_sheet(
        &self,
        nick: &str,
        mut card: Card,
        offset: FixedOffset,
        now: DateTime<Utc>,
    ) -> Card {
        let waiting = self.waiting_asked(offset);
        let badge = self.coworker_card(nick, &waiting, &|name| self.wakes_shown(name), offset, now);
        let rooms = &self.profile(nick).channels;
        let about: Vec<String> = [
            (!rooms.is_empty()).then(|| format!("In {}", rooms.join(", "))),
            self.hired_day(nick, offset, now)
                .map(|day| zirc_proto::coworkers::joined(&day)),
        ]
        .into_iter()
        .flatten()
        .collect();
        card.title = badge.name;
        card.job = self.coworker_page(nick, offset).and_then(|page| page.job);
        card.handle = None;
        card.standing = String::new();
        card.agent = None;
        card.desk = self.desk_stands(nick);
        // What it last did or asked: none where its row says only how its desk stands, `At
        // desk, idle`, which the desk line says already.
        let only_state = matches!(
            badge.desk,
            super::DeskState::Idle | super::DeskState::Empty | super::DeskState::Paused
        );
        card.last = (!only_state && !badge.row.words.is_empty()).then(|| badge.row.line.clone());
        card.open_desk = Some(OPEN_DESK.to_owned());
        card.brief = self.role_brief(nick);
        card.brief_heading = card.brief.as_ref().map(|_| super::office::JOB.to_owned());
        // Its one dot, on its picture, is its desk's, as its row and its header show it.
        card.presence = badge.row.presence.presence();
        card.away = card.presence == super::Presence::Away;
        card.about = if about.is_empty() {
            Vec::new()
        } else {
            vec![about.join(" · ")]
        };
        card.work = Vec::new();
        card.safety = false;
        card
    }
}
