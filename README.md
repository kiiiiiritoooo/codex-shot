<div align="center">
  <img src="docs/codex-shot/app-icon.png" alt="Codex Shot 图标" width="80" height="80">
  <h1>Codex Shot</h1>
  <p><strong>框选、标注、写下需求，按回车把截图和文字一起发给 Codex 或 Antigravity。</strong><br>
  基于 <a href="https://github.com/mg-chao/snow-shot/tree/v1.9.3_snow-shot">Snow Shot</a> 二次开发 · macOS 15+（Apple 芯片） · <a href="windows/README.md">Windows x64 预览版</a> · <a href="LICENSE">GPL-3.0-or-later</a> · <a href="README.en.md">English</a></p>
</div>

![在标注工具栏下写下「帮我看看标注的地方，怎么改更清楚？」，选择 Codex、无项目和新建会话](docs/codex-shot/capture-general.png)

<div align="center">
  <p><a href="https://github.com/kiiiiiritoooo/codex-shot/releases/tag/v2.1.0-beta.2"><strong>Windows x64 便携版下载</strong></a> · <a href="CODEX-SHOT.md">macOS 使用指南</a> · <a href="https://github.com/kiiiiiritoooo/codex-shot/releases/tag/v2.0.3">macOS 源码</a> · <a href="CHANGELOG.md">更新记录</a></p>
</div>

**Codex Shot 基于 [Snow Shot 1.9.3](https://github.com/mg-chao/snow-shot/tree/v1.9.3_snow-shot) 二次开发。** 感谢原作者 [mg-chao](https://github.com/mg-chao) 和所有上游贡献者。此项目独立维护，与 Snow Shot、OpenAI 和 Google 均无官方隶属关系。

## 从一张截图开始

Mac 按 **⌥⌘1**，Windows 按 **Ctrl + Alt + 1**。框选屏幕，标出想问的地方，在选区下方输入「帮我看看标注的地方，怎么改更清楚？」。像上图一样选择「无项目」和「新建会话」，按 **回车** 即可发送。后续进度和授权请求在目标工具里查看。

- **想让 AI 修改代码**　选择对应项目，再说明要改动的地方。
- **想接着上次的任务**　搜索项目或目录，在会话列表选择已有对话。切换项目会清除旧会话选择，保留当前截图和文字。
- **想让 AI 知道截图来自哪里**　检查「来自」一栏。默认附带应用名称和标识符（Windows 为进程名），可以改选、单次隐藏，也可以在设置中关闭。
- **只想截图**　直接复制、保存或贴图。无需登录 Codex Shot，也无需安装任何 AI 客户端。

<details>
<summary><strong>查看截图操作示例</strong>　切换 AI、选择来源、项目内新建与续聊</summary>

| 本次改用另一款 AI | 确认或隐藏来源 |
| --- | --- |
| ![在 Codex 和 Antigravity 之间切换](docs/codex-shot/capture-tools.png) | ![来源菜单](docs/codex-shot/capture-sources.png) |
| **在项目内新建会话** | **搜索并选择已有会话** |
| ![选择项目后新建 Codex 会话](docs/codex-shot/capture.png) | ![会话选择器](docs/codex-shot/capture-chats.png) |

[已选会话](docs/codex-shot/capture-existing.png) · [实际导出的标注选区](docs/codex-shot/selection.png)

示例来自应用的原生离屏测试，使用合成图片、模拟来源和示例会话。发送的图片只包含导出选区和标注。

</details>

## Windows x64 预览版

[下载 2.1.0-beta.2](https://github.com/kiiiiiritoooo/codex-shot/releases/tag/v2.1.0-beta.2) · [使用、构建与限制](windows/README.md) · [Rust 源码](windows/src/)

面向 Windows 10 22H2 和 Windows 11 x64。下载文件名以 **windows-x64.zip** 结尾的便携包，核对同页 SHA256SUMS 后解压，打开 **Codex Shot.exe**。本版尚未签名。

- **语言**　首次启动默认简体中文。进入「设置 → 界面语言 / Language」选择 **English**，立即生效。升级保留原有选择。
- **截图**　Rust 原生界面，支持区域、窗口、多屏、延时、标注、贴图、滚动长截图、本机 OCR、二维码和无声 GIF。长截图复用 Snow Shot 的拼接库。
- **发送**　支持设置默认 AI、切换来源、选择项目或无项目、新建和接续会话。Codex 需要兼容的桌面端与 CLI。Antigravity 使用 Windows UI 自动化和剪贴板，建议只开一个英文主窗口。已用官方 Windows Codex CLI 验证本机入队，真实账号投递仍待实机验证。
- **版本差异**　Windows 暂未包含下方 macOS 版的视频与音频录制、在线翻译及历史管理界面。

![Windows 版选区与箭头标注，下方可选择来源、AI、项目与会话](docs/codex-shot/windows-capture-zh.png)

<details>
<summary>查看 Windows 版的默认工具、快捷键和语言设置</summary>

![Windows 端的 Codex 和 Antigravity 检测、快捷键、来源及本地存储设置](docs/codex-shot/windows-settings-zh.png)

</details>

以上两图由 Windows 版的实际绘制代码生成，使用合成画面和示例应用。

## macOS 功能一览

| 功能 | 可以做什么 |
| --- | --- |
| 截图 | 框选区域、截取窗口或显示器、延时截图、滚动长截图，支持调整选区 |
| 标注与编辑 | 用箭头、形状、画笔、文字、序号、高亮和模糊突出重点，支持撤销与重做 |
| 贴图与历史 | 把参考图固定在其他窗口上方，在贴图管理和截图历史里找回内容 |
| 识别与图像处理 | 本地 OCR 提取文字、识别二维码、拼接或分割图片。在线翻译等可选服务需单独配置 |
| 录屏 | 录制屏幕，按需加入系统音频、麦克风和按键或鼠标效果，导出视频或动图 |
| 发给 AI | 自动检测客户端，设置默认工具，截图时临时切换，支持有项目或无项目、新建或续聊 |
| 操作偏好 | 全局快捷键、工具栏和导出设置，支持简体中文、繁體中文、English、Русский |
| 后台占用 | 按需创建工具栏和文字识别进程，空闲后释放未使用的窗口和截图缓存 |

截图、标注、录屏等能力继承自 Snow Shot。选区下的 AI 输入框、会话选择、截图来源和独立的 macOS 应用体验由本分支加入。[查看改动和许可范围](NOTICE.md)

## macOS 安装与第一次使用

当前 **2.0.3 发布源码**，面向 **Apple 芯片 Mac，macOS 15 及以上**。请使用下方命令构建，或下载 [包含所需子模块的源码包](https://github.com/kiiiiiritoooo/codex-shot/releases/download/v2.0.3/Codex-Shot-2.0.3-source.zip)。GitHub 自动生成的 Source code 压缩包不包含子模块内容。上游 Snow Shot 的安装包、Homebrew 和 Windows 下载渠道不包含本分支的 AI 功能。

1. 将自行构建的 `Codex Shot.app` 放进「应用程序」并打开。按需在「系统设置 → 隐私与安全性」中授权。
2. 在「发送到 AI」选择默认工具。只安装一款时会自动使用它。需要发送时，请先登录目标桌面客户端。
3. 按 **⌥⌘1** 或点击「开始截图」。可在「全局快捷键」修改组合键。**回车**发送，**Shift + 回车**换行，**Esc** 返回或取消。中文输入法确认候选词不会发送。

<img src="docs/codex-shot/settings.png" alt="默认 AI 工具、重新检测和附带截图来源的设置页" width="740">

### 权限与数据

| 权限 | 何时需要 |
| --- | --- |
| 屏幕与系统音频录制 | 截图或录屏 |
| 辅助功能 | 使用 Antigravity 桌面界面发送图文 |
| 输入监控 | 全局鼠标手势，或录屏时显示按键、点击、滚动和轨迹 |
| 麦克风 | 录制麦克风声音 |

**发送前请核对选区和目标。** 发送内容包括导出的 PNG（含标注，最大 20 MiB）、输入文字和可选的应用来源。来源不会附带窗口标题、聊天记录或文件。画面中已出现的文字仍会随图片发送。目标 AI 是否能访问原应用、消息或附件，取决于它的工具与权限。

| 目标 | 发送方式与限制 |
| --- | --- |
| Codex | 通过本机 CLI 与桌面队列提交，不占用剪贴板。发送前复核项目和会话。需要兼容的桌面端与 CLI |
| Antigravity | 使用 macOS 辅助功能和目标应用的粘贴菜单，会短暂使用剪贴板并尝试恢复。按 2.41.0 英文界面验证，建议只开一个主窗口 |

两条路径都无需在 Codex Shot 中填写 API 密钥或启用 MCP。目标工具可能把内容发送到其在线服务并使用你的额度。若发送状态不明，请先检查目标会话，避免重复提交。[详细数据流、代理与故障处理](CODEX-SHOT.md)

## 在 macOS 上从源码构建

先准备 macOS 15+ SDK、Xcode 和 Metal 工具、Rust 1.97.1、Python 3.12、CMake 4.2+、Ninja、pkg-config 和 Git。首次构建会下载依赖并构建静态 Qt 6.12.0。仅有 Command Line Tools 时请先看[构建指南](CODEX-SHOT.md#构建应用)。

```sh
git clone https://github.com/kiiiiiritoooo/codex-shot.git
cd codex-shot
git submodule update --init --recursive -- snow-crates/crates/simd-paddle-ocr-rs snow-draw-engine snow_draw_qt
bash scripts/build-codex-shot.sh --capture-test
```

上面的测试使用模拟接收端。使用完整源码包时，直接进入解压目录执行最后一行即可。首次在新构建机上准备本地签名后再生成应用。

```sh
python3.12 scripts/codex_shot_signing.py initialize
bash scripts/build-codex-shot.sh
```

脚本会打印输出目录。解压其中的 `Codex Shot.zip` 即可安装。请保留本机签名身份以便后续升级。自行生成的本地签名不含 Apple 公证。[签名和打包细节](CODEX-SHOT.md#管理签名)

## 参与项目

- [报告问题或提出建议](https://github.com/kiiiiiritoooo/codex-shot/issues/new/choose) · [贡献指南](CONTRIBUTING.md) · [行为准则](CODE_OF_CONDUCT.md)
- [私下报告安全问题](SECURITY.md)　请勿公开上传私密截图、完整日志、令牌或聊天记录。
- [应用源码](snow_shot/src/codex/) · [原生流程测试](snow_shot/tests/codex_capture_workflow_tests.cpp) · [路由与交互测试](snow_shot/tests/codex_shot_tests.cpp)

## 许可与致谢

本分支于 **2026 年 12 月 22–23 日**对 Snow Shot 1.9.3 进行修改。应用及新增集成按 [GNU GPL v3 或更高版本](LICENSE) 发布，不提供担保。原作者及第三方保留各自的版权与许可。详见[上游与修改声明](NOTICE.md)、[原始版权说明](snow_shot/COPYRIGHT)和[第三方声明](snow_shot/THIRD_PARTY_NOTICES.md)。
