// @vitest-environment happy-dom
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { enableAutoUnmount, flushPromises, mount } from "@vue/test-utils";
import { createPinia } from "pinia";
import { afterEach, describe, expect, it, vi } from "vitest";

import { useSettingStore } from "@/stores/setting";
import type { ChatModelInfo } from "@/types/chat";
import ChatInputBar from "./ChatInputBar.vue";

afterEach(() => {
  clearMocks();
  localStorage.clear();
});
enableAutoUnmount(afterEach);

async function mountQuickAsk(model: ChatModelInfo, sessionId: string) {
  const pinia = createPinia();
  const settings = useSettingStore(pinia);
  settings.$patch({
    language: "en-US",
    chatModel: model.id,
    chatModelProvider: model.provider,
    reasoningEffort: "low",
  });
  const ipc = vi.fn((command: string) => {
    switch (command) {
      case "list_chat_models":
        return [model];
      case "list_workspaces":
      case "list_skills":
      case "list_user_plugins":
        return [];
      case "set_app_settings":
        return { ...settings.$state };
      default:
        return null;
    }
  });
  mockIPC(ipc, { shouldMockEvents: true });
  mockWindows("main");
  const wrapper = mount(ChatInputBar, {
    props: { appearance: "workbench", sessionId, overlayPickers: true },
    global: { plugins: [pinia] },
  });
  await flushPromises();
  return { wrapper, ipc };
}

describe("Quick Ask composer", () => {
  it.each(["", "quick-ask"])(
    "changes reasoning effort without a workspace (session %j)",
    async (sessionId) => {
      const { wrapper, ipc } = await mountQuickAsk(
        {
          id: "deepseek-v4-flash",
          provider: "deepseek",
          ownedBy: "deepseek",
        },
        sessionId,
      );
      const button = wrapper.get(".thinking-slot button");
      expect(button.text()).toBe("Low");
      await button.trigger("click");
      const high = wrapper
        .findAll(".thinking-slider-labels span")
        .find((item) => item.text() === "High");
      expect.assert(high);
      await high.trigger("click");
      await flushPromises();
      expect(button.text()).toBe("High");
      expect(ipc).toHaveBeenCalledWith("set_app_settings", { patch: { reasoningEffort: "high" } });
    },
  );

  it("hides the effort control for a model without reasoning support", async () => {
    const { wrapper } = await mountQuickAsk(
      {
        id: "chat-only",
        provider: "custom",
        ownedBy: "custom",
        reasoning: { supported: false },
      },
      "quick-ask",
    );
    expect(wrapper.get(".model-slot button").text()).toContain("chat-only");
    expect(wrapper.find(".thinking-slot button").exists()).toBe(false);
  });
});
