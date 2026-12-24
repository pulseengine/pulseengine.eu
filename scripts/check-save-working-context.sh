#!/usr/bin/env bash
# Kills hooks/save-working-context.sh at 40 moments of a save: the session notes
# must survive every time. The version before 0.88.2 lost them in 22 of 40 runs.
set -u
hook=${1:-"$(cd "$(dirname "$0")/.." && pwd)/claude-tooling/plugins/pulseengine-claude/hooks/save-working-context.sh"}
work=$(mktemp -d) || exit 2
trap 'rm -rf -- "${work:?}"' EXIT
cd "$work" || exit 2
git init -q . && git -c user.name=t -c user.email=t@example.org -c commit.gpgsign=false commit -q --allow-empty -m x
f=.claude/pulseengine/working-context.md
notes() { awk '/^## Session notes/{f=1} f{print}' "$f" | cksum; }
fill() {
  mkdir -p .claude/pulseengine
  { echo "# W"; echo; echo "## Session notes (x)"
    awk 'BEGIN{for(i=0;i<4000;i++)print "line " i " some notes about the work, fifty characters"}'; } > "$f"
}
fill; want=$(notes)
runs=0; killed=0; lost=0
for ms in $(seq 10 15 595); do
  fill
  bash "$hook" 2>/dev/null & p=$!
  perl -e 'select undef,undef,undef,$ARGV[0]/1000' "$ms"
  kill -9 "$p" 2>/dev/null && killed=$((killed+1))
  wait "$p" 2>/dev/null
  runs=$((runs+1)); [ "$(notes)" = "$want" ] || lost=$((lost+1))
done
fill; bash "$hook"
saved=0; { [ "$(notes)" = "$want" ] && grep -q '^- Saved: 2' "$f"; } && saved=1
echo "runs $runs, killed $killed, notes lost $lost, a full save works: $saved"
[ "$runs" -eq 40 ] && [ "$killed" -gt 0 ] && [ "$lost" -eq 0 ] && [ "$saved" -eq 1 ]
