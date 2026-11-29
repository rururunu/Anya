// @vitest-environment happy-dom
import { mount } from "@vue/test-utils";
import { reactive } from "vue";
import { expect, it, vi } from "vitest";
import AccountShortcutsPage from "./AccountShortcutsPage.vue";
import { boundAction } from "@/services/settings/workbenchShortcuts";

vi.mock("@/stores/setting", () => ({ useSettingStore: () => settings }));
const settings = reactive({
  language: "zh-CN",
  primaryHotkey: "Alt",
  secondaryHotkey: "Ctrl+Alt+Space",
  primaryHotkeyEnabled: true,
  secondaryHotkeyEnabled: true,
  workbenchShortcuts: {},
  update: vi.fn(async (patch) => {
    Object.assign(settings, patch);
  }),
});

it("records compound keys, rejects collisions, clears and restores a workbench binding", async () => {
  const page = mount(AccountShortcutsPage);
  const row = page.get('[aria-labelledby="shortcut-newChat"]');
  const record = row.get(".hotkey-record-btn");
  const original = new KeyboardEvent("keydown", { key: "n", ctrlKey: true });
  const custom = { code: "KeyJ", key: "J", ctrlKey: true, shiftKey: true };
  await record.trigger("click");
  await record.trigger("keydown", { code: "KeyK", key: "k", ctrlKey: true });
  expect(row.get("[role=alert]").text()).toContain("占用");
  await record.trigger("click");
  await record.trigger("keydown", custom);
  expect(boundAction(new KeyboardEvent("keydown", custom), settings.workbenchShortcuts)).toBe(
    "newChat",
  );
  expect(boundAction(original, settings.workbenchShortcuts)).toBeUndefined();
  await row.get("button:last-child").trigger("click");
  expect(record.text()).toBe("未绑定");
  expect(
    boundAction(new KeyboardEvent("keydown", custom), settings.workbenchShortcuts),
  ).toBeUndefined();
  await row.get('button[title="恢复默认"]').trigger("click");
  expect(boundAction(original, settings.workbenchShortcuts)).toBe("newChat");
  page.unmount();
});
