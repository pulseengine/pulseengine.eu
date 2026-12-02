+++
title = "I decide, the factory checks: a working day with 30 agent sessions"
description = "Over nine weeks my work moved from pairing with one agent to deciding for about 30 long-lived agent sessions across two machines, with fair answers to the objections a C and C++ team will raise."
date = 2026-12-03
draft = true
[taxonomies]
tags = ["process", "ai-agents", "orchestration"]
authors = ["Ralf Anton Beier"]
+++

{% <insight> %}
**I no longer write the code or check it by hand. I decide what ships,
machinery decides whether a change may merge, and the sharpest claims are
re-run with a tool.**

- On one workstation, my own messages to agent sessions fell from 595 in the
  week of 9 November to 302 in the week of 23 November, while messages
  between sessions rose from 0 in early October to 1,069 in the week of
  16 November.
- Each of my messages now drives about 35 agent tool calls, against about 10
  in early October.
- The method holds where a rule is enforced by a check. It leaked where a rule
  lived only in a decision or a design.
{% </insight> %}

## Split the work: I decide, agents do, machines check

Writing code with an agent got cheap. What stayed expensive is knowing that
the result is right
([Code got cheap. Trust didn't.](/blog/code-got-cheap-trust-didnt/)), and
deciding what should exist at all. So I split the work by what each side is
good at:

- **I decide.** Scope, trade-offs, anything that changes who may do what, and
  anything that cannot be undone.
- **Agents do.** One long-lived session per repository writes the code, the
  tests and the pull request, and reports what it did with evidence.
- **Machines check.** Required checks, signed commits, the merge queue, branch
  rules and a token broker decide whether the work may land.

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

The coordinator is one more agent session. It keeps the log, re-runs the
sharpest claim in a report with a tool, and turns questions for me into
option dialogs. The factory mechanic is a session that looks after the
machines and CI runners from a private configuration repository; it fixes
runners, applies configuration and runs read-only checks on the hosts.

## How the shape changed, measured

I run about 30 agent sessions across two machines. The counts below cover
one workstation only: sessions on the second machine and remote sessions are
not included, and "my messages" is a rough filter that drops restart notices
and tool results.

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
   two decision windows a day. At night the sessions keep working and their
   questions wait
   ([The scarce resource is the orchestrator's attention](/blog/the-scarce-resource-is-attention/)).
2. **Every claim carries its evidence**: the run, the file and line, or the
   command, and the coordinator re-runs the sharpest claim in a report with a
   tool before passing it on. A new test counts only after it has been shown
   to fail on the bad input it guards against (by procedure, not yet enforced
   by a check).
3. **Rules move into machinery.** A rule starts as a note after an incident,
   then becomes a hook or a required check and a written procedure (a skill)
   that every session loads.

## 2 December: a runner fix, four decisions, one leaked permission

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

**One agent could change its own workflow files for a week.** That was the
question I had just settled with a no: whether an agent may change the
workflow files that define its own checks. The factory mechanic then ran a
read-only census on the token broker and found that one agent had held that
permission for a week and had merged 19 of its own pull requests touching
workflows, 6 of them the release workflow, with no human review, because the
repository required zero approvals. A fresh reviewer agent read all 964 lines
of those workflows and found nothing of high severity and three medium
hardening gaps; that is an agent review, not an independent one. The
permission was revoked, the repository now requires my approval, and a change
to the tool that manages branch rules is under way so it cannot quietly reset
that setting. None of the changes was malicious, and each passed its checks,
but those changes modified the very workflows that define the checks. No
check could have caught the leak, because the gap was a missing rule, and a
census found it.

## What held and what leaked

**Held:**

- The checks. Every merge I checked that day passed its required checks by
  name, with signed commits.
- The evidence habit. The coordinator made two wrong statements on that day
  (the wrong cause for the runner, and telling me two pull requests needed my
  approval when they did not). Both were caught within minutes because the
  next step was a tool call, not trust.
- Honest "cannot verify". Twice a session said it could not answer from where
  it stood and named who could, instead of guessing.

**Leaked:**

- **Decisions without a register.** My answers live in about 30 sessions. A
  conflict surfaced only because a session happened to report it.
- **Rules that were only designs.** The review gate for workflow changes
  existed only on paper, as the census on 2 December showed.
- **Me as the bottleneck for credentials.** Pushes, new apps, secrets and
  repository variables collect into a list of five or six items per window.
- **Attention.** The coordinator has received about 1,360 messages from other
  sessions since it started. Most are status updates I never need to see.

## The objections a team will raise, and fair answers

When a C and C++ team hears "agents, in Rust", the objections fall into two
groups that are worth keeping apart: whether agent-written code can be
trusted, and whether the organisation can take on Rust at all. I concede most
of them, and the answers below say what this setup does not solve.

**"AI does not replace knowing the language."** Agreed. An agent can write
ownership, lifetimes and error handling that compile; someone still has to
judge a design, read an `unsafe` block and debug a field failure. This setup
does not build that skill in anyone. It moves my time from typing to judging,
and judging needs more expertise, not less. A team that adopts agents to
avoid learning Rust gets code nobody can maintain.

**"The same AI generating, reviewing and testing is not independent."** This is
the strongest objection. A fresh agent session that reviews another session's
work is a different context, not a different mind: it shares the model's
blind spots. In this setup some independence comes from checkers that do not
share the model's reasoning: the compiler, and Kani and Verus proofs where a
repository has them. They check against specs and tests that an agent may
also have written, so a human has to review the specs, and a human decides
on anything that changes the rules.

The plausible reading of ISO 26262 or DO-178C is that an agent is a tool.
Qualifying a non-deterministic model is not realistic. The realistic route is
ISO 26262-8 clause 11: if downstream verification has high detection power
(TD1), the tool gets TCL1 and needs no qualification; likewise, under DO-330 a
code generator whose output is verified as if hand-written needs none.
Nothing here replaces the independence those standards require, such as the
DO-178C objectives "with independence" at Levels A and B or the confirmation
measures of ISO 26262-2.

**"Code that compiles and passes tests is not correct."** Agreed, and the
second half is the part teams underrate: a test that passes may never have
been able to fail. That is why a new check here counts only after it has gone
red on planted bad input, by procedure, not yet enforced by a check
([Green by default](/blog/green-by-default/)).

**"Nobody here knows Rust, and the learning curve competes with delivery."**
Also right, and organisational rather than technical. The Rust Project's own
interviews with safety-critical teams list the gaps plainly: qualification
tooling is still maturing, interviewees rely heavily on calls between C, C++
and Rust, and teams pin their compiler for products that live 15 to 20 years
while the crates they depend on keep moving to the newest one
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
I know of no published data that measures the same effect on heap-free code
written to MISRA C. On certification, qualified Rust compilers exist up to
ASIL D, while the certified part of Rust's core library reaches IEC 61508
SIL 2
([Ferrocene](https://ferrous-systems.com/blog/ferrocene-libcore-news-release/)).
The honest case is a defect class removed by construction in new code, not a
shortcut through certification.

## What transfers to a team, and what does not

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

Start small: one repository, one session, required checks and the evidence
rule. Add sessions when that holds.

{% <note kind="warning"> %}
Everything here is work in progress, measured on one person's setup over nine
weeks. The counts are from one workstation and a rough filter; they show a
direction, not a rate you should expect.
{% </note> %}
