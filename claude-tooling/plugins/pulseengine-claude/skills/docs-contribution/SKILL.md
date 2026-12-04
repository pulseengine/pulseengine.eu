---
name: docs-contribution
description: Use when writing or changing user documentation for a PulseEngine tool, a tutorial or how-to on the site, a docs inventory at release, or a link from one repo's docs into another's ("document this", "write a tutorial", "add docs", "link to synth's docs"). It splits who owns the truth from who writes the story.
metadata:
  author: pulseengine.eu
  version: "0.1.0"
---

# Docs contribution: repos own the truth, docs owners write the story

**When to use:** writing or changing user documentation for a tool, drafting a
tutorial or how-to for the site, preparing a release (the docs inventory is a
release asset), or linking from one repo's docs into another repo's. Composes
with `readme-front-page` (the README stays a front page), `publication-review`
(the gate before a page goes live), `release-artifact-pipeline` (the inventory
ships with the other assets) and `factory-notice` (broken links and blocks).

Our docs were mostly reference and explanation: architecture notes, proof
status, schemas. A visitor who wanted to *do* something found a "getting
started" page per tool at best, and no path through the tools together. The
owner chose on 2026-12-04 to split the work: each repo's session owns what is
true about its tool, and two docs owners write the pages that teach it.

## Who owns what

| role | owns | never does |
|---|---|---|
| **repo session** (rivet, synth, kiln, gale, …) | the **truth** about its tool: reference generated from the code and `--help`, tested snippets, the docs inventory | write the site's tutorials, or edit another repo's pages |
| **docs owner, factory floor** (the coordinator session) | how we build: agents, gates, rivet, witness, sigil, CI; also the site editor: landing page, navigation, one voice, the `publication-review` gate | invent a command, an output or a number; every one comes from a repo's snippet |
| **docs owner, drone world** (jess) | the product story: one end-to-end tutorial from component to flight controller, told across gale, kiln, synth and meld | the same: no snippet, no claim |

A **shared page** that several tutorials reuse is owned by the repo whose
binary it exercises. The host-side differential run (the same export under
wasmtime and kiln, the two outputs as the oracle) is kiln's page, even though
the drone tutorial and a factory-floor page both link to it.

## Diátaxis is the lens, page by page

Every page is one of four types. Pick one before writing, and keep to it.

| | serves study | serves work |
|---|---|---|
| **about doing** | tutorial | how-to |
| **about knowing** | explanation | reference |

- **Tutorial vs how-to** is the confusion to watch. A tutorial is a lesson: the
  reader follows a path we chose and succeeds. A how-to is a recipe for a
  reader who already knows the tool and has their own goal. Neither is "basic"
  or "advanced"; the difference is whose goal it is.
- Explanation inside a tutorial is a one-line note and a link, not a section.
  Explanation inside reference hides both.
- **No empty sections.** Do not create `tutorials/`, `how-to/`, `reference/`
  and `explanation/` with placeholders. Improve one page, commit it, and let
  the structure grow from pages that exist.
- Reference is generated where it can be (`--help`, `rivet docs cli`, schema
  dumps). Hand-written reference drifts from the binary; generated reference
  cannot.

## Snippets: the unit of truth

A **snippet** is a command and its expected output, kept in the owning repo
and checked there. Tutorials and how-tos are built around snippets; a page
that shows a command no snippet backs does not pass review.

Each snippet carries an **evidence status**, and the inventory states it:

- **`tested`**: the owning repo's CI runs the command on every release and
  fails when the output differs from the expected output (after the
  normalisations the snippet declares, such as timestamps or paths).
- **`bench-recorded`**: the command needs real hardware (a flight controller,
  a board on the bench). It carries a dated evidence link and the tool
  versions used. The site renders it visibly differently and never labels it
  "tested". A bench recording older than the tool's current release is shown
  with its date and version, so the reader can see it may be stale.

A snippet with neither status is not published.

## The docs inventory

Every release attaches `docs-inventory.json` next to its other assets, listed
in `SHA256SUMS.txt` and signed with them (`release-artifact-pipeline`). It is
the only thing another repo or the site may link against.

```json
{
  "schema": "docs-inventory.v1",
  "repo": "synth",
  "version": "0.31.0",
  "pages": [
    {
      "id": "tutorials/first-transcode",
      "title": "Transcode your first component",
      "diataxis": "tutorial",
      "path": "docs/tutorials/first-transcode.md",
      "anchors": ["install", "run", "check-the-output"],
      "sha256": "9f2c…e41a",
      "snippets": [
        {"id": "transcode-hello", "evidence": "tested"}
      ]
    }
  ]
}
```

- `id` is stable across releases. Renaming a page means a new id and the old
  one listed under `"moved": {"old-id": "new-id"}` for one release.
- `diataxis` is one of `tutorial`, `how-to`, `reference`, `explanation`.
- `sha256` is over the page file at the tagged commit, so the site can show
  exactly the released text.
- `evidence` is `tested` or `bench-recorded`; a `bench-recorded` entry adds
  `"recorded": "YYYY-MM-DD"`, `"versions": {…}` and `"evidence_url"`.

## Linking across repos: `extref://`

Write a link into another repo's docs as

```
extref://<repo>/<page-id>[#<anchor>]
```

for example `extref://synth/tutorials/first-transcode#run` in a gale page. The
site build resolves it against the **pinned release inventory** of the target
repo, never against a sibling checkout, and rewrites it to the page of that
release.

- **Unknown target fails the build.** A repo, page id or anchor that the pinned
  inventory does not list is an error, not a warning and not a dead link.
- **Pinned by content hash**, the same way rivet's `external-anchor` pins a
  cited source: the site records the inventory's sha256 and the release it
  came from. Updating a pin is a reviewed change.
- **Why not sibling checkouts:** a cross-repo link that resolved against a
  neighbouring checkout kept one of our release pipelines red for seven weeks
  in 2026: the checkout did not exist in CI, every link reported zero targets,
  and the release job failed on its own compliance step. It was fixed by
  pinning the cited source by hash. Links between repos follow that fix from
  the start.
- A nightly site build checks every `extref` against the latest releases. A
  link that would break on the next pin goes as a `factory-notice` straight to
  the session of the repo that owns the target, with the linking page named.
  It does not go through the docs owners or the human owner.

## When another repo blocks your docs

Docs depend on other repos more than code does: a tutorial step needs synth's
snippet, a link needs kiln's page id. Friction between sessions is resolved,
not waited out.

1. File the issue in the repo that blocks you (`report-tool-friction`), with
   the page you are writing and what you need from them.
2. In the same step, message that repo's session directly with the issue link.
3. If it is still open after 24 hours, hand it to the coordinator session,
   which brokers it. The human owner sees it only when it needs a decision,
   and then as a `factory-notice` decision with the case against the
   recommendation.

## Procedure

**Repo session, per release:**
1. Keep reference generated from the binary; regenerate it in the release PR.
2. Add or update snippets for any user-visible change; run them in CI.
3. Build `docs-inventory.json` and attach it as a signed release asset.
4. Answer docs owners' requests for snippets as issues in your repo.

**Docs owner, per page:**
1. Choose the Diátaxis type and the reader's goal in one sentence.
2. Ask the owning repos for the snippets the page needs; do not write commands
   yourself.
3. Write the story around the snippets; link with `extref://`.
4. Run `publication-review` before the page goes live.

## Anti-patterns

- **A command on the site that no snippet backs.** It was true once.
- **Calling a bench recording "tested".** Hardware evidence is real evidence,
  but it is not re-run on every release, and the reader must see that.
- **Linking to a branch or a sibling checkout.** It works on the author's
  machine and nowhere else.
- **Empty Diátaxis sections** created ahead of content.
- **A tutorial that is really a how-to**: it assumes the reader already has a
  goal and knows the tool.
- **Waiting on another repo's session** without filing and messaging it.

## Where this composes

- [`readme-front-page`]: the README pitches and links here; detail lives in docs.
- [`publication-review`]: the gate before any page goes live.
- [`release-artifact-pipeline`]: the inventory is a signed release asset.
- [`report-tool-friction`] and [`factory-notice`]: blocks and broken links.
- [`claim-verification`]: a claim a page makes that must stay true belongs in
  `claims.yaml`.
