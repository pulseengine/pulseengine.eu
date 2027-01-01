+++
title = "How it works"
description = "The method behind PulseEngine: AI agents write the code, machine-checked gates decide what merges, and the numbers show how well this works, the poor ones included."
template = "how-it-works.html"
aliases = ["/about/"]
+++

When code is cheap to write, the expensive part is knowing that it is right. If
AI agents write the code, machine checks have to decide what is accepted, and
the checks themselves have to be shown to work. The maintainer decides what
should exist. Agents write the code, the tests and the pull requests. In the
repositories that have required checks, gates that a machine evaluates decide
whether a change merges. Because no person types the result of a check, the
results can be published as they come out. The numbers on this page are read
from data files each time the site is built, and a poor number stays on the
page until the work behind it improves.

The rules behind this, for people and agents alike, are in
[How we work with AI](/ai-policy/).

## The loop {#loop}

<!-- how:loop -->

An escape is a defect signal after a merge: `scripts/incident-ledger.py`
flags merges followed by a red main branch, a revert or a later fix that names
them, among other signals. These are heuristics, not confirmed defects.
Selected escapes, near-misses and catches get an entry in the incident ledger,
and an entry is closed only by a merged pull request together with a link to
evidence of the new gate going red on the old bug. CI checks that both links
are there; what the evidence shows is checked by the person closing the entry. A rule that lives only in a decision or a design
document is not a gate, and that is one place the method has leaked
([I decide, the factory checks](/blog/i-decide-the-factory-checks/)).

## What the gates are {#gates}

**Required checks.** Branch rules let a pull request merge only when its
required checks pass, and repositories with a merge queue test each change
against the latest main before it lands. A check is evidence only if it can
fail, so plant feeds checks an input they must reject and fails when a check
stays green ([Green by default](/blog/green-by-default/)). Required checks
differ between repositories, and nothing on this site counts yet which
repository has which.

**Traceability.** [rivet](https://github.com/pulseengine/rivet) keeps
requirements, design decisions, code and tests as typed artifacts in git, and
`rivet validate` fails the build on a broken link. This site holds its own
requirements in rivet; the share that has a verifies link in rivet is in the
panel below.

**Proofs, where they exist.** Some repositories carry machine-checked proofs:
Verus contracts on Rust source, Kani bounded model checks, and Rocq and Lean
proofs over models. A proof covers the property it states, under the
assumptions its repository lists as trusted, and nothing beyond that. Whether
every proof-carrying repository runs its proof check as a required check is the
objective *Every verified claim is backed*, and it is not measured yet.

**Signed releases.** The tool releases that
[varve](https://github.com/pulseengine/varve) delivers carry a checksum file
signed with the releasing repository's GitHub Actions identity. varve ships
them as one signed, dated, digest-pinned layer, so a build can name the exact
binaries it ran. [sigil](https://github.com/pulseengine/sigil) signs components
and attaches provenance. Whether a consumer can check a whole release (trace,
coverage and attestation) with one command is the objective *One-command
evidence bundle*.

**Claims about this site.** `claims.yaml` ties statements this site makes about
its own machinery, one by one, to a check that fails the build when the
statement stops being true. This page is one of them: its template and its text
may not contain a digit, so a figure cannot be typed in as digits.

## What is measured, and where the numbers come from {#measured}

Every figure below comes from a file at build time. A missing data file
renders as unavailable; a missing North Star file fails the build. Most figures
show the date they were measured.

| Figure | File | Written by |
|---|---|---|
| Claims holding, rivet coverage, current layer | `data/evidence.json` | `scripts/build-evidence.py`, at every build |
| North Star objectives | `data/north-star.toml` and `data/north-star/` | the North Star measurement scripts, monthly |
| Escapes and catches | `docs/incidents/run.json` | `scripts/incident-ledger.py`, run by hand so far; a monthly workflow is set up to re-run it and has not completed a run yet |
| Incident ledger entries | `docs/incidents/ledger.yaml` | curated, checked by `scripts/incident-ledger.py` in CI |
| varve layers | `static/layers.json` | `fetch-layers`, at every deploy |
| Verification reports | `static/reports/index.json` | `fetch-reports`, at every deploy |
| Reports by layer and tool | `static/reports/overview.json` | `fetch-reports`, at every deploy |

The North Star is the goal, and it has no date. An assessor should be able to
re-check the evidence for one WebAssembly component that goes from an
architecture model to signed code on a microcontroller, using open tools only. Each objective names the indicator that measures it and a guard metric,
because agents work toward whatever a gate counts. An objective that no script
measures yet says so, and never shows zero.

<!-- how:measured -->

## What is not measured yet {#not-measured}

These have no instrument yet, or only a partial one. The North Star
objectives come first:

<!-- how:unmeasured -->

Outside the objectives:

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
[Code got cheap. Trust didn't.](/blog/code-got-cheap-trust-didnt/) explains why
the method exists, and the
[objections to the method](/blog/eight-ways-we-could-be-wrong/) are written
down as well.
