// @vitest-environment happy-dom
import { effectScope, ref } from "vue";
import { afterEach, expect, it, vi } from "vitest";
import { saveLocalProfile } from "@/services/settings/localProfile";
import { useWorkbenchLabels } from "./useWorkbenchLabels";

afterEach(() => {
  localStorage.clear();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

it.each([
  [8, "早上好"],
  [12, "中午好"],
  [15, "下午好"],
  [20, "晚上好"],
] as const)(
  "chooses a local greeting at %i and changes it for the next conversation",
  (hour, expected) => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date(2026, 10, 26, hour));
    vi.spyOn(Math, "random").mockReturnValue(0);
    const activeSessionId = ref("first");
    const scope = effectScope();
    try {
      const { emptyConversationPrompt } = scope.run(() =>
        useWorkbenchLabels({
          language: ref("zh-CN"),
          activeSessionId,
          activeSessionWorkspaceId: ref(null),
          workspaces: ref([]),
        }),
      )!;
      expect(emptyConversationPrompt.value).toBe(`${expected}！`);
      saveLocalProfile({ displayName: "runu", handle: "local" });
      expect(emptyConversationPrompt.value).toBe(`runu，${expected}！`);
      activeSessionId.value = "second";
      expect(emptyConversationPrompt.value).toBe("runu，你想做些什么？");
    } finally {
      scope.stop();
    }
  },
);
