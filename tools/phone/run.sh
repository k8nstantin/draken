#!/bin/bash
# Tries the page of the app: all parts of drive.mjs, or those that are named. Seven run side by side: with more of them
# a busy Mac is late for the four seconds of Undo. The pictures go into target/phone.
set -uo pipefail
cd "$(dirname "$0")/../.."
readonly OUT="target/phone"
mkdir -p "$OUT"
readonly PARTS="${*:-answers thumb thumb_large thumb_low tablet tablet_small terminal landscape before start drum late markup sizes install means question typing disc talk drumtalk}"
# shellcheck disable=SC2086 # the names of the parts are words
printf '%s\n' $PARTS | xargs -P 7 -I {} sh -c "node tools/phone/drive.mjs {} $OUT >$OUT/{}.txt 2>&1"
result=$?
for part in $PARTS; do
    echo "== $part"
    cat "$OUT/$part.txt"
done
exit "$result"
