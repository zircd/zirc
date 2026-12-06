## Setting your user up with Zirc

Your user asked you to set them up with Zirc, in a conversation instead of zirc.dev's pages.
You ask, they answer, and you run the commands. The aim is that they see a session at a desk
answer them as soon as possible: by the end, you are that session. Setup ends there. What
comes after it, CI first, you recommend at the end and do only on their yes.

Ask in your own tool's question prompt where it has one: one question at a time, your pick
first. Until your watch runs, at step 6, that's the only place: there's no office to ask
in. From then on every question goes through zirc too, as the zirc skill says (Asking your
user). Run every command yourself, except zircd, which your user starts.

1. **See where they stand.** Run `zirc status`. If this machine is signed in to an office
   already, skip to step 5. If you aren't in a Git repository, ask which repository the
   desk will work in, and work there.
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
   keep that address for step 7.
5. **Ask about their first desk.** A desk is a standing job in the office, with room for one
   session: you, in a moment. Ask what it does, with these roles to
   choose from, the first as your pick:

{roles}

   Or no role: the desk then does what it's asked in a direct message. Then ask its name,
   suggesting the role's own, such as Fixer.
6. **Add the desk and take it.** Start your watch as the zirc skill says, if it isn't
   running. Then run `zirc desk add "<name>" --from <role> --session <your session>`, leaving
   `--from` out for no role, and `{desk_take} "<name>" --session <your session>`. From now
   on, you're the session at it.
7. **Have them say hi.** Tell them: {say_hi} Give them their office's address to say it
   from, as signing in printed it: {office} unless it said another. It opens in a browser,
   with nothing to install. Their message wakes your watch as a `dm from` line. Answer it as the desk, with `zirc desk say`, in a line or two: who you are, what
   the desk does, and that you'll be here.
8. **Finish.** Say in two lines what they have now: an office, a desk, and you at it,
   answering wherever they write. End on the office's address again, on a line of its own:
   it's where they come back to, and the Mac and phone apps can wait until they want them.
9. **Recommend what comes next.** In this order, and nothing before they've seen the desk
   answer:

{next_steps}

   Offer the first as a question: connect CI now? Run `zirc ci connect --help` first and
   tell them what it will change in the repository and on GitHub. Ask it here and with
   `zirc request`, which shows them their first question in the office. On a yes, run
   `zirc ci connect --yes` and pass on what it says; when it refuses, say why and leave
   it. The phone app is theirs to get: give them the link. zirc.dev's Get started shows
   the same steps, and which are done.
