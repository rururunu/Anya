import type { AskUserAnswerItem, ToolActivity } from "@/types/chat";

type RawAskUserAnswer = {
  header?: unknown;
  question?: unknown;
  selected?: unknown;
  userSupplement?: unknown;
  kind?: unknown;
  options?: unknown;
};

/** True when this tool waits on the ask-user picker. */
export function isAskUserTool(name: string | undefined): boolean {
  return name === "ask_user";
}

/** Normalize ask-user Q&A rows from a picker payload or persisted tool result. */
export function normalizeAskUserAnswerItems(
  items: RawAskUserAnswer[] | undefined,
): AskUserAnswerItem[] {
  if (!items?.length) return [];
  return items
    .map((item) => ({
      header: String(item.header ?? "").trim() || undefined,
      question: String(item.question ?? "").trim() || undefined,
      kind: String(item.kind ?? "").trim() || undefined,
      selected: Array.isArray(item.selected)
        ? item.selected.map((value) => String(value).trim()).filter(Boolean)
        : [],
      userSupplement: Boolean(item.userSupplement),
      ...(Array.isArray(item.options)
        ? {
            options: item.options.flatMap((option) =>
              typeof option?.label === "string"
                ? [
                    {
                      label: option.label,
                      ...(typeof option.description === "string"
                        ? { description: option.description }
                        : {}),
                    },
                  ]
                : [],
            ),
          }
        : {}),
    }))
    .filter((item) => item.userSupplement || item.selected.length > 0);
}

/** Parse the JSON payload emitted when the user finishes an ask-user picker. */
export function parseAskUserAnswerItems(raw: string | undefined): AskUserAnswerItem[] {
  if (!raw?.trim()) return [];
  try {
    const parsed = JSON.parse(raw) as { answers?: RawAskUserAnswer[] };
    return normalizeAskUserAnswerItems(parsed.answers);
  } catch {
    return [];
  }
}

/** Answers for one ask_user activity: persisted result, else in-flight staged rows. */
export function askUserAnswersForActivity(
  activity: ToolActivity,
  staged?: AskUserAnswerItem[],
): AskUserAnswerItem[] {
  if (!isAskUserTool(activity.toolName)) return [];
  const fromResult = parseAskUserAnswerItems(activity.result);
  if (fromResult.length) return fromResult;
  return staged ?? [];
}
