<template>
  <aside
    class="subagent-sidebar"
    :class="{ embedded }"
    data-tauri-drag-region="false"
    :aria-label="sidebarTitle"
  >
    <header v-if="!embedded" class="subagent-sidebar-header">
      <SubagentIcon :size="15" />
      <strong>{{ sidebarTitle }}</strong>
      <button type="button" class="close-button" @click="emit('close')"><X :size="14" /></button>
    </header>

    <template v-if="agentEntries.length">
      <nav
        ref="tabsRef"
        class="subagent-tabs peek-card-tabs"
        role="tablist"
        :aria-label="sidebarTitle"
        @wheel="scrollTabs"
      >
        <div
          v-for="entry in agentEntries"
          :key="entry.id"
          class="subagent-tab-shell peek-card-tab"
          :class="{ active: entry.id === activeEntry?.id }"
        >
          <button
            :id="`subagent-tab-${entry.id}`"
            type="button"
            role="tab"
            class="subagent-tab"
            :aria-selected="entry.id === activeEntry?.id"
            :aria-controls="`subagent-panel-${entry.id}`"
            :title="entry.title"
            @click="activeId = entry.id"
          >
            <SubagentAvatar :entry-id="entry.id" :size="18" />
            <span>{{ entry.title }}</span>
          </button>
          <button
            type="button"
            class="subagent-tab-close"
            :aria-label="closeTabLabel"
            :title="closeTabLabel"
            @click.stop="emit('closeEntry', entry.id)"
          >
            <X :size="11" />
          </button>
        </div>
      </nav>

      <section
        v-if="activeEntry"
        :id="`subagent-panel-${activeEntry.id}`"
        class="subagent-panel peek-scrollbar"
        role="tabpanel"
        :aria-labelledby="`subagent-tab-${activeEntry.id}`"
      >
        <header class="subagent-panel-header">
          <div class="subagent-identity">
            <SubagentAvatar :entry-id="activeEntry.id" :size="22" />
            <strong :title="activeEntry.title">{{ activeEntry.title }}</strong>
            <span class="agent-status" :class="activeEntry.status">
              {{ statusLabel(activeEntry.status) }}
            </span>
          </div>
          <div v-if="activeEntry.model" class="subagent-model-row">
            <span>{{ modelLabel }}</span>
            <code>{{ activeEntry.model }}</code>
          </div>
        </header>

        <div class="subagent-work">
          <section
            class="subagent-task-details"
            :class="{ open: isTaskDetailsOpen(activeEntry.id) }"
          >
            <button
              type="button"
              class="subagent-task-toggle"
              :aria-expanded="isTaskDetailsOpen(activeEntry.id)"
              :aria-controls="`subagent-task-${activeEntry.id}`"
              data-tauri-drag-region="false"
              @click="toggleTaskDetails(activeEntry.id)"
            >
              <ChevronRight :size="12" />
              <span>{{ taskDetailsLabel }}</span>
            </button>
            <div
              v-show="isTaskDetailsOpen(activeEntry.id)"
              :id="`subagent-task-${activeEntry.id}`"
              class="subagent-task-body"
            >
              <Markdown :content="activeEntry.task" />
              <AgentWorkDetails
                :message="activeEntry.message"
                :language="settingStore.language"
                :show-reasoning="settingStore.showReasoning"
                :show-execution-process="settingStore.showExecutionProcess"
                :display-mode="settingStore.agentWorkDisplay"
              />
            </div>
          </section>
          <Markdown v-if="activeEntry.message.content" :content="activeEntry.message.content" />
          <p
            v-if="
              activeEntry.status === 'running' &&
              !activeEntry.children.length &&
              !activeEntry.message.content
            "
            class="agent-waiting"
          >
            {{ waitingLabel }}
          </p>
        </div>
      </section>
    </template>

    <p v-else class="subagent-empty">{{ emptyLabel }}</p>
  </aside>
</template>

<script setup lang="ts">
import SubagentAvatar from "./SubagentAvatar.vue";
import { computed, ref, watch } from "vue";
import { ChevronRight, X } from "@lucide/vue";
import AgentWorkDetails from "@/components/chat/AgentWorkDetails.vue";
import Markdown from "@/components/chat/Markdown.vue";
import SubagentIcon from "@/components/chat/SubagentIcon.vue";
import { useSettingStore } from "@/stores/setting";
import { tr } from "@/services/i18n";
import {
  listSubagentEntries,
  buildSubagentViewMessage,
  type SubagentPanelEntry,
} from "@/services/chat/subagentPanel";
import type { ToolActivity } from "@/types/chat";

const props = withDefaults(
  defineProps<{
    activities: ToolActivity[];
    allActivities: ToolActivity[];
    openedEntryIds?: string[];
    selectedEntryId?: string;
    embedded?: boolean;
  }>(),
  { openedEntryIds: () => [], selectedEntryId: "", embedded: false },
);
const emit = defineEmits<{ close: []; closeEntry: [entryId: string] }>();
const settingStore = useSettingStore();
const activeId = ref("");
const tabsRef = ref<HTMLElement | null>(null);
const openTaskDetails = ref(new Set<string>());

const sidebarTitle = computed(() => tr(settingStore.language, "subagent.title"));
const emptyLabel = computed(() => tr(settingStore.language, "subagent.empty"));
const waitingLabel = computed(() => tr(settingStore.language, "subagent.waiting"));
const closeTabLabel = computed(() => tr(settingStore.language, "subagent.closeTab"));
const taskDetailsLabel = computed(() => tr(settingStore.language, "subagent.taskDetails"));
const modelLabel = computed(() => tr(settingStore.language, "subagent.model"));

const agentEntries = computed(() => {
  const opened = new Set(props.openedEntryIds);
  return listSubagentEntries(props.allActivities, settingStore.language).flatMap((entry) => {
    const parent = props.activities.find((item) => item.id === entry.parentActivityId);
    if (!parent || !opened.has(entry.entryId)) return [];
    return [
      {
        ...entry,
        id: entry.entryId,
        message: buildSubagentViewMessage(entry, parent, props.allActivities),
      },
    ];
  });
});

const activeEntry = computed(
  () => agentEntries.value.find((entry) => entry.id === activeId.value) ?? agentEntries.value[0],
);

watch(
  () => agentEntries.value.map((entry) => entry.id).join("|"),
  () => {
    if (!agentEntries.value.some((entry) => entry.id === activeId.value)) {
      activeId.value = agentEntries.value[0]?.id ?? "";
    }
  },
  { immediate: true },
);

watch(
  () => props.selectedEntryId,
  (entryId) => {
    if (entryId && agentEntries.value.some((entry) => entry.id === entryId)) {
      activeId.value = entryId;
    }
  },
  { immediate: true },
);

function scrollTabs(event: WheelEvent) {
  const tabs = tabsRef.value;
  if (!tabs || tabs.scrollWidth <= tabs.clientWidth) return;
  event.preventDefault();
  tabs.scrollLeft += Math.abs(event.deltaY) >= Math.abs(event.deltaX) ? event.deltaY : event.deltaX;
}

function isTaskDetailsOpen(entryId: string) {
  return openTaskDetails.value.has(entryId);
}

function toggleTaskDetails(entryId: string) {
  const next = new Set(openTaskDetails.value);
  if (next.has(entryId)) next.delete(entryId);
  else next.add(entryId);
  openTaskDetails.value = next;
}

function statusLabel(status: SubagentPanelEntry["status"]) {
  if (status === "cancelled") return tr(settingStore.language, "mascotState.cancelled");
  if (status === "running") return tr(settingStore.language, "subagent.running");
  if (status === "error") return tr(settingStore.language, "subagent.failed");
  return tr(settingStore.language, "subagent.done");
}
</script>

<style scoped>
.subagent-sidebar {
  flex: none;
  box-sizing: border-box;
  width: 400px;
  min-width: 360px;
  height: 100%;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  padding-top: 34px;
  color: var(--peek-text);
  background: transparent;
}
.subagent-sidebar.embedded {
  flex: 1;
  width: 100%;
  min-width: 0;
  padding-top: 0;
}
.subagent-sidebar-header {
  flex: none;
  min-height: 40px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 8px 0 12px;
  border-bottom: 1px solid var(--peek-border);
}
.subagent-sidebar-header strong {
  font-size: 12px;
}
.close-button {
  margin-left: auto;
  width: 27px;
  height: 27px;
  display: inline-grid;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--peek-muted);
  cursor: pointer;
}
.close-button:hover {
  color: var(--peek-text);
  background: var(--peek-hover-bg);
}
.subagent-tabs {
  flex: none;
}
.subagent-tab-shell {
  flex: 0 0 200px;
  width: 200px;
  min-width: 200px;
  max-width: 260px;
}
.subagent-tab {
  flex: 1;
  min-width: 0;
  height: 100%;
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 0 4px 0 9px;
  border: 0;
  background: transparent;
  color: inherit;
  cursor: pointer;
}
.subagent-tab > svg {
  flex: none;
  width: 15px;
  height: 15px;
  color: color-mix(in srgb, var(--peek-accent) 82%, var(--peek-text));
}
.subagent-tab span {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 10px;
}
.subagent-tab-close {
  position: relative;
  z-index: 1;
  flex: none;
  width: 24px;
  height: 24px;
  display: inline-grid;
  place-items: center;
  margin-right: 4px;
  padding: 0;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--peek-faint);
  cursor: pointer;
  opacity: 0;
}
.subagent-tab-shell:hover .subagent-tab-close,
.subagent-tab-shell.active .subagent-tab-close {
  opacity: 1;
}
.subagent-tab-close:hover {
  color: var(--peek-text);
  background: color-mix(in srgb, var(--peek-text) 8%, transparent);
}
.subagent-panel {
  flex: 1;
  min-height: 0;
  overflow: auto;
}
.subagent-panel-header {
  min-width: 0;
  padding: 10px 13px 9px;
  border-bottom: 1px solid color-mix(in srgb, var(--peek-border) 75%, transparent);
}
.subagent-identity {
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 7px;
}
.subagent-identity svg {
  flex: none;
  color: var(--peek-accent);
}
.subagent-identity strong {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  color: var(--peek-text);
  font-size: 11px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.agent-status {
  flex: none;
  margin-left: 4px;
  color: var(--peek-muted);
  font-size: 10px;
  white-space: nowrap;
}
.subagent-model-row {
  min-width: 0;
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  align-items: start;
  gap: 7px;
  margin: 6px 0 0 21px;
  color: var(--peek-faint);
  font-size: 9px;
  line-height: 1.4;
}
.subagent-model-row > span {
  white-space: nowrap;
}
.subagent-model-row > code {
  min-width: 0;
  padding: 0;
  background: transparent;
  color: var(--peek-muted);
  font: inherit;
  font-family: var(--font-mono);
  overflow-wrap: anywhere;
  white-space: normal;
}
.agent-status.error {
  color: var(--destructive);
}
.subagent-work {
  padding: 10px 13px 18px;
}
.subagent-work :deep(.agent-work),
.subagent-work :deep(.markdown-body) {
  width: 100%;
  max-width: none;
  box-sizing: border-box;
}
.subagent-task-details {
  margin: 0 0 9px;
}
.subagent-task-toggle {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 5px;
  min-height: 28px;
  padding: 3px 5px;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--peek-muted);
  font: inherit;
  font-size: 10px;
  text-align: left;
  cursor: pointer;
  user-select: none;
}
.subagent-task-toggle:hover {
  color: var(--peek-text);
  background: color-mix(in srgb, var(--peek-text) 4%, transparent);
}
.subagent-task-toggle:focus-visible {
  outline: 1px solid var(--peek-accent);
  outline-offset: 1px;
}
.subagent-task-toggle svg {
  flex: none;
  transition: transform 140ms ease;
}
.subagent-task-details.open > .subagent-task-toggle svg {
  transform: rotate(90deg);
}
.subagent-task-body {
  margin: 3px 0 8px 5px;
  padding: 7px 8px 3px 10px;
  border-left: 1px solid var(--peek-border);
}
.subagent-task-body > :deep(.markdown-body) {
  margin-bottom: 8px;
  color: var(--peek-muted);
  font-size: 11px;
}
.agent-waiting,
.subagent-empty {
  margin: 0;
  padding: 24px 12px;
  color: var(--peek-muted);
  font-size: 11px;
  text-align: center;
}
.subagent-empty {
  margin: auto 0;
}
@container workspace-sidebar (max-width: 560px) {
  .subagent-tab-shell {
    flex-basis: 168px;
    width: 168px;
    min-width: 168px;
  }
}
</style>
