+++
title = "Verification Status"
template = "docs.html"
description = "What gale checks, with which tool, and what remains open"
weight = 2
+++

# Verification status

This page says which tool checks which part of gale, and what a green result does not tell you. It follows gale's README and its [claims ledger](https://github.com/pulseengine/gale/blob/main/docs/safety/verification-honesty.md) at commit c9c447f of 24 December 2026.

## In one paragraph

Verus, Kani, Rocq and Lean check the Rust source and models of it. What runs on the chip is native code that meld, loom and synth produce from WebAssembly. That code is tested against a reference WebAssembly semantics over sampled or finite input ranges. It is not proven equivalent to the source, and no end-to-end verified pipeline is claimed.

## Formal tools {#current-status}

gale's [Formal Verification workflow](https://github.com/pulseengine/gale/actions/workflows/formal-verification.yml) runs these on every pull request, on pushes to main and once a week.

| Tool | What a green run means | What it does not mean |
|------|------------------------|-----------------------|
| Verus | In the 22 modules of the Verus target, the bodies Verus checked satisfy their contracts | That every line is checked: Verus trusts 8 `external_body` functions and 0 `assume_specification` items (gale @ c9c447f, 2026-12-24). The 8 are wrappers around the context switch and memory protection, and array helpers |
| Kani | Each harness holds within its bounds: up to 112 harnesses in the main package, and 123 in the 16 crates under `drivers/` and in `os/gust-verdict` | That the property holds for all executions. Many harnesses assume a bound such as `count <= 20` |
| Rocq | All 7 files are accepted, and 6 of them have no `Admitted` | That the `poll` file is proven: its 22 theorems are `Admitted`, which Rocq accepts without a proof. All files reason about hand-written models, not about the Rust code |
| Lean | The theorems in 7 files check: rate-monotonic bound, priority ceiling, queue ordering and partition supply, and models of the MPU region, SysTick and the ring buffer | Anything about the implementation |

The harness counts are upper limits, counted in the source.

## One property, checked in more than one way

A wakeup sent to a waiting task must not get lost. Verus checks this on the Rust source of gale's task executor, and Rocq on a hand-written model of the same state machine. Kani checks, within bounds, that the scheduler loop leaves no task marked as ready and ends. So a mistake in one of the checks alone is less likely to go unnoticed. None of them is a statement about the compiled binary.

## Tests

| Check | What it does |
|-------|--------------|
| `cargo test` | runs the plain Rust code, with random operation sequences from proptest |
| Second implementations | compare gale's decisions with versions written separately, and with models of POSIX and FreeRTOS behaviour |
| Fuzzing | cargo-fuzz targets for semaphore, mutex, message queue, event and pipe |
| Renode | gust images on emulated Cortex-M boards |
| Coverage | Rust line coverage, published on [Codecov](https://codecov.io/gh/pulseengine/gale) |

Miri does not run in CI. You can run it with `bazel test //:miri_test`.

## Without a user

The modules `timeout`, `ring_buf`, `device_init`, `poll` and `pipe` have no user and have not been checked further since 2026-12-24.

## What changed in December 2026

On 24 December 2026 gale ended its Zephyr support and removed 34 modules that nothing else used. Of the 135 trusted functions this page used to name, 127 were in those modules. Older figures on this site or in blog posts describe gale before that date.
