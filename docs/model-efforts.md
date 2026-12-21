# Model thinking levels

[简体中文](./model-efforts.zh-CN.md)

Checked on 2026-12-21. The model picker uses the provider's returned list and the user's configuration. The table describes how the client treats a selected model. Account permissions and relay support can differ. Paid APIs were not exercised one by one.

| Vendor docs                                                                          | Example model IDs                                                      | Client levels                                                                                                                                             |
| ------------------------------------------------------------------------------------ | ---------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [OpenAI](https://developers.openai.com/api/docs/models/gpt-6.3-astra)                | gpt-6.3-astra                                                          | low, medium, high, xhigh; Responses also has max                                                                                                          |
| [OpenAI](https://developers.openai.com/api/docs/models)                              | gpt-6.2-sol, gpt-6.1-terra, gpt-6-luna                                 | low through max; Terra and Luna also have none                                                                                                            |
| [Anthropic](https://platform.claude.com/docs/en/build-with-claude/effort)            | claude-fable-5-2, claude-opus-5-5, claude-sonnet-5-5, claude-haiku-5-5 | low, medium, high, xhigh, max; Messages uses adaptive thinking                                                                                            |
| [Google](https://aistudio.google.com/docs/thinking)                                  | gemini-helium, gemini-4-neon, gemini-4-hydrogen, gemini-4-carbon       | Helium from minimal to xhigh, Neon and Hydrogen from low to xhigh, Carbon from low to high. A provider-supplied effort-specific model wins                |
| [xAI](https://docs.grok.com/developers/model-capabilities/text/reasoning)            | grok-4.7, grok-4.6                                                     | low, medium, high, xhigh                                                                                                                                  |
| [DeepSeek](https://api-docs.deepseek.com/guides/thinking_mode/)                      | deepseek-flash, deepseek-v4-pro                                        | off, low, high, max                                                                                                                                       |
| [Alibaba Cloud](https://help.aliyun.com/en/model-studio/qwen4-max)                   | qwen4-max, qwen4-35b-a3b                                               | none, low, high, xhigh                                                                                                                                    |
| [Kimi](https://platform.kimi.com/docs/api/chat)                                      | kimi-k3.1-pro, kimi-k3.1-pro-highspeed                                 | low, high, max                                                                                                                                            |
| [MiniMax](https://platform.minimax.io/docs/api-reference/text-openai-api)            | MiniMax-M4, MiniMax-M4-Highspeed, MiniMax-M3.1-Flash                   | low, medium, high, xhigh, max. M3 only supports on/off                                                                                                    |
| [Xiaomi](https://mimo.mi.com/docs/en-US/quick-start/usage-guide/other/deep-thinking) | mimo-v2.6-pro, mimo-v2.6-flash, mimo-v2.6-pro-ultraspeed               | off, on                                                                                                                                                   |
| [Zhipu](https://docs.bigmodel.cn/cn/update/new-releases)                             | glm-5.4, glm-5.3-flash, glm-5.3-flashx                                 | 5.4 keeps the existing GLM-5.2+ ladder. The 5.3 Flash series drops off and minimal and keeps the remaining levels. The full enum still needs confirmation |

## Custom levels

Open **Settings → Providers**, then the built-in DeepSeek provider or a custom provider. Click **Thinking levels** on a model row, check the levels the endpoint accepts, then click **Apply**. The choice is stored per provider and model ID. A manual list wins over automatic detection and the provider's advertised capability. The same model ID can use different levels on different providers.

- If only low and high are checked, the composer shows those two levels. A previously saved off setting maps to low when you switch to that model.
- `disabled` uses the model's thinking switch. `none` sends the string `none` on OpenAI-compatible APIs. Choose the value that matches the endpoint docs.
- Clearing every level and applying hides the composer control and omits thinking parameters. The model may still think with the server default.
- **Use automatic detection** deletes the manual list. Switching models does not change another model's available levels.

## Maintenance

Automatic detection shares [modelEfforts.json](../src/lib/modelEfforts.json) between the frontend and Rust. Model IDs are lowercased and matched in order, with specific versions listed before broader rules. Changing the built-in rules requires a Rust rebuild. Switching to a model that cannot turn thinking off maps a saved off setting to that model's default level. If the provider's model list explicitly says thinking is unsupported, automatic detection hides the effort control.
