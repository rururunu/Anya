# Native DeepSeek dsh path

[简体中文](./deepseek-harness.zh-CN.md)

DeepSeek models use the dsh tool registry and prompts by default. With a DeepSeek model selected, hover over **DSH** in the **Thinking** popover for an explanation. Turn off that switch or **Use DSH mode for DeepSeek** under **Settings → Agent → Capabilities** to use Anya Agent's general tools and prompts starting with the next message. This setting applies across conversations. Other models keep the general agent path. Each child agent selects its path based on its resolved model. The native Rust implementation needs no Anya plugin or Node harness.

Schemas, descriptions, tool guidance, section ordering and the default identity come from the local `deepseek-harness` revision recorded in [SOURCE.json](../src-tauri/prompts/dsh/SOURCE.json). Snapshots and the MIT license live in `src-tauri/prompts/dsh/`; native executors live in `src-tauri/src/core/tools/dsh/`.

## Directory instructions and memory

Anya reads `$DSH_HOME/AGENTS.md` and `$DSH_AGENTS_HOME/AGENTS.md` (defaults `~/.dsh` and `~/.agents`). Project rules run from the nearest `.git` marker to the working directory, falling back to that directory outside Git. Each directory contributes `AGENTS.md`, `CLAUDE.md`, `AGENTS.local.md` and `CLAUDE.local.md` in order. Each chain has its own 65,536-byte budget. Successful file reads, writes and edits and resumed sessions refresh applicable directories by replacing the rules block. Anya also supports same-root file imports and legacy `agent.md`.

DSH delegates memory tools to providers. Anya implements the provider in process using MCP-style names. On request the model can call `mcp__anya_memory__save_memory` with `personal` or `project` scope. `mcp__anya_memory__search_memory` searches personal and current project entries by default. `mcp__anya_memory__delete_memory` only removes visible local records. Project keys use canonical checkout paths, so worktrees are independent. Settings show the file path and can reveal it in the file manager. Clearing personal memories preserves project records, profile settings and Mem0 data.

The local file is `%APPDATA%\Anya\memory\facts.jsonl` (`Anya Debug` for development), with one JSON record per line. The old `memories.json` file is ignored. Conversation history, profile and usage have separate sources. Only explicit searches that miss locally can query a configured Mem0 service. Project-only, local-only, profile matches and sensitive keyword queries stay local. Remote failures start a one-minute cooldown. All mutations stay local.

## Tools and modes

The mapped profile also includes 13 host-backed tools. `apply_patch` uses Anya’s patch preview and checkpoints. `enter_worktree` and `exit_worktree` switch the working directory for one session and retain the checkout on exit. `document_convert`, `document_recalculate` and `document_render` use the installed Office component. `list_session`, `list_workspace` and `session_send_message` use the desktop session registry. `user_terminal_list` and `user_terminal_read` inspect the user terminal opened for the active chat. In ordinary conversations, `schedule_view` and `schedule_edit` support inspection, timing, title or prompt edits, pause, resume and deletion. Create and list tasks with the existing `manage_schedule` tool. Each task has a dedicated conversation and appears under Scheduled tasks in the sidebar. Archiving or deleting the task conversation removes the schedule. Its source conversation can be archived or deleted independently.

The core profile contains `read`, `read_image`, `write`, `edit`, `glob`, `grep`, `pwsh` on Windows or `bash`, `job_output`, `job_list`, `job_kill`, `todo_write`, `ask_user_question`, `skill`, `web_search`, `web_fetch`, `subagent`, and `present`. Tools without a corresponding host capability are omitted. Enabled Anya plugin tools (`plugin_*`), MCP tools (`mcp__*`), and `manage_plugin` retain their own schemas and executors in the DeepSeek tool list; disabled or unavailable tools remain hidden.

Image chat mode passes only Anya's `generate_image` tool to DeepSeek. The dsh adapter preserves its schema and executor, and the DeepSeek prompt includes the selected image size, quality, count and style instructions. Image generation still requires a configured provider under Settings → Image.

### Compared with the standard Agent

These differences follow the current source registries and prompts; they do not by themselves mean a plugin is uninstalled. DeepSeek uses the fixed dsh core contract, while other models use Anya's full built-in registry.

| Capability          | Standard Agent                                                                                           | DeepSeek dsh                                                                                                         |
| ------------------- | -------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| Files and shell     | Anya's granular file tools, `apply_patch`, commands and task tools                                       | Core `read/write/edit/glob/grep/pwsh` tools; common work remains possible without every equivalent named operation   |
| Code navigation     | Symbol, LSP, code index, Git and workspace tools                                                         | Primarily search, read and shell; no corresponding dedicated tools                                                   |
| Skills and subtasks | Skill installation/management, exploration/review/document tools, parallel subtasks and specialist roles | `skill` loads enabled skills, and `subagent` accepts parallel tasks via `tasks`; dsh does not accept `subagent_type` |
| Host helpers        | Memory management, chat history operations, theme management and Companion tools                         | Not part of the core contract; available plugins, MCP tools and `manage_plugin` are added separately                 |
| Plugin extensions   | Plugin prompts and before/after tool hooks                                                               | Plugin/MCP tools can run, but plugin prompts and before/after hooks are not applied                                  |
| Optional policies   | Multi-model collaboration, minimal coding and Companion-origin prompts                                   | These standard Agent policies are not currently injected; image mode injects its own policy                          |

The actual list also depends on mode, permissions and tool availability. Image mode deliberately narrows the list to image generation, so it cannot be used to infer plugin availability in Agent mode.

### File delivery cards

The `present` name, description, input schema and delivery guidance are imported from upstream. Its native Rust executor verifies paths and regular files, with at most eight files per call. Anya's general tool registry also exposes `present`; local cards do not start the Companion gateway. Successful tool declarations produce cards, without scanning closing prose, listing every source edit, or copying file contents.

Structured metadata is persisted with assistant tool activities and restored from history. It remains valid JSON beyond the ordinary tool-output budget, with a separate 1 MiB ceiling. Repeated absolute paths retain the latest declaration, and more than four cards collapse. Child-agent declarations do not spill into the parent reply; the parent should declare final deliveries itself.

Cards use Anya theme tokens, icons, borders and corners, with a narrow-window layout. Raster images use the existing image sidebar; other files open in the default application. A separate action reveals the file in its folder, with retryable errors. Upstream Office/PDF sidebar previews and application-selection menus are not included. Sizes reflect delivery time; opening uses the current file, which may have been moved, deleted or changed.

Host guidance lists the tools exposed for the current turn and requires capability descriptions to include `read_image`. Child agents use a separate context for intermediate work, but their returned results consume main-conversation tokens. Skills come from the current Anya configuration, not a fixed dsh bundle. Workspace and Git status statements must be supported by current session context or tool results. Official snapshots retain their original text; these clarifications supplement the host integration.

- Reads return absolute paths, numbered lines and pagination, with 2000-line/line-length limits and a 50 KiB content budget. The complete observed version is fingerprinted; giant individual lines use bounded buffering.
- Existing files require a prior read. External changes invalidate the observation. Edits use literal matching and require `replace_all` for ambiguous matches. Path approval, Plan restrictions, previews and checkpoints remain active.
- Search invokes ripgrep directly and parses JSON to preserve Windows drive paths and Unicode names. Overflow results spill into workspace files retrievable with `read`.
- Image reads bound input size and decoding memory. Images larger than 2048 pixels are downscaled for the model with coordinate conversion hints for the original.
- Foreground shell deadlines promote commands to background jobs. Output collection is incremental, jobs are session-scoped, and completions produce notices. Anya's command rules and restricted process entry point remain active.
- Todos replace the list and allow one in-progress item by default. Questions retain stable ids and wait for an answer or cancellation. Plan writers unlock only after the user chooses Approve.
- Skills use the dsh catalog and `skill_content` framing. Office skills continue using the bundled Deno, Office Node and LibreOffice Kit.

This ports core tool contracts rather than running the complete official plugin ecosystem. Anya supplies search, interaction UI, skill storage, image upload, child execution and permissions. `subagent` returns the child name immediately. Read-only children run in the background, and the parent receives the result when they finish. This backend does not accept follow-up messages. dsh uses self-contained prompts and does not expose `subagent_type`. Enabled Anya MCP and plugin tools remain available as host tools. Built-in computer tools are separate from those plugins. Windows computer use drives the upstream helper from `cua-windows`; this does not port the upstream harness's optional MCP, LSP, PTY, macOS computer-use, teams, or continuable-agent plugins. This implementation must not be described as a byte-for-byte copy of all official plugins and protocols.

## Permissions and read previews

The native dsh tools use Anya’s shared permission policy, one-shot approval UI and audit log. Read-only cannot be elevated through a tool approval. Workspace-write prompts for unsandboxed shell calls and external paths; Full-access bypasses interactive gates. This does not reproduce the official harness OS process sandbox.

Successful `read` output uses the same code cards and highlighted sidebar as native `read_file`. The sidebar uses the recorded read activity, with snapshot fallback for changed or unavailable files. See [permissions and code preview](./permissions-and-preview.md).

## Parallel calls

Turning dsh off switches tools and prompts. Both paths assemble streamed calls by index and return results in order with their original `tool_call_id`. For example, given `read A`, `read B`, `edit C`, and `read D`, the runner reads A and B together, waits for the edit to finish, then reads D. Groups contain at most four calls per agent. Independent `write` and `edit` calls can overlap while version checks and locks protect file commits. Shell commands and `apply_patch` run separately.

## Requests and diagnostics

Identity, tool guidance, skill catalog, workspace and project rules form a stable prefix; volatile context and retrieval follow history. Tool definitions are fixed throughout an agent turn and bypass Anya plugin argument/result hooks. The dsh path omits legacy completion challenges and implicit shell verification; the model verifies its work using tool guidance. A separate brake stops a thinking loop before it fills the window: eight consecutive explore rounds with long reasoning and a tiny read or shell call turn thinking off for the rest of the turn, and six further explore-only rounds without a write end the turn. A long shell script or any non-explore tool resets that counter. An empty answer with `finish_reason=length` and no tool calls is retried once with thinking disabled, then stopped. Prior `reasoning_content` is still sent back while tools are present.

Near the context ceiling, large tool payloads are clipped in a request copy and remeasured before summarization. Reasoning and tool-call ids survive. Durable original history is preserved.

Retries recover only the pending model round and retain committed tool results. Writable child tasks are not restarted wholesale after failure, avoiding repeated mutations. Partial-stream retries reset temporary content and calls to avoid merging attempts. Authentication errors are not retried; rate-limit backoff honors Retry-After.

The application configuration directory's `logs/deepseek-calls-YYYY-MM-DD.jsonl` records model calls and HTTP/stream attempts: correlation ids, total latency, first SSE/text latency, cache hit ratio, reasoning/completion tokens, retries and outcome. Keys, prompts and tool arguments are excluded. Unreported fields remain null; incomplete failed streams do not fabricate statistics. A start without an ending record may indicate cancellation or process interruption.

Titles and summaries disable thinking. Explicit short ordinary questions can lower a high budget to Low. Code diagnosis, project analysis and execution retain the configured budget. This is a conservative heuristic; production task success and cache performance have not been measured.

Normal cancellation writes an ending record with `outcome: interrupted`, preserving observed event/text latency and retry counts. A process crash can still leave a start-only record. Correlated `reasoning_policy` records include task class, configured/selected effort, policy mode, version, and `thinking_suppressed` when the loop has turned thinking off for that call.

### Validate effort against real task outcomes

Run the same model and judged task set in both modes. The default is adaptive; set `ANYA_DEEPSEEK_REASONING_POLICY=configured` in the Anya launch environment for a control run retaining configured effort. Remove it for the adaptive run. Record independent acceptance judgments in JSONL, such as `{"request_id":"actual-request-id","success":true}`, or use `call_id` to label one model call. Multi-call requests are judged once per group. HTTP success is not task success.

```powershell
node scripts/deepseek-metrics-report.mjs "actual-config-directory\logs" "outcomes.jsonl"
```

The report groups by model, task class, selected effort and policy mode. It summarizes cache hits, event/SSE/text latency, tokens, retries and separately judged task success. Missing quality labels remain null. Compare identical task sets; the report does not infer quality from transport completion or calculate fees using unverified prices.

## Maintenance and verification

Refresh snapshots from the upstream developer checkout:

```powershell
node scripts/sync-dsh-contracts.mjs C:\My\code\github\deepseek-harness
```

Append `--check` to verify the snapshots against the checkout’s HEAD. Review Rust behavior alongside schema changes when upgrading.

Local verification covers observation/stale edit guards, literal matching, Unicode paths, pagination, background promotion/incremental output, Plan review, schema fidelity, prompt prefixes, DeepSeek reasoning/tool continuation and stream retries. No live DeepSeek API call, production cost measurement or new release installer was performed.

Delivery cards use bundled original Material Icon Theme SVGs with a pinned revision and retained MIT license, rather than dsh internal design artwork. Delivery is also available in the general tool set. See [file delivery cards](./file-delivery.md) for behavior and maintenance.
