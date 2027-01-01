+++
title = "Anyone may propose, a check decides: an old safety idea for AI agents"
description = "How do you let something powerful help you when you can't trust it? Railways, control systems and proof assistants answered that long before AI agents. Now the same idea moves from the product into the way software is made."
date = 2027-01-01
draft = true

[taxonomies]
tags = ["ai-agents", "verification", "process"]
+++

{% <insight> %}
**How do you let something powerful help you when you can't trust it? You let it
propose, and something else decides.** Products have used that idea for decades.
With AI agents it moves into the way software is made: there, too, a machine now
proposes, and faster than people can read.
{% </insight> %}

An AI agent is fast, often brilliant, and sometimes wrong in a way that looks
right. Some people call such a helper an *untrusted proposer*. The words sound
new. The idea is old.

![Above, in the product: a complex controller proposes, a monitor checks, and the command takes effect or something safe takes over. Below, in the development: an AI agent, a person or a team proposes a change, tests, proofs and rules check it, and the change goes in or stays out.](propose-and-check.svg)

## Three old answers

**Railways.** An interlocking is the system that keeps two trains off the same
track. In ELEKTRA, first installed in 1989, one computer channel works out a
command. A second channel, built differently, has to agree that the command is
safe before it takes effect
([ORNL, 2012](https://info.ornl.gov/sites/publications/files/Pub40293.pdf)).
Engineers call such a second channel a *safety bag*.

**Control systems.** In the *Simplex* architecture, as it is usually described
today, a complex controller does the work. A monitor watches it and hands over to
a simple, well-understood controller before things get unsafe. The idea was
developed so that running systems could be upgraded even if the new part has
errors
([SEI, 1995](https://www.sei.cmu.edu/library/a-software-architecture-for-dependable-and-evolvable-industrial-computing-systems/)).
A standard practice written with drones in mind follows the same lines and calls
it *run-time assurance* ([ASTM F3269](https://store.astm.org/f3269-21.html)).

**Mathematics.** Some programs help people to write mathematical proofs and check
them. In one old family of them, called LCF, any helper may search for a proof,
however strange its way is. Only a small set of rules can turn the result into a
theorem
([Gordon](https://www.cl.cam.ac.uk/archive/mjcg/papers/HolHistory.pdf)).
This one is closest to our work with AI: it doesn't matter who found the proof.

The railway's first channel isn't the careless one, by the way. The two are built
differently so that they don't share a mistake. What all three have in common is
that no single part both proposes and decides.

## What changes with AI agents

Checking each other's work in development isn't new either. Safety projects have
long asked for a second person who looks independently. But there, people
proposed and people checked, at about the same speed.

Now a machine proposes: requirements, code, tests, proofs, more in a day than
anybody can read. So what worked between machines in the product has to move into
development. Much of the check has to be a machine too, and it has to sit between
the suggestion and the product.

One thing gets easier there. A drone in the air needs something safe to fall back
to. In development we can usually just say no: the change doesn't go in, and
nothing that runs gets worse. Only a missing repair still has to be made.

We aren't the first to see this. *rulewarden* puts
[run-time assurance around coding agents](https://thanatchon36.github.io/rulewarden/paper/paper.pdf),
and Puxue Tan describes AI, for work that a machine can check, as an
[untrusted generator behind a gate](https://arxiv.org/abs/2610.04084).

## It isn't about AI

Nobody should be trusted just because of who they are. Work by a person, a team
or a model is a claim until something has checked it that could also have said
no.

It also takes a weight off the proposer. Edward A. Lee argues that we can't have
[certainty and intelligence](https://topos.institute/events/topos-colloquium/slides/2024-04-18.pdf)
in the same thing: whoever is certain has nothing left to learn. One way out in
his slides is to limit what the AI may do. We want to do that in development. The
agent may be clever and surprising. The check has to be dull and always the same.

## Three rules we take from it

1. **The proposer never decides.** An agent may say "done". Whether the change
   goes in is not its call, and it may not loosen the check to get through.
2. **The check has to be able to say no.** We plant a mistake and look whether
   the check finds it. Many of our older checks still have to go through this;
   [this list](/tested-checks/) shows how far we are.
3. **The check needs its own view.** If the same agent writes the code and the
   test from the same misunderstanding, both agree, and both are wrong. So the
   test should come from the requirement, not from the code, and best from
   somebody who hasn't seen the code.

## Where it ends

A safety bag asks whether a command is safe, not whether it is the right one.
Our checks have a similar limit. They only know the rules that somebody wrote
down. Whether these are the right rules, and whether one is missing, remains a
question for people. And it goes wrong: our water alarm wohl can miss a leak.
That is the first entry on our new [errata page](/errata/); the other projects
still have to follow.

This is how we want to work in PulseEngine, and we don't keep all three rules
everywhere yet. The next piece is
[gewerk](https://github.com/pulseengine/gewerk), a build tool we have just
started. There are requirements and a first model, but no program yet. It is
meant to compare what was planned with what was really built, and to say no when
the two differ.

The agent proposes. The check can say no. What the check should ask is up to us.
