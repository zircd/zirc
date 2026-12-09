//! Bounded notification metadata, never received message bodies or rendered watch lines.
use zirc_core::ipc::{Heard, Why};
use zirc_proto::{Event, ci, woke};

#[derive(Default)]
pub(crate) struct Summary {
    first: Option<String>,
    more: usize,
    seen: std::collections::BTreeSet<String>,
}

impl Summary {
    pub(crate) fn add(&mut self, reason: Option<String>) {
        if let Some(reason) = reason {
            if !self.seen.insert(reason.clone()) {
                return;
            }
            if self.first.is_none() {
                self.first = Some(reason);
            } else {
                self.more += 1;
                if self
                    .first
                    .as_deref()
                    .is_some_and(|first| first.starts_with("Message from "))
                    && !reason.starts_with("Message from ")
                {
                    self.first = Some(reason);
                }
            }
        }
    }

    pub(crate) fn text(&self) -> String {
        let first = self.first.as_deref().unwrap_or("Update");
        if self.more == 0 {
            first.to_owned()
        } else {
            format!("{first} (+{} more)", self.more)
        }
    }
}

fn sender(kind: &str, from: &str) -> String {
    // JSON quoting preserves attribution without letting a name add lines.
    let name: String = from.chars().filter(|c| !c.is_control()).take(48).collect();
    format!("{kind} from {}", serde_json::json!(name))
}

fn report_reason(desk: Option<&str>, reported: &woke::Reported) -> String {
    let report = &reported.report;
    let quote = |value: &str| {
        let value: String = value.chars().filter(|c| !c.is_control()).take(80).collect();
        serde_json::json!(value).to_string()
    };
    let action = match reported.status.unwrap_or_default() {
        zirc_proto::incident::WorkStatus::Open => "take up the work",
        zirc_proto::incident::WorkStatus::Working => "continue the work",
        zirc_proto::incident::WorkStatus::Waiting => "review what is waiting",
        zirc_proto::incident::WorkStatus::Done => "record completion",
    };
    let build = report
        .build
        .as_deref()
        .and_then(|b| b.parse::<u64>().ok())
        .map_or_else(String::new, |b| format!(" · build {b}"));
    format!(
        "{} · {} {}{build} · {action}",
        quote(desk.unwrap_or(&report.role)),
        report.kind.phrase(),
        quote(&report.key)
    )
}

pub(crate) fn reason(heard: &Heard) -> Option<String> {
    if crate::watch::why(heard) == Some(Why::DefaultMoved) {
        return None;
    }
    Some(match heard {
        Heard::Direct(direct) => {
            if let Some(wake) = &direct.woke {
                if let Some(reported) = &wake.report {
                    return Some(report_reason(wake.role.as_deref(), reported));
                }
                match wake.what {
                    woke::What::Build => "Build update".into(),
                    woke::What::State => "Repository state changed".into(),
                    woke::What::Overlap | woke::What::Conflict => {
                        "Work overlaps another session".into()
                    }
                    _ if wake.by == woke::By::Ci => "CI update".into(),
                    _ => wake.from.as_deref().map_or_else(
                        || "Desk wake".into(),
                        |from| {
                            let kind = match wake.what {
                                woke::What::Wrote
                                | woke::What::Mentioned
                                | woke::What::Replied
                                | woke::What::Posted => "Message",
                                woke::What::Asked => "Question",
                                woke::What::Answered => "Answer",
                                woke::What::Noted => "Note",
                                woke::What::Reacted => "Reaction",
                                _ => "Update",
                            };
                            sender(kind, from)
                        },
                    ),
                }
            } else {
                let kind = if direct.query.is_some() {
                    "Question"
                } else if direct.answer.is_some() {
                    "Answer"
                } else if direct.note {
                    "Note"
                } else {
                    "Message"
                };
                sender(kind, direct.from_session.as_deref().unwrap_or(&direct.from))
            }
        }
        Heard::Overlap(_) | Heard::LocalOverlap(_) => "Work overlaps another session".into(),
        Heard::Answered(_) => "Your request was answered".into(),
        Heard::Reaction(reaction) => sender("Reaction", &reaction.from),
        Heard::Message(delivery) => match &delivery.message.event {
            Event::Custom { kind, data, .. }
                if ci::only_cis(kind) && ci::speaks_for_ci(delivery.account.as_deref()) =>
            {
                let build = data.get("build").and_then(|v| {
                    v.as_str()
                        .and_then(|s| s.parse::<u64>().ok())
                        .or_else(|| v.as_u64())
                });
                let state = data.get("state").and_then(|v| v.as_str()).filter(|s| {
                    matches!(
                        *s,
                        "queued"
                            | "running"
                            | "passed"
                            | "failed"
                            | "landed"
                            | "conflicts"
                            | "deployed"
                    )
                });
                match (build, state) {
                    (Some(build), Some(state)) => format!("Build {build} {state}"),
                    _ => "CI update".into(),
                }
            }
            Event::Custom { kind, .. } if kind == zirc_core::leases::LEASE_KIND => {
                "Lease update".into()
            }
            _ => sender("Message", &delivery.from),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use zirc_core::ipc::Direct;

    #[test]
    fn messages_name_the_sender_without_copying_the_body() {
        let heard = Heard::Direct(Direct {
            from: "mattias".into(),
            text: "private message body".into(),
            ..Direct::default()
        });
        assert_eq!(reason(&heard).unwrap(), "Message from \"mattias\"");
    }

    #[test]
    fn ci_summary_uses_authenticated_structured_fields() {
        let mut delivery = crate::lines::tests::delivery(Event::Custom {
            kind: ci::LANDING_KIND.into(),
            data: serde_json::json!({"build": "42", "state": "failed"}),
            text: "arbitrary received body".into(),
        });
        delivery.account = Some("zirc-ci".into());
        assert_eq!(
            reason(&Heard::Message(delivery.clone())).unwrap(),
            "Build 42 failed"
        );
        delivery.account = None;
        assert!(
            reason(&Heard::Message(delivery))
                .unwrap()
                .starts_with("Message from ")
        );
    }

    #[test]
    fn names_are_quoted_bounded_and_single_line() {
        assert_eq!(sender("Message", "a\n\"b"), "Message from \"a\\\"b\"");
        assert!(sender("Message", &"x".repeat(1000)).len() < 70);
    }

    #[test]
    fn meanwhile_is_not_a_wake_reason() {
        let heard = Heard::Direct(Direct {
            why: Some(Why::DefaultMoved),
            ..Direct::default()
        });
        let mut summary = Summary::default();
        summary.add(reason(&heard));
        summary.add(Some("Lease update".into()));
        summary.add(Some("Message from Mattias".into()));
        assert_eq!(summary.text(), "Lease update (+1 more)");
    }
}

#[cfg(test)]
mod work_tests {
    use super::*;

    #[test]
    fn report_wakes_name_the_desk_item_build_and_next_action() {
        let mut report = zirc_proto::job_report::JobReport::new(
            "fixer",
            zirc_proto::job_report::Subject::Flaky,
            "//controller:ergo_test",
        );
        report.build = Some("16146".into());
        report.summary = "untrusted report body".into();
        let mut woke = woke::Woke::reported(&report);
        woke.role = Some("fixer".into());
        let text = reason(&Heard::Direct(zirc_core::ipc::Direct {
            woke: Some(woke),
            ..Default::default()
        }))
        .unwrap();
        assert!(text.contains("\"fixer\" · flaky test \"//controller:ergo_test\" · build 16146"));
        assert!(text.ends_with("take up the work"));
        assert!(!text.contains("untrusted report body"));
    }

    #[test]
    fn a_report_is_not_hidden_by_a_generic_message_and_duplicates_count_once() {
        let mut summary = Summary::default();
        summary.add(Some("Message from \"m3-mac\"".into()));
        summary.add(Some("Build 42 passed".into()));
        summary.add(Some("Build 42 passed".into()));
        assert_eq!(summary.text(), "Build 42 passed (+1 more)");
    }
}
