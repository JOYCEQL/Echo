<p align="center">
  <img src="docs/images/echo-icon.png" width="112" height="112" alt="Echo">
</p>

<h1 align="center">Echo</h1>

<p align="center">
  <a href="./README.md" lang="zh-CN">简体中文</a> · <strong>English</strong>
</p>

<p align="center">
  <strong>Keep Markdown notes and hand-drawn whiteboards in the same space.</strong><br>
  Echo is a native desktop app for macOS and Windows. Your files stay on your computer. You can work offline without an account.
</p>

<p align="center">
  <a href="https://echo-downloads.magicv.art/latest/Echo-macos-arm64.dmg"><img src="docs/images/get-macos.svg" width="208" height="54" alt="Download Echo for macOS (Apple Silicon)"></a>
  <a href="https://echo-downloads.magicv.art/latest/Echo-windows-x64-setup.exe"><img src="docs/images/get-windows.svg" width="208" height="54" alt="Download Echo for Windows (x64)"></a>
</p>

<p align="center">
  <a href="https://echo-downloads.magicv.art/latest/Echo-macos-x86_64.dmg">Download for Intel Mac</a> ·
  <a href="#installation">Installation</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#files-and-backups">Files and backups</a> ·
  <a href="#run-from-source">Run from source</a>
</p>

<p align="center">
  <a href="docs/images/document-en.png" title="Document · Welcome to Echo"><img src="docs/images/document-en.png" width="56%" alt="The Welcome to Echo document with a Saturday plan, a packing list, and a callout"></a>
  <a href="docs/images/whiteboard-en.png" title="Whiteboard · Weekend Walk"><img src="docs/images/whiteboard-en.png" width="42%" alt="The Weekend Walk whiteboard with four connected stops and three illustrated sticky notes"></a>
</p>

## Features

- **Organize documents and whiteboards together.** Write an itinerary and sketch the route in the same space. Stack spaces above notes in the sidebar or give each its own column. Drag pages to reorder them or move them between spaces.
- **Write in Markdown.** Type `/` to find tables, checklists, code blocks, Mermaid diagrams, and LaTeX formulas. Search the menu in English, Chinese, or pinyin. Use the outline to jump between headings and fold sections as you write.
- **Sketch and rearrange ideas.** Draw freehand or add shapes, sticky notes, and images. Connect two shapes with an arrow and it follows them as you move them. Select an object to adjust its stroke, fill pattern, and roughness in the left panel. Select several to group, align, or space them evenly.
- **Find and recover pages.** Search across page titles and text. On a whiteboard, press `⌘ F` or `Ctrl + F` to find text on the canvas. Restore deleted pages from **Settings → Trash**.

## Installation

| Platform | Requirements | Installation |
| --- | --- | --- |
| macOS | macOS 13 or later | Download the DMG for [Apple Silicon](https://echo-downloads.magicv.art/latest/Echo-macos-arm64.dmg) or [Intel](https://echo-downloads.magicv.art/latest/Echo-macos-x86_64.dmg). Drag `Echo.app` into Applications. Once the copy finishes, eject the disk image and open Echo from Applications. |
| Windows | Windows 10 version 1809 or later, or Windows 11, on x64 with a DX12 or Vulkan graphics driver | Run the [Windows installer](https://echo-downloads.magicv.art/latest/Echo-windows-x64-setup.exe). Select **Open Echo** on the last screen. You can open it later from the Start menu. |

Release builds check for updates automatically. When an update is available, click the download button in the sidebar and restart Echo after verification. Use **Settings → Software updates** to check manually or turn off routine checks.

### Security warnings on first launch

Echo v0.0.9 uses an ad hoc signature on macOS and has not been notarized by Apple. The Windows installer has no Authenticode signature. On first launch, your system may warn that it cannot verify the developer or recognize the app.

Use the official download links above and check the file against **SHA256SUMS** for [the version you downloaded](https://github.com/JOYCEQL/Echo/releases). **Stop if the checksum differs or your system reports malware or a damaged file.**

#### macOS

1. Drag `Echo.app` into Applications and double-click it once. If macOS cannot verify the developer, dismiss the alert.
2. Open **System Settings → Privacy & Security**. Scroll down to **Security**, find the message about Echo, and click **Open Anyway**.
3. Authenticate if prompted and confirm **Open**. Button labels may vary by macOS version. See [Apple’s guide to opening apps safely](https://support.apple.com/en-us/102445).

**Optional Terminal method**

Use this only after verifying the download and reviewing [how macOS quarantine works](https://developer.apple.com/forums/thread/813858). These commands remove the quarantine attribute from Echo and its contents, skipping the Gatekeeper check triggered by that attribute. They cannot repair a damaged file or an invalid signature. If you installed Echo elsewhere, adjust the path on both lines.

```sh
xattr -dr com.apple.quarantine "/Applications/Echo.app" &&
open "/Applications/Echo.app"
```

If `xattr` reports `Permission denied` and you administer this Mac, use the following commands instead. Enter your administrator password when prompted. Terminal does not display characters as you type.

```sh
sudo xattr -dr com.apple.quarantine "/Applications/Echo.app" &&
open "/Applications/Echo.app"
```

#### Windows

1. Double-click the Echo installer. If SmartScreen displays “Windows protected your PC,” select **More info**.
2. Check the filename. Once you confirm it is the Echo installer you verified, select **Run anyway** and follow the installation wizard.
3. If **Run anyway** is unavailable, device policies or Windows Smart App Control may prevent installation. Contact your administrator and see [Microsoft’s guide to SmartScreen reputation](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation).

Leave Gatekeeper, SmartScreen, and antivirus protection enabled. Echo uses Minisign to verify in-app updates. This check does not replace platform code signing or Apple notarization.

## Quick start

When you open a new library, choose your language, then select **Light**, **Dark**, or **Follow system**. Preview the six sidebar colors in the two-column layout and click **Enter Echo** to open **Welcome to Echo**. Use the lower corners to replay the intro or mute the music. Click **Skip** or press Esc to go straight to the welcome document.

New libraries start with two columns, with Spaces above Notes in the sidebar. Click the layout button at the top of the sidebar to switch to three columns. Choose from six colors in **Settings → Appearance → Sidebar color**. The default is Apricot.

If you opened Echo from the Mac disk image, quit the app, drag Echo.app to Applications, and open it from there. You’ll still see the intro if you left the welcome page open without dismissing its shortcuts.

In an existing library or an earlier release, use **Settings → Appearance → Language** to switch languages. Page titles and content stay in their original language. The examples in your installed release may differ from the screenshots.

1. **Edit a plan.** In a new library, open **Welcome to Echo** in the **Work** space. Change the plan for Saturday. On a new line, type `[]` followed by a space to add a packing task.
2. **Rearrange the route.** Open **Weekend Walk**. Press `V` and drag a stop, then double-click its label to rename it. Press `H` to pan and pinch on a trackpad to zoom. Click **Fit drawing** in the lower-right corner to see the whole route.
3. **Start your own page.** Click **+** in the upper right to create a page, or press `⌘ N` on macOS or `Ctrl + N` on Windows. Choose **Document** or **Whiteboard**.

## Files and backups

| Task | How to do it |
| --- | --- |
| Read a Markdown file | Drop a `.md` or `.markdown` file into the window to read it. Press Esc to return. The file and its images stay out of your library. |
| Import a file | Select a space and click the folder icon beside **New page** to import Markdown or Excalidraw. You can also drop `.excalidraw` files into the window to import them. |
| Share a document | Export Markdown from the page menu. If Echo creates a matching `.assets` folder, send it with the file. |
| Share a whiteboard | Export an editable `.excalidraw` file or a PNG or SVG image. To export part of a board, select the objects and right-click the selection. |

Echo supports common Excalidraw shapes, text, images, frames, and arrow bindings. Sticky notes export as colored rectangles with text. Fonts, strokes, and arrow attachment points may look slightly different in other editors.

**To back up your library**, open its folder from **Settings → Local data**, quit Echo, and copy the entire folder, including the hidden `.echo/` directory. Documents live in `Documents/` and images in `images/`. Each whiteboard in `Boards/` has a pair of files with the same base name, one ending in `.md` and the other in `.board.json`. Keep both.

The default library folder is `~/Library/Application Support/Echo/` on macOS and `%LOCALAPPDATA%\Echo\` on Windows. The [usage and backup guide (in Chinese)](./docs/guide.md) covers more shortcuts and how to migrate documents from an older SQLite library.

## Run from source

Echo uses Rust and [Rune](https://github.com/anomalyco/rune). The [toolchain file](./rust-toolchain.toml) pins the Rust version. Install [rustup](https://rustup.rs/), then install the build tools for your platform.

- **macOS** — Xcode Command Line Tools
- **Windows** — Visual Studio Build Tools with the **Desktop development with C++** workload and the Windows SDK

Run the following command from the repository root to launch a local build.

```sh
cargo run --release --locked
```

Local builds use the same library as the installed app by default. To try a build separately, set `ECHO_DATA_DIR` to an empty directory before launching it.

Run the tests with `cargo test --locked`. Maintainers can run **Prepare release** on `main` in GitHub Actions to choose a version increment and create a release tag. See the [release workflow (in Chinese)](./packaging/UPDATES.md#从标签自动发版).

---

<p align="center">
  <a href="./LICENSE">AGPL-3.0-only</a> ·
  <a href="./THIRD_PARTY.md">Third-party notices</a> ·
  <a href="./packaging/UPDATES.md">Packaging and updates (Chinese)</a> ·
  <a href="https://echo-downloads.magicv.art/latest/Echo-source.tar.gz">Source for the latest release</a>
</p>
