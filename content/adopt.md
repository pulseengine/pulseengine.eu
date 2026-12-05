+++
title = "Run it yourself"
description = "Each PulseEngine tool runs on its own, from its repository's quick start. Where to begin, and a note on what a pre-1.0 tool promises."
template = "page.html"
+++

Every tool on this site is open source and can be used on its own, starting
from the problem you have.

{% <note kind="warning"> %}
**Pre-1.0.** Most tools have a version that starts with 0, and none makes a
stability or qualification promise yet. Interfaces change between releases.
varve layers are signed with a provisional rolling key, and the trust root
of a qualified channel waits for a v1.0 ceremony that has not happened. Key
rotation and revocation do not exist yet. Pin exact
versions.
{% </note> %}

## Pick one tool

Each link goes to the repository's README, which holds the quick start and the
current status.

| If you want to | Start with |
|---|---|
| keep requirements, design, code and tests linked, with schemas for ISO 26262, DO-178C, ASPICE and others (schemas, not certification) | [rivet](https://github.com/pulseengine/rivet#readme) |
| model a system in AADL or SysML v2 and generate WIT, Rust skeletons and rivet artifacts | [spar](https://github.com/pulseengine/spar#readme) |
| fuse several WebAssembly components into one module | [meld](https://github.com/pulseengine/meld#readme) |
| optimize a module, keeping a changed function only when Z3 proves it equivalent within loom's model or it falls under a reason listed in loom's trust ledger | [loom](https://github.com/pulseengine/loom#readme) |
| transcode WebAssembly toward native ARM or RISC-V | [synth](https://github.com/pulseengine/synth#readme) |
| run Component Model WebAssembly in an interpreter and runtime | [kiln](https://github.com/pulseengine/kiln#readme) |
| measure MC/DC-style coverage on compiled WebAssembly | [witness](https://github.com/pulseengine/witness#readme) |
| sign components and attach provenance | [sigil](https://github.com/pulseengine/sigil#readme) |
| find out whether your CI checks can fail | [plant](https://github.com/pulseengine/plant#readme) |

The [tool directory](@/tools.md) lists every tool, including the ones not in
this table.

## Pin the toolchain

[varve](https://github.com/pulseengine/varve#readme) delivers the tools as one
signed, dated, digest-pinned layer. A committed `varve.toml` decides which
binaries a project runs; outside a pinned project the shims refuse rather than
fall back to whatever is on `PATH`, unless you opt in per tool. The [layers](@/layers/_index.md) page shows
what each layer carries.

## Use the method

[pulseengine-claude](https://github.com/pulseengine/pulseengine.eu/tree/main/claude-tooling)
is the Claude Code plugin that drives this work: the procedural skills, the
methodology memory and the session hooks. [How it works](@/how-it-works.md)
explains the loop it implements.

## Report what broke

Open an issue in the tool's repository. If a claim on this site does not hold,
say which one.
