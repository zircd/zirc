//! Lines from the IRC server: messages, joins, tags and the rest, as they arrive.

use zirc_core::ipc::Response;
use zirc_irc::Line;
use zirc_proto::Event;

use super::{Daemon, heard, names_us_as_op, now, vouch};

impl Daemon {
    /// A line from the server. A working set sent as a TAGMSG, out of history, is read as
    /// the PRIVMSG it stands for: heard once by its id, our own echo told apart, overlaps
    /// checked. One in a plain PRIVMSG, the form before 0.1.24 that history still holds,
    /// is left out.
    pub(super) fn receive(&mut self, line: &Line) {
        // The newest message heard in a channel, which what's missed after it is asked from.
        if matches!(line.command.as_str(), "PRIVMSG" | "TAGMSG")
            && let Some(channel) = line.params.first().filter(|target| target.starts_with('#'))
        {
            self.heard_in(channel, line);
        }
        if self.ops.is_some() && matches!(line.command.as_str(), "PRIVMSG" | "REDACT") {
            let delivery = line.params.first().and_then(|channel| heard(channel, line));
            let delivery = delivery.map(|(mut delivery, _)| {
                vouch(&mut delivery, self.zirc_dev);
                delivery
            });
            self.ops_heard(line, delivery.as_ref());
        }
        // Machines' lists of their live sessions are for apps and for whether a state's
        // owner is still on it ([`live::Elsewhere`]): no watch needs them.
        if let Some(live) = line
            .tag(zirc_proto::EVENT_TAG)
            .and_then(|payload| zirc_proto::from_payload(payload).ok())
            .and_then(|message| zirc_proto::session::Live::of(&message.event))
        {
            if let Some(machine) = line
                .source
                .as_deref()
                .and_then(|source| source.split('!').next())
            {
                self.elsewhere.said(machine, &live.sessions);
            }
            return;
        }
        match zirc_core::presence::as_privmsg(line) {
            Some(privmsg) => self.received(&privmsg),
            None if zirc_core::presence::old_working(line) => {}
            None => self.received(line),
        }
    }

    /// This machine is out of `channel`, and so, for `#agents`, out of every repository's
    /// scope.
    fn left_channel(&mut self, channel: &str) {
        self.joined.remove(channel);
        if channel == zirc_proto::AGENTS_CHANNEL {
            for scope in self.scopes() {
                self.joined.remove(&scope);
            }
        }
    }

    /// `nick` is out of `channel`, and so, for `#agents`, out of every repository's scope.
    fn someone_left(&mut self, channel: &str, nick: &str) {
        self.presence.left(channel, nick);
        if channel == zirc_proto::AGENTS_CHANNEL {
            for scope in self.scopes() {
                self.presence.left(&scope, nick);
            }
        }
    }

    /// A direct message to this machine: the owner's `resume`, a query or its answer, or the
    /// owner's line for the agents, told to the watchers.
    pub(super) fn heard_direct(&mut self, line: &Line, from: &str, body: &str) {
        // The newest heard from `from`, which what's missed after it is asked from.
        self.heard_directly(from, line);
        let account = line.tag("account");
        let sender = zirc_core::agents::Sender::of(account, line.source.as_deref());
        if self.resume_on_owners_word(account, from, body) {
            return;
        }
        // What came to a role a session here holds, from the role's own nick.
        if let Ok(Some(message)) = zirc_proto::decode(body)
            && let Some(direct) = self.role_woke(account, from, &message)
        {
            self.tell_direct(direct);
            return;
        }
        match self
            .queried_or_answered(sender, from, body)
            .map(Ok)
            .or_else(|| self.direct(sender, from, body))
        {
            Some(Ok(mut direct)) => {
                self.remember_direct(&mut direct, line);
                let ended = self.note_pause(&direct);
                self.tell_direct(direct);
                for (session, held) in ended {
                    self.tell_held(&session, held);
                }
            }
            // The owner named a session that isn't here: say so, rather than drop it, as a
            // notice for plain IRC clients that carries a receipt naming the message, so
            // zirc's apps say it under the message and show no notice of its own.
            Some(Err((session, notice))) => {
                if let Some(client) = &self.client {
                    let mut said = Line::new("NOTICE", [from, notice.as_str()]);
                    if let Some(id) = line.tag("msgid") {
                        let receipt = zirc_proto::receipt::Receipt {
                            state: zirc_proto::receipt::State::Undelivered,
                            session,
                            sender: None,
                        };
                        said.tags = vec![
                            (zirc_proto::receipt::TAG.to_owned(), Some(receipt.value())),
                            ("+draft/reply".to_owned(), Some(id.to_owned())),
                        ];
                    }
                    let _ = client.send(said);
                }
            }
            None => {}
        }
    }

    /// Whose machine `from`, who sent `line`, is, as its host says: a CHGHOST's new one, or
    /// the line's own. This machine's own host says whose it is, on zirc.dev's servers.
    fn heard_host(&mut self, line: &Line, from: &str) {
        let host = if line.command == "CHGHOST" {
            line.params
                .get(1)
                .and_then(|host| zirc_proto::names::owner_from_host(host))
        } else {
            zirc_core::agents::host_owner(line.source.as_deref())
        };
        match host {
            Some(owner) => {
                self.machines
                    .insert(from.to_ascii_lowercase(), owner.to_owned());
            }
            None => {
                self.machines.remove(&from.to_ascii_lowercase());
            }
        }
        // This machine's own host says whose it is, on zirc.dev's servers: its owner, then,
        // as when they change their handle, which renames none of their machines.
        if self.zirc_dev
            && let Some(owner) = host
            && self
                .client
                .as_ref()
                .is_some_and(|client| client.nick().eq_ignore_ascii_case(from))
            && !self
                .owner
                .as_deref()
                .is_some_and(|o| o.eq_ignore_ascii_case(owner))
        {
            tracing::info!(owner, "this machine's host names its owner");
            self.owner = Some(owner.to_owned());
        }
    }

    pub(super) fn received(&mut self, line: &Line) {
        let from = line
            .source
            .as_deref()
            .and_then(|source| source.split('!').next())
            .unwrap_or_default();
        match line.tag("account") {
            Some(account) if !account.is_empty() && account != "*" => {
                self.accounts
                    .insert(from.to_ascii_lowercase(), account.to_owned());
            }
            _ => {
                self.accounts.remove(&from.to_ascii_lowercase());
            }
        }
        self.heard_host(line, from);
        if self.client.is_none() {
            return;
        }
        let Some(client) = &self.client else { return };
        let ours = from == client.nick();
        let me = client.nick().to_owned();
        let param = |i: usize| line.params.get(i).map(String::as_str);
        // Messages and reactions can come again, as the server sends one twice, or history
        // replays one heard live: one already heard isn't news again.
        if matches!(line.command.as_str(), "PRIVMSG" | "TAGMSG")
            && let Some(id) = line.tag("msgid")
            && !self.heard.first_time(id)
        {
            return;
        }
        match (line.command.as_str(), param(0), param(1)) {
            ("JOIN", Some(channel), _) => self.someone_joined(channel, from, ours),
            ("PART", Some(channel), _) if ours => self.left_channel(channel),
            ("PART", Some(channel), _) => self.someone_left(channel, from),
            ("KICK", Some(channel), Some(nick)) if nick == me => self.left_channel(channel),
            ("KICK", Some(channel), Some(nick)) => self.someone_left(channel, nick),
            // Why the server didn't let us join a channel: tried again in a while, but for one
            // its operators purged, which can't come back (Ergo's 403, "This channel was purged
            // by the server operators…"): a topic it was is forgotten.
            ("403" | "405" | "471" | "473" | "474" | "475" | "477" | "489", _, Some(channel)) => {
                let why = line.params.last().map_or("", String::as_str);
                tracing::warn!("couldn't join {channel}: {why}");
                if purged(why) && self.topics.remove(channel).is_some() {
                    tracing::info!("forgot the topic {channel}: the server purged it");
                    self.save_topics();
                }
            }
            // Joining a channel nobody's in makes us its maker, and Ergo gives a maker ops. A
            // machine shouldn't have them: the organisation's owners get them instead.
            ("353", _, _) if names_us_as_op(&line.params, &me) => {
                if let Some(channel) = param(2) {
                    let _ = client.send(Line::new("MODE", [channel, "-o", me.as_str()]));
                }
            }
            ("QUIT", _, _) => self.presence.quit(from),
            ("NICK", Some(new), _) if !ours => self.presence.renamed(from, new),
            ("PRIVMSG", Some(target), Some(body)) if target == me && !ours => {
                self.heard_direct(line, from, body);
            }
            // This machine's own posts were told and kept as they were sent: one coming back,
            // as history replayed or from another client of its account, isn't another
            // machine's work, nor news.
            ("PRIVMSG", Some(channel), Some(body)) if channel.starts_with('#') && ours => {
                self.echoed(channel, from, body, line);
            }
            // And its own direct messages, such as a session's answer to its person.
            ("PRIVMSG", Some(to), Some(body)) if ours && to != me => {
                self.direct_echoed(to, from, body, line);
            }
            // An app joined, or attached to an account that's in the channel: say again what
            // we're working on, as for someone joining.
            ("TAGMSG", Some(channel), _) if !ours && zirc_core::presence::asks(line) => {
                self.someone_joined(channel, from, false);
            }
            ("TAGMSG", Some(_), _) if !ours && self.heard_receipt(from, line) => {}
            ("TAGMSG", Some(target), _) if !ours => self.reacted(target, from, line),
            ("PRIVMSG", Some(channel), Some(_)) if channel.starts_with('#') => {
                let Some((mut delivery, zirc)) = heard(channel, line) else {
                    return;
                };
                // #leases is the machines' bookkeeping: what it says is taken in, and no
                // session's watch is told it.
                if channel.eq_ignore_ascii_case(zirc_proto::LEASES_CHANNEL) {
                    self.lease_heard(channel, from, &delivery.message.event);
                    return;
                }
                vouch(&mut delivery, self.zirc_dev);
                self.remember(&delivery);
                if !zirc {
                    self.tell_watchers(&Response::Delivery(delivery));
                    return;
                }
                // A line in `#agents` counts as its repository's.
                let channel = delivery.scope();
                let default = self.default_branch(&channel);
                self.presence
                    .apply(&channel, from, &delivery.message, now(), default.as_deref());
                if matches!(delivery.message.event, Event::Working { .. }) {
                    self.check_overlaps(&channel);
                } else if zirc_proto::lines::Lines::of(&delivery.message.event).is_some() {
                    self.predict_remote(&channel);
                }
                let push = delivery.message.event.clone();
                let by = delivery.message.session.clone();
                self.tell_watchers(&Response::Delivery(delivery));
                self.check_push(&channel, (from, &by), &push);
            }
            _ => {}
        }
    }
}

/// Whether the server refused a join, saying why, because its operators purged the channel.
fn purged(why: &str) -> bool {
    why.to_ascii_lowercase().contains("purged")
}

#[cfg(test)]
mod tests {
    use super::purged;

    #[test]
    fn a_channel_the_operators_purged_is_told_from_one_not_let_in_for_now() {
        // Ergo 2.19.1's 403 for a purged channel (irc/errors.go, errChannelPurged).
        assert!(purged(
            "This channel was purged by the server operators and cannot be used"
        ));
        assert!(!purged("Cannot join channel (+i)"));
        assert!(!purged("No such channel"));
    }
}
