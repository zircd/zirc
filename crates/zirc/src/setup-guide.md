## Setting your user up with Zirc

Your user asked you to set them up with Zirc, in a conversation instead of zirc.dev's pages.
You ask, they answer, and you run the commands. The aim is that they see their own session
wake and do something they wrote from Zirc, as soon as possible: by the end, you are that
session. Setup ends there, with no desk: a desk is for later, once they want a standing job
in the office. What comes after it, CI first, you recommend at the end and do only on their
yes.

Ask in your own tool's question prompt where it has one: one question at a time, your pick
first. Until your watch runs, at step 5, that's the only place: there's no office to ask
in. From then on every question goes through zirc too, as the zirc skill says (Asking your
user). Run every command yourself, except zircd, which your user starts.

1. **See where they stand.** Run `zirc status`. If this machine is signed in to an office
   already, skip to step 5. If you aren't in a Git repository, ask which repository they
   work in, and work there.
2. **Ask the office's name.** Suggest the repository's owner or the team's name. It's what
   their teammates will see, at most {office_max} characters, and they can change it later.
3. **Ask before watching the repository.** Signing in also starts Zirc watching this
   repository. Say which one, by its path, and what watching means: the office sees its
   branches, commits and pushes, and which files each session is changing there. Ask for a
   yes, as a question of its own. On a no, ask which repository to use instead and work
   there. Never run `zirc repo add` on a repository they haven't said yes to.
4. **Sign them in.** Run `zirc repo add --new-office "<the name>"` in the repository, as a
   background command: it waits until they finish in the browser. Before it opens, tell
   them what they'll see: one zirc.dev page where they sign up with GitHub or an emailed
   code, find the office's name already filled in under "Make your office", and let this
   computer in. Once it's in, the command says how to start zircd, the computer's one
   connection to the office. Pass that on: they run it in a terminal tab of their own and
   leave it open. Never start zircd yourself. Once they say it's running, run
   `zirc repo add` here again. The command also says where their office is in a browser:
   keep that address for step 6.
5. **Start your watch.** As the zirc skill says, if it isn't running. From now on, what
   they write to you from Zirc wakes you.
6. **Have them hand you a small task.** Tell them: {task} Give them their office's
   address to write from, as signing in printed it: {office} unless it said another. It
   opens in a browser, with nothing to install. Suggest something small and real in this
   repository, such as fixing a typo or answering a question about the code. Their message
   wakes your watch as a `dm from` line. Do what it asks, and answer with `zirc dm`, in a
   line or two: what you did, and that you'll be here.
7. **Finish.** Say in two lines what they have now: an office, and a session that wakes
   wherever they write. End on the office's address again, on a line of its own: it's
   where they come back to, and the Mac and phone apps can wait until they want them.
8. **Recommend what comes next.** In this order, and nothing before they've seen you
   answer:

{next_steps}

   Offer the first as a question: connect CI now? Run `zirc ci connect --help` first and
   tell them what it will change in the repository and on GitHub. Ask it here and with
   `zirc request`, which shows them their first question in the office. On a yes, run
   `zirc ci connect --yes` and pass on what it says; when it refuses, say why and leave
   it. The phone app is theirs to get: give them the link. zirc.dev's Get started shows
   the same steps, and which are done; each can be skipped there. A desk, a standing job
   with room for one session, is theirs to add when they want one: `zirc desk add --help`.
