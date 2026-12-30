#!/bin/bash
# Tries the page of the app: all parts of drive.mjs side by side, or those that are named. The pictures go into
# target/phone.
set -uo pipefail
cd "$(dirname "$0")/../.."
readonly OUT="target/phone"
mkdir -p "$OUT"
waits=()
for part in ${@:-before start drum late markup sizes install terminal answers typing disc talk drumtalk landscape thumb thumb_large thumb_low}; do
    node tools/phone/drive.mjs "$part" "$OUT" >"$OUT/$part.txt" 2>&1 &
    waits+=("$!:$part")
done
result=0
for one in "${waits[@]}"; do
    wait "${one%%:*}" || result=1
    echo "== ${one#*:}"
    cat "$OUT/${one#*:}.txt"
done
exit "$result"
