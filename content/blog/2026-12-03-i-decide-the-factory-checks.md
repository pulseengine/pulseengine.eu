+++
title = "I decide, the factory checks: how I work with agents, from decision to release"
description = "A guide to how I work with about 30 agent sessions: how it grew since March, the tools a change passes from decision to signed release, one real day, and the objections a C and C++ team raises, answered from my own work with formal proof."
date = 2026-12-03
draft = true
[taxonomies]
tags = ["process", "ai-agents", "orchestration"]
authors = ["Ralf Anton Beier"]
+++

{% <insight> %}
**I no longer write the code or review every line by hand. I read statements,
rules and decisions, I decide what ships, and machinery decides whether a
change may merge.**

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

## History: from one tool to a factory

PulseEngine started with kiln's first commit in March 2025; the
[timeline](/timeline/) shows every month since. The way I work changed in four
steps, each from a problem the step before left open. The posts linked here
were written at the time.

1. **One tool at a time (until spring 2026).** I paired with one agent per
   repository. The first posts here, in March 2026, introduced meld, which
   fuses WebAssembly components, and rivet, which keeps requirements, tests and their links in
   git, because agents do not remember why a line of code exists
   ([rivet: because AI agents don't remember why](/blog/rivet-v0-1-0/)). The
   first lesson was that an agent's "done" means nothing until a mechanical
   check agrees
   ([Mythos slop-hunt: oracle-gated audits in practice](/blog/mythos-slop-hunt/)).
2. **The verification chain (April to July).** Proofs, coverage and
   architecture models were added and tried on real code:
   a verified operating system composed onto real silicon
   ([A verified OS, composed to 3.5 KB on real silicon](/blog/verified-os-on-silicon/)),
   and floating-point maths proved in Rocq
   ([One ulp of doubt](/blog/one-ulp-of-doubt/)).
3. **Many sessions, one person (October to early November).** Once each repository had its own
   long-lived session, the bottleneck moved to me. Work began to flow through
   gates instead of plans
   ([SAFe was built for slow humans](/blog/safe-was-built-for-slow-humans/)),
   and questions began to batch into decision windows
   ([The scarce resource is the orchestrator's attention](/blog/the-scarce-resource-is-attention/)).
4. **Sessions talk to each other (November).** Sessions started sending each
   other messages, and one session began coordinating them
   ([How the factory talks](/blog/how-the-factory-talks/)). The checks
   themselves came under suspicion: a required check that cannot fail is
   worse than none
   ([Green by default](/blog/green-by-default/)).

The counts below show the last two steps. I run about 30 agent sessions
across two machines; the counts cover one workstation only, with sessions on
the second machine and remote sessions left out, and "my messages" is a rough
filter that drops restart notices and tool results.

| Week starting | My messages | Messages between sessions | Option dialogs | Tool calls per message of mine |
|---|---|---|---|---|
| 5 Oct | 363 | 0 | 25 | 10 |
| 26 Oct | 563 | 12 | 76 | 6 |
| 9 Nov | 595 | 530 | 153 | 15 |
| 16 Nov | 408 | 1,069 | 259 | 36 |
| 23 Nov | 302 | 898 | 144 | 35 |

## Antifragile on purpose

Taleb calls a system antifragile when it gains from stressors and disorder
instead of only surviving them
(Nassim Nicholas Taleb, *Antifragile: Things That Gain from Disorder*, 2012).
That is the property I am after, and the way I chase it goes further than
using my own product. It has three levels.

1. **Use my own tools.** Software calls this eating your own dogfood: the
   team runs what it ships. 32 of our 33 own public repositories pin the
   PulseEngine tool set, rivet first among them.
2. **Let the tools build and check themselves.** The compiler world calls a
   compiler that compiles its own source self-hosting. Here, varve ships the
   tool set as a signed layer that those repositories pin, sigil signs its
   own release components (the other repositories still sign with cosign), rivet traces its own requirements, and the plugin's procedures
   govern the sessions that maintain the plugin. The rule for new tools
   is Rust, running as WebAssembly components on our own chain wherever they
   can.
3. **Add stress on purpose.** plant (work in progress) plants a bug to prove a CI check can
   fail, mutation testing does the same to tests, and a sceptical colleague is
   welcome: that is the friction I need to drive the agents. Netflix's Chaos
   Monkey does the same in production, terminating instances at random
   ([Chaos Monkey](https://github.com/Netflix/chaosmonkey)) to build
   confidence that a system withstands turbulence
   ([Principles of Chaos Engineering](https://principlesofchaos.org/)).

Self-checking has a known limit. Ken Thompson showed in 1984 that a
self-hosting compiler can carry a flaw that appears nowhere in its source
([Reflections on Trusting Trust](https://dl.acm.org/doi/10.1145/358198.358210)),
and the answer is an independent second check, as in David A. Wheeler's
[diverse double-compiling](https://dwheeler.com/trusting-trust/). Our version
of that answer is ordeal: its solver's proofs of unsatisfiability carry a
certificate that a separate, formally verified checker re-checks
([timeline, July 2026](/timeline/)).

The friction is also how I learn. Learning research calls conditions that
slow performance during practice but improve long-term learning desirable difficulties
([Bjork Learning and Forgetting Lab](https://bjorklab.psych.ucla.edu/research/)).
Formal proof without a course is one of them.

Antifragile is a goal here; I have not shown it yet. It is wrong if the same kind of
failure keeps coming back after it was fixed once, or if a stressor runs for
months and finds nothing.

## The guide: one change, from decision to release

This is the path a change takes today, with the tool at each step. All of it
is work in progress, and each tool has its own repository and release notes.

{% <mermaid> %}
flowchart TB
    d["1. Decide<br><i>option dialog, decision window</i>"]
    t["2. Trace<br><i>rivet requirement, spar model</i>"]
    w["3. Work<br><i>repo session, skills, hooks</i>"]
    e["4. Evidence<br><i>tests, proofs, MC/DC</i>"]
    g{"5. Gate<br><i>required checks by name,<br>merge queue, signed commits</i>"}
    r["6. Release<br><i>signed artifacts, varve layer</i>"]
    o["7. Operate<br><i>warte, temper, factory mechanic</i>"]
    d --> t --> w --> e --> g
    g -- "green" --> r --> o
    g -- "red" --> w
    o -- "red run, question" --> d
{% </mermaid> %}

**1. Decide.** A question reaches me as an option dialog: two to four options,
each with its trade-off, and a recommendation. Routine questions wait for one
of two decision windows a day; security problems and a red main branch skip
the windows. The coordinator, another agent session, keeps the log and turns
questions for me into these dialogs; my answer goes back to the session that
asked. Agents may disagree with each other; only an answer I give first-hand,
in a session, counts as a decision.

**2. Trace.** Before code, the change gets a requirement in rivet, the
traceability tool: a YAML artifact in git, linked to the design it refines
and, later, to the tests and proofs that verify it. `rivet validate` fails
when a link is missing or points at nothing. Where a change touches the
architecture, spar, which analyses AADL architecture models, checks it
against the model.

**3. Work.** The repository's long-lived session does the work in Claude Code
with our plugin. The plugin carries skills, written procedures for recurring
jobs such as cutting a release or auditing a gate, each with the incident
that produced it, and hooks that stop unsigned commits and merges around the gate, and ask
before a private hostname reaches a pull request. One session owns one
repository and, by procedure, opens one pull request at a time.

**4. Evidence.** The session writes tests, and where the repository carries
them, proofs: Verus and Kani for Rust, Lean and Rocq for the mathematics.
witness measures MC/DC coverage on the compiled WebAssembly and reports the
truth table behind the number. By procedure, every claim the session reports carries
its evidence, a run, a file and line, or a command, and the coordinator re-runs
the sharpest claim in a report with a tool before passing it on. A new check
counts only after it has failed on planted bad input (a written procedure,
not yet a check).

**5. Gate.** The pull request merges only through the merge queue, and only
when every required check passes by name, whatever the count of green
checks. Commits are signed. Branch rules are set across the organisation by
temper, a GitHub App. An advisory review gate for changes to the files that
define the checks runs in one repository so far.

**6. Release.** Our hook stops an agent that tags or publishes anything but a
green main tip, and asks me first. sigil signs the artifacts and their
attestations. varve ships the tool set as one signed, dated layer, and a
repository that pins it names the exact toolchain that built and checked it.

**7. Operate.** warte is the agents' operations service: it hands each session
a one-hour GitHub token limited to the repositories assigned to it, carries
the decision inbox, and is building a route that sends a failed scheduled run
to the session that owns the repository. The factory mechanic keeps the
machines and CI runners in shape. When something breaks or needs me, it goes
back to step 1.

## 2 December: a runner fix and four decisions

**Overnight, a runner broke and was diagnosed and fixed without me; I merged
the fix.** A scheduled job that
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

## 2 December: what held, what leaked

**Held:**

- Required checks and signed commits, on the merges I looked at that day:
  every required check passed by name.
- The evidence habit. The coordinator made two wrong statements on that day
  (the wrong cause for the runner, and telling me two pull requests needed my
  approval when they did not). Both were caught within minutes because the
  next step was a tool call, not trust.
- Honest "cannot verify". Twice a session said it could not answer from where
  it stood and named who could, instead of guessing.

**Leaked:**

- **Decisions without a register.** My answers live in about 30 sessions. A
  conflict surfaced only because a session happened to report it.
- **Me as the bottleneck for credentials.** Pushes, new apps, secrets and
  repository variables collect into a list of five or six items per window.
- **Attention.** The coordinator has received about 1,360 messages from other
  sessions since it started; I read its summaries.

## The objections, answered from my own work

When a C and C++ team hears "agents, in Rust", the objections come in two
groups: whether agent-written code can be trusted, and whether a team can take
on Rust at all. I answer them with what happened in my own work; the clearest case
is formal proof.

**"AI does not replace knowing the language."** I cannot write Lean 4 proofs.
I was never introduced to Lean, and two years ago I would not have dared to
try formal proof. The proofs in our repositories were written with an agent;
I wrote none of them myself. Each counts only once a checker accepts it
(Lean, Rocq, Verus with the Z3 solver, Kani within its bounds), and what it
assumes is the next thing I read.

I did learn, in a different order than a course would teach. I started with
the part that carries the meaning: reading what a theorem states and asking
whether that is what we meant. I learned to read Lean statements before I
could write a Lean proof. The mechanics came later, one failed proof at
a time, with the agent explaining why it failed. Some days I see a shortcut
the agent does not. Most days it proves things I could not, and now and then
it makes a mistake no student would make after a week of a proof course.
That is why the checker decides.

**"We can no longer do this without the models."** Most developers alive
cannot read a punch card, and few read the assembler their compiler emits.
Each layer moved the skill up: from holes in cards to registers, to types and
interfaces, and now to statements, specifications and decisions. The
difference that matters is that a C compiler is deterministic and can be
qualified, and a model is neither. So the trust sits in what checks the
model's output: the proof checker, the compiler, tests that must fail first,
and a person reading the statement. The model takes the place of the
programmer; the compiler stays. Standards ask for competent people and for
evidence that the work was checked; the model supplies neither, so both stay
with the people and the checks.

**"The same AI generating, reviewing and testing is not independent."** For
review, that is correct: a fresh agent session is a different context, not a
different mind, and it shares the model's blind spots. For proofs, the
checker is the independent part. It does not care who wrote the proof and
shares none of the model's reasoning. What no checker can tell is whether the
statement says what we meant, and that is where my attention goes. One case:
an agent's proof patch passed the verifier with no errors, and a review of
the code found that the agent had changed the functions themselves to fit a
wrong specification. The proofs went green while the behaviour got worse.
Since then the rule is to compare the executable code before and after a
proof patch, not only the verifier's verdict (a written procedure, not yet a
check). Limits stay: Kani's checks hold only within their bounds, and every
proof rests on the axioms of its logic, on a trusted base (the checker, the
solver, the compiler), and on the link between the proved model and the code
that ships.

**"Standards do not allow an unqualified AI tool."** My reading of ISO 26262
and DO-178C is that an agent is a tool, and qualifying a non-deterministic
model is out of reach. The route is to verify its output: under ISO 26262-8
clause 11, if a high degree of confidence exists that the tool's errors are
prevented or detected (TD1), it is classified TCL1 and needs no
qualification; under DO-178C section 12.2 (with DO-330 for how to qualify a
tool), a code generator whose output is verified as if written by hand needs
none. That route holds only if the verification is done by people or by
qualified tools, not by more agents, and the model and prompt versions still
have to be under configuration management. None of this replaces the
independence the standards ask for, such as the DO-178C objectives to be met
"with independence", most of them at Levels A and B.

**"Nobody here knows Rust, and the learning curve competes with delivery."**
With proofs, the learning happened during the work. I have not tested the same pattern on a team learning
Rust, but the mechanism is the same: the agent writes and explains when
asked, and in safe Rust the compiler refuses what it cannot show to be
memory-safe; `unsafe` blocks and calls into C are where review has to
concentrate. The gaps that remain are in the ecosystem. The Rust Project's
own interviews with safety-critical teams name them: qualification tooling is
still maturing, interviewees rely heavily on calls between C, C++ and Rust,
and teams pin their compiler for products that live 15 to 20 years while the
crates they depend on keep moving to the newest one
([Rust blog, January 2026](https://blog.rust-lang.org/2026/01/14/what-does-it-take-to-ship-rust-in-safety-critical/)).

**"A new language and a new platform at once multiplies the risk."** This
project did exactly that, as one person: a new language, a new engine and new
tools at once. What keeps it manageable is checking every layer at its
boundary, with required checks in each repository and written contracts at the
seams between repositories. It is work in progress, and whether it holds
for a product team is what a pilot has to show.

**"Where is the business case?"** The best evidence is for connected,
parser-heavy code: in Android, memory-safety issues fell from 76% of
vulnerabilities in 2019 to 24% in 2024 as new code moved to memory-safe
languages ([Google, 2024](https://security.googleblog.com/2024/09/eliminating-memory-safety-vulnerabilities-Android.html)).
I know of no published data that measures the same effect on heap-free code
written to MISRA C. On certification, qualified Rust compilers exist up to
ASIL D, while the certified part of Rust's core library reaches IEC 61508
SIL 2
([Ferrocene](https://ferrous-systems.com/blog/ferrocene-libcore-news-release/)).
The case is a defect class removed by construction in new code. It does not
shorten certification.

## What transfers to a team, and what does not

Steps 1 to 6 of the guide transfer to a team unchanged. Three things do not
transfer as they are:

- **One owner.** At work, changes need a second person. A shared register of
  decisions stops being optional.
- **Identity.** Agents need their own identities, separate from any person's
  key or token, so that an audit can tell an agent's change from a human's.
- **Tool confidence.** Under ISO 26262 an agent's output is tool output, and
  the TCL1 argument, high detection power downstream, has to be made per
  project. My own setup does not meet it yet: agents write many of the tests,
  and the proof checkers I use are not qualified tools.

To adopt this: one repository, one session, required checks and the evidence
rule, and sessions added when that holds.

## Why now: trust checkers and statements

Teams are forming their habits with agents now. My view is that the ones who
put their trust in checkers whose soundness they can justify and in people
reading statements against recorded criteria will be able to argue their case
to an assessor. The ones who review agent output without recorded criteria
will have a harder time.

{% <note kind="warning"> %}
Everything here is work in progress, measured on one person's setup since
March 2025. The counts cover the weeks from 5 October on one workstation,
with a rough filter; they show a direction and are no basis for a rate.
{% </note> %}
