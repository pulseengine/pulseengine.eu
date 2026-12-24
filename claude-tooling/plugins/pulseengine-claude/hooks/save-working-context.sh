#!/usr/bin/env bash
# SessionEnd + PreCompact hook (pulseengine-claude): persist a working-context
# checkpoint to .claude/pulseengine/working-context.md so the next session (or
# the post-compaction window) can resume instead of starting cold.
#
# The file has two parts:
#   - "## State (auto)"          — regenerated mechanically on every save.
#   - "## Session notes"         — agent-maintained narrative; PRESERVED across
#                                  saves (the capture-session-learnings skill
#                                  writes this; the hook never clobbers it).
#
# The checkpoint is session state, not source: the hook keeps it out of git via
# .git/info/exclude (local, never committed). Fails open.
#
# The new text is written beside the file and renamed over it only when it is
# complete, so a save that is killed halfway leaves the old checkpoint whole.

git rev-parse --is-inside-work-tree >/dev/null 2>&1 || exit 0

dir=".claude/pulseengine"
file="${dir}/working-context.md"
mkdir -p "$dir" 2>/dev/null || exit 0

# Keep the checkpoint local-only — append to the repo's private exclude once.
exclude=".git/info/exclude"
if [ -f "$exclude" ] && ! grep -qxF "$dir/" "$exclude" 2>/dev/null; then
  printf '%s/\n' "$dir" >> "$exclude" 2>/dev/null || true
fi

# Preserve any existing agent-authored notes section.
notes=""
if [ -f "$file" ]; then
  notes="$(awk '/^## Session notes/{f=1} f{print}' "$file")" || exit 0
fi

# Leftovers of saves that were killed, one hour old or more.
find "$dir" -maxdepth 1 -type f -name '.working-context.??????' -mmin +60 -delete 2>/dev/null
tmp="$(mktemp "${dir}/.working-context.XXXXXX" 2>/dev/null)" || exit 0
trap 'rm -f -- "${tmp:?}"' EXIT

repo="$(basename "$(git rev-parse --show-toplevel 2>/dev/null || echo unknown)")"
branch="$(git rev-parse --abbrev-ref HEAD 2>/dev/null || echo '?')"
stamp="$(date -u '+%Y-%m-%d %H:%M UTC' 2>/dev/null || echo unknown)"

{
  echo "# Working context — ${repo}"
  echo
  echo "## State (auto — regenerated each save)"
  echo "- Saved: ${stamp}"
  echo "- Branch: \`${branch}\`"
  echo "- Uncommitted files: $(git status --porcelain 2>/dev/null | awk 'END{print NR}')"
  echo "- Recent commits:"
  git log --oneline -5 2>/dev/null | sed 's/^/    /' || true
  echo
  if [ -n "$notes" ]; then
    printf '%s\n' "$notes" || exit 0
  else
    echo "## Session notes (agent-maintained — survives auto-saves)"
    echo
    echo "_Not yet captured. Run the capture-session-learnings skill to record what"
    echo "this session is doing, key decisions, and what's next._"
  fi
} > "$tmp" 2>/dev/null || exit 0

# A full disk or a failed read must not replace good notes with fewer.
if [ -n "$notes" ]; then
  [ "$(awk '/^## Session notes/{f=1} f{print}' "$tmp")" = "$notes" ] || exit 0
fi
chmod 644 "$tmp" 2>/dev/null
mv -f -- "$tmp" "$file" 2>/dev/null

exit 0
