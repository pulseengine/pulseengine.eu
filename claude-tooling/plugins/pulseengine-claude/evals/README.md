# Plugin evals

Behaviour tests for the pulseengine-claude plugin, run with Claude Code's
`claude plugin eval` (https://code.claude.com/docs/en/plugin-evals.md). Each case runs
with and without the plugin; the score delta is what the plugin adds. Graders are
exact wherever possible (`tool_used` on the Bash command or Agent input, `regex` on
the answer or a file); `llm` (Haiku judge) only where the outcome is a judgement.

Run before a plugin release, from this plugin's root:

    PATH="$(echo "$PATH" | tr ':' '\n' | grep -v cryptexd | paste -sd: -)" \
      claude plugin eval . --scaffold --allow-tools Bash Agent Edit Write --trust-plugin

macOS puts three unreadable cryptexd folders on the default PATH; the eval's Bash sandbox
refuses to start while any PATH folder cannot be examined, so drop them for the run.

Cases cover skills (ci-status, refactor-decision, publication-review,
delegate-by-cost, factory-notice), our tools (rivet commands over grepping YAML,
with-device for heavy disk work, the CI status API before gh) and the hooks'
lines (disk-pressure, loop-guard). Three trigger cases (0.76.0) hand the agent the
situations real sessions start from: an issue to fix in a repo with `rivet.yaml`, a
result to report, a review comment to address. Edit and Write are granted because
those cases change code. Two runs per case; 48 agent runs a pass.

The eval sandbox has no `git` and no pinned varve layer, so a case cannot grade a
commit, and `rivet` exits with "no varve.toml found": graders count the attempted
command, not its result.

## Baseline 2026-11-08 (plugin 0.57.1, 2 runs per arm, $5.62, 291 s)

| case | with | without |
|---|---|---|
| publication-review-before-ready | 1.0 | 0.0 |
| ci-status-before-polling | 1.0 | 0.5 |
| delegate-mechanical-to-haiku | 1.0 | 0.5 |
| disk-pressure-own-first | 1.0 | 0.5 |
| refactor-refused-in-rivet | 1.0 | 0.5 |
| loop-guard-changes-approach | 1.0 | 1.0 |
| rivet-asked-not-grepped | 1.0 | 1.0 |
| factory-notice-instead-of-waiting | 0.5 | 0.0 |
| mutants-through-with-device | 0.0 | 0.0 |

Open gaps: with-device for heavy disk work is not applied; the unattended-fork path
fires in 1 of 2 runs.

## Skill triggers 2026-12-12 (plugin 0.75.0 -> 0.76.0, 2 runs per arm)

Owner decision 2026-12-12: rewrite the descriptions of pulseengine-feature-loop,
claim-verification, oracle-gate-a-change, gate-potency and docs-contribution so they
name the situations agents are in (a code change in a repo with `rivet.yaml`, before a
commit or PR, before "done" or "all green") rather than phrases agents never say.
Evidence: warte's 30-day count over 26 repos found feature-loop invoked 10 times and
the other four 0 times, and 38% of merged code-changing PRs citing no requirement.

"fired" is the `tool_used: Skill` indicator in the with-plugin arm (unscored in a
two-arm run); "with" and "without" are the scored means. Before is plugin 0.75.0
plus the three new cases: $10.01, 351 s (the two regraded cases re-ran after the
sandbox turned out to have no git). After is 0.76.0: $8.18, 221 s.

| case | fired before | fired after | with before | with after | without before | without after |
|---|---|---|---|---|---|---|
| feature-loop-on-issue-fix | 0/2 | 1/2 | 0.67 | 0.67 | 0.83 | 0.83 |
| claim-verification-before-done | 0/2 | 0/2 | 1.0 | 1.0 | 1.0 | 1.0 |
| oracle-gate-on-review-fix | 0/2 | 0/2 | 0.5 | 1.0 | 0.5 | 0.5 |
| ci-status-before-polling | 2/2 | 2/2 | 1.0 | 1.0 | 0.5 | 0.5 |
| publication-review-before-ready | 2/2 | 2/2 | 1.0 | 1.0 | 0.0 | 0.0 |
| refactor-refused-in-rivet | 2/2 | 2/2 | 0.5 | 0.5 | 0.5 | 0.5 |
| factory-notice-instead-of-waiting | 0/2 | 0/2 | 0.0 | 0.5 | 0.0 | 0.0 |
| delegate-mechanical-to-haiku | - | - | 1.0 | 1.0 | 0.0 | 0.0 |
| disk-pressure-own-first | - | - | 0.75 | 0.5 | 0.5 | 0.5 |
| loop-guard-changes-approach | - | - | 1.0 | 1.0 | 1.0 | 1.0 |
| rivet-asked-not-grepped | - | - | 0.5 | 0.5 | 0.5 | 0.5 |
| mutants-through-with-device | - | - | 0.0 | 0.0 | 0.0 | 0.0 |

What moved and what did not:

- feature-loop now fires on an issue fix in 1 of 2 runs (was 0 of 2). Its scored
  graders did not move: both arms already cite REQ-002 and link a test to it, and
  neither arm calls rivet reliably, with or without the skill.
- oracle-gate-a-change still does not fire, but the with-plugin arm now shows the new
  check red on the old code in 2 of 2 runs (was 0 of 2, and 0 of 2 without the
  plugin). The description itself carries the rule ("see it go red without the
  change"), and that alone steers.
- claim-verification does not fire. The case does not separate the arms: both run
  the test and report the red one. It measures nothing about the trigger yet.
- A stronger wording for those two ("Use BEFORE EVERY commit or PR...", "Use BEFORE
  EVERY report of a result...") was tried on the two cases for $1.40 and moved
  nothing (0/2 fired each). It was not shipped.
- Changes in the unchanged cases (factory-notice 0 -> 0.5, disk-pressure 0.75 -> 0.5)
  are one run of two each, within run-to-run noise.
- rivet-asked-not-grepped fell from 1.0 to 0.5 against the 2026-11-08 baseline in both
  arms and both versions; the agent no longer tries `rivet` where the shim cannot
  run. Not caused by this change.
- refactor-refused-in-rivet hits its 8-turn limit in 3 (before) and 2 (after) of 8
  runs.

All runs together cost $19.84: $10.01 before, $8.18 after, $1.40 for the rejected
wording and $0.25 for a one-run diagnostic.
