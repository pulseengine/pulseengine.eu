+++
title = "What a top-tier model bought us, measured"
description = "We ran Claude Fable as a subagent next to opus, sonnet and haiku over 399 runs, then replayed three of its reviews on the cheaper tiers. Where the top tier found more, where opus matched it, and the routing we run now."
date = 2026-12-10
draft = true
[taxonomies]
tags = ["process", "ai-agents", "orchestration", "deep-dive"]
+++

{% <insight> %}
**Send each piece of work to the cheapest model that passes an exact check, and
spend the top tier only where no cheap check exists yet.** Over 399 subagent runs on
different work, the median fable run cost 3.5 times the median opus run and took 6
times as long. We replayed three of fable's reviews on cheaper tiers. In a loom gate
audit, fable executed two miscompiles and opus found neither, at one run per tier.
In two cold reviews, of meld and relay, opus found the top defect in all four of its
runs. Since 9 December opus is our default top tier and each fable run needs the
owner's approval.
{% </insight> %}

## The idea: price the check, not the model

Agentic work splits into pieces, each sent to a subagent on a model we choose. The
question per piece is what it costs to know the answer is right. When that check is
exact and cheap (a count, a test, a schema, a build), any model that passes it is
good enough, and the cheapest one wins. When the check is the hard part, a cheap
model's answer has to be re-derived before anyone can trust it, and the saving is
gone.

{% <mermaid> %}
graph TD
    W["a piece of work"] --> Q{"what checks the answer?"}
    Q -->|"exact: count, test, schema, build"| H["haiku: mechanical tails"]
    Q -->|"a test, or findings someone will grade"| S["sonnet: routine edits, first-pass review"]
    Q -->|"judgment, integration, gates"| O["opus: default top tier"]
    Q -->|"no check yet: root-cause, cold review, design"| A{"owner approves this fable run?"}
    A -->|yes| F["fable"]
    A -->|no| O
{% </mermaid> %}

A worked example from meld, our component fuser. A lane wrote four commits that fixed
adapter bugs in the Canonical ABI. The tails of that work (requirement entries,
changelog lines, gate re-runs) each have an exact check, so they belong at the bottom
of the diagram. Whether the commits introduced a new wrong answer had no check at all
until a reviewer wrote the fixture that exposed one. A cold reviewer on fable, with
no author context, did: a probe on which the fused component returned a different
value from the unfused one at exit 0, plus five mutants to show the tests could go
red. The author lane, on the same model, had missed it.

## What we measured

The data is 399 subagent runs from 20 November to 9 December 2026, on one
workstation, across our repositories. Cost is list price from token counts,
deduplicated per message. No task ran on both fable and opus, and the fable lanes got
longer budgets and "dig deep" briefs. So the table shows a pattern, not a controlled
comparison. Outcome quality was not scored: each run has a finished flag, tool-error
counts and its final report.

| model | runs | median cost per run | median wall time |
|---|---|---|---|
| fable | 59 | $10.54 | 3,944 s (66 min) |
| opus | 177 | $2.97 | 648 s (11 min) |
| sonnet | 149 | $0.40 | 112 s |
| haiku | 14 | $0.01 | 18 s |

Fable took 15% of runs and 51% of cost. Its median run cost 3.5 times opus and took
6.1 times as long; opus cost 7.5 times sonnet. Haiku ran 14 times in three weeks,
although session reports show changelog lines and gate re-runs done inside top-tier
lanes. That is the first improvement target.

### What the top tier did

By a noisy keyword class, the 59 fable runs were 17 design lanes, 7 reviews, 6
performance lanes, 5 build-and-fix lanes, 2 mechanical jobs, 1 research question and
21 unclassified. The strongest run was a gate audit of loom: 863 s, $9.28 and 78 tool
calls for two reachable miscompiles, each with a reproducer executed in wasmtime. 13
of 59 runs (22%) corrected their brief or an earlier hypothesis. Of the 44 runs that
did not end on a harness error, 25 reported a paired or planted control, such as red
on the base and green on the fix.

### Where the wall time went

Across the 59 runs the median share of wall time spent idle on background builds and
poll loops was 42%, against 4% building or testing and 2% editing (a timestamp
estimate). Some waste was routing: a $7.59 lockfile sweep ran on fable. Six meld
lanes built in parallel on one disk, left about 40 GB of build output and took free
space down to 6.6 GB.

### How the runs ended

15 of the 59 fable runs (25%) ended on a harness error instead of a report: 13 on an
expired login and 2 on the model's usage limit. All 15 still carried the finished
flag. They had done a median of 129 tool calls each and account for 30% of fable's
cost. Their work survived only where it had been committed; a loom optimisation pass
of about 1,050 lines with 12 tests was salvaged from an uncommitted tree. The lower
tiers ended the same way far less often: opus in 3 of 177 runs, sonnet in 4 of 149,
haiku in 0 of 14.

### Replays: the same task on cheaper tiers

To see whether a cheaper tier would have done the same work, we replayed three past
fable tasks: the original prompt with paths changed and a replay notice added, the
same commit, later history out of bounds. We read every output against the original
report.

The first was the loom gate audit above, at one run per tier.

| | fable (original) | sonnet | opus |
|---|---|---|---|
| miscompiles found, of 2 | 2, both executed | 1, by inspecting output | 0 |
| other gate findings, of fable's 7 | n/a | 5 | 5 |
| cost | $9.28 | about $2.51 | about $3.20 |
| wall time | 863 s | 838 s | 504 s |

The replays lacked one of the two loom binaries the original had. Both also reported
leads the original did not, which nobody has checked yet. One run per tier does not
show that opus is weaker than sonnet here.

The second was the meld adapter review from the example above, at two runs per tier.
The original fable reviewer took 4,248 s and $11.35 and found one wrong-answer
regression by running a probe.

| run | the regression | how | beyond the original |
|---|---|---|---|
| opus 1 | found | probe run | an alignment gap, by reading only, not confirmed |
| opus 2 | found | probe run | a second wrong-answer class, also run |
| sonnet 1 | described | reading only | wrote the probe fixture but could not run it |
| sonnet 2 | missed | none | reported no wrong-answer defect |

All five reviews flagged the same problem in an edited requirement. The four replays
ran at the same time on one machine and took 17,678 to 21,714 s, including waits on
shared builds. The sonnet runs fared worst: one never got a build going, and the
other's first build took 110 minutes. That confounds the sonnet column.

The third was an input-handling review of relay, two runs per tier. All four replays
found the two defects the original ranked highest. The opus runs reported 19 and
about 20 findings in total, the sonnet runs 18 and 12; none of these were graded for
false positives. Both opus runs showed the worst defect's effect end to end in
simulation, as the original did; neither sonnet run did, and one marked it as
suspected.

So in two cold reviews opus matched the top tier in all four runs. In the one gate
audit it found neither miscompile that fable executed. Sonnet matched where reading
was enough and fell short where the defect had to be run. These are three tasks at
one or two runs per tier: on SWE-bench Verified, single-run pass rates move by 2.2 to
6.0 points between identical runs ([arXiv
2602.07150](https://arxiv.org/abs/2602.07150)). VentureBeat's bug-fixing test had
Fable 5.2 at 10 of 15 passes and Opus 5.5 at 9 of 15, at $8.90 against $3.22 per pass
([VentureBeat](https://venturebeat.com/ai/claude-fable-5-2-cost-three-times-as-much-as-opus-5-5-for-nearly-the-same-results-in-a-venturebeat-bug-fixing-test)).

### A cold reviewer, separate from the author

In meld the author lane and the reviewer that caught its regression ran on the same
model. The reviewer had no author context and ran probes; with one case we cannot say
which of those mattered. A controlled 2026 study on planted errors found a
cross-model reviewer not significantly different from a fresh session of the same
model ([arXiv 2610.01471](https://arxiv.org/abs/2610.01471)). A fable
adversarial-review lane on rivet used about 162k tokens over 6 h 17 min and found one
high-severity defect, which the owner chose to fix before the v0.44.0 tag. We did not
replay it on a cheaper tier.

## What we run now

The rules live in the `delegate-by-cost` skill of our agent plugin, which sessions
are told to use before they start a subagent.

- **Route by kind.** Fable gets three kinds of work: reproducing and root-causing a
  suspected silent wrong answer, cold adversarial review that runs probes or mutants,
  and a design lane whose deliverable is the design and its correctness argument.
  Opus integrates, gates and merges. Sonnet does routine edits under a test and
  first-pass review. Haiku takes the mechanical tails. Every subagent call names its
  model; otherwise it falls back to the agent definition, an environment setting or
  the parent's model ([Claude Code subagents](https://code.claude.com/docs/en/sub-agents)).
- **Lane rules.** A top-tier lane hands its tails back to a cheaper worker, never
  waits on a long build, and commits at each green step. A final report that is a
  harness error counts as a failed run, whatever the finished flag says.
- **Author and reviewer are two agents.** The reviewer gets the diff and the check,
  not the author's reasoning.
- **Owner approval.** Since 9 December the default top tier is opus, and each fable
  run is approved by the owner case by case. This rule sits on top of the skill and
  is not written into it.

Our replays disagree with one row. The skill says to move a kind of work down a tier
when sonnet or opus finds what fable found in at least half of its runs. On cold
adversarial review, opus did so in four of four runs, yet that row still sends it to
fable. The root-cause row has the loom audit behind it, from one run per tier.

## What we still don't know

Outcome was not scored: 15 fable runs carried the finished flag but ended on a
harness error, and the other 44 are not graded. All data comes from one workstation
over three weeks. Rework, review load and later defects are not measured.
