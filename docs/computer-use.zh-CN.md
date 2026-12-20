# 电脑操控

[English](./computer-use.md)

电脑操控内置于 Anya。直接在聊天里描述要操作的 Windows 应用。模型调用 `cua`，参数是 `{method, params}`：`getApp` 选择应用，`listWindows` 配合 `getState` 或 `screenshot` 观察，再用 `invoke`、`click` 或 `typeText` 操作，然后重新读取确认结果。

一轮对话第一次调用时，Anya 启动内置的 DeepSeek Windows 助手（`src-tauri/native/cua-windows`）。如果 `dsh-cua-windows.exe` 不存在或比源码旧，会用 .NET SDK 编译。设置 `ANYA_CUA_HELPER` 可以改用已有的可执行文件。Anya 通过本机命名管道与助手通信，不再使用 Ghost。

第一次操作某个应用时，`getApp` 会询问。允许一次只在当前对话有效。始终允许会记在这台电脑上。同一时间只有一轮对话可以操控桌面。「Anya 正在操控电脑」只在把窗口拉到前台、启动应用，或使用系统鼠标键盘时出现，这次调用结束就收起。截图、读窗口和后台点击不显示它。浮层上的 **结束** 会取消这一轮。助手进程保持到 Anya 退出。超时或取消之后，先看目标窗口，再决定要不要继续输入。

锁屏和用户账户控制提示留给正在使用电脑的人。默认在后台发送输入。使用系统鼠标和键盘时，每个对话询问一次。

## 终端

每个对话在工作台右侧边栏有自己的 PowerShell，同一个对话可以保留多个标签页。交互终端继承 Anya 当前 Windows 用户的权限和环境变量，可访问该用户有权使用的文件、磁盘及可执行程序。终端优先从当前会话的工作区启动。切换到其他审查标签或收起侧栏时，该对话的终端继续运行。Agent 在聊天中使用独立的内置 shell 工具，受当前聊天的工具审批模式约束。

Rust 实现位于 `src-tauri/src/core/computer/`，终端命令位于 `src-tauri/src/commands/terminal.rs`。Windows 助手源码位于 `src-tauri/native/cua-windows/`。
