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

## From clever to clever

The usual answer to all this is: the AI does it, and a person has to understand
it. Eclipse S-CORE, an open software platform for cars, has it
[as a rule](https://eclipse-score.github.io/process_description/main/process_areas/process_management/guidance/ai_usage_guideline.html).
Whoever hands in a change must have understood it and be able to defend it. What an
AI tool puts out doesn't count as evidence until a person has reviewed it.

That sounds safe. I think it is yesterday's way of thinking. We had a clever
author, and now we add a clever reader. A second look finds things, so it isn't
worthless. But we only go from clever to clever, and at the end there is still
nothing but somebody who believes that it's right.

How far that carries, we can look up:

- In [an experiment](https://people.eecs.berkeley.edu/%7Edaw/papers/coderev-essos13.pdf),
  30 developers reviewed a small web application with seven known security holes.
  Nobody found more than five. About one in five found none.
- OpenSSL protects a large part of the internet, and experts have read it for
  decades. In January 2026 it published twelve security holes, and
  [a company that searches with AI](https://aisle.com/blog/aisle-discovered-12-out-of-12-openssl-vulnerabilities)
  had found all twelve. Some go back to 1998.
- Mozilla fixed [271 bugs](https://hacks.mozilla.org/2026/05/behind-the-scenes-hardening-firefox/)
  in one Firefox release that an AI model had found. Among the published examples
  are bugs that are 15 and 20 years old.
- SQLite is one of the most thoroughly tested programs there is. It has about
  [590 times as much test code](https://www.sqlite.org/testing.html) as code. In
  two months it got more than 600 bug reports, most of them found by AI. Most are
  harmless, a few are serious. Until then, people had written all of its code by
  hand. Since December the team
  [uses agents too](https://www.sqlite.org/news.html), because it sees no other way
  to keep up.

Good people had read that code, and many of them understood it. The mistakes were
there all the same. SQLite shows one more thing: even very many tests leave gaps,
and a different kind of search finds them.

SQLite's agents may only propose, by the way. People review every patch and put it
in. For now I think that's right. I just don't think that it can stay the main
protection, when 600 reports come in two months.

A clever AI as the reader isn't the answer either. The project curl
[ended its rewards for security reports](https://daniel.haxx.se/blog/2026/01/26/the-end-of-the-curl-bug-bounty/)
because of a flood of bad AI reports; since 2025, fewer than one report in twenty
had been real. At Mozilla it worked because the AI had to build a test that shows
the bug. That is the step that counts: from clever to something that nobody can
talk round.

So what is left for the person? Everything that a check can't know. What do we
want? What must never happen? Which risk do we accept? And is this check any good?
That I have to understand. Reading line by line what a machine has written is not
where safety comes from.

We aren't there yet. Today's safety standards ask for reviews by people, and
whoever builds such a product has to do them. Nothing of ours is ready for that
use. But I'd rather put my time into better checks than into more reading.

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
