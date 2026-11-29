// @vitest-environment happy-dom
import { flushPromises, mount } from "@vue/test-utils";
import { describe, expect, it, vi } from "vitest";
import LocalMemoryManager from "./LocalMemoryManager.vue";

const { invoke, ask } = vi.hoisted(() => ({ invoke: vi.fn(), ask: vi.fn() }));
vi.mock("@/stores/setting", () => ({ useSettingStore: () => ({ language: "zh-CN" }) }));
vi.mock("@tauri-apps/api/core", async (load) => ({
  ...(await load<typeof import("@tauri-apps/api/core")>()),
  invoke,
}));

describe("local memory settings", () => {
  it("filters by content, preserves the draft on a failed edit and asks before deleting", async () => {
    const item = { id: "old", title: "开发工具", content: "pnpm" };
    invoke.mockResolvedValue([item]);
    const wrapper = mount(LocalMemoryManager, {
      global: { stubs: { AppConfirmDialog: { template: "<div />", methods: { ask } } } },
    });
    await flushPromises();
    const search = wrapper.get("input[type=search]");
    await search.setValue("missing");
    expect(wrapper.text()).toContain("没有找到匹配的记忆");
    await search.setValue("PNPM");
    await wrapper.get('[aria-label="编辑 开发工具"]').trigger("click");
    await wrapper.get("textarea").setValue("bun");
    invoke.mockRejectedValueOnce("Disk full");
    await wrapper.get("form").trigger("submit");
    await flushPromises();
    expect(wrapper.get('[role="alert"]').text()).toContain("Disk full");
    expect(wrapper.get("textarea").element.value).toBe("bun");
    invoke.mockResolvedValueOnce("old").mockResolvedValueOnce([{ ...item, content: "bun" }]);
    await wrapper.get("form").trigger("submit");
    await flushPromises();
    expect(invoke).toHaveBeenCalledWith("save_local_memory", {
      id: "old",
      title: "开发工具",
      content: "bun",
    });
    expect(wrapper.get("li").text()).toContain("bun");
    ask.mockResolvedValueOnce(false);
    await wrapper.get('[aria-label="删除 开发工具"]').trigger("click");
    await flushPromises();
    expect(invoke).not.toHaveBeenCalledWith("delete_local_memory", { id: "old" });
    ask.mockResolvedValueOnce(true);
    invoke.mockResolvedValueOnce(undefined).mockResolvedValueOnce([]);
    await wrapper.get('[aria-label="删除 开发工具"]').trigger("click");
    await flushPromises();
    expect(invoke).toHaveBeenCalledWith("delete_local_memory", { id: "old" });
    expect(wrapper.text()).toContain("本机还没有保存记忆");
    await wrapper
      .findAll("button")
      .find((b) => b.text() === "新增记忆")!
      .trigger("click");
    await wrapper.get("form input").setValue("新标题");
    await wrapper.get("textarea").setValue("新内容");
    await wrapper.get("form").trigger("submit");
    await flushPromises();
    expect(invoke).toHaveBeenCalledWith("save_local_memory", {
      id: null,
      title: "新标题",
      content: "新内容",
    });
    wrapper.unmount();
  });
});
