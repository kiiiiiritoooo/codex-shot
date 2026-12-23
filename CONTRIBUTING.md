# 参与 Codex Shot / Contributing

欢迎用中文或英文提交问题、修复、测试和文档。请先阅读[行为准则](CODE_OF_CONDUCT.md)和[上游与许可说明](NOTICE.md)。本仓库维护基于 Snow Shot 的 macOS 版和使用 Rust 的 Windows 版，AI 输入框、来源与会话问题请在这里反馈。

## 中文

1. 先搜索 [Issues](https://github.com/kiiiiiritoooo/codex-shot/issues)。报告问题时写明应用和操作系统版本、处理器架构、目标工具及版本、复现步骤、预期和实际行为。涉及安全或隐私泄露，请用[私密报告渠道](SECURITY.md)。
2. 对较大的交互、权限或协议变动，建议先描述使用场景和预期行为。小修复可以直接提 PR。请用示例项目和合成图复现，删除个人路径、真实消息、凭据和会话标识。
3. 按 [macOS 指南](CODEX-SHOT.md#构建应用)或 [Windows 指南](windows/README.md)准备工具链。从你自己的 Fork 创建分支，每个 PR 聚焦一个问题。请说明改动动机、范围、测试结果及尚未验证的环境。提交标题可用 `fix(composer): keep the draft when switching projects` 这样的格式。
4. 遵循 [AGENTS.md](AGENTS.md) 的代码与测试规范。行为变化配套可离屏运行的确定性测试。只运行与改动相关的目标，日常测试使用模拟接收端，不要触发真实 AI 会话、网络代理变更或桌面采集。
5. 新的界面文案以英文编写。Qt 端使用翻译接口和 `snow_shot_update_translations`，Windows 端同步更新 `windows/i18n/messages.tsv` 的四种语言。保留占位符。不同组件遵守其原有许可和版权声明，新增依赖同步更新第三方声明。

## English

We welcome issues, fixes, tests and documentation in English or Chinese. Read the [Code of Conduct](CODE_OF_CONDUCT.md), [licensing notice](NOTICE.md) and [repository guidelines](AGENTS.md).

- Search [existing issues](https://github.com/kiiiiiritoooo/codex-shot/issues) before filing a report. Include the app, OS, CPU architecture and client versions, reproduction steps, expected result and observed behavior. Report security issues [privately](SECURITY.md).
- Describe the use case before large UI, permission or protocol changes. Small fixes can go directly to a pull request. Use generated images and sample projects. Remove local paths, messages, credentials and conversation IDs from examples.
- Follow the [macOS](README.en.md#build-on-macos) or [Windows](windows/README.md#english) build instructions, branch from your fork and keep each pull request focused. Explain impact, checks performed and gaps in coverage.
- Add deterministic, offscreen tests for behavior changes. Use mock destinations. Keep real AI submissions, desktop capture and proxy changes out of routine tests. Run only checks related to the change.
- Use English source strings. For Qt, run `snow_shot_update_translations` and complete all four catalogs. For Windows, update `windows/i18n/messages.tsv`. Preserve component licenses and update third-party notices for new dependencies.

## 定向检查 / Focused checks

| 改动 / Change | 命令 / Command |
| --- | --- |
| Windows Rust | `cargo test --locked --manifest-path windows/Cargo.toml --package codex-shot-windows -- --test-threads=1` |
| macOS 选区、标注、输入栏 / Capture and composer | `bash scripts/build-codex-shot.sh --capture-test` |
| 已构建的路由测试 / Existing routing test binary | `QT_QPA_PLATFORM=offscreen ctest --test-dir "$HOME/.cache/codex-shot/src/build/snow-shot-macos-arm64-fast" -R '^snow-shot-codex-tests$' --no-tests=error --output-on-failure` |
| 构建签名脚本 / Build identity simulation | `python3.12 scripts/test-codex-shot-build.py BuildIdentity` |
| 独立启动器 / Launcher | `zsh -f scripts/antigravity-launcher/test.zsh` |
| 文档 / Documentation | `git diff --check`，检查相对链接与图片 / check relative links and images |

请勿提交本地签名身份、构建缓存或测试中的真实截图。Keep signing identities, build caches and personal screenshots out of commits.
