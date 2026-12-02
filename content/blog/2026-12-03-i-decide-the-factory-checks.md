+++
title = "I decide, the factory checks: a working day with 30 agent sessions"
description = "Over nine weeks my work moved from pairing with one agent to deciding for about 30 long-lived agent sessions. Messages between the sessions overtook my own in the week of 16 November. This post walks through one real day, 2 December, shows what held and what leaked, and says what I would hand to a team at work and what I would not."
date = 2026-12-03
draft = true
[taxonomies]
tags = ["process", "ai-agents", "orchestration"]
authors = ["Ralf Anton Beier"]
+++

{% <insight> %}
**I no longer write the code or check it by hand. I decide what ships, and
machinery checks that every agent's claim holds before anything merges.**

- On one workstation, my own messages to agent sessions fell from 595 in the
  week of 9 November to 302 in the week of 23 November, while messages
  between sessions rose from 0 in early October to 1,069 in the week of
  16 November.
- Each of my messages now drives about 35 agent tool calls, against about 10
  in early October.
- The method holds where a rule is enforced by a check. It leaked where a rule
  lived only in a decision or a design.
{% </insight> %}

## The idea

Writing code with an agent got cheap. What stayed expensive is knowing that
the result is right, and deciding what should exist at all
([Code got cheap. Trust didn't.](/blog/code-got-cheap-trust-didnt/)). So I
split the work by what each side is good at:

- **I decide.** Scope, trade-offs, anything that changes who may do what, and
  anything that cannot be undone.
- **Agents do.** One long-lived session per repository writes the code, the
  tests and the pull request, and reports what it did with evidence.
- **Machines check.** Required checks, signed commits, the merge queue, branch
  rules and a token broker decide whether the work may land. No agent's
  "done" counts until a check that can fail has passed.

{% <mermaid> %}
flowchart LR
  O[Owner: decides] -->|option dialog,\ntwo windows a day| C[Coordinator session]
  C <-->|messages| R1[Repo session]
  C <-->|messages| R2[Repo session]
  C <-->|messages| M[Factory mechanic:\nmachines and runners]
  R1 -->|signed PR| G{Required checks,\nmerge queue,\nbranch rules}
  R2 -->|signed PR| G
  G -->|green by name| Main[main]
  G -->|red| R1
{% </mermaid> %}

The coordinator is one more agent session. It keeps the log, checks the
sharpest claims other sessions send it, and turns questions for me into
option dialogs. The factory mechanic is a session that looks after the
machines and CI runners from a private configuration repository; it fixes
runners, applies configuration and runs read-only checks on the hosts.

## How the shape changed, measured

Counts from the agent transcripts on one workstation. Sessions on the second
machine and remote sessions are not included, and "my messages" is a rough
filter that drops restart notices and tool results.

| Week starting | My messages | Messages between sessions | Option dialogs | Tool calls per message of mine |
|---|---|---|---|---|
| 5 Oct | 363 | 0 | 25 | 10 |
| 26 Oct | 563 | 12 | 76 | 6 |
| 9 Nov | 595 | 530 | 153 | 15 |
| 16 Nov | 408 | 1,069 | 259 | 36 |
| 23 Nov | 302 | 898 | 144 | 35 |

Three practices made that shift possible, each written down after an
incident:

1. **Decisions come to me as option dialogs** with a recommendation, inside
   two decision windows a day. At night the sessions keep working and ask
   nothing; their questions wait
   ([The scarce resource is the orchestrator's attention](/blog/the-scarce-resource-is-attention/)).
2. **Every claim carries its evidence.** A session reports the run, the file
   and line, or the command it ran. The coordinator re-runs the sharpest claim
   before passing it on. A new test counts only after it has been shown to
   fail on the bad input it guards against.
3. **Rules move into machinery.** A rule starts as a note after an incident,
   becomes a hook or a required check, and is shipped as a written procedure
   (a skill) that every session loads.

## One day: 2 December

**Overnight, a runner broke and was fixed without me.** A scheduled job that
builds test fixtures in a VM failed with a container error. Its repository
session traced the failure to the runner, not to its own code, and said so.
The coordinator's first guess at the cause was wrong: it blamed a recent
hardening change. The factory mechanic checked the run history, showed that
the error began with the first run after a reboot, and wrote a configuration
change that needed no new permission. I merged it in the morning; the job ran
green on the next try, which also proved an earlier dependency fix that had
been waiting behind the broken runner.

**In the morning window I made four decisions.** Each took one option dialog.
One of them settled a conflict: I had answered the same question one way in
one session and the other way in another. The sessions noticed because one of
them reported my answer to the coordinator, which had recorded the opposite.

**That decision uncovered a leak.** The question was whether an agent may
change the workflow files that define its own checks. My answer was no. The
factory mechanic then ran a read-only census on the token broker and found
that one agent had held exactly that permission for a week, and had merged 16
of its own workflow changes, five of them to the release workflow, with no
human review, because the repository required zero approvals. A fresh
reviewer agent read all 964 lines of those workflows and found nothing of high
severity and three medium hardening gaps. The permission was revoked, the
repository now requires my approval, and a change to the tool that manages
branch rules is under way so it cannot quietly reset that setting.

Nothing in that leak was malicious, and every merged change had passed its
checks. The point is how it was found: by a census, not by a check.

## What held and what leaked

**Held:**

- The checks. Every merge I checked that day passed its required checks by
  name, with signed commits.
- The evidence habit. The coordinator made two confident mistakes on that day
  (the wrong cause for the runner, and telling me two pull requests needed my
  approval when they did not). Both were caught within minutes because the
  next step was a tool call, not trust.
- Honest "cannot verify". Twice a session said it could not answer from where
  it stood and named who could, instead of guessing.

**Leaked:**

- **Decisions without a register.** My answers live in 30 sessions. A conflict
  surfaced only because a session happened to report it.
- **Rules that were only designs.** A review gate for workflow changes existed
  on paper; nothing enforced it, so "merge on green" let an agent approve its
  own pipeline.
- **Me as the bottleneck for credentials.** Pushes, new apps, secrets and
  repository variables collect into a list of five or six items per window.
- **Attention.** The coordinator received about 1,360 messages from other
  sessions. Most are status updates I never need to see.

## Home and work

What I would hand to a team at work unchanged:

- decision windows and option dialogs with a recommendation;
- evidence with every claim, and reviews by a fresh agent that does not know
  the author's reasoning;
- merge only when required checks pass by name; one pull request per
  repository at a time; signed commits;
- written procedures that carry the incident behind each rule.

What does not transfer as it is:

- **One owner.** At work, changes need a second person. A shared register of
  decisions stops being optional.
- **Identity.** Agents need their own identities, separate from any person's
  key or token, so that an audit can tell an agent's change from a human's.
- **Tool qualification.** Under ISO 26262 and similar standards an agent's
  output is tool output, and the confidence in that tool has to be argued.

## The objections a team will raise, and fair answers

When a C and C++ team hears "agents, in Rust", the objections fall into two
groups that are worth keeping apart: whether agent-written code can be
trusted, and whether the organisation can take on Rust at all. Most of them
are right, and the answers below concede what this setup does not solve.

**"AI does not replace knowing the language."** Agreed. An agent can write
ownership, lifetimes and error handling that compile; someone still has to
judge a design, read an `unsafe` block and debug a field failure. This setup
does not build that skill in anyone. It moves my time from typing to judging,
and judging needs more expertise, not less. A team that adopts agents to
avoid learning Rust gets code nobody can maintain.

**"The same AI generating, reviewing and testing is not independent."** This is
the strongest objection. A fresh agent session that reviews another session's
work is a different context, not a different mind: it shares the model's
blind spots. In this setup independence comes from checks that share none of
the model's assumptions: the compiler and borrow checker, proofs in Kani and
Verus where a repository has them, tests that must first be shown to fail,
and a human decision on anything that changes the rules. Under ISO 26262 or
DO-178C an agent is a tool, so its output needs the tool-confidence argument
the standard asks of any tool; nothing here replaces the independent reviewer
those standards require.

**"Code that compiles and passes tests is not correct."** Agreed, and the
second half is the part teams underrate: a test that passes may never have
been able to fail. That is why a new check here counts only after it has gone
red on planted bad input
([Green by default](/blog/green-by-default/)).

**"Nobody here knows Rust, and the learning curve competes with delivery."**
Also right, and organisational rather than technical. The Rust Project's own
interviews with safety-critical teams list the gaps plainly: qualification
tooling is still maturing, practitioners lean heavily on calls into C, and
a six-week release cadence clashes with product lifetimes of 10 to 20 years
([Rust blog, January 2026](https://blog.rust-lang.org/2026/01/14/what-does-it-take-to-ship-rust-in-safety-critical/)).
Training has to be planned and paid for, and two people who can review Rust
are the minimum before anything ships.

**"A new language and a new platform at once multiplies the risk."** Agreed.
Separate them: introduce Rust on one new, bounded component behind a C
interface, on a platform the team already knows, and grow from there.

**"Where is the business case?"** The strongest evidence is for connected,
parser-heavy code: in Android, memory-safety issues fell from 76% of
vulnerabilities in 2019 to 24% in 2024 as new code moved to memory-safe
languages ([Google, 2024](https://security.googleblog.com/2024/09/eliminating-memory-safety-vulnerabilities-Android.html)).
No published data measures the same effect on heap-free code written to
MISRA C. On certification, qualified Rust compilers exist up to ASIL D, while
the certified part of Rust's core library reaches SIL 2 and ASIL B
([Ferrocene](https://ferrous-systems.com/blog/ferrocene-libcore-news-release/)).
The honest case is a defect class removed by construction in new code, not a
shortcut through certification.

Start small: one repository, one session, required checks and the evidence
rule. Add sessions when that holds.

{% <note kind="warning"> %}
Everything here is work in progress, measured on one person's setup over nine
weeks. The counts are from one workstation and a rough filter; they show a
direction, not a rate you should expect.
{% </note> %}
