+++
title = "How we work with AI"
description = "PulseEngine's AI policy: the same rules for people and AI agents, evidence instead of trust in the author, checks that have been seen to fail, and people who decide and take responsibility."
template = "page.html"
aliases = ["/ai/"]
+++

We build everything with AI, on purpose. We want to know what AI agents can
really do today, and where they fail. You only find that out by building real
things with them: tools, proofs, a water alarm, the flight software for a drone.
So PulseEngine is both, research and product, and we publish what we learn, the
failures too.

AI agents write most of our code and many of our texts. That is why our rules
are about evidence, not about who typed something.

1. **We don't ask who or what wrote it.** Person or AI: output is a claim until
   something has checked it.
2. **The same rules for everyone.** They hold for us, for our agents and for
   you. We ask for nothing we don't do ourselves.
3. **A change comes with a check that could have failed.** It is red without
   the change and green with it.
4. **We check the checks too.** We plant a fault on purpose, and the check has
   to find it, for the right reason. A check that has never been red is no
   evidence yet.
5. **People decide.** They set the goal, choose what is accepted and say which
   risk is acceptable. They are responsible for what we publish.
6. **We say what isn't checked,** and we publish our mistakes.
7. **In other projects, their rules apply.**

## Where we are with this {#today}

Rule 4 is our rule for new and changed checks. Many older checks have not been
tested with a planted fault yet. We are working through them;
[Checks we have tested](/tested-checks/) shows how far we are.

A planted fault shows that a check can fail. It doesn't show that the check
looks for the right thing. For that we use many different planted faults, a
second reader who hasn't seen the work before, and in the end a person's
judgement.

## If you want to contribute {#contribute}

Use any tool you like. In the pull request, say what changes, which check shows
it, and what you did not check. If there is no fitting check, say so; we'll
look for one together. Security problems go through the private way described in
our [security policy](https://github.com/pulseengine/.github/blob/main/SECURITY.md),
not into a public issue.

How this works day to day, with the numbers, is on
[How it works](/how-it-works/).
