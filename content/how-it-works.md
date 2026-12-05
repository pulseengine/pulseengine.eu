+++
title = "How it works"
description = "The method behind PulseEngine: AI agents write the code, machine-checked gates decide what merges, and the numbers that show how well this works are read from data files when the site is built, the poor ones included."
template = "how-it-works.html"
aliases = ["/about/"]
+++

When code is cheap to write, the expensive part is knowing that it is right.
PulseEngine is built on a bet about that: if AI agents write the code, machine
checks have to decide what is accepted, and the checks themselves have to be
shown to work. The maintainer decides what should exist. Agents write the code,
the tests and the pull requests. Gates that a machine evaluates decide whether
a change merges. Because no person types the result of a check, the results can
be published as they come out. The numbers on this page are read from data
files each time the site is built, and a poor number stays on the page until
the work behind it improves.

## The loop {#loop}

<!-- how:loop -->

The last step is what makes it a loop. A defect that reached the main branch
is recorded in the incident ledger, and its entry is closed only when a new gate
exists and has been shown to go red on the old bug. A rule that lives only in a
decision or a design document is not a gate, and that is where the method has
leaked so far
([I decide, the factory checks](/blog/i-decide-the-factory-checks/)).

## What the gates are {#gates}

**Required checks.** Branch rules let a pull request merge only when its
required checks pass, and repositories with a merge queue test each change
against the latest main before it lands. A check is evidence only if it can
fail, so plant feeds checks an input they must reject and fails when a check
stays green ([Green by default](/blog/green-by-default/)). Not every repository
has the same set of required checks yet, and how many do is not measured yet.

**Traceability.** [rivet](https://github.com/pulseengine/rivet) keeps
requirements, design decisions, code and tests as typed artifacts in git, and
`rivet validate` fails the build on a broken link. This site holds its own
requirements in rivet; the share that has a verifying test is in the panel
below.

**Proofs, where they exist.** Some repositories carry machine-checked proofs:
Verus contracts on Rust source, Kani bounded model checks, and Rocq and Lean
proofs over models. A proof covers the property it states, under the
assumptions its repository lists as trusted, and nothing beyond that. Whether
every proof-carrying repository runs its proof check as a required check is the
objective *Every verified claim is backed*, and it is not measured yet.

**Signed releases.** The tool releases that
[varve](https://github.com/pulseengine/varve) delivers carry a checksum file
signed with the releasing repository's GitHub Actions identity, and varve ships them as one signed,
dated, digest-pinned layer, so a build can name the exact binaries it ran.
[sigil](https://github.com/pulseengine/sigil) signs components and attaches
provenance. Whether a consumer can check a whole release, trace and coverage
and attestation, with one command is the objective *One-command evidence
bundle*.

**Claims about this site.** `claims.yaml` ties each statement this site makes
about its own machinery to a check that fails the build when the statement
stops being true. This page is one of them: its template and its text may not
contain a digit, so a figure cannot be typed in by hand.

## What is measured, and where the numbers come from {#measured}

Every figure below comes from a file at build time. None is typed in. A source
that is missing renders as unavailable, and each figure shows the date it was
measured, so an old number looks old.

| Figure | File | Written by |
|---|---|---|
| Claims holding, rivet coverage, current layer | `data/evidence.json` | `scripts/build-evidence.py`, at every build |
| North Star objectives | `data/north-star.toml` and `data/north-star/` | the North Star measurement scripts, monthly |
| Escapes and catches | `docs/incidents/run.json` | the incident ledger, monthly |
| varve layers | `static/layers.json` | `fetch-layers`, at every deploy |
| Verification reports | `static/reports/index.json` | `fetch-reports`, at every deploy |

The North Star is where the work is heading: an assessor can re-check the
evidence for a WebAssembly component that went from an architecture model to
signed code on a microcontroller, built with open tools only. It has no date.
Each objective names the indicator that measures it and a guard metric, because
agents work toward whatever a gate counts. An objective that no script measures
yet says so, and never shows zero.

<!-- how:measured -->

## What is not measured yet {#not-measured}

These have no instrument yet, or only a partial one. They are listed so that
the gaps are visible. None of them should be read as zero.

<!-- how:unmeasured -->

- **How much of the merged code a person read.** The maintainer reviews
  decisions, statements and rules, not every diff, and nothing counts how much
  code was read before merge.
- **Escapes no signal sees.** The ledger finds defects through a red main
  branch, reverts and later fixes that name the change. These are heuristics: a
  defect that never triggers one of them is not counted.
- **gale's trusted base.** The number of functions Verus trusts without
  checking is counted by hand from a checkout; there is no machine-readable
  source the panel could read.
- **An independent assessment.** No assessor or authority has audited any part
  of this, and no tool has been through tool qualification.

## Where it stands {#status}

Everything here is work in progress, and none of it is production-ready. The
[tool directory](@/tools.md) gives each tool's status through its README, the
[evidence](@/evidence.md) pages hold the reports, layers, objectives and
timeline in full, and [Run it yourself](@/adopt.md) links each quick start.
The posts that explain the method are
[Code got cheap. Trust didn't.](/blog/code-got-cheap-trust-didnt/),
[Green by default](/blog/green-by-default/) and
[I decide, the factory checks](/blog/i-decide-the-factory-checks/); the
[objections we take seriously](/blog/eight-ways-we-could-be-wrong/) are written
down as well.
