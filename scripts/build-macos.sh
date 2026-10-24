#!/bin/sh
set -eu
PROJECT_ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$PROJECT_ROOT"
. "$PROJECT_ROOT/scripts/toolchain.sh"

if [ "$(uname -s)" != Darwin ]; then
    printf '%s\n' 'Build the macOS app on macOS.' >&2
    exit 1
fi

cargo build --locked --release
APP_PATH="$PROJECT_ROOT/dist/PingPong.app"
mkdir -p "$APP_PATH/Contents/MacOS" "$APP_PATH/Contents/Resources"
cp target/release/pingpong "$APP_PATH/Contents/MacOS/PingPong.new"
mv -f "$APP_PATH/Contents/MacOS/PingPong.new" "$APP_PATH/Contents/MacOS/PingPong"
cp assets/Info.plist "$APP_PATH/Contents/Info.plist"
python3 scripts/make-icon.py
cp dist/PingPong.icns "$APP_PATH/Contents/Resources/PingPong.icns"
mkdir -p "$APP_PATH/Contents/Resources/licenses"
cp assets/fonts/Geomini/OFL.txt "$APP_PATH/Contents/Resources/licenses/Geomini-OFL.txt"
cp assets/fonts/Space_Mono/OFL.txt "$APP_PATH/Contents/Resources/licenses/SpaceMono-OFL.txt"
codesign --force --deep --sign - "$APP_PATH"
ditto -c -k --sequesterRsrc --keepParent "$APP_PATH" "dist/PingPong-macOS-$(uname -m).zip"
printf '\n%s\n' "Built $APP_PATH"
