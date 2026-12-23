# Codex Shot 2.0.3 使用与构建指南（macOS）

Windows x64 用户请看 [Windows 预览版使用与构建指南](windows/README.md)。

Codex Shot 基于 [Snow Shot 1.9.3](https://github.com/mg-chao/snow-shot/tree/v1.9.3_snow-shot) 二次开发，由本项目独立维护。[中文首页](README.md) · [English](README.en.md) · [修改声明](NOTICE.md)

适用于 Apple 芯片、macOS 15 及以上版本。当前公开版本提供[源码](https://github.com/kiiiiiritoooo/codex-shot/releases/tag/v2.0.3)。按下方[构建步骤](#构建应用)生成并解压 **Codex Shot.zip**，将 **Codex Shot.app** 放进「应用程序」后打开。Codex Shot 有独立的菜单栏图标、快捷键和设置，无需注册账号。发送任务时使用本机 Codex 或 Antigravity 已登录的桌面客户端。

## 第一次使用

1. 在「系统设置 → 隐私与安全性 → 录屏与系统录音」允许 **Codex Shot**。部分系统版本把这一项叫做「屏幕与系统音频录制」。系统提示时，退出并重新打开应用。
2. 如果要发给 Antigravity，再到「隐私与安全性 → 辅助功能」允许 **Codex Shot**。日常框选和发给 Codex 无需这项权限。菜单栏右键打开主窗口，首页的「应用权限」可以检查授权状态。
3. 在「发送到 AI」选择默认工具。只安装一款时使用已安装的工具。都没有时，仍可进行本地截图、标注、贴图、识别、滚动截图、保存和录屏等操作。应用支持重新检测，每次新截图也会自动扫描。

「输入监控」用于全局鼠标手势，以及录屏时的按键、鼠标点击、滚动和轨迹效果。普通框选和发送截图可以关着这项权限。只有录制麦克风声音时才需要麦克风权限。

![默认工具与来源设置](docs/codex-shot/settings.png)

### 更新后开关已开，应用仍显示未授权

从临时签名版升级到固定签名版时，macOS 可能需要你重新授权一次。先退出 Codex Shot，从「应用程序」重新打开同一份应用，在「应用权限」复核。后续更新时退出旧版本，把新版本替换到原位置，通常可沿用原有授权。若只有一项异常，只处理那一项。

以「输入监控」为例，在「系统设置 → 隐私与安全性 → 输入监控」里移除旧的 Codex Shot 条目后，重新打开应用。若应用已显示「已授权」，即使系统列表里没有单独的 Codex Shot 条目，也无需再添加。

如果应用仍显示未授权，点系统列表下方的「＋」添加正在使用的 `Codex Shot.app`。如果安装在个人应用程序目录，按 ⇧⌘G 输入 `~/Applications/Codex Shot.app`。亲自打开开关，按系统提示退出并重新打开。详见 [Apple 的输入监控说明](https://support.apple.com/zh-hans/guide/mac-help/mchl4cedafb6/mac)。

## 截图和发送

按 **⌥⌘1** 框选，可以先标注或直接输入需求。输入栏右上角的减号可临时收起输入框，点小图标再展开。

- **来源** 显示当前选区中可见面积最大的应用。跨窗口、浮层或透明窗口可能影响判断。点击来源可改选本次截图时的可见应用、恢复自动判断或隐藏来源。已打开的旧截图不会用当前前台应用推测来源。
- **工具** 两款都安装时，可以在本次截图里临时切换。切换保留需求和来源，重新加载该工具的项目，清除旧会话选择。下次截图仍使用设置中的默认工具。
- **无项目** 初次使用时，输入需求就能发起普通对话。之前选过项目时，点项目名，选列表第一项「无项目」。Codex 和 Antigravity 分别记住上次成功发送的选择，包括「无项目」。
- **项目和会话** 可按项目名称或目录搜索。每次截图默认新建会话。点击「新建会话」可以搜索和续接当前项目或「无项目」下的旧会话。切换项目会清除已选会话，保留输入的需求和截图来源。
- **发送** 在输入框内按回车或点右侧箭头。Shift + 回车换行。列表内使用上下键选择、回车确认、Esc 返回。中文输入法确认候选词时不会触发发送。
- **结果** 发送确认后窗口关闭，点提示可打开会话。模型执行、文件权限和追加操作在目标工具中完成。若提示状态未确认，先打开目标会话核对。应用不会自动重发。

![直接发起无项目对话](docs/codex-shot/capture-general.png)

[切换工具](docs/codex-shot/capture-tools.png) · [项目内新建](docs/codex-shot/capture.png) · [修改来源](docs/codex-shot/capture-sources.png) · [选择会话](docs/codex-shot/capture-chats.png) · [续聊](docs/codex-shot/capture-existing.png) · [实际导出的标注图](docs/codex-shot/selection.png)

示例图由原生应用离屏渲染，使用合成图、模拟来源和测试项目。窗口图只用于展示界面。

### 只处理图片或录屏

- 框选后用工具栏添加箭头、形状、文字、画笔、高亮或模糊。输入栏可以收起。直接选复制、保存、贴图或滚动截图即可，无需向 AI 提交。
- 要复用已有图片，从「截图历史」查找，或从「贴图管理」恢复参考图。文字识别使用本地模型。可选的在线服务请先确认提供方和发送范围。
- 录屏可以独立设置音频、画面、按键与鼠标效果。录制结束后查看导出状态。当前 AI 输入栏接收截图，录屏文件需自行处理。

## 后台占用

默认的智能内存管理会按需创建截图工具栏。结束操作并空闲约 20 至 30 秒后，应用会释放闲置的截图窗口和缓存。正在标注、导出、录屏或显示的贴图会保留。首次框选时，工具栏可能稍晚出现。

新安装默认按需启动文字识别。想让识别进程提前就绪时，可以在设置中打开「常驻识别进程」。升级会沿用已有设置。

## 截图来源和隐私

默认在需求末尾追加一行应用名称和标识符。例如，截取「信息」时可看到 `截图来源：信息 (com.apple.MobileSMS)`。名称取自 macOS，可能随语言变化。可在「发送到 AI」关闭「附带截图来源」，单次截图也能临时改选。未识别或隐藏时省略这一行。

发送给目标工具的内容是选区导出的 PNG（含标注，最大 20 MiB）、输入的需求及选定的来源。来源字段不含窗口标题、聊天对象、聊天记录或文件。Codex Shot 不会为补充上下文去读取消息或下载附件。目标工具能否打开原应用、定位对话和读取文件，取决于它自己的访问权限与可用工具。截图内容本身可能包含敏感信息，发送前请确认选区和目标。

- **Codex** 显示项目时优先只读本机项目索引。索引缺失、繁忙或版本不兼容时，通过桌面端配套的 `codex app-server` 获取项目。列出会话和发送前都会向 Codex 核对目标。新建时先保存会话，再提交图文。续聊时复查归属。截图经本机队列 `thread/queue/add` 提交，通过 `codex://threads/wake/` 唤醒桌面端，全程无需剪贴板。已入队但唤醒失败时可单独重试唤醒。
- **Codex 普通对话** 新建时使用独立工作目录，默认位于 `~/Documents/Codex/日期/codex-shot-随机编号`，如果管理员指定了普通对话存储位置，则使用该位置。不会创建项目。续聊会沿用原会话的目录。
- **Antigravity** 直接操作桌面版，使用 macOS 辅助功能。[Google 的 ACP 说明](https://antigravity.google/docs/ide/extensions/acp/)介绍了 CLI 和桌面版会话的区别。此版本按 Antigravity 2.41.0 英文界面验证。请只保留一个主窗口，保持输入框可见，先处理未发送草稿或进行中的任务。仅列出桌面版当前项目可用的本地会话。续聊需要目标会话已打开或在侧栏可访问。遇到同名项目、目标已变动、界面结构变化等情况会停止发送。应用使用目标程序自己的粘贴菜单传递图文，会临时使用剪贴板并尝试恢复。若期间另有复制操作，优先保留新内容。
- 两条路径都不要求打开 MCP，也不要求在 Codex Shot 里设置 AI 账号或 API 密钥。自选在线翻译、图像识别等功能取决于各自的服务配置。

## 可选的 Antigravity 启动器

需要代理时，先安装 Antigravity 和 Clash Verge，再从本项目根目录执行 `bash scripts/antigravity-launcher/install.sh`。若使用自己打包的 **Antigravity Launcher.zip**，也可以解压后运行 **安装启动器.command**。安装脚本从本机已安装的 Antigravity 读取图标，创建 `~/Applications/Antigravity VPN.app` 和桌面入口 `~/Desktop/Antigravity.app`。如果已存在同名应用或桌面入口，脚本会停止，保留原文件。

双击桌面入口启动反重力。启动器读取 Clash Verge 的混合端口，读不到时默认使用 `127.0.0.1:7897`。代理参数只传给 Antigravity 和它启动的子进程，本机和常用局域网地址默认直连。无需开启系统代理或 TUN。若程序已通过其他方式启动，先保存工作，按 ⌘Q 完全退出后再用启动器打开。

需要额外直连的域名时，在本机创建 `~/Library/Application Support/CodexShot/Antigravity/bypass-domains.txt`。每行一个 ASCII 域名，例如 `example.org`，同时作用于该域名及其子域名。空行、注释行、带协议、端口、通配符或分隔符的条目会被忽略。此文件只在启动时读取，请勿提交到仓库。

Codex Shot 发送时优先复用已运行的目标。程序完全退出时，若本机安装了匹配的 `Codex VPN.app` 或 `Antigravity VPN.app`，会先尝试用对应启动器启动。未安装启动器时按标准方式打开目标。启动器只处理网络连接，不接收截图或消息。

## 构建和验证

默认构建使用固定的本机自签名证书。此流程不包含 Apple Developer ID 签名和公证。其他 Mac 的系统安全设置可能限制首次打开。应用和构建脚本均不会自行重置系统隐私权限。

### 管理签名

日常更新在原构建机上运行下面的构建命令即可。正式构建自动使用登录钥匙串中的 `Codex Shot Local Signing`，并核对 `~/Library/Application Support/CodexShot/Signing/identity.pem` 中的公钥证书。请保留原钥匙串和这份证书。私钥在导入时设为不可导出，源码和交付包均不含签名私钥。

打包时可能会弹出钥匙串确认。请核对请求方为系统的 `codesign`，密钥名为 `Codex Shot Local Signing`。这项确认只涉及构建机使用签名密钥，安装者无需操作钥匙串。

首次在全新构建机上建立独立签名时才运行 `python3.12 scripts/codex_shot_signing.py initialize`。它会创建一张仅用于代码签名的本地证书，不改变系统信任设置。重新运行会复用已固定的身份。另一台机器新建的同名证书会被 macOS 识别为不同身份。已有其他有效签名的独立构建机也可通过 `CODEX_SHOT_SIGNING_IDENTITY` 指定其证书指纹，无法用环境变量替换已固定的证书。

密钥不可用、证书不符或签名验证失败时，正式构建会停止。测试入口单独使用临时签名。发布前可用 `python3.12 scripts/codex_shot_signing.py verify "<新版应用路径>" --previous "<旧版应用路径>"` 双向验证两个固定签名版本的更新兼容性。原理见 [Apple 关于应用签名标识和隐私授权的说明](https://developer.apple.com/documentation/technotes/tn3127-inside-code-signing-requirements/)。

### 构建应用

先准备 macOS 15+ SDK、Xcode 和 Metal 工具、rustup 与 Rust 1.97.1、Python 3.12、CMake 4.2+、Ninja、pkg-config 和 Git。[上游工具链参考](docs-macos-build.md#prerequisites) 中的安装发布命令用于 Snow Shot。本分支请用下面的命令。

从 Git 克隆时需要初始化三个子模块。下载 [Codex-Shot-2.0.3-source.zip](https://github.com/kiiiiiritoooo/codex-shot/releases/download/v2.0.3/Codex-Shot-2.0.3-source.zip) 的用户可以跳过 Git 命令，解压进入 `Codex Shot Source` 目录即可。

```sh
git clone https://github.com/kiiiiiritoooo/codex-shot.git
cd codex-shot
git submodule update --init --recursive -- snow-crates/crates/simd-paddle-ocr-rs snow-draw-engine snow_draw_qt
```

构建与定向验证。首次生成本地签名前先阅读[管理签名](#管理签名)。

```sh
bash scripts/build-codex-shot.sh --capture-test
python3.12 scripts/codex_shot_signing.py initialize
bash scripts/build-codex-shot.sh
python3.12 scripts/test-codex-shot-build.py BuildIdentity
zsh -f scripts/antigravity-launcher/test.zsh
```

构建脚本同步源码到 `~/.cache/codex-shot/src`，避免路径中的空格和特殊字符影响依赖编译。可用 `CODEX_SHOT_CACHE` 指定独立目录。首次构建需要下载依赖和构建静态 Qt 6.12.0。完整 Xcode 和 Metal 编译器可从源码构建 OCR 工作进程。仅有命令行工具时可用 `CODEX_SHOT_OCR_BINARY` 指向基线 1.9.3 已签名的 ARM64 工作进程，构建时校验签名与固定 SHA-256。

`--capture-test` 验证原生交互，使用临时测试目录和模拟接收端，在 `build/codex-shot-views/` 输出界面与选区。不带参数的构建命令恢复正式入口，运行相关测试，检查应用签名、OCR 和启动流程，最后打印打包目录。最后两条独立测试命令使用本地模拟命令，不改动钥匙串或系统网络。

在 Git 工作区可执行 `python3.12 scripts/package-codex-shot.py <打包目录> <新目录>` 生成三个归档和校验文件。请从 ZIP 内安装应用。构建结束时，中间应用和打包副本会改名为 `.app.saved`，避免在系统权限设置里出现多个同名应用。下次构建会自动恢复中间应用。

## 源码和许可

[截图与标注](snow_shot/src/codex/codexcapture.cpp) · [界面](snow_shot/src/codex/codexcomposer.cpp) · [应用识别](snow_shot/src/codex/maccontext.mm) · [Codex 客户端](snow_shot/src/codex/codexclient.cpp) · [Antigravity 客户端](snow_shot/src/codex/antigravitymac.mm) · [启动器](scripts/antigravity-launcher/launcher) · [路由测试](snow_shot/tests/codex_shot_tests.cpp) · [原生流程测试](snow_shot/tests/codex_capture_workflow_tests.cpp)

感谢 [mg-chao](https://github.com/mg-chao) 和 Snow Shot 的所有贡献者。应用改动沿用 [GPL-3.0-or-later](LICENSE)。各组件保留各自的许可及[第三方声明](snow_shot/THIRD_PARTY_NOTICES.md)。[贡献指南](CONTRIBUTING.md) · [私下报告安全问题](SECURITY.md)
