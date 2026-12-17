// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";
import { nextTick } from "vue";
import SidebarProfileButton from "./SidebarProfileButton.vue";
import { saveLocalProfile } from "@/services/settings/localProfile";
import { DEFAULT_SETTINGS_CATEGORY } from "@/types/setting";

vi.mock("@/stores/setting", () => ({ useSettingStore: () => ({ language: "zh-CN" }) }));
vi.mock("@/components/chat/UserAvatar.vue", () => ({
  default: { template: "<span class='test-avatar' />" },
}));
const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", async (load) => ({
  ...(await load<typeof import("@tauri-apps/api/core")>()),
  invoke,
}));
const wrappers: ReturnType<typeof mount>[] = [];
beforeEach(() => localStorage.clear());
afterEach(() => wrappers.splice(0).forEach((wrapper) => wrapper.unmount()));

describe("sidebar profile entry", () => {
  it("opens shortcut management, the user directory and the log directory", async () => {
    const wrapper = mount(SidebarProfileButton, { props: { settingsLabel: "设置" } });
    wrappers.push(wrapper);
    async function select(label: string) {
      await wrapper.get(".sidebar-profile-button").trigger("click");
      const item = [...document.querySelectorAll<HTMLElement>("[role=menuitem]")].find(
        (button) => button.textContent?.trim() === label,
      );
      expect(item).toBeDefined();
      item!.click();
      await nextTick();
    }
    await select("快捷键管理");
    await select("打开用户目录");
    await select("打开日志目录");
    expect(wrapper.emitted("select")).toEqual([["shortcuts"]]);
    expect(invoke).toHaveBeenCalledWith("open_anya_user_dir");
    expect(invoke).toHaveBeenCalledWith("open_runtime_log");
  });
  it("uses personal profile as the default settings page", () => {
    expect(DEFAULT_SETTINGS_CATEGORY).toBe("profile");
  });
  it("shows the avatar and nickname, updates after profile editing and opens settings", async () => {
    const wrapper = mount(SidebarProfileButton, { props: { settingsLabel: "设置" } });
    wrappers.push(wrapper);
    expect(wrapper.find(".test-avatar").exists()).toBe(true);
    expect(wrapper.get(".sidebar-profile-name").text()).toBe("本地用户");
    saveLocalProfile({ displayName: "新昵称", handle: "local" });
    await nextTick();
    expect(wrapper.get(".sidebar-profile-name").text()).toBe("新昵称");
    await wrapper.get(".sidebar-settings-button").trigger("click");
    expect(wrapper.emitted("open")).toEqual([[]]);
    await wrapper.get(".sidebar-profile-button").trigger("click");
    await nextTick();
    const usage = [...document.querySelectorAll("button")].find((button) =>
      button.textContent?.includes("token 消耗详情"),
    );
    usage?.click();
    expect(wrapper.emitted("select")).toEqual([["usage"]]);
  });
});
