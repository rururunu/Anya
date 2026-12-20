/** @vitest-environment jsdom */
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { applyZoom, useSettingStore } from "./setting";
import { setAppSettings } from "@/services/ipc";
import type { AppSettings } from "@/types/setting";

let mockWindowLabel = "overlay";

vi.mock("@tauri-apps/api/webviewWindow", () => ({
  getCurrentWebviewWindow: () => ({
    label: mockWindowLabel,
  }),
}));

vi.mock("@/services/ipc", () => ({
  getAppSettings: vi.fn(),
  setAppSettings: vi.fn(),
}));

vi.mock("@/services/overlay/appearance", () => ({
  applyOpacity: vi.fn(),
  applyChromeFrostedGlass: vi.fn(),
}));

vi.mock("@/services/theme", () => ({
  applyThemeAppearance: vi.fn(),
}));

describe("applyZoom", () => {
  beforeEach(() => {
    document.documentElement.style.removeProperty("zoom");
    document.documentElement.style.removeProperty("--ui-zoom");
    delete document.documentElement.dataset.uiZoomed;
    delete document.documentElement.dataset.zoomShell;
  });

  it("applies scale handling to workbench window", () => {
    mockWindowLabel = "workbench";
    applyZoom(120);

    expect(document.documentElement.style.zoom).toBe("");
    expect(document.documentElement.style.getPropertyValue("--ui-zoom")).toBe("1.2");
    expect(document.documentElement.dataset.uiZoomed).toBe("true");
    expect(document.documentElement.dataset.zoomShell).toBe("workbench");
  });

  it("applies document zoom to regular auxiliary windows", () => {
    mockWindowLabel = "overlay";
    applyZoom(125);

    expect(document.documentElement.style.zoom).toBe("1.25");
    expect(document.documentElement.style.getPropertyValue("--ui-zoom")).toBe("1.25");
    expect(document.documentElement.dataset.uiZoomed).toBe("true");
    expect(document.documentElement.dataset.zoomShell).toBe("window");
  });
});

/** Every field set to a non-default value that survives normalization unchanged. */
const FULL_SETTINGS: AppSettings = {
  colorScheme: "dark",
  language: "en-US",
  deepseekApiKey: "sk-test",
  deepseekModels: [
    { id: "m1", disabled: false, custom: true },
    { id: "m2", disabled: true, custom: false },
  ],
  memoryEnabled: false,
  mem0ApiKey: "mem0-key",
  mem0UserId: "u-test",
  mem0BaseUrl: "https://mem0.example.com",
  webSearchEnabled: true,
  webSearchProvider: "tavily",
  serperApiKey: "serper-key",
  tavilyApiKey: "tavily-key",
  toolApprovalMode: "auto",
  chatMode: "image",
  lspEnabled: true,
  lspServers: [
    { id: "ts", languages: ["typescript"], command: "tsserver", args: ["--stdio"], enabled: true },
  ],
  mcpServers: [{ id: "fs", title: "FS", command: "mcp-fs", args: [], enabled: true }],
  smitheryApiKey: "smithery-key",
  enabledBuiltinSkills: ["skill-a"],
  opacity: 90,
  chromeFrostedGlass: true,
  chatModel: "my-model",
  chatModelProvider: "my-provider",
  multimodalModel: "mm-model",
  multimodalModelProvider: "mm-provider",
  imageModel: "img-model",
  imageModelProvider: "img-provider",
  imageProviders: [
    { id: "p1", name: "P1", baseUrl: "https://p1.example.com", apiKey: "k", models: "m" },
  ],
  imageStyleTemplates: [{ id: "t1", name: "T1", prompt: "draw" }],
  multimodalSplitAnalysis: true,
  largeContextEnabled: true,
  reasoningEffort: "high",
  reasoningLanguage: "zh",
  passToolReasoning: false,
  continueThinkingAfterTools: false,
  showReasoning: true,
  showExecutionProcess: true,
  showContextUsage: true,
  showCacheHit: true,
  showTokenBudget: true,
  agentWorkDisplay: "compact",
  chatPageStyle: "work",
  overlayPageStyle: "stream",
  fontCjk: "SimHei",
  fontLatin: "Calibri",
  fontMono: "Fira Code",
  fastMode: true,
  deepseekDshEnabled: false,
  multiModelCollaboration: true,
  collaborationModels: ["a", "b"],
  minimalCoding: true,
  zoom: 110,
  hardwareAccelerationEnabled: true,
  externalPluginGatewayEnabled: true,
  primaryHotkey: "Ctrl",
  primaryHotkeyEnabled: false,
  secondaryHotkey: "Ctrl+Space",
  secondaryHotkeyEnabled: false,
  workbenchShortcuts: { newChat: "Ctrl+J", find: "" },
  customProviders: [
    {
      id: "c1",
      name: "C1",
      baseUrl: "https://c1.example.com",
      apiKey: "k",
      models: "m1\nm2",
      disabledModels: "m2",
    },
  ],
  pixpinPinAiEnabled: false,
  snipastePinAiEnabled: false,
  onboardingCompleted: false,
  customThemes: [{ id: "theme1", name: "Theme", mode: "dark", tokens: { a: "b" }, updatedAt: 1 }],
  customBackground: { image: "path:C:/bg.png", opacity: 0.3, blur: 2, fit: "cover" },
};

describe("applySettings", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
  });

  it("copies every settings field onto the store (guards against dropped fields)", () => {
    const store = useSettingStore();
    const stateKeys = (Object.keys(store.$state) as (keyof AppSettings)[]).sort();

    // 1. Guard that every key in defaultSettings / store is present in FULL_SETTINGS
    expect(Object.keys(FULL_SETTINGS).sort()).toEqual(stateKeys);

    // 2. Guard that every field in FULL_SETTINGS is actually non-default
    const initialDefaults = { ...store.$state };
    for (const key of stateKeys) {
      expect(
        FULL_SETTINGS[key],
        `FULL_SETTINGS.${key} must differ from the default value`,
      ).not.toEqual(initialDefaults[key]);
    }

    // 3. Apply settings and assert every field (including secrets) was correctly copied
    store.applySettings(FULL_SETTINGS);

    for (const key of stateKeys) {
      expect(store.$state[key], `field "${key}" was not applied`).toEqual(FULL_SETTINGS[key]);
    }
  });

  it("defaults DeepSeek to dsh for legacy settings and accepts mode broadcasts", () => {
    const store = useSettingStore();
    expect(store.deepseekDshEnabled).toBe(true);
    store.applySettingsBroadcast(FULL_SETTINGS);
    expect(store.fastMode).toBe(true);
    expect(store.deepseekDshEnabled).toBe(false);
    const legacy = { ...FULL_SETTINGS };
    Reflect.deleteProperty(legacy, "deepseekDshEnabled");
    Reflect.deleteProperty(legacy, "fastMode");
    store.applySettings(legacy);
    expect(store.fastMode).toBe(false);
    expect(store.deepseekDshEnabled).toBe(true);
  });

  it("applyPublicSettings copies non-secret fields and preserves secrets", () => {
    const store = useSettingStore();
    const initialSecrets: Record<string, unknown> = {
      deepseekApiKey: store.deepseekApiKey,
      mem0ApiKey: store.mem0ApiKey,
      serperApiKey: store.serperApiKey,
      tavilyApiKey: store.tavilyApiKey,
      smitheryApiKey: store.smitheryApiKey,
    };

    store.applyPublicSettings(FULL_SETTINGS);

    // Secrets must NOT be overwritten by applyPublicSettings
    expect(store.deepseekApiKey).toBe(initialSecrets.deepseekApiKey);
    expect(store.mem0ApiKey).toBe(initialSecrets.mem0ApiKey);
    expect(store.serperApiKey).toBe(initialSecrets.serperApiKey);
    expect(store.tavilyApiKey).toBe(initialSecrets.tavilyApiKey);
    expect(store.smitheryApiKey).toBe(initialSecrets.smitheryApiKey);

    // Non-secret fields must be updated
    expect(store.colorScheme).toBe(FULL_SETTINGS.colorScheme);
    expect(store.language).toBe(FULL_SETTINGS.language);
    expect(store.deepseekModels).toEqual(FULL_SETTINGS.deepseekModels);
    expect(store.memoryEnabled).toBe(FULL_SETTINGS.memoryEnabled);
    expect(store.chatMode).toBe(FULL_SETTINGS.chatMode);
  });

  it("applies provider and secret changes from a settings broadcast", () => {
    const store = useSettingStore();
    const changed = {
      ...store.$state,
      deepseekApiKey: "new-deepseek-key",
      mem0ApiKey: "new-memory-key",
      serperApiKey: "new-search-key",
      reasoningEffort: "high" as const,
      toolApprovalMode: "auto" as const,
      customProviders: FULL_SETTINGS.customProviders,
      imageProviders: FULL_SETTINGS.imageProviders,
    };

    store.applySettingsBroadcast(changed);

    expect(store.deepseekApiKey).toBe(changed.deepseekApiKey);
    expect(store.mem0ApiKey).toBe(changed.mem0ApiKey);
    expect(store.serperApiKey).toBe(changed.serperApiKey);
    expect(store.reasoningEffort).toBe(changed.reasoningEffort);
    expect(store.toolApprovalMode).toBe(changed.toolApprovalMode);
    expect(store.customProviders).toEqual(changed.customProviders);
    expect(store.imageProviders).toEqual(changed.imageProviders);
  });

  it("updates only the approval mode without reapplying visual settings", async () => {
    const store = useSettingStore();
    const applySettings = vi.spyOn(store, "applySettings");
    vi.mocked(setAppSettings).mockResolvedValue({
      ...FULL_SETTINGS,
      toolApprovalMode: "alwaysAllow",
    });

    await store.update({ toolApprovalMode: "alwaysAllow" });

    expect(store.toolApprovalMode).toBe("alwaysAllow");
    expect(applySettings).not.toHaveBeenCalled();
    expect(setAppSettings).toHaveBeenCalledWith({ toolApprovalMode: "alwaysAllow" });
  });

  it("accepts another window's settings broadcast immediately after a composer update", async () => {
    const store = useSettingStore();
    vi.mocked(setAppSettings).mockResolvedValue({
      ...FULL_SETTINGS,
      toolApprovalMode: "alwaysAllow",
    });

    await store.update({ toolApprovalMode: "alwaysAllow" });
    store.applySettingsBroadcast({
      ...FULL_SETTINGS,
      toolApprovalMode: "alwaysAllow",
      deepseekApiKey: "changed-in-another-window",
      customProviders: [],
    });

    expect(store.deepseekApiKey).toBe("changed-in-another-window");
    expect(store.customProviders).toEqual([]);
  });

  it("updates reasoning effort without reapplying the full settings object", async () => {
    const store = useSettingStore();
    const applySettings = vi.spyOn(store, "applySettings");
    vi.mocked(setAppSettings).mockResolvedValue({
      ...FULL_SETTINGS,
      reasoningEffort: "high",
    });

    await store.update({ reasoningEffort: "high" });

    expect(store.reasoningEffort).toBe("high");
    expect(applySettings).not.toHaveBeenCalled();
    expect(setAppSettings).toHaveBeenCalledWith({ reasoningEffort: "high" });
  });
});
