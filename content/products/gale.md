+++
title = "gale"
description = "gale is an OS core with machine-checked decision logic that you use like a library: as drop-in Zephyr kernel primitives, as dissolved native code on bare-metal Cortex-M silicon, as WebAssembly in the browser, and, with stand-in tenants today, hosted on Linux and macOS."
weight = 2

[extra]
kind = "OS core"
art = "gale"
card = "One OS core with machine-checked decision logic, used four ways: drop-in Zephyr kernel primitives, dissolved native code on Cortex-M silicon, WebAssembly in the browser, and hosted on Linux and macOS with stand-in tenants today."
status = "Pre-1.0 (v0.10.0). Aimed at ASIL D, not certified."
status_short = "Pre-1.0 · on silicon, ASIL D targeted, not certified"

[[extra.figures]]
art = "gale-four"
caption = "One set of components, four ways to run. Zephyr and bare metal run gale's own code today; the browser runs gale's verified decision functions plus the kiln-async scheduler; the hosted port uses native stand-in tenants today."

[[extra.figures]]
art = "gale-dissolve"
caption = "The breadth node (v0.3.0): four driver components fused into one native object with 0 bytes of data and bss. Its only trusted imports are read32, write32 and poll."
+++

## One OS core, four ways to run

gale's components are written once in Rust, with the decision logic of the
kernel primitives and drivers machine-checked within a published trusted base,
and compiled to whatever the target needs: Zephyr's C ABI,
WebAssembly, or native code dissolved from WebAssembly. You take the parts you
need, like a library. In gale's own terms that is three modes, primitives
inside Zephyr, the OS itself on bare metal and a library OS on a host, and
the browser is a fourth way to run the same core. Each leg below says which
parts it runs today.

<!-- product:figure:1 -->

- **Zephyr, today.** gale's Rust decision functions take over the logic of
  Zephyr's kernel primitives, through thin C shims. With them in place, 146 of 147 upstream kernel test suites pass,
  and the one failure fails upstream too
  ([v0.9.0 notes](https://github.com/pulseengine/gale/blob/main/docs/releases/v0.9.0-notes.md)).
- **Bare metal, today.** Dissolved code runs on STM32F100 and STM32G474
  silicon: the watchdog driver on both boards, the ADC driver and the
  meld-fused four-driver object on the F100, and a benchmark function whose
  cycle counts were measured on the boards
  ([silicon results](https://github.com/pulseengine/gale/tree/main/os/gust/silicon)).
- **Browser, today.** A WebAssembly module of about 5 KB runs gale's
  verified decision functions for semaphores, message queues, mutexes and
  events (waiting on events is checked with Kani, not proven in Verus),
  together with the kiln-async scheduler, which is not a verified gale
  primitive, plus small unverified demo apps
  ([try it](https://pulseengine.github.io/gale/),
  [source](https://github.com/pulseengine/gale/tree/main/os/gust/browser)).
- **Linux and macOS, today with stand-ins.** The POSIX port is built to host
  gust as one host process. Today it runs the two-tenant containment pair:
  gale's verified partition switch drives `mprotect`, with native stand-in
  tenants, in CI on Linux (x86-64 and aarch64) and macOS (arm64). Next:
  the real dissolved object, and [zwinger](https://github.com/pulseengine/zwinger)
  running its decision core as a tenant of the POSIX port, in a host process
  gale ships (decided in
  [gale#579](https://github.com/pulseengine/gale/issues/579)).

## Where gale is today

**Four drivers, one object.** meld fuses the components, loom optimizes them
and synth transcodes them to native ARM code. On the breadth node, GPIO,
timer, SPI and UART come out as a single object with 0 bytes of data and
bss, and the only native code it imports is `read32`, `write32` and `poll`.

<!-- product:figure:2 -->

### Today

- **Ten thin-seam drivers at rivet status `verified`**: GPIO, timer, SPI,
  I2C, CAN, ADC, DAC, PWM, watchdog and DMA (as an ownership hand-off). Each
  has Kani harnesses on its decision logic and a Renode gate that checks the
  register effects. DMA
  has its own three-atom seam: program, barrier and interrupt poll. Evidence:
  [`artifacts/gust_os_roadmap.yaml`](https://github.com/pulseengine/gale/blob/main/artifacts/gust_os_roadmap.yaml).
- **Dissolved code on silicon, measured.** The dissolved `gust_mix` returns
  bit-identical results to native LLVM code over its input range [0,2047], and
  costs more cycles. On an STM32G474 (Cortex-M4) it takes 42 cycles against
  29, 1.448 times, with synth 0.40
  ([RESULTS-g474re](https://github.com/pulseengine/gale/blob/main/os/gust/silicon/RESULTS-g474re.md)).
  On an STM32F100 (Cortex-M3) it took 45 against 26, 1.73 times, with synth
  0.15 ([RESULTS-f100](https://github.com/pulseengine/gale/blob/main/os/gust/silicon/RESULTS-f100.md)).
  The DWT cycle counter on the boards measured both; neither has been re-run
  on the current synth pin.
- **The dissolved watchdog drives real hardware.** The same dissolved driver
  object arms the hardware watchdog on both boards, and it resets them
  ([F100](https://github.com/pulseengine/gale/blob/main/os/gust/silicon/RESULTS-wdg-f100.md),
  [G474](https://github.com/pulseengine/gale/blob/main/os/gust/silicon/RESULTS-wdg-g474re.md)).
  The firmware moves between the two families by swapping the target model
  alone (`VER-TARGET-IWDG-001`).
- **Dropping privilege stops an escape, on silicon.** On the G474 a privileged
  tenant can switch the MPU off and write a denied address. Unprivileged, the
  same tenant cannot reach the MPU's control register and takes a fault
  ([RESULTS-unpriv-g474re](https://github.com/pulseengine/gale/blob/main/os/gust/silicon/RESULTS-unpriv-g474re.md)).
- **A two-tenant containment probe.** In the probe image tenant A drops itself
  to unprivileged mode and writes toward tenant B's memory. With MPU regions
  programmed the write faults; in a control built without regions it lands. A
  required check runs this on a Renode Cortex-M3 model and another runs a
  related probe on QEMU, each with a control that must fail. As a
  demonstrator, it also ran on NUCLEO-WB55RG silicon for
  [v0.9.0](https://github.com/pulseengine/gale/blob/main/docs/releases/v0.9.0-notes.md),
  without CI.
- **A typed OS interface.** `gust:os` is a single capability world that apps
  import (time, log, task spawn and channels), at rivet status `verified`;
  time, log and spawn are tested end to end on QEMU (`REQ-OS-SYSCALL-001`).

### Next

- Unprivileged tenants in general (`REQ-OS-UNPRIV-001`); today tenant code
  still runs privileged outside the probe image, so gust is not yet a
  multi-tenant OS.
- The POSIX port hosting the real dissolved object instead of stand-ins.
- The failsafe I/O path on the STM32F100 of a Pixhawk 6X-RT
  ([gale#573](https://github.com/pulseengine/gale/issues/573)), being built on
  a branch.
- An RT1176 target for the Pixhawk 6X-RT
  ([gale#572](https://github.com/pulseengine/gale/issues/572)).
- An EL2 monitor port, with partition tables generated from one spar model
  (decided in [gale#574](https://github.com/pulseengine/gale/issues/574)).
- Migratable tenants: WebAssembly loaded at run time into an on-device kiln
  interpreter, admitted only after a signature check (proposed,
  `REQ-OS-RUNTIME-LOAD-001`).
- gust 1.0: a signed multi-tenant OS on silicon (`REQ-OS-RELEASE-001`).

## Three things to remember

1. **Drivers are Rust components, Kani-checked on the source and dissolved
   to native code.** Each driver's hand-written native seam is two or three
   atoms. The native code is tested (register effects on Renode and silicon),
   not proven equivalent, and the meld, loom and synth chain is trusted, not
   verified.
2. **It runs on real silicon today, measured.** Cycle counts, watchdog resets
   and privilege faults come from physical STM32 boards, not only emulators.
3. **The checks are built to fail.** gale's key gates carry planted bad
   inputs that must turn them red, and the claims ledger says what is proven
   and what is tested.

Proofs are on the source and on abstract models, within a named trusted
base; the dissolved native code is tested (differential runs and
register-effect gates), not proven equivalent; Renode results are evidence about the model, not silicon. What is
proven and what is tested:
[docs/safety/verification-honesty.md](https://github.com/pulseengine/gale/blob/main/docs/safety/verification-honesty.md).

## How it is built with PulseEngine

- **Pipeline.** [meld](https://github.com/pulseengine/meld) fuses,
  [loom](https://github.com/pulseengine/loom) optimizes and
  [synth](https://github.com/pulseengine/synth) transcodes: the dissolve line
  that gust runs on.
- **Proofs.** Verus contracts on the Rust source of the kernel primitives,
  with a published trusted base,
  Rocq and Lean on abstract models, Kani on the driver decision cores.
- **Traceability.** ASPICE V-model artifacts validated by
  [rivet](https://github.com/pulseengine/rivet), with a V-closure check in CI.
- **Gates.** `main` has 31 required checks. They include the Verus, Kani, Rocq
  and Lean proof jobs, an axiom audit of the compiled proof objects, a check
  that the claims ledger matches the measured trusted base, and the Renode and
  QEMU containment probes.
- **Model.** Board facts live in a spar (AADL) target model. A CI gate fails
  any peripheral address outside the blocks the model defines; hand-written
  addresses inside those blocks are still allowed, and removing them is
  planned (`REQ-TARGET-MODEL-002`). The watchdog firmware already takes its
  addresses from the generated constants.
- **Release.** v0.10.0 carries checksums signed keyless with cosign, a
  CycloneDX SBOM and a compliance report.

## Evidence

- The roadmap with every driver's requirement and verification record:
  [`gust_os_roadmap.yaml`](https://github.com/pulseengine/gale/blob/main/artifacts/gust_os_roadmap.yaml).
- Silicon results: the
  [silicon directory](https://github.com/pulseengine/gale/tree/main/os/gust/silicon),
  with the cycle benchmarks, the watchdog runs, the privilege probe and the
  [MPU probe](https://github.com/pulseengine/gale/blob/main/os/gust/silicon/RESULTS-iso-fault-g474re.md).
- The containment probe: the
  [recorded verdict words](https://github.com/pulseengine/gale/blob/main/os/gust/renode-test/two_tenant.expected),
  the [image source](https://github.com/pulseengine/gale/blob/main/os/gust/src/bin/gust_two_tenant.rs),
  the [gust Renode workflow](https://github.com/pulseengine/gale/actions/workflows/gust-renode.yml),
  the [kill-criteria workflow](https://github.com/pulseengine/gale/actions/workflows/kill-criteria.yml)
  and the [gust hosted workflow](https://github.com/pulseengine/gale/actions/workflows/gust-hosted.yml).
- What each port declares:
  [bare metal](https://github.com/pulseengine/gale/blob/main/ports/host/baremetal/platform.toml)
  and [POSIX](https://github.com/pulseengine/gale/blob/main/ports/host/posix/platform.toml).
- The scope of every claim: the
  [claims ledger](https://github.com/pulseengine/gale/blob/main/docs/safety/verification-honesty.md)
  and the trusted base as
  [JSON](https://pulseengine.github.io/gale/trusted-base.json).
- The proof jobs: the
  [Formal Verification](https://github.com/pulseengine/gale/actions/workflows/formal-verification.yml)
  workflow.
- The compliance report for v0.10.0: browse it from the
  [reports page](@/reports/_index.md), or download the
  [archive](https://github.com/pulseengine/gale/releases/download/v0.10.0/gale-v0.10.0-compliance-report.tar.gz).
- On this site: the [gale docs](@/docs/gale/_index.md) and
  [Dissolving the OS](@/blog/2026-07-08-dissolving-the-os.md).

## Try it

The fastest look needs no install: the
[browser demo](https://pulseengine.github.io/gale/).

```sh
git clone https://github.com/pulseengine/gale
cd gale
cargo test                                                 # the primitives, without Verus
cargo xtask hosted two-tenant --result two-tenant.json     # the POSIX containment pair
```

The Renode two-tenant run is `drivers/run-two-tenant.sh`; it needs
`renode-test` on `PATH` and the synth version pinned through varve. The silicon
runs are scripted under `os/gust/silicon/`. The proofs need Bazel and Nix:
`bazel test //:verus_test`.

## Status

Pre-1.0 and work in progress: the latest release is v0.10.0
(30 September 2026). gale is aimed at ASIL D and is not certified.
