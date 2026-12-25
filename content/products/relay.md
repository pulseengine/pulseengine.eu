+++
title = "relay"
description = "Flight software built from WebAssembly components, for engineers building drones and other flight systems who want each safety property traced to evidence they can re-run."
weight = 1

[extra]
kind = "flight software"
art = "relay"
card = "WebAssembly flight-software components, and falcon, a multicopter flight stack. A nightly job checks a one-hour position hold in Gazebo simulation, natively and as a WebAssembly component."
status = "Pre-1.0. The crates are at 0.1.0, falcon's v1.x tags count releases rather than readiness, and nothing has flown on hardware yet."
status_short = "Pre-1.0 · simulation and emulation only"
+++

## The vision

Flight-software components whose named safety properties are machine-checked
on their source, shipped as signed WebAssembly components with a trace from
each requirement to evidence anyone can re-run. relay routes; falcon flies.
Today that holds for specific properties, in simulation and emulation, and
this page says which.

## What it is

relay is flight software made of WebAssembly components. Each component has
typed `stream<T>` inputs and outputs, declared in WIT, and the components are
wired together at build time rather than looked up by topic name at run time.
It has two layers. The mission layer ports NASA's cFS apps and core services
to Rust: scheduler, stored commands, limit checker, health and safety, file
transfer (CFDP). The control layer is **falcon**, a multicopter
flight stack. Its cascade runs an Invariant-EKF estimator, geometric SE(3)
attitude control, an ADRC inner loop and a mixer.

relay is the base the other systems stand on. falcon, the drone stack, is
part of relay. [wohl](@/products/wohl.md)'s hub schedules, health-checks and
stores through relay's cFS services and reads sensor data in relay's CCSDS
format, and four of its six monitor cores build on relay engines.
[warte](https://github.com/pulseengine/warte), the factory's own
control tower, frames its telemetry with `relay-ccsds` and, on its newer QUIC
transport, seals it with `relay-sec`. Underneath, relay's components are
designed to run on gust, the small operating system built from
[gale](@/products/gale.md)'s parts.

## What it does today

**A one-hour hover hold, checked every night.** Requirement
`SWREQ-FALCON-ENDURANCE-P01` says that, commanded to hold a position on the
reference Gazebo plant, falcon keeps the vehicle within 1.0 m horizontally and
0.5 m vertically of the setpoint for at least 3600 s. This has to hold for
both the native binary and the WebAssembly component. Both paths are held to
the horizontal bound and to a final vertical error under 0.5 m; the
steady-state vertical RMS check runs on the native path only.

The scheduled soak job flies both paths in Gazebo Harmonic. It fails a path if
the horizontal error, final or peak, reaches 1.0 m, or if its longest hold is
under 3600 s, or if its final vertical error reaches 0.5 m. On the native
path it also fails if the steady-state vertical RMS error reaches 0.5 m. In the run
of 4 December 2026 both paths held for the full hour. The WebAssembly path
finished 0.020 m from its launch point, with a peak of 0.056 m over the run.

**Missions in simulation.** falcon flies autonomous waypoint missions in
Gazebo Harmonic software-in-the-loop. The same `no_std` code sits behind a
hardware-abstraction seam (`FlightBackend`). The seam has three backends: a
simulator, sensor drivers on standard embedded-hal async traits (ESC and
battery on relay's own HAL traits), tested off-hardware, and a
hardware-in-the-loop link tested in loopback. The code also builds for an
emulated Cortex-M (STM32H743). It has been hardened against effects a clean
simulation hides: wind, drag, IMU bias drift, noisy or intermittent GNSS,
barometer fusion and battery drain, each with its own CI-gated test.

**The latest release**, falcon-v1.143.0 (27 November 2026), is a cleanup
release. All 22 artifacts scoped to it reached rivet status `verified`; the
release notes list the gaps. The release includes relay-sec, which
authenticates each frame with Ascon-AEAD128 and derives session keys with
X25519. MAVLink2 frames that set an incompatibility flag are rejected until
signing exists.

**What it does not do yet.** It has not flown on hardware. The control gains
are tuned in simulation. The math library behind `relay-math` is not
qualified. The worst-case timing proof composes declared per-stage budgets,
not cycle counts measured on a Cortex-M7. MC/DC on the shipped flight
component is not measured yet
([relay#145](https://github.com/pulseengine/relay/issues/145)). witness, our
branch coverage tool, cannot yet drive async stream exports
([witness#107](https://github.com/pulseengine/witness/issues/107)). The
control cascade has no Verus target, and the estimator is property-tested, not
proven.

## How it is built with PulseEngine

- **Composition.** [meld](https://github.com/pulseengine/meld) composes the
  components at build time, and relay's Bazel CI runs that step. During v1.143,
  meld rejected the composed component and the Bazel build stayed red until the
  exports were fixed. Fusing the stream pipeline into one module waits on meld
  supporting stream built-ins, so the release ships the composed component. The
  route to a microcontroller is what jess is building:
  [synth](https://github.com/pulseengine/synth) transcodes WebAssembly to ARM,
  and [gale](/products/gale/) runs it.
- **Traceability.** Requirements, architecture, detailed design and
  verification artifacts live in `artifacts/` and are validated by
  [rivet](https://github.com/pulseengine/rivet). Verification artifacts
  carry steps that the verification gate executes. The gate runs falcon-tagged
  artifacts only, and some verifiers, including the cFS ports, have no runnable
  steps yet.
- **Proofs on specific properties.** Verus contracts on the cFS mission-layer
  crates. The proofs are on the Verus source. The shipped crates are hand-kept
  mirrors of it; a strip check holds 3 of the 16 engine mirrors (relay-ci,
  relay-mm and relay-to) to that source, and the rest still differ. Kani
  bounded model checking covers their engines. Rocq proves properties of
  hand-written models of the scheduler, stored-command, limit-checker,
  health-and-safety and CFDP engines, and of the sine and cosine
  approximations, not of the Rust code. Lean covers the Lyapunov stability
  algebra and the composition of worst-case timing.
- **Gates.** `main` merges through a merge queue. Its 13 required checks
  include tests on Linux, macOS and Windows, the Kani and Verus gates, a
  Gazebo software-in-the-loop run, closed-loop Monte-Carlo campaigns and the
  rivet-driven verification gate.
- **Model.** An AADL model of the system, checked by
  [spar](https://github.com/pulseengine/spar).
- **Release.** falcon-v1.143.0 carries checksums signed keyless with cosign,
  a CycloneDX SBOM and a rivet snapshot.

## Evidence

- The requirement:
  [SWREQ-FALCON-ENDURANCE-P01](https://github.com/pulseengine/relay/blob/main/artifacts/swreq/SWREQ-FALCON-ENDURANCE-P01.yaml),
  and its verification artifact,
  [FV-FALCON-ENDURANCE-001](https://github.com/pulseengine/relay/blob/main/artifacts/verification/FV-FALCON-ENDURANCE-001.yaml).
- The nightly soak: [all
  runs](https://github.com/pulseengine/relay/actions/workflows/soak.yml), and
  the [run of 4 December
  2026](https://github.com/pulseengine/relay/actions/runs/47264751013) cited
  above.
- The release:
  [falcon-v1.143.0](https://github.com/pulseengine/relay/releases/tag/falcon-v1.143.0),
  with its rivet snapshot, SBOM and signed checksums.
- The capability and gap matrix: [v1.0 practical-readiness
  dossier](https://github.com/pulseengine/relay/blob/main/docs/dossier/v1.0-practical-readiness.md).
- The proofs:
  [`proofs/`](https://github.com/pulseengine/relay/tree/main/proofs), the
  per-engine [verification
  crosswalk](https://github.com/pulseengine/relay/blob/main/docs/VERIFICATION-CHAIN.md),
  and the
  [Verus](https://github.com/pulseengine/relay/actions/workflows/verus.yml),
  [Kani](https://github.com/pulseengine/relay/actions/workflows/kani.yml),
  [Rocq](https://github.com/pulseengine/relay/actions/workflows/rocq.yml) and
  [Lean](https://github.com/pulseengine/relay/actions/workflows/lean.yml)
  workflows.
- The background: [Overdoing the verification
  chain](@/blog/2026-04-29-overdoing-the-verification-chain.md).

## Try it

```sh
git clone https://github.com/pulseengine/relay
cd relay
cargo test --workspace

# A minimal MAVLink heartbeat, no simulator needed:
cargo run -p falcon-hello -- --mode vehicle    # and --mode gcs in a second shell

# An autonomous waypoint mission in Gazebo Harmonic (needs gz installed):
examples/falcon-sitl-gz/tools/watch_mission.sh mission 55
```

Prebuilt binaries for Linux, macOS and Windows, and the flight stack as a
`.wasm` component, are on the
[releases page](https://github.com/pulseengine/relay/releases).

## Status

Pre-1.0 and work in progress. The workspace crates are at version 0.1.0 and
the latest release is falcon-v1.143.0. The evidence above comes from
simulation, emulation, host tests, and proofs on source code and abstract
models. Nothing has run on flight hardware.
