# Working on EasySTT

EasySTT shares Rust code for desktop behavior, speech, model management and drawing. The host adapters use Win32, AppKit and GTK 3. Users download a package and select models in the wizard. Build tools, FFmpeg and the website tests are for contributors only.

## Build on Windows x64

Use the stable `x86_64-pc-windows-msvc` toolchain with rustfmt and Clippy, Visual Studio Build Tools with the C++ workload and a Windows SDK that includes `rc.exe`. Run commands in the repository root. The build was tested with Rust 1.100.0. Cargo reads the static CRT setting in [`.cargo/config.toml`](.cargo/config.toml).

```powershell
cargo build --locked --release --bin EasySTT
```

The result is `target\release\EasySTT.exe`. The build does not download speech models. A debug executable uses `target\checks\desktop-profile` for its settings and models. Release builds use `%LOCALAPPDATA%\EasySTT`. Both use the same singleton and Windows hotkey namespace. Close the other build before interactive testing. For distribution, use the release script below so embedded diagnostic paths do not include your username or source directory.

Use `./tools/release.ps1 -WithSpeech -Versioned` to put the verified Windows executable and checksum under `dist/v<version>` without replacing a running copy.

## Build on Linux or macOS

Use stable Rust with Cargo and a native C toolchain. The build does not need a GitHub token. In both cases run `cargo build --locked --release --bin EasySTT`, then `cargo test --locked --release --lib --bin EasySTT`. The development executable is `target/release/EasySTT`. Install release builds using the packages below for integration with the OS.

- On Ubuntu 22.04 x86-64 install `build-essential pkg-config libasound2-dev libgtk-3-dev libayatana-appindicator3-dev libgtk-layer-shell-dev libxtst-dev libsecret-1-dev libcurl4-openssl-dev libatspi2.0-dev fonts-liberation2 desktop-file-utils`. Run `bash tools/package-linux.sh 0.2.0` to produce the DEB and archive in `dist/`. The script compares the executable in the DEB to the build, checks shared libraries and simulates installation.
- On macOS use Xcode's command line tools. Set `MACOSX_DEPLOYMENT_TARGET=12.0` in the build environment. Run `rustup target add x86_64-apple-darwin` on Apple Silicon or `rustup target add aarch64-apple-darwin` on Intel. Then run `bash tools/package-macos.sh 0.2.0` for a universal disk image. Packaging verifies the Mach-O architectures, links, app metadata and ad-hoc signature, then mounts the image read-only to check its contents. No Developer ID or notarization is configured.

## GitHub builds

Run [Build native desktops](.github/workflows/desktop.yml) manually for the desired branch and platform. The workflow has read-only repository access. It returns packages and render checks as short-lived artifacts. It never publishes a release. The Apple Silicon runner builds both slices. A separate Intel Mac builds and tests the Intel target. Linux runs on Ubuntu 22.04. When ARM capacity is limited, `macos-intel` also builds and validates the universal DMG on an Intel Mac.

Use `macos-arm` or `macos-intel` for one universal packaging job on a specific host. The optional `macos_image` field selects a GitHub-hosted macOS 15 or 26 image. Both configurations use the macOS 12 deployment target.

[tools/native-ci.sh](tools/native-ci.sh) checks the real model download and recognizer with a public Ukrainian fixture. Only the ephemeral GitHub-hosted Linux runner runs [the X11 test](tools/ci-x11.sh). A private Xvfb display, D-Bus session, PulseAudio monitor and throwaway profile keep the test separate from the user's desktop. The live test checks that an external GTK input grows more than once during playback, then compares the full result with the transcript. No physical microphone is required.

The `windows` workflow choice uses [an isolated input fixture](examples/windows_input.rs) on a disposable GitHub-hosted Windows runner. It checks Ctrl + Shift + Space in a native control and a local browser page with a temporary profile. For local checks, use the Rust test suite. Its desktop harness simulates modifiers, focus and text delivery in memory.

On Windows, live typing uses `EM_REPLACESEL` in standard Edit and RichEdit fields. Chromium filters ASCII characters while Ctrl is down. In those windows EasySTT sends Unicode with a paired right Alt press and release in the same `SendInput` batch, keeping the shortcut held. The browser check includes spaces, Latin letters, Cyrillic, punctuation, digits and an emoji. It checks the original modifier state and clipboard sequence as well as the text. If an editor or keyboard utility intercepts these events, test with toggle mode.

For manual acceptance, grant microphone permission, select a device and test the shortcut in a plain editor. On macOS check both Accessibility permission states and the menu bar. On Linux check X11, the Wayland shortcut portal or `easystt --toggle`, the tray and the copy-only path. Then test cancellation, focus changes, lock/unlock of the keyring, login startup, and offline restart. Keep real microphone and desktop tests separate from CI.

### Prepare a local release folder

On Windows, with PowerShell 7 and GitHub CLI, check out the commit used for a successful all-platform run. Build the Windows EXE using `./tools/release.ps1 -Versioned -WithSpeech` once the test fixtures are ready. Download the corresponding artifacts into a new directory and stage the packages for review.

```powershell
gh run download <run-id> --name Linux-x86_64 --dir target/artifacts/Linux-x86_64
gh run download <run-id> --name macOS-universal --dir target/artifacts/macOS-universal
./tools/collect-release.ps1 -Artifacts target/artifacts
```

The script checks each package against the digest from its build, copies the licenses and writes `SHA256SUMS.txt` under `dist/v<version>`. Verify provenance and smoke-test before publishing. These commands do not upload any files.

## Checks without a live microphone

Run any of the following from the root of the checkout. The release script runs formatting, Clippy, tests and a build. It checks the PE architecture, subsystem and version, then copies the executable and creates a SHA-256 file in `dist`. It never starts the desktop application or publishes a release.

```powershell
cargo fmt --package easystt -- --check
cargo clippy --locked --all-targets --release -- -D warnings
cargo test --locked --all-targets --release
pwsh -File tools/release.ps1
```

The desktop harness replaces hotkey, window, audio input, clipboard and text delivery calls with test doubles. Tests use synthetic data for Windows DPAPI. The production recognizer is exercised when fixtures are available. For the extended check, use PowerShell 7 and an FFmpeg executable on the development PATH.

```powershell
./tools/test-models.ps1
./tools/test-models.ps1 -Names 'pl-cs-sk.tzf.gz'
./tools/test-speech.ps1 -Extended
cargo run --locked --release --example recognize -- --extended
cargo run --locked --release --example recognize -- --extended --live
./tools/release.ps1 -WithSpeech
```

These commands fetch pinned [TinyASR files](assets/models.json) and short [Piper samples](https://github.com/rhasspy/piper-samples/tree/6138836197062b09f64997d5d06f30211cad0def) into `target\checks`. The audio check exercises Ukrainian, English, Russian and Polish in automatic and manual modes, then checks silence. The Rust suite includes a wizard-to-output test with the Ukrainian fixture. To exercise the app’s actual WinHTTP downloader in a separate cache, run `cargo run --locked --example download`. With the Cargo dependencies and fixtures already cached, `./tools/release.ps1 -Offline -WithSpeech` runs offline.

## Manual Windows acceptance checks

The Windows CI fixture also exercises two simultaneous bindings, synthetic mouse button edges and a throwaway debug profile. It sends individual notification-area callbacks to the app and checks that each one restores the window without a second event. The opt-in low-level mouse callback runs on its own thread only when a consuming button binding is active. It forwards motion, wheel and unmatched clicks and does not store coordinates. Ordinary keyboard bindings use RegisterHotKey. A timer checks only the configured key for modifier-only, F12 and long-click bindings.

Use a non-sensitive text document and synthetic phrases. Please exclude audio, personal transcripts, model binaries, profile files and private paths from bug reports.

- Start with a new profile, change interface language, choose the default trio, cancel a download, retry, then try a spoken phrase in the wizard. Verify that only the wizard displays the trial transcript.
- Finish setup and close the window. Confirm that tray actions, pause, reopen, second launch and quit work. Disconnect the network and try a second dictation.
- In a text editor, use a known clipboard marker. Check hold, toggle, cancellation with Esc, a conflicting shortcut and switching to a new shortcut. Confirm that typing leaves the marker intact. Test both optional clipboard modes.
- Turn on **Recording & text → Type as I speak**. Check that the field grows several times before release and only the remaining words arrive at the end. Repeat with toggle, cancel, and copy-only. Check that Esc leaves the existing text in place and does not add a history row.
- Switch to a second application while recording. Check that the first window stays in the background, typing stops immediately, the new window gets no text, and recovery is available in EasySTT.
- Try both a system microphone and a named device. Check the no-permission and unplugged-device states. Test all three indicators, disabled motion, two displays and a non-default DPI.
- Enable history temporarily with synthetic text. Verify selection, copying, removal, persistence after restart and deletion when disabled. Check that disabling startup removes the current user’s startup entry.

## Layout and website

```powershell
cargo run --locked --release --example screens -- --all
cargo run --locked --example social
./tools/motion.ps1
```

`screens` writes previews of the native renderer to `target\checks\ui` for all nine pages, two themes and three locales. `social` writes the link preview. The motion script uses the Rust renderer and FFmpeg to produce the animated comparison. The icon generator is `cargo run --locked --example icon`. Generated artwork is documented in [design/PROMPTS.md](design/PROMPTS.md).

GitHub Pages serves [docs](docs) directly from `main`. Its demo plays a scripted example locally. The site has no microphone permission request, CDN, backend or build step. For optional browser checks use a local Playwright installation with Chromium, or set `EASYSTT_BROWSER` to a compatible executable. Run `node tools/site-check.cjs`. The script starts a headless temporary browser, serves the local files by intercepting requests and blocks outside origins.

## Code map

| Path | Responsibility |
| --- | --- |
| [src/desktop](src/desktop) | Desktop event loop, tray, recording indicator, command handling, worker lifetimes and focus guards |
| [src/speech/live.rs](src/speech/live.rs) | Language choice, incremental TinyASR session, stable word boundaries and append-only updates |
| [native](native) and [src/portable.rs](src/portable.rs) | GTK/X11, Wayland portal, AppKit, Carbon, keyring, optional startup and encrypted history |
| [src/ui](src/ui) | Setup, language search, settings, translations and hit regions |
| [src/record.rs](src/record.rs) | WASAPI, ALSA and Core Audio capture through CPAL, mono conversion and bounded resampling to 16 kHz |
| [src/speech.rs](src/speech.rs) | TinyLID candidate selection, model cache, TinyASR transcription and paragraph breaks |
| [src/win.rs](src/win.rs) | Hotkeys, Unicode text input, clipboard, optional startup and DPAPI |
| [src/catalog.rs](src/catalog.rs) and [src/download.rs](src/download.rs) | Pinned files, WinHTTP, libcurl, checksums and atomic installation |

## Updating dependencies

The Rust sources in [vendor/tinyasr](vendor/tinyasr) are copied unchanged from [39021c5](https://github.com/dkaraush/tinyasr/tree/39021c5372df3d311c9968583c60331e03ab097b). The model manifest pins [7a22af6](https://huggingface.co/TelegramMessenger/TinyASR/tree/7a22af6ecb5b28aab96afb92be6b528b079a4d7d). [tools/upstream.ps1](tools/upstream.ps1) verifies upstream Git blob IDs and regenerates catalog metadata. Review the diff, changed language codes and license notices before updating pins. Use `./tools/notices.ps1` after changing Cargo dependencies. Keep TinyASR source formatting intact by formatting only the `easystt` package.

All contributions to EasySTT are under [GPL-3.0-or-later](LICENSE).
