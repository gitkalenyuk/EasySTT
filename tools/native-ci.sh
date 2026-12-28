#!/usr/bin/env bash
# Manual GitHub Actions job. Does not publish or read any release credentials.
set -euo pipefail
cd "$(dirname "$0")/.."
job="$1"
version=$(awk -F '"' '/^version = "/ {print $2; exit}' Cargo.toml)
mkdir -p dist target/checks
if [[ $job == Linux-x86_64 ]]; then
  sudo apt-get -qq update
  sudo apt-get install -y --no-install-recommends libasound2-dev libgtk-3-dev libayatana-appindicator3-dev \
    libgtk-layer-shell-dev libxtst-dev libsecret-1-dev libcurl4-openssl-dev libatspi2.0-dev \
    fonts-liberation2 pkg-config xvfb xauth dbus-x11 ffmpeg desktop-file-utils \
    libasound2-plugins pulseaudio pulseaudio-utils xdotool xclip at-spi2-core x11-xserver-utils
elif [[ $job == macOS-universal ]]; then
  case "$(uname -m)" in
    arm64) rustup target add x86_64-apple-darwin ;;
    x86_64) rustup target add aarch64-apple-darwin ;;
    *) exit 2 ;;
  esac
fi
rustc -Vv
cargo -V
# Keep diagnostics independent of the hosted runner's filesystem.
export RUSTFLAGS="--remap-path-prefix=$HOME=/home/builder --remap-path-prefix=$PWD=/easystt"
cargo build --locked --release --bin EasySTT
cargo test --locked --release --lib --bin EasySTT
cargo run --locked --release --example screens -- --all
for page in Welcome Home Speech Recording Appearance; do
  cp "target/checks/ui/uk-Light-$page.png" dist/
done

if [[ $job == Linux-x86_64 ]]; then
  dbus-run-session -- xvfb-run -a -s '-screen 0 1600x1000x24' env NO_AT_BRIDGE=1 EASYSTT_UI_TEST=1 \
    timeout 30 target/release/EasySTT --check-ui
else
  EASYSTT_UI_TEST=1 target/release/EasySTT --check-ui
fi

# Use the actual HTTPS downloader and a fixed public offline test fixture.
for attempt in 1 2 3; do
  if cargo run --locked --release --example download; then break; fi
  if [[ $attempt == 3 ]]; then exit 1; fi
done
mkdir -p target/checks/models
cp target/checks/winhttp/*.gz target/checks/models/
curl -fsSL --retry 3 --proto '=https' --proto-redir '=https' \
  https://raw.githubusercontent.com/rhasspy/piper-samples/6138836197062b09f64997d5d06f30211cad0def/samples/uk/uk_UA/lada/medium/speaker_0.mp3 \
  -o target/checks/uk.mp3
if command -v ffmpeg >/dev/null; then
  ffmpeg -y -v error -i target/checks/uk.mp3 -ac 1 -ar 16000 -c:a pcm_s16le target/checks/uk.wav
else
  afconvert -f WAVE -d LEI16@16000 -c 1 target/checks/uk.mp3 target/checks/uk.wav
fi
cargo test --locked --release --lib --bin EasySTT -- --ignored

case "$job" in
  Linux-x86_64)
    ci_failed=0
    for channel in fallback accessible live live-fallback; do
      dbus-run-session -- xvfb-run -a -s '-screen 0 1600x1000x24' timeout 65 bash tools/ci-x11.sh "$channel" || ci_failed=1
    done
    test "$ci_failed" = 0
    bash tools/package-linux.sh "$version"
    ;;
  macOS-universal) bash tools/package-macos.sh "$version" ;;
  macOS-Intel-check)
    [[ $(uname -m) == x86_64 ]]
    file target/release/EasySTT
    ;;
  *) exit 2 ;;
esac
(cd dist && shasum -a 256 ./* | tee ../target/checks/digests.txt)
cp target/checks/digests.txt dist/manifest.sha256
