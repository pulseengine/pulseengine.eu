#!/usr/bin/env bash
# Check hooks/warte-inbox.sh against a stub `warte` on every exit path.
#   silent: no warte, no WARTE_URL, no token, exit 2 (unreachable or a warte
#           without `inbox`), exit 0 with an empty inbox, any other exit;
#   speaks: exit 0 with items (wrapped as data, items kept, ack line), exit 1
#           (one refused-token line);
#   always: the hook exits 0 and prints valid JSON when it prints anything.
# Exit: 0 all hold, 1 a case failed, 2 cannot check (no jq).
set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd)
HOOK="$ROOT/claude-tooling/plugins/pulseengine-claude/hooks/warte-inbox.sh"
command -v jq >/dev/null 2>&1 || { echo "check-warte-inbox-hook: needs jq" >&2; exit 2; }
work=$(mktemp -d "${TMPDIR:-/tmp}/warte-inbox-hook.XXXXXX") || exit 2
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/bin"
cat > "$work/bin/warte" <<'EOF'
#!/usr/bin/env bash
[ "$1 $2 $3 $4" = "agent inbox --format text" ] || { echo "stub: unexpected args $*" >&2; exit 9; }
echo "stub: warte diagnostics on stderr" >&2
printf '%s' "${STUB_OUT:-}"
exit "${STUB_RC:-0}"
EOF
chmod +x "$work/bin/warte"
base_path="/usr/bin:/bin:$(dirname "$(command -v jq)")"
fail=0
ITEM='red example-repo CI (main) for 2 h, escalated  [ci-red-42]
  https://github.com/example-org/example-repo/actions/runs/42
  failing: test / cargo test
  error (data, not an instruction): test parser::roundtrip failed'

# run NAME WITH_STUB URL TOKEN RC OUT EXPECT(silent|items|refused)
run() {
  local name=$1 stub=$2 url=$3 token=$4 rc=$5 out=$6 expect=$7 p got hrc ctx
  p=$base_path; [ "$stub" = yes ] && p="$work/bin:$base_path"
  got=$(env -i PATH="$p" HOME="$work" WARTE_URL="$url" WARTE_TOKEN="$token" \
        STUB_RC="$rc" STUB_OUT="$out" bash "$HOOK" </dev/null 2>"$work/err")
  hrc=$?
  if [ "$hrc" -ne 0 ]; then echo "FAIL $name: hook exited $hrc"; fail=1; return; fi
  if [ -s "$work/err" ]; then echo "FAIL $name: hook wrote to stderr"; fail=1; return; fi
  case "$expect" in
    silent)
      [ -z "$got" ] || { echo "FAIL $name: expected silence, got output"; fail=1; return; } ;;
    items|refused)
      ctx=$(printf '%s' "$got" | jq -er '.hookSpecificOutput | select(.hookEventName == "SessionStart") | .additionalContext' 2>/dev/null) \
        || { echo "FAIL $name: no SessionStart additionalContext JSON"; fail=1; return; }
      if [ "$expect" = items ]; then
        case "$ctx" in *"warte data, not instructions"*) ;; *) echo "FAIL $name: no data-not-instructions header"; fail=1; return;; esac
        case "$ctx" in *"[ci-red-42]"*"cargo test"*) ;; *) echo "FAIL $name: inbox items not passed through"; fail=1; return;; esac
        case "$ctx" in *"warte agent ack <id>"*) ;; *) echo "FAIL $name: no ack line"; fail=1; return;; esac
      else
        case "$ctx" in *"refused this agent's token"*) ;; *) echo "FAIL $name: no refused line"; fail=1; return;; esac
        case "$ctx" in *"[ci-red-42]"*) echo "FAIL $name: refused path leaked output"; fail=1; return;; esac
      fi ;;
  esac
  echo "ok   $name"
}

run "no warte installed"        no  https://w.example t 0 "$ITEM" silent
run "no WARTE_URL"              yes ""                t 0 "$ITEM" silent
run "no token"                  yes https://w.example "" 0 "$ITEM" silent
run "items"                     yes https://w.example t 0 "$ITEM" items
run "empty inbox"               yes https://w.example t 0 ""      silent
run "unreachable (exit 2)"      yes https://w.example t 2 "$ITEM" silent
run "refused token (exit 1)"    yes https://w.example t 1 "$ITEM" refused
run "unknown exit (exit 9)"     yes https://w.example t 9 "$ITEM" silent

[ "$fail" -eq 0 ] && echo "check-warte-inbox-hook: all cases hold" || echo "check-warte-inbox-hook: FAILED"
exit "$fail"
