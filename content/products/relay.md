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

## What it is

relay is flight software made of WebAssembly components. Each component has
typed `stream<T>` inputs and outputs, declared in WIT, and the components are
wired together at build time rather than looked up by topic name at run time.
It has two layers. The mission layer ports NASA's cFS apps and core services
to Rust: scheduler, stored commands, limit checker, health and safety, file
transfer (CFDP) and more. The control layer is **falcon**, a multicopter
flight stack. Its cascade runs an Invariant-EKF estimator, geometric SE(3)
attitude control, an ADRC inner loop and a mixer.

## What it does today

**A one-hour hover hold, checked every night.** Requirement
`SWREQ-FALCON-ENDURANCE-P01` says that, commanded to hold a position on the
reference Gazebo plant, falcon keeps the vehicle within 1.0 m horizontally
and 0.5 m vertically of the setpoint for at least 3600 s. This has to hold for
both the native binary and the WebAssembly component. The scheduled soak job
flies both paths in Gazebo Harmonic. The job fails if either path's longest
hold falls below 3600 s. A second check fails if the schedule stops firing. In
the run of 4 December 2026 both paths held for the full hour. The
WebAssembly path ended its hour 0.020 m from its start point, with a peak of
0.056 m.

**Missions in simulation.** falcon flies autonomous waypoint missions in
Gazebo Harmonic software-in-the-loop. The same `no_std` code sits behind a
hardware-abstraction seam (`FlightBackend`). It runs against a simulator,
against real sensor drivers or over a hardware-in-the-loop link, and it builds
for an emulated Cortex-M (STM32H743). The current work hardens it against
physics that a clean simulation hides: wind, drag, IMU bias drift, noisy or
intermittent GNSS, barometer fusion and battery drain. Each of these has its
own CI-gated test.

**The latest release**, falcon-v1.143.0 (27 November 2026), is a cleanup
release. All 22 artifacts scoped to it are at `verified`. Among them: relay-sec
authenticates each frame with Ascon-AEAD128 and derives session keys with
X25519, and MAVLink2 frames with an incompatibility flag are rejected until
signing exists.

**What it does not do yet.** It has not flown on hardware. The control gains
are tuned in simulation. The math library behind `relay-math` is not
qualified. The worst-case timing proof composes declared per-stage budgets,
not cycle counts measured on a Cortex-M7. MC/DC coverage of the composed
pipeline is 0 of 2713 conditions, because witness cannot yet drive the stream
exports ([relay#202](https://github.com/pulseengine/relay/issues/202)). The
control cascade has no Verus target, and the estimator is property-tested,
not proven.

## How it is built with PulseEngine

- **Composition.** The components are fused at build time by
  [meld](https://github.com/pulseengine/meld), and relay's Bazel CI runs that
  composition: during v1.143, meld rejected the composed component and the
  Bazel build stayed red until the exports were fixed. The release ships the flight stack as
  a WebAssembly component. The route to a microcontroller, through
  [synth](https://github.com/pulseengine/synth) (which transcodes WebAssembly
  to ARM) and onto [gale](/products/gale/), is the one jess is building.
- **Traceability.** Requirements, architecture, detailed design and
  verification artifacts live in `artifacts/` and are validated by
  [rivet](https://github.com/pulseengine/rivet). Each verification artifact
  carries steps that the verification gate executes.
- **Proofs on specific properties.** Verus contracts on the cFS mission-layer
  crates. Kani bounded model checking on their engines. Rocq models of the
  scheduler, stored-command, limit-checker, health-and-safety and CFDP engines
  and of the sine and cosine approximations. Lean for the Lyapunov stability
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
- The nightly soak: [all runs](https://github.com/pulseengine/relay/actions/workflows/soak.yml),
  and the [run of 4 December 2026](https://github.com/pulseengine/relay/actions/runs/47264751013)
  cited above.
- The release:
  [falcon-v1.143.0](https://github.com/pulseengine/relay/releases/tag/falcon-v1.143.0),
  with its rivet snapshot, SBOM and signed checksums.
- The capability and gap matrix:
  [v1.0 practical-readiness dossier](https://github.com/pulseengine/relay/blob/main/docs/dossier/v1.0-practical-readiness.md).
- The proofs: [`proofs/`](https://github.com/pulseengine/relay/tree/main/proofs),
  the per-engine [verification crosswalk](https://github.com/pulseengine/relay/blob/main/docs/VERIFICATION-CHAIN.md),
  and the [Verus](https://github.com/pulseengine/relay/actions/workflows/verus.yml),
  [Kani](https://github.com/pulseengine/relay/actions/workflows/kani.yml),
  [Rocq](https://github.com/pulseengine/relay/actions/workflows/rocq.yml) and
  [Lean](https://github.com/pulseengine/relay/actions/workflows/lean.yml) workflows.
- The background: [Overdoing the verification chain](@/blog/2026-04-29-overdoing-the-verification-chain.md).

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

Pre-1.0 and work in progress. The workspace crates are at version 0.1.0, and
falcon's v1.x tags count releases, not readiness. Everything above holds in
simulation, emulation and proof. Nothing has flown on hardware.
