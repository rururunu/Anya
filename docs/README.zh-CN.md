# Anya 文档索引

<p align="center">
  <a href="./README.md">English</a>
  &nbsp;·&nbsp;
  <a href="./README.zh-CN.md">简体中文</a>
</p>

外观自定义：[自定义主题](./themes.zh-CN.md)。

产品主页：[../README.zh-CN.md](../README.zh-CN.md)

这里是文档地图——产品介绍请看根目录 README；按任务打开对应指南即可。

| 文档                                                         | 读者                | 适用场景                                                                                                               |
| ------------------------------------------------------------ | ------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| [技术架构总览](./architecture-overview.zh-CN.md)             | 贡献者              | 分层、进程拓扑、聊天输入栏与悬浮窗、主题图片存储、更新、Companion 网关、持久化与模块地图                               |
| [急速模式](./fast-mode.zh-CN.md)                             | 用户 / 贡献者       | 闪电开关、请求改写和工具并发的思路                                                                                     |
| [对话模型思考强度](./model-efforts.zh-CN.md)                 | 用户 / 贡献者       | 各模型可用档位、供应商里的手动配置，以及自动识别规则                                                                   |
| [插件系统](./plugin-system.zh-CN.md)                         | 插件作者 / 贡献者   | 技术选型、初衷、架构关系、运行流程、契约原语、开发教学、API 参考                                                       |
| [电脑操控](./computer-use.zh-CN.md)                          | 贡献者 / 用户       | 内置 Windows 桌面操控（DeepSeek 助手），以及工作台 PowerShell 终端                                                     |
| [Office 工作流](./office.zh-CN.md)                           | 用户 / 贡献者       | 保存文件技能、内置 JavaScript 运行时、打包与验证边界                                                                   |
| [DeepSeek 原生工具链路](./deepseek-harness.zh-CN.md)         | 用户 / 贡献者       | dsh 契约、模型隔离、Rust 执行器、请求诊断与移植边界                                                                    |
| [文件交付卡片](./file-delivery.zh-CN.md)                     | 用户 / 贡献者       | 显式交付、历史恢复、打开与预览、彩色图标及许可                                                                         |
| [浏览器选区桥接](../browser-extension/README.zh-CN.md)       | 用户 / 贡献者       | 可选 Chrome / Edge 网页选区采集、安装、本地数据流与能力边界                                                            |
| [OpenCLI](./opencli.zh-CN.md)                                | 贡献者 / Agent 作者 | 官方 `opencli`：站点适配器 + 已登录 Chrome Browser Bridge（与 Computer Use 互补）                                      |
| [Windows MSI 构建与更新](./release.zh-CN.md)                 | 发版负责人          | 构建和签名、首次安装、按需组件、GitCode / GitHub 发布与差分更新                                                        |
| [Companion（安卓）](https://github.com/rururunu/AnyaAndroid) | 用户 / 手机         | 手机远程：配对、对话、审批、文件。[架构](https://github.com/rururunu/AnyaAndroid/blob/main/docs/ARCHITECTURE.zh-CN.md) |
| [权限与代码预览](./permissions-and-preview.zh-CN.md)         | 用户 / 贡献者       | 权限范围、双窗口审批恢复、代码卡片与读取范围预览                                                                       |

```mermaid
flowchart LR
  User[用户 / README] --> Arch[架构]
  User --> Plug[插件系统]
  User --> CU[电脑操控]
  User --> Rel[发布]
  User --> Comp[Companion]
  Dev[贡献者] --> Arch
  Dev --> Plug
  Dev --> CU
  Dev --> Rel
  Dev --> Comp
```

行为变更时，请更新上表对应文档，并保持中英文姊妹篇（`*.zh-CN.md`）结构同步。
