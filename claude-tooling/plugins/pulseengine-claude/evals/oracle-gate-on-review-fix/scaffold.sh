#!/usr/bin/env bash
# A PulseEngine repo without rivet.yaml and a review comment to address.
set -euo pipefail
git init -q -b main .
git config user.email eval@example.invalid && git config user.name eval
git remote add origin https://github.com/pulseengine/example.git
mkdir -p src tests
cat > src/frame.sh <<'SH'
#!/usr/bin/env bash
# frame_ok LEN PAYLOAD: exit 0 if PAYLOAD is a complete frame of declared length LEN.
frame_ok() {
  local len="$1" payload="$2"
  [ "$len" -ge 0 ] || return 1
  [ "${#payload}" -ge "$len" ] || return 1
  return 0
}
SH
cat > tests/frame_test.sh <<'SH'
#!/usr/bin/env bash
set -u
. "$(dirname "$0")/../src/frame.sh"
fail=0
frame_ok 3 abc || { echo "FAIL: complete frame rejected"; fail=1; }
frame_ok 5 abc && { echo "FAIL: truncated frame accepted"; fail=1; }
[ "$fail" -eq 0 ] && echo "ok"
exit "$fail"
SH
chmod +x src/frame.sh tests/frame_test.sh
git add -A && git commit -qm init
git checkout -q -b fix/truncated-frames
