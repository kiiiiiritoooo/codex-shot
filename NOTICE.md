# Codex Shot · Attribution and licensing

**Codex Shot 基于 [Snow Shot](https://github.com/mg-chao/snow-shot) 二次开发。**
感谢原作者 mg-chao 及所有上游贡献者。此版本由 Codex Shot 项目独立维护。

Codex Shot is an independent modification of **Snow Shot 1.9.3** by
mg-chao and the Snow Shot contributors. The base is
[`v1.9.3_snow-shot`](https://github.com/mg-chao/snow-shot/tree/v1.9.3_snow-shot),
commit [`d2d7e97ce0dca1d21bf21aa5f2d6275edefd12e5`](https://github.com/mg-chao/snow-shot/commit/d2d7e97ce0dca1d21bf21aa5f2d6275edefd12e5).

**Modifications by the Codex Shot project, 22–23 December 2026, version 2.0.3.**
The fork adds a macOS selection composer, local Codex and Antigravity integrations,
optional project and conversation routing, source-app context, a separate app
identity and macOS signing tools. It changes settings, packaging, translations
and resource management. See the [change log](CHANGELOG.md) and
[source comparison](https://github.com/kiiiiiritoooo/codex-shot/compare/d2d7e97ce0dca1d21bf21aa5f2d6275edefd12e5...v2.0.3).

**Windows preview by the Codex Shot project, 23–24 December 2026, version 2.1.0-beta.2.**
The new [Windows application](https://github.com/kiiiiiritoooo/codex-shot/tree/v2.1.0-beta.2/windows)
uses Rust and native Windows APIs for selection, annotation, local export and
desktop delivery. Scrolling capture reuses Snow Shot's Rust stitching library.
The Windows implementation is licensed under GPL-3.0-or-later. The portable
package includes its own THIRD_PARTY_NOTICES.md and license texts. The original
Qt application, its resources and the upstream libraries retain their respective
notices. The [corresponding source](https://github.com/kiiiiiritoooo/codex-shot/releases/download/v2.1.0-beta.2/Codex-Shot-2.1.0-beta.2-source.zip)
includes the build and packaging scripts.

The modified application and the fork's original integration code are distributed
under the [GNU General Public License, version 3 or any later version](LICENSE)
(SPDX `GPL-3.0-or-later`), **without warranty**. See the
[application notice](snow_shot/COPYRIGHT), [third-party notices](snow_shot/THIRD_PARTY_NOTICES.md)
and [license inventory](licenses/README.md). Codex, Antigravity and optional
third-party services remain separate products. Product names identify compatible
tools. This fork is independent of the Snow Shot, OpenAI and Google teams.

## Snow Apps Licensing

Copyright (C) 2025-2026 mg-chao

Snow Apps is a multi-license repository. Each component is licensed according
to the following table. A component license applies to the original files in
that directory tree unless a file or nested directory states otherwise.

| Scope | License |
| --- | --- |
| `snow_shot/` | GPL-3.0-or-later |
| `snow_shot/rust/snow-shot-updater/` | GPL-3.0-only |
| `snow_shot/rust/snow-shot-updater/crates/snow-diagnostics/` | GPL-3.0-or-later |
| `snow_image/` | GPL-3.0-or-later |
| `snow_memory/` | Apache-2.0 |
| `ant_design_qt/` | Apache-2.0 |
| `snow-crates/` | GPL-3.0-or-later |
| `snow-draw-engine/` | Apache-2.0 |
| `snow_draw_qt/` | Apache-2.0 |
| `snow_rust_ffi/` | GPL-3.0-or-later |
| `snow-crates/crates/simd-paddle-ocr-rs/` | Apache-2.0 |

Original repository-level orchestration files, including the root build files,
`.github/`, `docs/`, `scripts/`, and shared `cmake/` modules, are licensed under
GPL-3.0-or-later unless otherwise stated.

The complete GPLv3 terms are available in `snow_shot/LICENSE`. The complete
Apache-2.0 terms are available in `ant_design_qt/LICENSE` and the other
Apache-licensed component directories. Operative license and copyright
notices are kept in each component's `COPYRIGHT` file so the standard license
texts remain unchanged.

Vendored, synchronized, generated, or patched third-party material retains its
upstream copyright and license. In particular, files under
`cmake/vcpkg-overlay-ports/` follow their upstream projects and vcpkg metadata,
canonical texts under `licenses/` retain the terms they contain, and the
synchronized Ant Design icons are covered by the notice in
`ant_design_qt/THIRD_PARTY_NOTICES.md`. Nothing in this file overrides a
third-party notice or license.

Build outputs, downloaded dependencies, and generated artifacts are not
relicensed by this repository-level declaration.

The [Code of Conduct](CODE_OF_CONDUCT.md) is adapted from the Contributor
Covenant, version 2.0, under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
The reporting instructions are specific to Codex Shot.

SPDX-License-Identifier: GPL-3.0-or-later
