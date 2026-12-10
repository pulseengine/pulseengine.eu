+++
title = "Products"
description = "One stack, three systems. gale is the OS core at the bottom, used like a library; relay's stream services are designed to run on it; and on top sit falcon for flight, wohl for the home and warte, the factory's own control tower."
template = "products.html"
page_template = "product.html"
sort_by = "weight"

[[extra.figures]]
art = "stack"
caption = "One stack: gale and gust at the base, relay's stream services above, and three systems on top, with the architecture modelled in spar around it. relay is designed to run on gale; the factory's own control tower, warte, uses the same relay project as the drone and the home."

[[extra.also]]
name = "warte"
kind = "the factory's control tower"
text = "The control tower of the factory that builds all of this: CI status for every repository, the runner queue and the agent registry. Its telemetry is framed with relay's CCSDS codec and, on its newer QUIC transport, sealed with relay-sec."
url = "https://github.com/pulseengine/warte"
more = "Repository"
+++

## One stack, three systems

The products are not three separate projects. They are one stack. At the
bottom, **gale** and its mini-OS **gust** are an OS core with machine-checked
decision logic, used like a library. **relay**, designed to run on it,
provides stream services: typed stream components, a port of NASA's cFS
services, CCSDS framing and sealed telemetry.
On top run three systems: **falcon**, relay's flight stack; **wohl**, home
supervision; and **warte**, the control tower of the factory that builds all
of them.

<!-- product:figure:1 -->

**Modelled in [spar](https://github.com/pulseengine/spar).** gale, relay
(including falcon), wohl, warte and jess carry AADL architecture models:
gale's [`targets/`](https://github.com/pulseengine/gale/tree/main/targets),
relay's [`spar/`](https://github.com/pulseengine/relay/tree/main/spar),
wohl's [`spar/`](https://github.com/pulseengine/wohl/tree/main/spar),
warte's [`architecture/`](https://github.com/pulseengine/warte/tree/main/architecture)
and jess's [`hardware/`](https://github.com/pulseengine/jess/tree/main/hardware).

**What the models drive today.** gale and jess generate code from their AADL
models, and a required check fails on any drift. relay runs spar analysis and
interface generation in CI. warte's architecture and fleet views read spar's
model export.

**Next.** Every product repository generates its interfaces from its model
and gates on drift, starting with relay, wohl and jess.

That last layer is deliberate. Part of the factory runs on what it builds:
warte frames its telemetry with relay's CCSDS codec, so a weakness there shows
up in the factory's own operations. This is
the "antifragile on purpose" idea: use your own tools, let the tools build and
check themselves, and add stress on purpose
([I decide, the factory checks](@/blog/2026-12-02-i-decide-the-factory-checks.md#antifragile-on-purpose)).

## What this stack can already do

- **Write once, run four ways.** gale's components run as Zephyr kernel
  primitives, as dissolved native code on Cortex-M silicon, as WebAssembly in
  the browser (the decision functions) and hosted on Linux and macOS (with
  stand-in tenants today) ([gale](@/products/gale.md)).
- **Compose systems from typed streams**, with machine-checked proofs of
  specific safety properties: Verus, Kani, Rocq and Lean, each on named parts
  ([relay](@/products/relay.md)).
- **Serve flight, home and the factory from one base.** falcon's components,
  wohl's hub and four of its six monitor cores, and warte's telemetry all use
  relay
  ([wohl](@/products/wohl.md),
  [warte's QUIC transport](https://github.com/pulseengine/warte/blob/main/src/hub/quic.rs)).
- **Use the stack in the factory.** warte frames its telemetry with relay's
  `relay-ccsds`, seals it with `relay-sec` on its newer QUIC transport, hands each agent session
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
