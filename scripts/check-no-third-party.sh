#!/bin/bash
# check-no-third-party.sh <dir>: fail if the built site in <dir> loads anything
# from a host other than pulseengine.eu. Covers <script src>, <link> with a
# loading rel (stylesheet, preconnect, preload, modulepreload, dns-prefetch,
# icon), ES module `import ... from '<url>'` and CSS `url(...)`/`@import`.
# Plain <a href> links are navigation, not loads, and are not checked.
# Then: every vendored file under <dir>/vendor matches its SHA256SUMS.
#
# This is the static half of tests/playwright/no-third-party-loads.spec.js,
# which no CI job runs. The browser test sees runtime loads too, but needs
# a browser download; this one runs in the build job in a second.
set -u
dir="${1:-public}"
[ -d "$dir" ] || { echo "no such directory: $dir"; exit 2; }

ext='https?://(www\.)?[a-z0-9.-]+'
first_party='https?://(www\.)?pulseengine\.eu([/:"'"'"')]|$)'

hits=$(
  {
    grep -rEoh --include='*.html' "<script[^>]*src=[\"']${ext}[^\"']*" "$dir"
    grep -rEoh --include='*.html' "<link[^>]*rel=[\"']?(stylesheet|preconnect|preload|modulepreload|dns-prefetch|icon)[^>]*" "$dir" \
      | grep -Eo "href=[\"']${ext}[^\"']*"
    grep -rEoh --include='*.html' --include='*.js' --include='*.mjs' "(import|from)[[:space:]]*\(?[\"']${ext}[^\"']*" "$dir"
    grep -rEoh --include='*.html' --include='*.css' "(url\(|@import[[:space:]]+)[\"']?${ext}[^\"')]*" "$dir"
  } 2>/dev/null | grep -Ev "$first_party" | sort -u
)

if [ -n "$hits" ]; then
  echo "third-party loads found in $dir (self-host them under static/, pinned):"
  printf '%s\n' "$hits"
  exit 1
fi
echo "no third-party loads in $dir"

# Self-hosted is half of it; a vendored library must also be the pinned bytes.
# Every directory under vendor/ that carries a SHA256SUMS file is checked
# against it (static/vendor/three/r185/SOURCE.txt says where the files came
# from), and a vendored script or stylesheet without one fails.
if [ -d "$dir/vendor" ]; then
  if command -v sha256sum >/dev/null 2>&1; then sum="sha256sum"; else sum="shasum -a 256"; fi
  bad=0
  while IFS= read -r f; do
    if [ ! -f "$(dirname "$f")/SHA256SUMS" ]; then
      echo "vendored file without a SHA256SUMS next to it: $f"
      bad=1
    fi
  done < <(find "$dir/vendor" -type f \( -name '*.js' -o -name '*.mjs' -o -name '*.css' \))
  while IFS= read -r s; do
    # shellcheck disable=SC2086  # $sum is a command with its arguments
    if ! (cd "$(dirname "$s")" && $sum -c --quiet SHA256SUMS); then
      echo "vendored files do not match $s"
      bad=1
    fi
  done < <(find "$dir/vendor" -type f -name SHA256SUMS)
  [ "$bad" -eq 0 ] || exit 1
  echo "vendored files in $dir/vendor match their SHA256SUMS"
fi
