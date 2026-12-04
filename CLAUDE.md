# CLAUDE.md — Agent context for pulseengine.eu

## What this is

Static site for the PulseEngine org — landing page + blog at `pulseengine.eu`. Built with Zola (Rust SSG), glassmorphism dark theme, one Mandelbrot fractal background with a pause/play control (honours `prefers-reduced-motion`).

## Key commands

```sh
zola serve          # Dev server at localhost:1111
zola build          # Build to public/
zola check          # Validate links
```

## Terminology — get this right

- PulseEngine is a **WebAssembly Component Model engine**, not a "toolchain" or "framework"
- synth **transcodes** (not transpiles, not compiles) — it uses program synthesis
- kiln is an **interpreter and runtime** (not just a runtime, not AOT)
- Project names are always lowercase: meld, loom, synth, kiln, sigil, thrum, temper
- Everything is **work in progress** — do not make production-ready claims

## Project structure

- `content/blog/YYYY-MM-DD-slug.md` — blog posts (or directory with `index.md` for co-located images)
- `templates/` — Tera templates; `shortcodes/` for reusable components
- `sass/` — SCSS partials imported by `main.scss`; design tokens in `_variables.scss`
- `static/` — JS, images, fonts

## Writing blog posts

See `CONTRIBUTING.md` for the full guide including frontmatter, shortcodes, images, and Mermaid diagrams.

Quick reference:

- Frontmatter needs `title`, `description`, `date`, and `[taxonomies] tags`
- Use `draft = true` to keep a post out of production builds; `zola serve --drafts` to preview locally
- Use `{% mermaid() %}...{% end %}` for diagrams
- Use `{% note(kind="tip|warning|danger") %}...{% end %}` for callouts
- Co-locate images next to `index.md` in a post directory
- Syntax highlighting uses `material-theme-ocean`

## Design system

Colors are aligned with the thrum unified dashboard (`thrum/crates/thrum-api/assets/style.css` in the temper repo). Key values:

- Background: `#0f1117`
- Surface: `#1a1d27`
- Accent: `#6c8cff`
- Text: `#e1e4ed` / `#8b90a0` (dim) / `#808698` (faint)
- Semantic: green `#4ade80`, red `#f87171`, amber `#fbbf24`, cyan `#22d3ee`, purple `#c084fc`

Fonts: Atkinson Hyperlegible Next (sans) + Mono, self-hosted from `static/fonts` via `sass/_fonts.scss`. No CDN: every script, stylesheet and font is served from `static/`, and CI's "No third-party loads" step fails the build otherwise.

## Git workflow

- `main` is protected — always use PRs, never push directly
- PRs merge through the GitHub merge queue: `gh pr merge --auto` (the queue squashes). Never `gh pr update-branch`; it strips commit signatures, and the queue tests against the latest main anyway
- CI runs `zola build` on PRs; deploy runs on push to `main` (tar + scp to Netcup)
- CI calls zola only by absolute path, as `"$ZOLA"`, after a sha256-checked install of the pinned release into `$RUNNER_TEMP` — never a bare `zola`, because self-hosted runners carry an old zola on PATH (smithy#43). Bump `ZOLA_VERSION` and `ZOLA_SHA256` together in both `ci.yml` and `deploy.yml`
- Committed scripts must run on the macOS floor, bash 3.2 and python3 3.9: CI's `build` job runs shellcheck `-S warning` (pinned by sha256, called as `"$SHELLCHECK"`) over tracked `*.sh` and `scripts/check-py-floor.py` under Python 3.9 over tracked `*.py`. Guard `tomllib` (fall back to `tomli`, else exit with a clear message) and add `from __future__ import annotations` before using `X | None`
- Commit messages: Conventional Commits (`feat:`, `fix:`, `docs:`, etc.)
- After merge, deploy takes ~20s — check with `gh run list --workflow=deploy.yml`

## Zola version notes

- Zola 0.22 uses `[markdown.highlighting]` (not `highlight_code`/`highlight_theme`)
- Theme names are from the Giallo library (e.g. `material-theme-ocean`, not `base16-ocean-dark`)
- Tera templates do not support array-of-arrays literals — use plain HTML for repeated elements
- Taxonomies use `[[taxonomies]]` (double bracket, TOML array-of-tables)
