#!/bin/sh
# Builds Mikuda.app and target/installer/Mikuda.dmg. Runs on a Mac.
#
# Not signed by Apple: macOS blocks the first start, and the user allows it in
# System Settings, Privacy & Security, Open Anyway. Signed ad hoc, a changed
# app counts as a new one, so permissions may be asked again after an update.
# With a certificate named "Mikuda own signing" in the keychain, made on this
# Mac, it is signed with that one, and macOS can know the next build again.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)

# The names of Mikuda's own Google project, when there is one: the file Google
# gives for a Desktop client, as installer/google.json. It is never committed.
if [ -f installer/google.json ]; then
  MIKUDA_GOOGLE_CLIENT=$(plutil -extract installed.client_id raw -o - installer/google.json)
  MIKUDA_GOOGLE_SECRET=$(plutil -extract installed.client_secret raw -o - installer/google.json)
  export MIKUDA_GOOGLE_CLIENT MIKUDA_GOOGLE_SECRET
  echo "With Mikuda's own Google project."
fi

# Mikuda's name at Slack, when it is registered there: one line, no secret.
if [ -f installer/slack.txt ]; then
  MIKUDA_SLACK_CLIENT=$(tr -d '[:space:]' < installer/slack.txt)
  export MIKUDA_SLACK_CLIENT
  echo "With Slack."
fi

# One program for both Apple chips and Intel.
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin
# What turns speech into text, also for both.
sh installer/mac/whisper.sh

out=target/installer
app=$out/Mikuda.app
rm -rf "$app" "$out/Mikuda.dmg"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create -output "$app/Contents/MacOS/mikuda" \
  target/aarch64-apple-darwin/release/mikuda target/x86_64-apple-darwin/release/mikuda
cp target/whisper/whisper-server "$app/Contents/MacOS/"
sed "s/@VERSION@/$version/g" installer/mac/Info.plist > "$app/Contents/Info.plist"
cp LICENSE THIRD-PARTY-NOTICES.md "$app/Contents/Resources/"

# The icon, from the Windows one.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
sips -s format png assets/mikuda.ico --out "$work/icon.png" >/dev/null
mkdir "$work/Mikuda.iconset"
for size in 16 32 128 256 512; do
  sips -z $size $size "$work/icon.png" --out "$work/Mikuda.iconset/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  sips -z $double $double "$work/icon.png" --out "$work/Mikuda.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$work/Mikuda.iconset" -o "$app/Contents/Resources/Mikuda.icns"

# "-" is ad hoc: no Apple account. The same name each time, so macOS can
# find the permissions it gave.
who=$(security find-identity -p codesigning 2>/dev/null | awk '/"Mikuda own signing"/ { print $2; exit }')
who=${who:--}
codesign --force --timestamp=none --sign "$who" --identifier com.ferdousmikdad.mikuda.whisper "$app/Contents/MacOS/whisper-server"
codesign --force --timestamp=none --sign "$who" --identifier com.ferdousmikdad.mikuda "$app"
codesign --verify --deep --strict --verbose=2 "$app"

# A disk image with the app and a link to Applications, to drag it there.
# Finder lays out its window: Mikuda left, Applications right, and an arrow in
# the picture behind them. If Finder may not be asked, it is a plain window.
mkdir -p "$work/disk/.background"
cp -R "$app" "$work/disk/"
ln -s /Applications "$work/disk/Applications"
cp installer/mac/disk.png "$work/disk/.background/disk.png"
hdiutil create -volname Mikuda -srcfolder "$work/disk" -ov -format UDRW "$work/open.dmg" >/dev/null
# At its usual place, as Finder writes the picture's path into the image.
mount=$(hdiutil attach "$work/open.dmg" -noautoopen -noverify | sed -n 's|.*\(/Volumes/.*\)|\1|p' | tail -n 1)
osascript installer/mac/disk.applescript "$mount" || echo "Finder did not lay out the window: it stays plain."
sync
hdiutil detach "$mount" >/dev/null || { sleep 3; hdiutil detach "$mount" -force >/dev/null; }
hdiutil convert "$work/open.dmg" -format UDZO -ov -o "$out/Mikuda.dmg" >/dev/null
hash=$(shasum -a 256 "$out/Mikuda.dmg" | cut -d ' ' -f 1)
echo "$hash  Mikuda.dmg" > "$out/Mikuda.dmg.sha256"
echo "$out/Mikuda.dmg"
echo "$(wc -c < "$out/Mikuda.dmg") bytes"
echo "$hash"
