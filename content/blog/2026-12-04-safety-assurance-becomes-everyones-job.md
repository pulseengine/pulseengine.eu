+++
title = "Safety assurance is becoming everyone's job, and it will not wait for us"
description = "My controversial view on functional safety and AI agents: AI-written code makes machine-checked evidence necessary for all software, and that work will be industrialised from outside the safety community, faster than it expects. What moved in November 2026, what speaks against it, and the objections answered from my own work with formal proof."
date = 2026-12-04
draft = true
[taxonomies]
tags = ["verification", "standards", "ai-agents", "process"]
authors = ["Ralf Anton Beier"]
+++

{% <insight> %}
**My view, and I know it is on the controversial side: AI makes machine-checked
evidence a necessity for all software, not only for safety engineers, and that
work will be industrialised by companies outside the safety community faster
than the community expects.**

- In November 2026 Google DeepMind reported proving security properties of the
  Signal protocol's compiled code with AI agents in four weeks, with people
  reviewing about 1% of it.
- The safety standards and regulation move on a 2027 to 2028 timescale, and I know of no assessor that counts an AI reviewer toward
  independence.
- Each of these results moves the hard part onto reviewing specifications, which
  is a core safety-engineering skill. That is the part every team will need.
{% </insight> %}

This is the second of two posts. The first,
[I decide, the factory checks](/blog/i-decide-the-factory-checks/), shows the
machinery I work with. This one says where I think it leads for functional
safety, what speaks against me, and how I answer the objections I hear.

## What moved in November

Machine-checked proof is reaching industrial scale, and the push comes from security and
correctness work at large labs, not from the safety standards.

- **Google DeepMind, 10 November:** agents proved key security properties of
  the compiled Signal protocol code in four weeks, with people reviewing about
  1% of the code base
  ([DeepMind](https://deepmind.google/blog/formal-verification-signal-protocol)).
- **Axiom, 5 November:** a 7,654-page mathematics reference formalised into
  about 16 million lines of Lean, with the argument that AI-written software
  needs verified foundations
  ([TechCrunch](https://techcrunch.com/2026/11/05/axiom-math-wants-to-keep-ai-slop-out-of-mathematics/)).
- **Anthropic with Theorem, 22 October:** a no-crash, memory-safety property proved in Rocq at machine-code level for
  239 entry points across 123 libraries, and the statement
  that formal verification will become "an essential part of secure software
  development"
  ([Anthropic](https://www.anthropic.com/research/formal-verification)).
- **Earlier in 2026:** Microsoft verifies Rust cryptography in SymCrypt with
  Lean, with AI agents writing intermediate proofs
  ([Microsoft Research](https://microsoft.com/en-us/research/blog/verifying-rust-cryptography-in-symcrypt-from-standards-to-code));
  the Lean FRO's roadmap has AI agents writing code and proofs against
  specifications written by people
  ([Lean FRO](https://lean-lang.org/fro/roadmap/y4-1)); and the UK's ARIA funds
  projects in its Safeguarded AI programme that test whether AI can help
  produce proofs for software and hardware
  ([ARIA](https://www.aria.org.uk/programme-safeguarded-ai)).
- **Beyond safety, for all software:** ENISA's draft advisory on AI-assisted
  development asks for the same assurance for AI-written code as for code
  written by people, and suggests signed provenance records
  ([ENISA](https://www.enisa.europa.eu/sites/default/files/2026-09/ENISA%20Technical%20Advisory-AI-assisted-software-development-draft.pdf)).

None of this is functional safety yet. It proves security and correctness
properties against a specification. Hazard analysis, safety goals and the
assessor's confirmation are untouched.

## Where the work moves: reviewing the statement

In each of these results, people wrote or reviewed the
specifications. Measurements show why that review matters: in one 2026 study
only 57.4% of LLM-written Kani specifications were equivalent to or stronger
than the reference ones, across 54 functions
([KaPilot](https://arxiv.org/pdf/2607.21957)). A proof against a weak
specification is green and worthless.

That is my point. Reviewing whether a statement captures the hazard, the
requirement or the property is what safety engineers have always done. AI
makes it a daily task for every team that ships AI-written code with proofs,
and I expect the teams without safety engineers to buy the capability from
whoever sells it first.

## What speaks against me

The evidence for the second half of my view is thin, and I would rather say so
than hide it.

- **The institutions have not moved.** ISO 26262 defines independence in terms of people and organisations;
  DO-178C lets a tool stand in for a human verifier only as a qualified tool. EASA's proposed rule on AI trustworthiness leaves AI tools that verify
  AI-generated artefacts outside its scope unless a person independently
  verifies every output, so no route exists for them yet
  ([EASA NPA 2025-07](https://www.easa.europa.eu/sites/default/files/dfu/NPA_2025-07__B__-_Proposed_detailed_specifications_and_AMC___GM_for_AI_trustworthiness__DS.AI__0.pdf)).
- **The standards are still in draft.** ISO 26262's third edition is at the
  draft-international-standard ballot
  ([ISO/DIS 26262-3](https://genorma.com/en/standards/iso-dis-26262-3/amp)),
  and ISO/IEC TS 22440 on functional safety and AI is still at committee draft,
  with publication expected in 2027 at the earliest.
- **Regulation slipped.** The EU AI Act's high-risk obligations moved to
  December 2027 and August 2028
  ([Gibson Dunn](https://www.gibsondunn.com/eu-ai-act-omnibus-agreement-postponed-high-risk-deadlines-and-other-key-changes/)).
- **The assessors sell governance, not automation.** TÜV SÜD's November launch
  certifies how a company governs AI, not AI doing assessment
  ([TÜV SÜD](https://www.tuvsud.com/en-gb/press-and-media/2026/november/tuev-sued-launches-ai-essentials-programme)),
  and I found no product launch or funding round in November for automating
  safety cases or hazard analysis.

The strongest counter-argument is that industrialising evidence makes the
accredited assessor more central, not less. If that is how it plays out, the
"external companies" in my view are the assessors themselves.

## How I would know I am wrong

I will check four things in early 2027: the result of the ISO 26262 third
edition ballot; whether ISO/IEC TS 22440 returns with binding clauses on AI
tools; whether any vendor ships a qualification kit for AI-produced proofs;
and whether any assessor accepts agent-generated evidence in a certified
safety case. My timeline is wrong if, by the end of 2027, no assessor has publicly
accepted agent-generated verification evidence in a certified safety case, no
vendor ships a qualification kit for AI-produced proofs, and no company
outside the safety community has launched a product for safety-case or
hazard-analysis automation.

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
"with independence", most of them at Levels A and B. My own setup does not meet
that route yet: agents write many of the tests, and the proof checkers I use
are not qualified tools.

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



## Why now: trust checkers and statements

Teams are forming their habits with agents now. My view is that the ones who
put their trust in checkers whose soundness they can justify and in people
reading statements against recorded criteria will be able to argue their case
to an assessor. The ones who review agent output without recorded criteria
will have a harder time.

{% <note kind="warning"> %}
This post states my view. The evidence is from a research pass over
November 2026 sources; December was barely covered, and some sources could
only be read through summaries. Everything PulseEngine does is work in
progress.
{% </note> %}
