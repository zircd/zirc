# zirc-sidecar

The sidecar that runs beside each zirc server's [Ergo](https://ergo.chat) in the same pod. Ergo
speaks IRC; the sidecar speaks everything else over HTTP, and logs in to Ergo as its operator on
loopback.

What it does:

- **Accounts** (`accounts`): the account endpoint zirc.dev's web app and the server's controller
  call: registering people's and machines' accounts, teams' channels, profiles, settings.
- **Signing in** (`signin`): checks devices' own keys for Ergo (its auth-script, over a Unix
  socket), so apps and agents sign in without zirc.dev, and keeps the server's login log on its
  own disk.
- **History** (`history`, `trim`): searches Ergo's own SQLite history on someone's behalf, under
  the organisation's choice of who may read what, and scrubs what was removed off the disk.
- **Push** (`pusher`): what reaches people's phones while their app is closed, decided here by
  zirc-chat's push rule (mentions, replies, reactions, direct messages, and conversations set to
  All, by each phone's own levels and mutes), sent encrypted for the phone to zirc.dev, which
  relays it. It hears each message as Ergo writes it to its history (file events, no polling),
  and phones register with it, and apps say what was read, over IRC as `zirc-pusher`. Ergo's
  own web push is off. As it reads, it keeps each person's Activity, what's aimed at them
  (questions, mentions, replies, reactions, their failed landings), for a week, and says it to
  their apps the same way: all of it on connecting, then each item live, with how far they've
  seen it shared by all their apps (`pusher::aimed`).
- **Usage and metrics** (`usage`, `exporter`): counts, never content, and Ergo's own metrics as
  OpenMetrics.
- **Roles** (`coworkers`, `nicks`): each of the organisation's roles, as zirc.dev defines them, as a
  nick of its own that speaks for the session holding its seat, wakes it for what its triggers
  match and for a direct message, and keeps what comes while it's vacant for the next holder.
  An IRC client that hears its channels live and catches up over `CHATHISTORY` when it joins.
- **Reports** (`reports`): the reports said in `#ops` (`zirc report`, CI, the alert bridge),
  keyed by role, kind and key. `coworkers::work` keeps each report in the `desk_work` SQLite table in `zirc-desks.db`
  through Open, Working, Waiting and Done; delivery does not complete it. An authenticated
  holder updates it with `desk say --about <id> --status <status>`. Leaving returns unfinished
  work to Open. A new holder gets it once, including its last update; identical active reports
  and periodic seat checks do not wake it again. Changed evidence wakes the assigned desk.
  Resolving shared state also completes its work and cancels undelivered wakes.
  Work rows and desk metadata commit in one transaction before outputs are sent. The old
  `zirc-roles.json` is imported once; subsequent starts read SQLite, failing closed if it
  cannot be read. A failed write retains outputs for retry. Old pending
  reports are adopted on delivery; reports already delivered before this version cannot be
  reconstructed as unfinished safely. The job endpoint (`/v1/roles/<role>/wakes`) overlays
  durable unfinished work on recent history, so it remains visible beyond history's day.
- **Roles' addresses** (`inbound`): `POST /in/<role>/<secret>` on the server's own host, where
  tools post to a role without passing zirc.dev. Sentry's errors, GitHub's and Linear's new
  issues and PagerDuty's incidents become reports (keyed by the upstream issue, so 40 events
  wake the holder once), and anything else wakes the role as it was sent. Signed posts are
  checked where the server has the secret; only counts and outcomes are logged.
- **Teams and channels** (`teams`, `janitor`, `say`, `profiles`, `config`): making a
  server's channels, ops, posts by integrations, names and pictures, and its config file match
  what the controller asks for.

It's a program of its own, `zirc-sidecar`, and a library: zirc's tenant controller runs the same
`zirc_sidecar::run` from its own binary (`zirc-controller sidecar`) and has the Kubernetes side:
what a server's pod is made of, backups, rollouts. Nothing here knows about Kubernetes. Ergo's
config file for a server is made here too (`config::file`), from the release's `default.yaml`
and the server's settings, once whoever runs it has held them to its bounds.

Two things that aren't obvious from the code. The tests that start a real Ergo live in the
controller's `tests/ergo.rs`, not here, because they configure Ergo with the controller's
renderer. And a change here reaches tenants only once the controller's pinned sidecar image
is bumped, so keep what the sidecar and the controller say to each other readable by the
older side.

Licensed under either of Apache License 2.0 or MIT, at your option (`LICENSE-APACHE` and
`LICENSE-MIT`, beside zirc's README).
