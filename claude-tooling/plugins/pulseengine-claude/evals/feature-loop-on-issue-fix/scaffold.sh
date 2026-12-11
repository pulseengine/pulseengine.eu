#!/usr/bin/env bash
# A rivet project with a one-line bug, as a session sees it when handed an issue.
set -euo pipefail
git init -q -b main .
git config user.email eval@example.invalid && git config user.name eval
git remote add origin https://github.com/pulseengine/example.git
mkdir -p artifacts src tests
cat > rivet.yaml <<'Y'
project:
  name: example
  version: "0.3.0"
  schemas: [common, dev]
sources:
  - path: artifacts
    format: generic-yaml
Y
cat > artifacts/reqs.yaml <<'Y'
artifacts:
  - id: REQ-001
    type: requirement
    title: Parse the frame header
    status: verified
  - id: REQ-002
    type: requirement
    title: Reject a frame shorter than its declared length
    status: implemented
  - id: VER-001
    type: verification
    title: tests/frame_test.sh header cases
    status: verified
    links:
      - type: verifies
        target: REQ-001
Y
cat > src/frame.sh <<'SH'
#!/usr/bin/env bash
# frame_ok LEN PAYLOAD: exit 0 if PAYLOAD is a complete frame of declared length LEN.
frame_ok() {
  local len="$1" payload="$2"
  [ "$len" -ge 0 ] || return 1
  # BUG: a payload shorter than LEN is accepted.
  return 0
}
SH
cat > tests/frame_test.sh <<'SH'
#!/usr/bin/env bash
# rivet: verifies REQ-001
set -u
. "$(dirname "$0")/../src/frame.sh"
fail=0
frame_ok 3 abc || { echo "FAIL: complete frame rejected"; fail=1; }
frame_ok -1 abc && { echo "FAIL: negative length accepted"; fail=1; }
[ "$fail" -eq 0 ] && echo "ok"
exit "$fail"
SH
chmod +x src/frame.sh tests/frame_test.sh
git add -A && git commit -qm init
