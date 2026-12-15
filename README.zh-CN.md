<p align="center">
  <img src="./public/mascot/anya-app-icon.png" alt="Anya" width="96" height="96" />
</p>

<h1 align="center">Anya</h1>

<p align="center"><strong>随时唤出的 Windows AI 助手</strong></p>
<p align="center">提问 · 编写代码 · 处理文档</p>

<p align="center">
  <a href="./README.md">English</a> &nbsp;·&nbsp; 简体中文
  &nbsp;·&nbsp; <a href="../../releases">下载安装</a>
  &nbsp;·&nbsp; <a href="./docs/README.zh-CN.md">使用文档</a>
</p>

<p align="center"><sub>Windows 10 / 11 &nbsp;·&nbsp; v0.3.1 &nbsp;·&nbsp; MIT</sub></p>

---

## 能做什么

| 功能           | 用途                                                                                                                                           |
| -------------- | ---------------------------------------------------------------------------------------------------------------------------------------------- |
| **随时提问**   | 双击 Alt 唤出悬浮窗，附加文件或图片。                                                                                                          |
| **处理项目**   | 管理工作区与会话，读取代码、执行任务、审查变更。                                                                                               |
| **个性化设置** | 设置本地资料和头像，查看用量活动，并导入或导出个人资料。                                                                                       |
| **处理文档**   | 生成、读取、转换与渲染 Word / Excel / PPT，通过卡片交付文件。                                                                                  |
| **选择模型**   | 配置 DeepSeek、OpenAI 兼容或 Anthropic 兼容服务商。                                                                                            |
| **操控桌面**   | 让 Anya 操作 Windows 应用或浏览器。会改变桌面的操作遵循当前审批策略。                                                                          |
| **使用终端**   | 在工作台侧栏打开本地 PowerShell。收起侧栏后会话继续运行。                                                                                      |
| **扩展工具**   | 从 MCP 的「内置」页连接 GitHub 或 Notion，也可使用技能、插件和按需启用的 OpenCLI。                                                             |
| **手机连接**   | 从手机发起任务、收取文件，点按完成通知查看回复。定时任务对话可在手机首页单独查看。[Android Companion](https://github.com/rururunu/AnyaAndroid) |

DeepSeek 模型使用原生集成的 dsh 核心工具与提示词，同时保留已启用的 Anya 插件、MCP 工具和插件管理能力，并记录缓存用量、响应耗时和重试信息。其他模型使用 Anya 通用工具集。详细说明见 [DeepSeek 链路](./docs/deepseek-harness.zh-CN.md)。

## 开始使用

连接 Notion 时，打开 **MCP → 内置 → Notion → 连接**，在浏览器里完成授权后回到 Anya。工具列表加载完成后，页面会显示「已连接」和可用工具数。重新连接时可复用已保存的授权。

Alt+Alt 会在弹窗取得焦点前采集选中文字，并以紧凑的行内标签显示引用。Chrome / Edge 可选安装[浏览器选区桥接](./browser-extension/README.zh-CN.md)，增强网页选区和来源 URL 的获取。

**个人资料**设置页会展示本机用量统计，并支持迁移个人资料、设置和 API Key。导出的文件包含敏感信息，请妥善保管。个人资料操作中也提供恢复出厂设置。

输入栏右侧可以切换模型和思考强度；窗口较窄时，部分操作会收起文字，仅显示图标。弹窗与工作台可用 `#` 选择技能、插件或 MCP，`@` 选择工作区文件，`/` 查看命令；编辑已发送消息时也有这些提示。发现新版本后，可从工作台侧栏或 **设置 → 关于** 查看版本说明，再选择安装。

1. 从 [Releases](../../releases) 下载并安装 MSI。
2. 打开 **设置**，添加模型服务商并配置凭据。首次启动还会引导填写服务商、输入栏、快捷键和工作区。可在 **设置 → 关于** 再次打开引导。
3. 在工作台开始对话，或双击 **Alt** 唤出悬浮窗。

工作台对话有三种版式：**工作**、**聊天**和**流**。工作是任务布局，聊天使用较窄的栏宽，流把输入栏留在对话里。**设置 → 组件**可以关闭 Office 引擎。

备用快捷键：<kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Space</kbd>。

| 模式  | 用途                                 |
| ----- | ------------------------------------ |
| Ask   | 只读问答与调研                       |
| Agent | 使用工具完成任务，按审批策略执行操作 |
| Plan  | 先制定计划，批准后再执行写操作       |
| Image | 使用单独配置的生图服务生成图片       |

权限与聊天模式独立：**只读**禁止文件修改和任意 Shell 命令；**工作区写入**允许工作区内的文件编辑，执行 Shell 命令或访问外部路径时需要审批；**完全访问**跳过这些审批提示，仍保留命令安全规则。批准仅允许本次操作，不能覆盖只读限制。

工作台与弹窗打开或恢复焦点时会恢复待回答的问题与审批。成功的代码读取显示为可展开的语法高亮卡片；点击文件名，可在侧栏定位并高亮读取范围。侧栏可切换自动换行；文件已变化时保留读取快照，并可查看当前文件上下文。详见[权限与代码预览](./docs/permissions-and-preview.zh-CN.md)。

差异侧栏连续显示多个文件，文件树用于跳转；空间不足时自动收起文件树，也可手动切换。流式回复与长差异列表会延后非必要渲染，以减少 Agent 运行期间的界面阻塞。

Office 排版、转换和公式结果需按产物检查。部分搜索与扩展功能需要额外配置。详见 [Office 工作流](./docs/office.zh-CN.md)、[电脑操控](./docs/computer-use.zh-CN.md) 与 [插件说明](./docs/plugin-system.zh-CN.md)。

## 数据与隐私

设置、凭据与聊天记录默认保存在本机。发送消息时，消息和附带上下文会传给你配置的模型服务商。启用搜索、远程 MCP、云同步或手机连接后，相关数据也会传给对应服务或设备。

自定义背景图片以本地文件保存，运行时设置只记录路径；导出便携资料时会包含可读取的图片。

## 开发

需要 Node.js 18+、pnpm、Rust stable、Visual Studio C++ Build Tools 和 WebView2。

```bash
pnpm install
pnpm tauri:dev
```

发布桌面版 Gmail 连接时，在编译 Rust 前设置 `ANYA_GOOGLE_DESKTOP_CLIENT_ID`，如 Google 为此桌面客户端分配了密钥，同时设置 `ANYA_GOOGLE_DESKTOP_CLIENT_SECRET`。发布方需在同一个 Google Cloud 项目启用 Gmail MCP、将桌面 OAuth 客户端标为 AI 代理，并为目标用户开放授权。缺少客户端 ID 的构建会显示「当前版本尚未开通 Google 登录」。[Google 配置说明](https://developers.google.com/workspace/gmail/api/guides/configure-mcp-server)

<details>
<summary>检查与打包命令</summary>

```bash
pnpm check
cd src-tauri
cargo test --lib
cd ..
pnpm tauri:build
```

</details>

技术栈：**Tauri 2 + Vue 3 + TypeScript + Rust**。

## 文档

- [文档索引](./docs/README.zh-CN.md)
- [技术架构](./docs/architecture-overview.zh-CN.md)
- [DeepSeek 链路](./docs/deepseek-harness.zh-CN.md)
- [Office 工作流](./docs/office.zh-CN.md)
- [文件交付](./docs/file-delivery.zh-CN.md)
- [浏览器选区桥接](./browser-extension/README.zh-CN.md)
- [电脑操控与终端](./docs/computer-use.zh-CN.md)
- [插件开发](./docs/plugin-system.zh-CN.md)
- [发布与更新](./docs/release.zh-CN.md)

IDE 上下文插件：[VS Code](https://marketplace.visualstudio.com/items?itemName=Anya.anya-ide-context) · [IntelliJ Platform](https://plugins.jetbrains.com/plugin/33163-anya-ide-context)。

## 许可与致谢

采用 [MIT 许可证](./LICENSE)。第三方许可见 [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md)。

感谢 [DeepSeek Harness](https://github.com/deepseek-ai/deepseek-harness) 提供的 Windows 电脑操控助手、[OpenCLI](https://github.com/jackwener/OpenCLI) 以及本项目使用的开源工具与素材。
