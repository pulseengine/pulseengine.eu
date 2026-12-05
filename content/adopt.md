+++
title = "Run it yourself"
description = "Every PulseEngine tool is open source and runs on its own. Pick a goal, start in fifteen minutes with rivet, and see each tool's status at a glance."
template = "adopt.html"
+++

Pick the goal closest to your problem. The rivet path below takes about
fifteen minutes from download to a checked trace.

<!-- adopt:paths -->

## Fifteen minutes with rivet {#rivet-path}

This path downloads a signed rivet release, verifies it, creates a project,
links a requirement to a test, and shows the link checked, then broken on
purpose. You need `curl`, `tar` and [cosign](https://github.com/sigstore/cosign)
(`shasum` on macOS, `sha256sum` on Linux).

<!-- rivet-path:begin
     From rivet v0.43.4, re-checked 2026-12-05 on macOS arm64 with cosign
     v3.1.6, from a clean temp directory; the output below is real and trimmed.
     The rivet repository will provide a CI-tested snippet that replaces
     everything between rivet-path:begin and rivet-path:end. -->

*From rivet v0.43.4, re-checked 2026-12-05 on macOS (arm64). Output is copied
from that run and trimmed.*

**1. Download the release for your platform.** The assets are named
`rivet-v<version>-<target>`; the targets are `aarch64-apple-darwin`,
`x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, the two `-musl`
variants, and `x86_64-pc-windows-msvc` (a `.zip`).

```sh
V=0.43.4
T=aarch64-apple-darwin
B=https://github.com/pulseengine/rivet/releases/download/v$V
curl -fsSLO "$B/rivet-v$V-$T.tar.gz"
curl -fsSLO "$B/SHA256SUMS.txt"
curl -fsSLO "$B/SHA256SUMS.txt.cosign.bundle"
```

**2. Verify it.** cosign checks that the checksum file was signed by rivet's
release workflow for this tag; the checksum then ties the archive to that file.

```sh
cosign verify-blob SHA256SUMS.txt --bundle SHA256SUMS.txt.cosign.bundle \
  --certificate-identity "https://github.com/pulseengine/rivet/.github/workflows/release.yml@refs/tags/v$V" \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com
```

```text
Verified OK
```

```sh
shasum -a 256 --check --ignore-missing SHA256SUMS.txt    # Linux: sha256sum --check --ignore-missing SHA256SUMS.txt
```

```text
./rivet-v0.43.4-aarch64-apple-darwin.tar.gz: OK
```

**3. Unpack it and start a project.**

```sh
mkdir bin && tar xzf "rivet-v$V-$T.tar.gz" -C bin && export PATH="$PWD/bin:$PATH"
rivet --version
mkdir demo && cd demo
rivet init
```

```text
rivet 0.43.4 (36538162 HEAD 2026-12-01)
  created …/demo/rivet.yaml
  created …/demo/artifacts/requirements.yaml
  created …/demo/docs/getting-started.md

Initialized rivet project 'demo' in …/demo (preset: dev)
```

`rivet init` writes a starter requirement `REQ-001` and a feature `FEAT-001`
that satisfies it.

**4. Add one requirement and one test, and link them.**

```sh
rivet add -t requirement --title "A write returns an acknowledgement"
rivet add -t verification --title "Write test checks the acknowledgement"
rivet link VERIFICATION-001 REQ-002 --type verifies
```

```text
REQ-002
  created ./artifacts/verifications.yaml
VERIFICATION-001
linked VERIFICATION-001 --[verifies]--> REQ-002
```

**5. Validate, and see the link.**

```sh
rivet validate
rivet coverage
rivet trace REQ-002
```

```text
Result: PASS (0 warnings)
Schemas: common@0.4.0 (embedded), dev@0.6.0 (embedded)

  Rule                           Source Type           Covered    Total        %
  requirement-coverage           requirement                 1        2    50.0%
  requirement-verification       requirement                 1        2    50.0%

Uncovered artifacts:
  requirement-coverage (requirement):
    REQ-002
  requirement-verification (requirement):
    REQ-001

REQ-002 (requirement)  [draft]
  [MISSING  ] Every requirement should be satisfied by at least one design decision or feature
  [satisfied] Every requirement should be verified by at least one test (a `verifies` backlink)
            satisfied by incoming 'verifies' from VERIFICATION-001
```

Coverage names what is still open: no feature satisfies `REQ-002` yet, and the
starter `REQ-001` has no test. Those are reported, not errors.

**6. Break the link on purpose.** Point the test at a requirement that does
not exist, and validation fails with exit code 1.

```sh
sed -i.bak 's/target: REQ-002/target: REQ-099/' artifacts/verifications.yaml
rivet validate
```

```text
  ERROR: [VERIFICATION-001] link 'verifies' targets 'REQ-099' which does not exist

Result: FAIL (1 errors, 1 warnings, 0 broken cross-refs)
```

Restore it with `mv artifacts/verifications.yaml.bak artifacts/verifications.yaml`,
and `rivet validate` passes again. In CI, that exit code is what stops a broken
trace from merging. `rivet quickstart` prints a longer walk-through: ten steps,
each with a check that proves it worked.

<!-- rivet-path:end -->

## Every tool, with its status {#status}

Each link goes to the repository's README, which holds the quick start. The
status column is read from the current varve layer when the site is built.

<!-- adopt:status -->

The [tool directory](@/tools.md) lists every tool, including the ones not in
this table.

## Pin the toolchain

[varve](https://github.com/pulseengine/varve#readme) delivers the tools as one
signed, dated, digest-pinned layer. A committed `varve.toml` decides which
binaries a project runs; outside a pinned project the shims refuse rather than
fall back to whatever is on `PATH`, unless you opt in per tool. The
[layers](@/layers/_index.md) page shows what each layer carries.

## Use the method

[pulseengine-claude](https://github.com/pulseengine/pulseengine.eu/tree/main/claude-tooling)
is the Claude Code plugin that drives this work: the procedural skills, the
methodology memory and the session hooks. [How it works](@/how-it-works.md)
explains the loop it implements.

## What a pre-1.0 tool promises {#pre-1-0}

Most tools have a version that starts with 0. Each release says what it does
in its README and release notes, and a release that varve delivers carries a
signed checksum file, so you can check you have the bytes that were released.
What a pre-1.0 release does not promise yet:

- **Stable interfaces.** Commands, flags and file formats can change between
  releases. Pin exact versions, either per tool or through a varve layer.
- **Qualification.** No tool has been through tool qualification, and no
  assessor has audited any part of this. The schemas for safety standards are
  schemas, not certification.
- **A final trust root.** varve layers are signed with a provisional rolling
  key. The trust root of a qualified channel waits for a v1.0 ceremony that has
  not happened, and key rotation and revocation do not exist yet.

## Report what broke

Open an issue in the tool's repository. If a claim on this site does not hold,
say which one.
