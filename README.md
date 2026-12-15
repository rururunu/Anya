<p align="center">
  <img src="./public/mascot/anya-app-icon.png" alt="Anya" width="96" height="96" />
</p>

<h1 align="center">Anya</h1>

<p align="center"><strong>Your Windows AI assistant, one shortcut away</strong></p>
<p align="center">Questions · Code · Documents</p>

<p align="center">
  English &nbsp;·&nbsp; <a href="./README.zh-CN.md">简体中文</a>
  &nbsp;·&nbsp; <a href="../../releases">Download</a>
  &nbsp;·&nbsp; <a href="./docs/README.md">Documentation</a>
</p>

<p align="center"><sub>Windows 10 / 11 &nbsp;·&nbsp; v0.3.1 &nbsp;·&nbsp; MIT</sub></p>

---

## What it does

| Feature                 | What you can do                                                                                                                                                                                |
| ----------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Ask anywhere**        | Double-tap Alt to open the overlay with files or images.                                                                                                                                       |
| **Work on projects**    | Organize workspaces and chats, run tasks, and review changes.                                                                                                                                  |
| **Personalize Anya**    | Set up a local profile and avatar, review usage activity, and import or export profile information.                                                                                            |
| **Handle documents**    | Generate, read, convert, and render Word / Excel / PowerPoint files; deliver them as cards.                                                                                                    |
| **Choose your model**   | Configure DeepSeek, OpenAI-compatible, or Anthropic-compatible providers.                                                                                                                      |
| **Operate the desktop** | Ask Anya to use a Windows app or browser. Changes follow the current approval policy.                                                                                                          |
| **Use a terminal**      | Open local PowerShell in the workbench sidebar. The session stays open when the sidebar is hidden.                                                                                             |
| **Extend your tools**   | Connect GitHub or Notion from the built-in MCP catalog. Skills, plugins, and optional OpenCLI are also available.                                                                              |
| **Connect your phone**  | Start a task on Android, receive its files, and tap the completion notification to open the reply. Scheduled chats have their own tab in [Companion](https://github.com/rururunu/AnyaAndroid). |

DeepSeek models use natively integrated dsh core tools and prompts while retaining enabled Anya plugin and MCP tools plus plugin management. Cache usage, response timing, and retries are recorded. Other models use Anya's general tool set. See [DeepSeek integration](./docs/deepseek-harness.md).

## Get started

To connect Notion, open **MCP → Built-in → Notion → Connect** and authorize Anya in your browser. Return to Anya to see the available tool count once the list loads. Anya can reuse the saved authorization if it needs to reconnect.

Alt+Alt captures selected text before the overlay takes focus and displays a compact inline reference tag. Chrome / Edge users can optionally install the [Selection Bridge](./browser-extension/README.md) for webpage selection and source URLs.

The **Profile** settings page shows local usage insights and lets you transfer your profile, settings, and API keys. Treat exported files as sensitive. A factory reset is available from the profile actions.

The chat composer keeps model and thinking controls on the right; on narrow windows, controls collapse to icons. In the overlay and workbench, `#` suggests skills, plugins, and MCP servers, `@` suggests workspace files, and `/` suggests commands. These suggestions also appear when editing a sent message. When an update is available, open it from the workbench sidebar or **Settings → About** to review the release notes before installing.

1. Download and install the MSI from [Releases](../../releases).
2. Open **Settings**, add a model provider, and configure its credentials. The first launch also walks through the provider, composer, shortcut, and workspace. Replay that tour from **Settings → About**.
3. Start a chat in the workbench, or double-tap **Alt** to open the overlay.

The workbench conversation has three layouts: **Work**, **Chat**, and **Stream**. Work is the task layout, Chat uses a narrower column, and Stream keeps the composer in the thread. **Settings → Components** can turn the Office engine off.

Fallback shortcut: <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Space</kbd>.

| Mode  | Purpose                                                     |
| ----- | ----------------------------------------------------------- |
| Ask   | Read-only questions and research                            |
| Agent | Complete tasks with tools under your approval policy        |
| Plan  | Prepare a plan before approved write operations             |
| Image | Generate images with a separately configured image provider |

Permissions are separate from chat mode: **Read-only** blocks file changes and arbitrary shell commands; **Workspace-write** allows workspace file edits and asks before each shell command or external-path access; **Full-access** skips these approval prompts while retaining command safety rules. Approving a request allows that operation once and cannot override Read-only.

The workbench and overlay recover pending questions and approvals when opened or focused. Successful code reads appear as expandable syntax-highlighted cards; click the filename to open a sidebar and highlight the read lines. The sidebar can wrap long lines; when the file has changed, it preserves the captured excerpt and can show the current file context. See [permissions and code preview](./docs/permissions-and-preview.md).

The Diff sidebar shows files in one continuous list. Its file tree navigates to a file, collapses automatically when space is tight, and can be toggled manually. Streaming replies and long diff lists defer unnecessary rendering to reduce interface stalls during Agent runs.

Office layout, conversion, and formula results need checks for each artifact. Some search and extension features require additional setup. See [Office workflows](./docs/office.md), [computer use](./docs/computer-use.md), and [plugins](./docs/plugin-system.md).

## Data and privacy

Settings, credentials, and chat history stay on your machine by default. Sending a message sends its text and attached context to your configured model provider. Search, remote MCP, cloud sync, and phone connections also send relevant data to their services or devices when enabled.

Custom background images are stored as local files; runtime settings keep their paths. Readable images are included when you export a portable profile.

## Development

Requires Node.js 18+, pnpm, Rust stable, Visual Studio C++ Build Tools, and WebView2.

```bash
pnpm install
pnpm tauri:dev
```

<details>
<summary>Check and build commands</summary>

```bash
pnpm check
cd src-tauri
cargo test --lib
cd ..
pnpm tauri:build
```

</details>

Built with **Tauri 2 + Vue 3 + TypeScript + Rust**.

## Documentation

- [Documentation index](./docs/README.md)
- [Architecture](./docs/architecture-overview.md)
- [DeepSeek integration](./docs/deepseek-harness.md)
- [Office workflows](./docs/office.md)
- [File delivery](./docs/file-delivery.md)
- [Browser Selection Bridge](./browser-extension/README.md)
- [Computer use and terminal](./docs/computer-use.md)
- [Plugin development](./docs/plugin-system.md)
- [Releases and updates](./docs/release.md)

IDE context plugins: [VS Code](https://marketplace.visualstudio.com/items?itemName=Anya.anya-ide-context) · [IntelliJ Platform](https://plugins.jetbrains.com/plugin/33163-anya-ide-context).

## License and acknowledgments

Licensed under [MIT](./LICENSE). Third-party notices are in [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md).

Thanks to [DeepSeek Harness](https://github.com/deepseek-ai/deepseek-harness) for the Windows Computer Use helper, [OpenCLI](https://github.com/jackwener/OpenCLI), and the open-source tools and artwork used in Anya.
