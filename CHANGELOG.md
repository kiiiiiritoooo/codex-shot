# Codex Shot · 更新记录 / Changelog

Codex Shot 基于 [Snow Shot 1.9.3](https://github.com/mg-chao/snow-shot/tree/v1.9.3_snow-shot) 二次开发。下列内容记录本分支的变化。2.0.3 为首次公开源码，先前版本为本地迭代。

Codex Shot is an independent fork of Snow Shot 1.9.3. Version 2.0.3 is the first public source release. Earlier entries describe local milestones.

## [2.1.0-beta.1](https://github.com/kiiiiiritoooo/codex-shot/releases/tag/v2.1.0-beta.1) · 2026-12-23

- 新增独立的 [Windows x64 预览版](windows/README.md)，使用 Rust 和 Win32，支持托盘、快捷截图、标注、贴图、滚动拼接、OCR、二维码和无声 GIF。
- Windows 选区输入框支持 Codex 和 Antigravity、默认工具、应用来源、无项目、新会话和续聊。用官方 Windows Codex CLI 0.180.0 在隔离环境验证四种本机排队路径。真实账号投递仍待实机验证。录音和视频导出尚未移植。
- 首页增加实际应用图标和无项目截图示例。macOS 稳定版本仍为 2.0.3。

The first Windows x64 preview adds a native Rust editor and desktop delivery for Codex and Antigravity. It ships as an unsigned portable ZIP. Tests include synthetic input, mock receivers and an offline queue check with the official Codex CLI. The stable macOS source release remains 2.0.3.

## [2.0.3](https://github.com/kiiiiiritoooo/codex-shot/releases/tag/v2.0.3) · 2026-12-23

- 按需创建工具栏和文字识别进程，空闲时释放未使用的窗口、屏幕缓存和采集线程。保留常驻 OCR 选项。
- 监听 macOS 快捷键设置变化，保留定期复核。减少拖动工具栏时的重复布局。
- 优先从本机只读索引加载 Codex 项目，必要时回退到桌面端接口。会话列表分页处理，图片发送减少复制并完整核对回执。
- 独立的 Antigravity 启动器从用户目录读取可选直连域名。提供中英文说明、社区规范及包含三个必要子模块的源码包。

The toolbar and OCR worker now start on demand. The app releases idle capture resources, watches for shortcut changes and reduces repeated work during drags. Project lookup uses a local index with a server fallback. Conversation pagination and image delivery use fewer copies. The optional Antigravity launcher accepts per-user bypass domains.

## 2.0.2 · 2026-12-23

新增「无项目」，可直接发起普通对话或继续已有会话。两款工具分别记忆上次成功使用的项目选择，切换项目后清除旧会话。

Added project-free conversations for both clients. Each client remembers its last successful project selection independently.

## 2.0.1 · 2026-12-23

增加稳定的本机构建签名和升级校验，避免保留多个可启动的同标识构建副本。系统授权能否延续取决于签名身份和 macOS 状态。

Added persistent local signing and upgrade checks. Intermediate app bundles are stored outside the normal launchable app layout.

## 2.0.0 · 2026-12-23

在 Snow Shot 的截图和标注基础上，加入独立应用界面、选区输入框、Codex 和 Antigravity 检测与切换、项目和会话选择、来源应用识别和可选发送。精简账号及上游更新入口。

Introduced the standalone macOS app, selection composer, Codex and Antigravity discovery, project and conversation pickers, and optional source-app context.

[上游版本与版权 / Upstream and licensing](NOTICE.md) · [使用指南](CODEX-SHOT.md)
