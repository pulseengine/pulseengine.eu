+++
title = "Getting Started"
template = "docs.html"
description = "Build gale, run its tests and find the module you need"
weight = 1
+++

# Getting started with gale

gale is a set of operating system parts for microcontrollers, written in Rust and compiled through WebAssembly to native code. gust, a small operating system, is built from them; not every part is used in it yet. This page shows how to build and test it, and which module does what.

**Live status:**
[Rust CI](https://github.com/pulseengine/gale/actions/workflows/bazel-tests.yml) ·
[gust on Renode](https://github.com/pulseengine/gale/actions/workflows/gust-renode.yml) ·
[Formal Verification](https://github.com/pulseengine/gale/actions/workflows/formal-verification.yml) ·
[Coverage](https://codecov.io/gh/pulseengine/gale)

## Build and test

```bash
git clone https://github.com/pulseengine/gale
cd gale

# Rust tests
cargo test

# Verus checks (needs Bazel and Nix)
bazel test //:verus_test

# Is the generated plain Rust in plain/ in step with src/?
cargo test --manifest-path tools/verus-strip/Cargo.toml --test gate

# gust as a process on Linux or macOS
cargo xtask hosted two-tenant --result two-tenant.json
```

## Before you use gust

Read the [known faults](https://github.com/pulseengine/gale#readme) at the top of gale's README. They concern the partition switch, the memory protection and the log function, and there is no fixed release yet.

gale is aimed at ASIL D. It is not certified.

## Modules

22 Rust modules are in the Verus target. Verus checks their bodies against their contracts, except the `external_body` functions, which it trusts. A contract can say less than a module's name suggests, so read it in `src/` before you rely on it.

**Scheduling and time**

| Module | What it does |
|--------|--------------|
| executor | runs the tasks of one program and wakes them |
| partition_switch | switches between programs on a fixed plan |
| partition_check | checks a partition table (no user yet) |
| health_monitor | decides what happens after a fault |
| thread | thread states and their transitions |
| priority | bounded priority type |
| wait_queue | waiting threads in priority order |
| systick | SysTick register model (no user yet) |

**Memory protection and faults**

| Module | What it does |
|--------|--------------|
| mpu | checks ARMv7-M memory protection regions |
| mpu_switch | works out the region values for a switch |
| fault_decode | reads the Cortex-M fault registers (no user yet) |
| failsafe_io | decides when outputs have to go to their safe value |
| error | error codes |

**Between tasks**

| Module | What it does |
|--------|--------------|
| sem | counting semaphore (not used by gust yet; runs in the browser demo) |
| mutex | reentrant mutex (not used by gust yet; runs in the browser demo) |
| msgq | message queue |
| event | event flags (not used by gust yet; runs in the browser demo) |

Five more modules, `timeout`, `ring_buf`, `device_init`, `poll` and `pipe`, have no user and have not been checked further since 2026-12-24.

## How the source becomes code

```
src/*.rs          Rust with Verus contracts (single source of truth)
    |
    +---> Verus
    |
    +---> verus-strip ---> plain/src/*.rs (generated plain Rust)
                               |
                               +---> cargo test, Kani, clippy
                               |
                               +---> drivers/, os/gust/ ---> WebAssembly ---> native objects ---> gust

proofs/*.v        Rocq proofs over hand-written models
proofs/lean/      Lean proofs: scheduling theory and models
```

## What is checked

- **Verus** checks contracts on the Rust source. It trusts 8 `external_body` functions and 0 `assume_specification` items (gale @ c9c447f, 2026-12-24).
- **Kani** checks each harness up to its stated bounds, not for all executions: up to 112 harnesses in the main package, and 123 in the driver crates and `os/gust-verdict`.
- **Rocq** has 7 files over hand-written models that are not connected to the Rust code. 6 have no `Admitted`; the seventh, `poll`, consists of `Admitted` stubs.
- **Lean** has 7 files: scheduling theory and abstract models, not implementation proofs.
- **Tests:** `cargo test`, random operation sequences (proptest), fuzzing, and gust images on emulated Cortex-M boards in Renode.

The native code is tested against a reference WebAssembly semantics, not proven equivalent to the source. [Verification Status](/docs/gale/verification/) has the details.

## Traceability

gale keeps requirements, design and test evidence linked with [rivet](https://github.com/pulseengine/rivet):

```bash
rivet validate    # schema and link checks
rivet coverage    # coverage per rule
rivet stats       # artifact counts
```

`rivet validate` reports warnings. Some requirements have no verification measure yet; gale's README lists the kinds of gaps.

## License

Apache-2.0
