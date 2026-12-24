+++
title = "gale"
description = "Operating system parts for microcontrollers, in Rust and WebAssembly"
template = "docs-section.html"
sort_by = "weight"
weight = 40
+++

**Security notice:** Zephyr support in gale has ended, and there will be no fixed release. Don't use gale with Zephyr: use an unmodified Zephyr v4.4.3 or newer, without gale. [What to do](https://github.com/pulseengine/gale/security/advisories/GHSA-j67m-4x4j-7q6m)

## What it is for

gale is a set of operating system parts for microcontrollers: task scheduling, memory protection settings, fault handling, semaphores, mutexes, message queues, event flags and hardware drivers. They are written in Rust and compiled through WebAssembly to native code. gust, a small operating system, is built from them; not every part is used in it yet. No WebAssembly runtime ships on the device.

The parts are aimed at safety-critical use. gale is not certified and is work in progress.

## How to use it

```sh
git clone https://github.com/pulseengine/gale
cd gale

# Run the Rust tests
cargo test

# Check the Verus contracts (needs Bazel and Nix)
bazel test //:verus_test

# Run gust's two-program test as a process on Linux or macOS
cargo xtask hosted two-tenant --result two-tenant.json
```

To look first without installing anything, open the [browser demo](https://pulseengine.github.io/gale/). It runs gale's semaphore, message queue, mutex and event decisions as WebAssembly.

gale is not published as a library; build it from the repository. [Getting Started](/docs/gale/getting-started/) lists the modules.

## Where it runs

- **Bare-metal Cortex-M:** gust is the operating system, in test programs today. It runs on a small native layer that gives access to hardware registers and interrupts.
- **Browser:** the decision functions run as a WebAssembly module.
- **Linux and macOS:** gust's partition switch runs in one host process, in a test with two hand-written native stand-ins for the programs.

## How it connects

- **meld, loom and synth:** fuse the WebAssembly components, optimize them and transcode them to native code
- **spar:** holds the board and chip facts in an AADL model, from which gale generates constants, memory layouts and interfaces
- **rivet:** keeps requirements, design and test evidence linked
- **Verus, Kani, Rocq and Lean:** check the source and models of it; [Verification Status](/docs/gale/verification/) says what each one covers

## Limits

- Read the [known faults](https://github.com/pulseengine/gale#readme) at the top of gale's README before you use gust. They concern the partition switch, the memory protection and the log function, and there is no fixed release yet.
- The checks are about the Rust source and abstract models. The native code is tested against a reference WebAssembly semantics, not proven equivalent.
- Verus trusts 8 `external_body` functions and 0 `assume_specification` items (gale @ c9c447f, 2026-12-24) without checking them.
- gale no longer supports Zephyr. The last release with that support is v0.10.0.

## Reference

- [Getting Started](/docs/gale/getting-started/): modules, build and tests
- [Verification Status](/docs/gale/verification/): what is checked, what is not
- [What gale covers](/docs/gale/coverage/): the parts today, and what became of the Zephyr table
- [Safety Analysis](/docs/gale/safety/): STPA analysis of March 2026, from before Zephyr support ended
