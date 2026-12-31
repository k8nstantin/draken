#!/bin/bash
# Lays the approved mock (docs/phone.html, live, at the left) beside the pictures that run.sh made of the app (at the
# right), state by state: tools/phone/beside.sh [OUT.png]. Upright first, then landscape.
set -euo pipefail
cd "$(dirname "$0")/../.."
readonly CHROME="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
readonly OUT="${1:-target/phone/beside.png}"
readonly UPRIGHT="R9=thumb_360x780_card R10=thumb_360x780_draken inside=thumb_360x780_asks keys=disc_disc heard=talk_heard"
readonly LANDSCAPE="R10=thumb_780x360_draken inside=thumb_780x360_asks"
home=$(mktemp -d)
trap 'rm -rf "$home"' EXIT

# One state: the mock in a frame of its own, so that it has the size of a phone, and the picture of the app.
beside() {
    local -r width=$1 height=$2 state=${3%%=*} picture=${3#*=}
    [[ -s "target/phone/$picture.png" ]] || { echo "target/phone/$picture.png is missing: tools/phone/run.sh first" >&2; exit 1; }
    echo "<iframe src='file://$PWD/docs/phone.html?show=$state' width=$width height=$height></iframe>"
    echo "<img src='file://$PWD/target/phone/$picture.png' width=$width height=$height>"
}
{
    echo "<body style='margin:0;background:#888'><style>iframe,img{border:0;margin:4px;display:block}div{display:flex}</style><div>"
    for pair in $UPRIGHT; do beside 360 780 "$pair"; done
    echo "</div><div>"
    for pair in $LANDSCAPE; do beside 780 360 "$pair"; done
    echo "</div>"
} > "$home/beside.html"
"$CHROME" --headless=new --user-data-dir="$home/chrome" --allow-file-access-from-files --hide-scrollbars \
    --window-size=3690,1160 --virtual-time-budget=9000 --screenshot="$PWD/$OUT" "file://$home/beside.html" 2>/dev/null
echo "$OUT"
