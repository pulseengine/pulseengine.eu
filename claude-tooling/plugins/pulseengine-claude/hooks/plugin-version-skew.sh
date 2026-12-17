#!/usr/bin/env bash
# SessionStart hook (pulseengine-claude): say so when this session runs an
# older plugin than the one already fetched. A session keeps the plugin it
# started with; relay on 0.72.1 rejected an owner's warte answer for a field
# that 0.81.0 accepts ("unexpected field 'reading'", 2026-12-17) and nothing
# told it why. The newest version is read from the marketplace clone and the
# plugin cache, both local: no network, never blocks, fails open.

# shellcheck source=lib-emit.sh
. "$(dirname "$0")/lib-emit.sh"

root="${CLAUDE_PLUGIN_ROOT:-$(cd "$(dirname "$0")/.." && pwd)}"
running="$(sed -n 's/.*"version": *"\([0-9][0-9.]*\)".*/\1/p' "$root/.claude-plugin/plugin.json" 2>/dev/null | head -1)"
[ -n "$running" ] || exit 0

market="${PULSEENGINE_MARKETPLACE_JSON:-$HOME/.claude/plugins/marketplaces/pulseengine-eu/.claude-plugin/marketplace.json}"
candidates="$(sed -n 's/.*"version": *"\([0-9][0-9.]*\)".*/\1/p' "$market" 2>/dev/null)
$(ls "$root/.." 2>/dev/null)"

# Highest dotted version among the candidates (bash 3.2 and BSD tools: no sort -V).
newest="$(printf '%s\n%s\n' "$running" "$candidates" | grep -E '^[0-9]+(\.[0-9]+)*$' |
  awk -F. '{ printf "%06d%06d%06d %s\n", $1, $2, $3, $0 }' | sort | tail -1 | cut -d' ' -f2)"

[ -n "$newest" ] && [ "$newest" != "$running" ] || exit 0

emit_context plugin-version-skew <<EOF
## pulseengine-claude: this session runs plugin $running, but $newest is already fetched

A session keeps the plugin version it started with. Skills, hooks and notice.py here are $running's: an owner answer in a newer format can be rejected by this notice.py and is read again once the session runs the newer plugin (0.81.0 or later). Do not work around it. Tell the coordinator; the owner restarts the session or runs \`/reload-plugins\`.
EOF
exit 0
