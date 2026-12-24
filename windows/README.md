# Codex Shot for Windows · 2.1.0-beta.2

按 **Ctrl + Alt + 1** 框选屏幕，标出问题，在选区下方输入要求。选择 Codex 或 Antigravity，可选项目和会话，按 **Enter** 发送。只想保存图片时，点复制、保存或贴图即可。

[Windows x64 预览版与校验文件](https://github.com/kiiiiiritoooo/codex-shot/releases/tag/v2.1.0-beta.2) · [English](#english) · [项目首页](https://github.com/kiiiiiritoooo/codex-shot) · [问题反馈](https://github.com/kiiiiiritoooo/codex-shot/issues/new/choose)

## 快速上手

1. 面向 Windows 10 22H2 和 Windows 11 的 x64 电脑。下载 `Codex-Shot-2.1.0-beta.2-windows-x64.zip`。这是未签名的预览版，请核对下载来源和同一发布页的 `SHA256SUMS`。可在 PowerShell 中执行 `Get-FileHash .\Codex-Shot-2.1.0-beta.2-windows-x64.zip -Algorithm SHA256`。
2. 解压后运行 `Codex Shot.exe`。无需管理员权限、Qt、额外运行的截图软件或 Codex Shot 账号。首次打开默认简体中文。点击设置页的「界面语言 / Language」，选择 **English** 即时切换。升级保留已选语言。若快捷键冲突，请改用另一组。
3. 按快捷键或单击托盘图标。拖动框选，或单击选中一个窗口。使用移动工具拖动选区或四角，点工具栏展开更多操作。右键或 **Esc** 逐级返回。**Shift + Enter** 换行。输入框有空间时会展开到四行，内容更长时在框内滚动。点 **−** 收起输入框，点 **+** 展开。发送前请检查选区、应用来源和目标会话。
4. 关闭设置窗口会保留托盘图标。右键图标可回到设置或退出。也可以运行 `"Codex Shot.exe" --capture` 直接进入截图。升级时请先退出，再解压新包。

## 截图工具

| 目的 | 操作 |
| --- | --- |
| 框选与标注 | 区域、窗口、单屏、整个虚拟桌面，支持多屏负坐标和缩放。可用方框、椭圆、箭头、画笔、高亮、马赛克、序号和文字。选颜色与粗细，可撤销、重做 |
| 保留图片 | 复制或保存 PNG，或贴在桌面上。贴图可拖动、滚轮缩放，右键或按 Esc 关闭 |
| 读文字、二维码 | 在更多操作中选择识别，结果复制到剪贴板。文字识别依赖 Windows 的 OCR 组件和已安装语言包。二维码只提取内容 |
| 滚动长截图 | 框出滚动区，避开固定工具栏。开始后缓慢向下滚动，再按截图快捷键或在托盘选择停止，拼接结果会复制到剪贴板 |
| 录 GIF | 选择区域和保存位置，再次按截图快捷键或在托盘选择停止。录制为无声 GIF，每帧上限 4,194,304 像素 |

滚动截图和 GIF 最长运行五分钟，采集的是选区后续的屏幕画面。请避免切换窗口或显示私密通知。图像和长图的像素上限为 50,331,648。Windows 版目前未包含 macOS 版的视频与音频录制、在线翻译和历史管理界面。

## 发送到 AI

- **目标和来源**　检测到两款可用工具时可临时切换。选「无项目」直接提问，或搜索项目并新建或接续会话。每款工具分别记住上一次成功发送的项目，默认新建会话。切换项目会清除当前的会话选择。未检测到兼容客户端时，截图默认折叠输入框，点工具栏右侧的「＋」可展开。来源按选区内可见窗口估算，可改选、隐藏，或在设置中关闭。附带内容是应用名和进程文件名，例如 `Design (Design.exe)`。应用不会从截图来源读取窗口标题、聊天记录或文件。
- **Codex**　需要已登录的 [Codex Windows 桌面端](https://learn.chatgpt.com/docs/windows/windows-app) 和兼容的本机 CLI。先启动桌面端，再点「重新检测」。若只找到桌面端，可用「选择 CLI」指定可信的 `codex.exe` 命令行程序，请勿选择桌面启动程序。通过本机 [App Server](https://learn.chatgpt.com/docs/app-server) 的标准输入输出传递图片和文字，复核桌面队列回执后唤起会话。客户端必须支持项目列表、桌面队列及 `codex://`，这些能力可能因版本而变。无项目新会话会在 Codex 配置的无项目目录或文档下的 `Codex` 子目录创建独立工作目录。
- **Antigravity**　需要已登录的桌面端。请只保留一个可见主窗口，使用英文界面，处理完已有草稿或进行中的任务。续聊时让目标会话在侧栏可访问。本版通过 Windows UI Automation 核对界面并临时使用剪贴板，随后尝试还原。期间请勿切换焦点。遇到无法备份的剪贴板格式、项目重名、目标无法核对或界面变化，会停止自动发送。桌面会话与 [CLI 会话](https://antigravity.google/docs/ide/extensions/acp/) 分开处理。
- **确认结果**　目标收到的内容是标注后的 PNG（最大 20 MiB）、需求和可选的来源。若提示已排队，请打开 Codex 查看。若提示草稿已填入或发送结果不明确，请先核实目标会话，以免重复提交。已用合成图、模拟客户端和官方 Windows Codex CLI 0.180.0 的隔离本地队列测试。后者覆盖有项目及无项目的新建和续聊，并逐条核对图文。尚未用真实账号验证 Windows 桌面客户端的端到端投递及模型回复。

## 数据和代理

截图时可按需读取本机客户端的项目和会话索引。发送前请核对图中文字，目标客户端可能会将图文提交到其在线服务并使用你的额度。Codex Shot 无需 API 密钥或 MCP。应用不会修改系统代理。若网络需要代理，请保证目标客户端和它使用的 CLI 分别能联网。其他启动器为单个进程设置的代理变量不会自动传递给独立启动的 Codex Shot。

设置文件位于 `%LOCALAPPDATA%\Codex Shot\settings.json`，记录偏好、选定的程序路径和项目标识。默认不留存截图副本。开启「在本机保留截图」会将复制、贴图、发送时的 PNG 和完成的长图写入同目录下的 `Captures`。手动保存、剪贴板以及目标工具保留的内容由各自管理。卸载时先退出，再移除解压目录。如要清理设置，请先备份要保留的图片。

## 构建和定向测试

在仓库根目录使用 PowerShell 7、Rust 1.97.1 的 x64 MSVC 工具链、Visual Studio C++ 构建工具和 Windows SDK。测试接收端需要 Python 3。SQLite 在构建时编译。此目标无需 Qt、vcpkg 或绘图子模块。打包输出目录须为新目录。

```powershell
rustup toolchain install 1.97.1 --profile minimal --component clippy,rustfmt
$env:RUSTUP_TOOLCHAIN = "1.97.1"
cargo fmt --manifest-path windows/Cargo.toml --check
cargo clippy --locked --manifest-path windows/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path windows/Cargo.toml --package codex-shot-windows -- --test-threads=1
./scripts/package-codex-shot-windows.ps1 -Destination ./build/windows-package
```

如需验证发布程序本身，可在干净的 Windows 测试环境关闭其他实例后给打包命令加 `-CheckStartup`。它会打开一次设置页，检查响应并结束测试进程。设置 `SHOT_PREVIEW_DIR` 后运行测试可导出合成界面样例。

## English

Extract the unsigned x64 preview, verify the ZIP against `SHA256SUMS` and run `Codex Shot.exe`. The first launch uses Simplified Chinese. Pick **English** under **界面语言 / Language** in settings. Your choice takes effect immediately and survives restarts.

Press **Ctrl + Alt + 1** to select a region or click a window. Annotate it, type a request and choose a destination, an optional project and a new or existing chat. **Enter** sends, **Shift + Enter** adds a line, and **Esc** goes back. The input expands up to four lines when space allows. Use **−** to collapse it or **+** to reopen it. The tray menu provides settings, capture and quit. Press the capture shortcut again to stop a scrolling capture or silent GIF.

Local capture, PNG export, pins, system OCR and QR decoding work independently of AI accounts. Delivery requires a compatible signed-in desktop client. Codex uses a local CLI and desktop queue. Antigravity uses Windows UI Automation and a temporary clipboard transfer. Keep one visible Antigravity window with an empty composer and the English interface. Verify the destination before retrying an uncertain send. Tests use synthetic data and mock receivers. An isolated queue test with the official Windows Codex CLI 0.180.0 covered new and existing threads, with and without a project. Live desktop delivery with signed-in accounts still needs validation.

The app sends the annotated selection, your text and, if enabled, the source app and process name. Check private content before sending. Local copies are off by default. Settings and optional captures are in `%LOCALAPPDATA%\Codex Shot`. The Windows preview targets Windows 10 22H2 and Windows 11 x64. It does not include audio or video recording beyond GIF, online translation or the macOS history manager. For a source build, use PowerShell 7, Visual Studio C++ tools, Windows SDK and the Rust MSVC toolchain shown above.

## 许可 / License

Codex Shot 基于 [Snow Shot 1.9.3](https://github.com/mg-chao/snow-shot/tree/v1.9.3_snow-shot) 二次开发，感谢 mg-chao 和上游贡献者。Windows 版以 Rust 编写，长截图复用上游拼接库。项目独立维护，与 Snow Shot、OpenAI 和 Google 无官方隶属关系。

GPL-3.0-or-later, without warranty. See the included `LICENSE`, `NOTICE.md` and `THIRD_PARTY_NOTICES.md`. [Corresponding source code](https://github.com/kiiiiiritoooo/codex-shot/releases/download/v2.1.0-beta.2/Codex-Shot-2.1.0-beta.2-source.zip).
