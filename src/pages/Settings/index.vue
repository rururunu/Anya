<template>
  <div
    class="settings-workbench"
    :class="{
      embedded: props.embedded,
      'has-custom-bg': hasCustomBg,
    }"
  >
    <AppConfirmDialog ref="approvalConfirmDialogRef" />
    <header v-if="!props.embedded" class="titlebar">
      <div class="titlebar-drag" data-tauri-drag-region @mousedown="onWindowDragMouseDown">
        <Settings2 class="titlebar-icon" :size="15" />
        <span class="titlebar-title" data-tauri-drag-region>{{ t.title }}</span>
      </div>

      <div class="titlebar-actions">
        <button
          type="button"
          class="titlebar-btn"
          :aria-label="t.minimize"
          @mousedown.prevent="minimize"
        >
          <Minus class="size-3.5" />
        </button>
        <button
          type="button"
          class="titlebar-btn close"
          :aria-label="t.close"
          @mousedown.prevent="close"
        >
          <X class="size-3.5" />
        </button>
      </div>
    </header>

    <div class="settings-body">
      <SidebarProvider
        class="settings-layout min-h-0 w-full flex-1 !min-h-0 [&_[data-slot=sidebar-wrapper]]:min-h-0"
      >
        <Sidebar collapsible="none" class="settings-nav">
          <div class="settings-nav-search">
            <Search :size="15" :stroke-width="1.8" aria-hidden="true" />
            <input
              v-model="settingsQuery"
              class="settings-search-input"
              type="search"
              :placeholder="tr(settingStore.language, 'settings.searchPlaceholder')"
              :aria-label="tr(settingStore.language, 'settings.searchPlaceholder')"
              @keydown.esc="settingsQuery = ''"
            />
          </div>
          <SidebarContent class="settings-nav-content peek-scrollbar">
            <p v-if="!filteredSections.length" class="settings-search-empty" role="status">
              {{ tr(settingStore.language, "settings.empty") }}
            </p>
            <SidebarGroup
              v-for="section in filteredSections"
              :key="section.id"
              class="settings-nav-group"
            >
              <SidebarGroupLabel class="settings-section-label">
                {{ section.label }}
              </SidebarGroupLabel>
              <SidebarMenu>
                <SidebarMenuItem v-for="navItem in section.categories" :key="navItem.id">
                  <SidebarMenuButton
                    class="settings-nav-item"
                    :is-active="activeCategory === navItem.id"
                    :title="navItem.label"
                    @click="activeCategory = navItem.id as CategoryId"
                  >
                    <span class="settings-nav-icon" aria-hidden="true">
                      <component :is="navItem.icon" :size="17" :stroke-width="1.8" />
                    </span>
                    <span class="settings-nav-label">{{ navItem.label }}</span>
                  </SidebarMenuButton>
                </SidebarMenuItem>
              </SidebarMenu>
            </SidebarGroup>
          </SidebarContent>
        </Sidebar>

        <SidebarInset class="settings-content-pane peek-pane">
          <header class="settings-pane-header">
            <h2>{{ fieldPageTitle }}</h2>
          </header>
          <div class="settings-scroll peek-scrollbar">
            <!-- No JS Transition: animated out-in + GSAP can leave this pane blank forever
                 when done() never fires (seen as white-screen/freeze on some WebView2 installs). -->
            <div :key="activeCategory" class="settings-panel">
              <p
                v-if="settingsQuery.trim() && !filteredSections.length"
                class="settings-search-empty"
                role="status"
              >
                {{ tr(settingStore.language, "shell.search.noMatchHint") }}
              </p>
              <ProfileSettings v-else-if="activeCategory === 'profile'" />
              <ProviderSettings v-else-if="activeCategory === 'provider'" />
              <ImageSettings v-else-if="activeCategory === 'image'" />
              <ArchiveSettings v-else-if="activeCategory === 'archive'" />
              <TokenUsageSettings v-else-if="activeCategory === 'usage'" />
              <OptionalComponentsSettings v-else-if="activeCategory === 'components'" />
              <AboutSettings
                v-else-if="activeCategory === 'about'"
                :name="appName"
                :version="appVersion"
                :identifier="appIdentifier"
              />
              <SettingFieldList
                v-else
                :items="visibleItems"
                :searching="Boolean(settingsQuery.trim())"
                :page-title="fieldPageTitle"
                :empty-text="t.empty"
                v-model:api-key-draft="apiKeyDraft"
                v-model:mem0-api-key-draft="mem0ApiKeyDraft"
                v-model:mem0-user-id-draft="mem0UserIdDraft"
                v-model:mem0-base-url-draft="mem0BaseUrlDraft"
                v-model:serper-api-key-draft="serperApiKeyDraft"
                v-model:tavily-api-key-draft="tavilyApiKeyDraft"
                @toggle="onToggle"
                @slider-change="onSliderChange"
                @color-scheme-change="onColorSchemeChange"
                @language-change="onLanguageChange"
                @zoom-change="onZoomChange"
                @reasoning-effort-change="onReasoningEffortChange"
                @reasoning-language-change="onReasoningLanguageChange"
                @tool-approval-mode-change="onToolApprovalModeChange"
                @agent-work-display-change="onAgentWorkDisplayChange"
                @web-search-provider-change="onWebSearchProviderChange"
                @default-model-change="onDefaultModelChange"
                @multimodal-model-change="onMultimodalModelChange"
                @image-model-change="onImageModelChange"
                @save-api-key="saveApiKey"
                @save-memory-settings="saveMemorySettings"
                @save-web-search-settings="saveWebSearchSettings"
              >
                <template #after-first-group>
                  <LocalMemoryManager v-if="activeCategory === 'memory'" />
                  <CustomThemeManager
                    v-if="activeCategory === 'appearance' && !settingsQuery.trim()"
                  />
                </template>
              </SettingFieldList>
            </div>
          </div>
        </SidebarInset>
      </SidebarProvider>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch, type Component } from "vue";
import { LogicalSize } from "@tauri-apps/api/dpi";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { markBootPhase, reportBootPhases } from "@/services/bootTiming";
import {
  Archive,
  Bot,
  BrainCircuit,
  Globe2,
  Info,
  Minus,
  Search,
  Package,
  Pin,
  Server,
  Settings2,
  WandSparkles,
  Workflow,
  X,
  BarChart3,
  UserRound,
} from "@lucide/vue";
import ArchiveSettings from "@/components/settings/ArchiveSettings.vue";
import TokenUsageSettings from "@/components/settings/TokenUsageSettings.vue";
import ProfileSettings from "@/components/settings/ProfileSettings.vue";
import OptionalComponentsSettings from "@/components/settings/OptionalComponentsSettings.vue";
import AboutSettings from "@/components/settings/AboutSettings.vue";
import ProviderSettings from "@/components/settings/ProviderSettings.vue";
import ImageSettings from "@/components/settings/ImageSettings.vue";
import SettingFieldList from "@/components/settings/SettingFieldList.vue";
import LocalMemoryManager from "@/components/settings/LocalMemoryManager.vue";
import CustomThemeManager from "@/components/settings/CustomThemeManager.vue";
import { onWindowDragMouseDown } from "@/services/overlay/windowDrag";
import { applyOpacity, reloadAppearanceWindow } from "@/services/overlay/appearance";
import { gsapSettingsNavMount, gsapSettingsNavUnmount } from "@/services/motion/gsapPresets";
import { getAppInfo } from "@/services/ipc";
import {
  Sidebar,
  SidebarContent,
  SidebarGroup,
  SidebarGroupLabel,
  SidebarInset,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarProvider,
} from "@/components/ui/sidebar";
import { useSettingStore } from "@/stores/setting";
import { useChatModelStore } from "@/stores/chatModel";
import { tr } from "@/services/i18n";
import { fullApprovalConfirmOptions } from "@/services/chat/fullApprovalConfirm";
import { AppConfirmDialog } from "@/components/ui/confirm-dialog";
import {
  buildSettingDefinitions,
  type CategoryId,
  type SettingDefinition,
} from "@/pages/Settings/settingsDefinitions";
import { matchesStandaloneSettingsCategory } from "@/pages/Settings/settingsSearch";
import {
  DEFAULT_SETTINGS_CATEGORY,
  type AppLanguage,
  type ColorScheme,
  type ReasoningLanguage,
  type ModelSelection,
  type WebSearchProvider,
  type ToolApprovalMode,
  type AgentWorkDisplay,
  isReasoningEffort,
} from "@/types/setting";

const settingStore = useSettingStore();
const chatModelStore = useChatModelStore();
const approvalConfirmDialogRef = ref<InstanceType<typeof AppConfirmDialog> | null>(null);
const appWindow = getCurrentWebviewWindow();
const props = withDefaults(
  defineProps<{
    embedded?: boolean;
    /** When set (e.g. deep-link from chat CTA), open this category. */
    category?: CategoryId;
  }>(),
  {
    embedded: false,
  },
);

const hasCustomBg = computed(() => {
  const currentThemeId = settingStore.colorScheme;
  const customTheme = settingStore.customThemes.find((t) => t.id === currentThemeId);
  return Boolean(customTheme?.background?.image || settingStore.customBackground?.image);
});

const SETTINGS_BASE_WIDTH = 880;
const SETTINGS_BASE_HEIGHT = 620;

async function resizeSettingsWindow() {
  const zoom = (settingStore.zoom || 100) / 100;
  const scaledWidth = SETTINGS_BASE_WIDTH * zoom;
  const scaledHeight = SETTINGS_BASE_HEIGHT * zoom;
  // Zoom rescales this window through an async native resize, so the window
  // reaches its scaled size a beat after the first frame. Timed to see whether
  // that beat is what reads as "the zoom arrives late".
  const startedAt = performance.now();
  await appWindow.setSize(new LogicalSize(scaledWidth, scaledHeight));
  markBootPhase(
    `settings resize ${Math.round(performance.now() - startedAt)}ms (zoom ${settingStore.zoom})`,
  );
  reportBootPhases("settings window");
}

function resolveSettingsCategory(category?: CategoryId): CategoryId {
  if (
    !category ||
    category === "mcp" ||
    category === "skills" ||
    category === "workspace" ||
    category === "history"
  ) {
    return DEFAULT_SETTINGS_CATEGORY;
  }
  return category;
}

const activeCategory = ref<CategoryId>(resolveSettingsCategory(props.category));

watch(
  () => props.category,
  (category) => {
    if (category) activeCategory.value = resolveSettingsCategory(category);
  },
);

const appName = ref("-");
const appVersion = ref("-");
const appIdentifier = ref("-");
const apiKeyDraft = ref("");
const mem0ApiKeyDraft = ref("");
const mem0UserIdDraft = ref("");
const mem0BaseUrlDraft = ref("");
const serperApiKeyDraft = ref("");
const tavilyApiKeyDraft = ref("");

watch(
  () =>
    [
      settingStore.deepseekApiKey,
      settingStore.mem0ApiKey,
      settingStore.mem0UserId,
      settingStore.mem0BaseUrl,
      settingStore.serperApiKey,
      settingStore.tavilyApiKey,
    ] as const,
  (current, previous) => {
    const drafts = [
      apiKeyDraft,
      mem0ApiKeyDraft,
      mem0UserIdDraft,
      mem0BaseUrlDraft,
      serperApiKeyDraft,
      tavilyApiKeyDraft,
    ];
    current.forEach((value, index) => {
      const draft = drafts[index]!;
      if (!previous || draft.value === previous[index]) draft.value = value;
    });
  },
  { immediate: true },
);
let settingsNavEl: Element | null = null;

const t = computed(() => {
  const language = settingStore.language;
  return {
    title: tr(language, "settings.title"),
    minimize: tr(language, "settings.minimize"),
    close: tr(language, "settings.close"),
    sidebarLabel: tr(language, "settings.sidebarLabel"),
    empty: tr(language, "settings.empty"),
    categories: {
      profile: tr(language, "settings.categories.profile"),
      appearance: tr(language, "settings.categories.appearance"),
      ai: tr(language, "settings.categories.ai"),
      image: tr(language, "settings.categories.image"),
      memory: tr(language, "settings.categories.memory"),
      search: tr(language, "settings.categories.search"),
      agent: tr(language, "settings.categories.agent"),
      pinTools: tr(language, "settings.categories.pinTools"),
      workspace: tr(language, "settings.categories.workspace"),
      history: tr(language, "settings.categories.history"),
      archive: tr(language, "settings.categories.archive"),
      usage: tr(language, "settings.categories.usage"),
      components: tr(language, "settings.categories.components"),
      about: tr(language, "settings.categories.about"),
      provider: tr(language, "settings.categories.provider"),
    },
  };
});

const categories = computed(() => [
  { id: "profile" as const, label: t.value.categories.profile, icon: UserRound },
  { id: "ai" as const, label: t.value.categories.ai, icon: Bot },
  { id: "image" as const, label: t.value.categories.image, icon: WandSparkles },
  { id: "provider" as const, label: t.value.categories.provider, icon: Server },
  { id: "agent" as const, label: t.value.categories.agent, icon: Workflow },
  { id: "archive" as const, label: t.value.categories.archive, icon: Archive },
  { id: "usage" as const, label: t.value.categories.usage, icon: BarChart3 },
  { id: "pinTools" as const, label: t.value.categories.pinTools, icon: Pin },
  {
    id: "memory" as const,
    label: t.value.categories.memory,
    icon: BrainCircuit,
  },
  { id: "search" as const, label: t.value.categories.search, icon: Globe2 },
  {
    id: "appearance" as const,
    label: t.value.categories.appearance,
    icon: Settings2,
  },
  { id: "components" as const, label: t.value.categories.components, icon: Package },
  { id: "about" as const, label: t.value.categories.about, icon: Info },
]);

type SettingsNavItem = { id: string; label: string; icon?: Component };
const settingsQuery = ref("");
const matchesSetting = (item: SettingDefinition) =>
  [item.title, item.description, item.path, ...item.keywords]
    .join(" ")
    .toLocaleLowerCase()
    .includes(settingsQuery.value.trim().toLocaleLowerCase());
const filteredSections = computed(() =>
  categorySections.value
    .map((section) => ({
      ...section,
      categories: section.categories.filter(
        (category) =>
          !settingsQuery.value.trim() ||
          category.label
            .toLocaleLowerCase()
            .includes(settingsQuery.value.trim().toLocaleLowerCase()) ||
          settingDefinitions.value.some(
            (item) => item.category === category.id && matchesSetting(item),
          ) ||
          matchesStandaloneSettingsCategory(
            category.id,
            settingStore.language,
            settingsQuery.value,
          ),
      ),
    }))
    .filter((section) => section.categories.length),
);

const categorySections = computed(() => {
  const byId = new Map(categories.value.map((category) => [category.id, category]));
  type SettingsNavId = (typeof categories.value)[number]["id"];
  const section = (
    id: string,
    label: string,
    ids: SettingsNavId[],
  ): { id: string; label: string; categories: SettingsNavItem[] } => ({
    id,
    label,
    categories: ids.flatMap((categoryId) => {
      const category = byId.get(categoryId);
      return category ? [category] : [];
    }),
  });
  const language = settingStore.language;
  return [
    section("general", tr(language, "settings.sections.general"), ["profile", "appearance"]),
    section("intelligence", tr(language, "settings.sections.intelligence"), [
      "provider",
      "ai",
      "image",
      "pinTools",
      "agent",
      "memory",
      "search",
    ]),
    section("data", tr(language, "settings.sections.data"), ["archive", "usage"]),
    section("system", tr(language, "settings.sections.system"), ["components", "about"]),
  ];
});

const settingDefinitions = computed<SettingDefinition[]>(() =>
  buildSettingDefinitions(settingStore.language, {
    appName: appName.value,
    appVersion: appVersion.value,
    appIdentifier: appIdentifier.value,
  }),
);

const visibleItems = computed(() =>
  settingDefinitions.value.filter(
    (item) =>
      item.category === activeCategory.value &&
      (!settingsQuery.value.trim() ||
        matchesSetting(item) ||
        categories.value
          .find((category) => category.id === activeCategory.value)
          ?.label.toLocaleLowerCase()
          .includes(settingsQuery.value.trim().toLocaleLowerCase())),
  ),
);
watch(filteredSections, (sections) => {
  if (!settingsQuery.value.trim()) return;
  const results = sections.flatMap((section) => section.categories);
  if (results.length && !results.some((category) => category.id === activeCategory.value)) {
    activeCategory.value = results[0].id as CategoryId;
  }
});

const fieldPageTitle = computed(() => {
  const id = activeCategory.value;
  return t.value.categories[id as keyof typeof t.value.categories] ?? "";
});

function minimize() {
  void appWindow.minimize();
}

function close() {
  void appWindow.hide();
}

function onColorSchemeChange(value: unknown) {
  if (typeof value !== "string") {
    return;
  }
  const scheme = value.startsWith("builtin:")
    ? value.slice("builtin:".length)
    : value.startsWith("custom:")
      ? value.slice("custom:".length)
      : value;
  if (!scheme || scheme === settingStore.colorScheme) {
    return;
  }
  void (async () => {
    await settingStore.update({
      colorScheme: scheme as ColorScheme,
    });
    reloadAppearanceWindow();
  })();
}

function onLanguageChange(value: unknown) {
  if (typeof value !== "string") {
    return;
  }
  void settingStore.update({ language: value as AppLanguage });
}

function onZoomChange(value: unknown) {
  if (typeof value !== "string") {
    return;
  }
  const zoomVal = parseFloat(value);
  if (isNaN(zoomVal)) {
    return;
  }
  void settingStore.update({ zoom: zoomVal });
}

function onReasoningEffortChange(value: unknown) {
  if (typeof value !== "string" || !isReasoningEffort(value)) {
    return;
  }
  void settingStore.update({ reasoningEffort: value });
}

function onReasoningLanguageChange(value: unknown) {
  if (typeof value !== "string") {
    return;
  }
  void settingStore.update({ reasoningLanguage: value as ReasoningLanguage });
}

let opacityDebounceTimer: ReturnType<typeof setTimeout> | null = null;

function onSliderChange(id: string, value: number) {
  if (id === "opacity") {
    void applyOpacity(value);
    if (opacityDebounceTimer) clearTimeout(opacityDebounceTimer);
    opacityDebounceTimer = setTimeout(() => {
      void settingStore.update({ opacity: value });
    }, 120);
  }
}

async function saveApiKey() {
  if (apiKeyDraft.value === settingStore.deepseekApiKey) {
    return;
  }
  await settingStore.update({ deepseekApiKey: apiKeyDraft.value.trim() });
  await chatModelStore.refresh();
}

function isModelSelection(value: unknown): value is ModelSelection {
  if (!value || typeof value !== "object") return false;
  const selection = value as Partial<ModelSelection>;
  return typeof selection.id === "string" && typeof selection.provider === "string";
}

function onDefaultModelChange(value: unknown) {
  if (!isModelSelection(value) || !value.id.trim()) return;
  void settingStore.update({
    chatModel: value.id,
    chatModelProvider: value.provider,
  });
}

function onMultimodalModelChange(value: unknown) {
  if (!isModelSelection(value) || !value.id.trim()) return;
  void settingStore.update({
    multimodalModel: value.id,
    multimodalModelProvider: value.provider,
  });
}

function onImageModelChange(value: unknown) {
  if (!isModelSelection(value) || !value.id.trim()) return;
  void settingStore.update({
    imageModel: value.id,
    imageModelProvider: value.provider,
  });
}

function onToggle(id: string) {
  if (id === "externalPluginGatewayEnabled") {
    void settingStore.update({
      externalPluginGatewayEnabled: !settingStore.externalPluginGatewayEnabled,
    });
  }
  if (id === "hardwareAccelerationEnabled") {
    void settingStore.update({
      hardwareAccelerationEnabled: !settingStore.hardwareAccelerationEnabled,
    });
  }
  if (id === "memoryEnabled") {
    void settingStore.update({ memoryEnabled: !settingStore.memoryEnabled });
  }
  if (id === "webSearchEnabled") {
    void settingStore.update({
      webSearchEnabled: !settingStore.webSearchEnabled,
      serperApiKey: serperApiKeyDraft.value.trim(),
      tavilyApiKey: tavilyApiKeyDraft.value.trim(),
    });
  }
  if (id === "fastMode") {
    void settingStore.update({ fastMode: !settingStore.fastMode });
  }
  if (id === "deepseekDshEnabled") {
    void settingStore.update({ deepseekDshEnabled: !settingStore.deepseekDshEnabled });
  }
  if (id === "lspEnabled") {
    void settingStore.update({ lspEnabled: !settingStore.lspEnabled });
  }
  if (id === "passToolReasoning") {
    void settingStore.update({
      passToolReasoning: !settingStore.passToolReasoning,
    });
  }
  if (id === "continueThinkingAfterTools") {
    void settingStore.update({
      continueThinkingAfterTools: !settingStore.continueThinkingAfterTools,
    });
  }
  if (id === "showReasoning") {
    void settingStore.update({ showReasoning: !settingStore.showReasoning });
  }
  if (id === "showExecutionProcess") {
    void settingStore.update({ showExecutionProcess: !settingStore.showExecutionProcess });
  }
  if (id === "showContextUsage") {
    void settingStore.update({ showContextUsage: !settingStore.showContextUsage });
  }
  if (id === "showCacheHit") {
    void settingStore.update({ showCacheHit: !settingStore.showCacheHit });
  }
  if (id === "showTokenBudget") {
    void settingStore.update({ showTokenBudget: !settingStore.showTokenBudget });
  }
  if (id === "multimodalSplitAnalysis") {
    void settingStore.update({
      multimodalSplitAnalysis: !settingStore.multimodalSplitAnalysis,
    });
  }
  if (id === "largeContextEnabled") {
    void settingStore.update({
      largeContextEnabled: !settingStore.largeContextEnabled,
    });
  }
  if (id === "pixpinPinAiEnabled") {
    void settingStore.update({
      pixpinPinAiEnabled: !settingStore.pixpinPinAiEnabled,
    });
  }
  if (id === "snipastePinAiEnabled") {
    void settingStore.update({
      snipastePinAiEnabled: !settingStore.snipastePinAiEnabled,
    });
  }
  if (id === "minimalCoding") {
    void settingStore.update({
      minimalCoding: !settingStore.minimalCoding,
    });
  }
}

async function onToolApprovalModeChange(value: unknown) {
  if (value !== "ask" && value !== "auto" && value !== "alwaysAllow") return;
  if (value === settingStore.toolApprovalMode) return;
  if (value === "alwaysAllow") {
    const confirmed = await approvalConfirmDialogRef.value?.ask(
      fullApprovalConfirmOptions(settingStore.language),
    );
    if (!confirmed) return;
  }
  void settingStore.update({ toolApprovalMode: value as ToolApprovalMode });
}

function onAgentWorkDisplayChange(value: unknown) {
  if (value !== "detailed" && value !== "compact") return;
  void settingStore.update({ agentWorkDisplay: value as AgentWorkDisplay });
}

function saveMemorySettings() {
  void settingStore.update({
    mem0ApiKey: mem0ApiKeyDraft.value.trim(),
    mem0UserId: mem0UserIdDraft.value.trim() || "peek-user",
    mem0BaseUrl: mem0BaseUrlDraft.value.trim() || "https://api.mem0.ai/v1",
  });
}

function saveWebSearchSettings() {
  void settingStore.update({
    serperApiKey: serperApiKeyDraft.value.trim(),
    tavilyApiKey: tavilyApiKeyDraft.value.trim(),
  });
}

function onWebSearchProviderChange(value: unknown) {
  if (value !== "serper" && value !== "tavily") return;
  void settingStore.update({
    webSearchProvider: value as WebSearchProvider,
    serperApiKey: serperApiKeyDraft.value.trim(),
    tavilyApiKey: tavilyApiKeyDraft.value.trim(),
  });
}

onMounted(async () => {
  void chatModelStore.fetch();

  const info = await getAppInfo();
  appName.value = info.name;
  appVersion.value = info.version;
  appIdentifier.value = info.identifier;

  if (!props.embedded) {
    await resizeSettingsWindow();
  }

  await nextTick();
  const navEl = document.querySelector(".settings-nav");
  settingsNavEl = navEl;
  if (navEl) gsapSettingsNavMount(navEl);
});

onUnmounted(() => {
  if (opacityDebounceTimer) {
    clearTimeout(opacityDebounceTimer);
    opacityDebounceTimer = null;
  }
  gsapSettingsNavUnmount(settingsNavEl);
  settingsNavEl = null;
});

watch(
  () => settingStore.zoom,
  async () => {
    if (!props.embedded) {
      await resizeSettingsWindow();
    }
  },
);
</script>

<style scoped>
.settings-nav-search {
  position: relative;
  flex: none;
  display: flex;
  align-items: center;
  height: 56px;
  padding: 0 12px;
}
.settings-nav-search svg {
  position: absolute;
  left: 24px;
  top: 50%;
  transform: translateY(-50%);
  color: var(--peek-muted);
  pointer-events: none;
}
.settings-pane-header {
  flex: none;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  height: 56px;
  padding: 0 48px 0 28px;
}
.settings-pane-header h2 {
  margin: 0;
  min-width: 0;
  overflow: hidden;
  color: var(--peek-text);
  font-size: 14px;
  font-weight: 600;
  letter-spacing: -0.01em;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.settings-search-input {
  box-sizing: border-box;
  width: 100%;
  height: 34px;
  margin: 0;
  padding: 0 12px 0 32px;
  border: 0;
  border-radius: 8px;
  background: color-mix(in srgb, var(--peek-text) 6%, transparent);
  color: var(--peek-text);
  font-size: 13px;
}
.settings-search-input:focus-visible {
  outline: none;
  box-shadow: 0 0 0 1px color-mix(in srgb, var(--peek-text) 18%, transparent);
}
.settings-search-empty {
  padding: 10px 14px;
  font-size: 13px;
  color: var(--peek-muted);
}
.settings-workbench {
  --settings-chrome-bg: color-mix(in srgb, var(--peek-sidebar) 92%, var(--peek-bg));
  width: 100%;
  height: 100%;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--settings-chrome-bg);
  color: var(--peek-text);
  font-family: var(--font-sans);
  container-type: inline-size;
  container-name: settings;
}

.settings-workbench.embedded {
  --settings-chrome-bg: var(--workbench-navigation-bg, var(--peek-sidebar));
}

.titlebar {
  position: relative;
  flex: none;
  height: 42px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  background: var(--settings-chrome-bg);
  user-select: none;
}

.titlebar-drag {
  min-width: 0;
  height: 100%;
  display: flex;
  flex: 1;
  align-items: center;
  gap: 9px;
  padding: 0 14px;
}

.titlebar-icon {
  flex: none;
  color: var(--peek-muted);
}

.titlebar-title {
  position: absolute;
  left: calc(var(--nav-col, 250px) + (100% - var(--nav-col, 250px)) / 2);
  max-width: min(40%, 360px);
  transform: translateX(-50%);
  overflow: hidden;
  font-size: 13px;
  font-weight: 650;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.titlebar-actions {
  height: 100%;
  display: flex;
  align-items: center;
}

.settings-body {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--settings-chrome-bg);
}

:global(html.chrome-frosted-glass) .settings-workbench,
:global(html.chrome-frosted-glass) .settings-workbench.embedded,
:global(html.chrome-frosted-glass) .settings-body {
  background: transparent;
}

.settings-nav {
  width: var(--nav-col, 250px) !important;
  min-width: var(--nav-col, 250px) !important;
  max-width: var(--nav-col, 250px) !important;
  flex: none;
  background: var(--settings-chrome-bg);
  transition:
    width 160ms ease,
    min-width 160ms ease;
}

.embedded .settings-nav {
  width: min(var(--settings-nav-width), 46%) !important;
  min-width: 0 !important;
  max-width: none !important;
  color: var(--peek-sidebar-text, var(--peek-text));
}

.embedded .settings-nav,
.embedded .settings-content-pane,
.embedded .settings-pane-header,
.embedded .settings-body {
  background: var(--peek-list-bg) !important;
}

.embedded .settings-nav-content {
  padding: 2px 8px 14px;
}

.embedded .settings-panel :deep(.settings-page) {
  padding-top: 4px;
}

.embedded .settings-panel :deep(.profile-page) {
  padding-top: 8px;
}

.embedded .settings-panel :deep(.settings-page-header-main) {
  display: none;
}

.embedded .settings-panel :deep(.settings-page-header:not(:has(.settings-page-header-actions))) {
  display: none;
}

.embedded .settings-panel :deep(.settings-page-header) {
  justify-content: flex-end;
  margin-bottom: 8px;
}

.embedded .settings-nav-group + .settings-nav-group {
  border-top: 0;
  padding-top: 0;
}

.settings-content-pane {
  position: relative;
  z-index: 1;
  min-width: 0;
  min-height: 0;
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid color-mix(in srgb, var(--peek-border) 62%, transparent);
  border-right: 0;
  border-bottom: 0;
  border-radius: var(--peek-pane-radius, 20px) 0 0 0;
  background: var(--peek-list-bg) !important;
  box-shadow: var(--peek-pane-shadow, none);
}

.embedded .settings-content-pane {
  border: 0;
  border-radius: 0;
  box-shadow: none;
}

.embedded.has-custom-bg .settings-content-pane {
  background: color-mix(in srgb, var(--peek-list-bg) 40%, transparent) !important;
}

.settings-workbench.is-glass,
.settings-workbench.is-glass.embedded,
.settings-workbench.is-glass .settings-body,
.settings-workbench.is-glass .titlebar,
.settings-workbench.is-glass .settings-nav,
.settings-workbench.is-glass :deep([data-slot="sidebar"]),
.settings-workbench.is-glass :deep([data-slot="sidebar-wrapper"]),
.settings-workbench.has-custom-bg,
.settings-workbench.has-custom-bg.embedded,
.settings-workbench.has-custom-bg .settings-body,
.settings-workbench.has-custom-bg .titlebar,
.settings-workbench.has-custom-bg .settings-nav,
.settings-workbench.has-custom-bg :deep([data-slot="sidebar"]),
.settings-workbench.has-custom-bg :deep([data-slot="sidebar-wrapper"]) {
  background: transparent !important;
  box-shadow: none;
}

.settings-workbench :deep([data-slot="sidebar-wrapper"]) {
  flex: 1;
  min-height: 0;
  height: auto;
  overflow: visible;
}

.settings-workbench.is-glass:not(.embedded) {
  position: relative;
}

.settings-workbench.is-glass:not(.embedded) .glass-chrome {
  display: block;
  position: absolute;
  inset: 0;
  z-index: 0;
  pointer-events: none;
  background: var(--workbench-glass-fill);
  backdrop-filter: blur(20px) saturate(1.25);
  -webkit-backdrop-filter: blur(20px) saturate(1.25);
}

.settings-workbench.is-glass:not(.embedded) .titlebar,
.settings-workbench.is-glass:not(.embedded) .settings-body {
  position: relative;
  z-index: 1;
}

.glass-chrome {
  display: none;
}

.settings-scroll {
  flex: 1;
  min-height: 0;
  overflow-x: hidden;
  overflow-y: auto;
  padding-right: 1px;
  display: flex;
  flex-direction: column;
  border-radius: inherit;
}

.settings-nav-content {
  overflow-y: auto;
  padding: 8px 8px 20px;
}

.settings-nav-group {
  padding: 0 0 12px;
}

.settings-nav-group + .settings-nav-group {
  border-top: 1px solid color-mix(in srgb, var(--peek-border) 38%, transparent);
  padding-top: 12px;
}

.settings-section-label {
  height: 27px;
  padding: 0 10px;
  color: var(--peek-faint);
  font-size: var(--peek-font-xs);
  font-weight: 650;
}

.settings-nav :deep([data-slot="sidebar-menu-button"]),
.settings-nav-item {
  position: relative;
  height: 36px;
  gap: 9px;
  padding: 0 12px;
  border-radius: var(--peek-radius-md, 10px);
  background: transparent;
  color: var(--peek-sidebar-muted, var(--peek-muted));
  font-size: var(--peek-font-sm);
  letter-spacing: 0;
}

.settings-nav-icon {
  display: inline-flex;
  width: 22px;
  height: 22px;
  flex: none;
  align-items: center;
  justify-content: center;
  border-radius: 7px;
  color: var(--peek-sidebar-muted, var(--peek-muted));
}

.settings-nav :deep([data-slot="sidebar-menu-button"]:hover) .settings-nav-icon,
.settings-nav :deep([data-slot="sidebar-menu-button"][data-active="true"]) .settings-nav-icon {
  color: var(--peek-sidebar-text, var(--peek-text));
}

.settings-nav :deep([data-slot="sidebar-menu-button"][data-active="true"]) .settings-nav-icon {
  background: transparent;
}

.settings-nav :deep([data-slot="sidebar-menu-button"]:hover) {
  background: var(--peek-row-hover);
  color: var(--peek-sidebar-text, var(--peek-text));
}

.settings-nav :deep([data-slot="sidebar-menu-button"][data-active="true"]) {
  background: var(--workbench-navigation-selected, var(--peek-row-hover));
  color: var(--peek-active-fg, var(--peek-sidebar-text, var(--peek-text)));
  font-weight: 600;
}

.settings-nav-label {
  display: inline-block;
  min-width: 2.75em;
  font-variant-numeric: tabular-nums;
}

.settings-panel {
  flex: 1;
  min-height: 100%;
  width: 100%;
  min-width: 0;
  display: flex;
  flex-direction: column;
  align-items: stretch;
}

.titlebar-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 42px;
  height: 100%;
  margin: 0;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--peek-muted);
  cursor: default;
}

.titlebar-btn:hover {
  background: var(--peek-hover-bg);
  color: var(--peek-text);
}

.titlebar-btn.close:hover {
  background: var(--peek-danger);
  color: var(--peek-primary-foreground, #fff);
}
</style>
