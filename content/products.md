+++
title = "Products"
description = "The systems built on PulseEngine by the same factory as the tools: relay for flight software, gale for an RTOS kernel, wohl for home supervision. Each one says what its proofs cover and what they do not."
template = "page.html"
+++

The products are systems built with the tools, by the same agent sessions and
with the checks each repository requires. The text below follows each README;
the README is the source when the two differ.

{% <note kind="warning"> %}
Everything here is **work in progress**. None of the products is certified,
and none is ready for production use. Where a product says *verified*, it
names the property and the engine; anything not named is not covered.
{% </note> %}

## relay {#relay}

Flight software as WebAssembly components. relay has two layers. The first is
a port of NASA cFS apps and core services. The second is a multicopter control
cascade: an invariant extended Kalman filter, geometric attitude control, an
active disturbance rejection inner loop and the mixer. falcon, the flight stack, joins
the two. Together they fly autonomous waypoint missions in Gazebo Harmonic
simulation and run bare-metal on an emulated Cortex-M. relay has not run on
hardware yet; the remaining gaps are on that side.

What the proofs cover: Verus contracts on the cFS-derived mission crates, Kani
bounded model checking on their engines, Rocq models of several engines and of
the sine and cosine approximations, and Lean for the Lyapunov algebra and the
worst-case timing composition. The control cascade has no Verus target, the
estimator is property-tested, and MC/DC coverage of the composed pipeline is
0 of 2713 so far, because witness cannot yet drive the stream exports. relay's
README lists what each covers.

[relay on GitHub](https://github.com/pulseengine/relay#verification)

## gale {#gale}

A Rust reimplementation of the Zephyr RTOS kernel primitives: semaphores,
mutexes, queues and the scheduler. It is not certified and is aimed at ASIL-D.
The same primitives also compile to WebAssembly and are turned into native code
for a microcontroller by meld, loom and synth.

What "verified" means for gale is set out in its
[claims ledger](https://github.com/pulseengine/gale/blob/main/docs/safety/verification-honesty.md),
and the short version is this. Verus checks contracts on the Rust source of
most kernel modules. Some functions, and a few whole modules, are trusted
rather than checked, and the README names them. Rocq proves properties of
abstract models, not of the Rust itself: ten files are fully proven, the
scheduler file is partial, and the poll and thread-lifecycle files are stubs
with admitted proofs. Lean covers scheduling theory over abstract models. The
native code that the WebAssembly pipeline (meld, loom, synth) produces is
tested against a reference semantics, not proven equivalent, so an end-to-end
verified pipeline is not claimed.

[gale on GitHub](https://github.com/pulseengine/gale)

## wohl {#wohl}

Home supervision built on relay. Sensor nodes stream typed readings to a hub, a
Raspberry Pi (the README also names an STM32H7). The hub runs one monitor component each for water
leaks, temperature, air quality, doors and windows, and power, and an alert
dispatcher that deduplicates, rate-limits and delivers. The system is modelled
in AADL, in its spar/ directory, and its requirements are traced with rivet.

What is checked: every monitor core is `no_std`, has no allocator, and is
checked by Kani bounded model checking in CI. Verus proves the dedup and
rate-limit invariants on a model of the alert dispatcher, not on the code
itself. Releases of the hub ship cosign-signed
checksums and SLSA build provenance.

[wohl on GitHub](https://github.com/pulseengine/wohl#verification)

## See also

- [How it works](@/how-it-works.md): how the products and the tools are built.
- [Evidence](@/evidence.md): what is measured, with sources and dates.
