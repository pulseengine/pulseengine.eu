+++
title = "wohl"
description = "Home supervision built from six small monitor components, each checked with Kani, for people who want a home system whose evidence they can inspect. Since v0.7.0, each release ships an evidence bundle whose signatures and contents check offline."
weight = 3

[extra]
kind = "home supervision"
art = "wohl"
card = "A home-supervision hub: six monitor components for leaks, temperature, air, doors, power and alerts, each Kani-checked. Since v0.7.0 its releases ship an evidence bundle whose signatures and contents check offline."
status = "Pre-1.0 (v0.7.0). The hub runs on Linux and macOS; sensor-node firmware is not released yet."
status_short = "Pre-1.0 · hub released, sensor nodes not yet"
+++

## The vision

A home supervision system you can leave alone: every monitor verified, and
every release, updates included, carrying evidence anyone can re-check. Today
the six monitors are Kani-checked, the hub installs on a Raspberry Pi, and since
v0.7.0 each release ships an evidence bundle.

## What it is

wohl watches a home. Sensor readings arrive at a hub, the hub passes them
through six monitor components, and the monitors raise alerts. The hub runs
on [relay](@/products/relay.md): it schedules, health-checks and stores through
relay's cFS services and reads sensor data in relay's CCSDS format. Four of
the six Kani-checked monitor cores build on relay engines: the limit checker
`relay-lc` in temperature, air quality and power, and `relay-to` in the alert
dispatcher. The monitor cores are `no_std` and allocate no memory.

| monitor | watches |
|---|---|
| water leak | water leaks |
| temperature | freezing and overheating |
| air quality | CO2, PM2.5 and VOC |
| door watch | doors and windows left open |
| power meter | usage and anomalies |
| alert dispatcher | de-duplicates, rate-limits and writes alerts to the log |

## What it does today

**A hub you can install.** `wohl-hub` is a long-running daemon that wires the
six monitors together. Release tarballs cover Linux and macOS on aarch64 and
x86-64. The install guide's primary path is a Raspberry Pi 4 or 5 with a
systemd unit, and a Docker or Compose setup is the alternative.

**A Matter seam.** A bridge crate maps wohl's alerts and readings to Matter
clusters and attributes; live publication is still to come. The release ships
the Matter protocol core, with its transport, as a composed WebAssembly
component.

**An evidence bundle that checks offline.** v0.7.0 (13 November 2026) ships an evidence
bundle with the rivet trace, the witness coverage report and the sigil
attestation. The witness report found no decisions to measure (0 of 0), so it is
no evidence of test coverage. One command checks its signatures and contents offline, with the `wsc` binary from a
sigil release. The release notes also state
what would prove the release wrong: the bundle failing its own check, a control that
should fail passing, or a Kani harness that proves its property only under an
undocumented narrowing assumption.

**Not yet.** The architecture includes sensor-node firmware for ESP32-C3 and
STM32G0 boards. No sensor-node firmware is released. The draft v0.8.0 plan adds the first
microcontroller image, for a door sensor, and runs it on an emulated target in
Renode. The plan states that an emulated run is not hardware evidence.

## How it is built with PulseEngine

- **Kani on every monitor.** Each of the seven engines has its own required
  Kani check: the six monitors plus the update (OTA) engine.
- **Verus on a model.** The alert dispatcher's de-duplication and rate-limit
  invariants are proven in Verus on a model of its state machine. A property
  test checks, on random call sequences, that the engine agrees with a
  hand-written executable copy of that model.
- **Tests and fuzzing.** proptest suites, a cargo-fuzz smoke run on every
  change and a nightly fuzz job (advisory, not a required check).
- **The Matter seam.** [scry](https://github.com/pulseengine/scry) runs its
  static analysis on it. A
  [witness](https://github.com/pulseengine/witness) coverage run is in place, but
  in v0.7.0 it found no decisions to measure. The scry version it ran has [known faults](https://github.com/pulseengine/scry/issues/284), so its results are not a guarantee. scry v4.0.0 fixes them; wohl does not use it yet.
- **A ledger of assumptions.** A required check scans the harnesses and
  proofs for assumptions that narrow their inputs, compares the result with a
  committed list, and fails if an assumption is added or the list is stale.
- **Traceability and models.** ASPICE artifacts validated by
  [rivet](https://github.com/pulseengine/rivet), a rivet-driven verification
  gate, and an AADL model of the firmware, the hardware nodes and the home
  topology in `spar/`.
- **Supply chain.** [sigil](https://github.com/pulseengine/sigil) signs the
  composed component in CI. Releases carry checksums signed keyless with
  cosign and a CycloneDX SBOM.
- **Gates.** `main` has 21 required checks.

## Evidence

- The compliance report for v0.7.0: browse it from the
  [reports page](@/reports/_index.md), or download the
  [archive](https://github.com/pulseengine/wohl/releases/download/v0.7.0/wohl-v0.7.0-compliance-report.tar.gz)
  from the release.
- The release: [v0.7.0](https://github.com/pulseengine/wohl/releases/tag/v0.7.0),
  with the evidence bundle, the compliance report, the SBOM, signed checksums
  and the verify commands.
- The workflows: [CI](https://github.com/pulseengine/wohl/actions/workflows/ci.yml),
  the [verification gate](https://github.com/pulseengine/wohl/actions/workflows/verification-gate.yml),
  [witness coverage](https://github.com/pulseengine/wohl/actions/workflows/witness-gate.yml),
  [scry](https://github.com/pulseengine/wohl/actions/workflows/scry-gate.yml)
  and the [nightly fuzz](https://github.com/pulseengine/wohl/actions/workflows/nightly-fuzz.yml).
- The trace: the [ASPICE artifacts](https://github.com/pulseengine/wohl/tree/main/artifacts).
- What comes next: the [v0.8.0 plan](https://github.com/pulseengine/wohl/blob/main/docs/releases/v0.8.0-plan.md)
  (draft).

## Try it

Download a release tarball and verify its checksums, then follow the
[install guide](https://github.com/pulseengine/wohl/blob/main/docs/INSTALL.md):
put a `wohl.toml` in `/etc/wohl/` and enable the systemd unit. To build from
source:

```sh
git clone https://github.com/pulseengine/wohl
git clone https://github.com/pulseengine/relay    # path dependency, cloned next to wohl
git clone https://github.com/pulseengine/rivet    # only for rivet validate; not needed to build
# use the relay commit pinned as RELAY_REF in wohl's ci.yml
cd wohl
cargo test --workspace
cargo kani -p wohl-leak                           # one monitor's proofs
```

## Status

Known faults are on the [errata page](@/errata.md).

Pre-1.0 and work in progress: the latest release is v0.7.0. The hub is
released; the sensor-node firmware is not.
