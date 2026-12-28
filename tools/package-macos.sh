#!/usr/bin/env bash
# Build the other architecture against the same macOS SDK as the host.
set -euo pipefail
cd "$(dirname "$0")/.."
version="$1"
case "$(uname -m)" in
  arm64) other=x86_64-apple-darwin ;;
  x86_64) other=aarch64-apple-darwin ;;
  *) exit 2 ;;
esac
base=target/packages
app="$base/disk/EasySTT.app"
bin="$app/Contents/MacOS"
res="$app/Contents/Resources"
dmg=dist/EasySTT-macOS-universal.dmg
mkdir -p "$bin" "$res"/{en,uk,ru}.lproj dist
cargo build --locked --release --target "$other" --bin EasySTT
lipo -create target/release/EasySTT "target/$other/release/EasySTT" -output "$bin/EasySTT"
chmod 755 "$bin/EasySTT"
lipo -info "$bin/EasySTT"
lipo "$bin/EasySTT" -verify_arch arm64 x86_64
otool -arch all -L "$bin/EasySTT" | tee "$base/mac-dependencies.txt"
if grep -E '(/opt/homebrew|/usr/local|/Users/|@rpath/)' "$base/mac-dependencies.txt"; then exit 2; fi
sed "s/@VERSION@/$version/g" packaging/macos/Info.plist > "$app/Contents/Info.plist"
printf '"NSMicrophoneUsageDescription" = "EasySTT uses the microphone while you dictate. Speech is transcribed on this Mac.";\n' > "$res/en.lproj/InfoPlist.strings"
printf '"NSMicrophoneUsageDescription" = "EasySTT використовує мікрофон під час диктування. Звук обробляється на цьому Mac.";\n' > "$res/uk.lproj/InfoPlist.strings"
printf '"NSMicrophoneUsageDescription" = "EasySTT использует микрофон во время диктовки. Звук обрабатывается на этом Mac.";\n' > "$res/ru.lproj/InfoPlist.strings"
plutil -lint "$app/Contents/Info.plist" "$res"/*.lproj/InfoPlist.strings
cargo run --locked --release --example icon -- --macos
iconutil --convert icns "$base/EasySTT.iconset" --output "$res/EasySTT.icns"
cp LICENSE THIRD_PARTY.txt README.md README.en.md README.ru.md "$res/"
# Local ad-hoc signature for the universal binary. No Developer ID or notarization.
codesign --force --sign - --timestamp=none --entitlements packaging/macos/entitlements.plist "$app"
codesign --verify --deep --strict --verbose=2 "$app"
EASYSTT_UI_TEST=1 "$bin/EasySTT" --check-ui
ln -s /Applications "$base/disk/Applications"
hdiutil create -quiet -ov -volname EasySTT -srcfolder "$base/disk" -format UDZO -fs HFS+ "$dmg"
hdiutil verify "$dmg"
mkdir -p "$base/mount"
mount="$PWD/$base/mount"
hdiutil attach "$dmg" -mountpoint "$mount" -nobrowse -readonly -quiet
trap 'hdiutil detach "$mount" -quiet' EXIT
codesign --verify --deep --strict --verbose=2 "$mount/EasySTT.app"
cmp "$bin/EasySTT" "$mount/EasySTT.app/Contents/MacOS/EasySTT"
test "$(readlink "$mount/Applications")" = /Applications
