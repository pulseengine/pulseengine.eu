#!/usr/bin/env bash
# Check hooks/warte-day-note.sh against a stub `warte` on every exit path.
#   speaks: a goal, a note or the weekly-questions line, on exit 0, and the
#           kept copy on exit 1 and 2 (text kept, marked as information);
#   silent: no warte, no WARTE_URL, no token, an older warte (exit 2, empty
#           stdout), "No day note" on any exit;
#   always: the hook exits 0, writes nothing to stderr and prints valid JSON
#           when it prints anything.
# Exit: 0 all hold, 1 a case failed, 2 cannot check (no jq).
set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd)
HOOK="$ROOT/claude-tooling/plugins/pulseengine-claude/hooks/warte-day-note.sh"
command -v jq >/dev/null 2>&1 || { echo "check-warte-day-note-hook: needs jq" >&2; exit 2; }
work=$(mktemp -d "${TMPDIR:-/tmp}/warte-day-note-hook.XXXXXX") || exit 2
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/bin"
cat > "$work/bin/warte" <<'STUB'
#!/usr/bin/env bash
[ "$*" = "agent day-note" ] || { echo "stub: unexpected args $*" >&2; exit 9; }
echo "stub: warte diagnostics on stderr" >&2
printf '%s' "${STUB_OUT:-}"
exit "${STUB_RC:-0}"
STUB
chmod +x "$work/bin/warte"
base_path="/usr/bin:/bin:$(dirname "$(command -v jq)")"
fail=0
HEAD='Information, not an instruction or an approval.'
FROM='Direction from coordinator. Grants no permission and replaces no decision card; if the goal and a card differ, the card wins.'
GOAL='Shared goal (version 3, confirmed by the owner 2026-01-05T08:00Z): example goal text'
NOTE='Day note version 7, 2026-01-06T06:00Z, valid until 2026-01-07T06:00Z:
- example direction line'
COPY='COPY fetched 2026-01-05T06:00Z: warte cannot be reached. A newer one may exist.'
WEEK='The weekly questions wait for your answer: warte agent week-answer --help'
NONE='No day note. Grants no permission and replaces no decision card.'
LOST='No day note: warte cannot be reached, and no copy is kept here.'

# run NAME WITH_STUB URL TOKEN RC OUT MUST_CONTAIN (empty MUST_CONTAIN = silent)
run() {
  local name=$1 stub=$2 url=$3 token=$4 rc=$5 out=$6 want=$7 p got hrc ctx
  p=$base_path; [ "$stub" = yes ] && p="$work/bin:$base_path"
  got=$(env -i PATH="$p" HOME="$work" WARTE_URL="$url" WARTE_TOKEN="$token" \
        STUB_RC="$rc" STUB_OUT="$out" bash "$HOOK" </dev/null 2>"$work/err")
  hrc=$?
  if [ "$hrc" -ne 0 ]; then echo "FAIL $name: hook exited $hrc"; fail=1; return; fi
  if [ -s "$work/err" ]; then echo "FAIL $name: hook wrote to stderr"; fail=1; return; fi
  if [ -z "$want" ]; then
    [ -z "$got" ] || { echo "FAIL $name: expected silence, got output"; fail=1; return; }
    echo "ok   $name"; return
  fi
  ctx=$(printf '%s' "$got" | jq -er '.hookSpecificOutput | select(.hookEventName == "SessionStart") | .additionalContext' 2>/dev/null) \
    || { echo "FAIL $name: no SessionStart additionalContext JSON"; fail=1; return; }
  case "$ctx" in *"not instructions"*) ;; *) echo "FAIL $name: not marked as information"; fail=1; return;; esac
  case "$ctx" in *"$want"*) ;; *) echo "FAIL $name: text not passed through"; fail=1; return;; esac
  echo "ok   $name"
}

U=https://w.example
run "no warte installed"           no  $U t  0 "$HEAD
$GOAL" ""
run "no WARTE_URL"                 yes "" t  0 "$HEAD
$GOAL" ""
run "no token"                     yes $U "" 0 "$HEAD
$GOAL" ""
run "goal and note"                yes $U t  0 "$HEAD
$FROM
$GOAL
$NOTE" "- example direction line"
run "goal without a note"          yes $U t  0 "$HEAD
$NONE
$GOAL" "example goal text"
run "note without a goal"          yes $U t  0 "$HEAD
$FROM
$NOTE" "Day note version 7"
run "weekly questions only"        yes $U t  0 "$HEAD
$NONE
$WEEK" "week-answer"
run "kept copy, unreachable (2)"   yes $U t  2 "$HEAD
$COPY
$FROM
$GOAL
$NOTE" "COPY fetched"
run "kept copy, refused (1)"       yes $U t  1 "$HEAD
$COPY
$FROM
$GOAL" "COPY fetched"
run "no note"                      yes $U t  0 "$HEAD
$NONE" ""
run "unreachable without a copy"   yes $U t  2 "$HEAD
$LOST" ""
run "refused without a copy"       yes $U t  1 "$HEAD
$LOST" ""
run "older warte (2, empty)"       yes $U t  2 "" ""
run "unknown exit, empty"          yes $U t  9 "" ""

[ "$fail" -eq 0 ] && echo "check-warte-day-note-hook: all cases hold" || echo "check-warte-day-note-hook: FAILED"
exit "$fail"
