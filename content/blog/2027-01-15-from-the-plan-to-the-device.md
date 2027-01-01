+++
title = "From the plan to the device: how we want to build software with AI agents"
description = "You describe what you want. Agents build it. And the finished product comes with a report that says for every rule where it is, what shows that it holds, and what nobody looked at. This is the picture we are working towards."
date = 2027-01-15
draft = true
[taxonomies]
tags = ["verification", "ai-agents", "architecture", "traceability"]
+++

{% <insight> %}
**With AI agents, the question is no longer who writes the code. It is how you know that you got what you asked for.**

- You describe what you want, as a plan. Agents build it.
- The finished product comes with a report. It says for every rule where it is, what shows that it holds, and what nobody
  looked at.
- This is where we want to go. Parts of it work today and parts don't exist yet; the [last table](#what-works-today) says which.
{% </insight> %}

An AI agent can write a program in minutes. Nobody can read it that fast.

Builders solved this long ago. Many people who never meet build one house, because they share one drawing. And
before you get the keys, somebody walks through the rooms with that drawing in hand.

That is how we want to build software in PulseEngine, our open set of tools for it. Behind it are one person and many
AI agents, so the question is our own.

## An evening with wohl, some day

wohl is meant to become our alarm system for the home. Say you want one more thing from it:

> Warn me about water in the cellar too, and tell me within 30 seconds.

**You get a drawing, not code.** An agent turns your sentence into two rules and a change to the plan: one
more sensor, and an arrow that ends at your phone. Before anybody builds, the plan itself is checked. Do the parts fit
together? Can it be done in 30 seconds? Does every arrow end at something that takes the message?

**You say yes.** That is the decision only you can make. From here on, the rules are fixed.

**Agents build it.** Your rule becomes a contract that a proof tool checks, and tests that have to pass. The agent
tries as often as it needs to. It can change its code, but your rule lies outside its fence.

**You get a report.** It could look like this:

| Your rules | |
|---|---|
| Planned | 15 |
| In the product | 15 |
| Proven | 12 |
| Tested | 3 |
| Unclear | 0 |
| Nobody looked at | 0 |
| Slowest alarm, measured | 21 seconds |

The numbers are made up, the questions are not. You didn't have to read any code. You read a plan
and a report, and whoever wants to can follow every line of it down to the bytes.

{% <chain view="whole"> %}{% </chain> %}

## Five ideas that carry it

Several tools will come by, each with one job. You don't have to remember their names, only the ideas.

### 1. The plan is the source

Today the code is the truth, and the drawing on the wall is out of date. We want it the other way round. The plan is a
model in AADL or SysML v2, languages that come from aircraft and cars. It says which parts exist, what they
send each other, how long each may take and where it runs. **spar** reads it, and the more the plan says, the more comes out of it.

Here is a real piece of wohl's plan, and what spar makes from it:

{% <chain view="derive"> %}{% </chain> %}

Change one number in the plan, and the proof changes with it. With 1 millisecond of work, spar
writes a proof that the water task is in time. With 6, it writes a proof that it is late. Lean, an independent
proof checker, accepted both.

The next step is the rule itself: *if the hub receives a water report, the alarm goes out within five
seconds*, written into the plan next to the part it binds. Then the contract and the tests come out of the plan as well.

### 2. It doesn't matter who wrote the code

An agent, a colleague, or a model that comes out next year: if the result is checked, you don't have to trust
the author. What you have to trust is the fence and the checks, and those stay the same for everybody.

{% <chain view="shop"> %}{% </chain> %}

That also makes agents better. A proof tool that says exactly why something is wrong is the best teacher an agent can have.

### 3. One file that all evidence points to

Source code, compiler settings, machine code: evidence usually belongs to one of them, and nobody knows
whether it still holds for the others. We put one file in the middle, in WebAssembly. It is a small machine language with an exact
public definition, and it belongs to no chip maker. Tests, proofs and the signature all refer to
this one file. From there, **kiln** runs it on a computer, or **synth** translates it for a small chip.

### 4. Somebody walks through the house

On a German building site, a *Gewerk* is one trade: the electricians, the plumbers, the roofers. Our trades
exist already: cargo compiles, **meld** joins the parts, **loom** makes the file smaller, synth translates it. What
is missing is the walk with the drawing. That is **gewerk**, our newest tool.

We know why we want it, because it happened to us. wohl had the rule that an alarm must reach a person, and the plan
had an arrow for it. Nobody built the end of that arrow. In two of our four models, spar even
[printed a warning about it](#repeat-it-yourself), one line among more than twenty. Nobody acted on it, and no check turned red. Today, wohl writes its alarm into a log.

{% <chain view="gewerk"> %}{% </chain> %}

[Bazel](https://bazel.build/) and cargo are good at their question: *which files have to be made again?* gewerk asks another one:
*is everything we planned in the product, and nothing else?* For each rule there are three answers. It is in, it was left
out, or we can't tell. "Can't tell" never counts as passed.

{% <note kind="warning"> %}
**Don't rely on wohl to warn you of a water leak yet.** Our [errata page](@/errata.md#wohl-1) says what goes wrong and what to do now.
{% </note> %}

### 5. Fast enough to do it every time

Evidence that takes a night gets made once a month. We want it with every change, and for that no work may be done twice:

{% <chain view="speed"> %}{% </chain> %}

If only a comment changed and the WebAssembly file is the same to the last byte, every proof about that file still holds.
Bazel reuses results in this way too. What we add is that the plan knows which check belongs
to which file. Our goal is under one second when nothing changed.

Engineers at Collins Aerospace call proofs on every change [ProofOps](https://loonwerks.com/publications/hardin2025dasc.html).
Formal
verification [as part of continuous integration](https://arxiv.org/abs/1904.06152) is an older idea. The word is young, and we like it.

## Why this matters beyond our cellar

For the most critical software in an aircraft, people trace every rule down to the machine code. It works, and it costs so
much that hardly anybody else does it. Agents change that sum. Writing a contract, repairing a proof, keeping
links up to date: that is patient work, and a machine can do it at night.

So we think that evidence of this kind can become normal: for a heating controller, a medical device, a drone, or the alarm in
your cellar. And for a small team. It doesn't replace certification, and nothing of ours is certified or qualified. It
means that the evidence is there when somebody asks for it.

What stays with people is the part that was always theirs: to decide what should be built, and which risk is acceptable. No tool
can tell you that you asked for the wrong thing. But it can show you the plan so clearly that you notice.

## Others on the same road

**[INSPECTA](https://loonwerks.com/projects/inspecta.html)** is the closest to us. Collins Aerospace, Carnegie Mellon, Kansas
State, the University of Kansas, Proofcraft, UNSW Sydney and DornerWorks build it under DARPA's PROVERS program. Their rules stand in the
model already, next to the part they bind, and become contracts and tests for Rust code on the seL4 kernel. They also
[showed](https://loonwerks.com/publications/tahat2026dasc.html) what that does for agents. In one example, an infant incubator,
prompts alone got 2 of 42 units verified. With a rule book that a person had approved, it was all 42.

**[Rattle](https://github.com/anthropics/rattle)**, which Anthropic made public in December, goes deeper than we do in one place: a single proof from
the code with its rule down to the bytes of the program.

{% <chain view="rattle"> %}{% </chain> %}

The two fit together well. Rattle can show that a part does what its rule says. The plan shows that the part is there at all. One day, a core
such as our leak monitor could be a Rattle part in a plan like ours.

**[Forge](https://arxiv.org/abs/2606.22413)** sends every failed proof back to the AI as its next instruction; all 15 of its
runs ended verified. **[A group at TU Munich](https://arxiv.org/abs/2608.28156)** works on the way from an interface database to the binary for a light sport
aircraft. **[Eclipse S-CORE](https://eclipse-score.github.io/docs-as-code/main/internals/extensions/source_code_linker.html)** links rules, source
and tests for cars.

We haven't found anybody who joins all of it in the open: the plan as the source, one file for all evidence, and a clear answer for
what was left out. If you know somebody, please tell us.

## What works today

| | Works today | Still to come |
|---|---|---|
| **The plan** (spar, rivet) | checks that parts and times fit, generates code to fill in and deadline proofs, links rules to code and tests | rules written into the model; a message when an arrow leaves the system and nobody is named to take it; deadline proofs for more kinds of plans |
| **The fence** (zwinger, kapsel) | zwinger on Linux; kapsel reads simple commands before they run | zwinger on the Mac beyond a prototype; cargo and git in kapsel |
| **One file** (meld, loom, synth, kiln) | each step runs; loom asks a solver about the functions it changes | meld still [gets some calls wrong](https://github.com/pulseengine/meld/releases/tag/v0.77.0); one proof for the whole step to machine code |
| **The walk** (gewerk) | requirements and a first model, started over New Year | the program, the report, the speed |
| **wohl** | can notice water, frost, bad air and open doors, and writes what it notices into a log | the way to a person, the repair for missed alarms, and the chain in this post |

## How we will know

We want to send one of wohl's programs through the whole chain three times:

1. **Complete.** Every rule has to be found in the finished file.
2. **With the alarm to a person left out.** The report has to name exactly this rule.
3. **With that alarm present, but wrong.** Its test has to fail.

If one of these gives any other result, "can't tell" included, the idea doesn't work in this form, and we'll write that here.

The hardest part is to find a rule again after compilers and optimizers have merged and moved its code. That is what we
work on next. Everything is open, so you can watch, try it, or tell us where we are wrong:
[gewerk](https://github.com/pulseengine/gewerk), [spar](https://github.com/pulseengine/spar),
[wohl](https://github.com/pulseengine/wohl) and [all our tools](@/tools.md).

## Repeat it yourself

The picture of what spar generates, and the warning nobody acted on, come from public files. You need spar 0.51.0 and
wohl at one fixed commit:

```sh
cargo install --locked --git https://github.com/pulseengine/spar --tag v0.51.0 spar
git clone https://github.com/pulseengine/wohl && cd wohl
git checkout dc74a1ffdcb20ac3dbb99277f70a90717dc42cc9

# code, interface and proofs, into a new, empty folder
spar codegen --root Wohl::WohlDev.Deployed --verify all --output ../wohl-generated spar/*.aadl

# the four models
for root in Wohl::WohlDev.Deployed Wohl::WohlEmbedded.Deployed \
            Wohl_Home::StarterHome.Deployed Wohl_Home::StarterHome.DeployedMiniPC; do
  echo "== $root"; spar analyze --root "$root" spar/*.aadl
done
```

The first two models print 21 and 27 warnings, and one of them is the arrow:
`output port 'notification_out' has no outgoing connection`. In the other two, the arrow goes to the edge of the
model, and spar says nothing about it.

For the proof that comes out late, change `0 ms .. 1 ms` to `0 ms .. 6 ms` in both places of `WaterLeakMonitor` in
`spar/wohl_system.aadl`. The Lean file builds on spar's own
[proof base](https://github.com/pulseengine/spar/tree/v0.51.0/proofs). We checked it with Lean 4.29.0-rc6 and
left out two theorems of that base that these proofs don't use. With a wrong number put in by hand, Lean refused the proof.

## Sources and links

**Our tools and pages**

- [gewerk](https://github.com/pulseengine/gewerk): the walk through the house; requirements and a first model so far
- [spar](https://github.com/pulseengine/spar): the plan, its checks and the code made from it
- [wohl](https://github.com/pulseengine/wohl): the alarm system, with the [warning on missed leaks](https://github.com/pulseengine/wohl#readme)
- [All tools](@/tools.md), and how we work: [I decide, the factory checks](/blog/i-decide-the-factory-checks/)

**Others on the same road**

- [INSPECTA: Industrial Scale Proof Engineering for Critical Trustworthy Applications](https://loonwerks.com/projects/inspecta.html), the project page with its papers
- D. Hardin and others, [Automated SysML v2 System Model to Memory-Safe Language Code Generation for Avionics Applications](https://loonwerks.com/publications/hardin2025dasc.html): from the model to Rust, and ProofOps
- A. Tahat and others, [Bridging Natural Language to Verified Implementation](https://loonwerks.com/publications/tahat2026dasc.html): the incubator; 2 and 42 of 42 units are in Table II
- [Rattle](https://github.com/anthropics/rattle), the repository
- R. Wei and others, [Formal-Method-Guided Vibe Coding](https://arxiv.org/abs/2606.22413): Forge and its 15 runs
- N. Schlautmann and others, [From Architecture to Binary](https://arxiv.org/abs/2608.28156): TU Munich, model-based airborne software
- [S-CORE source code linker](https://eclipse-score.github.io/docs-as-code/main/internals/extensions/source_code_linker.html): links from rules to source and tests

{% <note kind="warning"> %}
Everything PulseEngine does is work in progress. Nothing of it is certified or qualified.
{% </note> %}
