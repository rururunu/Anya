<p align="center">
  <img src="./public/mascot/anya-app-icon.png" alt="Anya" width="96" height="96" />
</p>

<h1 align="center">Anya</h1>

<p align="center"><strong>随时唤出的 Windows AI 助手</strong></p>
<p align="center">提问 · 编写代码 · 处理文档</p>

<p align="center">
  <a href="./README.md">English</a> &nbsp;·&nbsp; 简体中文
  &nbsp;·&nbsp; <a href="https://github.com/rururunu/Anya/releases">GitHub</a>
  &nbsp;·&nbsp; <a href="https://gitcode.com/GuoLvaita/Anya/releases">GitCode</a>
  &nbsp;·&nbsp; <a href="./docs/README.zh-CN.md">使用文档</a>
</p>

<p align="center"><sub>Windows 10 / 11 &nbsp;·&nbsp; v0.3.8 &nbsp;·&nbsp; MIT</sub></p>
<p align="center"><sub>English · 简体中文 · 日本語 · Русский · Deutsch · Français · 한국어</sub></p>

---

## 能做什么

| 功能           | 用途                                                                                                                                           |
| -------------- | ---------------------------------------------------------------------------------------------------------------------------------------------- |
| **随时提问**   | 连按两次 Alt 唤出悬浮窗，可附加文件或图片。弹窗取得焦点前会采集选中文字。                                                                      |
| **处理项目**   | 管理工作区与会话，执行任务并审查变更。每个定时任务有自己的对话。                                                                               |
| **个性化设置** | 设置本地资料和头像，查看用量活动，编辑主题，并导入或导出资料、设置和 API Key。                                                                 |
| **处理文档**   | 生成、读取、转换与渲染 Word、Excel、PowerPoint，并以卡片交付。Office 引擎在首次使用时下载。                                                    |
| **选择模型**   | 配置 DeepSeek、OpenAI 兼容或 Anthropic 兼容的对话服务商。生图使用单独的服务商。                                                                |
| **操控桌面**   | 让 Anya 操作 Windows 应用或浏览器。会改变桌面的操作遵循当前审批策略。                                                                          |
| **使用终端**   | 每个对话在工作台侧栏有自己的 PowerShell。收起侧栏后，该会话继续运行。                                                                          |
| **扩展工具**   | 从 MCP 的「内置」页连接 GitHub 或 Notion，也可使用技能、插件和按需启用的 OpenCLI。                                                             |
| **手机连接**   | 从手机发起任务、收取文件，点按完成通知查看回复。定时任务对话可在手机首页单独查看。[Android Companion](https://github.com/rururunu/AnyaAndroid) |

DeepSeek 模型默认使用原生集成的 dsh 核心工具与提示词，并保留已启用的 Anya 插件、MCP 工具和插件管理，同时记录缓存用量、响应耗时和重试信息。其他模型使用 Anya 通用工具集。打开生图标签后，DeepSeek 这一轮只进行图像生成。详细说明见 [DeepSeek 链路](./docs/deepseek-harness.zh-CN.md)。

## v0.3.8 中断续跑、子任务与图表

应用异常退出后，工作台会自动继续被中断的普通对话。你主动停止的回复末尾会出现 **继续任务**，从已保存的进度接着做。定时任务对话和子 Agent 对话不会自动续跑。

普通 Agent 用统一的 `subagent` 派出子任务，可指定 Explore、Plan、Analyze、Research、Review 或 general-purpose。只读子任务可以在后台运行，主对话继续工作，完成后自动送回结果。一次最多 10 个。DeepSeek dsh 的 `subagent` 同样立即返回，完成后再通知主对话。

对话里的图表卡片会显示摘要数值。简单柱状图用轻量绘制，其余图表可下载图片。选中一段对话文字后，可以点 **添加到对话**。等待后台终端任务时，执行过程会显示目标和已等待时间。

急速模式仍是实验开关：点击输入框权限图标右侧的闪电，或打开 **设置 → 代理 → 能力 → 急速模式**。详见[急速模式](./docs/fast-mode.zh-CN.md)。

## 开始使用

连接 Notion 时，打开 **设置 → MCP → 内置 → Notion → 连接**，在浏览器里完成授权后回到 Anya。工具列表加载完成后，页面会显示已连接和可用工具数。重新连接时可复用已保存的授权。

连按 Alt 会在弹窗取得焦点前采集选中文字，并以紧凑的行内标签显示。Chrome 和 Edge 可选安装[浏览器选区桥接](./browser-extension/README.zh-CN.md)，用于获取网页选区和来源 URL。

**个人资料**展示本机用量，并可导入或导出资料、设置和 API Key。导出文件包含敏感信息，请妥善保管。**删除**可以只清除资料，也可以清除本地数据与设置并恢复初始状态。

输入栏右侧可以切换模型和思考强度。窗口较窄时，这些控件会收起文字，只显示图标。弹窗与工作台中，`#` 提示技能、插件或 MCP，`@` 提示工作区文件，`/` 提示命令，其中包括生图标签。编辑已发送的消息时也有这些提示。设置在工作台中打开。发现新版本后，可从侧栏或 **设置 → 关于** 查看版本说明，再安装。

1. 从 [GitHub Releases](https://github.com/rururunu/Anya/releases) 或 [GitCode Releases](https://gitcode.com/GuoLvaita/Anya/releases) 下载 Windows x64 MSI。应用先检查 GitCode，请求失败时再使用 GitHub。
2. 打开 **设置**，添加对话服务商并填写凭据。首次启动会引导填写服务商、输入栏、快捷键和工作区。可在 **设置 → 关于** 再次打开引导。
3. 在工作台开始对话，或连按两次 **Alt** 唤出悬浮窗。

工作台对话有三种版式：**工作**、**聊天**和**流**。工作是任务布局，聊天使用较窄的栏宽，流把输入栏留在对话里。Office 和 Deno 在功能需要时下载。**设置 → 组件**可以提前下载，也可以关闭 Office 引擎。

备用快捷键：<kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Space</kbd>。

对话以 **Agent** 运行。希望该对话的每条消息都生成图片时，在输入栏加上**生图**标签。生图模型在 **设置 → 生图** 中单独配置。以前保存为询问或计划模式的对话会以 Agent 打开。

权限与生图标签相互独立。批准只允许这一次操作，不能提高只读对话的权限。

| 范围       | 允许的操作                                                            |
| ---------- | --------------------------------------------------------------------- |
| 只读       | 禁止修改文件和任意 Shell 命令。                                       |
| 工作区可写 | 允许修改工作区内的文件；执行 Shell 命令或访问工作区外路径前需要批准。 |
| 完全访问   | 跳过这些审批提示，仍保留命令安全规则。                                |

工作台与弹窗打开或重新获得焦点时，会恢复尚未回答的问题和审批。成功的代码读取显示为可展开的语法高亮卡片。点击文件名，可在侧栏定位并高亮读取过的行。侧栏可以自动换行。文件已经变化时，读取快照仍然保留，也可以打开当前文件对照。详见[权限与代码预览](./docs/permissions-and-preview.zh-CN.md)。

差异侧栏把变更文件排成连续列表。文件树用于跳转；空间不足时会收起，也可以手动切换。流式回复和较长的差异列表会延后非必要渲染，让 Agent 运行时界面保持响应。

Office 的排版、转换和公式结果需要按每个文件检查。部分搜索和扩展功能需要额外配置。详见 [Office 工作流](./docs/office.zh-CN.md)、[电脑操控](./docs/computer-use.zh-CN.md) 与 [插件说明](./docs/plugin-system.zh-CN.md)。

## 数据与隐私

设置、凭据和聊天记录保存在这台电脑上。发送消息时，消息文本和附带上下文会传给已配置的模型服务商。搜索、远程 MCP 和手机配对也会发送这些功能所需的数据。手机可以在局域网配对，也可以通过 Cloudflare 隧道配对。

自定义背景图片以本地文件保存，设置只记录路径。导出便携资料时会带上仍可读取的图片。

## 开发

需要 Node.js 20+、pnpm、Rust stable、Visual Studio C++ Build Tools 和 WebView2。

```bash
pnpm install
pnpm tauri:dev
```

发布带桌面版 Gmail 连接的构建时，在编译 Rust 前设置 `ANYA_GOOGLE_DESKTOP_CLIENT_ID`。如果 Google 为该桌面客户端分配了密钥，同时设置 `ANYA_GOOGLE_DESKTOP_CLIENT_SECRET`。在同一个 Google Cloud 项目中启用 Gmail MCP，把桌面 OAuth 客户端标为 AI 代理，并允许需要授权的用户使用。没有客户端 ID 的构建会显示当前版本尚未开通 Google 登录。Gmail 用于识别旧版本保存的连接；当前内置目录列出的是 GitHub 和 Notion。[Google 配置说明](https://developers.google.com/workspace/gmail/api/guides/configure-mcp-server)

<details>
<summary>检查与打包命令</summary>

```bash
pnpm check
cd src-tauri
cargo test --lib
cd ..
pnpm tauri:build
```

`pnpm tauri:build` 会准备 Office 和 Deno 组件，然后构建前端和签名后的 MSI。见[发布与更新](./docs/release.zh-CN.md)。

</details>

技术栈：**Tauri 2 + Vue 3 + TypeScript + Rust**。

## 文档

- [文档索引](./docs/README.zh-CN.md)
- [技术架构](./docs/architecture-overview.zh-CN.md)
- [急速模式](./docs/fast-mode.zh-CN.md)
- [DeepSeek 链路](./docs/deepseek-harness.zh-CN.md)
- [Office 工作流](./docs/office.zh-CN.md)
- [文件交付](./docs/file-delivery.zh-CN.md)
- [浏览器选区桥接](./browser-extension/README.zh-CN.md)
- [电脑操控与终端](./docs/computer-use.zh-CN.md)
- [OpenCLI](./docs/opencli.zh-CN.md)
- [插件开发](./docs/plugin-system.zh-CN.md)
- [自定义主题](./docs/themes.zh-CN.md)
- [发布与更新](./docs/release.zh-CN.md)

IDE 上下文插件：[VS Code](https://marketplace.visualstudio.com/items?itemName=Anya.anya-ide-context) · [IntelliJ Platform](https://plugins.jetbrains.com/plugin/33163-anya-ide-context)。

## 许可与致谢

采用 [MIT 许可证](./LICENSE)。第三方许可见 [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md)。

感谢 [DeepSeek Harness](https://github.com/deepseek-ai/deepseek-harness) 提供的 Windows 电脑操控助手、[OpenCLI](https://github.com/jackwener/OpenCLI) 以及本项目使用的开源工具与素材。
