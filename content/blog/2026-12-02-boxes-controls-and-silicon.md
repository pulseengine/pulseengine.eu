+++
title = "Boxes, controls and silicon: what holds the agents in, and what tells us the result works"
description = "How I keep agent work in boxes, make sure CI checks can fail, and see how far the evidence reaches on real hardware. Covers zwinger, kapsel, plant, sieve, jig, relay and gale."
date = 2026-12-02
draft = false
[taxonomies]
tags = ["verification", "ai-agents", "process", "embedded"]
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
    d["Does it work on the target?<br><i>simulation, emulation, silicon</i>"]
    a --> b --> c --> d
{% </mermaid> %}

An agent will say yes to all four, so the answer counts once a tool agrees.

## Boxes: zwinger and kapsel

**zwinger** confines an agent, and every process it starts, to what one typed
profile allows. The profile is a strict YAML file: unknown keys, relative
paths and contradictory grants are refused. zwinger applies the profile to
itself and then starts the agent, so everything the agent starts inherits the
limits.

On Linux it uses Landlock and seccomp, two kernel sandboxing features.
Landlock limits files and network ports; seccomp blocks the system calls
Landlock cannot see, such as io_uring and most socket types. If zwinger cannot
enforce what the profile asks for, it refuses to start (exit code 78). Where a
profile opts out, or an older kernel lacks a feature, it says at start what it
is not enforcing. The tests check this end to end: writes, reads and network
connections outside the profile are refused.

Two parts are machine-checked. Kani and Verus are Rust proof tools. In a model
of the classic-BPF interpreter, Kani checks that the seccomp filter equals its
specification for every system call number and argument. Verus checks the
carve-out and noexec path rules for paths of any length. The proofs show that
the filter matches its specification; they do not show the specification is
the right policy. Planted bugs (12 for Kani, 3 for Verus) must make the proofs
fail.

On macOS zwinger is a prototype built on Seatbelt, macOS's sandbox, without
proofs. Apple has deprecated Seatbelt. Filtering network traffic by host name
is planned; a profile that names hosts is refused today rather than half
enforced.

**kapsel** sits one level up. It is a shell for agents and CI that checks
every command before it runs, then runs it as a signed WebAssembly component
on wasmtime today. `kapsel check` runs nothing; it parses the script, refuses
constructs it does not handle and names the rule it applied. A command that
passes is built into a component, signed with sigil (our signing tool), and
verified again before every run. The signature says what was built, not that
the behaviour is right. The component imports only kapsel's own host
interface, and the host refuses any path outside the grants with an error,
without touching the file. CI runs 37 scripts through kapsel and through dash
with GNU coreutils and compares output, exit status and files. The released
kapsel is still an earlier file-operations component; the shell is on main and
unreleased.

The two are meant to work together: zwinger as the box the kernel enforces,
kapsel as the shell inside it. The handover, in which zwinger passes its
grants to kapsel and kapsel runs on kiln, our WebAssembly interpreter and
runtime, is planned and not built yet. Neither runs jobs on another machine
yet; what they share today is signed releases and one profile meant to hold on
a Mac, a CI runner and a Raspberry Pi.

## Controls: plant, sieve and jig

The [Green by default](/blog/green-by-default/) post argued that a required
check counts as evidence only once a planted bad input has turned it red.
**plant** came out of it: "Prove your CI checks can fail." A repository lists
its controls in `ci-controls.toml`. Each control names a check, the command it
runs, and a directory of planted bad input. plant first runs the check on an
unchanged copy, which must pass, then on the planted copy, which must fail. It
reports a control as failed when the planted run passes (fail-open: a check
that passes when it should fail), when the unchanged run is already red, or
when nothing was compared at all. plant tests itself the same way, and relay,
sigil and warte run it in CI.

**sieve** decides which heavy CI jobs a pull request touches. It derives each
job's inputs from the build graph (Cargo, Zephyr, Bazel, WIT) instead of
hand-written path lists, and when it is unsure, everything runs. By default, a
change to the CI configuration, to the root Cargo.lock, or to a path no job
claims runs everything. On gale's last 400 commits, sieve never selected fewer
jobs than the scripts it replaces. That is the skip evidence so far; it is a
manual replay, not a CI gate. Replayed over warte's 80 merged pull requests,
sieve would have skipped no job, which saves no time and does not test
skipping. Its checks live in plant on purpose, so that the tool that decides
and the tool that checks it stay apart. A version of sieve that selects
nothing is meant to fail every one of those controls.

**jig** is the shared CI baseline: two reusable workflows and a checker that
every repository is meant to call, pinned by commit. It checks that every
action is pinned to a full commit hash, guards self-hosted runners against
pull requests from forks, and reads sieve's verdict: a skipped job passes only
if sieve did not select it. One of jig's controls plants `actions/checkout@v4`,
a tag instead of a commit hash, and expects `jig pins` to go red. jig runs in
shadow mode (it runs but cannot block a merge) in warte and relay.

## Silicon: relay and gale

The fourth question is the one CI cannot fully answer, because the target is
not a CI runner. Two repositories show how far the evidence reaches today.

**relay** is the application layer: a stream-based component framework for
safety-critical real-time systems, fused by meld (which fuses components),
transcoded for the microcontroller by synth, and meant to run on gale. Its
development is requirement-first: hundreds of software requirements and
verification artifacts in rivet (requirements and traceability in git), and a
gate that runs the commands of every verification artifact and fails on any
failure. Verus, Kani, Rocq and Lean (the last two are proof assistants) cover
different parts of the code. relay's README states the gaps itself: the flight
control cascade has no Verus target, and its estimator is property-tested
rather than proved. MC/DC coverage (each condition shown to change a
decision's outcome on its own; DO-178C asks for it at the highest level) is 0
of 2,713 instrumented branches, so there is no structural-coverage evidence
for the composed pipeline yet.

What relay runs in CI is simulation: a Gazebo (a robotics simulator)
software-in-the-loop run and closed-loop Monte Carlo campaigns. These exercise
the control logic against a model of the vehicle, not timing, the hardware
layer or the transcoded binary on the target. relay has a Renode script for an
STM32H743 board (Renode is an emulator for microcontroller boards), but no CI
job runs it yet, and no hardware result is committed.

**gale** is a Rust reimplementation of the Zephyr kernel primitives, with
proofs on its source, and it hosts gust, a small operating system built from
WebAssembly components. The [July post](/blog/verified-os-on-silicon/) described
its first build; one of its functions had run on three boards. What has changed
since then is how the evidence is produced: the gust Renode job decides before
merge, for pull requests that change code.

| Evidence | Where it runs | Required to merge | What it shows |
|---|---|---|---|
| gust on Renode, 17 Renode test suites on emulated Cortex-M3 boards | CI, every pull request that changes code | yes | 14 suites run code transcoded by synth, mostly single drivers, inside a small native test program; the other three, including the scheduler test, run native Rust only |
| Zephyr semaphore suite on Renode | CI, three boards (M4F, M33, R5) | no | Zephyr's own tests pass with gale's kernel code in place |
| Engine benchmark on Renode | CI, weekly | no | timing on an emulated board; Renode is not cycle-accurate, so this compares builds against each other |
| Boards on the desk | by hand, results committed | no | the built code drives real hardware to the real effect; real cycle counts come only from boards |

The required Renode job builds its images from source in the run instead of
using committed binaries, because a check on 11 November found that only one
of 17 committed images still matched its source. It takes about a minute and a
half. The optional Zephyr job is not required; on 2 December one of its three
boards failed because a download failed.

The ARMv7-M memory protection unit (MPU) in the Renode version gale uses
models the registers but does not enforce them, so a write outside the
permitted region lands. On a NUCLEO-G474RE board the denied write faults, and
a control run that grants the same range falls through, so the fault comes
from the region table. The [result is
committed](https://github.com/pulseengine/gale/blob/main/os/gust/silicon/RESULTS-iso-fault-g474re.md).
The July post listed this as designed and unbuilt.

gale's own documentation lists the limits of its proofs. Verus accepts 135
functions on their contract without checking the body (`external_body`). 64
Rocq theorems are admitted, which means assumed, not proved, and the Rocq
models are not connected to the Rust code. The code on the boards is produced
by meld, loom and synth, which are not verified. It is tested against wasmtime
over sampled inputs (differential testing), with no equivalence proof.

## Not built yet

zwinger beyond the macOS prototype and on the Raspberry Pi; kapsel's first release and the handover
to zwinger; jig moving from shadow mode to required; Renode for relay in CI;
real boards in CI for gale.

{% <note kind="warning"> %}
Everything here is work in progress, and most of these tools are younger than
a month. The figures are from the repositories on 2 December 2026; the replays
ran in November.
{% </note> %}

*Corrected on 19 December 2026: the gust row said that the required Renode check boots the dissolved image and runs its scheduler to completion. The scheduler in that check is native Rust. Since [gale#495](https://github.com/pulseengine/gale/pull/495) on 12 November the images are built from source, and the source for that one is the native program; before that, the committed image contained the dissolved kernel. At gale commit `bb0480f1`, 14 of the 17 suites run code transcoded by synth inside a native test program, two of them with several components fused by meld. No suite runs a fully dissolved image yet.*
