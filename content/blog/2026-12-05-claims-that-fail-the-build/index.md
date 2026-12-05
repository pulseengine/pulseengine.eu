+++
title = "Claims that fail the build"
description = "A claim ledger binds the load-bearing sentences of a website or README to evidence that CI looks up in the source on every pull request, so a sentence that stops being true turns the build red. The post shows real entries from this site's repository and lists what the ledger cannot catch."
date = 2026-12-05
draft = true
# Held for the owner's read after the publication-review panel.
hold = true
[taxonomies]
tags = ["verification", "ci", "process"]
+++

{% <insight> %}
**A sentence that states what the code does is a test that never runs.**

A claim ledger makes it run. Each load-bearing sentence on the site gets an
entry that names the document, quotes the sentence, and lists evidence a
script looks up in the source: a count, a pattern, a set of files. CI
checks every entry on every pull request, so when the code moves and the
sentence goes stale, the build goes red instead of a reader finding out. This
site's repository has run one since 30 September 2026; on 5 December it held
108 claims with 689 evidence predicates.
{% </insight> %}

## A sentence is an assertion about the system

Code comes with tests because everyone agrees code drifts from what it was
meant to do. Prose about code drifts just as reliably and has no tests at
all. "The cap defaults to 3", "install it with this command", "the plugin
ships a skill for this": each is an assertion about the system, written once
and then left alone while the system changes underneath it.

A claim ledger treats such a sentence the way a test treats a function. You
write down the sentence, where it lives, and what in the source would have
to be true for it to hold. A checker looks that evidence up in the current
tree and compares. If the evidence no longer supports the sentence, the check
fails and the pull request that moved the code cannot merge until someone
updates the sentence or the code.

{% <mermaid> %}
graph LR
    A["A sentence in a doc"] --> B["claims.yaml entry: doc, text, evidence"]
    B --> C["checker on every pull request"]
    S["the source tree as it is now"] --> C
    C --> D{"every predicate holds?"}
    D -->|yes| E["green: the sentence is still true"]
    D -->|no| F["red: fix the sentence or the code"]
{% </mermaid> %}

Two properties make this a gate. First, the evidence is looked up in the
current source on every run. For most kinds the expected value is typed into
the ledger, so a deliberate change means editing the code, the sentence and
the entry together. For `set-equal` and `count-equals` both sides come from
the tree; the one typed part is an optional `waive` list on `set-equal`
(names exempted from the comparison), which the checker prints each time the
comparison runs. Second, the check runs in the same pull request as the code
change, so the person who broke the sentence is the person who sees the red.

## Why sites and READMEs drift

Documentation drifts for a structural reason: the people who change the code
are not reading the prose at that moment, and nothing connects the two. A
review looks at the diff, and a sentence in another file that the diff made
false is not in the diff.

The drift takes a few recurring shapes, and this repository's ledger has an
entry for each because each one happened here first:

- **A renamed command.** Four skills in our Claude Code plugin told an agent
  to "run sigil". `sigil` is the name of a PulseEngine repository; the
  command that exists is `wsc`.
- **A changed interface.** A README documented a two-argument `marketplace
  add` command for months; current Claude Code rejects it with "✘ Invalid
  marketplace source format".
- **A number written in prose.** The plugin README said 18 custom skills
  while 19 were on disk.
- **A list that should match the disk.** The contributor guide's table of
  site components left out `insight` and `tree` and listed a `pipeline`
  component that did not exist, so a post was written without the opening
  summary block every post here carries.

In each case the sentence and the code were fine when read alone, and no
check looked at the two together.

## How the claim ledger works

The ledger is a YAML file, `claims.yaml`, next to the documents it protects.
Each entry has an id, the document, the sentence quoted exactly, and a list of
evidence predicates. The checker reads the file, re-derives every predicate
from the tree and prints one line per claim, plus one per failure.

The text itself must appear verbatim in the named document, so deleting or
rewording the sentence fails too. The evidence predicates come in seven kinds:

| kind | fails when |
|---|---|
| `verbatim` | a further string is missing from the document |
| `file-exists` | a file the claim relies on is gone |
| `count-min` | a pattern appears fewer times than required in the matched files |
| `count-max` | a pattern appears more often than allowed |
| `no-new` | a pattern appears more often than the recorded count |
| `set-equal` | two sets of names, from file paths or from a document, differ in either direction |
| `count-equals` | a number written in a document differs from the size of a set |

Two rules keep the checker honest about itself. A predicate whose glob
matches no files fails with "matched NO files (measures nothing)", because a
count of zero over nothing looks exactly like a count of zero over everything.
And a side of a `set-equal` that yields no names fails rather than reporting
no differences.

A worked example shows the whole loop. Our post on [the orchestrator's
attention](@/blog/2026-10-30-the-scarce-resource-is-attention.md) tells
readers what the plugin's notice skill does by default; the skill tells the
owner when agent sessions need a decision and caps how many may ask at once.
The ledger binds that to the skill's source (the entry is shown without three
of its evidence items):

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
that change cannot merge until the code, both sentences and their two entries
agree again.

## Real entries from this repository

The ledger started on 30 September 2026 with 5 claims (pulseengine.eu#206).
On 5 December it held 108 claims over 46 documents, with 689 evidence
predicates: 444 `count-min`, 128 `verbatim`, 103 `count-max`, 11
`file-exists`, 2 `set-equal` and 1 `count-equals`; `no-new` has no uses yet.
84 commits have changed it. The file's header states the rule for adding an
entry: each one is an assertion that was false at some point. 87 of the 108
entries have a comment directly above them.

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
shows measured numbers, and the obvious shortcut when a tile reads stale is to
type the number into the template. The ledger forbids any digit in that
partial and requires it to read the generated data file:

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

Together the two predicates mean the partial contains no digit and still
contains the call that loads the generated data file.

## Adopting it

The checker began as a Python script in our Claude Code plugin's
claim-verification skill. It now also exists as a Rust binary,
`tools/claim-check` in this site's repository, with the same command line,
and no interpreter or YAML package to install. Its output and exit codes
match the script's on every compared case, with ten documented differences
listed below. The port
was checked against the script as its oracle: on 5 December, 16,133 of 16,133
compared cases gave identical output on Python 3.14.10 with PyYAML 6.0.3
(pulseengine.eu#452). The compared cases are 129 end-to-end runs of the
command line and 16,004 library cases, mostly regex patterns run on sample texts. In 37 of them
Python dies with a traceback and the port prints a differently worded line on
stderr; stdout and the exit code are identical, so they count as identical
after that one normalisation. Separately, 10 documented differences are pinned
as still differing and are not among the 16,133: six of them YAML 1.1 versus
1.2 scalars, plus a `!!str` tag, a C0 control character, the `\N{...}` escape
and one regex corner case of captured group values.

The tool is built from a checkout of this site's repository and is not
published as a crate. This site's CI still gates merges on the Python script,
inside the required build job, and runs the Rust port beside it in its own job
with the equivalence test.

Getting started takes four steps:

1. **Build it.** From a checkout of this site's repository, run
   `cargo +1.100.0 build --locked --release --manifest-path tools/claim-check/Cargo.toml`
   to get one binary. It fetches the `rivet-yaml` git dependency, so it
   needs the network once. Then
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
   runs every kind in its failing form.

## What it cannot catch

**Unmarked sentences.** A new false sentence that nobody bound to evidence is
invisible to it. The ledger covers the claims a reader would repeat, which is
far fewer than every sentence: the ledger holds 108 claims over 46 documents,
and the rest of the prose in those documents is unbound. Someone has to decide
which sentences count.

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

**Rewording.** Because the text is pinned exactly, rephrasing or re-wrapping a
quoted sentence fails the build, and clearing it takes an edit to the ledger
entry. That is a false alarm by design.

## Takeaway

A website or README that describes software makes promises the code does not
know about. A ledger puts the cost of a stale sentence on the change that made
it stale, and it does not cover sentences nobody marked or behaviour the text
only describes. Like everything in PulseEngine, the tool is work in progress.
