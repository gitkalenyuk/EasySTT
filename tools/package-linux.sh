#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
version="$1"
base=target/packages/linux
pkg="$base/deb"
name=io.github.gitkalenyuk.EasySTT
deb=dist/EasySTT-linux-amd64.deb
test "$(uname -m)" = x86_64
mkdir -p "$pkg/DEBIAN" "$pkg/usr/share/doc/easystt" dist
install -Dm755 target/release/EasySTT "$pkg/usr/bin/easystt"
install -Dm644 docs/assets/icon.png "$pkg/usr/share/icons/hicolor/256x256/apps/$name.png"
desktop-file-validate "packaging/linux/$name.desktop"
install -Dm644 "packaging/linux/$name.desktop" "$pkg/usr/share/applications/$name.desktop"
install -m644 README.md README.en.md README.ru.md LICENSE THIRD_PARTY.txt "$pkg/usr/share/doc/easystt/"
cp LICENSE "$pkg/usr/share/doc/easystt/copyright"
cat > "$pkg/DEBIAN/control" <<EOF
Package: easystt
Version: $version
Section: sound
Priority: optional
Architecture: amd64
Maintainer: EasySTT contributors <202766908+gitkalenyuk@users.noreply.github.com>
Homepage: https://gitkalenyuk.github.io/EasySTT/
Depends: libc6 (>= 2.35), libgcc-s1, libgtk-3-0, libglib2.0-0, libx11-6, libcairo2, libgdk-pixbuf-2.0-0, libasound2, libsecret-1-0, libcurl4, libayatana-appindicator3-1, libatspi2.0-0, libxtst6, libgtk-layer-shell0, fonts-liberation2, ca-certificates
Recommends: xdg-desktop-portal, libasound2-plugins
Description: Offline voice typing with TinyASR
 A native desktop app for dictation, configurable hotkeys and text insertion.
 Models download on demand during setup. Audio remains on the device.
EOF
dpkg-deb --root-owner-group -Zxz --build "$pkg" "$deb"
dpkg-deb --info "$deb"
dpkg-deb --extract "$deb" "$base/inspect"
cmp target/release/EasySTT "$base/inspect/usr/bin/easystt"
ldd "$base/inspect/usr/bin/easystt" | tee "$base/dependencies.txt"
if grep -q 'not found' "$base/dependencies.txt"; then exit 1; fi
sudo apt-get -s install "./$deb"
mkdir -p "$base/EasySTT"
install -m755 target/release/EasySTT "$base/EasySTT/easystt"
cp README.md README.en.md README.ru.md LICENSE THIRD_PARTY.txt "$base/EasySTT/"
cp "$base/dependencies.txt" "$base/EasySTT/"
tar -C "$base" -czf dist/EasySTT-linux-x86_64.tar.gz EasySTT
tar -tzf dist/EasySTT-linux-x86_64.tar.gz
