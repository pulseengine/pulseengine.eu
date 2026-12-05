+++
title = "Products"
description = "Three systems built with PulseEngine, in three domains: flight software, an RTOS kernel and home supervision. Each one shows what the factory produces, with the evidence linked and the gaps stated."
template = "products.html"
page_template = "product.html"
sort_by = "weight"
+++

The tools are the factory, and the products are what it builds. Each product
has its own repository and release line. Each one goes through the same loop
as the tools, described on [How it works](@/how-it-works.md). Required checks
decide whether a change merges. rivet traces requirements to their evidence and
reports the gaps. The latest release of each one ships checksums signed with
cosign.

Each product page answers the same six questions: what it is and who it is
for, what it does today, how it is built with PulseEngine, where the evidence
is, how to try it, and what state it is in. Every product is pre-1.0 and work
in progress. The pages say what is measured, what is only tested and what is
still to come.

## The integrator {#integrator}

**[jess](https://github.com/pulseengine/jess)** takes relay's falcon flight
stack toward real hardware. It is an evidence-as-code hub: rivet artifacts and
a spar model of the hardware (AADL, an architecture modelling language),
exercised by a Bazel firmware chain that runs in Renode emulation. Its open work is binding the driver traits relay
defines to the peripherals of a Pixhawk 6X-RT flight controller.
