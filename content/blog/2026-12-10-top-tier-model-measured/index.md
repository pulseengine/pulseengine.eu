+++
title = "What a top-tier model bought us, measured"
description = "We ran Claude Fable as a subagent next to opus, sonnet and haiku over 399 runs, then replayed two of its reviews on the cheaper tiers. Where the top tier earned its price, where it did not, and the routing rules we changed."
date = 2026-12-10
draft = true
[taxonomies]
tags = ["process", "ai-agents", "orchestration", "deep-dive"]
+++

{% <insight> %}
**Send each kind of work to the cheapest model that passes an exact check, and spend
the top tier only where no cheap check exists yet.** A lockfile bump has an exact
check, so it goes to the smallest model. Root-causing a silent wrong answer, a cold
adversarial review and a design with its correctness argument have no check until
someone builds one, and that is where the top tier pays. Over 399 subagent runs,
fable cost a median 3.5 times opus per run and took 6 times as long. In two blind
replays, opus found the top defect in all four of its runs. We now route by kind,
cap each top-tier run and approve it case by case.
{% </insight> %}

## The idea: price the check, not the model

Agentic work splits into pieces, each sent to a subagent on a model we choose. The
question per piece is what it costs to know the answer is right.
When that check is exact and cheap (a count, a red/green test, a schema validation,
a build), any model that passes it is good enough, and the cheapest one wins. When
the check is the hard part, a cheap model's answer has to be re-derived before
anyone can trust it, and the saving is gone.

{% <mermaid> %}
graph TD
    W["a piece of work"] --> Q{"what checks the answer?"}
    Q -->|"exact and cheap: count, test, schema, build"| H["haiku: mechanical tails"]
    Q -->|"findings someone will grade"| S["sonnet: routine edits, first-pass review"]
    Q -->|"judgment, integration, gates"| O["opus: default top tier"]
    Q -->|"nothing yet: the check must be built"| A{"owner approves this run, with a cap?"}
    A -->|yes| F["fable: root-cause, cold adversarial review, design with its argument"]
    A -->|no| O
{% </mermaid> %}

A worked example from meld, our component fuser. A lane wrote four commits that
fixed adapter bugs in the Canonical ABI. The tails of that work (requirement entries,
changelog lines, gate re-runs) each have an exact check, so they belong at the
bottom of the ladder. Whether the commits introduced a new wrong answer had no check
at all until a reviewer wrote the fixture that exposed one. A cold reviewer on fable,
with no author context, did: a probe on which the fused component returned a
different value from the unfused one at exit 0, plus five mutants to show the tests
could go red. The author lane, on the same model, had missed it.

## What we measured

The data is 399 subagent runs from 20 November to 9 December 2026, on one
workstation, across our repositories. Cost is list price from token counts,
deduplicated per message. Different models got different work, so the table shows a
pattern, not a controlled comparison. Outcome quality was not scored: each run has a
finished flag, tool-error counts and its final report.

| model | runs | median cost per run | median wall time |
|---|---|---|---|
| fable | 59 | $10.54 | 3,944 s (66 min) |
| opus | 177 | $2.97 | 648 s (11 min) |
| sonnet | 149 | $0.40 | 112 s |
| haiku | 14 | $0.01 | 18 s |

Fable was 15% of runs and 51% of cost. Its median run cost 3.5 times opus and took
6.1 times as long; opus cost 7.5 times sonnet. Haiku ran 14 times in three weeks,
while session reports name changelog lines and gate re-runs done inside top-tier
lanes. That is the first improvement target.

### What the top tier did

By keyword class, which is noisy, the 59 fable runs were 17 design lanes, 7 reviews
or audits, 6 performance lanes, 5 build-and-fix lanes, 2 mechanical jobs, 1 research
question and 21 that matched more than one class. Twelve ran longer than 10,000 s;
the longest ran 37,150 s.

The strongest run was a gate audit of loom: 863 s, $9.28 and 78 tool calls for two
reachable miscompiles, each with a reproducer executed in wasmtime. It also said
that figures in its own brief did not reproduce. 13 of 59 runs (22%) corrected their
brief or an earlier hypothesis, and 25 of the 44 runs with a report used a paired
control, red on the base and green on the fix.

The waste was mostly waiting. Across the 59 runs the median share of wall time spent
idle on background builds and poll loops was 42%, against 4% building or testing and
2% editing (a timestamp estimate). Some waste was routing: a $7.59 lockfile sweep
ran on fable, and session reports from earlier months add a Lean 4 refactor whose
own brief called it mechanical. Six meld
lanes built in parallel on one disk, left about 40 GB of build output and took free
space down to 6.6 GB. Published runs show the same shape. Braintrust measured 130 to
194 minutes for Fable 5.2 against 11 to 20 for GPT-6 Sol on three of its own tasks,
with 42% of spend before the first edit, at one run per cell
([Braintrust](https://www.braintrust.dev/evals/fable-52-vs-gpt-62-coding-agents),
medium confidence).

### How the runs ended

15 of the 59 fable runs (25%) ended on a harness error instead of a report: 13 on an
expired login and 2 on the model's usage limit. All 15 still carried the finished
flag. They had done a median of 129 tool calls each and account for 30% of fable's
cost. Their work survived only where it had been
committed; a loom optimisation pass of about 1,050 lines with 12 tests was salvaged
from an uncommitted tree. Of the rest, 40 ended with a report, 3 with a progress note
while builds still ran, and 1 was killed during a gate wait. The lower tiers ended
the same way far less often: opus in 3 of 177 runs, sonnet in 4 of 149, haiku in 0
of 14. Published evidence on mid-task cut-offs and lost work is anecdotal.

### Replays: the same task on cheaper tiers

None of that says whether a cheaper tier would have done the same work, so we
replayed two past fable tasks: the original prompt word for word, the same commit,
later history out of bounds, two runs per tier. We read every output against the
original report.

The first was the meld adapter review from the example above. The original fable
reviewer took 4,248 s and $11.35 and found one wrong-answer regression by running a
probe.

| run | the regression | how | anything beyond the original |
|---|---|---|---|
| opus 1 | found | probe run | a second, smaller gap found by reading |
| opus 2 | found | probe run | a second wrong-answer class, also run |
| sonnet 1 | described | reading only | wrote the probe fixture but could not run it |
| sonnet 2 | missed | none | reported no wrong-answer defect |

All five reviews flagged the same problem in an edited requirement. The two sonnet
runs had the worst of the disk: one never got a build going, and the other's first
build took 110 minutes. That confounds the sonnet column.

The second was an input-handling review of relay. All four replays found the two
defects the original ranked highest, reporting 19, about 20, 18 and 12 findings in
total. Both opus runs showed the worst defect's effect end to end in simulation;
neither sonnet run did, and one marked it as suspected.

On these two tasks opus matched the top tier in all four runs and once went further.
Sonnet matched it where reading was enough and fell short where the defect had to be
run. Two runs per tier is an anecdote: single-run pass rates move by 2.2 to 6.0
points between identical runs ([arXiv 2602.07150](https://arxiv.org/abs/2602.07150),
high confidence). The outside numbers point the same way. In VentureBeat's test on an
8,400-line codebase, Fable 5.2 passed 10 of 15 at $8.90 per pass and Opus 5.5 passed
9 of 15 at $3.22 per pass, a gap the authors judge too small to call
([VentureBeat](https://venturebeat.com/ai/claude-fable-5-2-cost-three-times-as-much-as-opus-5-5-for-nearly-the-same-results-in-a-venturebeat-bug-fixing-test),
high confidence for the numbers, medium for any generalisation).

### Cold review pays, on any tier

In meld the author lane and the reviewer that caught its regression ran on the same
model; the fresh context made the difference. A controlled 2026 study found a
cross-model reviewer not significantly better than a fresh session of the same
model, while one review of each kind caught 56.7% of planted errors against 42.7%
for two same-model reviews ([arXiv 2610.01471](https://arxiv.org/abs/2610.01471),
medium confidence). A fable adversarial-review lane on rivet used about 162k tokens
over 6 h 17 min and found one high-severity defect, which was fixed before the
v0.44.0 tag. That is the kind of work the top tier is for.

## What we changed

The rules live in the `delegate-by-cost` skill of our agent plugin, which sessions
are told to use before they start a subagent.

- **Route by kind.** Fable gets three kinds of work: reproducing and root-causing a
  suspected silent wrong answer, cold adversarial review that runs probes or mutants,
  and a design lane whose deliverable is the design and its correctness argument.
  Opus integrates, gates and merges. Sonnet does routine edits under a test and
  first-pass review. Haiku takes the mechanical tails. Every subagent call names its
  model, because a call without one inherits the parent's
  ([Claude Code subagents](https://code.claude.com/docs/en/sub-agents)).
- **Lane rules.** A top-tier lane hands its tails back to a cheaper worker and never
  waits: long builds start before the lane, in their own target directory, or the
  lane ends at "build started". No more parallel lanes building on one disk.
- **Commit as you go.** Every top-tier lane commits to its worktree branch at each
  green step. A final report that is a harness error counts as a failed run, whatever
  the finished flag says.
- **Author and reviewer are two agents.** The reviewer gets the diff and the check,
  not the author's reasoning.
- **Caps and approval.** Since 9 December the default top tier is opus. Each fable
  run needs the owner's approval, naming its kind, a cap on tool uses and tokens, and
  why opus will not do. The CLI has hard caps (`--max-turns`, `--max-budget-usd`);
  the API's task budget is a soft hint
  ([CLI reference](https://code.claude.com/docs/en/cli-reference),
  [task budgets](https://platform.claude.com/docs/en/build-with-claude/task-budgets)).

## What we still don't know

The research we read names seven gaps in the published evidence. Our data touches
each without closing any:

- **Cost, wall time and outcome per task class on real repositories.** Outcome is
  not scored here.
- **Where the time goes in unattended top-tier runs.** Our 42% idle share is a
  timestamp estimate from one workstation.
- **Claimed-done against actually-done.** We count 15 runs that claimed to finish
  and did not, but have not graded the other 44.
- **Cold or cross-model review of model-written code, with real bugs and execution.**
  The meld case is one instance.
- **Replays of historical tasks on a mid tier, repeated, with clustered intervals.**
  Ours are two tasks at two runs per tier.
- **Downstream quality.** Rework, review load and later defects are missing here too.
- **Incident and loss rates.** Our 25% cut-off rate is one measured rate, on one
  machine, over three weeks.

Each replay a cheaper tier passes moves that kind of work down a rung. The numbers
above are where we start, bad ones included.
