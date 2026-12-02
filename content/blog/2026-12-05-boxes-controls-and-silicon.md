+++
title = "Boxes, controls and silicon: what holds the agents in, and what tells us the result works"
description = "How I keep agent work in boxes, make sure CI checks can fail, and see how far the evidence reaches on real hardware. Covers zwinger, kapsel, plant, sieve, jig, relay and gale."
date = 2026-12-05
draft = true
[taxonomies]
tags = ["verification", "ai-agents", "process", "embedded"]
authors = ["Ralf Anton Beier"]
+++

{% <insight> %}
**An agent's "it works" counts only when a tool shows the check can fail, that
the check ran, and that it ran on the real target. Today that last step is
simulation and emulation in CI, and real boards by hand.**

- zwinger and kapsel box the agent in: a kernel-enforced profile, and a shell
  of signed components.
- plant, sieve and jig cover the checks: each is shown to go red on planted
  bad input, and skipping one needs a reason a tool can defend.
- relay and gale show how far the evidence reaches on the target.
{% </insight> %}

The [first post](/blog/i-decide-the-factory-checks/) described the machinery:
one coordinator, one plumber, and repository sessions in boxes. This one opens
the boxes and the checks. Most of these tools are younger than a month, and
their status lines say so.

## Four questions, four kinds of evidence

{% <mermaid> %}
flowchart LR
    a["Where may an agent act?<br><i>zwinger, kapsel</i>"]
    b["Can each check fail?<br><i>plant</i>"]
    c["Which checks must run?<br><i>sieve, jig</i>"]
    d["Does it work on the target?<br><i>simulation, Renode, silicon</i>"]
    a --> b --> c --> d
{% </mermaid> %}

An agent will say yes to all four. The answer counts once a tool agrees.

## Boxes: zwinger and kapsel

**zwinger** confines an agent, whichever one runs, and every process it
starts to what one typed profile allows. The profile is a strict YAML file:
unknown keys, relative paths and contradictory grants are refused. zwinger
applies the profile to itself and then starts the agent, so everything the
agent starts inherits the limits.

On Linux it uses Landlock and seccomp, two Linux kernel sandboxing features.
Landlock restricts files and network ports (TCP needs Landlock ABI 4, UDP ABI
10); it filters ports, not host names. Where the kernel lacks those, seccomp
refuses every socket family except AF_UNIX. seccomp also refuses io_uring and
the keyring calls. Linux 6.2 (Landlock ABI 3) is the floor, because older
kernels cannot restrict truncate, and Landlock must be enabled in the kernel.
zwinger runs on x86_64 and aarch64.

zwinger fails closed: it refuses to start, with exit code 78, rather than run
weaker than the profile says. A profile can opt out explicitly, for example
with unfiltered network, and some features depend on the kernel version;
zwinger prints at start what is not enforced. The tests check this end to end.
Writes, reads and network connections outside the profile are refused.

Two parts are machine-checked. In a model of the classic-BPF interpreter, Kani
checks that the seccomp filter equals its specification for every system call
number and argument on x86_64, aarch64 and riscv64. Verus checks the carve-out
and noexec path rules for paths of any length. The proofs show that the filter
matches its specification; they do not show the specification is the right
policy. `tests/linux.rs` runs the real filter in real kernels. Planted bugs (12
for Kani, 3 for Verus) must make the proofs fail.

On macOS zwinger is a prototype built on Seatbelt, macOS's sandbox, tested on
a macOS CI runner, without proofs. Apple has deprecated Seatbelt, and it cannot
start inside another sandbox. An Endpoint Security backend is planned and
needs an Apple entitlement. Filtering network traffic by host name is planned;
a profile that names hosts is refused today rather than half enforced. zwinger
has had four releases since 26 November.

**kapsel** sits one level up. It is a shell for agents and CI that checks
every command before it runs, then runs it as a signed WebAssembly component.
`kapsel check` runs nothing; it parses the script, refuses constructs it does
not handle and names the rule it applied. A command that passes is built into
a component, signed with sigil (our signing tool), and verified again before
every run. The signature covers the hashes of the source and the normalised
plan, so it says what was built, not that the behaviour is right. The
component imports only kapsel's own host interface, no WASI, and the host
refuses any path outside the grants, as if the file did not exist. CI runs 37
scripts through kapsel and through dash with GNU coreutils and compares
output, exit status and files. The scripts stay within the syntax kapsel
accepts; it refuses `if`, `case` and others today.

kapsel started in August 2025 as a component for file operations in Bazel
builds, and was renamed and rebuilt as a shell in November 2026. What is
released today is that file-operations component. The shell is on the main
branch and unreleased; its first release is planned as v0.3.0.

The two are meant to work together: zwinger as the box the kernel enforces,
kapsel as the shell inside it whose every command is a signed component. The
handover, in which zwinger passes its grants to kapsel and kapsel runs on
kiln, our WebAssembly interpreter and runtime, is planned for kapsel v0.4.0
and not built yet.

Neither tool runs a job on another machine yet. What they provide is the
precondition for it: release artifacts signed with cosign and carrying SLSA
provenance (a signed record of how an artifact was built), a kapsel component
signed with sigil and verified before it runs, and zwinger's aim of one
profile that holds on a developer's Mac, on a CI runner and on a Raspberry
Pi. The Pi is not tested yet.

## Controls: plant, sieve and jig

The [Green by default](/blog/green-by-default/) post argued that a required
check that cannot fail is worse than none. **plant** is the tool that came
out of it: "Prove your CI checks can fail." A repository lists its controls
in `ci-controls.toml`. Each control names a check, the command it runs, and a
directory of planted bad input. plant first runs the check on an unchanged
copy, which must pass, then on the planted copy, which must fail. It reports
a control as failed when the planted run passes (fail-open: a check that
passes when it should fail), when the unchanged run is already red, or when
nothing was compared at all.

plant tests itself the same way; one of its own controls plants an input for
which its fail-open detection must report a failure. relay and sigil run
plant in their CI, warte runs it through jig, and eleven repositories carry a
`ci-controls.toml`. plant has had six pre-releases since 18 November.

**sieve** decides which heavy CI jobs a pull request touches. It derives
each job's inputs from the build graph (Cargo, Zephyr, Bazel, WIT, the
WebAssembly interface files) instead of hand-written path lists, and when it
is unsure, everything runs. A change to a workflow file, to `Cargo.lock`, or
to a path no job claims runs everything. On gale's history, sieve's decisions
matched the earlier Python script it replaces in 400 of 400 cases. Its checks
live in plant on purpose, so that the tool that decides and the tool that
checks it stay apart. A version of sieve that selects nothing must fail every
one of those controls.

The number from warte is a small one. Replayed over warte's 80 merged pull
requests (4 to 22 November, sieve v0.3.0), sieve would have skipped no job:
53 changes ran everything and 27 touched all three job classes. That saves no
time and does not test skipping, because a replay that skips nothing cannot
show that skips are correct. The skip evidence so far is the 400 of 400 match
on gale.

**jig** is the shared CI baseline: two reusable workflows and a checker that
every repository is meant to call, pinned by commit. It checks that every
action is pinned to a full commit hash, guards self-hosted runners against
pull requests from forks, and reads sieve's verdict: a skipped job passes
only if sieve did not select it. One of jig's controls plants
`actions/checkout@v4`, a tag instead of a commit hash, and expects `jig pins`
to go red. A second set of controls replaces the real gates with ones that
are always green, and every one of those must report fail-open; that shows
the real gates' passes are not empty.

jig runs in shadow mode (it runs but cannot block a merge) in warte and
relay. Its own plan sets the bar for enforcing skips in relay: sieve must
miss none of at least 200 compared skipped jobs.

## Silicon: relay and gale

The fourth question is the one CI cannot fully answer, because the target is
not a CI runner. Two repositories show how far the evidence reaches today, and
where it stops.

**relay** is the application layer: a stream-based component framework for
safety-critical real-time systems, fused by meld (which fuses components),
transcoded for the microcontroller by synth, and meant to run on gale. Its
development is requirement-first: 245 software requirements and 287
verification artifacts in rivet (requirements and traceability in git), and a
gate that fails when a test linked to a requirement no longer runs. Verus
contracts cover the mission crates, Kani covers the engines, Rocq models cover
several engines and Lean covers parts of the control and timing algebra.
relay's README states the gaps itself: the flight control cascade has no Verus
target, and its estimator is property-tested rather than proved. MC/DC
coverage (each condition shown to change a decision's outcome on its own;
DO-178C asks for it at the highest level) is 0 of 2,713 instrumented
branches, because the coverage harness could not yet drive the stream
exports. So there is no structural-coverage evidence for the composed
pipeline yet.

What relay runs in CI is simulation. Two of its 13 required checks are a
Gazebo (a robotics simulator) software-in-the-loop run and closed-loop Monte
Carlo campaigns. These exercise the control logic against a model of the
vehicle and its noise, not timing, the hardware layer or the transcoded binary
on the target. relay has a Renode script for an STM32H743 board, but no CI job
runs it yet, and relay has no hardware result committed. Its first hardware
target is planned and written down as a feature: a Pixhawk 6X-RT flight
controller, with hardware access read-only until an explicit go for flight.

**gale** is a Rust reimplementation of the Zephyr kernel primitives, with
proofs on its source, and it hosts gust, a small operating system built from
WebAssembly components. The
[July post](/blog/verified-os-on-silicon/) showed gust on three boards. What
has changed since then is how the evidence is produced. For relay,
simulation decides on every change. For gale, the gust Renode job (Renode is
an emulator for microcontroller boards) decides before merge, and only for
pull requests that change code; sieve skips docs-only ones.

| Evidence | Where it runs | Required to merge | What it shows |
|---|---|---|---|
| gust on Renode, 17 tests across three Cortex-M3 device classes | CI, every pull request that changes code | yes | the dissolved image (one firmware image built from fused components) boots and its scheduler runs to completion on emulated boards |
| Zephyr semaphore suite on Renode | CI, three boards (M4F, M33, R5) | no | Zephyr's own tests pass with gale's kernel code in place |
| Engine benchmark on Renode | CI, weekly | no | timing on an emulated board, 10,000 samples per build; Renode is not cycle-accurate, so this compares builds against each other |
| Boards on the desk | by hand, results committed | no | the built code drives real hardware to the real effect; real cycle counts come only from boards |

The required Renode job builds its images from source in the run instead of
using committed binaries, because a check on 11 November found that only one
of 17 committed images still matched its source. The job then took 1 minute
26 seconds in a recent run. The optional Zephyr job pulls a board resource
from the network, and on 2 December one of its three legs failed for that
reason alone; the other two passed. It is not required, and this failure shows
the network dependency that would make it flaky as a required check.

The ARMv7-M memory protection unit (MPU) in the Renode version gale uses
models the registers but does not enforce them: a write outside the permitted
region lands, with CFSR=0 (no fault). On a NUCLEO-G474RE board the denied write
faults with CFSR=0x82, and a control run that grants the same range falls
through, so the fault comes from the region table and not from anything
incidental. The July post called protection on silicon "designed and
unbuilt". The [result is committed](https://github.com/pulseengine/gale/blob/main/os/gust/silicon/RESULTS-iso-fault-g474re.md).

gale's own documentation lists the limits of its proofs. The proofs are on the
source. Verus accepts 135 functions on their contract without checking the
body (`external_body`), 118 of them in five modules that are trusted as a
whole. 64 Rocq theorems are admitted, which means assumed, not proved, and the
Rocq models are not connected to the Rust code. The code on the boards is
produced by meld, loom and synth, which are not verified. It is tested against
wasmtime over sampled inputs (differential testing), with no equivalence
proof.

## What this means for working with agents

Each answer now rests on a tool. The kernel decides where an agent may act,
and refuses to start when it cannot. A planted input decides whether a check
can fail. The build graph decides which checks run, and when in doubt
everything runs. Simulation and emulation decide for relay and gale in CI,
and the board decides, by hand, for what an emulator cannot show.

The open items sit where the plans are: zwinger on macOS and the Raspberry Pi,
kapsel's first release and the handover to zwinger, jig moving from shadow mode
to required, Renode for relay in CI, and real boards in CI for gale.

{% <note kind="warning"> %}
Everything here is work in progress. The replay numbers are from 22 November
with sieve v0.3.0; the release counts and job times are from the repositories
on 2 December 2026, most of them from tools younger than a month.
{% </note> %}
