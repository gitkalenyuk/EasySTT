# Working on EasySTT

The Windows app is written in Rust. End users need one executable and their selected models. Compilers, PowerShell, FFmpeg and the website test tools are development tools only.

## Build on Windows x64

Use the stable `x86_64-pc-windows-msvc` toolchain with rustfmt and Clippy, Visual Studio Build Tools with the C++ workload and a Windows SDK that includes `rc.exe`. Run commands in the repository root. The build was tested with Rust 1.100.0. Cargo reads the static CRT setting in [`.cargo/config.toml`](.cargo/config.toml).

```powershell
cargo build --locked --release --bin EasySTT
```

The result is `target\release\EasySTT.exe`. The build does not download speech models. A debug executable uses `target\checks\desktop-profile` for its settings and models. Release builds use `%LOCALAPPDATA%\EasySTT`. Both use the same singleton and Windows hotkey namespace. Close the other build before interactive testing. For distribution, use the release script below so embedded diagnostic paths do not include your username or source directory.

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
./tools/release.ps1 -WithSpeech
```

These commands fetch pinned [TinyASR files](assets/models.json) and short [Piper samples](https://github.com/rhasspy/piper-samples/tree/6138836197062b09f64997d5d06f30211cad0def) into `target\checks`. The audio check exercises Ukrainian, English, Russian and Polish in automatic and manual modes, then checks silence. The Rust suite includes a wizard-to-output test with the Ukrainian fixture. To exercise the app’s actual WinHTTP downloader in a separate cache, run `cargo run --locked --example download`. With the Cargo dependencies and fixtures already cached, `./tools/release.ps1 -Offline -WithSpeech` runs offline.

## Manual Windows acceptance checks

Use a non-sensitive text document and synthetic phrases. Please exclude audio, personal transcripts, model binaries, profile files and private paths from bug reports.

- Start with a new profile, change interface language, choose the default trio, cancel a download, retry, then try a spoken phrase in the wizard. Verify that only the wizard displays the trial transcript.
- Finish setup and close the window. Confirm that tray actions, pause, reopen, second launch and quit work. Disconnect the network and try a second dictation.
- In a text editor, use a known clipboard marker. Check hold, toggle, cancellation with Esc, a conflicting shortcut and switching to a new shortcut. Confirm that typing leaves the marker intact. Test both optional clipboard modes.
- Switch to a second application while recording. Check that the first window stays in the background, neither app receives the transcript, and recovery is available in EasySTT.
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
| [src/desktop](src/desktop) | Win32 event loop, tray, layered indicator, command handling, worker lifetimes and focus guards |
| [src/ui](src/ui) | Setup, language search, settings, translations and hit regions |
| [src/record.rs](src/record.rs) | WASAPI capture through CPAL, mono conversion and bounded resampling to 16 kHz |
| [src/speech.rs](src/speech.rs) | TinyLID candidate selection, model cache, TinyASR transcription and paragraph breaks |
| [src/win.rs](src/win.rs) | Hotkeys, Unicode text input, clipboard, optional startup and DPAPI |
| [src/catalog.rs](src/catalog.rs) and [src/download.rs](src/download.rs) | Pinned files, WinHTTP, checksums and atomic installation |

## Updating dependencies

The Rust sources in [vendor/tinyasr](vendor/tinyasr) are copied unchanged from [39021c5](https://github.com/dkaraush/tinyasr/tree/39021c5372df3d311c9968583c60331e03ab097b). The model manifest pins [7a22af6](https://huggingface.co/TelegramMessenger/TinyASR/tree/7a22af6ecb5b28aab96afb92be6b528b079a4d7d). [tools/upstream.ps1](tools/upstream.ps1) verifies upstream Git blob IDs and regenerates catalog metadata. Review the diff, changed language codes and license notices before updating pins. Use `./tools/notices.ps1` after changing Cargo dependencies. Keep TinyASR source formatting intact by formatting only the `easystt` package.

All contributions to EasySTT are under [GPL-3.0-or-later](LICENSE).
