<p align="center">
  <img src="./public/mascot/anya-app-icon.png" alt="Anya" width="96" height="96" />
</p>

<h1 align="center">Anya</h1>

<p align="center"><strong>Your Windows AI assistant, one shortcut away</strong></p>
<p align="center">Questions · Code · Documents</p>

<p align="center">
  English &nbsp;·&nbsp; <a href="./README.zh-CN.md">简体中文</a>
  &nbsp;·&nbsp; <a href="https://github.com/rururunu/Anya/releases">GitHub</a>
  &nbsp;·&nbsp; <a href="https://gitcode.com/GuoLvaita/Anya/releases">GitCode</a>
  &nbsp;·&nbsp; <a href="./docs/README.md">Documentation</a>
</p>

<p align="center"><sub>Windows 10 / 11 &nbsp;·&nbsp; v0.3.8 &nbsp;·&nbsp; MIT</sub></p>
<p align="center"><sub>English · 简体中文 · 日本語 · Русский · Deutsch · Français · 한국어</sub></p>

---

## What it does

| Feature                 | What you can do                                                                                                                                                                              |
| ----------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Ask anywhere**        | Double-tap Alt to open the overlay with files or images. Selected text is captured before the overlay takes focus.                                                                           |
| **Work on projects**    | Organize workspaces and chats, run tasks, and review changes. Each scheduled task keeps its own conversation.                                                                                |
| **Personalize Anya**    | Set a local profile and avatar, review usage activity, edit themes, and import or export your profile, settings, and API keys.                                                               |
| **Handle documents**    | Generate, read, convert, and render Word, Excel, and PowerPoint, then deliver them as cards. The Office engine downloads on first use.                                                       |
| **Choose your model**   | Configure DeepSeek, OpenAI-compatible, or Anthropic-compatible chat providers. Image generation uses its own provider.                                                                       |
| **Operate the desktop** | Ask Anya to use a Windows app or browser. Changes follow the current approval policy.                                                                                                        |
| **Use a terminal**      | Each chat has its own PowerShell in the workbench sidebar. Hiding the sidebar leaves that session running.                                                                                   |
| **Extend your tools**   | Connect GitHub or Notion from the built-in MCP catalog. Skills, plugins, and optional OpenCLI are also available.                                                                            |
| **Connect your phone**  | Start a task on Android, receive its files, and open the reply from the completion notification. Scheduled chats have their own tab in [Companion](https://github.com/rururunu/AnyaAndroid). |

By default, DeepSeek models use natively integrated dsh core tools and prompts, and keep enabled Anya plugin tools, MCP tools, and plugin management. Cache usage, response timing, and retries are recorded. Other models use Anya's general tool set. With the image tag on, a DeepSeek turn is limited to image generation. See [DeepSeek integration](./docs/deepseek-harness.md).

## Interrupted tasks, subagents, and charts in v0.3.8

If the app exits while a regular chat is still running, the workbench continues that turn after restart. A reply you stopped yourself shows **Continue task** at the end, and Anya picks up from the saved progress. Scheduled chats and subagent chats are not resumed automatically.

The ordinary Agent uses one `subagent` tool. It can assign Explore, Plan, Analyze, Research, Review, or general-purpose. Read-only children can run in the background while the parent keeps working, and their results return automatically. A call can start up to 10 children. DeepSeek dsh `subagent` also returns immediately and notifies the parent when the child finishes.

Chart cards show a summary value. Simple bar charts use a light drawing, and other charts can download an image. Select text in a conversation and choose **Add to conversation**. While a background terminal task is waiting, the execution history shows the target and how long it has waited.

Fast mode remains an experimental switch: click the lightning bolt next to the permission icon, or use **Settings → Agent → Capabilities → Fast mode**. See [Fast mode](./docs/fast-mode.md).

## Get started

To connect Notion, open **Settings → MCP → Built-in → Notion → Connect** and authorize Anya in the browser. After the tool list loads, Anya shows that the server is connected and how many tools are available. A later reconnect can reuse the saved authorization.

Alt+Alt captures selected text before the overlay takes focus and shows it as a compact inline tag. Chrome and Edge can optionally use the [Selection Bridge](./browser-extension/README.md) for webpage selections and source URLs.

**Profile** shows local usage and can import or export your profile, settings, and API keys. Treat an export as sensitive. **Delete** can remove profile information only, or clear local data and settings and restore the initial state.

The composer keeps model and thinking controls on the right. On a narrow window those controls collapse to icons. In the overlay and the workbench, `#` suggests skills, plugins, and MCP servers, `@` suggests workspace files, and `/` suggests commands, including the image tag. The same suggestions appear while editing a sent message. Settings open in the workbench. When an update is available, open it from the sidebar or **Settings → About**, read the notes, then install.

1. Download the Windows x64 MSI from [GitHub Releases](https://github.com/rururunu/Anya/releases) or [GitCode Releases](https://gitcode.com/GuoLvaita/Anya/releases). The app checks GitCode first and uses GitHub if that request fails.
2. Open **Settings**, add a chat provider, and enter its credentials. The first launch walks through the provider, composer, shortcut, and workspace. Replay that tour from **Settings → About**.
3. Start a chat in the workbench, or double-tap **Alt** to open the overlay.

The workbench has three conversation layouts: **Work**, **Chat**, and **Stream**. Work is the task layout, Chat uses a narrower column, and Stream keeps the composer in the thread. Office and Deno download when a feature needs them. **Settings → Components** can download them ahead of time or turn the Office engine off.

Fallback shortcut: <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Space</kbd>.

Conversation runs as **Agent**. Add the **Image** tag when every message in that chat should generate a picture. Image models are configured under **Settings → Image**. Chats saved from the earlier Ask or Plan modes open as Agent.

Permissions are separate from the image tag. Approving a request allows that operation once. Approval cannot raise a Read-only chat.

| Scope           | What it allows                                                                                          |
| --------------- | ------------------------------------------------------------------------------------------------------- |
| Read-only       | Blocks file changes and arbitrary shell commands.                                                       |
| Workspace-write | Allows edits inside the workspace, and asks before each shell command or access outside that workspace. |
| Full-access     | Skips those approval prompts. Command safety rules still apply.                                         |

The workbench and overlay restore pending questions and approvals when opened or focused. A successful code read appears as an expandable, syntax-highlighted card. Click the filename to open a sidebar on the lines that were read. The sidebar can wrap long lines. If the file has changed, the captured excerpt stays, and the current file can be opened beside it. See [permissions and code preview](./docs/permissions-and-preview.md).

The Diff sidebar lists changed files in one continuous view. Its file tree jumps to a file, collapses when space is tight, and can be toggled by hand. Streaming replies and long diff lists defer work that is not needed yet, so the interface stays responsive while Agent is running.

Check Office layout, conversion, and formula results on each file. Some search and extension features need extra setup. See [Office workflows](./docs/office.md), [computer use](./docs/computer-use.md), and [plugins](./docs/plugin-system.md).

## Data and privacy

Settings, credentials, and chat history stay on this computer. Sending a message sends its text and attached context to the configured model provider. Search, remote MCP, and phone pairing also send the data those features need. A phone can pair on the local network or through a Cloudflare tunnel.

Custom background images are stored as local files. Settings keep the path. A portable export includes images that can still be read.

## Development

Requires Node.js 20+, pnpm, Rust stable, Visual Studio C++ Build Tools, and WebView2.

```bash
pnpm install
pnpm tauri:dev
```

To ship the desktop Gmail connection, set `ANYA_GOOGLE_DESKTOP_CLIENT_ID` before compiling Rust. If Google issued a secret for that desktop client, also set `ANYA_GOOGLE_DESKTOP_CLIENT_SECRET`. In the same Google Cloud project, enable Gmail MCP, mark the desktop OAuth client as an AI agent, and allow the users who should authorize it. A build without the client ID shows that Google sign-in is not enabled in this version. Gmail is recognized for connections saved by older builds; the current built-in catalog lists GitHub and Notion. [Google configuration](https://developers.google.com/workspace/gmail/api/guides/configure-mcp-server)

<details>
<summary>Check and build commands</summary>

```bash
pnpm check
cd src-tauri
cargo test --lib
cd ..
pnpm tauri:build
```

`pnpm tauri:build` prepares the Office and Deno components, then builds the frontend and the signed MSI. See [Releases and updates](./docs/release.md).

</details>

Built with **Tauri 2 + Vue 3 + TypeScript + Rust**.

## Documentation

- [Documentation index](./docs/README.md)
- [Architecture](./docs/architecture-overview.md)
- [Fast mode](./docs/fast-mode.md)
- [DeepSeek integration](./docs/deepseek-harness.md)
- [Office workflows](./docs/office.md)
- [File delivery](./docs/file-delivery.md)
- [Browser Selection Bridge](./browser-extension/README.md)
- [Computer use and terminal](./docs/computer-use.md)
- [OpenCLI](./docs/opencli.md)
- [Plugin development](./docs/plugin-system.md)
- [Custom themes](./docs/themes.md)
- [Releases and updates](./docs/release.md)

IDE context plugins: [VS Code](https://marketplace.visualstudio.com/items?itemName=Anya.anya-ide-context) · [IntelliJ Platform](https://plugins.jetbrains.com/plugin/33163-anya-ide-context).

## License and acknowledgments

Licensed under [MIT](./LICENSE). Third-party notices are in [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md).

Thanks to [DeepSeek Harness](https://github.com/deepseek-ai/deepseek-harness) for the Windows Computer Use helper, [OpenCLI](https://github.com/jackwener/OpenCLI), and the open-source tools and artwork used in Anya.
