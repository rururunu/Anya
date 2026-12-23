// @vitest-environment happy-dom
import { flushPromises, mount } from "@vue/test-utils";
import { beforeEach, describe, expect, it, vi } from "vitest";
import LocalMemoryManager from "./LocalMemoryManager.vue";

const { invoke, ask, reveal } = vi.hoisted(() => ({
  invoke: vi.fn(),
  ask: vi.fn(),
  reveal: vi.fn(),
}));
vi.mock("@/stores/setting", () => ({ useSettingStore: () => ({ language: "zh-CN" }) }));
vi.mock("@/services/ipc", () => ({ revealInExplorer: reveal }));
vi.mock("@tauri-apps/api/core", async (load) => ({
  ...(await load<typeof import("@tauri-apps/api/core")>()),
  invoke,
}));

const path = "C:\\Users\\Test User\\AppData\\Roaming\\Anya\\memory\\facts.jsonl";

async function openSettings() {
  const wrapper = mount(LocalMemoryManager, {
    global: { stubs: { AppConfirmDialog: { template: "<div />", methods: { ask } } } },
  });
  await flushPromises();
  return wrapper;
}

describe("local memory settings", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    invoke.mockResolvedValue(path);
  });

  it("requests only the file path and reveals it on click", async () => {
    const wrapper = await openSettings();
    expect(invoke.mock.calls).toEqual([["local_memory_path", { ensureExists: false }]]);
    expect(wrapper.text()).toContain(path);
    expect(wrapper.find("input, textarea, form, ul").exists()).toBe(false);
    expect(reveal).not.toHaveBeenCalled();
    await wrapper.get('[title="在资源管理器中显示"]').trigger("click");
    await flushPromises();
    expect(invoke).toHaveBeenLastCalledWith("local_memory_path", { ensureExists: true });
    expect(reveal).toHaveBeenCalledWith(path);
    wrapper.unmount();
  });

  it("requires confirmation and keeps the path after clearing personal memories", async () => {
    const wrapper = await openSettings();
    const clear = wrapper.findAll("button").find((button) => button.text() === "清空记忆")!;
    ask.mockResolvedValueOnce(false);
    await clear.trigger("click");
    await flushPromises();
    expect(ask).toHaveBeenCalledWith(
      expect.objectContaining({ title: "清空个人记忆？", tone: "danger" }),
    );
    expect(invoke).toHaveBeenCalledTimes(1);
    ask.mockResolvedValue(true);
    invoke.mockResolvedValueOnce(2).mockResolvedValueOnce(0);
    await clear.trigger("click");
    await flushPromises();
    expect(invoke).toHaveBeenLastCalledWith("clear_personal_memories");
    expect(wrapper.get('[role="status"]').text()).toBe("个人记忆已清空。");
    expect(wrapper.text()).toContain(path);
    await clear.trigger("click");
    await flushPromises();
    expect(wrapper.get('[role="status"]').text()).toBe("没有可清空的个人记忆。");
    wrapper.unmount();
  });

  it("hides raw errors and allows retry after a failed reveal or clear", async () => {
    const wrapper = await openSettings();
    reveal.mockRejectedValueOnce(new Error("internal details"));
    await wrapper.get(".memory-path").trigger("click");
    await flushPromises();
    expect(wrapper.get('[role="alert"]').text()).toContain("操作失败");
    ask.mockResolvedValueOnce(true);
    invoke.mockRejectedValueOnce("internal details");
    await wrapper
      .findAll("button")
      .find((button) => button.text() === "清空记忆")!
      .trigger("click");
    await flushPromises();
    expect(wrapper.get('[role="alert"]').text()).not.toContain("internal details");
    expect(wrapper.find("button:disabled").exists()).toBe(false);
    await wrapper.get(".memory-path").trigger("click");
    await flushPromises();
    expect(wrapper.find('[role="alert"]').exists()).toBe(false);
    wrapper.unmount();
  });
});
