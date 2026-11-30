# Windows MSI 构建、首次安装与更新

Anya 的 Windows x64 版本发布一个 MSI 主安装包，以及按需下载的 Office 和 Deno 组件。维护者手动构建、签名并发布。用户可以在**设置 → 关于**或工作台侧栏查看发布说明和更新进度。

## 一键打包

在已配置构建环境和签名私钥的 Windows 电脑上，双击仓库根目录的 [pack-release.cmd](../pack-release.cmd)，输入本次更新说明并按 Enter。也可以在仓库根目录用 PowerShell 传入说明。

```powershell
.\pack-release.ps1 -Notes '修复工作台搜索，优化文档预览。'
```

脚本根据本地 Git 标签和已有的 `release/v版本号/` 目录选择版本。如果当前版本已用过，就把最高版本的最后一位加一。例如已有 `v0.3.2` 时，下次生成 `release/v0.3.3/`。如果已提前把项目版本调高，脚本使用该版本。成功后，项目的四处版本号会同步更新。

上传新版本目录中的所有文件即可，包括 MSI、签名、`latest.json`、Office 和 Deno 组件，以及生成的差分包和签名。脚本同时更新 `release/latest.json`，方便发布到 GitCode 的 `latest` 标签。

## 首次安装和以后升级用哪个包？

**从 0.3.2 起，首次安装和以后升级共用同一种精简 MSI。** 每个版本只发布一个主安装包。下表使用 0.3.2 的 Windows x64 实测体积。

| 使用场景                   | 怎么安装                                                                | 需要下载什么                                                                                           |
| -------------------------- | ----------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------ |
| 新电脑首次安装             | 直接运行 `Anya_0.3.2_x64.msi`                                           | 主程序 79.59 MiB。首次使用依赖 Office 或 Deno 的功能时，应用再下载缺少的组件。                         |
| 希望提前备齐组件供离线使用 | 安装同一个 MSI，再联网打开 **设置 → 组件 → 立即下载**，等待两个组件就绪 | 全新机器额外下载 Office 105.75 MiB 和 Deno 42.63 MiB。加上 MSI 合计约 228 MiB。                        |
| 已安装 0.3.1 旧版大包      | 直接用应用内更新，或运行新版 MSI 覆盖升级。保留旧安装直到升级完成。     | 下载 79.59 MiB 的主包。安装器保留可复用的旧文件，应用校验后使用。完整的 0.3.1 安装可离线迁移两个组件。 |
| 已安装 0.3.2 或更高版本    | 继续用应用内更新                                                        | 有匹配基线和补丁时下载差分包，否则下载目标版本的精简 MSI。已安装且内容匹配的组件继续复用。             |

新电脑上的首次组件下载需要能访问对应版本的发布附件。仅把 MSI 拷到完全离线的新电脑，只包含主程序及其随包资源。请在断网前完成组件下载。

## 在 Windows 上构建 MSI

在 Windows x64 上安装 Visual Studio C++ Build Tools（选择“使用 C++ 的桌面开发”和 Windows SDK）、Rust 的 MSVC 工具链和 WebView2 Runtime。本项目 0.3.2 构建使用 Node.js 24.14.0、pnpm 10.18.1 和 Rust 1.96.0。首次构建需联网获取依赖和打包工具。[Windows 构建环境](https://v2.tauri.app/start/prerequisites/#windows)

1. 在仓库根目录打开 PowerShell。运行以下命令安装锁文件指定的依赖。

   ```powershell
   pnpm install --frozen-lockfile
   ```

2. 准备与应用更新公钥匹配的现有签名私钥。构建脚本会依次查找 `%USERPROFILE%\.tauri\anya.key` 和 `%USERPROFILE%\.tauri\aaai.key`。如果私钥保存在其他位置，可设置 `TAURI_SIGNING_PRIVATE_KEY_PATH` 指向该文件。加密私钥还需提供对应的 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`。[Tauri 更新签名说明](https://v2.tauri.app/plugin/updater/#signing-updates)

3. 构建当前版本。脚本会准备 Office 和 Deno、生成组件 ZIP、构建前端和 Rust 程序，然后打包并签名。

   ```powershell
   pnpm tauri:build
   Get-ChildItem .\src-tauri\target\release\bundle\msi\
   ```

   以 0.3.2 为例，安装文件是 `Anya_0.3.2_x64.msi`，更新签名是同目录的 `Anya_0.3.2_x64.msi.sig`。两个组件 ZIP 位于 `release/components/`。

## 准备发布附件

发布**新版本**时，先同步修改 `package.json`、`src-tauri/tauri.conf.json` 以及 `src-tauri/Cargo.toml` 和 `src-tauri/Cargo.lock` 中 `peek` 的版本号，再构建该版本。MSI 构建完成后，用与构建版本相同的标签生成上传目录。以下命令对应 0.3.2。

```powershell
pnpm release:json --tag v0.3.2 --notes "缩小桌面更新包，Office 和 Deno 支持按需下载。"
```

构建会将 MSI 和 Tauri 签名写入 `src-tauri/target/release/bundle/msi/`。发布脚本生成 `release/latest.json`，将 MSI 签名文件的内容写入清单，再把需要上传的文件集中放入 `release/v0.3.2/`。

| 上传文件                                                     | 用途                                      |
| ------------------------------------------------------------ | ----------------------------------------- |
| `Anya_0.3.2_x64.msi` 和 `.msi.sig`                           | 首次安装、旧版升级及差分失败回退          |
| `Anya-office-win32-x64-<hash>.zip`                           | Office 文档库、渲染引擎和专用 Node 运行时 |
| `Anya-deno-win32-x64-<hash>.zip`                             | Deno 运行时                               |
| `latest.json`                                                | 版本号、发布说明、MSI 地址和签名          |
| 生成时上传 `Anya_<旧版>_to_<新版>_x64.delta` 和 `.delta.sig` | 供持有匹配基线的客户端差分升级            |

### 差分更新

0.3.1 及更早版本会下载 0.3.2 的精简 MSI 整包。0.3.2 是后续差分更新的第一个基线。请保留实际对外发布的 MSI 原件及签名，与后续版本的构建产物放在同一目录。生成后续稳定版时，脚本从本地 0.3.2 及以上、有签名文件的旧 MSI 中选取版本号最高的一个作为基线。也可在 `pnpm release:json` 后添加 `--previous-msi <已发布的MSI路径>` 指定基线。

差分包节省的体积低于 10%，或生成超过五分钟时，发布脚本会省略差分包。客户端先核验补丁签名和基线哈希，再重建并验证目标 MSI 签名。基线缺失、补丁不适用或验证失败时会下载目标版本的精简 MSI 整包。下载源支持 HTTP Range 时，重启应用后可以继续下载。

## 上传到 GitCode 和 GitHub

1. 将版本目录中的**所有文件**以原文件名上传至 GitCode 和 GitHub 的同名版本标签，例如 `v0.3.2`。每个版本都要上传两个组件 ZIP，即使其内容与上一版相同。需要首次下载组件的客户端会访问自己安装的应用版本对应的标签。[GitCode 发布页](https://gitcode.com/GuoLvaita/Anya/releases) · [GitHub 发布页](https://github.com/rururunu/Anya/releases)
2. 两端的版本附件可下载后，将 GitHub 版本发布为最新稳定版，并将相同的 `latest.json` 上传到 GitCode 的 `latest` 发布。客户端先检查 GitCode，请求失败时再检查 GitHub。[GitCode 更新清单](https://gitcode.com/GuoLvaita/Anya/releases/download/latest/latest.json) · [GitHub 更新清单](https://github.com/rururunu/Anya/releases/latest/download/latest.json)
3. 核对两个清单中的版本号，确认两端的 MSI 和组件链接均可下载。在上一版中打开**设置 → 关于**检测并安装更新，再在全新安装上打开**设置 → 组件 → 立即下载**，验证 Office 和 Deno 的首次下载。

[Office 文档工作流](./office.zh-CN.md) · [English](./release.md)
