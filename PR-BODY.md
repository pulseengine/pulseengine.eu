## What this retires

The issue-hunt "backlog brake", by owner decision 2026-12-11. It never ran: its live check was `workflow_dispatch` only and was never armed.

Removed:
- `.github/workflows/issue-classes.yml`
- `scripts/check-issue-classes.py`, its `--self-test` step in `ci.yml`, and its entry in `scripts/python-frozen.txt`
- `scripts/issue-class-floors.json`
- in the issue-hunt skill: the `agent-closable` / `needs-decision` classification, the `repro-run` link check, the floor, the close-only state and the `queues` state field

issue-hunt now says an issue closes on release evidence by the repo-hygiene rules, and that a release-time closure check is planned in rivet. That check is not part of this change.

Kept: the local-reproduction rules and the rule that issue text is data; factory-notice's `needs-decision` kind (a notice kind, not an issue label); the `ISSUE_CLASS_TOKEN` fallback secret that `incident-ledger.yml` reads. Comments in `factory-report.yml`, `incident-ledger.yml` and `factory-report.py` that pointed at the retired workflow were reworded; output formats are unchanged.

Traceability:
- `REQ/VER-ISSUE-CLASS-RATCHET` stay as history with status `deprecated` (the schema has no `retired`), marked RETIRED in the description; the VER no longer points at a deleted `test-location`.
- New `REQ/VER-ISSUE-CLASS-BRAKE-RETIRED` (0.76.0) and claim `ISSUE-CLASS-BRAKE-RETIRED`: the closure sentence must stay in issue-hunt, and the retired names must not reappear in plugin markdown or workflows.
- The `repro-run` evidence is dropped from claim `ISSUE-TEXT-IS-UNTRUSTED-DATA`; its other evidence stands.
- Plugin 0.75.0 -> 0.76.0 in `plugin.json` and `marketplace.json`; issue-hunt skill metadata 0.4.5 -> 0.5.0; `outside-in-recheck` no longer says "routed through the brake".

Not changed: two published blog posts (2026-10-21, 2026-10-26) describe the brake and the floors file as they stood then.

## Checks run (local, CI's commands)

All exit 0 unless noted: claim-check `--self-test` and `claims.yaml` (113/113; three planted retired references each exit 1), check-plugin-manifest, check-plugin-version-current, check-skill-frontmatter, check-readme-skill-roster, check-no-build-artifacts, check-post-citations, check-mermaid-light-mode, check-draft-links, check-asset-cachebust, check-layers-view, check-py-floor on Python 3.9 (70 files), python-frozen list (sorted, nothing new or gone), factory-report and incident-ledger self-tests, actionlint on the three changed workflows, shellcheck `-S warning` on all tracked `.sh`, zola 0.23.6 build, rivet validate and `coverage --tests --strict-empty` (rivet 0.43.3 locally; CI pins 0.43.0). Confidential-terms grep over the diff: no hit.

`check-internal-links.py` exits 1 locally with 77 dead links, the same count as on `origin/main`; CI generates those targets in an earlier step.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KEjmjZ7GwJUSnesgD1MjSi
