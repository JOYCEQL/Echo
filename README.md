<p align="center">
  <img src="docs/images/echo-icon.png" width="160" height="160" alt="Echo 橙黄笑脸图标">
</p>

<h1 align="center">Echo</h1>

<p align="center">
  <b>在同一个空间写长文，用画布整理卡片。</b><br>
  Echo 是一款离线优先的原生桌面笔记应用，笔记以 Markdown 保存在本机。
</p>

<p align="center">
  <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows-lightgrey" height="20" alt="支持 macOS 和 Windows">
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20Rune-dea584?logo=rust" height="20" alt="使用 Rust 和 Rune 构建">
  <img src="https://img.shields.io/badge/storage-Local%20Markdown-green" height="20" alt="本地 Markdown 存储">
</p>

<p align="center">
  <a href="https://echo-downloads.magicv.art/latest/Echo-macos-arm64.dmg"><img src="docs/images/get-macos.svg" width="208" height="54" alt="下载 macOS 版（Apple Silicon）"></a>
  <a href="https://echo-downloads.magicv.art/latest/Echo-windows-x64-setup.exe"><img src="docs/images/get-windows.svg" width="208" height="54" alt="下载 Windows 版（x64）"></a>
</p>

<p align="center">
  <a href="#主要功能">主要功能</a> ·
  <a href="#安装说明">安装说明</a> ·
  <a href="#快速上手">快速上手</a> ·
  <a href="#从源码运行">从源码运行</a>
</p>

<p align="center">
  <img src="docs/images/overview.png" width="96%" alt="Echo 的两种工作模式。左侧是 Welcome to Echo 文档，右侧是含路线图、行程表和清单的 Weekend Walk 画布。">
</p>

<p align="center">
  查看原图 · <a href="docs/images/document.png">文档模式</a> · <a href="docs/images/canvas.png">画布模式</a>
</p>

## 主要功能

- **文档写作**　输入 Markdown 标记即时排版，输入 `/` 可用中文、英文或拼音查找并插入表格、代码块、Mermaid 图表和 LaTeX 公式。长文自动生成大纲，图片可等比缩放和对齐。
- **自由画布**　将文字、图片和待办卡片自由排列，或用「一键铺平」整理布局。文档和画布共用页面树、全局搜索与回收站。
- **本地存储**　无需账号，断网也能编辑。正文保存为 Markdown，画布卡片的位置与尺寸保存在同名 `.canvas.json` 文件中，导入的图片保留原件。支持导入、单篇导出和整库备份。
- **原生渲染**　Echo 使用 Rust 和 Rune 绘制界面，在 macOS 上使用 Metal，在 Windows 上使用 DX12 或 Vulkan，笔记图片按需加载。

## 安装说明

| 平台 | 系统要求 | 安装方式 |
| --- | --- | --- |
| macOS | macOS 13 或更新版本 | 按芯片下载 [Apple Silicon 版](https://echo-downloads.magicv.art/latest/Echo-macos-arm64.dmg) 或 [Intel 版](https://echo-downloads.magicv.art/latest/Echo-macos-x86_64.dmg)，打开 DMG 后将 `Echo.app` 拖入「应用程序」。 |
| Windows | Windows 10 1809 或更新版本、Windows 11，x64，显卡驱动支持 DX12 或 Vulkan | 下载并运行 [Windows 安装程序](https://echo-downloads.magicv.art/latest/Echo-windows-x64-setup.exe)。 |

发行版默认自动检查更新。有新版时，点击侧栏的下载按钮，校验完成后确认重启即可升级。在「Settings → Software updates」中也可以手动检查或关闭自动检查。

<details>
<summary>首次安装遇到系统安全提示</summary>

v0.0.1 的 macOS 包使用 ad-hoc 签名，尚未经过 Apple 公证，首次打开从网上下载的应用时可能被 Gatekeeper 拦截；Windows 包尚未使用 Authenticode 签名，可能出现 SmartScreen「Windows 已保护你的电脑」提示。

请先确认安装包来自本项目的正式发布渠道，再按对应系统的步骤操作。

**macOS**

1. 将 `Echo.app` 移入「应用程序」，尝试打开一次；若被系统拦截，关闭提示。
2. 打开「系统设置 → 隐私与安全性」，向下找到有关 Echo 被阻止打开的提示，点击「仍要打开」。
3. 按系统提示验证身份并确认打开。按钮名称可能随系统版本略有不同，详见 [Apple 官方说明](https://support.apple.com/zh-cn/102445)。

也可以在确认安装包来源可信后，打开「终端」，针对已移入「应用程序」的 Echo 执行：

```sh
xattr -dr com.apple.quarantine "/Applications/Echo.app"
open "/Applications/Echo.app"
```

这会移除 Echo 及其内部文件的下载隔离属性，然后打开应用；如果安装位置不同，请替换为实际路径。该方式仅处理下载隔离属性，不修复安装包损坏或无效签名。关于隔离属性，参见 [Apple 开发者技术支持说明](https://developer.apple.com/forums/thread/813858)。

如果执行 `xattr` 时提示权限不足（`Permission denied`），可改用以下命令，并按提示输入 Mac 管理员账户的登录密码（输入时终端不会显示字符）：

```sh
sudo xattr -dr com.apple.quarantine "/Applications/Echo.app"
open "/Applications/Echo.app"
```

**Windows**

1. 运行下载的安装程序；如果出现 SmartScreen 提示，点击「更多信息」。
2. 确认文件是你下载的 Echo 安装程序后，点击「仍要运行」，继续安装。
3. 如果没有「仍要运行」选项，设备的管理策略或 Windows 的智能应用控制可能禁止运行，请联系设备管理员；详见 [Microsoft 官方说明](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation)。

以上操作无需关闭 Gatekeeper、SmartScreen 或杀毒软件。应用内更新使用的 Minisign 校验不替代系统代码签名或 Apple 公证。

</details>

## 快速上手

1. **打开示例。** 首次启动默认为英文，可在「Settings → Appearance → Language」切换为简体中文。打开 Work 空间里的《Welcome to Echo》试写一段文字，再到《Weekend Walk》画布上勾选待办或拖动卡片。
2. **新建页面。** 点击「New page」（macOS 按 `⌘ N`，Windows 按 `Ctrl + N`），选择文档或画布。输入 `/` 查看可插入的内容块。
3. **导入和备份。** 将 `.md` 文件拖入窗口或点击文件夹图标导入。整库备份时，先在「Settings → Local data」打开数据目录，再退出 Echo 并复制整个目录。

快捷键、数据目录结构和旧版 SQLite 迁移步骤见[使用与备份指南](./docs/guide.md)。

## 从源码运行

Echo 使用 Rust 和 [Rune](https://github.com/anomalyco/rune) 构建，通过 [`rust-toolchain.toml`](./rust-toolchain.toml) 固定工具链。安装 [rustup](https://rustup.rs/) 及平台依赖（macOS 需 Xcode 命令行工具，Windows 需 Visual Studio Build Tools 的「使用 C++ 的桌面开发」与 Windows SDK）后运行：

```sh
cargo run --locked
```

运行测试使用 `cargo test --locked`。

发版时，在 GitHub Actions 中运行 **Prepare release**（分支选择 `main`），默认自动递增补丁号，例如 `0.0.1 → 0.0.2`，同步各平台版本，并提交、创建版本 tag。Mac 与 Windows 使用同一个 tag 打包。详见[自动递增发版版本](./packaging/UPDATES.md#自动递增发版版本)。

---

<p align="center">
  <a href="./docs/guide.md">使用与备份指南</a> ·
  <a href="./packaging/UPDATES.md">打包与应用内更新</a> ·
  <a href="./THIRD_PARTY.md">第三方组件说明</a> ·
  <a href="https://echo-downloads.magicv.art/latest/Echo-source.tar.gz">当前版本对应源码</a>
</p>
