+++
title = "Opus matched fable in four of five replayed reviews; the median fable run cost 3.5 times opus's"
description = "399 subagent runs and three replayed reviews: opus found and executed the top defect in four of five cold-review runs and missed the loom miscompiles that fable executed. So a review of a diff goes to opus, and fable stays for owner-approved open-ended audits."
date = 2026-12-10
draft = true
[taxonomies]
tags = ["process", "ai-agents", "orchestration", "deep-dive"]
+++

{% <insight> %}
**Opus reviews diffs; fable stays for open-ended audits.** We replayed three of
fable's cold reviews on cheaper tiers. Opus found the top defect in four of its five
runs and executed it in all four. It missed the loom gate audit, with one run per
tier, where fable ran two loom miscompiles in wasmtime (both since fixed in loom
v1.6.0). Over 399 subagent runs the median fable run cost 3.5 times the median opus
run and took 6 times as long; on the same task fable cost about 1 to 2.9 times opus.
From 10 December a review of a diff goes to opus, even when it must execute the
defect. Fable runs only on owner-approved open-ended audits for silent wrong answers
and on design lanes, as a precaution after that one miss. The rule ships as plugin
0.74.0 in the same pull request as this post.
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
    Q -->|"judgment, integration, gates, review of a diff"| O["opus: default top tier"]
    Q -->|"open-ended audit with no diff, or a design"| A{"owner approves this fable run?"}
    A -->|yes| F["fable"]
    A -->|no| O
{% </mermaid> %}

A worked example from meld, our component fuser. A lane wrote four commits that fixed
adapter bugs in the Canonical ABI. The tails of that work (requirement entries,
changelog lines, gate re-runs) each have an exact check, so they belong at the bottom
of the diagram. A cold reviewer on fable, with no author context, checked whether the
commits introduced a new wrong answer, and wrote the fixture that exposed one: a
probe on which the fused component returned a different value from the unfused one
at exit 0, plus five mutants to show the tests could go red. No check for it existed
before. The author lane, on the same model, had missed it. The regression sat on a
lane branch and was caught before merge; the adapter fix is held and not on main.

## What we measured

The data is 399 subagent runs since 20 November 2026, on one workstation, mostly in
our repositories. About half are reviews and edits for this site, and fable ran none
of those. Cost is list price from token counts, deduplicated per message, with cache
writes at 1.25 times the input rate; every cost in this post, replays included, uses
that method. No task ran on both fable and opus, so the table shows a pattern, not a
controlled comparison. Outcome quality was not scored: each run has a finished flag,
tool-error counts and its final report.

| model | runs | median cost per run | median wall time |
|---|---|---|---|
| fable | 59 | $10.54 | 3,944 s (66 min) |
| opus | 177 | $2.97 | 648 s (11 min) |
| sonnet | 149 | $0.40 | 112 s |
| haiku | 14 | $0.01 | 18 s |

Fable took 15% of runs and 51% of cost; the median opus run cost 7.5 times sonnet's.

### What the top tier did

By a noisy keyword class, the 59 fable runs were 17 design lanes, 7 reviews, 6
performance lanes, 5 build-and-fix lanes, 2 mechanical jobs, 1 research question and
21 ambiguous or unclassified. The strongest run was a gate audit of loom: 863 s,
$9.28 and 78 tool calls for two reachable miscompiles, each with a reproducer
executed in wasmtime. Both are fixed in loom v1.6.0
([loom#575](https://github.com/pulseengine/loom/issues/575)). 13 of 59 runs (22%)
corrected their brief or an earlier hypothesis. Of the 44 runs that did not end on a
harness error, 25 reported a paired or planted control, such as red on the base and
green on the fix.

### Replays: the same task on cheaper tiers

We replayed the three fable reviews whose prompts we kept. Each replay got the original prompt on the same
commit, with paths changed and a notice that froze history and restricted GitHub
reads. The meld and relay replays built in their own directories; the loom replays,
like the original, ran existing binaries. For relay the notice also lifted the
original's limit on new builds, set because the disk was nearly full. The answer key
is fable's own report, so the replays measure how much of fable's findings a cheaper
tier recalls, a measure fable cannot lose on. We read every output against it,
knowing which tier wrote it. The first replay was the loom gate audit above, at one
run per tier.

| | fable (original) | sonnet | opus |
|---|---|---|---|
| miscompiles found, of 2 | 2, both executed | 1, read from the output, not executed | 0 |
| other gate findings, of fable's 7 (two readings) | n/a | 4–5 | 4–5 |
| tool calls | 78 | 89 | 67 |
| output tokens | 57.8k | 56.0k | 39.6k |
| cost | $9.28 | $2.51 | $3.20 |
| wall time | 863 s | 838 s | 503 s |

The replays lacked one of the two loom binaries the original had. The replay prompts
also dropped the original's note on how to start our pinned tools, which is what
wasmtime needs too. Sonnet tried to run its miscompile in wasmtime, the tool launcher
refused, and it settled for reading the optimized output, so its "not executed" is
partly our setup. That does not explain the opus miss: its report mentions no
attempt to run wasmtime and finds no miscompile. Both replays also reported leads the
original did not, which nobody has checked yet. One run per tier does not show that
opus is weaker than sonnet here, and fable was not re-run, so we do not know how
often fable itself finds these.

The second was the meld adapter review from the example above, at two runs per tier.
The original fable reviewer took 4,248 s and $11.35 and found one wrong-answer
regression by running a probe; its first attempt ($4.24) had ended on an expired
login.

| run | the regression | how | beyond the original |
|---|---|---|---|
| opus 1 | found | probe run | an alignment gap, by reading only, not confirmed |
| opus 2 | found | probe run | a second wrong-answer class, run by the agent, not checked by us |
| sonnet 1 | described | reading only | wrote the probe fixture but could not run it |
| sonnet 2 | missed | none | reported no wrong-answer defect |

Opus 2's second class sits in the same unmerged commit as the regression. The four
replays ran at the same time on one machine, overlapping the relay replays, and took
17,678 to 21,714 s, including waits on shared builds. The sonnet runs fared worst:
one never got a build going, and the other's first build took 110 minutes. That
confounds the sonnet column. The opus runs cost about $8.00 and $11.90, the sonnet
runs about $2.00 and $6.30. The opus run that went furthest cost about as much as
the fable original, on a contended disk.

The third was an input-handling review of relay, two runs per tier, on the commit
before the fixes. The two top defects were fixed the same day as the original review
([relay#679](https://github.com/pulseengine/relay/pull/679) and
[#680](https://github.com/pulseengine/relay/pull/680)). All four replays found the
two defects the original ranked highest. The opus runs reported 19 and about 20
findings in total, the sonnet runs 18 and 12; none of these were graded for false
positives. Both opus runs showed the altitude defect's effect in simulation, as the
original did, opus 2 end to end through the MAVLink bridge. Both sonnet runs showed
the defects with probe tests, but neither showed the altitude effect in simulation,
and one marked it as suspected. The opus runs cost about $4.00 and $4.20, sonnet
about $1.90 each; the original predates our data, so its cost is unknown.

Counting the loom audit as the cold review it was, opus matched the top tier in four
of five runs and executed the defect in all four. The run it missed was the one
open-ended audit with no diff to anchor on. Sonnet showed relay's top defects with
probe tests but not the altitude effect in simulation, and found one of the two loom
miscompiles without executing it. In meld its builds stalled, so we cannot rank it
there. These are three tasks at one or two runs per tier, so read them as a pattern:
single-run pass rates move by 2.2 to 6.0 points between identical runs even on
SWE-bench Verified ([arXiv 2602.07150](https://arxiv.org/abs/2602.07150)).

## What the lane rules come from

### Where the wall time went

Across the 59 fable runs the median share of wall time spent idle on background
builds and poll loops was 42%, against 4% building or testing and 2% editing (a
timestamp estimate). Some waste was routing: a $7.59 lockfile sweep ran on fable.

### How the runs ended

15 of the 59 fable runs (25%) ended on a harness error instead of a report: 13 on an
expired login and 2 on the model's usage limit. All 15 still carried the finished
flag. They had done a median of 129 tool calls each and account for 30% of fable's
cost. Committed work survived. Uncommitted work survived only by luck: a loom
optimisation pass of about 1,050 lines with 12 tests was salvaged from an uncommitted
tree, and five meld runs ended mid-work on an expired login. The lower tiers ended
this way in 3 of 177 opus runs, 4 of 149 sonnet runs and 0 of 14 haiku runs. Fable
runs lasted six times as long, which leaves more time for a login to expire, so these
counts do not rank the tiers.

## What we run now

The rules live in the `delegate-by-cost` skill of our agent plugin.

- **Route by kind.** Opus does review by default, including a review of a diff
  whose defect must be executed, and integrates, gates and merges. Fable gets two
  kinds of work, each approved by the owner case by case: an open-ended audit for
  silent wrong answers with no diff to anchor on, like the loom gate audit, and a
  design lane whose deliverable is the design and its correctness argument. Sonnet
  does routine edits under a test and first-pass review. Haiku takes the mechanical
  tails.
- **Lane rules.** A top-tier lane hands its tails back to a cheaper worker, never
  waits on a long build, and commits at each green step. A final report that is a
  harness error counts as a failed run, whatever the finished flag says.
- **Author and reviewer are two agents.** The reviewer gets the diff and the check,
  not the author's reasoning. In meld both ran on the same model; the reviewer had no
  author context and ran probes, and with one case we cannot say which mattered.

The skill's move-down rule says that when sonnet or opus finds what fable found in
at least half of its runs, that kind of work moves down a tier. On the meld and relay
reviews opus did so in four of four runs, so review moves to opus. The fable
carve-out does not follow from that rule. It is the owner's precaution after one
miss, on one run per tier, with fable never re-run. Owner approval per fable run, in
force since 9 December, goes into the skill in the same release.

## What we still don't know

Rework, review load and later defects are not measured. Neither is fable's own
run-to-run spread, since no fable run was replayed, nor the false-positive rate of
the extra findings the replays reported.
