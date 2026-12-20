<p align="center">
  <img src="docs/images/echo-icon.png" width="112" height="112" alt="Echo">
</p>

<h1 align="center">Echo</h1>

<p align="center">
  <strong>简体中文</strong> · <a href="./README.en.md" lang="en">English</a>
</p>

<p align="center">
  <strong>把 Markdown 笔记和手绘白板放在同一个空间里。</strong><br>
  Echo 是一款适用于 macOS 和 Windows 的原生桌面应用。文件保存在本机，无需注册，断网也能编辑。
</p>

<p align="center">
  <a href="https://echo-downloads.magicv.art/latest/Echo-macos-arm64.dmg"><img src="docs/images/get-macos.svg" width="208" height="54" alt="下载 macOS 版（Apple Silicon）"></a>
  <a href="https://echo-downloads.magicv.art/latest/Echo-windows-x64-setup.exe"><img src="docs/images/get-windows.svg" width="208" height="54" alt="下载 Windows 版（x64）"></a>
</p>

<p align="center">
  <a href="https://echo-downloads.magicv.art/latest/Echo-macos-x86_64.dmg">下载 Intel Mac 版</a> ·
  <a href="#安装说明">安装说明</a> ·
  <a href="#快速上手">快速上手</a> ·
  <a href="#文件与备份">文件与备份</a> ·
  <a href="#从源码运行">从源码运行</a>
</p>

<p align="center">
  <a href="docs/images/document.png" title="结构化文档 · 海边半日手记"><img src="docs/images/document.png" width="56%" alt="结构化文档《海边半日手记》，包含电车插画、行程表和待办清单"></a>
  <a href="docs/images/whiteboard.png" title="手绘白板 · 坐慢车去看海"><img src="docs/images/whiteboard.png" width="42%" alt="手绘白板《坐慢车去看海》，用箭头连接四个站点，配有三张插画便签"></a>
</p>

## 主要功能

- **整理页面。** 把行程笔记和路线图放进同一个空间。侧栏可以把空间和笔记上下排列，也可以分成两列。拖动页面即可调整顺序或移到其他空间。
- **用 Markdown 写长文。** 输入 `/`，用中文、英文或拼音查找表格、待办、代码块、Mermaid 图表和 LaTeX 公式。在大纲中点击标题跳转到对应章节，也可以折叠暂时不用的章节。
- **绘制白板。** 用画笔勾勒草图，添加图形、便签和图片。移动站点时，连接的箭头会跟着走。选中对象后，可在左侧调整笔触、填充纹理和手绘程度，也可以编组、对齐或等距分布。
- **查找与恢复。** 全局搜索可以查找页面标题和正文。在白板里按 `⌘ F` 或 `Ctrl + F` 定位文字。误删的页面可在「设置 → 回收站」中恢复。

## 安装说明

| 平台 | 系统要求 | 安装方式 |
| --- | --- | --- |
| macOS | macOS 13 或更高版本 | 按芯片下载 [Apple Silicon 版](https://echo-downloads.magicv.art/latest/Echo-macos-arm64.dmg) 或 [Intel 版](https://echo-downloads.magicv.art/latest/Echo-macos-x86_64.dmg)。打开 DMG，将 `Echo.app` 拖入「应用程序」。复制完成后推出磁盘映像，从「应用程序」打开 Echo。 |
| Windows | Windows 10 1809 或更高版本、Windows 11，x64，显卡驱动支持 DX12 或 Vulkan | 运行 [Windows 安装程序](https://echo-downloads.magicv.art/latest/Echo-windows-x64-setup.exe)。安装完成后勾选 **Open Echo**，以后可从开始菜单打开。 |

发行版默认自动检查更新。点击侧栏的下载按钮，等校验完成后重启即可升级。在「设置 → 软件更新」中可以手动检查更新，或关闭常规自动检查。

### 首次安装遇到系统安全提示

Echo v0.0.9 的 macOS 应用使用临时签名（ad hoc），未经 Apple 公证。Windows 安装程序没有 Authenticode 签名。首次打开时，系统可能提示无法验证开发者或不认识此应用。

请确认安装包来自上方的官方下载链接，并对照[对应版本的 SHA256SUMS](https://github.com/JOYCEQL/Echo/releases) 核对文件。**如果校验不符，或系统提示检测到恶意软件、文件已损坏，请停止安装。**

#### macOS

1. 将 `Echo.app` 拖入「应用程序」，双击打开一次。如果系统提示无法验证开发者，关闭提示。
2. 打开「系统设置 → 隐私与安全性」，向下滚动到「安全性」，找到 Echo 被阻止打开的提示，点击「仍要打开」。
3. 按提示验证身份并确认「打开」。不同 macOS 版本的按钮名称可能略有差异，详见 [Apple 的安全打开说明](https://support.apple.com/zh-cn/102445)。

**使用终端打开（可选）**

仅当你已核实安装包来源和完整性，并了解[下载隔离属性的作用](https://developer.apple.com/forums/thread/813858)时使用。以下命令会移除 Echo 及其内部文件的下载隔离属性，跳过由该属性触发的 Gatekeeper 检查。这些命令无法修复文件损坏或无效签名。如果安装位置不同，请相应修改两行中的路径。

```sh
xattr -dr com.apple.quarantine "/Applications/Echo.app" &&
open "/Applications/Echo.app"
```

如果 `xattr` 提示权限不足（`Permission denied`），且你有这台 Mac 的管理权限，可改用以下命令。按提示输入管理员账户的登录密码，输入时终端不会显示字符。

```sh
sudo xattr -dr com.apple.quarantine "/Applications/Echo.app" &&
open "/Applications/Echo.app"
```

#### Windows

1. 双击下载的 Echo 安装程序。如果 SmartScreen 显示「Windows 已保护你的电脑」，点击「更多信息」。
2. 核对文件名，确认是刚才校验过的 Echo 安装程序后，点击「仍要运行」，按安装向导完成安装。
3. 如果没有「仍要运行」选项，设备管理策略或 Windows 智能应用控制可能限制了运行。请联系设备管理员，详见 [Microsoft 的 SmartScreen 说明](https://learn.microsoft.com/zh-cn/windows/apps/package-and-deploy/smartscreen-reputation)。

无需关闭 Gatekeeper、SmartScreen 或杀毒软件。Echo 的应用内更新使用 Minisign 校验下载文件，不能替代系统代码签名或 Apple 公证。

## 快速上手

首次打开新资料库时，选择「简体中文」，再选择「明亮」「暗色」或「跟随系统」。点选侧边栏配色，实时预览两栏布局，点击「进入 Echo」打开《Welcome to Echo》。左下角可重播开场，右下角可关闭音乐。点击右上角的「Skip」或按 Esc 可跳过引导。

新资料库默认使用两栏布局，左侧上方是空间，下方是笔记。点击侧边栏顶部的布局按钮可切换到三栏。在 **设置 → 外观 → 侧边栏配色** 中可以切换六种配色，默认使用奶杏。

如果在 Mac 上先从磁盘映像打开了 Echo，请退出应用，把 Echo.app 拖到「应用程序」，再从那里打开。只要还停在欢迎页且没有关闭引导，安装后仍能看到开场。

已有资料库和旧版可以在 **Settings → Appearance → Language** 切换语言。切换只影响界面，已有页面的标题和内容保持原样。截图中的中文示例可能与已发布版本不同。

1. **试写一段行程。** 在新资料库的 **Work** 空间打开《Welcome to Echo》，改写周六的计划。在空行输入 `[]` 后按空格，添加一项出门前的待办。
2. **调整路线。** 打开《Weekend Walk》白板，按 `V` 选择并拖动一个站点，双击文字改名。按 `H` 拖动画面，捏合触控板缩放。点击右下角的「适应内容」即可看完整张图。
3. **新建自己的页面。** 点击右上角的「+」新建页面，或在 macOS 按 `⌘ N`、Windows 按 `Ctrl + N`，选择「结构化文档」或「白板」。

## 文件与备份

| 用途 | 操作 |
| --- | --- |
| 临时阅读 | 将 `.md` 或 `.markdown` 拖入窗口即可只读浏览，按 Esc 返回。文件和图片不会加入笔记库。 |
| 导入 | 选中目标空间，点击「新建页面」旁的文件夹图标，选择 Markdown 或 Excalidraw 文件。`.excalidraw` 也可以直接拖入窗口导入。 |
| 分享文档 | 在页面菜单中导出 Markdown。如果生成了同名的 `.assets` 文件夹，请一起发送。 |
| 分享白板 | 导出可编辑的 `.excalidraw` 文件，或导出 PNG、SVG 图片。只需要局部时，选中对象后右键导出。 |

Echo 支持 Excalidraw 的常用图形、文字、图片、画框和箭头连接。便签会导出为带文字的彩色矩形。字体、笔触和连接点在不同编辑器里可能略有差异。

**备份整个资料库**时，在「设置 → 本地数据」中打开数据目录，退出 Echo，再复制整个目录，包括隐藏的 `.echo/`。文档位于 `Documents/`，图片位于 `images/`。每张白板在 `Boards/` 下都有一个 `.md` 文件和一个同名的 `.board.json` 文件，请保留这两个文件。

默认数据目录为 macOS 的 `~/Library/Application Support/Echo/` 或 Windows 的 `%LOCALAPPDATA%\Echo\`。更多快捷键和旧版 SQLite 文档迁移步骤见[使用与备份指南](./docs/guide.md)。

## 从源码运行

Echo 使用 Rust 和 [Rune](https://github.com/anomalyco/rune) 构建，工具链版本由 [rust-toolchain.toml](./rust-toolchain.toml) 指定。安装 [rustup](https://rustup.rs/) 后，按平台准备编译工具。

- **macOS** 需要 Xcode 命令行工具。
- **Windows** 需要 Visual Studio Build Tools 的「使用 C++ 的桌面开发」工作负载和 Windows SDK。

在仓库根目录运行以下命令，启动本地编译的 Echo。

```sh
cargo run --release --locked
```

源码版默认与安装版共用本地资料库。若要单独试用新版本，请在启动前将环境变量 `ECHO_DATA_DIR` 设为一个空目录。

运行测试可用 `cargo test --locked`。维护者可在 GitHub Actions 的 `main` 分支运行 **Prepare release**，选择版本递增方式并创建发布标签。详见[从标签自动发版](./packaging/UPDATES.md#从标签自动发版)。

---

<p align="center">
  <a href="./LICENSE">AGPL-3.0-only</a> ·
  <a href="./THIRD_PARTY.md">第三方组件</a> ·
  <a href="./packaging/UPDATES.md">打包与应用内更新</a> ·
  <a href="https://echo-downloads.magicv.art/latest/Echo-source.tar.gz">最新发行版源码</a>
</p>
