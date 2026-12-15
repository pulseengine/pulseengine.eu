---
name: delegate-by-cost
description: "Use BEFORE EVERY Agent (Task) call to choose `model:`, and when a delegated tier fails the same check twice. Mechanical work with an exact check goes to haiku."
metadata:
  author: pulseengine.eu
  version: "0.4.0"
---

# Delegate by cost — choose `model:` before every Agent call

**When to use:** before every Agent call, to choose `model:`, and when a delegated tier has failed the same check twice and the question is retry, escalate or stop. Also fires on "use a cheaper model", "try haiku first" or "escalate it". The rule: mechanical work with an exact check (grep, census, count, extract, file:line list, build-and-test against a red/green test) goes to `model: haiku`; `sonnet` only where the subtask needs judgment that is not top-tier. Why: haiku's cache read costs a twentieth of opus's (a quarter past 100K-token prompts) while sonnet's costs half. Composes with oracle-gate-a-change, claim-verification and proof-synthesis.

**Every Agent call gets an explicit `model:`.** A call without one runs on the parent's model and
the parent's price (unless a default subagent model is configured); that is the default you are
overriding, not a neutral choice.

## The rule

From an `opus` or `fable` parent:

- **Mechanical work with an exact check → `haiku`.** Grep, census, count, extract, "read these N
  files and list which declare X", a build-and-test loop against a test that goes red. The check
  is a count, a `file:line` list you can spot-check, a test run, `rivet check`, a schema
  validation. For read-only locate work, `subagent_type: "Explore"` with `model: haiku`: Explore's
  built-in default resolved to an older haiku on 2026-10-29, at ten times the current haiku's
  input and cache-read rates.
- **Judgment that is not top-tier → `sonnet`.** Multi-file reading where the answer is not a
  closed list, a routine edit under a test, a first-pass review whose findings you will grade.
- **Cold adversarial review → `opus`.** A separate agent with no author context, which runs
  probes or mutants, not only reads. A review of a diff goes to `opus` even when it must execute
  the defect.
- **An open-ended audit for silent wrong answers with no diff to anchor on (a miscompile, a wrong
  result at exit 0), or a design lane with its correctness argument → `fable`**, only with
  the owner's approval for that case, under the lane rules in the next section.
- **Real design, ambiguity, cross-cutting judgment → stay on the parent tier**, or do it yourself.
- **No cheap check → no delegation.** If grading the answer means re-deriving it, do the work at
  the tier you are on.

Never use `subagent_type: "fork"` for a tier change: a fork inherits the parent's model and
ignores `model:`.

## When the top tier earns its price

The owner's rule since 2026-12-10: `opus` reviews, `fable` executes. Narrowed
the same day: `fable` executes only where there is no diff to anchor on.

**Every `fable` run needs the owner's approval for that case.** This is the
owner's rule since 2026-12-09. A row below says where `fable` may be worth
asking for, not that it may be started. Without the approval, the work runs on
`opus`.

`fable` is worth its price on two kinds of work, and only there. Each kind
below cites cases from the 2026-12-09 study and the replays.

| send to `fable` | because | cases |
|---|---|---|
| **An open-ended audit for silent wrong answers, with no diff to anchor on** (a miscompile, a wrong result at exit 0) | the lane must build its own reproducer before anyone knows the bug exists | loom#575 (two component miscompiles, each with a wasmtime reproducer, from one gate audit; in the replay only `fable` executed both) |
| **An open-ended lane whose deliverable is a design and its correctness argument**, checked by a verifier | the work is the argument | loom's narrow-div pass (~1,050 lines, 12 tests; synth measured −9.7% to −15.4%); synth's Cortex-M4 cycle model and gap attribution |

**Cold adversarial review goes to `opus`.** The reviewer is a separate agent
with no author context, and it must run probes or mutants, not only read. Until
0.74.1 this was a `fable` row, from meld (the author lane missed a regression
that a cold `fable` reviewer caught with probes and 5 mutants), relay#675–#689
and spar's mutation test on "closes #321". The replays moved it down: on meld's
and relay's reviews `opus` found what `fable` found in 2 of 2 runs each, and
showed it by running something. In meld's replay both `opus` runs executed the
wrong answer with probes, so a diff review stays on `opus` even when the defect
must be executed. meld's cold review found one regression.

The audit row is a precaution after one miss, not a result of the move-down
rule. In loom's replay `opus` found 0 of 2 miscompiles, at one run per tier,
and `fable` was never re-run.

Everything else starts lower: `opus` integrates, gates, merges and reviews;
`sonnet` does first-pass review and routine edits under a test; `haiku` does the
mechanical tails.

**A `fable` lane hands back its tails.** Rivet entries, CHANGELOG lines, lockfile
bumps, gate re-runs and PR text go back to the parent or to a cheaper worker. They
do not run inside the top-tier lane. The lane returns findings and a committed
patch.

**A `fable` lane never waits.** Its median run was 3,944 s, against 648 s for
`opus`. Fable waste in the study was mostly waiting: on cargo or bazel builds, a
353 MB download, a mathlib build from source that nobody asked for, and "waiting
for the test run" as a final report. Start long builds before the lane, in its
own per-worktree target dir, or have the lane end at "build started" and return.
Never let six lanes build in parallel on one disk: meld's six did, and left
6.6 GB free.

**A `fable` lane commits as it goes.** 15 of 59 `fable` runs ended on a login or
usage-limit error: 13 on login, 2 on the usage limit. A run that ends this way
can still report `finished`. Their work survived only where
it had been committed (meld's salvaged WIP; loom's narrow-div pass, recovered
from an uncommitted tree). Brief every top-tier lane to commit to its worktree
branch at each green step. Treat a final report that is a harness error as a
failed run, whatever the finished flag says.

**Author and reviewer are two agents.** A lane does not review its own patch.
The cold reviewer gets the diff and the oracle, not the author's reasoning
([`claim-verification`]).

### The 2026-12-09 study, and what it cannot show

This covers 399 subagent runs on one workstation, from 2026-11-20 to 2026-12-09. Costs
are list price from the rate table below, with usage deduplicated per message.

| model | runs | total | median per run | median wall time |
|---|---|---|---|---|
| `fable` | 59 | $1,105.69 | $10.54 | 3,944 s |
| `opus` | 177 | $960.97 | $2.97 | 648 s |
| `sonnet` | 149 | $86.19 | $0.40 | 112 s |
| `haiku` | 14 | $0.12 | $0.01 | 18 s |

`fable` was 15% of runs and 51% of cost. Per cache-read token it costs only a
quarter more than `opus`, so the gap per run comes mostly from run length, which
is the waiting above. The cases come from the meld, loom, spar, relay and synth
sessions' own reports.

The study cannot show that `fable` beat `opus` on the same task: no task ran on
both. The only natural pairs were four fixer runs on this site, and all of them
passed. The `fable` lanes also got longer budgets and "dig deep" briefs. The
table above is a pattern, not a measurement. It becomes one only after the
replays in the next section.

### Replays: a past `fable` lane, re-run on cheaper tiers

The owner chose replays over new `fable` runs (2026-12-09). Each replay gives a
cheaper tier the original `fable` prompt word for word, on the same commit, with
only paths changed and with the later issues and history out of bounds. The
`fable` run's report is the answer key.

First replay: loom's gate audit at 1617331, which found loom#575 (two component
miscompiles).

| | `fable` (original) | `sonnet` | `opus` |
|---|---|---|---|
| miscompiles found (of 2) | 2, both executed | 1 (`forward_global_shim`), by output inspection | 0 |
| other gate findings, of `fable`'s 7 | — | 4–5 (two readings) | 4–5 (two readings) |
| list-price cost | $9.28 | ~$2.51 | ~$3.20 |
| wall time | 863 s | 838 s | 503 s |

One run per tier is an anecdote. It does not show that `opus` is weaker than
`sonnet` here. It does show that the most valuable finding, an executed
reproducer of a silent wrong answer, came from the `fable` run. That is why the
first row of the routing table stays on `fable`.

The rule for every replay: if `sonnet` or `opus` finds what `fable` found in at
least half of its runs, move that row down a tier.

Second and third replays, two runs per tier on the cold-review row: meld's
adapter review and relay's input-handling review (#675–#689).

| cold review | `opus` | `sonnet` |
|---|---|---|
| meld adapter review: the regression | found and executed by probe, 2 of 2 | described in 1, missed in 1 |
| relay input-handling review: both top defects | found in 2 of 2, effect shown in simulation | found in 2 of 2 by reading, effect shown in neither |

Disk contention confounded both `sonnet` runs on meld. `opus` met the rule on
both tasks, so cold review moved to `opus` in 0.74.1. The open-ended audit
stays on `fable` as a precaution after loom's one miss (`fable` 2, `sonnet` 1,
`opus` 0), one run per tier, with `fable` never re-run. The move-down rule did
not put it there.

## Why haiku, not "one rung down"

Delegated work is dominated by **cache reads**: the subagent re-reads its growing context every
turn. Measured over this repo's own down-routed subagent traffic (2026-10-29 transcript study):
613M cache-read tokens against 3.5M output tokens. So the cache-read rate is the price that
matters, and on it the tiers are not evenly spaced.

Rates per MTok as published on 2026-10-29 (platform.claude.com pricing page):

| rung | input | cache read | output |
|---|---|---|---|
| `haiku` (prompt ≤ 100K) | $0.10 | $0.01 | $0.50 |
| `haiku` (prompt > 100K) | $0.50 | $0.05 | $2.50 |
| `sonnet` | $2 | $0.10 | $10 |
| `opus` | $4 | $0.20 | $20 |
| `fable` | $10 | $0.25 | $50 |

On cache reads, `sonnet` is half of `opus` and `haiku` is a twentieth; `opus` is only a fifth
below `fable`. A sonnet hop halves the bill; a haiku hop removes about 95% of it, or 75% once
the worker's prompt passes 100K tokens. Rates move:
re-read them from the `claude-api` skill or the pricing page before quoting a figure.

## Is it worth delegating at all

Normalize the parent tier's cost to `1`. Let `r` be the worker's cost as a fraction of it, `p`
the chance its answer passes your check, `v` the cost of the check. Delegating pays when
**`r + (1-p)·(1 + v) < 1`**. With a near-free mechanical check (`v ≈ 0`) that is `p > r`: at
`r ≈ 0.05` the worker need be right one time in twenty. When the check costs what producing
costs (`v ≈ 1`), the bar rises past one in two and the ladder is a cost trap.

## The procedure

1. **Name the oracle before dispatching.** An oracle written after you have seen a plausible
   answer gets shaped to fit it.
2. **Skip delegation for a handful of tool calls.** The handoff costs more than the work.
3. **Dispatch at the lowest plausible tier, `model:` explicit.** State the deliverable in a closed
   format, require every claim to rest on something read, and keep the expected answer out of the
   brief.
4. **Grade against the oracle, not the worker's summary** ([`claim-verification`]).
5. **On a pass, stop.** Do not re-verify on a higher tier.
6. **On a failure, tell the kinds apart.** A *mechanical* failure (wrong count, bad `file:line`,
   red test, invalid schema) → retry, then escalate. A worker that *disagrees with your judgment*
   and cites evidence → re-derive from its evidence first; the parent is not the oracle.
7. **Retry once within the tier, carrying the oracle's failure output** (the diff, the failing
   assertion, the wrong count), never the same brief again ([`proof-synthesis`]).
8. **Escalate one rung at a time** (`haiku` → `sonnet` → `opus` → `fable`), same oracle. Raising
   `effort` on the same tier is a cheaper step than a tier jump; try it first.
9. **At the top rung, one attempt, then stop and post a `needs-decision` card** through
   [`factory-notice`] with concrete options, and carry on with independent work. Two rungs failing
   the same oracle is evidence about the task, not only the models.
10. **Record the class.** "X fails below sonnet" is reusable; a class that failed the ladder once
    starts at the rung that worked ([`capture-session-learnings`]).

Workers do not re-delegate: one driver, one ladder, one oracle. When delegating writes, use
`isolation: "worktree"` and a build or test as the oracle.

## The reminder hook

The plugin's PreToolUse hook on the Agent tool adds a one-line reminder to the session when an
Agent call has no `model:` and its `subagent_type` is absent, `general-purpose` or `claude`. It
never denies or alters the call. The reminder arrives with that call's result, so it shapes the
*next* call, not the one that triggered it. It is throttled per session: the first such call,
then every 10th consecutive one; a call that sets `model:` resets the count.

## What this is based on

- **The `model:` override routes** (2026-10-14): counted from the workers' own request records, not
  asked of them. One read-only census brief run at three tiers returned identical, correct answers;
  the parent had it wrong. That is why step 6 exists.
- **The first version of this skill did not change behaviour** (2026-10-29 transcript study,
  1,531 sessions): it was invoked 0 times; only its description steered. Explicit `model:` rose from
  19% to 54% of Agent calls, mostly where the user spelled out the ladder, and was decaying (41 of
  177 down-routed in the latest week). 187 Agent calls without `model:` ran on opus, and Explore
  use fell from 143 to 3. Most down-routing went opus → sonnet, the smaller saving. Hence the
  description now names the trigger moment, the rule now says haiku, and the hook reminds.
- **Not exercised: escalation.** One case in the study. Steps 7–9 are reasoned design, not
  measurement.
