# Windows desktop

This folder is not loaded. Desktop control is the built-in `cua` tool.

1. `getCapabilities`, then `listApps` or `findApps`.
2. `getApp` with the returned id or an absolute `.exe` path. Wait for the approval card.
3. `listWindows`, then `getState` or `screenshot` on a `windowId`.
4. Prefer `invoke` on an element id. Use `click` or `typeText` when the tree has no action.
5. Read the window again before the next input.

Do not drive the same Chrome window with `cua` and OpenCLI in one turn. Leave UAC and the lock screen to the user. HUD **结束** cancels the turn.
