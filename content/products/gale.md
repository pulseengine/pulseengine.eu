+++
title = "gale"
description = "gale is the operating system of the PulseEngine platform, built from machine-checked parts: Zephyr's kernel primitives reimplemented in Rust with proofs on their source, and gust, a mini-OS whose drivers are WebAssembly components with Kani-proven logic, dissolved to native code behind a native seam of a few atoms. Dissolved gust code runs on real Cortex-M silicon today; MPU-isolated tenants and a hosted POSIX port are next."
weight = 2

[extra]
kind = "operating system"
art = "gale"
figure = "gale-dissolve"
figure_caption = "The breadth node (v0.3.0): four driver components fused into one native object with no SRAM. Its only trusted imports are read32, write32 and poll."
figure2 = "gale-containment"
figure2_caption = "Renode model, not silicon. The same two-tenant image is built twice. With MPU regions programmed, tenant A's write into tenant B faults. In the control built without regions, the same write lands."
card = "An OS built from verified components: Zephyr's kernel primitives in Rust with proofs on the source, and gust, whose drivers are WebAssembly dissolved to native code. Ten drivers verified, dissolved code measured on two silicon families."
status = "Pre-1.0 (v0.10.0). Aimed at ASIL D, not certified."
status_short = "Pre-1.0 · on silicon, ASIL D targeted, not certified"
+++

## The vision

An operating system built from verified components. Each driver and kernel
service is written once as a WebAssembly component, its decision logic is
machine-checked, and the whole node is dissolved to native code, so no
runtime ships and the native code you must trust shrinks to a seam of a few
atoms. The same components run in a browser, on a host and on a
microcontroller.

## Where gale is today

**Four drivers, one object.** meld fuses the components, loom optimizes them
and synth transcodes them to native ARM code. On the breadth node, GPIO,
timer, SPI and UART come out as a single object with 0 bytes of data and
bss, and the only native code it imports is `read32`, `write32` and `poll`.

<!-- product:figure -->

### Today

- **Ten verified thin-seam drivers**: GPIO, timer, SPI, I2C, CAN, ADC, DAC,
  PWM, watchdog and DMA (as an ownership hand-off). Each has Kani harnesses on
  its decision logic and a Renode gate that checks the register effects. DMA
  has its own three-atom seam: program, barrier and interrupt poll. Evidence:
  [`artifacts/gust_os_roadmap.yaml`](https://github.com/pulseengine/gale/blob/main/artifacts/gust_os_roadmap.yaml).
- **Dissolved code on silicon, measured.** On an STM32F100 (Cortex-M3) the
  dissolved `gust_mix` takes 45 cycles against native LLVM's 26, 1.73 times,
  with identical results over its whole input range
  ([RESULTS-f100](https://github.com/pulseengine/gale/blob/main/os/gust/silicon/RESULTS-f100.md)).
  On an STM32G474 (Cortex-M4) the ratio is 2.00 to 2.21 times, also
  bit-identical
  ([RESULTS-g474re](https://github.com/pulseengine/gale/blob/main/os/gust/silicon/RESULTS-g474re.md)).
  Both counts come from the DWT cycle counter.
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
  related probe on QEMU, each with a control that must fail. It also ran once
  on NUCLEO-WB55RG silicon for
  [v0.9.0](https://github.com/pulseengine/gale/blob/main/docs/releases/v0.9.0-notes.md),
  without CI.
- **A typed OS interface.** `gust:os` is a single capability world that apps
  import (time, log, task spawn and channels), at rivet status `verified`
  (`REQ-OS-SYSCALL-001`).
- **A POSIX port.** The same two-tenant containment pair runs as a process on
  Linux (x86-64 and aarch64) and macOS (arm64) in CI, with native stand-in
  tenants.
- **Zephyr parity.** With gale's Rust primitives in place of Zephyr's C, 146 of
  147 upstream kernel test suites pass, and the one failure fails upstream too
  ([v0.9.0 notes](https://github.com/pulseengine/gale/blob/main/docs/releases/v0.9.0-notes.md)).
- **In a browser.** gale's components and the gust scheduler
  [run in a browser tab](https://pulseengine.github.io/gale/).

<!-- product:figure2 -->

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
  (proposed in [gale#574](https://github.com/pulseengine/gale/issues/574)).
- Migratable tenants: replaceable tenants hosted on the device by a dissolved
  kiln.
- gust 1.0: a signed multi-tenant OS on silicon (`REQ-OS-RELEASE-001`).

## Three things to remember

1. **Drivers are verified WebAssembly dissolved to native code.** Their
   decision logic is Kani-proven on the source, and the native part you must
   trust is a few atoms.
2. **It runs on real silicon today, measured.** Cycle counts, watchdog resets
   and privilege faults come from physical STM32 boards, not only emulators.
3. **The checks are built to fail.** gale's gates carry planted bad inputs
   that must turn them red, and the claims ledger says exactly what is proven
   and what is tested.

Proofs cover models and the stripped source, not every shipped byte; Renode
results are evidence about the model, not silicon. What is proven and what is
tested:
[docs/safety/verification-honesty.md](https://github.com/pulseengine/gale/blob/main/docs/safety/verification-honesty.md).

## How it is built with PulseEngine

- **Pipeline.** [meld](https://github.com/pulseengine/meld) fuses,
  [loom](https://github.com/pulseengine/loom) optimizes and
  [synth](https://github.com/pulseengine/synth) transcodes: the dissolve line
  that gust runs on.
- **Proofs.** Verus contracts on the Rust source of the kernel primitives,
  Rocq and Lean on abstract models, Kani on the driver decision cores.
- **Traceability.** ASPICE V-model artifacts validated by
  [rivet](https://github.com/pulseengine/rivet), with a V-closure check in CI.
- **Gates.** `main` has 31 required checks. They include the Verus, Kani, Rocq
  and Lean proof jobs, an axiom audit of the compiled proof objects, a check
  that the claims ledger matches the measured trusted base, and the Renode and
  QEMU containment probes.
- **Model.** Board facts live in a spar (AADL) target model, and the firmware
  takes its peripheral addresses from the generated constants.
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
