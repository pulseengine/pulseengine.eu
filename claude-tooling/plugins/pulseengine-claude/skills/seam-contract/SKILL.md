---
name: seam-contract
description: Use at a seam between two repos, before building against another repo's interface, changing something another repo binds to, or at release-execution step 4c. It keeps the seam block in the provider's rivet, links it from the consumer's rivet, and checks it.
metadata:
  author: pulseengine.eu
  version: "0.3.0"
---

# Seam contract: write the interface between repos down, then check it

**When to use:** before building against another repo's interface (a WIT package, wire format, published component or trait crate), when asked to change something another repo binds to, when another repo's session asks about one of our interfaces, and at release-execution step 4c before a tag. seam-check.py checks each block: required fields, owners, dated decisions, the interface file and WIT version on the provider's default branch, and the consumer's guard script. Owner decisions go through factory-notice. Composes with issue-hunt.

A **seam** is the agreed interface between two repos: a WIT package, a wire
frame, a trait crate, a published component's identity. One side, the
**provider**, owns the promise not to change it silently. The other side, the
**consumer**, owns its binding. In the drone stack four seams were written down
by hand in issues (jess#62, jess#167, relay#572, relay#589). The only mechanical
check among them was jess's pin-identity guard. The blocks were prose, so
nothing went red when a contract drifted from the code. This skill turns each
contract into a block that a script checks. Since 2026-12-11 (owner decision,
fleet-wide) the block lives in rivet, next to the requirements and decisions it
belongs with, and the sessions on both sides agree on it by message.

## The block

The **provider's rivet holds the block.** It is one `requirement` artifact with
`category: interface` and `tags: [seam]`, in the provider's seam store
`artifacts/seams.yaml` (a file rivet loads, so `rivet validate` runs over it),
with the fenced `seam` block in its `description`. The provider adds its repo
to `seam-stores.txt`, next to seam-check.py in pulseengine.eu, in the same
change that creates the store; that list is how the check finds stores. The
**consumer's rivet links to it**: each consumer records a requirement whose
`upstream-ref` is `seam:<seam id>`. The sessions on both sides **agree by
message**, and the block records what they agreed. A GitHub issue is only a
bare tracker when someone wants one, and it carries no block. The block itself is strict YAML: unknown
keys, duplicate keys, unquoted versions and missing fields are violations.

```yaml
# artifacts/seams.yaml in the provider, pulseengine/relay
artifacts:
  - id: REQ-SEAM-ESTIMATOR-IDENTITY
    type: requirement
    title: One published exporter per estimator interface
    status: approved
    category: interface
    tags: [seam]
    verification-criteria: seam-check --party pulseengine/relay exits 0 on this block
    description: |
      relay's promise to jess about which component exports the estimator.

      ```seam
      format: 1
      seam: relay-jess/estimator-identity
      # ... the fields below
      ```

# in the consumer, pulseengine/jess
  - id: REQ-ESTIMATOR-PIN
    type: requirement
    title: The ekf-stage pin names falcon-iekf
    status: approved
    category: interface
    upstream-ref: "seam:relay-jess/estimator-identity"
    description: jess binds to relay's estimator identity through this seam.
```

The block's fields:

````markdown
```seam
format: 1
seam: relay-jess/estimator-identity      # unique across the org
kind: identity                           # hal | consumption | wire | identity | other
status: implemented                      # proposed | options | decided | implemented | broken
provider:
  repo: pulseengine/relay
  promise: "one published exporter per interface"
  guard: scripts/build-components.sh     # optional, must exist in the provider repo
consumers:
  - repo: pulseengine/jess
    binding: "the ekf-stage pin names falcon-iekf"
    guard: tools/deps/check-estimator-identity.sh   # optional, a path or a list; each must exist
interface:                               # one entry or a list
  - kind: wit                            # the file's `package` line must equal package@version
    path: wit/falcon-cascade/cascade.wit
    package: "pulseengine:falcon-cascade"
    version: "0.12.0"
    interfaces: [ekf]                    # each must be declared in the file
  - kind: file                           # each symbol is literal text that must appear
    path: crates/falcon-hitl/src/wire.rs
    symbols: ["pub const VERSION: u8 = 2;"]
options:                                 # status options: two or more, plus a recommendation
  - {id: stop-publishing, summary: "stop publishing falcon-ekf"}
  - {id: annotate, summary: "keep it and annotate"}
recommendation: stop-publishing
decisions:                               # status decided or implemented: one or more
  - summary: "stop publishing falcon-ekf"
    option: stop-publishing
    decided_by: "relay maintainer"
    date: "2026-10-21"
    ref: "relay#589"
implemented_by: "relay#590"              # required for status implemented
open_questions:                          # each owner must be a side of this seam
  - {q: "who applies per-IMU calibration?", owner: pulseengine/relay}
```
````

`implemented` means merged on the provider's default branch. It does not mean
released. Say in `implemented_by` whether a tag carries it.

## Procedure

**Outbound: we are about to build against, or change, another repo's
interface.** Do not build first. Message the session of the repo that owns the
decision, which is the layer that owns it, with a draft block at `status:
options`, two or more options and your recommendation. Run `seam-check.py
--block draft.md` on the draft first. The provider records the block in its
rivet; build only once it says `decided`. Building on a guess turns the owner's
decision into a cleanup of your code.

**Inbound: another repo's session asks how we will provide or consume
something.** Confirm the consumption shape before building anything: which
interface, which version, sync or stream, who owns the types. Record the answer
as a decision in the block, with `decided_by` and the date, in the provider's
rivet; the consumer adds its `seam:` requirement in its own. A question you
cannot answer gets an `open_questions` entry with an owner. A question with no
owner never gets answered.

**On change: we are changing something a consumer binds to.** Update the block
in the provider's rivet in the same change: a new version, a new symbol, or
`status: broken` while the two sides settle it. Then message every consumer's
session **before** a tag carries the change. `seam-check` goes red when the
interface file no longer matches the block, so the provider cannot move the
interface without the contract saying so.

**Owner decisions** (choosing between options, `broken`, anything
irreversible) go to the owner as a `needs-decision` notice through
[`factory-notice`], with the block's options as the notice's options. The agent
does not pick. It records the answer in the block once it arrives.

## The check

```sh
S=<this skill's base directory>/seam-check.py   # it sits next to this SKILL.md
python3 $S                                  # every rivet seam store in seam-stores.txt
python3 $S --party pulseengine/relay        # the seams this repo provides or consumes
python3 $S --stores my-list.txt             # another store list, one OWNER/REPO [PATH] a line
python3 $S --block draft.md                 # a draft, before sending it
python3 $S --format json                    # schema seam-check.v1, for warte or a loop
python3 $S --self-test                      # every rule's negative control
python3 $S --transport issues               # legacy: open issues labelled `seam`
python3 $S --issue pulseengine/jess#167     # legacy: one issue
```

**Without Python.** The same check is a Rust binary, `seam-check`, built from
`tools/seam-check` in pulseengine.eu. It needs no python3 and no PyYAML, and
it reads blocks with rivet's own YAML parser, rivet-yaml. It takes the same
flags, prints the same lines and exits with the same codes as seam-check.py. Only the binary has `--version`.
CI runs both on the same cases and requires identical output. Use it where
python3 has no PyYAML, which makes the script exit 2:

```sh
cargo install --locked --git https://github.com/pulseengine/pulseengine.eu seam-check
seam-check --party pulseengine/relay        # any flag above works the same way
seam-check --self-test
```

The binary carries the `seam-stores.txt` it was built from. A store added since
then is read with `--stores` and the current list.

One difference is deliberate. rivet-yaml reads YAML 1.2 and PyYAML reads YAML
1.1. So an unquoted `yes`, `no`, `on`, `off`, `012`, `1_000` or `1e3` gets a
different type in each tool. Quote such values. A YAML syntax error gets the
same `[parse]` rule in both, worded by each tool's own parser. seam-check.py
stays as the reference until the owner retires it.

The rules are: the block parses; required fields are present; `kind` and
`status` are valid; both sides name an owner repo; every open question has an
owner who is a side of the seam; a decided status has a dated decision; an
options status has two or more options and a recommendation; an implemented
status names what landed it; for implemented and broken the interface
file exists at the provider's default branch (at proposed, options or decided
it is only a warning, the file lands with the implementation); a WIT `package` line matches the block's package and version;
every named interface or symbol is present; every named guard file exists. A
`broken` status, a duplicate seam id and a labelled issue without a block are
also violations. A decided seam whose latest decision is older than
`--stale-days` (default 30) is a warning, and `--strict` makes it fail.

An artifact tagged `seam` whose description has no block is a violation too,
as a labelled issue without one is in the legacy transport.

**Exit 0** means every seam passed. **Exit 1** means a violation, or that no
seam was found at all: zero seams checked is not a pass. **Exit 2** means
GitHub could not be read: an API failure, a rate limit, a repo the token cannot
see, incomplete search results, or a listed seam store that is missing or is
not a rivet artifact file. Treat exit 2 as unknown, never as green.

GitHub access is REST over curl, not `gh`, because the self-hosted runners have
no `gh`. The token is `GITHUB_TOKEN` or `GH_TOKEN`, else `gh auth token` when gh
is installed. It is sent only to the GitHub API host.

**Blind spots.** A provider whose store is not in `seam-stores.txt` is not
discovered, so add the line with the store. A private repo the token cannot
read is exit 2. The check does not yet read the consumer's rivet, so a missing
`seam:` requirement on the consumer side goes unnoticed. The check proves that
the contract matches the provider's files. It does not prove that the
consumer's code honours the contract; the consumer's `guard` script is what
does that.

**The transport is swappable.** The script reads seams through one class with
four methods (discover, issue, default_branch, read_file). `Rivet` is the
default: it reads each store in the list from the provider's default branch
over the GitHub contents API and treats every artifact tagged `seam`, or whose
description holds a block, as one seam, printed as `repo:ARTIFACT-ID`. The
issue transport is **legacy**, kept behind `--transport issues` for the seam
issues still open (jess#62, jess#167, relay#572, relay#589 and the six recorded
in tests/seam-contract/real). Move each block into its provider's rivet and
close the issue, or keep it as a bare tracker. The block format is the same in
both.

## Where it plugs in

- [`release-execution`] step 4c runs `seam-check.py --party <this repo>`
  before a tag, and treats exit 1 or 2 as blocking.
- [`issue-hunt`] runs `seam-check.py --party <this repo>` on every pass, so a
  seam another repo moved is seen whichever repo holds it, and keeps polling the
  legacy seam issues with `--transport issues` until they close. On jess#167,
  relay's loop polled only relay, and jess's answer sat unread for 11.5 hours.
- [`factory-notice`] carries the owner's decisions.
- `.github/workflows/seam-check.yml` in pulseengine.eu runs the live check
  weekly and on demand. It is deliberately not a required PR check, because
  live data can go red for reasons outside the PR. The self-test runs in every
  PR's CI, rivet-store fixtures included.

## Anti-patterns

- **The contract only in prose.** Every one of the four drone seams was written
  down, and none went red when the code moved. relay#589's text still says
  `ekf@0.11.0` while relay main is at `@0.12.0`, and the block check catches
  that.
- **Building, then asking.** The design question goes to the owning repo as
  options before the first line is written.
- **An open question with no owner.** Nobody answers it.
- **Announcing one breaking change and not the other.** In the v1.133 release,
  the namespace rename was announced and the path move was not, and only the
  path move caused harm. List every published surface the change touches, and
  update every block that names one.
- **Reading exit 2 as green.** An API failure is unknown, never a pass.
