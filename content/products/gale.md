+++
title = "gale"
description = "Rust reimplementations of the Zephyr RTOS kernel primitives, with machine-checked proofs on parts of the source, for embedded engineers who need to know exactly what is proven and what is only tested."
weight = 2

[extra]
kind = "RTOS kernel"
art = "gale"
figure = "gale-containment"
figure_caption = "Renode model, not silicon. The same two-tenant image is built twice. With MPU regions programmed, tenant A's write into tenant B faults. In the control built without regions, the same write lands."
card = "Zephyr kernel primitives rewritten in Rust, with Verus contracts on the source. gust, its smallest OS, stops one tenant's write into another in a probe image on a Renode Cortex-M model."
status = "Pre-1.0 (v0.10.0). Aimed at ASIL D, not certified."
status_short = "Pre-1.0 · ASIL D targeted, not certified"
+++

## What it is

gale rewrites the Zephyr RTOS kernel primitives in Rust, across the kernel
surface: semaphores, mutexes, condition variables, message queues, pipes,
timers, memory slabs and the scheduler. They build into Zephyr in place
of the C originals. The same primitives also compile to WebAssembly. meld fuses,
loom optimizes and synth transcodes that WebAssembly into native ARM code
("dissolving" it), so no runtime ships. The result is **gust**, gale's smallest
operating system: a tiny native shim that owns memory-mapped I/O, interrupts
and the partition switch, with the rest built from WebAssembly.

## What it does today

**Zephyr's own tests.** With gale replacing the C code, the upstream Zephyr
kernel test suites run on QEMU (Cortex-M3, and MPS2/AN385 with an MPU). gale's
semaphore tests also run in Renode on three boards: Cortex-M4F, Cortex-M33 and
Cortex-R5.

**A two-tenant containment probe.** On a Renode 1.17.0 Cortex-M3 model, gust
runs a two-tenant WebAssembly module that synth has transcoded to native code.
gale's partition switch programs MPU regions for the two tenants. In the probe
image, tenant A drops itself to unprivileged mode and then writes to tenant
B's memory. gust does not yet run tenants unprivileged in general
([REQ-OS-UNPRIV-001](https://github.com/pulseengine/gale/blob/main/docs/releases/v0.10.0-notes.md)
is open), so this is not a multi-tenant OS. The switch carries Verus
contracts. Its hardware-facing wrappers are `external_body`, so their
contracts are trusted, not checked, and the result also trusts the pinned
synth not to emit an instruction that leaves unprivileged mode. With the
regions programmed, the write faults and the image reports `0x600D1145`. The
negative control is the same image built without regions. There the write
lands in B, and the image reports `0xBADD1145`. A required CI check builds
both arms and holds them to these recorded words on every change that touches
them.

<!-- product:figure -->

**What that run is evidence of.** Renode is evidence about the model, not
about silicon. gale records where the model differs: Renode enforces the MPU
for unprivileged accesses but ignores the bit that governs privileged ones,
which is one reason tenant A drops privilege before the write. The bare-metal
port declares fault containment, not authority containment: an unprivileged
tenant is meant to be unable to write outside its regions, but it can still
make every request the port exposes. Today that holds only in the probe image,
where the tenant drops privilege itself.

**The same check, three more ways.**

- On QEMU, a required check runs an MPU fault probe next to a planted control
  that grants the denied range. The control has to fall through, so a check
  that cannot fail would show.
- The POSIX port runs the same containment pair on Linux (x86-64 and aarch64)
  and macOS (arm64). It uses page protection and native stand-in tenants, not
  the dissolved object.
- On silicon, the two-tenant pair has run once, on a NUCLEO-WB55RG bench board
  for v0.9.0: with regions programmed the write faulted, and without them it
  landed in B. That was a demonstrator on one part, built with an older synth,
  and no CI covers it. Dissolved code also runs on STM32F100, WL55 and G474RE
  boards.

**In a browser.** gale's components and the gust scheduler also
[run in a browser tab](https://pulseengine.github.io/gale/), as WebAssembly.

**Coming, without dates:** the POSIX port running the real dissolved object,
and two-tenant containment re-run on silicon from the current toolchain.

## What the proofs cover, and what they do not

The proofs are on the **source**. gale's [claims
ledger](https://github.com/pulseengine/gale/blob/main/docs/safety/verification-honesty.md)
sets out the full scope. In short:

- **Verus (SMT)** checks contracts on the Rust source; gale counts 39
  modules. Verus trusts the contract of a function marked `external_body`
  without checking its body. There are
  135 `external_body` functions and 2 `assume_specification` items in its
  trusted base. Five modules (ipc, net_buf, pm, mmu and usage) are entirely
  `external_body`, so nothing in them is checked. The job does not pass
  `--no-cheating`, the flag that would reject these trusted items.
- **Rocq** proves invariants of 10 hand-written abstract models with no
  admitted steps. These models are not connected to the Rust code. Three
  further files (scheduler, poll and thread lifecycle) hold 64 `Admitted`
  statements, proof steps assumed rather than proven.
- **Lean** covers scheduling theory: the rate-monotonic bound for small task
  counts, the priority ceiling protocol and priority-queue ordering, and
  models of MPU regions, ring buffers and atomics. It does not prove the
  implementation.
- **Kani** model-checks bounded harnesses. Most kernel harnesses hold only up
  to the bound they assume.
- **One property on two proof tracks.** The gust executor never loses a
  wakeup. Verus proves this on the source, trusting the `external_body` seam
  that dispatches each task, and Rocq proves it on a model. Bounded Kani
  harnesses on the Rust executor loop check other properties, such as a poll
  round draining every ready task.
- **The shipped native code is tested, not proven.** Code dissolved by meld,
  loom and synth is checked against a reference WebAssembly semantics by
  differential tests over sampled or finite input ranges. No proof shows that
  dissolving preserves the source's semantics.

## How it is built with PulseEngine

- **Pipeline.** [meld](https://github.com/pulseengine/meld) fuses the
  components, [loom](https://github.com/pulseengine/loom) optimizes them and
  [synth](https://github.com/pulseengine/synth) transcodes them to native ARM
  code: the dissolve line that gust runs on.
- **Traceability.** ASPICE V-model artifacts validated by
  [rivet](https://github.com/pulseengine/rivet), with a V-closure check in CI.
- **Gates.** 31 required checks on `main`. They include the Verus, Kani, Rocq
  and Lean proof jobs and an axiom audit that reads the compiled proof objects.
  One check pins the 64 admitted Rocq statements to a ledger and fails if
  any file gains an admit or a new file is admitted. Another fails when the
  claims ledger stops matching the measured trusted base. Others run the
  Renode and QEMU containment arms above.
- **Model.** A CI job checks that every committed AADL model parses with the
  pinned [spar](https://github.com/pulseengine/spar).
- **Release.** v0.10.0 carries checksums signed keyless with cosign, a
  CycloneDX SBOM and a compliance report.

## Evidence

- The scope of every claim: the [claims
  ledger](https://github.com/pulseengine/gale/blob/main/docs/safety/verification-honesty.md),
  and the trusted base as machine-readable
  [JSON](https://pulseengine.github.io/gale/trusted-base.json).
- The compliance report for v0.10.0: browse it from the [reports
  page](@/reports/_index.md), or download the
  [archive](https://github.com/pulseengine/gale/releases/download/v0.10.0/gale-v0.10.0-compliance-report.tar.gz)
  from the release.
- The proof jobs: the [Formal
  Verification](https://github.com/pulseengine/gale/actions/workflows/formal-verification.yml)
  workflow.
- The two-tenant run: the [recorded verdict
  words](https://github.com/pulseengine/gale/blob/main/os/gust/renode-test/two_tenant.expected),
  the [image
  source](https://github.com/pulseengine/gale/blob/main/os/gust/src/bin/gust_two_tenant.rs),
  and the [gust Renode
  workflow](https://github.com/pulseengine/gale/actions/workflows/gust-renode.yml)
  that runs both arms.
- The QEMU probe and its planted control: the [kill-criteria
  workflow](https://github.com/pulseengine/gale/actions/workflows/kill-criteria.yml).
  The POSIX pair: the [gust hosted
  workflow](https://github.com/pulseengine/gale/actions/workflows/gust-hosted.yml).
- What each port declares: [bare
  metal](https://github.com/pulseengine/gale/blob/main/ports/host/baremetal/platform.toml)
  and
  [POSIX](https://github.com/pulseengine/gale/blob/main/ports/host/posix/platform.toml).
- On silicon: the [v0.9.0 release
  notes](https://github.com/pulseengine/gale/blob/main/docs/releases/v0.9.0-notes.md)
  (the two-tenant pair on the WB55), the [MPU probe on the
  G474RE](https://github.com/pulseengine/gale/blob/main/os/gust/silicon/RESULTS-iso-fault-g474re.md)
  and the [cycle
  benchmarks](https://github.com/pulseengine/gale/blob/main/os/gust/silicon/README.md).
- On this site: the [gale docs](@/docs/gale/_index.md) and
  [Dissolving the OS](@/blog/2026-07-08-dissolving-the-os.md).

## Try it

```sh
git clone https://github.com/pulseengine/gale
cd gale
cargo test                            # the primitives, without Verus
cargo xtask hosted two-tenant --result two-tenant.json    # the POSIX containment pair
```

The Renode two-tenant run is `drivers/run-two-tenant.sh`. It needs
`renode-test` on `PATH` and the synth version pinned through varve. The proofs
need Bazel and Nix: `bazel test //:verus_test`. The fastest look needs no
install at all: the [browser demo](https://pulseengine.github.io/gale/).

## Status

Pre-1.0 and work in progress: the latest release is v0.10.0
(30 September 2026). gale is aimed at ASIL D and is not certified.
