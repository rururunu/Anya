// @vitest-environment happy-dom
import { mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import { expect, it, vi } from "vitest";
import { computed, defineComponent, h, nextTick, ref } from "vue";
import type { ChatMessage, ToolActivity } from "@/types/chat";
import { useWorkbenchReview, type UseWorkbenchReviewOptions } from "./useWorkbenchReview";

vi.mock("@/stores/setting", () => ({ useSettingStore: () => ({ language: "zh-CN" }) }));
vi.mock("@/stores/codeReadPreview", () => ({
  useCodeReadPreviewStore: () => ({ selection: null }),
}));

it("keeps back and close effective while agent tools arrive and the window regains focus", async () => {
  localStorage.clear();
  setActivePinia(createPinia());
  const run: ToolActivity = {
    id: "agent",
    toolName: "subagent",
    title: "Research",
    kind: "tool",
    arguments: { prompt: "Research" },
    status: "running",
    success: true,
  };
  const activities = ref([run]);
  const messages = computed<ChatMessage[]>(() => [
    {
      sessionId: "main",
      id: "reply",
      role: "assistant",
      content: "",
      timestamp: 1,
      status: "streaming",
      toolActivities: activities.value,
    },
  ]);
  let review!: ReturnType<typeof useWorkbenchReview>;
  const wrapper = mount(
    defineComponent({
      setup() {
        review = useWorkbenchReview({
          navigationOpen: ref(false),
          activeSessionId: ref("main"),
          sessions: ref([]),
          messages,
          labels: computed(() => ({})) as UseWorkbenchReviewOptions["labels"],
          clearSessionUnread: vi.fn(),
          selectConversation: vi.fn(),
        });
        return () => h("div");
      },
    }),
  );
  async function progress(id: string) {
    activities.value.push({ ...run, id, toolName: "web_search", parentActivityId: run.id });
    await nextTick();
    globalThis.dispatchEvent(new Event("focus"));
    globalThis.dispatchEvent(new StorageEvent("storage", { key: "anya.shared-review.v1.main" }));
    await nextTick();
  }
  review.openAgentReview("agent:0");
  await nextTick();
  expect(review.selectedRun.value).toBe("agent:0");
  review.selectedRun.value = "";
  await progress("search-1");
  expect(review.selectedRun.value).toBe("");
  expect(review.reviewOpen.value).toBe(true);
  expect(review.reviewView.value).toBe("subagents");
  review.openAgentReview("agent:0");
  await nextTick();
  review.toggleReviewSidebar();
  await progress("search-2");
  expect(review.reviewOpen.value).toBe(false);
  review.openAgentReview("agent:0");
  expect(review.reviewOpen.value).toBe(true);
  expect(review.selectedRun.value).toBe("agent:0");
  wrapper.unmount();
});
