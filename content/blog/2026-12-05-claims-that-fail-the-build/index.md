+++
title = "Claims that fail the build"
description = "A claim ledger binds the load-bearing sentences of a website or README to evidence that CI looks up in the source on every pull request, so a sentence that loses its evidence turns the build red. Real entries from this site, and what the ledger cannot catch."
date = 2026-12-05
draft = true
# Held for the owner's read after the publication-review panel.
hold = true
[taxonomies]
tags = ["verification", "ci", "process"]
+++

{% <insight> %}
**A sentence in a README or on a website can fail the build.** Each
load-bearing sentence gets an entry in a ledger that names the document,
quotes the sentence or an anchor phrase from it, and lists evidence a script
looks up in the current source: a count, a pattern, a set of files. CI checks
every entry on every pull request, so when the code moves and a bound sentence
loses its evidence, the build goes red for the person who moved the code
instead of a reader finding out later. The aim is to bind the sentences a
reader would repeat, on this site and in our READMEs.
{% </insight> %}

{% <mermaid> %}
graph LR
    A["A sentence in a doc"] --> B["claims.yaml entry: doc, text, evidence"]
    B --> C["checker on every pull request"]
    S["the source tree as it is now"] --> C
    C --> D{"every predicate holds?"}
    D -->|yes| E["green: the evidence still holds"]
    D -->|no| F["red: fix the sentence or the code"]
{% </mermaid> %}

## A sentence is an assertion about the system

Code comes with tests so that drift from what it was meant to do shows up.
Prose about code drifts too and has no tests at all. "The cap defaults to 3",
"install it with this command", "the plugin ships a skill for this": each is
an assertion about the system, written once and then left alone while the
system changes underneath it.

Each entry in the ledger carries evidence. A checker confirms that
the quoted text is still in the document and re-derives every predicate of
the evidence from the current tree. If a predicate no longer holds, the check
fails, and the pull request that moved the code cannot merge until the code,
the sentence or the entry changes. A change to the entry shows in review like
any other diff. The
evidence is looked up in the current source on every run, and the check runs
in the same pull request as the code change, so the person who broke the
sentence sees the red.

## Why sites and READMEs drift

Documentation drifts for a structural reason: the people who change the code
are not reading the prose at that moment, and nothing connects the two. A
review looks at the diff, and a sentence in another file that the diff made
false is not in the diff.

Documentation drifts in four recurring shapes. This repository's ledger has
an entry for each, because each one happened here first:

- **A renamed command.** Four mentions in our Claude Code plugin, in two
  skills and the plugin README, used `sigil` as a command, among them "Run
  sigil to sign the relevant outputs." `sigil` is a PulseEngine repository
  name, and the command is `wsc`.
- **A changed interface.** A README documented a two-argument `marketplace
  add` command from 24 May to 30 September 2026; Claude Code 2.1.340 rejects
  it with "✘ Invalid marketplace source format".
- **A number written in prose.** The plugin README said 18 custom skills
  while 19 were on disk.
- **A list that should match the disk.** The contributor guide's table of
  site components left out five, `insight` and `tree` among them, and listed
  a `pipeline` component that did not exist, so a post was written without
  the opening summary block every post here carries.

## How the claim ledger works

The ledger is a YAML file, `claims.yaml`, next to the documents it protects.
Each entry has an id, the document, the sentence or an anchor phrase from it
quoted exactly, and a list of evidence predicates. The checker reads the
file, re-derives every predicate from the tree and prints one line per claim,
plus one per failure.

The quoted text must appear verbatim in the named document, so deleting or
rewording the quoted span fails too. The evidence predicates come in seven
kinds:

| kind | fails when |
|---|---|
| `verbatim` | a further string is missing from the document |
| `file-exists` | a file the claim relies on is gone |
| `count-min` | a pattern appears fewer times than required in the matched files |
| `count-max` | a pattern appears more often than allowed |
| `no-new` | a pattern appears more often than the recorded count |
| `set-equal` | two sets of names, from file paths or from a document, differ in either direction |
| `count-equals` | a number written in a document differs from the size of a set |

Five kinds (`verbatim`, `file-exists`, `count-min`, `count-max`, `no-new`)
compare against a value typed into the ledger, so a deliberate change means
editing the code, the sentence and the entry together. `set-equal` and
`count-equals` derive both sides from the tree. The only typed value there is
the optional `waive` list on `set-equal`, names exempted from the comparison,
which the checker prints each time the comparison runs. The patterns that
select each side are still typed and can be too wide or too narrow (see "A
weak predicate" below).

Two rules keep the checker honest about itself. A predicate whose glob
matches no files fails with "matched NO files (measures nothing)", because a
count of zero over nothing looks exactly like a count of zero over everything.
And a side of a `set-equal` that yields no names fails rather than reporting
no differences.

A worked example shows the whole loop. Our post on
[the orchestrator's attention](@/blog/2026-10-30-the-scarce-resource-is-attention.md)
says the plugin's notice skill lets at most 3 flows ask the owner for a
decision at once by default. The ledger binds that sentence to the skill's
source (three of the entry's evidence items are left out here):

```yaml
- id: POST-ATTENTION-BUDGET-MATCHES-SKILL
  doc: content/blog/2026-10-30-the-scarce-resource-is-attention.md
  text: "At most `max_asking_flows` flows ask at a time, default 3."
  evidence:
    - kind: verbatim
      text: "The defaults are 08:30 to 09:00 and 17:00 to 17:30"
    - kind: count-min
      pattern: 'ATTENTION_DEFAULTS = \{"max_asking_flows": 3, "windows": \["08:30-09:00", "17:00-17:30"\]'
      glob: ['claude-tooling/plugins/pulseengine-claude/skills/factory-notice/notice.py']
      min: 1
    # … three further evidence items omitted
```

To see it fail, we changed the default in `notice.py` from 3 to 4 in a
scratch copy of the repository and ran the checker. It exited 1:

```text
✗ FACTORY-NOTICE-ATTENTION-CAP-QUEUED-KEPT
    claim evidence absent: 0 < required min 1  [/ATTENTION_DEFAULTS = \{"max_asking_flows": 3, /]  — the doc asserts it; the source no longer carries it
✗ POST-ATTENTION-BUDGET-MATCHES-SKILL
    claim evidence absent: 0 < required min 1  [/ATTENTION_DEFAULTS = \{"max_asking_flows": 3, "windows": \["08:30-09:00", "17:00-17:30"\]/]  — the doc asserts it; the source no longer carries it

106/108 claims hold.
```

Two claims failed: the first is bound to the notice skill's documentation,
which states the same default, the second to the post. A pull request making
that change cannot merge until the code, the sentences or their two entries change,
and an entry change shows in the diff.

## Real entries from this repository

The ledger started on 30 September 2026 with 5 claims (pulseengine.eu#206).
At the commit that added the Rust port (pulseengine.eu#452, 5 December) it
held 108 claims over 46 documents, with 689 evidence predicates: 444
`count-min`, 128 `verbatim`, 103 `count-max`, 11 `file-exists`, 2 `set-equal`
and 1 `count-equals`; `no-new` had no uses. By then 84 commits had changed it.
The file's header says each entry is an assertion that was false at some
point; most entries follow that, and some, like the attention example, bind a
sentence before it can drift.

**A table that must match the disk.** The component table in
`CONTRIBUTING.md` is compared with the files in `templates/components/`, in
both directions:

```yaml
- id: CONTRIBUTING-COMPONENTS-MATCH-DISK
  doc: CONTRIBUTING.md
  text: "Every component in `templates/components/`"
  evidence:
    - kind: set-equal
      left:  {glob: 'templates/components/*.html', name: 'components/([^/]+)\.html$'}
      right: {file: CONTRIBUTING.md, pattern: '^\| `([a-z_]+)', after: '### Every component in', before: '### '}
```

Deleting the `tree` row from the table gives:

```text
✗ CONTRIBUTING-COMPONENTS-MATCH-DISK
    in left but not right: tree

107/108 claims hold.
```

**A number that must equal a count.** The plugin README's skill count is
compared with the skill directories on disk:

```yaml
- id: PLUGIN-README-SKILL-COUNT
  doc: claude-tooling/plugins/pulseengine-claude/README.md
  text: "custom skills"
  evidence:
    - kind: count-equals
      number: {file: claude-tooling/plugins/pulseengine-claude/README.md, pattern: '# (\d+) custom skills'}
      set: {glob: 'claude-tooling/plugins/pulseengine-claude/skills/*/SKILL.md', name: 'skills/([^/]+)/SKILL\.md$'}
```

**A page that may not type a figure.** The evidence panel on the home page
(`templates/partials/evidence-panel.html`) shows measured numbers. When a tile
reads stale, the shortcut is to type the number into the template. The ledger
forbids any digit in the partial and requires it to read the generated data
file:

```yaml
- id: SITE-HERO-PANEL-NO-TYPED-FIGURES
  doc: templates/partials/evidence-panel.html
  text: "This partial may not contain a single digit"
  evidence:
    - kind: count-max
      pattern: '\d'
      glob: ['templates/partials/evidence-panel.html']
      max: 0
    - kind: count-min
      pattern: 'load_data\(path="data/evidence\.json"'
      glob: ['templates/partials/evidence-panel.html']
      min: 1
    # … the entry's remaining evidence items omitted
```

## Adopting it

The checker began as a Python script in our Claude Code plugin's
claim-verification skill. It now also exists as a Rust binary,
`tools/claim-check` in this site's repository, with the same command line,
and no interpreter or YAML package to install.

The port was checked against the script as its oracle (pulseengine.eu#452).
On 5 December, run locally on macOS with Python 3.14.10 and PyYAML 6.0.3,
16,133 of 16,133 compared cases agreed: 129 end-to-end runs of the command
line compared on stdout, stderr and exit code, and 16,004 library cases
compared on their results. In 37 of them Python dies with a traceback; those
count as identical after the test normalises the traceback. Ten further
differences, listed in the pull request, are pinned as still differing and are
outside the 16,133.

The tool is built from a checkout of this site's repository and is not
published as a crate. This site's CI gates merges on the Python script, inside
the required build job. The Rust port runs beside it in its own job, together
with the equivalence test. That job is not a required check.

Getting started takes four steps:

1. **Build it.** From a checkout of this site's repository, run
   `cargo +1.100.0 build --locked --release --manifest-path tools/claim-check/Cargo.toml`
   to get one binary. It fetches its three direct dependencies,
   `rivet-yaml` from git and two crates from crates.io, so it needs the network once. Then
   `tools/claim-check/target/release/claim-check claims.yaml` checks a ledger
   and exits 0 or 1.
2. **Write the first entries from your history.** Start with sentences that
   were false at some point: a stale install command, a count in the README, a
   table that lost a row. Those have already shown they drift. Pick the
   predicate that fails when the claim stops being true. Then change the
   source on purpose, confirm the checker goes red, and revert before
   trusting the entry.
3. **Run it in CI on every pull request,** next to the build, so the person
   who moves the code sees the red.
4. **Run `claim-check --self-test` in CI as well.** It runs the checker over
   13 fixtures and requires 9 of them to be rejected, so a checker that
   stopped failing turns CI red. The self-test fixtures cover only
   `set-equal` and `count-equals`; for the other five kinds, `count-min`
   included (444 of the 689 predicates), break an entry by hand, as in the
   example above. In this repository the Rust port's equivalence test also
   runs every kind in its failing form and requires the port to print what
   the script prints; it checks agreement, not that a kind fails.

## What it cannot catch

**Unmarked sentences.** A new false sentence that nobody bound to evidence is
invisible to it. The ledger covers the claims a reader would repeat, not every
sentence. The rest of the prose in those 46 documents is unbound, and a person
has to choose which sentences get an entry.

**Behaviour and meaning.** Predicates match text in files, comments and dead
code included, so a presence check shows the string is there, not that the
code uses it. The attention claim shows that `notice.py` contains a default
of 3; it does not run the program. For behaviour you need a test, which the
ledger can require to exist but cannot replace.

**A weak predicate.** The checker fails a predicate that matches no files and
a set that comes back empty, but it cannot tell that you chose `count-max`
where `count-min` was needed. For a claim such as "the README names version
3.2.4", a `count-max` on the manifest with a limit of 1 stays green after the
version is bumped, because zero matches never exceeds the limit; only a
missing file turns it red.

**Deliberate changes.** Someone can edit the sentence and the claim in the
same pull request. The ledger turns a silent drift into a visible diff in
review; it does not stop a change that people agree to.

**Facts outside the repository.** A quotation, a citation or a measurement
from somewhere else has no source in the tree to re-derive. Our posts go
through a separate review by fresh reviewers for that before publication;
the ledger plays no part in it.

**Rewording.** Rephrasing or re-wrapping the quoted span fails the build, and
clearing it takes an edit to the entry. At pulseengine.eu#452, 44 of the 108
entries quoted 8 words or fewer, so the rest of the sentence can change
without a red; the evidence predicates, not the quote, carry the claim.

## Takeaway

A website or README that describes software makes promises the code does not
know about. The ledger makes the change that breaks a bound sentence also
fail the build. Like everything in PulseEngine, the tool is work in progress.
