+++
title = "The untrusted proposer: an old rule that AI makes visible"
description = "An AI agent is an untrusted proposer: it may suggest anything, and something else decides. That sounds new, but it already holds for people, suppliers and tools. Why it is so, why it has to be, and what changes when the proposer is a machine."
date = 2027-01-01
draft = true

[taxonomies]
tags = ["ai-agents", "verification", "process"]
+++

{% <insight> %}
**An untrusted proposer may suggest anything, and something else decides whether
it counts.** People use the words for AI agents. But good engineering has treated
everybody like this for a long time: colleagues, suppliers, tools. AI didn't
bring the rule. It takes away the excuses for not keeping it.
{% </insight> %}

An AI agent is fast, often brilliant, and sometimes wrong in a way that looks
right. So we let it propose, and we don't let it decide. That makes it an
*untrusted proposer*.

"Untrusted" isn't an insult. It doesn't say that the work is bad. It says that
nothing depends on believing that it is good.

![Above, in the product: a complex controller proposes, a monitor checks, and the command takes effect or something safe takes over. Below, in the development: an AI agent, a person or a team proposes a change, tests, proofs and rules check it, and the change goes in or stays out. The proposers have a dashed border.](propose-and-check.svg)

The dashed border marks the part that nobody has to believe.

## It already holds today

Look at how careful engineering treats those who propose something:

- **People.** In safety projects the author of critical work isn't the only one who
  signs it off. The higher the risk, the more independent the second look has to
  be. That is no judgement on the author.
- **Software from elsewhere.** The standard for medical software, IEC 62304, has a name
  for it:
  *software of unknown provenance*. It may be used. But you have to say what you
  need from it, which version you have, and follow its known problems
  ([Johner Institute](https://blog.johner-institute.com/iec-62304-medical-software/off-the-shelf-software-ots-versus-soup/)).
- **Tools.** In aviation software, a tool that takes over a required step has to
  be qualified if nobody checks what comes out of it
  ([AdaCore](https://learn-latest.adacore.com/booklets/adacore-technologies-for-airborne-software/chapters/standards.html)).
  In short: show that the tool is good enough, or check its result.
- **Parts of the product itself.** In the railway interlocking ELEKTRA, first
  implemented in 1989, one computer channel works out a command, and a second one,
  built differently, has to agree that it is safe
  ([ORNL, 2012, pages 60 and 61](https://info.ornl.gov/sites/publications/files/Pub40293.pdf#page=82)).
  Engineers call that a *safety bag*.
- **Mathematics.** In one old family of proof programs, called LCF, any helper may
  search for a proof, however strange its method. Only a small set of rules can
  turn the result into a theorem
  ([Gordon](https://www.cl.cam.ac.uk/archive/mjcg/papers/HolHistory.pdf)).

These cases differ in many ways. The railway's first channel, for example, is
built with care; there are two so that they don't share a mistake. But in all of
them it isn't enough that the proposer is good.

## Why it is so, and has to be

**You can't see it from the outside.** Wrong work looks like right work. If it
looked wrong, somebody would have fixed it. A good name makes a mistake less
likely, but it doesn't show you the one that is there.

**The author is the wrong one to ask.** Whoever misunderstood the task writes
the work and the test from the same misunderstanding. Both agree, and both are
wrong. That happens to the best people, and it has nothing to do with effort.

**Trust can't be handed on.** I may have known a colleague for twenty years. The person
who stands under the machine doesn't. What you can hand on is what was checked,
how, and with which result.

**Whoever can learn can't be certain.** Edward A. Lee argues that we can't have
[certainty and intelligence](https://topos.institute/events/topos-colloquium/slides/2024-04-18.pdf)
in the same thing: whoever is certain has nothing left to learn. That goes for
people as well as for AI. So don't ask the proposer for certainty. Let it be
clever and surprising, and keep the check dull and always the same.

## What changes with AI

For a long time we could live with exceptions. We knew the author, the change was
small, the evening was late, and somebody said yes. People proposed and people
checked, at about the same speed.

Now a machine proposes requirements, code, tests and proofs, more in a day than
anybody can read. There is no name to trust and no time to read it all. So much of
the check has to become a machine too. Products have worked like this for decades,
with one part that proposes and another that can say no. Now the same pattern
moves into development.

We aren't the first to see this. Thanatchon
Chongmankhong's *rulewarden* puts
[run-time assurance around coding agents](https://thanatchon36.github.io/rulewarden/paper/paper.pdf),
and Puxue Tan describes AI, for work that a machine can check, as an
[untrusted generator behind a gate](https://arxiv.org/abs/2610.04084).

## The mistake I expect most right now

An agent writes the code. It writes the tests too. Somebody reviews the tests, or
another agent does. Everything is green, and that is taken as enough.

It isn't, for three reasons:

- **The tests may only repeat the code.** They show that the code does what it
  does, not that it does what was asked for.
- **A review of the tests sees the tests.** The one that is missing isn't on the
  page.
- **Green doesn't say that red was possible.** A test that can't fail looks
  exactly like one that passed.

What helps:

1. **Write down the expected result first**, from the requirement and before there
   is code. That list is short, and a person can really read it.
2. **Break the code on purpose.** If the tests stay green, they don't check what
   you think.
3. **Ask for the gaps, not for the tests.** Which requirement has no test? Which
   case did nobody think of: too late, empty, twice, switched off in the middle?
   A program can list the requirements without a test; a person looks at the cases.
4. **Add a check of another kind.** A rule that has to hold for every input, a
   proof, a comparison with a second program, a trial on the real device.

Agents can help with all four. But none of the four rests on believing them.

## The AI does it, a person understands it

That is a good rule, and others have written it down.
[Eclipse S-CORE](https://eclipse-score.github.io/process_description/main/process_areas/process_management/guidance/ai_usage_guideline.html),
an open software platform for cars, allows AI. But whoever hands in a change has to
have understood it and must be able to defend it. And what an AI tool puts out
doesn't count as evidence until a person has reviewed it.

Understanding can do something that our tests can't: it notices that we asked for
the wrong thing. But a person who understands a change can still miss the mistake
in it. So we need both, the person and the check. Three things make the
understanding real:

- **Small steps.** What is too big to explain is too big to accept. In S-CORE, a
  committer may turn down AI-assisted work they don't understand, or ask for
  smaller pieces.
- **Your own words.** What was asked for? What is different now? What happens when
  it fails? How do we know? Whoever can only repeat the agent's summary hasn't
  understood it yet.
- **Time for it.** An agent is done in minutes. Understanding takes as long as it
  always did. So a person's time goes to the goal, the risk and the evidence
  first, and machines check as much of the rest as they can.

I don't read every line that our agents write. That is less than S-CORE asks for.
For a product that people's safety depends on, it wouldn't be enough, and nothing
of ours is ready for that use.

## Three rules we take from it

1. **The proposer never decides.** That goes for an agent and for me. And nobody
   may loosen the check to get through.
2. **The check has to be able to say no.** We plant a mistake and see whether the
   check finds it. Most of our checks still have to go through this: on 24 December 2026 we could show it for
   25 of 254 ([list](/tested-checks/)).
3. **The check needs its own view.** The test comes from the requirement, not
   from the code, and from somebody who hasn't seen the code. If that is another
   agent, it starts fresh, gets only the requirement, and is ideally a different
   model. Wherever possible, a program can say no, and no agent
   can overrule it.

## Can you certify that?

Not the agent, and we don't claim it. Nothing of ours is certified or qualified.

A safety standard asks for more than a good result. It wants a plan, evidence for
every requirement, independent checks, and people who answer for it. An agent
can't answer for anything. It can help to produce the evidence, and evidence can
be checked, whoever wrote it. Standards also ask how the work was done and whether
the people were competent. What that means for agents is still open.

That leads to the next question: who checks the checker? If the yes of a tool is
to count, somebody has to show that the tool can be relied on for exactly that. A
planted mistake is a start, but it isn't a qualification. It helps to keep the
checker small, and to have a second one that was built differently.

So if you say that this can't be certified with agents, I'd like to ask you
something: which evidence would you need so that it no longer matters who wrote
the code?

## Where it ends

A safety bag asks whether a command is safe, not whether it is the right one.
Our checks have a similar limit. They only know the rules that somebody wrote
down. Whether these are the right rules, and whether one is missing, remains a
question for people. And things do
go wrong, whatever the cause: our water alarm wohl can miss a leak, so don't rely
on it. That is the first entry on our new [errata page](/errata/); the other projects
still have to follow.

This is how we want to work in PulseEngine, and we don't keep all three rules
everywhere yet. The next piece is
[gewerk](https://github.com/pulseengine/gewerk), a build tool that is meant
to compare what was planned with what was really built, and to say no when the two
differ. We have just started, and there is no program yet.

Everybody may propose: a person, a team, a machine. What counts is whether
something could have said no, and didn't.
