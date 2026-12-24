<div align="center">
  <img src="docs/codex-shot/app-icon.png" alt="Codex Shot icon" width="80" height="80">
  <h1>Codex Shot</h1>
  <p><strong>Mark up a screenshot, type a question and press Return to send both to Codex or Antigravity.</strong><br>
  Based on <a href="https://github.com/mg-chao/snow-shot/tree/v1.9.3_snow-shot">Snow Shot</a> · macOS 15+ (Apple silicon) · <a href="windows/README.md#english">Windows x64 preview</a> · <a href="LICENSE">GPL-3.0-or-later</a> · <a href="README.md">简体中文</a></p>
</div>

![The Codex Shot input bar under the selection sends a marked-up screenshot and a question to a new Codex chat with no project selected](docs/codex-shot/capture-general.png)

<div align="center">
  <p><a href="https://github.com/kiiiiiritoooo/codex-shot/releases/tag/v2.1.0-beta.2"><strong>Windows x64 download</strong></a> · <a href="https://github.com/kiiiiiritoooo/codex-shot/releases/tag/v2.0.3">macOS source</a> · <a href="CHANGELOG.md">Changelog</a> · <a href="CONTRIBUTING.md">Contributing</a></p>
</div>

**Codex Shot is an independent fork of [Snow Shot 1.9.3](https://github.com/mg-chao/snow-shot/tree/v1.9.3_snow-shot).** Thank you to [mg-chao](https://github.com/mg-chao) and the Snow Shot contributors. This project is unaffiliated with the Snow Shot team, OpenAI and Google.

## Try a capture

Press **⌥⌘1** on Mac or **Ctrl + Alt + 1** on Windows and drag to select a region. Mark the area you want to ask about, then type “How could I make the highlighted area clearer?” below the selection. Choose **No project** and **New chat**, then press **Return**. Open the destination app to follow the conversation and review permission requests.

- Choose a project if you want the AI to work in a specific folder.
- Start a new conversation or search available conversations for the selected project. Switching projects clears the previous conversation and preserves the image and draft.
- Check the source app above the prompt. Change it, hide it for this capture, or turn off automatic attribution in settings.
- For a local capture, copy, save or pin the image directly. There is no Codex Shot account. You can use the local tools without either AI client.

<details>
<summary><strong>See the selection controls</strong></summary>

| Change the destination | Check or hide the source |
| --- | --- |
| ![Switch between Codex and Antigravity](docs/codex-shot/capture-tools.png) | ![Select an app or hide attribution](docs/codex-shot/capture-sources.png) |
| **Start a chat in a project** | **Choose an existing conversation** |
| ![Start a Codex chat in the selected project](docs/codex-shot/capture.png) | ![Search conversations](docs/codex-shot/capture-chats.png) |

[Existing conversation selected](docs/codex-shot/capture-existing.png) · [Actual exported selection](docs/codex-shot/selection.png)

The screenshots show the native app in Simplified Chinese. Offscreen tests use generated artwork and fictional project, app and conversation data.

</details>

## Windows x64 preview

[Download 2.1.0-beta.2](https://github.com/kiiiiiritoooo/codex-shot/releases/tag/v2.1.0-beta.2) · [Usage and limitations](windows/README.md#english) · [Rust sources](windows/src/)

The unsigned portable ZIP targets Windows 10 22H2 and Windows 11 x64. Verify the file ending in **windows-x64.zip** against SHA256SUMS, extract it and run **Codex Shot.exe**.

- **Language** defaults to Simplified Chinese. Open settings, find **界面语言 / Language** and choose **English**. The interface switches immediately and remembers your choice.
- **Capture** regions, windows or displays. Annotate, pin, save PNGs, stitch scrolling areas, recognize text and QR codes or record silent GIFs. This native Rust app reuses Snow Shot’s stitching library.
- **Route** each capture to a new or existing chat, with or without a project. Codex requires a compatible desktop app and CLI. Antigravity uses Windows UI Automation and the clipboard. Use one visible English-language window. Local queues were tested with the official Windows Codex CLI. Live account delivery still needs verification.
- **Platform differences** include the macOS video and audio recorder, online translation and history manager, which are outside this Windows preview.

![Windows selection with an arrow, source, destination, project and conversation controls](docs/codex-shot/windows-capture.png)

<details>
<summary>Windows settings and app detection</summary>

![Default client, hotkey, language, source and local copy settings](docs/codex-shot/windows-settings.png)

</details>

The Windows renderer produced these two previews with synthetic content and sample applications.

## macOS features

| Area | Capabilities |
| --- | --- |
| Capture | Regions, windows, displays, delayed captures, adjustable selections and scrolling screenshots |
| Annotation | Arrows, shapes, drawing, text, numbered steps, highlighting, blur, undo and redo |
| Pins and history | Float references over other windows, manage pins and revisit recent captures |
| Recognition | Local OCR, QR codes, image stitching and splitting. Optional online providers require separate configuration |
| Recording | Screen capture with optional system audio, microphone, keyboard and pointer effects. Export video or animated images |
| AI delivery | Discover local clients, set a default, switch per capture, choose a project or no project, start a conversation or continue one |
| Preferences | Global shortcuts, toolbar and export settings, Simplified Chinese, Traditional Chinese, English and Russian |
| Resources | Load the toolbar and OCR worker on demand and release unused windows and screen buffers after inactivity |

Snow Shot provides the capture, annotation, pinning, recognition and recording foundations. This fork adds the composer, destination and conversation selection, source context and an independent macOS app identity. See the [modification notice](NOTICE.md).

## Build on macOS

Version 2.0.3 is a **source release** for Apple silicon Macs running macOS 15 or later. The main app is written in C++ and Qt, with Rust components and Objective-C++ for macOS integration. The Windows preview has a separate Rust build.

Prepare a macOS 15+ SDK, Xcode with the Metal tools, Rust 1.97.1 via rustup, Python 3.12, CMake 4.2+, Ninja, pkg-config and Git. The first build downloads dependencies and builds static Qt 6.12.0. The [upstream toolchain guide](docs-macos-build.md#prerequisites) covers the platform prerequisites.

```sh
git clone https://github.com/kiiiiiritoooo/codex-shot.git
cd codex-shot
git submodule update --init --recursive -- snow-crates/crates/simd-paddle-ocr-rs snow-draw-engine snow_draw_qt
bash scripts/build-codex-shot.sh --capture-test
```

Alternatively, [download the complete source bundle](https://github.com/kiiiiiritoooo/codex-shot/releases/download/v2.0.3/Codex-Shot-2.0.3-source.zip) and run the last command inside the extracted directory. The bundle includes all three required submodules. GitHub's automatic source archives omit their contents.

The capture test uses a temporary profile, generated images and simulated delivery. For a local app build, initialize the signing identity once on a new build machine.

```sh
python3.12 scripts/codex_shot_signing.py initialize
bash scripts/build-codex-shot.sh
```

The initializer creates a local signing identity in your login keychain and pins its public certificate. Keep this identity for updates. The build prints its output directory. Unzip `Codex Shot.zip`, move the app to Applications and open it. A local self-signature does not provide Apple notarization. Never share your signing key.

If you have only Command Line Tools, set `CODEX_SHOT_OCR_BINARY` to the signed arm64 OCR worker from the upstream 1.9.3 build. The build checks its signature and pinned digest. Use a full Xcode and Metal toolchain to build the worker from source. For packaging details, see the [Chinese build guide](CODEX-SHOT.md#构建应用).

## Set up delivery on macOS

<img src="docs/codex-shot/settings.png" alt="Default AI client, app detection and source attribution preferences" width="740">

Sign into the desired desktop client. Choose a default under **Send to AI**. With both tools installed you can change the destination in the composer for one capture. **Return** sends, **Shift + Return** inserts a line break, and **Esc** goes back or cancels. Confirming a Chinese input method candidate does not send.

| Permission | When it is used |
| --- | --- |
| Screen & System Audio Recording | Capture or record the screen |
| Accessibility | Operate the Antigravity desktop interface |
| Input Monitoring | Global mouse gestures or input overlays during recording |
| Microphone | Include microphone audio in recordings |

**Check the image and destination before sending.** The payload contains the annotated PNG (up to 20 MiB), your text and, optionally, the source application's name and bundle identifier. Source attribution does not attach window titles, messages or files. Anything visible in the image remains visible to the recipient. The destination needs its own permissions to access files or other apps.

- **Codex** uses a local project index with an app-server fallback, checks the selected conversation and queues the submission through the local CLI. This path leaves the clipboard untouched. Compatible CLI and desktop versions are required.
- **Antigravity** uses macOS Accessibility and the app's Paste command. It temporarily uses the pasteboard and attempts to restore it unless another copy intervenes. Tested against the English UI of 2.41.0. Keep one main window open, with the editor visible and no pending draft. UI changes or an unavailable conversation can block delivery.
- **Network** access for model execution belongs to the target client. Either client may send content to an online service and consume quota. No API key in Codex Shot or MCP setup is required for these integrations. If confirmation is missing, check the conversation before retrying.

An optional [Antigravity launcher](scripts/antigravity-launcher/) reads the Clash Verge mixed port and passes proxy settings to that app and its children. With Antigravity and Clash Verge installed, run `bash scripts/antigravity-launcher/install.sh`. It creates an app in `~/Applications` and a Desktop shortcut. Local addresses bypass the proxy. Add extra domains one per line to `~/Library/Application Support/CodexShot/Antigravity/bypass-domains.txt` if needed. Keep this file private.

## Participate

[Report a bug or suggest a feature](https://github.com/kiiiiiritoooo/codex-shot/issues/new/choose) · [Contributing](CONTRIBUTING.md) · [Code of Conduct](CODE_OF_CONDUCT.md) · [Private security reports](SECURITY.md)

[Integration sources](snow_shot/src/codex/) · [Native capture test](snow_shot/tests/codex_capture_workflow_tests.cpp) · [Routing and interaction tests](snow_shot/tests/codex_shot_tests.cpp)

## License and credits

The Codex Shot project modified Snow Shot 1.9.3 on **22–23 December 2026**. The application and integration code are available under [GNU GPL version 3 or later](LICENSE), without warranty. Component and third-party licenses still apply. See [NOTICE](NOTICE.md), [original copyright](snow_shot/COPYRIGHT) and [third-party notices](snow_shot/THIRD_PARTY_NOTICES.md).
