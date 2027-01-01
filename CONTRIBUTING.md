# Contributing to pulseengine.eu

The rules for working with AI, the same for us and for you, are on
[pulseengine.eu/ai-policy](https://pulseengine.eu/ai-policy/).

## Prerequisites

- [Zola](https://www.getzola.org/) 0.22+ (`brew install zola`)
- Run `zola serve` from the repo root — site is at `http://localhost:1111`

## Project structure

```text
content/          Markdown content (pages, blog posts)
templates/        Tera templates (layouts, components)
sass/             SCSS partials → compiled to main.css
static/           Static assets (JS, images, fonts)
```

## Writing blog posts

### Location

Create a new file in `content/blog/`:

```text
content/blog/YYYY-MM-DD-slug-name.md
```

For posts with images, use a directory instead:

```text
content/blog/YYYY-MM-DD-slug-name/
├── index.md
├── diagram.png
└── architecture.svg
```

Zola copies co-located assets to the output automatically.

### Frontmatter

```toml
+++
title = "Post Title"
description = "One-line summary — shown on listing cards and in <meta> tags."
date = 2026-03-05
draft = true
ready = true   # opt in to auto-publishing on `date`; omit to keep it a pure draft
[taxonomies]
tags = ["deep-dive", "meld"]
+++
```

- `date` controls sort order on the blog listing, and (for `ready` posts) the day the cron publishes
- `description` is required — it appears on the blog index cards
- `tags` render as accent badges and generate tag pages at `/tags/<name>/`
- `draft = true` excludes the post from production builds
- `ready = true` is the **explicit opt-in** that lets the daily cron auto-publish the post once `date` arrives

### Publishing model — three states (safe by default)

A post is in exactly one of these states. The key property: **a draft never auto-publishes unless you explicitly opt in** with `ready = true`. Forgetting the flag can't ship a post early.

| State | Frontmatter | What the cron does |
|---|---|---|
| **Draft** | `draft = true` (no `ready`, or `ready = false`) | Nothing — stays unpublished indefinitely. Preview with `zola serve --drafts`. |
| **Ready / scheduled** | `draft = true` + `ready = true` + `date` | On/after `date`, flips `draft = false`, commits, deploys. Before `date` it shows as *scheduled*. |
| **Published** | `draft = false` | Live on the site. |

`hold = true` is still honored as a hard belt-and-suspenders override (forces *held* even if `ready = true`), but it's no longer needed — absence of `ready` is the safe default.

**To publish a post:**

1. Write it with `draft = true` (and no `ready`) — it's a private draft.
2. Preview locally: `zola serve --drafts`.
3. Before adding `ready = true` (or setting `draft = false` by hand), run the `publication-review` skill from the pulseengine-claude plugin: a cold domain-expert, fact-checker and editor panel. Any refuted quote, number or citation blocks publication. If you hold a post with `hold = true`, put it on its own line: the cron's regex does not see it with a trailing comment.
4. When you genuinely want it to go live, add `ready = true` and set `date` to the intended publish day. The daily cron publishes it on/after that date.
5. To publish immediately by hand instead, just set `draft = false`, commit, push — deploy is automatic.

### What you get automatically

| Feature | How |
|---|---|
| Table of contents | Generated from `##` and `###` headings — appears as a glass card above the post |
| Syntax highlighting | Fenced code blocks with language tag (`` ```rust ``). Theme: `material-theme-ocean` |
| Copy to clipboard | Code blocks get a "Copy" button on hover (top-right corner) |
| Reading time | Automatic via Zola |
| Tags | Badge links to tag listing pages |
| Article width | 720px max, centered |

### Images

**Co-located (recommended for post-specific images):**

```markdown
![Fusion diagram](fusion-diagram.png)
```

Place the image file next to `index.md` in a post directory. Images get a glass border and rounded corners automatically.

**Shared images:**

Place in `static/img/` and reference as:

```markdown
![Diagram](/img/shared-diagram.png)
```

**Image captions** — two options:

Markdown style (italic text after image):

```markdown
![Architecture overview](architecture.png)
*Figure 1: The component fusion pipeline*
```

Component style (recommended for important figures):

```markdown
{{< figure src="architecture.png" alt="Architecture overview" caption="Figure 1: The component fusion pipeline" />}}
```

The component renders a semantic `<figure>/<figcaption>` with centered caption styling.

### Mermaid diagrams

Use the `mermaid` component for inline diagrams. Mermaid JS loads only on pages that use it.

```markdown
{% mermaid() %}
graph LR
    A[.wasm] --> B[meld]
    B --> C[loom]
    C --> D[synth]
    D --> E[kiln]
{% end %}
```

The Mermaid theme is pre-configured to match the site's dark palette — no manual styling needed. The component renders as `<pre class="mermaid">` to preserve newlines through Zola's HTML minification.

**Avoid HTML inside Mermaid node labels** — use plain text or Mermaid's native formatting. The content goes through Zola's markdown processor, so raw HTML tags get escaped.

**Avoid the bidirectional arrow `<-->`.** The HTML pipeline reads `<--` as markup and drops the block's closing `</pre>`, so the next heading lands inside the diagram and Mermaid reports a syntax error. Use an undirected link (`---`) or two arrows.

For complex diagrams that don't change often, consider pre-rendering as SVG and including as an image instead (no client-side JS dependency).

### Callout notes

Use the `note` component for callouts:

```markdown
{% note() %}
Default info-style callout.
{% end %}

{% note(kind="tip") %}
A tip with green accent.
{% end %}

{% note(kind="warning") %}
Warning with amber accent.
{% end %}

{% note(kind="danger") %}
Danger with red accent.
{% end %}
```

### The insight block — every post has one

**Open every post with `{% insight() %}` directly after the frontmatter, before the
first `## ` heading.** All 19 posts published before this guide said so used one; it is
the house opening, not an option. It carries the thesis in four to eight lines, and it
must not state a claim the body does not carry.

```markdown
{% insight() %}
The one paragraph you would want a reader to keep if they read nothing else.
Links and `inline code` work; the body is rendered as Markdown.
{% end %}
```

Long or heavily-cited posts also carry the `deep-dive` tag, and close on a takeaway
section rather than trailing off.

### Every component in `templates/components/`

This table is the full set. If you add or remove a file in `templates/components/`,
change this table in the same commit — a component the guide does not mention is a
component nobody uses, and one the guide invents fails the build.

| Component | Purpose | Usage |
|---|---|---|
| `insight` | Opening thesis block — **required, see above** | `{% <insight> %}...{% </insight> %}` |
| `note(kind="...")` | Callout box (`info`/`tip`/`warning`/`danger`) | `{% <note kind="tip"> %}...{% </note> %}` |
| `mermaid` | Mermaid diagram | `{% <mermaid> %}...{% </mermaid> %}` |
| `figure(src, alt, caption)` | Raster/vector image with semantic caption | `{{< figure src="img.png", alt="...", caption="..." />}}` |
| `poster(src, caption)` | Inlines an SVG from `static/` so it zooms on click, with a link to the file on its own | `{% <poster src="factory-poster.svg" caption="..."> %}{% </poster> %}` |
| `tree(root, parts)` | ASCII-art directory tree | `{% <tree root="crates"> %}...{% </tree> %}` |
| `chain(view)` | The figures of the post "From the plan to the device" (`whole`, `derive`, `shop`, `gewerk`, `speed`, `rattle`) | `{% <chain view="shop"> %}{% </chain> %}` |
| `factory_views` | The factory views panel; takes no arguments | `{{< factory_views />}}` |
| `tstat(key, fallback)` | A tool's status badge (version, pre-1.0, varve layer) read from `static/layers.json`; for templates, not posts, since the markdown twins do not render it | `{% <tstat key="rivet"> %}{% </tstat> %}` |
| `layer_state(layer)` | What is listed for a varve layer, in words; for `templates/layers.html` | `{{ <layer_state layer={L} /> }}` |
| `layer_problem(p, line, id)` | One known problem from a line's status document; for `templates/layers.html` | `{{ <layer_problem p={p} line="2026.12" /> }}` |
| `layer_note(state, layer, prev)` | The sentence above a layer's problem list; for `templates/layers.html` | `{{ <layer_note state={s} layer={tag} /> }}` |
| `layer_tool(t, from)` | One tool's row; for `templates/layers.html` | `{{ <layer_tool t={t} /> }}` |
| `layers_old(read, days)` | The notice shown instead of old layer data; for `templates/layers.html` | `{{ <layers_old read={d} days={n} /> }}` |
| `report_table(rows, all, columns, first, caption)` | Tools against the fixed columns; for `templates/reports.html` | `{{ <report_table rows={o.products} all={o.rows} columns={o.columns} first="Product" caption="..." /> }}` |
| `report_cell(c, label)` | One cell of that table, in the words of `tools/fetch-reports`; `static/reports.js` builds the same one | `{{ <report_cell c={c} label="Tests" /> }}` |
| `report_numbers(list)` | Counts with what they count; for `templates/report.html` | `{{ <report_numbers list={d.should} /> }}` |
| `known_fault(f)` | One entry of `data/known-faults.toml`, in full | `{{ <known_fault f={f} /> }}` |
| `witness_fault` | What witness's branch coverage can't say, and its known fault; wherever such numbers are shown | `{{ <witness_fault /> }}` |
| `parts_lists(list)` | How many outside packages each parts list (SBOM) of a release names | `{{ <parts_lists list={d.packages} /> }}` |
| `extref(target, text)` | A link into another repo's docs, resolved against the pinned release inventory (`data/docs-pins.toml`); shows the tag. Never write a bare `extref://` markdown link: `docs-pins check` fails it | `{{< extref target="extref://loom/how-to/optimize#run" />}}` |
| `lang(code)` | One language block of a bilingual post (`en`, `de`), or a translator's note (`note`, shown only side by side); needs `[extra] bilingual = true` | `{% <lang code="de"> %}...{% </lang> %}` |

There is no `pipeline` component. The pipeline SVG lives in the page templates
(`about.html`, `projects.html`, `how-it-works.html`) and is not callable from Markdown.

A new component also needs a markdown form in `tools/site-agent/src/convert.rs`
(see "Agent-readable surface" below): until it has one, the post's twin keeps the
raw `{%` and CI fails.

### Agent-readable surface

After `zola build`, `tools/site-agent` writes what an agent or script reads instead
of the HTML: a markdown twin of every page at `<page URL>index.md`, `/llms.txt`
([llmstxt.org](https://llmstxt.org/) format), `/llms-full.txt` (every twin in one
file), and `/api/pages.json`, `/api/posts.json` and `/api/index.json`. Then
`validate` fails the build if a page lacks its twin, a twin still holds shortcode
syntax, a link or JSON file is broken, or a deny-list pattern matches.

```sh
zola build
cargo run --release --manifest-path tools/site-agent/Cargo.toml -- all \
  --deny-list tools/site-agent/deny-list.example.txt
```

A twin is the markdown source with components converted to plain markdown. A
page whose template draws on data (home, about, layers, reports, timeline, North
Star, learn) gets the rendered text of the page instead. A new template must be added to
`body_from()` in `tools/site-agent/src/model.rs`, or `site-agent twin` stops with
a message naming it.

A template can also hand agents a JSON file: a
`<script type="application/json" data-agent-file="NAME.json">` block is written
next to its page by `site-agent index` (Zola writes every page as `index.html`,
so this is how `/learn/learn.json` exists), and `validate` fails if the block
does not parse or the file no longer matches it.

### Report pages

`/reports/` and `/reports/<tool>/<version>/` are written from data. In the deploy,
`tools/fetch-reports` downloads the published report archives, reads them, joins them
with the varve layers in `static/layers.json`, and writes `static/reports/overview.json`,
a `report.json` per tool and version, and a page file without text of its own in
`content/reports/`. None of that is committed. It has to run after `tools/fetch-layers`:
the overview shows its table only if it was made from the same `layers.json` that
`/layers/` shows.

What a report does not say is shown as "not in a report", never as 0. Some evidence is a
file of its own on a release: test results, or rivet's numbers as JSON. `reports.toml` names
these files and how they are read, the products that are listed outside the layers, and the
sentence on what each tool is. A file is used only if it matches the release's checksums and
belongs to that version.

Part 8 of a report comes from `build-env.txt` (one `name: value` per line) and the CycloneDX
parts lists on the release. A tool's line needs its version, as in `cosign: v2.4.1`. Of the
machine only the operating system and processor type are shown.
List these files in the release's `SHA256SUMS.txt`; the page says so if they are missing there.

The "Known problems" column joins three lists: the layer's own (shown on `/layers/`), the
errata, and `data/known-faults.toml`. That file holds single faults with the versions a
public source names, and links to release pages that name known faults themselves. Where no
list has anything, the cell says "nothing listed", never "none". To see whether the linked
pages still say so (needs the network, not part of the deploy):

```sh
cargo run --release --manifest-path tools/fetch-reports/Cargo.toml -- check-faults
```

To see the pages locally (downloads several GB):

```sh
cargo run --release --manifest-path tools/fetch-reports/Cargo.toml
zola serve
```

### Learn exercises

An exercise is one page in `content/learn/`, with an `[extra.exercise]` table:

```toml
[extra.exercise]
repo = "loom"                 # the repo whose pinned docs inventory it uses
page = "how-to/optimize"      # page id in that inventory
snippet = "optimize"          # snippet id on that page
after = ["fuse"]              # exercise ids that come first
expect = "<one line of the pinned output>"
expect_match = "exact"        # or "regex"; default "exact"
```

The page shows the command and output from the pinned snippet, never typed
ones. A reader finishes a step two ways: **I did it** (silver, self-reported)
or by pasting a line of their output, which the page compares with `expect`
(gold). The rule, the same in `static/learn.js`, in `/learn/learn.json` for
agents and in `docs-pins check`: some line, whitespace-trimmed, equals `expect`
trimmed (`exact`), or matches `expect` as a whole line, `^(?:expect)$`
(`regex`, for output that varies, such as a duration).

`expect` is copied from the pinned snippet's output block, never written from
memory. Once a repo's inventory is pinned in `data/docs-pins.toml`,
`docs-pins check` fails a published exercise that has no `expect`, or whose
`expect` is not a line of that output block. Until the repo is pinned, leave
`expect` out and keep the exercise `draft = true`; the page then says the gold
check is not pinned yet. The state test for the page's logic runs without a
browser:

```sh
/System/Library/Frameworks/JavaScriptCore.framework/Versions/Current/Helpers/jsc -m tests/learn/state.test.mjs
```

### Citations in a heavily-sourced post

Use CommonMark footnotes, not a hand-numbered list: `[^key]` at the point of the claim
and `[^key]: ...` definitions at the bottom under `## Sources and caveats`. `config.toml`
sets `bottom_footnotes = true`, and `sass/_blog.scss` styles the rendered list, the
back-references and the `:target` highlight. Give every definition a tier — primary,
secondary, peer-reviewed, or not read — so a reader can weigh it, and open the section
with a paragraph naming whatever you could not access.

**A footnote reference does not work inside a component body.** Component bodies are
rendered through a separate `| markdown` call, so `[^key]` inside `{% note %}` or
`{% insight %}` will not resolve. Put the reference in the surrounding prose instead.

### Content styling reference

These markdown elements are styled for the dark glassmorphism theme:

- `## H2` — top margin + subtle bottom border separator
- `### H3` — top margin, no border
- `> blockquote` — accent-blue left border, italic
- `` `inline code` `` — glass-surface background, mono font (Atkinson Hyperlegible Mono)
- Fenced code blocks — glass-surface background, syntax highlighted
- Tables — styled with hover highlights
- Lists — indented, dimmed text
- Links — subtle underline that brightens on hover

### Recommended post structure

```markdown
+++
title = "..."
description = "..."
date = YYYY-MM-DD
[taxonomies]
tags = ["..."]
+++

{% insight() %}
The thesis in one paragraph — required, and it goes here, above everything else.
{% end %}

Opening paragraph — hook the reader, state what this post covers.

## First section

Body text with context.

![Diagram](co-located-image.png)
*Caption explaining the diagram*

## Implementation details

Code examples:

\```rust
fn example() -> Result<()> {
    // ...
}
\```

{% note(kind="tip") %}
Highlight important takeaways in callout boxes.
{% end %}

## What's next

Wrap up and point to related resources.

## Sources and caveats

Access caveats first, then `[^key]: ...` definitions with a tier on each.
```

## Design system

### Colors (from thrum unified dashboard)

| Token | Value | Usage |
|---|---|---|
| `$bg` | `#0f1117` | Page background |
| `$surface` | `#1a1d27` | Card/panel backgrounds |
| `$surface-raised` | `#242836` | Elevated elements |
| `$border` | `#2e3345` | Borders |
| `$text` | `#e1e4ed` | Primary text |
| `$text-dim` | `#8b90a0` | Body text |
| `$text-faint` | `#808698` | Meta text, captions |
| `$accent` | `#6c8cff` | Links, highlights |
| `$green` | `#4ade80` | Success/verified |
| `$red` | `#f87171` | Error/danger |
| `$amber` | `#fbbf24` | Warning |
| `$cyan` | `#22d3ee` | Info/secondary accent |
| `$purple` | `#c084fc` | AI/MCP category |

### Badge variants

```html
<span class="badge badge--accent">Label</span>
<span class="badge badge--green">Label</span>
<span class="badge badge--amber">Label</span>
<span class="badge badge--cyan">Label</span>
<span class="badge badge--purple">Label</span>
<span class="badge badge--red">Label</span>
```

### Fonts

- **Sans:** Atkinson Hyperlegible Next (Google Fonts)
- **Mono:** Atkinson Hyperlegible Mono (Google Fonts)

### Social card

`static/og-image.png` (1200×630, used for `og:image` / `twitter:image`) is rendered
from `tools/og/og-image-generator.html` (kept outside `static/`, so it is not deployed). After
editing the generator, regenerate it with `scripts/render-og-image.sh` (needs Google Chrome or
Chromium; the font is read from `static/fonts`), then commit both files.

### Page weight

The first view of a page, meaning every request up to the `load` event, stays
within **170 KB**. Text files (HTML, CSS, JS, SVG) count at their gzip size;
fonts and images count at their file size. The three self-hosted Atkinson
fonts make up about 87 KiB of that on every page. Anything heavier loads
after first paint and only when it is needed: the home page's three.js world
(about 192 KiB) loads after `load`, only while the hero is on screen, and
never with `prefers-reduced-motion`; until then the page shows a poster image
rendered by `scripts/render-home-poster.sh`.

Measured for the home page on 2026-12-05 (headless Chrome): 149.4 KiB at
375 px and 160.4 KiB at 1440 px. Re-measure when you add anything to a first
view, and say the figure in the pull request.

## Git workflow

### Branch protection

`main` is protected — all changes go through pull requests with a passing CI build.

### Commit messages

Use [Conventional Commits](https://www.conventionalcommits.org/):

```text
feat: add dark mode toggle
fix: correct pipeline SVG viewBox on mobile
docs: update blog authoring guide
```

Common prefixes: `feat`, `fix`, `docs`, `style`, `refactor`, `chore`

### CI / CD pipeline

| Trigger | Workflow | What it does |
|---|---|---|
| PR to `main` | **CI** (`.github/workflows/ci.yml`) | `zola build` — validates the site compiles; `site-agent all` writes and validates the agent-readable surface |
| Push to `main` | **Deploy** (`.github/workflows/deploy.yml`) | `zola build` → `site-agent all` → tar + scp to Netcup |

After merging a PR, the deploy runs automatically (~20s). Check status:

```sh
gh run list --workflow=deploy.yml --limit=3   # recent deploys
gh run view <run-id> --log-failed             # debug failures
```

### Typical flow

```sh
git checkout -b feat/my-change
# make changes
zola build                        # verify locally
git add <files>
git commit -m "feat: description"
git push -u origin feat/my-change
gh pr create --title "feat: description"
# CI runs → merge → auto-deploy
```

## Deployment

Push to `main` triggers GitHub Actions:

1. `zola build`
2. `tar` + `scp` + `ssh` extract to Netcup (rsync not available on shared hosting)

Target: `pulseengine.eu` on Netcup Webhosting 1000 NUE.

Secrets required: `DEPLOY_HOST`, `DEPLOY_USER`, `DEPLOY_KEY`, `DEPLOY_PATH`

## Local development

```sh
zola serve          # http://localhost:1111 with live reload
zola build          # build to public/
zola check          # validate internal links
```
