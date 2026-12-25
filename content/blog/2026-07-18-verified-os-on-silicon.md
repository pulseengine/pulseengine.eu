+++
title = "An OS from WebAssembly components, composed to 3.5 KB"
description = "gust is a small RTOS — a cooperative scheduler, the classic primitives (semaphore, mutex, message queue, event), and device drivers — built entirely from verified WebAssembly components. They don't run on a runtime; they compose at build time into native code. A first image, a demo app with the decision logic of three primitives, takes about 3.5 KB. Here's how it fits together."
date = 2026-07-18
draft = false
ready = true
[taxonomies]
tags = ["wasm", "embedded", "verification", "how-it-works"]
+++

{% <insight> %}
`gust` is a small operating system — a cooperative scheduler, the classic RTOS
primitives (semaphore, mutex, message queue, event), and device drivers — and every
part of it is a **verified WebAssembly component**. Those components don't run *on* a
wasm runtime. They **compose at build time into native code**. A first image, a demo app
with the decision logic of three primitives, takes **about 3.5 KB** and gives the same
answer in a Cortex-M3 emulator as on wasmtime. The only thing you have to *trust*
underneath is a **~77-line native shim**. Here's how it fits together.
{% </insight> %}

## The stack

Every part of `gust` is a verified wasm component, composed by
[meld](https://github.com/pulseengine/meld) and lowered to native code over one trusted
native base: a thin capability seam and a ~77-line shim. That is the design. In v0.2 the
fused image covers the demo app and three primitives; the scheduler is compiled natively.

An **app** component imports the `gale:kernel` interfaces (`sem`, `msgq`, `mutex`,
`event`). A **gale-kiln** component *exports* them — that's the OS itself:
[kiln](https://github.com/pulseengine/kiln)'s cooperative scheduler over
[gale](https://github.com/pulseengine/gale)'s verified kernel primitives. The
**drivers** import only the thin `gust:hal/mmio` capability — the hardware-abstraction
seam, two functions wide. Each piece is built and verified on its own, with real sizes
and real proofs (Kani is a bounded model checker for Rust; Verus/Rocq where noted):

| component | flash | imports / exports | proven (Kani unless noted) |
|---|---|---|---|
| `gale-app-demo` | ~0.6 KB | imports `gale:kernel/*` | the app's own logic |
| `gale-kiln` (scheduler + primitives) | ~1.2 KB | **exports** `gale:kernel/*` | semaphore shipped (Verus + Rocq); rest in progress |
| `uart-thin` | 254 B | `gust:hal/mmio` + `irq` | RX-decision FSM over all 2³² status words |
| `dma-own` | 218 B | + `dma` resource | ownership FSM, 6/6 (access-iff-owned, barrier-pairing, …) |
| `gpio-thin` | 490 B | `gust:hal/mmio` | 4/4 (bounded, injective, mode-safe) |
| `timer-thin` | 212 B | `gust:hal/mmio` | 3/3 (wrap-safe deadline across u32 wrap) |
| `spi-thin` | 494 B | `gust:hal/mmio` | 6/6 (exclusive-bus, no-lost-byte, …) |
| `i2c-thin` | 992 B | `gust:hal/mmio` | 7/7 (ACK-all-but-last, phase-gating, …) |
| `adc-thin` | 754 B | `gust:hal/mmio` | 7/7 (channel-bounds, read-after-EOC, …) |

## Drivers over a two-function seam

The design idea is the driver row. Each driver is *verified wasm* that imports **only**
`gust:hal/mmio` — two functions, `read32` and `write32`. A GPIO driver is 490 bytes of
Kani-proven logic over **two** trusted primitives, not 490 bytes you trust; adding a
driver adds **zero new trusted atoms**.

So the trusted native base stays small and fixed — a **~77-line Rust shim** with a
**four-atom trusted base**: MMIO read, MMIO write, IRQ poll, and DMA transfer
(`dma_program` + `dma_barrier`, the one atom that hands off a buffer). That's the whole
thing you trust; the uart-only breadth node needs only three. Everything else (scheduler,
IPC, every driver) is meant to be verified wasm above the line.

## How it composes

Composition happens at build time — two typed components in, one native image out:

{% <mermaid> %}
flowchart TB
  app["gale-app-demo · ~0.6 KB<br/>imports gale:kernel/*"]
  kiln["gale-kiln · ~1.2 KB<br/>exports gale:kernel/*"]
  fused["meld fuse → one component<br/>single shared memory"]
  opt["loom · inline across seam + strip<br/>→ 240 B core module"]
  obj["synth compile → cortex-m3<br/>→ 668 B .text"]
  img["link + ~77-line native TCB<br/>~3.5 KB image · links under an 8 KB SRAM map"]

  app ==> fused
  kiln ==> fused
  fused ==> opt ==> obj ==> img

  classDef ours fill:#242836,stroke:#6c8cff,color:#e1e4ed;
  classDef base fill:#161922,stroke:#4ade80,color:#e1e4ed;
  class app,kiln,fused,opt ours
  class obj,img base
{% </mermaid> %}

Upstream of `meld` it's separate components with typed WIT worlds. `meld` resolves the
app's imports of the `gale:kernel` interfaces against gale-kiln's exports into **one
self-contained component** with a single shared linear memory;
[loom](https://github.com/pulseengine/loom) then inlines across that now-internal seam,
so [synth](https://github.com/pulseengine/synth) compiles what is effectively **one flat
core module**. That last step is where the Component Model earns its keep: once the seam
is internal, the canonical-ABI adapters and now-unreachable code strip away — the
interface boundary costs *nothing* in the shipped image (it's how ~1.8 KB of input
components fall to a 240-byte core). The result has **no runtime underneath it at all**:
668 bytes of composed code in a ~3.5 KB image. That image holds the demo app and the
decisions of the semaphore, message queue and mutex. The scheduler and the drivers are
not in it.

## Does the native code still do what the wasm did?

The demo answers in one number. `run-demo()` runs a fixed sequence of semaphore,
message-queue and mutex decisions and returns a bitfield; the correct answer is **53** (`0b110101` —
would-block, increment, full). It returns **53** both ways: under `wasmtime` (the
component composition, on a host) and as native code on an **emulated Cortex-M3** (qemu).
The kill-criterion is blunt: *either side
≠ 53 falsifies the dissolve.*

Two honest notes. This is a **differential equivalence check against a reference
semantics — not a proof of translation**: the component *logic* is verified
(Verus/Rocq/Kani), but that the native code matches the wasm is *tested* bit-for-bit,
not proven.

What ran on all three chips is one function, the mixer `gust_mix`. Its results match native
LLVM code for every input from 0 to 2047, and it takes **1.73×** the time on a Cortex-M3
(STM32F100), **1.45×** on a Cortex-M4 (Nucleo G474RE) and **1.84×** on RISC-V (ESP32-C3).
On the G474RE, gust's natively compiled scheduler also drove a dissolved engine-control
function for 5,000 ticks.

## What it buys

The shape of the trust: **verified logic all the way up, a tiny fixed native base at the
bottom, no runtime in between.** A new peripheral is a new verified-wasm driver over the
same two-function seam — it doesn't grow what you trust, and because the components
dissolve to native, it adds no runtime layer.

## The architecture, and where it's headed

v0.2 is a deliberate rung, not the destination. The **North Star is a general
multi-tenant verified OS**: mutually-distrusting components on one chip, each fenced into
its own MPU region (Memory Protection Unit — the hardware that traps out-of-bounds
access), each holding only the capabilities it's granted — all over the same thin TCB.
Here is that v1.0 target, and how far it is today:

{% <mermaid> %}
flowchart TB
  t["tenants · mutually-distrusting, MPU-isolated"]
  seam["gust:os · one typed syscall seam<br/>time · log · spawn · channel · io"]
  os["kiln scheduler + gale primitives<br/>semaphore closed · rest in progress"]
  drv["drivers over gust:hal/mmio<br/>uart · dma today · gpio timer spi proven"]
  tcb["~77-line native TCB · 4 atoms<br/>+ MPU regions (v0.5)"]
  hw["Cortex-M3 / M4"]
  t -.-> seam
  seam -.-> os
  os ==> drv
  drv ==>|"read32 · write32"| tcb
  tcb ==> hw

  classDef shipped fill:#242836,stroke:#4ade80,color:#e1e4ed;
  classDef planned fill:#161922,stroke:#8b90a0,stroke-dasharray:5 3,color:#b6bac8;
  class os,drv,tcb,hw shipped
  class t,seam planned
{% </mermaid> %}

*Green exists today (v0.2 — the composition, uart + dma, the semaphore); the composition
runs in an emulator.
Dashed is planned: the `gust:os` syscall seam (v0.4) and mutually-distrusting tenants
under MPU (v0.5). The trusted base and its two-function seam never change as the stack
grows.*

The path there is a ladder, honest about where each rung stands:

- **v0.1 — a primitive, fully closed** *(shipped).* The semaphore, proven end-to-end
  (Verus + Rocq + Kani) and tested on hardware.
- **v0.2 — the composition** *(shipped — everything above).* A demo app and the decisions
  of three primitives, fused into one native image, running in an emulator.
- **v0.3 — driver breadth** *(drivers proven; fusing).* GPIO, timer, SPI as
  verified-wasm drivers over the same seam (Kani 4/4, 3/3, 6/6); four of them fuse into
  one ~2.4 KB node at **three** trusted atoms and 0 SRAM — the thin-seam model
  generalizing past uart + dma.
- **v0.4 — the `gust:os` seam.** Replace ad-hoc imports with one typed syscall world:
  `time`, `log`, `spawn`, `channel`, `io`. The I/O is an **io_uring-shaped
  submit/completion queue** — *composed, not invented*, from parts already proven
  (`gale:kernel/msgq` for the rings, kiln for the executor, the driver seam for the
  device, `dma-own`'s `own<buffer>` — an ownership-typed buffer handle — for registered
  buffers), with the "valid until complete"
  buffer lifecycle enforced by the Component-Model type system instead of tracked at
  runtime.
- **v0.5 — isolation.** Two mutually-distrusting components in one image, each in its
  own MPU region; a faulting tenant faults instead of corrupting a sibling — hardware
  enforcement, not a trusted check. One property of the region *arithmetic* is already proven (below);
  the on-silicon programming is blocked on [synth carrying multiple memories to distinct
  native bases](https://github.com/pulseengine/synth/issues/404).
- **v1.0 — the OS, cut.** The whole composition, signed, booting the *same* components
  on Cortex-M3 and Cortex-M4.

The invariant that makes the ladder tractable is the one from the driver row: **it
grows without growing the trusted base.** Every new capability is verified wasm over
the same two-function seam; MPU isolation is hardware, not new trusted code. The
kill-criterion is literally an `nm` atom-count check — the day a *new* native bridge
atom appears, the milestone fails.

### Isolation, honestly

The v0.5 rung is where "verified OS" has to be most careful about proven versus planned.
Today gale ships an **ARMv7-M MPU region check** (`src/mpu.rs`): power-of-two sizing, a
32-byte minimum, base-alignment, and — the subtle one, from a hazard analysis finding —
that `base + size` can't wrap the address space and silently defeat isolation. Verus
proves that last property, the one in the `ensures` line:

```rust
pub fn validate_region(base: u32, size: u32) -> (result: bool)
    ensures result ==> base as int + size as int <= u32::MAX as int,
{
    if size == 0 { return false; }
    let power_of_two = (size & (size - 1)) == 0;
    let min_size     = size >= MIN_REGION_SIZE;          // 32 bytes on ARMv7-M
    let aligned      = (base & (size - 1)) == 0;
    let no_overflow  = base.checked_add(size).is_some(); // UCA U-6: base+size must not wrap
    power_of_two && min_size && aligned && no_overflow
}
```

That mirrors Zephyr's `mpu_partition_is_valid()` line for line — but read it honestly:
it's a check of the region *arithmetic*, with one property proven. It does not yet *program* an MPU
register or *trap* a faulting tenant on silicon. That step — one MPU region per component
memory, reprogrammed on context switch — is the v0.5 TCB work, and it's blocked on synth
lowering multiple linear memories to distinct native bases. So: one property of the region math is
proven; the on-silicon enforcement is designed and unbuilt, with the kill-criterion
already written down — *a crafted tenant writes outside its region without a fault.*

### Two ways to run it: dissolve, or host an interpreter

There's really **one compiler and one pipeline**:
[synth](https://github.com/pulseengine/synth) dissolves wasm components to native at
build time. That's how compiled parts reach silicon today: transcoded ahead of time into
static native code, with nothing dynamic on the device.

The second path doesn't bypass that pipeline; it **runs through it.**
[kiln](https://github.com/pulseengine/kiln), the interpreter, is *itself* a **`no_std`
wasm component** ([kiln#415](https://github.com/pulseengine/kiln/issues/415)) — dissolve
*it* to native the same way every other component is dissolved, and now the device
carries an interpreter. That on-device kiln is what **loads and interprets further wasm
components at runtime**: the dynamically-loaded, migratable tenants the multi-tenant
North Star needs. (A dissolved native image can't checkpoint and migrate a *running*
instance; an interpreter can.) wasm stays the universal IR and synth stays the single
build-time compiler in the TCB — the only difference is whether a component is dissolved
*ahead of time* or **loaded and interpreted on the device.**

Interpreting on-device is exactly what makes **load-time trust** matter — and it's where
[sigil](https://github.com/pulseengine/sigil) comes in.
[scry](https://github.com/pulseengine/scry) is meant to compute the hard bounds — shadow-stack
depth, longest execution path — **host-side**, because the target can't recompute them.
Those bounds ride in kiln's `kiln.resource_limits` section; sigil signs the whole module
so the bounds are *covered* by the signature; and kiln's loader runs a **`no_std`,
offline, key-based verify as one inseparable admission step** —
[**reject-at-load**](https://github.com/pulseengine/kiln/issues/421) if the signature is
invalid, the bounds section is missing, or the signed bounds exceed the device's
RAM/stack budget ([sigil#187](https://github.com/pulseengine/sigil/issues/187)). The
payoff is unglamorous and exactly right: a fixed-RAM overrun becomes an **integration
failure on the bench, not a trap mid-mission.**

{% <mermaid> %}
flowchart TB
  os["OS component"]
  kilnw["kiln interpreter<br/>no_std wasm component · planned"]
  synth["synth dissolves → native<br/>one compiler, at build time"]
  boot["native code, no runtime · today"]
  onk["kiln, now native, on the device · planned"]
  tenant["tenant wasm components<br/>migratable, loaded at runtime · planned"]
  bounds["scry bounds, sigil-signed<br/>in kiln.resource_limits · planned"]

  os ==>|dissolve| synth ==> boot
  kilnw -.->|same pipeline| synth -.-> onk
  tenant -.->|"load → verify → reject-at-load"| onk
  bounds -.-> onk

  classDef shipped fill:#242836,stroke:#4ade80,color:#e1e4ed;
  classDef planned fill:#161922,stroke:#8b90a0,stroke-dasharray:5 3,color:#b6bac8;
  class os,synth,boot shipped
  class kilnw,onk,tenant,bounds planned
{% </mermaid> %}

v0.2 runs and v0.3's drivers are proven; v0.4 and up are typed requirements in
[rivet](https://github.com/pulseengine/rivet), where readiness is a query over closed
verification (`rivet release status` goes non-zero until each V closes), not a calendar.
The shape is fixed and v0.2 runs in an emulator, with a path to a multi-tenant OS that
never grows what you trust.

---

*Where this sits in the wider toolchain: [how it works](@/tools.md).*

*Corrected on 28 October 2026: the dissolve path was called "the certified hot path". Nothing in it is certified; it is the hot path that synth transcodes ahead of time into a static native image.*

*Revisited on 29 October 2026: the title says more than the post shows. Its own table lists one kernel primitive, the semaphore, as shipped with Verus and Rocq proofs and the rest of the scheduler and primitives as in progress; the drivers carry Kani proofs, and the MPU work is a proven model of the region arithmetic that does not yet program an MPU. Read it as an OS composed from components, some of which are verified.*

*Corrected on 19 December 2026: the post said that scry computes the hard bounds. Its worst-case stack size can be too small in versions 1.10.0 to 3.4.0 ([warning](https://github.com/pulseengine/scry/issues/284)), so it cannot serve as a signed limit. Update of 25 December 2026: [v4.0.0](https://github.com/pulseengine/scry/releases/tag/v4.0.0) no longer reports stack sizes. That part of the design is still planned, as the diagram shows.*

*Corrected on 19 December 2026: the post said that the whole OS, with scheduler and drivers, fits in 3.5 KB and runs bit-identical on three chips, and that the demo returned 53 on a real STM32F100. The records do not show that. The 3.5 KB image contains a demo app and the decision logic of three primitives, and ran in an emulator. What matched native code on all three chips is one function, `gust_mix`. The old title, "A verified OS, composed to 3.5 KB on real silicon", claimed the same and has been replaced; the link is unchanged.*

*Corrected on 22 December 2026: the post called the MPU region check proven in Verus and Lean. For the function shown, Verus proves one property, that an accepted region cannot wrap the address space. The size, minimum and alignment checks are in its code but not in its proof; Lean covers a separate abstract model. This also corrects the note of 29 October.*
