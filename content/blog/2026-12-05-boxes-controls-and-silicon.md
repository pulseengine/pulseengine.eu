+++
title = "Boxes, controls and silicon: what holds the agents in, and what tells us the result works"
description = "The third post on how I work with agents, one level deeper: zwinger and kapsel put agent work in boxes, plant, sieve and jig make sure the checks can fail and run where they must, and relay and gale show how far evidence reaches today, from simulation and Renode to manual runs on real boards."
date = 2026-12-05
draft = true
[taxonomies]
tags = ["verification", "ai-agents", "process", "embedded"]
authors = ["Ralf Anton Beier"]
+++

{% <insight> %}
**An agent factory needs answers to four questions, each from a tool and not
from the agent: where may an agent act, can each check fail, which checks
must run, and does the result work on the target?**

- zwinger and kapsel answer the first: a kernel-enforced box around the agent,
  and a shell whose commands run as signed WebAssembly components.
- plant, sieve and jig answer the second and third: every check is shown to go
  red on planted bad input, and skipping a check needs a reason a tool can
  defend.
- relay and gale answer the fourth, and show its limit: simulation and
  emulation run in CI, real boards are still run by hand.
{% </insight> %}

The [first post](/blog/i-decide-the-factory-checks/) described the machinery:
one coordinator, one plumber, and repository sessions in boxes. This one opens
the boxes and the checks. Everything here is work in progress; most of these
tools are younger than a month, and their status lines say so.

## Four questions, four kinds of evidence

{% <mermaid> %}
flowchart LR
    a["Where may an agent act?<br><i>zwinger, kapsel</i>"]
    b["Can each check fail?<br><i>plant</i>"]
    c["Which checks must run?<br><i>sieve, jig</i>"]
    d["Does it work on the target?<br><i>simulation, Renode, silicon</i>"]
    a --> b --> c --> d
{% </mermaid> %}

Each question has the same shape. An agent will say yes to all four, and an
agent's yes is worth nothing until a tool agrees. The tools below exist
because, for each question, I first relied on the agent and then found out
why that does not hold.

## Boxes: zwinger and kapsel

**zwinger** confines an agent, whichever one runs, and every process it
starts to what one typed profile allows. The profile is a strict YAML file:
unknown keys, relative paths and contradictory grants are refused. zwinger
applies the profile to itself and then starts the agent, so everything the
agent starts inherits the limits.

On Linux it uses Landlock for files and network sockets and seccomp for the
system calls Landlock does not cover, such as io_uring and the kernel
keyring. It needs Linux 6.2 or later and runs on x86_64 and aarch64. The
property I care most about is that it fails closed: if the kernel cannot
enforce a profile, `zwinger run` exits with code 78 and starts nothing. The
tests check that end to end. Writes, reads and network connections outside
the profile are refused, and so is a profile that asks for something the
kernel cannot enforce. Two parts are machine-checked: Kani checks the seccomp
filter against its specification for every system call number on three
architectures, and Verus checks the path rules. Planted bugs in both must make
the proofs fail.

On macOS zwinger is a prototype built on Apple's Seatbelt sandbox, tested on
a macOS CI runner, without proofs. Filtering network traffic by host name is
planned; a profile that names hosts is refused today rather than half
enforced. zwinger has had four releases since 26 November.

**kapsel** sits one level up. It is a shell for agents and CI that checks
every command before it runs, then runs it as a signed WebAssembly component.
`kapsel check` runs nothing; it parses the script, refuses constructs it does
not handle and names the rule it applied. A command that passes is compiled
to a component, signed with sigil, and verified again before every run. The
component links no WASI: it can import only kapsel's own host interface, and
the host refuses any path outside the grants, as if the file did not exist.
CI runs 36 scripts through kapsel and through dash with GNU coreutils and
compares output, exit status and files.

kapsel started in August 2025 as a component for file operations in Bazel
builds, and was renamed and rebuilt in November 2026. What is released today
is that file-operations component. The shell is on the main branch and
unreleased; its first release is planned as v0.3.0.

The two are meant to work together: zwinger as the box the kernel enforces,
kapsel as the shell inside it whose every command is a signed component. The
handover, in which zwinger passes its grants to kapsel and kapsel runs on
kiln, our WebAssembly interpreter and runtime, is planned for kapsel v0.4.0
and not built yet.

**Remote, today, means signed and the same everywhere.** Neither tool runs a
job on another machine. What they provide is the precondition for it: release
artifacts signed with cosign and carrying SLSA provenance, a kapsel component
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
a control as failed when the planted run passes (fail-open), when the
unchanged run is already red, or when nothing was compared at all.

plant tests itself the same way; one of its own controls plants an input for
which its fail-open detection must report a failure. relay and sigil run
plant in their CI, warte runs it through jig, and five repositories carry a
manifest. plant has had six pre-releases since 18 November.

**sieve** decides which heavy CI jobs a pull request touches. It derives
each job's inputs from the build graph (Cargo, Zephyr, Bazel, WIT) instead
of hand-written path lists, and when it is unsure, everything runs. A change
to a workflow file, to `Cargo.lock`, or to a path no job claims runs
everything. On gale's history, sieve's decisions matched the earlier Python
script it replaces in 400 of 400 cases. Its checks live in plant on purpose,
so that the tool that decides and the tool that checks it stay apart. A
version of sieve that selects nothing must fail every one of those controls.

The honest number from sieve so far is a small one. Replayed over warte's
last 80 merged pull requests, it would have skipped no job: 53 changes ran
everything and 27 touched all three job classes. For warte, sieve shows it
does not skip wrongly; it saves no time there yet.

**jig** is the shared CI baseline: two reusable workflows and a checker that
every repository is meant to call, pinned by commit. It checks that every
action is pinned to a full commit hash, guards self-hosted runners against
pull requests from forks, and reads sieve's verdict: a skipped job passes
only if sieve did not select it. One of jig's controls plants
`actions/checkout@v4`, a tag instead of a commit hash, and expects `jig pins`
to go red. A second set of controls replaces the real gates with ones that
are always green, and every one of those must report fail-open; that shows
the real gates' passes are not empty.

jig runs in shadow mode in warte and relay: its checks run on every pull
request but are not required yet. Its own plan sets the bar for enforcing
skips in relay: sieve must miss none of at least 200 compared skipped jobs.

## Silicon: relay and gale

The fourth question is the hardest, because the target is not a CI runner.
Two repositories show how far the evidence reaches today, and where it stops.

**relay** is the application layer: a stream-based component framework for
safety-critical real-time systems, fused by meld, compiled for the
microcontroller by synth, and meant to run on gale. Its development is
requirement-first: 245 software requirements and 287 verification artifacts
in rivet, and a gate that fails when a test linked to a requirement no
longer runs. Verus contracts cover the mission crates, Kani covers the
engines, Rocq models cover several engines and Lean covers parts of the
control and timing algebra. relay's README states the gaps itself: the
flight control cascade has no Verus target, its estimator is property-tested
rather than proved, and MC/DC coverage of the composed pipeline is 0 of 2,713
conditions, because the coverage harness cannot yet drive it.

What relay runs in CI is simulation. Two of its 13 required checks are a
Gazebo software-in-the-loop run and closed-loop Monte Carlo campaigns. relay
has a Renode script for an STM32H743 board, but no CI job runs it yet, and
relay has not run on hardware. Its first hardware target is planned and
written down as a feature: a Pixhawk 6X-RT flight controller, with hardware
access read-only until an explicit go for flight.

**gale** is a Rust reimplementation of the Zephyr kernel primitives, with
proofs on its source, and it hosts gust, a small operating system built from
WebAssembly components. The
[July post](/blog/verified-os-on-silicon/) showed gust on three boards. What
has changed since then is how the evidence is produced:

| Evidence | Where it runs | Required to merge | What it shows |
|---|---|---|---|
| gust on Renode, 17 targets | CI, every pull request | yes | the dissolved image boots and its scheduler runs to completion on emulated Cortex-M3 boards |
| Zephyr semaphore suite on Renode | CI, three boards (M4F, M33, R5) | no | Zephyr's own tests pass with gale's kernel code in place |
| Engine benchmark on Renode | CI, weekly | no | timing on an emulated board, 10,000 samples per build |
| Boards on the desk | by hand, results committed | no | the compiled code drives real hardware to the real effect |

The required Renode job builds its images from source in the run instead of
using committed binaries, because a check on 11 November found that only one
of 17 committed images still matched its source. The job then took 1 minute
26 seconds in a recent run. The optional Zephyr job pulls a board resource
from the network, and on 2 December one of its three legs failed for that
reason alone; the other two passed. That is the reason it is not required.

The emulator has a limit that the boards make visible. Renode models the
memory protection unit's registers but does not enforce them: a write
outside the permitted region lands, with no fault. The July post called
protection on silicon "designed and unbuilt". It has since been run on a
NUCLEO-G474RE board: the denied write faults, and a control run that grants
the same range falls through, so the fault comes from the region table and
not from anything incidental. That result came from a board on the desk,
which is why the table keeps the boards in its last row even though they are
not in CI.

gale states the limits of its proofs as plainly as its results. The proofs
are on the source. Some Verus modules are trusted rather than verified, many
Rocq statements are still admitted, and the Rocq models are not connected to
the Rust code. The compiled code that runs on the boards is tested against
the WebAssembly runtime, not proved equivalent to it.

## What this means for working with agents

The four questions map to four places where an agent's claim used to be the
only evidence. For each one, the answer now comes from somewhere else:

- **Where may an agent act:** the kernel decides, and refuses to start when
  it cannot.
- **Can a check fail:** a planted input decides, before the check counts.
- **Which checks must run:** the build graph decides, and when in doubt
  everything runs.
- **Does it work:** simulation and emulation decide on every change; the
  board decides, by hand, for the properties an emulator cannot show.

The gaps are in the same places as the plans: zwinger on macOS and the
Raspberry Pi, kapsel's first release and the handover to zwinger, jig moving
from shadow mode to required, Renode for relay in CI, and real boards in CI
for gale.

{% <note kind="warning"> %}
Everything here is work in progress. The release counts, job times and
replay numbers are from the repositories on 2 December 2026, most of them
from tools younger than a month.
{% </note> %}
