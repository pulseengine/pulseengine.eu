+++
title = "Products"
description = "One stack, three systems. gale is the library OS at the bottom, relay the stream services above it, and on top sit falcon for flight, wohl for the home and warte, the factory's own control tower."
template = "products.html"
page_template = "product.html"
sort_by = "weight"

[[extra.figures]]
art = "stack"
caption = "One stack: gale and gust at the base, relay's stream services above, and three systems on top. The factory's own control tower, warte, runs on the same relay as the drone and the home."

[[extra.also]]
name = "warte"
kind = "the factory's control tower"
text = "The control tower of the factory that builds all of this: CI status for every repository, the runner queue and the agent registry. Its telemetry is framed and sealed with relay."
url = "https://github.com/pulseengine/warte"
more = "Repository"
+++

## One stack, three systems

The products are not three separate projects. They are one stack. At the
bottom, **gale** and its mini-OS **gust** are a library OS built from verified
components. Above it, **relay** provides stream services: typed stream
components, a port of NASA's cFS services, CCSDS framing and sealed telemetry.
On top run three systems: **falcon**, relay's flight stack; **wohl**, home
supervision; and **warte**, the control tower of the factory that builds all
of them.

<!-- product:figure:1 -->

That last layer is deliberate. The factory runs on what it builds, so a
weakness in the stack can show up in the factory's own operations. This is
the "antifragile on purpose" idea: use your own tools, let the tools build and
check themselves, and add stress on purpose
([I decide, the factory checks](@/blog/2026-12-02-i-decide-the-factory-checks.md#antifragile-on-purpose)).

## What this stack can already do

- **Write once, run four ways.** gale's components run as Zephyr kernel
  primitives, as dissolved native code on Cortex-M silicon, as WebAssembly in
  the browser and hosted on Linux and macOS ([gale](@/products/gale.md)).
- **Compose systems from typed streams**, with machine-checked proofs of
  specific safety properties: Verus, Kani, Rocq and Lean, each on named parts
  ([relay](@/products/relay.md)).
- **Serve flight, home and the factory from one base.** falcon's components,
  wohl's six monitors and warte's telemetry are all built on relay
  ([wohl](@/products/wohl.md),
  [warte's dependencies](https://github.com/pulseengine/warte/blob/main/Cargo.toml)).
- **Run the factory on what it builds.** warte frames and seals its telemetry
  with relay's `relay-ccsds` and `relay-sec`, and it hands each agent session
  its short-lived GitHub token and carries the decision inbox
  ([how the factory works](@/blog/2026-12-02-i-decide-the-factory-checks.md)).
  Like every product here, its main branch has required checks.

Every product is pre-1.0: nothing has flown and nothing is certified, and each
page says what is proven and what is only tested ([Evidence](@/evidence.md)).

<!-- products:cards -->

## The integrator {#integrator}

**[jess](https://github.com/pulseengine/jess)** takes relay's falcon flight
stack toward real hardware. It is an evidence-as-code hub: rivet artifacts and
a spar model of the hardware (AADL, an architecture modelling language),
exercised by a Bazel firmware chain that runs in Renode emulation. Its open
work is binding the driver traits relay defines to the peripherals of a
Pixhawk 6X-RT flight controller.
