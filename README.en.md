# EasySTT

[Українська](README.md) · **English** · [Русский](README.ru.md)

Local voice typing for Windows 10 and 11 x64. Click a text field, hold **Ctrl + Shift + Space**, speak, then release the keys. EasySTT transcribes the recording on your computer and types the result.

[**Download EasySTT.exe**](https://github.com/gitkalenyuk/EasySTT/releases/latest/download/EasySTT.exe) · [Website and demo](https://gitkalenyuk.github.io/EasySTT/?lang=en) · [Releases](https://github.com/gitkalenyuk/EasySTT/releases) · [Report an issue](https://github.com/gitkalenyuk/EasySTT/issues)

![EasySTT home screen](docs/assets/en-Home.png)

## First run

1. Save the EXE in a permanent folder and open it as a regular user. No installer, external runtime or account is required.
2. Select Ukrainian, English or Russian for the interface. Pick a dictation language separately, or choose languages for automatic detection. Detection applies to the whole recording. Pick a language manually for short phrases or similar languages.
3. Download the selected models. The default Ukrainian, English and Russian setup needs 39.9 MB including detection and paragraph support. The app checks each file against a pinned SHA-256 digest. Dictation then works offline.
4. Choose a microphone and shortcut. The trial phrase stays inside EasySTT. Finish setup and close the window to keep the app in the system tray.
5. Click a text field, hold the shortcut, wait for the recording indicator, speak and release. **Esc** cancels. A recording can last up to five minutes.

This Windows test release is unsigned. Compare the published [SHA-256](https://github.com/gitkalenyuk/EasySTT/releases/latest/download/EasySTT.exe.sha256) with `Get-FileHash .\EasySTT.exe -Algorithm SHA256` in PowerShell. macOS and Linux builds are not available yet.

## Everyday use

- Click the tray icon to open EasySTT. Right-click to pause, change language or quit. Launching the EXE a second time opens the running instance.
- Choose hold or toggle mode. Direct typing leaves the clipboard unchanged. You can also enable copy after typing or use copy only. Check Windows microphone permissions if speech capture fails.
- Choose Pulse, Ribbon or Orbit. The indicator initially appears at the bottom center of the active monitor. You can move it, reduce motion or hide it.
- Switch between light, dark and system themes. Enable Windows startup, faster decoding or paragraph breaks in Settings. Use the language page to install, verify and remove unused packs.

![Recording indicator styles](design/indicators.gif)

## Privacy and compatibility

EasySTT processes audio in memory. It does not write recordings to disk or send speech or transcripts to a server. Downloading model files connects to Hugging Face. There is no telemetry. Text history is disabled by default. When enabled, Windows DPAPI protects the last 50 entries for your Windows account. Turning history off with confirmation deletes the saved entries. Windows clipboard history and sync settings apply to any text you choose to copy.

If EasySTT detects a focus change it stops typing. Open the window to recover the result before closing it, changing sections or starting another recording. EasySTT cannot distinguish every field in a browser tab or verify that an app accepted its input. Some apps, including [elevated windows](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-sendinput), may require **Copy only**. Avoid password fields and command prompts. Always review the resulting text.

Settings, model files and optional history are stored in `%LOCALAPPDATA%\EasySTT`. To update, quit from the tray and replace the EXE. To uninstall, disable startup, quit and remove the EXE and data folder.

## Source and license

[Building, testing and contributing](CONTRIBUTING.md) · [Artwork](design/PROMPTS.md)

EasySTT is an independent project powered by [Telegram Messenger’s TinyASR](https://huggingface.co/TelegramMessenger/TinyASR). EasySTT and the [pinned Rust library](https://github.com/dkaraush/tinyasr/tree/39021c5372df3d311c9968583c60331e03ab097b) are [GPL-3.0-or-later](LICENSE). Speech weights are downloaded separately under the [upstream terms](https://huggingface.co/TelegramMessenger/TinyASR#license). See [third-party notices](THIRD_PARTY.txt).
