//! A report to a job ([`zirc_proto::job_report`]), said in `#ops`, as a wake in the
//! conversation of the coworker that takes it: what its incident cards are made of. zircd
//! said each wake there itself until 3 Dec 2026, when wake lines went (the user's choice:
//! "Build cards from the reports"); the wake is made here, from the report, as the office's
//! server makes the one it sends the coworker's session ([`Woke::reported`]).

use zirc_proto::Message;
use zirc_proto::job_report::JobReport;
use zirc_proto::woke::Woke;

use super::Chat;
use super::conversation::{Entry, EntryKind, Kind};

/// What starts the id of a wake made here from a report, before the report's own id.
pub const FROM_REPORT: &str = "report:";

/// The id of the wake made here from the report whose line's id is `id`.
#[must_use]
pub fn made_id(id: &str) -> String {
    format!("{FROM_REPORT}{id}")
}

/// Whether `entry` is a wake made here from a report ([`Chat::report_to_coworker`]).
#[must_use]
pub fn made_here(entry: &Entry) -> bool {
    entry
        .id
        .as_deref()
        .is_some_and(|id| id.starts_with(FROM_REPORT))
}

impl Chat {
    /// `entry`, said in a room: when it's a report to a job one of the office's coworkers
    /// takes, that coworker's conversation is told of it, as a wake its session had.
    pub(super) fn report_to_coworker(&mut self, entry: &Entry) {
        let EntryKind::Zirc(message) = &entry.kind else {
            return;
        };
        let Some(report) = JobReport::of(&message.event) else {
            return;
        };
        let Some(nick) = self.taker_of(&report.role, report.repository.as_deref()) else {
            return;
        };
        // Nobody at the desk: nobody woke. The office's server wakes its holder once for each
        // thing reported in its kind's time ([`zirc_proto::job_report::Subject::wakes_once_for`]):
        // the same thing again within it woke no one.
        let Some(holder) = self.role_seat(&nick).and_then(|seat| seat.holder) else {
            return;
        };
        let id = report.id();
        let at = |entry: &Entry| u64::try_from(entry.time.timestamp()).unwrap_or(0);
        let made = entry.id.as_deref().map(made_id);
        // The last wake made here for it before this one, unless its coworker said it's done
        // with it since, which its waker forgets the last wake for.
        let last = self
            .conversation(&nick)
            .into_iter()
            .flat_map(|own| own.entries.iter())
            .filter(|earlier| {
                made_here(earlier)
                    && earlier.id != made
                    && earlier.time <= entry.time
                    && super::woke_of(earlier)
                        .and_then(|woke| woke.report)
                        .is_some_and(|reported| reported.id == id)
            })
            .map(|earlier| earlier.time)
            .max();
        let done_since = last.is_some_and(|last| {
            self.conversations
                .iter()
                .flat_map(|c| &c.entries)
                .any(|said| {
                    said.time > last
                        && said.time <= entry.time
                        && super::woke::outcome_of(said)
                            .is_some_and(|(outcome, _)| outcome.done && outcome.about == id)
                })
        });
        let last = last
            .filter(|_| !done_since)
            .map(|last| u64::try_from(last.timestamp()).unwrap_or(0));
        if !report.kind.wakes_again(last, at(entry)) {
            return;
        }
        let session = holder.session.session;
        let wake = Entry {
            id: made,
            from: nick.clone(),
            mention: false,
            reply_to: None,
            kind: EntryKind::Zirc(Message::new(&session, Woke::reported(&report).event())),
            ..entry.clone()
        };
        let at = self.ensure(&nick, Kind::Query);
        self.add(at, wake);
    }

    /// Tells each coworker's conversation of every report heard in a room so far: once the
    /// office's coworkers are known, which may be after what the rooms' history said.
    pub(super) fn reports_to_coworkers(&mut self) {
        let reports: Vec<Entry> = self
            .conversations
            .iter()
            .filter(|conversation| conversation.kind == Kind::Channel)
            .flat_map(|conversation| &conversation.entries)
            .filter(|entry| {
                matches!(&entry.kind, EntryKind::Zirc(message) if JobReport::of(&message.event).is_some())
            })
            .cloned()
            .collect();
        for report in &reports {
            self.report_to_coworker(report);
        }
    }
}
