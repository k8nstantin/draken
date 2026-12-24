#!/bin/bash
# Builds Draken.app and puts it into ~/Applications.
#
#   macos/bundle.sh            build, draw the icon, sign for this Mac, install
#   macos/bundle.sh --stage    the same without installing: target/bundle/Draken.app
#
# It replaces only an app whose identifier is Draken's own, and keeps the one before in target/bundle/previous.app.
set -euo pipefail
cd "$(dirname "$0")/.."

readonly STAGE="target/bundle"
readonly APP="$STAGE/Draken.app"
readonly HOME_OF_APPS="${DRAKEN_APPS:-$HOME/Applications}"
readonly INSTALLED="$HOME_OF_APPS/Draken.app"

identifier_of() {
    /usr/bin/plutil -extract CFBundleIdentifier raw -o - "$1/Contents/Info.plist"
}

if [[ $# -gt 1 || ( $# -eq 1 && "$1" != "--stage" ) ]]; then
    echo "usage: macos/bundle.sh [--stage]" >&2
    exit 64
fi

wanted="$(/usr/bin/plutil -extract CFBundleIdentifier raw -o - macos/Info.plist)"
if ! grep -qF "\"$wanted\"" src/config.rs; then
    echo "bundle: the identifier $wanted of macos/Info.plist is not the one in src/config.rs" >&2
    exit 1
fi
# Looked at before the long build, so that a refusal comes at once.
if [[ $# -eq 0 && -e "$INSTALLED" ]]; then
    found="$(identifier_of "$INSTALLED" 2>/dev/null || true)"
    if [[ "$found" != "$wanted" ]]; then
        echo "bundle: $INSTALLED is another app (${found:-no identifier}). It is left alone." >&2
        exit 1
    fi
fi

cargo build --locked --release --bin draken
version="$(cargo metadata --locked --no-deps --format-version 1 | /usr/bin/plutil -extract packages.0.version raw -o - -)"

rm -rf "$APP" "$STAGE/draken.iconset"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$STAGE/draken.iconset"
python3 macos/icon.py "$STAGE/draken.iconset"
/usr/bin/iconutil -c icns "$STAGE/draken.iconset" -o "$APP/Contents/Resources/draken.icns"
cp target/release/draken "$APP/Contents/MacOS/draken"
cp macos/Info.plist "$APP/Contents/Info.plist"
/usr/bin/plutil -replace CFBundleShortVersionString -string "$version" "$APP/Contents/Info.plist"
/usr/bin/plutil -replace CFBundleVersion -string "$version" "$APP/Contents/Info.plist"
/usr/bin/plutil -lint -s "$APP/Contents/Info.plist"
/usr/bin/codesign --force --sign - "$APP"
/usr/bin/codesign --verify --strict "$APP"

if [[ $# -eq 1 ]]; then
    echo "bundle: made $APP, version $version"
    exit 0
fi

mkdir -p "$HOME_OF_APPS"
if [[ -e "$INSTALLED" ]]; then
    rm -rf "$STAGE/previous.app"
    mv "$INSTALLED" "$STAGE/previous.app"
fi
if ! /usr/bin/ditto "$APP" "$INSTALLED"; then
    rm -rf "$INSTALLED"
    if [[ -e "$STAGE/previous.app" ]]; then
        mv "$STAGE/previous.app" "$INSTALLED"
    fi
    echo "bundle: not installed; what was there before is back" >&2
    exit 1
fi
touch "$INSTALLED" # so that the Finder and the Dock look at the icon again
echo "bundle: installed $INSTALLED, version $version"
