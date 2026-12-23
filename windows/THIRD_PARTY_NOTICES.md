# Codex Shot for Windows · Third-party notices

Codex Shot is based on [Snow Shot 1.9.3](https://github.com/mg-chao/snow-shot/tree/v1.9.3_snow-shot) by mg-chao and contributors. The Windows application, including its Rust implementation of the screenshot editor and desktop clients, is distributed under GPL-3.0-or-later. See the [project notice](https://github.com/kiiiiiritoooo/codex-shot/blob/main/NOTICE.md).

The Windows package links the upstream Rust crates `snow-stitch-images` and `snow-memory` for scrolling capture. It uses the system-provided Windows APIs for windowing, drawing, accessibility and optical character recognition.

| Package | Purpose | License choice in package metadata |
| --- | --- | --- |
| windows, windows-sys | Win32 and Windows Runtime API bindings | MIT OR Apache-2.0 |
| base64 | Encode the PNG for Codex | MIT OR Apache-2.0 |
| serde, serde_json | Read settings and exchange desktop messages | MIT OR Apache-2.0 |
| uuid | Identify submissions and local workspaces | MIT OR Apache-2.0 |
| png, gif | Image and animated GIF encoding | MIT OR Apache-2.0 |
| quircs | Decode QR codes | MIT |
| rusqlite, libsqlite3-sys | Read local conversation metadata | MIT |

The SQLite source bundled by libsqlite3-sys carries the [SQLite public domain dedication](https://sqlite.org/copyright.html). No third-party client, account, model, system font or proprietary SDK is redistributed. Codex and Antigravity are names of third-party products. This project is independent.

The package contains `third-party/INDEX.md` and the corresponding license texts for the target-specific Cargo graph. The source includes its [lockfile](https://github.com/kiiiiiritoooo/codex-shot/blob/main/windows/Cargo.lock). Run the Windows packaging script to regenerate the notices.
