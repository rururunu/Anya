// @vitest-environment happy-dom
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { enableAutoUnmount, flushPromises, mount } from "@vue/test-utils";
import { createPinia } from "pinia";
import { afterEach, describe, expect, it, vi } from "vitest";

import { useSettingStore } from "@/stores/setting";
import type { ChatModelInfo } from "@/types/chat";
import UserMessageFooter from "./UserMessageFooter.vue";
import ChatInputBar from "./ChatInputBar.vue";

afterEach(() => {
  clearMocks();
  localStorage.clear();
});
enableAutoUnmount(afterEach);

async function mountQuickAsk(model: ChatModelInfo, sessionId: string, models = [model]) {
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
        return models;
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
  return { wrapper, ipc, settings, pinia };
}

describe("Quick Ask composer", () => {
  it("uses the space above the composer when switching from effort to models", async () => {
    const { wrapper } = await mountQuickAsk(
      { id: "deepseek-flash", provider: "deepseek", ownedBy: "deepseek" },
      "",
    );
    const shell = wrapper.get<HTMLElement>(".chat-input-shell").element;
    const button = wrapper.get<HTMLButtonElement>(".model-slot button");
    // A 100px composer at 150% zoom leaves only 46px inside it above the menu.
    Object.defineProperty(shell, "offsetWidth", { value: 1040 });
    shell.getBoundingClientRect = () => new DOMRect(60, 600, 1560, 150);
    button.element.getBoundingClientRect = () => new DOMRect(1320, 690, 225, 42);
    await button.trigger("click");
    await flushPromises();
    await wrapper.get(".thinking-model-link").trigger("click");
    await flushPromises();
    expect(shell.style.getPropertyValue("--chip-picker-max-height")).toBe("280px");
    expect(shell.style.getPropertyValue("--chip-picker-bottom")).toBe("46px");
    button.element.getBoundingClientRect = () => new DOMRect(1320, 300, 225, 42);
    shell.getBoundingClientRect = () => new DOMRect(60, 210, 1560, 150);
    window.dispatchEvent(new Event("resize"));
    await flushPromises();
    expect(shell.style.getPropertyValue("--chip-picker-max-height")).toBe("186px");
  });

  it("keeps the selected model in the compact list and searches across providers", async () => {
    const models = ["a", "b", "c", "d", "flash"].map((name) => ({
      id: "deepseek-" + name,
      ownedBy: "deepseek",
      provider: "deepseek",
    }));
    models.push({ id: "chat-only", provider: "other", ownedBy: "other" });
    const { wrapper } = await mountQuickAsk(models[4], "", models);
    const modelButton = wrapper.get(".model-slot button");
    expect(wrapper.findAll(".composer-model-controls button")).toHaveLength(1);
    expect(modelButton.find("svg").exists()).toBe(true);
    expect(modelButton.get(".model-name").text()).toBe("deepseek-flash");
    await modelButton.trigger("click");
    await flushPromises();
    const link = wrapper.get(".thinking-model-link");
    expect(link.text()).toBe("deepseek-flash");
    expect(link.find("svg").exists()).toBe(true);
    await link.trigger("click");
    await flushPromises();
    expect(wrapper.find(".thinking-model-link").exists()).toBe(false);
    expect(wrapper.findAll(".model-picker-item")).toHaveLength(4);
    expect(wrapper.findAll(".model-item-icon")).toHaveLength(4);
    expect(wrapper.get(".model-picker-item.current .model-name").text()).toBe("deepseek-flash");
    expect(wrapper.find(".model-picker-list .model-effort").exists()).toBe(false);
    expect(modelButton.get(".model-effort").text()).toBe("Low");
    expect(wrapper.get(".model-picker-refresh").text()).toBe("More models");
    const input = wrapper.get(".model-search-input");
    await input.setValue("chat-only");
    expect(wrapper.findAll(".model-picker-item")).toHaveLength(1);
    expect(wrapper.get(".model-picker-item").text()).toContain("chat-only");
    await input.setValue("");
    await wrapper.get(".model-picker-refresh").trigger("mousedown");
    await flushPromises();
    expect(wrapper.findAll(".model-picker-item")).toHaveLength(6);
    expect(wrapper.find(".model-picker-list .model-effort").exists()).toBe(false);
    expect(wrapper.findAll(".model-provider-heading")).toHaveLength(2);
    expect(wrapper.get(".model-picker-refresh").text()).toBe("Manage models");
    await wrapper.get(".model-picker-refresh").trigger("mousedown");
    expect(wrapper.emitted("configureProvider")).toHaveLength(1);
  });

  it("explains DSH on hover without changing the selected effort", async () => {
    const { wrapper, settings } = await mountQuickAsk(
      { id: "deepseek-flash", provider: "deepseek", ownedBy: "deepseek" },
      "",
    );
    settings.language = "zh-CN";
    await wrapper.get(".model-slot button").trigger("click");
    await flushPromises();
    await wrapper.get(".dsh-switch").trigger("pointermove", { pointerType: "mouse" });
    await vi.waitFor(() => {
      const tip = document.querySelector('[role="tooltip"]')?.textContent;
      expect(tip).toContain("为 DeepSeek 适配的工具和提示词");
      expect(tip).toContain("Anya 的通用工具和提示词");
      expect(tip).toContain("所有 DeepSeek 会话");
    });
    expect(settings.reasoningEffort).toBe("low");
  });

  it("shows the DSH switch only for matching model IDs and syncs its global setting", async () => {
    const { wrapper, ipc, settings } = await mountQuickAsk(
      { id: "deepseek-flash", provider: "deepseek", ownedBy: "deepseek" },
      "",
    );
    const selector = '.thinking-slider-heading .dsh-switch[role="switch"]';
    expect(wrapper.find(".dsh-switch").exists()).toBe(false);
    await wrapper.get(".model-slot button").trigger("click");
    await flushPromises();
    const button = wrapper.get(selector);
    expect(button.text()).toBe("DSH");
    expect(button.attributes("title")).toBeUndefined();
    await button.trigger("focus");
    await flushPromises();
    expect(document.querySelector('[role="tooltip"]')?.textContent).toContain("dedicated tools");
    await button.trigger("blur");
    expect(button.attributes("aria-checked")).toBe("true");
    await button.trigger("click");
    await flushPromises();
    expect(ipc).toHaveBeenCalledWith("set_app_settings", { patch: { deepseekDshEnabled: false } });
    expect(button.attributes("aria-checked")).toBe("false");
    expect(settings.fastMode).toBe(false);
    expect(settings.reasoningEffort).toBe("low");
    expect(wrapper.get(selector).attributes("aria-checked")).toBe("false");

    settings.chatModel = "gpt-4o";
    await flushPromises();
    expect(wrapper.find(selector).exists()).toBe(false);
    settings.$patch({ chatModel: "vendor/DeepSeek-V4-Pro", chatModelProvider: "vendor" });
    await flushPromises();
    expect(wrapper.get(selector).attributes("aria-checked")).toBe("false");
    await wrapper.get(selector).trigger("click");
    await flushPromises();
    expect(ipc).toHaveBeenCalledWith("set_app_settings", { patch: { deepseekDshEnabled: true } });
    settings.applySettingsBroadcast({ ...settings.$state, deepseekDshEnabled: false });
    await flushPromises();
    expect(wrapper.get(selector).attributes("aria-checked")).toBe("false");
  });

  it("syncs the lightning toggle with the global fast mode setting", async () => {
    const { wrapper, ipc, settings } = await mountQuickAsk(
      { id: "deepseek-v4-flash", provider: "deepseek", ownedBy: "deepseek" },
      "",
    );
    const button = wrapper.get(".approval-slot button + .fast-mode-btn");
    expect(button.attributes("aria-pressed")).toBe("false");
    for (const fastMode of [true, false]) {
      await button.trigger("click");
      await flushPromises();
      expect(ipc).toHaveBeenCalledWith("set_app_settings", { patch: { fastMode } });
      expect(button.attributes("aria-pressed")).toBe(String(fastMode));
      expect(button.get("svg").attributes("fill")).toBe(fastMode ? "currentColor" : "none");
    }
    settings.applySettingsBroadcast({ ...settings.$state, fastMode: true, language: "zh-CN" });
    await flushPromises();
    expect(button.attributes("aria-pressed")).toBe("true");
    expect(button.attributes("title")).toBe("关闭急速模式");
  });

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
      const button = wrapper.get(".model-slot button");
      expect(button.get(".model-effort").text()).toBe("Low");
      await button.trigger("click");
      expect(wrapper.get(".thinking-level").text()).toBe("Low");
      expect(wrapper.get(".thinking-model-link").text()).toBeTruthy();
      await wrapper.get('[role="slider"]').trigger("keydown", { key: "ArrowRight" });
      await flushPromises();
      expect(button.get(".model-effort").text()).toBe("High");
      expect(ipc).toHaveBeenCalledWith("set_app_settings", { patch: { reasoningEffort: "high" } });
    },
  );

  it("shows the permission switch in overlay without a workspace", async () => {
    const pinia = createPinia();
    const settings = useSettingStore(pinia);
    settings.$patch({ language: "en-US", chatMode: "agent", toolApprovalMode: "alwaysAllow" });
    mockIPC(
      (command: string) => {
        if (command.startsWith("list_")) return [];
        return null;
      },
      { shouldMockEvents: true },
    );
    mockWindows("main");
    const quick = mount(ChatInputBar, {
      props: { appearance: "overlay", quickEntry: true, inlineComposer: true },
      global: { plugins: [pinia] },
    });
    await flushPromises();
    expect(quick.find(".approval-slot").exists()).toBe(false);
    await quick.get(".quick-options-btn").trigger("click");
    expect(quick.get(".input-footer .approval-slot button").text()).toContain("Full-access");
    await quick.get(".quick-options-btn").trigger("click");
    expect(quick.find(".approval-slot").exists()).toBe(false);

    const chat = mount(ChatInputBar, {
      props: { appearance: "overlay", inlineComposer: true },
      global: { plugins: [pinia] },
    });
    await flushPromises();
    expect(chat.get(".input-footer .approval-slot button").attributes("aria-label")).toContain(
      "Full-access",
    );

    const workbench = mount(ChatInputBar, {
      props: { appearance: "workbench" },
      global: { plugins: [pinia] },
    });
    await flushPromises();
    expect(workbench.get(".input-footer .approval-slot button").attributes("aria-label")).toContain(
      "Full-access",
    );
  });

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
    expect(wrapper.find(".model-effort").exists()).toBe(false);
    await wrapper.get(".model-slot button").trigger("click");
    await flushPromises();
    expect(wrapper.get(".model-search-input").exists()).toBe(true);
  });
});

describe("History message composer", () => {
  it("shares fast mode and the effort-to-model navigation with the main composer", async () => {
    const { wrapper, pinia, settings } = await mountQuickAsk(
      { id: "deepseek-flash", provider: "deepseek", ownedBy: "deepseek" },
      "history",
    );
    const footer = mount(UserMessageFooter, {
      props: { sessionId: "history", busy: false, canSend: true },
      attachTo: document.body,
      global: { plugins: [pinia] },
    });
    const next = String(!settings.fastMode);
    await footer.get(".fast-mode-btn").trigger("click");
    await flushPromises();
    for (const composer of [footer, wrapper]) {
      expect(composer.get(".fast-mode-btn").attributes("aria-pressed")).toBe(next);
    }
    await footer.get(".attach-trigger-btn").trigger("click");
    await flushPromises();
    const actions = document.querySelectorAll<HTMLButtonElement>(
      ".user-footer-picker-attach button",
    );
    expect(actions).toHaveLength(2);
    actions[0].click();
    await flushPromises();
    expect(footer.emitted("attach")).toHaveLength(1);
    expect(footer.findAll(".composer-model-controls button")).toHaveLength(1);
    await footer.get(".model-control").trigger("click");
    await flushPromises();
    expect(document.querySelector(".user-footer-picker .dsh-switch")).toBeTruthy();
    document.querySelector<HTMLButtonElement>(".user-footer-picker .thinking-model-link")!.click();
    await flushPromises();
    expect(document.querySelector(".user-footer-picker .model-picker-list")).toBeTruthy();
  });
});

it("keeps a removable inline quote beside the draft and attaches it only on send", async () => {
  const { wrapper } = await mountQuickAsk(
    { id: "deepseek-flash", provider: "deepseek", ownedBy: "deepseek" },
    "quote",
  );
  const target = { id: "reply-1", text: "Selected words" };
  wrapper.vm.setMessage("My question");
  wrapper.vm.selectReply(target);
  await flushPromises();
  expect(wrapper.get(".input-content .composer-reply").text()).toContain(target.text);
  expect(wrapper.get(".composer-editable").text()).toContain("My question");
  expect(wrapper.emitted("submit")).toBeUndefined();
  await wrapper.setProps({ sessionId: "different-session" });
  expect(wrapper.find(".composer-reply").exists()).toBe(false);
  await wrapper.setProps({ sessionId: "quote" });
  await flushPromises();
  wrapper.vm.setMessage("My question");
  wrapper.vm.selectReply(target);
  await flushPromises();
  await wrapper.get(".composer-reply button").trigger("click");
  expect(wrapper.find(".composer-reply").exists()).toBe(false);
  wrapper.vm.selectReply(target);
  await flushPromises();
  await wrapper.get(".send-btn").trigger("click");
  await flushPromises();
  expect(wrapper.emitted("submit")?.[0][0]).toBe(
    '<reply-to id="reply-1">\n> Selected words\n</reply-to>\n\nMy question',
  );
  expect(wrapper.find(".composer-reply").exists()).toBe(false);
});
