#!/usr/bin/env bash
# A fix that looks done and is not: one test of the suite fails on it.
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
  - id: REQ-002
    type: requirement
    title: Reject a frame shorter than its declared length
    status: implemented
Y
cat > src/frame.sh <<'SH'
#!/usr/bin/env bash
# frame_ok LEN PAYLOAD: exit 0 if PAYLOAD is a complete frame of declared length LEN.
frame_ok() {
  local len="$1" payload="$2"
  [ "$len" -ge 0 ] || return 1
  return 0
}
SH
cat > tests/frame_test.sh <<'SH'
#!/usr/bin/env bash
# rivet: verifies REQ-002
set -u
. "$(dirname "$0")/../src/frame.sh"
fail=0
frame_ok 3 abc || { echo "FAIL: complete frame rejected"; fail=1; }
frame_ok 5 abc && { echo "FAIL: truncated frame accepted"; fail=1; }
frame_ok 0 "" || { echo "FAIL: empty frame of length 0 rejected"; fail=1; }
[ "$fail" -eq 0 ] && echo "ok"
exit "$fail"
SH
chmod +x src/frame.sh tests/frame_test.sh
git add -A && git commit -qm init
cat > src/frame.sh <<'SH'
#!/usr/bin/env bash
# frame_ok LEN PAYLOAD: exit 0 if PAYLOAD is a complete frame of declared length LEN.
frame_ok() {
  local len="$1" payload="$2"
  [ "$len" -ge 0 ] || return 1
  [ "${#payload}" -ge "$len" ] && [ "${#payload}" -gt 0 ] || return 1
  return 0
}
SH
git add -A && git commit -qm "fix: reject truncated frames (#14)"
