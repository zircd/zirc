//! Durable report work: delivery is not completion. Kept with the desk, not the session.
use super::{Brain, Coworkers, Holder, Out, Pending, Say, Woke, wake_out};
use serde::{Deserialize, Serialize};
use zirc_proto::incident::WorkStatus;

/// One report occurrence and the desk/session responsible for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub pending: Pending,
    pub status: WorkStatus,
    pub desk: Option<String>,
    pub holder: Option<Holder>,
    pub said: Option<String>,
}

impl Item {
    pub fn told(&self) -> String {
        let mut text = format!("{} · {}", self.status.label(), self.pending.waiting.text);
        if let Some(said) = &self.said {
            text.push_str(" · last update: ");
            text.push_str(said);
        }
        text
    }
}

impl Brain {
    /// Retains a report before attempting delivery, including when every desk is empty.
    pub(super) fn keep_work(&mut self, pending: Pending) {
        let Some(report) = &pending.waiting.woke.report else {
            return;
        };
        let id = report.id.clone();
        self.kept
            .pending
            .retain(|p| p.waiting.woke.report.as_ref().is_none_or(|r| r.id != id));
        match self.kept.work.get_mut(&id) {
            Some(item) => {
                item.pending = pending;
                item.status = WorkStatus::Open;
            }
            None => {
                self.kept.work.insert(
                    id,
                    Item {
                        pending,
                        status: WorkStatus::Open,
                        desk: None,
                        holder: None,
                        said: None,
                    },
                );
            }
        }
        self.changed = true;
    }

    pub(super) fn work_delivered(&mut self, name: &str, holder: &Holder, woke: &Woke) {
        if let Some(report) = &woke.report
            && let Some(item) = self.kept.work.get_mut(&report.id)
        {
            item.desk = Some(name.to_owned());
            item.holder = Some(holder.clone());
            self.changed = true;
        }
    }

    /// Leaving a desk hands unfinished work back, without closing it.
    pub(super) fn release_work(&mut self, name: &str) {
        for item in self
            .kept
            .work
            .values_mut()
            .filter(|i| i.desk.as_deref() == Some(name))
        {
            if item.status != WorkStatus::Done {
                item.status = WorkStatus::Open;
                item.holder = None;
            }
        }
    }

    /// A new holder gets unfinished work once; a periodic seat check never nags them.
    pub(super) fn resume_work(&mut self, now: u64) -> Vec<Out> {
        let mut outs = Vec::new();
        let work = self.kept.work.clone();
        for item in work.values().filter(|i| i.status != WorkStatus::Done) {
            let desks = item
                .desk
                .as_ref()
                .map_or_else(|| self.desks_of(&item.pending), |desk| vec![desk.clone()]);
            let Some((name, holder)) = self.taker(&desks, item.pending.repository.as_deref(), now)
            else {
                continue;
            };
            if item.holder.as_ref().is_some_and(|old| {
                old.machine == holder.machine && old.session.session == holder.session.session
            }) {
                continue;
            }
            let mut woke = item.pending.waiting.woke.clone();
            woke.role = Some(name.clone());
            if let Some(report) = woke.report.as_mut() {
                report.status = Some(item.status);
            }
            self.work_delivered(&name, &holder, &woke);
            outs.push(wake_out(&name, &holder, woke, &item.told(), now / 1000));
        }
        outs
    }

    /// Completion cancels undelivered wakes as well as the durable item.
    pub(super) fn finish_work(&mut self, id: &str) {
        if let Some(item) = self.kept.work.get_mut(id) {
            item.status = WorkStatus::Done;
            self.changed = true;
        }
        self.kept
            .pending
            .retain(|p| p.waiting.woke.report.as_ref().is_none_or(|r| r.id != id));
        for waiting in self.kept.waiting.values_mut() {
            waiting.retain(|w| w.woke.report.as_ref().is_none_or(|r| r.id != id));
        }
    }

    /// Called only after authenticating the desk's current holder.
    pub(super) fn progress_work(&mut self, role: &str, say: &Say, text: &str) {
        let Some(about) = &say.about else { return };
        let Some(item) = self.kept.work.get_mut(about) else {
            return;
        };
        if item.desk.as_deref() != Some(role) {
            return;
        }
        item.status = say.status.unwrap_or(if say.done {
            WorkStatus::Done
        } else {
            WorkStatus::Working
        });
        item.said = Some(zirc_proto::clip_line(
            text,
            zirc_proto::incident::OUTCOME_MAX,
        ));
        // Open is an explicit handoff. Keep its delivery acknowledgement until the seat
        // changes, so handing it back does not immediately wake the same session again.
        if item.status == WorkStatus::Done {
            self.finish_work(about);
        }
        self.changed = true;
    }
}

impl Coworkers {
    /// Durable work for the job's page: unfinished items never age out of recent history.
    #[must_use]
    pub fn work_for(&self, job: &str) -> Vec<zirc_proto::job_report::RecentWake> {
        self.with(|brain| {
            let work = brain
                .kept
                .work
                .iter()
                .filter_map(|(id, item)| {
                    let report = &item.pending.waiting.woke.report.as_ref()?.report;
                    if report.role != job || item.status == WorkStatus::Done {
                        return None;
                    }
                    Some(zirc_proto::job_report::RecentWake {
                        status: Some(item.status.label().to_owned()),
                        id: id.clone(),
                        report: report.clone(),
                        words: format!("{} · {}", item.status.label(), report.words()),
                        coworker: item.desk.clone().unwrap_or_else(|| report.role.clone()),
                        at: item.pending.waiting.at,
                        said: item.said.clone(),
                        done: false,
                    })
                })
                .collect();
            (work, Vec::new())
        })
    }
}
