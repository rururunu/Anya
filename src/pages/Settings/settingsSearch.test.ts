import { describe, expect, it } from "vitest";
import { buildSettingDefinitions } from "./settingsDefinitions";
import { matchesStandaloneSettingsCategory } from "./settingsSearch";

it("lists the fast mode and DeepSeek dsh toggles under Agent capabilities", () => {
  const fields = buildSettingDefinitions("zh-CN", {
    appName: "Anya",
    appVersion: "test",
    appIdentifier: "test",
  });
  expect(fields.find((field) => field.id === "fastMode")).toMatchObject({
    category: "agent",
    group: "能力",
    type: "toggle",
    title: "急速模式（实验）",
  });
  expect(fields.find((field) => field.id === "deepseekDshEnabled")).toMatchObject({
    category: "agent",
    group: "能力",
    type: "toggle",
    title: "DeepSeek 使用 DSH 模式",
    keywords: expect.arrayContaining(["dsh", "deepseek"]),
  });
});

describe("standalone settings search", () => {
  it("finds localized provider fields", () => {
    expect(matchesStandaloneSettingsCategory("provider", "zh-CN", "官网 URL")).toBe(true);
    expect(matchesStandaloneSettingsCategory("provider", "en-US", "Official website")).toBe(true);
    expect(matchesStandaloneSettingsCategory("image", "zh-CN", "官网 URL")).toBe(false);
  });

  it("indexes independent settings pages", () => {
    expect(matchesStandaloneSettingsCategory("profile", "zh-CN", "昵称")).toBe(true);
    expect(matchesStandaloneSettingsCategory("profile", "en-US", "streak")).toBe(true);
    expect(matchesStandaloneSettingsCategory("workspace", "zh-CN", "文件夹")).toBe(true);
    expect(matchesStandaloneSettingsCategory("usage", "en-US", "Token usage")).toBe(true);
    expect(matchesStandaloneSettingsCategory("archive", "zh-CN", "恢复选中")).toBe(true);
  });
  it("finds the Components page by its Office component content", () => {
    expect(matchesStandaloneSettingsCategory("components", "zh-CN", "官方来源")).toBe(true);
    expect(matchesStandaloneSettingsCategory("components", "en-US", "PowerPoint")).toBe(true);
    expect(matchesStandaloneSettingsCategory("appearance", "en-US", "PowerPoint")).toBe(false);
  });
});
