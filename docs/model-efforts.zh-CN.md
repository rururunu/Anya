# 对话模型思考强度

[English](./model-efforts.md)

2026-12-21 核对。模型选择器使用供应商返回的列表和用户配置。下表描述客户端对已选模型的处理，账号权限和转发服务支持的参数可能不同。未使用付费 API 逐个实测。

| 厂商文档                                                                           | 模型 ID 示例                                                           | 客户端档位                                                                                                        |
| ---------------------------------------------------------------------------------- | ---------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| [OpenAI](https://developers.openai.com/api/docs/models/gpt-6.3-astra)              | gpt-6.3-astra                                                          | low、medium、high、xhigh，Responses 另有 max                                                                      |
| [OpenAI](https://developers.openai.com/api/docs/models)                            | gpt-6.2-sol、gpt-6.1-terra、gpt-6-luna                                 | low 至 max，Terra 和 Luna 另有 none                                                                               |
| [Anthropic](https://platform.claude.com/docs/en/build-with-claude/effort)          | claude-fable-5-2、claude-opus-5-5、claude-sonnet-5-5、claude-haiku-5-5 | low、medium、high、xhigh、max，Messages 使用自适应思考                                                            |
| [Google](https://aistudio.google.com/docs/thinking)                                | gemini-helium、gemini-4-neon、gemini-4-hydrogen、gemini-4-carbon       | Helium 从 minimal 到 xhigh，Neon 和 Hydrogen 从 low 到 xhigh，Carbon 从 low 到 high。供应商提供的独立档位模型优先 |
| [xAI](https://docs.grok.com/developers/model-capabilities/text/reasoning)          | grok-4.7、grok-4.6                                                     | low、medium、high、xhigh                                                                                          |
| [DeepSeek](https://api-docs.deepseek.com/guides/thinking_mode/)                    | deepseek-flash、deepseek-v4-pro                                        | 关闭、low、high、max                                                                                              |
| [阿里云](https://help.aliyun.com/en/model-studio/qwen4-max)                        | qwen4-max、qwen4-35b-a3b                                               | none、low、high、xhigh                                                                                            |
| [Kimi](https://platform.kimi.com/docs/api/chat)                                    | kimi-k3.1-pro、kimi-k3.1-pro-highspeed                                 | low、high、max                                                                                                    |
| [MiniMax](https://platform.minimax.io/docs/api-reference/text-openai-api)          | MiniMax-M4、MiniMax-M4-Highspeed、MiniMax-M3.1-Flash                   | low、medium、high、xhigh、max。M3 仅支持开关                                                                      |
| [小米](https://mimo.mi.com/docs/en-US/quick-start/usage-guide/other/deep-thinking) | mimo-v2.6-pro、mimo-v2.6-flash、mimo-v2.6-pro-ultraspeed               | 关闭、开启                                                                                                        |
| [智谱](https://docs.bigmodel.cn/cn/update/new-releases)                            | glm-5.4、glm-5.3-flash、glm-5.3-flashx                                 | 5.4 沿用原有 GLM-5.2+ 档位。5.3 Flash 系列移除关闭和 minimal，保留其余档位。完整枚举待核实                        |

## 自定义档位

在「设置 → 供应商」打开内置 DeepSeek 或自定义供应商，点击模型行的「思考强度」，勾选接口接受的档位，再点击「应用」。配置按供应商和模型 ID 分开保存。手动配置优先于自动识别和供应商声明，同名模型可在不同供应商下选择不同档位。

- 仅勾选 low、high 时，输入栏只显示这两档。上次选择关闭时，切换到这个模型会使用 low。
- disabled 使用模型的思考开关。none 在 OpenAI 兼容接口中发送字符串 none。请按接口文档选择。
- 全部取消并应用后，输入栏隐藏控件，请求省略思考参数。模型仍可能按服务端默认值进行思考。
- 点击「恢复自动识别」可删除手动配置。切换模型不会修改其他模型的可选档位。

## 维护

自动识别时，前端和 Rust 共用 [modelEfforts.json](../src/lib/modelEfforts.json)。模型 ID 转小写后按顺序匹配，具体版本放在通用规则之前。修改内置规则后需要重新编译 Rust。切换到无法关闭思考的模型时，已保存的关闭设置会映射到该模型的默认档位。供应商在模型列表中明确声明不支持思考时，自动识别会隐藏强度控件。
