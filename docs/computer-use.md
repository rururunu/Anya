# Computer Use

[简体中文](./computer-use.zh-CN.md)

Computer Use is built into Anya on Windows. Describe the task in chat. The agent calls `cua` with `{method, params}`: `getApp` selects an application, `listWindows` and `getState` or `screenshot` inspect it, then `invoke`, `click`, or `typeText` acts. A fresh read confirms the result.

The first call in a turn starts the vendored DeepSeek Windows helper (`src-tauri/native/cua-windows`). Anya builds `dsh-cua-windows.exe` with the .NET SDK when that executable is missing or older than its sources. Set `ANYA_CUA_HELPER` to skip the build. The helper talks to Anya over a private named pipe. It is not Ghost.

`getApp` asks before the first use of an application. Allow once applies to this conversation. Always allow is remembered on this computer. One chat turn owns the desktop at a time. "Anya is controlling your computer" appears only while a call raises a window, launches an app, or uses the real mouse and keyboard, and it hides when that call returns. Screenshots, window reads, and background clicks do not show it. **Stop** on the HUD cancels that turn. The helper process stays up until Anya exits. After a timeout or a cancelled action, look at the target before sending more input.

Lock screens and UAC prompts are left for the person at the computer. Background input is the default. Real mouse and keyboard input is requested once per conversation.

## Terminal

Each chat has its own PowerShell in the right workbench sidebar, and a chat can keep more than one tab. The terminal inherits the current Windows user's permissions and environment, with access to files, drives, and executables available to that user. The current chat's workspace is the starting directory when available. That chat's terminal stays open when the sidebar is hidden or another review tab is selected. Agent shell commands use built-in shell tools and follow the chat's tool approval mode.

The Rust implementation lives in `src-tauri/src/core/computer/` and `src-tauri/src/commands/terminal.rs`. The Windows helper sources live in `src-tauri/native/cua-windows/`.
