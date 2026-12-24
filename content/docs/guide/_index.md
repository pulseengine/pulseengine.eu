+++
title = "Guide"
description = "How PulseEngine's tools work together — from architecture to compliance"
template = "docs-section.html"
sort_by = "weight"
weight = 1
+++

PulseEngine is not one tool. It is a set of tools that solve different parts of the same problem: building safety-critical software where every decision is traceable, every transformation is verified, and the compliance evidence generates itself.

This guide walks through the ecosystem using real examples — how we use these tools to build [relay](https://github.com/pulseengine/relay) (flight software) and [gale](https://github.com/pulseengine/gale) (operating system parts for microcontrollers). Not hypothetical. What we actually do.

## The problem

You are building software that goes into a car, an aircraft, a medical device. Standards require you to show that requirements trace to architecture, architecture traces to design, design traces to tests, and tests trace to evidence. When something changes, the chain must update. When an auditor asks, the evidence must be there.

Today most teams maintain this chain manually — spreadsheets, ALM databases, documents that drift from the code. AI agents are now producing code faster than anyone can update the tracking. The gap between velocity and traceability is growing.

## How the ecosystem closes it

**1. Model the architecture** — [spar](/docs/spar/) parses your system architecture in AADL or SysML v2. Before you write code, it validates scheduling feasibility, resource budgets, latency bounds, connectivity. It generates WIT interfaces and Rust code skeletons from the model. If the architecture is unsound, you know before the first line of implementation.

**2. Build the components** — [rules_wasm_component](https://github.com/pulseengine/rules_wasm_component) builds the WebAssembly components from the generated code via Bazel — hermetic, reproducible, multi-language.

Then [meld](https://github.com/pulseengine/meld) fuses multiple components into a single core module. This is not simple concatenation — it is a five-stage compiler pipeline (parse, resolve, merge, adapt, encode) with its own formal verification:

- **Rocq proofs** — 13,330 lines of Coq across 28 files. 357 closed proofs, zero admitted. The spec layer defines a forward simulation between composed and fused execution. The merge proofs establish that index remapping is injective, complete, and bounded across all six Wasm index spaces. Memory layout is proved sequential and disjoint. The adapter spec proves lift/lower roundtrip for all primitive value types.
- **STPA safety analysis** — losses, hazards, unsafe control actions, controller constraints, and loss scenarios managed as rivet artifacts. The control structure covers the full pipeline: parser, resolver, merger, adapter generator, and encoder.
- **Verus pilot** — SMT verification beginning with the merger's core index operations.

The proof-to-code ratio is 1.62× — more lines of proof than implementation. The [proof status](/docs/meld/proof-status/) documents exactly what is proved, what has placeholder proofs, and what the known model gaps are.

[loom](https://github.com/pulseengine/loom) then optimizes the fused module, [synth](https://github.com/pulseengine/synth) transcodes to native ARM if needed. [sigil](https://github.com/pulseengine/sigil) signs every transformation.

**3. Verify everything** — Not just formal proofs. A verification pyramid with independent layers that reinforce each other. This is the pyramid [gale](/docs/gale/) builds toward. Not every module has every layer:

- **Verus** — SMT/Z3 requires/ensures contracts on the Rust source, checked for all inputs. Functions marked `external_body` are trusted rather than checked, and gale's [verification-honesty ledger](https://github.com/pulseengine/gale/blob/main/docs/safety/verification-honesty.md) lists them.
- **Rocq** — machine-checked proofs of invariants over hand-written abstract models. They are not connected to the Rust, and one Rocq file, `poll`, still consists of `Admitted` stubs.
- **Lean 4** — mathematical proofs over models: rate-monotonic utilization bounds, the priority ceiling protocol, priority-queue ordering and partition supply. They are about the theory, not about the Rust.
- **Kani** — bounded model checking that explores every reachable state within the harness's stated bounds.
- **Differential testing** — a second implementation of a primitive, written separately, is compared with gale's decisions. Models of POSIX and FreeRTOS behaviour check whether the stated properties also hold there.
- **Property-based testing** — proptest generates random operation sequences and verifies invariants hold.
- **Fuzzing** — fuzz targets for the core primitives, such as semaphore, mutex, message queue and event.
- **Emulation** — Renode runs gust images on emulated Cortex-M boards.
- **Reference models** — small functions, written separately, are compared with gale's decisions over small enumerated input ranges. It is a test, not a proof.

Each layer catches different classes of bugs. Formal proofs catch logical errors. Differential testing catches implementation drift. Fuzzing catches edge cases. Together they form a verification surface that no single technique achieves alone.

**4. Trace to evidence** — [rivet](/docs/rivet/) manages the traceability chain as YAML files in git. Requirements link to architecture decisions, which link to design, which link to tests, which link to commits. `rivet validate` checks the graph on every commit. A broken link fails the build. No spreadsheets.

**5. Ship compliance** — `rivet export` generates the compliance report as a build artifact. Every release publishes its own evidence. See them live at [/reports/](/reports/). The auditor gets a URL, not a binder.

## How gale uses this

[gale](https://github.com/pulseengine/gale) is a set of operating system parts for microcontrollers, written in Rust and compiled through WebAssembly to native code: scheduling, memory protection settings, fault handling, semaphores, mutexes, message queues, event flags and drivers. gust, a small operating system, is built from them; not every part is used in it yet. The [gale docs](/docs/gale/) show how to build it and list the modules.

**How it verifies:**

Not every module gets every layer. The semaphore gets most of them:

- Verus checks the contracts of give and take on the Rust source
- Rocq proves properties of an abstract semaphore model
- Kani bounded-checks the logic for small counts and limits, 20 at most
- Differential tests compare a second implementation with gale's decisions
- Proptest generates random give/take/reset sequences
- Fuzzing throws adversarial inputs at the API

This is not "we ran the proofs once." This is layered verification where each technique catches what the others miss.

**How it traces:**

rivet tracks requirements, design decisions, and verification results. The STPA safety analysis — losses, hazards, unsafe control actions, controller constraints, loss scenarios — is managed as rivet artifacts. Some requirements have no verification measure yet; gale's README lists the kinds of gaps.

**The honest status:**

Verus, Kani, Rocq and Lean run in gale's Formal Verification workflow on every pull request, on pushes to main, and weekly; Miri does not. A green run is not "all proven". Rocq accepts `Admitted`, and the `poll` file consists of such unproven theorems, while Verus runs with a declared trusted base of `external_body` functions. The proofs are about the source, and the native code synth produces from it is differentially tested, not proven equivalent. The tests (cargo test and gust images on Renode) also run in CI. The [verification status](/docs/gale/verification/) says what is checked, what is tested, and where the gaps are.

gale is targeting ASIL-D. The verification infrastructure exists because it has to.

## How relay uses this

[relay](https://github.com/pulseengine/relay) is a set of flight-software components for WebAssembly, inspired by NASA's cFS. It carries formal proofs of specific safety properties, not of the whole system. Verus checks contracts on the Verus source of the cFS mission-layer crates (the shipped engines are separate copies, 3 of 16 of them held to that source by a check), Kani model-checks the per-cycle output bounds and error handling of their engines, Rocq proves properties of models of five of those engines, and Lean proves the attitude controller's Lyapunov algebra and the WCET composition. The estimator in the control cascade is property-tested, not proven, and MC/DC on the composed flight pipeline is 0 of 2713 branches until the coverage harness can drive its stream export ([relay#202](https://github.com/pulseengine/relay/issues/202)). It uses the same ecosystem:

- spar models the flight software architecture
- The pipeline builds and signs the components
- Verus, Rocq and Lean run as CI checks on pull requests that touch the crates or proofs, and Kani runs in the merge queue
- rivet traces requirements to implementation

relay applies the same tools and the same traceability to aerospace that gale applies to automotive.

## Next steps

To understand individual tools in depth:

- **[rivet reference](/docs/rivet/)** — schemas, CLI, architecture, how traceability validation works
- **[spar reference](/docs/spar/)** — AADL compliance, analysis passes, VS Code integration
- **[gale reference](/docs/gale/)** — modules, verification status, safety analysis

To see it in action:

- **[Blog](/blog/)** — deep dives into verification, traceability, and design decisions
- **[Compliance reports](/reports/)** — live evidence generated by rivet on every release
- **[GitHub](https://github.com/pulseengine)** — all source code
