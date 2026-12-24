+++
title = "Checks we have tested"
description = "The required checks in PulseEngine's repositories that have found a fault we planted on purpose, each with the fault, the date and the public run."
template = "tested-checks.html"
+++

A required check decides whether a change may go in. A check that never fails
is no help, so we test the checks too: we run the check's command on a copy
with a fault planted on purpose and look whether it fails. This page lists the
required checks for which we can show that today.

<!-- checks:count -->

"Not on this list" does not mean that a check is broken. One planted fault does
not prove that a check finds every fault. And these runs show the check's
command failing on a copy, not the check going red on a pull request.

The linked runs are green, because finding the planted fault is what they
expect. The name after each link is what to search for in the run's log.

<!-- checks:list -->

GitHub deletes the logs of a run after some time, usually 90 days. After that a
link here no longer shows the result, and the check has to be tested again.

The rule behind this is point 4 of [How we work with AI](/ai-policy/).
