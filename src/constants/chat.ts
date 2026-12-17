/** 未选择模型时使用的默认对话模型。 */
export const DEFAULT_CHAT_MODEL = "deepseek-flash";

const RETIRED_DEEPSEEK_MODELS = new Set(["deepseek-chat", "deepseek-reasoner"]);

/** 官方已停用的 DeepSeek 模型 id。 */
export function isRetiredDeepseekModel(model: string): boolean {
  return RETIRED_DEEPSEEK_MODELS.has(model);
}
