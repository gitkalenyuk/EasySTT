# EasySTT

[Українська](README.md) · **English** · [Русский](README.ru.md)

Local voice typing for Windows, macOS and Linux. Click a text field, hold **Ctrl + Shift + Space**, speak, then release the keys. EasySTT transcribes the recording on your computer and types the result.

**Download**　[Windows](https://github.com/gitkalenyuk/EasySTT/releases/latest/download/EasySTT.exe) · [macOS](https://github.com/gitkalenyuk/EasySTT/releases/latest/download/EasySTT-macOS-universal.dmg) · [Linux DEB](https://github.com/gitkalenyuk/EasySTT/releases/latest/download/EasySTT-linux-amd64.deb) · [Linux tar.gz](https://github.com/gitkalenyuk/EasySTT/releases/latest/download/EasySTT-linux-x86_64.tar.gz)

[Website and demo](https://gitkalenyuk.github.io/EasySTT/?lang=en) · [SHA-256](https://github.com/gitkalenyuk/EasySTT/releases/latest/download/SHA256SUMS.txt) · [Report an issue](https://github.com/gitkalenyuk/EasySTT/issues)

![EasySTT home screen](docs/assets/en-Home.png)

## Installation

| System | Package and setup |
| --- | --- |
| Windows 10 and 11 x64 | Save `EasySTT.exe` in a permanent folder and open it as a regular user. |
| macOS 12+, Apple Silicon and Intel | Open the DMG, drag EasySTT into Applications and launch it there. Allow microphone access. For direct typing, grant Accessibility access in Privacy & Security. |
| Linux x86-64, Ubuntu 22.04+ | Run `sudo apt install ./EasySTT-linux-amd64.deb` in your download folder. Launch EasySTT from the applications menu. The tar.gz archive for compatible distributions has the same [system dependencies](tools/package-linux.sh). |

The Windows executable is unsigned. The Mac app has an ad-hoc signature, without Developer ID or notarization. macOS may block it. Verify the source and [SHA-256](https://github.com/gitkalenyuk/EasySTT/releases/latest/download/SHA256SUMS.txt) and see [Apple’s guidance](https://support.apple.com/en-us/102445).

X11 has the broadest Linux support. On Wayland, shortcut registration depends on the Global Shortcuts portal. If it is unavailable, assign a system shortcut to `easystt --toggle` to start and stop dictation. Direct typing on Wayland requires an editor with AT-SPI support. Choose **Copy only** for other editors.

## First run

1. Open EasySTT. Dictation works without an account, Python, a browser or a separate server.
2. Select Ukrainian, English or Russian for the interface. Pick a dictation language separately, or choose languages for automatic detection. Detection applies to the whole recording. Pick a language manually for short phrases or similar languages.
3. Download the selected models. The default Ukrainian, English and Russian setup needs 39.9 MB including detection and paragraph support. The app checks each file against a pinned SHA-256 digest. Dictation then works offline.
4. Choose a microphone and shortcut. The trial phrase stays inside EasySTT. Finish setup. On Linux desktops without a system tray, minimize the window to keep the app running.
5. Click a text field, hold the shortcut, wait for the recording indicator, speak and release. **Esc** cancels. A recording can last up to five minutes.

## Type as I speak

Open **Recording & text**, select **Type text** or **Type and copy**, and turn on **Type as I speak**. Focus a text field and hold the shortcut while speaking. In toggle mode, press once to start and again to finish.

Text arrives in short groups as the model confirms words. Automatic language selection can take a few seconds. Pick a language manually for a faster start. EasySTT only appends new words. **Esc** stops dictation and leaves the words already typed. Optional history and clipboard copies receive the whole transcript once at the end. **Copy only** waits until you finish.

Leave this switch off (the default) for full-phrase revisions and automatic paragraph breaks. If your editor ignores input while keys are held, try **Toggle**. On X11, fields without AT-SPI support receive text after key release. [Compare both modes in the demo](https://gitkalenyuk.github.io/EasySTT/#demo).

## Keyboard and mouse on Windows

Click the tray icon once. Open **Recording & text → Second shortcut → Assign**, then press a mouse button over the EasySTT window or choose another keyboard shortcut. Both bindings work at the same time. Click × to remove the second one. Esc cancels assignment.

Middle click and Mouse 4/5 take the place of their usual action while assigned. Pause dictation to restore it. Unmodified left and right buttons keep normal clicks and trigger on a 0.45 second hold outside EasySTT. A modifier used on its own triggers after 0.3 seconds. Assigning a single letter can replace its normal function in all apps. Some system shortcuts are reserved. If your mouse has extra vendor buttons, map them to unused keys such as F13–F24 in its driver.

## Everyday use

- Open the tray or macOS menu bar item to access settings, pause, change language or quit. Launching the application again opens the running instance.
- Choose hold or toggle mode. Direct typing leaves the clipboard unchanged. You can also enable copy after typing or use copy only. Check microphone permissions if speech capture fails.
- Choose Pulse, Ribbon or Orbit. The indicator initially appears at the bottom center of the active monitor. You can move it, reduce motion or hide it.
- Switch between light, dark and system themes. Enable launch at login, faster decoding or paragraph breaks in Settings. Use the language page to install, verify and remove unused packs.

![Recording indicator styles](design/indicators.gif)

## Privacy and compatibility

EasySTT processes audio in memory. It does not write recordings to disk or send speech or transcripts to a server. Downloading model files connects to Hugging Face. There is no telemetry. Text history is disabled by default. When enabled, the last 50 entries are protected by Windows DPAPI or encrypted with a key stored in macOS Keychain or Linux Secret Service. Disabling history with confirmation deletes saved entries. Your clipboard history and sync settings apply to any text you choose to copy.

If EasySTT detects a focus change it stops typing. Open the window to recover the result before closing it, changing sections or starting another recording. EasySTT cannot distinguish every field in a browser tab or verify that an app accepted its input. Some apps, including [elevated windows](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-sendinput), may require **Copy only**. Avoid password fields and command prompts. Always review the resulting text.

Settings, models and optional history are stored in `%LOCALAPPDATA%\EasySTT` (Windows), `~/Library/Application Support/EasySTT` (macOS), or `$XDG_DATA_HOME/easystt` (Linux, usually `~/.local/share/easystt`). Quit before updating. To uninstall and erase your data, disable launch at login, quit and remove the app and data folder.

## Source and license

[Building, testing and contributing](CONTRIBUTING.md) · [Artwork](design/PROMPTS.md)

EasySTT is an independent project powered by [Telegram Messenger’s TinyASR](https://huggingface.co/TelegramMessenger/TinyASR). EasySTT and the [pinned Rust library](https://github.com/dkaraush/tinyasr/tree/39021c5372df3d311c9968583c60331e03ab097b) are [GPL-3.0-or-later](LICENSE). Speech weights are downloaded separately under the [upstream terms](https://huggingface.co/TelegramMessenger/TinyASR#license). See [third-party notices](THIRD_PARTY.txt).
