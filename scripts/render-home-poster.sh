#!/usr/bin/env bash
# Render the home page world to its two poster images, and print the label
# positions sass/_home.scss needs for them.
#
#   static/img/home/world-poster.webp         1440x810, the wide 16:9 world
#   static/img/home/world-poster-narrow.webp  750x1000, the narrow 3:4 world
#
# With `stack`, render the products page's stack (static/stack-world.js)
# instead, and print the label positions for sass/_stack.scss:
#
#   static/img/products/stack-poster.webp         1200x900, the wide 4:3 stack
#   static/img/products/stack-poster-narrow.webp  720x720, the narrow 1:1 stack
#   (narrow, the labels sit under the picture, so only the wide positions count)
#
# Usage: scripts/render-home-poster.sh [home|stack]
#   CHROME=/path/to/chrome   override the browser binary
#   QUALITY=55               cwebp quality (default 55)
#
# tools/home-poster/render.html draws one deterministic frame with the vendored
# three.js and static/home-world.js in poster mode, so the poster is the first
# frame the live page draws. WebGL runs on SwiftShader, so no GPU is needed.
# Needs cwebp (brew install webp). Look at both images before committing them,
# and copy the printed positions into sass/_home.scss.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
page="$root/tools/home-poster/render.html"
scene="${1:-home}"
case "$scene" in
  home)  outdir="$root/static/img/home" ;;
  stack) outdir="$root/static/img/products" ;;
  *) echo "error: unknown scene '$scene' (home or stack)" >&2; exit 2 ;;
esac
quality="${QUALITY:-55}"
three="$(sed -n 's/^three = "\(.*\)"$/\1/p' "$root/data/home.toml")"
[[ -n "$three" ]] || { echo "error: no three = \"...\" in data/home.toml" >&2; exit 1; }

chrome="${CHROME:-}"
if [[ -z "$chrome" ]]; then
  for c in "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" \
           google-chrome google-chrome-stable chromium chromium-browser; do
    if [[ -x "$c" ]] || command -v "$c" >/dev/null 2>&1; then chrome="$c"; break; fi
  done
fi
[[ -n "$chrome" ]] || { echo "error: no Chrome/Chromium found; set CHROME=" >&2; exit 1; }
command -v cwebp >/dev/null 2>&1 || { echo "error: cwebp not found (brew install webp)" >&2; exit 1; }

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
url="file://$page?three=../../static/$three&scene=$scene"

flags=(--headless=new --hide-scrollbars --force-device-scale-factor=1
       --use-angle=swiftshader --enable-unsafe-swiftshader
       --allow-file-access-from-files --default-background-color=00000000
       --virtual-time-budget=20000 --user-data-dir="$tmp/profile")

# The module imports are asynchronous and virtual time does not always wait
# for them, so a run counts only when the page logged its label positions,
# which it does after drawing the frame. Up to three tries.
render() { # name width height
  local name="$1" w="$2" h="$3" pos="" try
  for try in 1 2 3; do
    rm -f "$tmp/$name.png"
    # The viewport is shorter than the window, so open it taller and crop.
    "$chrome" "${flags[@]}" --enable-logging=stderr --v=0 --window-size="$w,$((h + 200))" \
      --screenshot="$tmp/$name.png" "$url&w=$w&h=$h" >"$tmp/$name.log" 2>&1 || true
    pos="$(sed -n 's/.*POSTER-LABELS \({.*}\).*/\1/p' "$tmp/$name.log" | head -n 1)"
    # An empty transparent frame compresses to a few kilobytes; a drawn one does not.
    if [[ -n "$pos" && "$(wc -c <"$tmp/$name.png" 2>/dev/null || echo 0)" -gt 20000 \
          && "$pos" == *"\"size\":[$w,$h]"* ]]; then break; fi
    echo "note: $name try $try did not finish drawing; retrying" >&2
    pos=""
  done
  if [[ -z "$pos" ]]; then
    echo "error: no complete render of $name; Chrome's log:" >&2
    cat "$tmp/$name.log" >&2
    exit 1
  fi
  cwebp -quiet -q "$quality" -alpha_q 80 -m 6 -crop 0 0 "$w" "$h" "$tmp/$name.png" -o "$outdir/$name.webp"
  printf '%s  %s bytes  labels %s\n' "$name.webp" "$(wc -c <"$outdir/$name.webp" | tr -d ' ')" "$pos"
}

mkdir -p "$outdir"
if [[ "$scene" == stack ]]; then
  render stack-poster 1200 900
  render stack-poster-narrow 720 720
else
  render world-poster 1440 810
  render world-poster-narrow 750 1000
fi
