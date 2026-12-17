<template>
  <div
    class="command-list attach-resource-panel peek-scrollbar"
    data-tauri-drag-region="false"
    role="dialog"
    :aria-label="ariaLabel"
  >
    <template v-if="tab === 'menu'">
      <button
        v-for="(entry, index) in menuEntries"
        :key="entry.id"
        type="button"
        class="attach-menu-row"
        :class="{ active: selectedIndex === index, 'has-copy': entry.id === 'image' }"
        data-picker-trigger
        @mouseenter="emit('hover', index)"
        @mousedown.prevent="chooseMenu(entry.id)"
      >
        <component :is="entry.icon" :size="15" :stroke-width="2" aria-hidden="true" />
        <span v-if="entry.id === 'image'" class="attach-menu-copy">
          <strong>{{ imageTagLabel }}</strong>
          <span>{{ imageTagDesc }}</span>
        </span>
        <template v-else>
          <span class="attach-menu-label">{{ entry.label }}</span>
          <span v-if="entry.count != null" class="attach-menu-count">{{ entry.count }}</span>
          <ChevronRight :size="14" class="attach-menu-chevron" aria-hidden="true" />
        </template>
      </button>
    </template>

    <template v-else>
      <button
        type="button"
        class="attach-back-row"
        data-picker-trigger
        @mousedown.prevent="emit('tab-change', 'menu')"
      >
        <ChevronLeft :size="14" aria-hidden="true" />
        <span>{{ sectionLabel }}</span>
      </button>

      <div v-if="tab === 'files'" class="attach-files-pane">
        <div class="attach-tree-scroll peek-scrollbar">
          <p v-if="filesLoading" class="attach-empty">{{ filesLoadingText }}</p>
          <p v-else-if="!hasWorkspace" class="attach-empty">{{ noWorkspaceText }}</p>
          <p v-else-if="fileTree.length === 0" class="attach-empty">{{ emptyFilesText }}</p>
          <ul v-else class="attach-tree" role="tree">
            <TooltipProvider :delay-duration="280">
              <AttachFileTreeNodes
                :nodes="fileTree"
                :depth="0"
                :expanded="expandedDirs"
                :file-title="insertFileTitle"
                :folder-title="insertFolderTitle"
                @toggle="toggleDir"
                @select-file="(path, isDir) => emit('select-file', path, isDir)"
              />
            </TooltipProvider>
          </ul>
        </div>
        <button
          type="button"
          class="attach-files-row"
          data-picker-trigger
          :disabled="pickingFiles"
          @mousedown.prevent="emit('pick-files')"
        >
          <FolderOpen :size="14" />
          <span>{{ pickFilesLabel }}</span>
        </button>
      </div>

      <template v-else>
        <p v-if="loading" class="attach-empty">{{ loadingText }}</p>
        <p v-else-if="activeItems.length === 0" class="attach-empty">
          {{ tab === "skills" ? emptySkillsText : emptyMcpText }}
        </p>
        <div v-else class="attach-item-list" role="listbox">
          <button
            v-for="(item, index) in activeItems"
            :key="`${item.kind}:${item.id}`"
            type="button"
            class="attach-menu-row"
            :class="{ active: selectedIndex === index }"
            role="option"
            :aria-selected="selectedIndex === index"
            :title="itemTitle(item)"
            @mouseenter="emit('hover', index)"
            @mousedown.prevent="emit('select', item)"
          >
            <span class="attach-icon" aria-hidden="true">
              <img
                v-if="item.iconUrl && !brokenIcons[itemKey(item)]"
                :src="item.iconUrl"
                alt=""
                referrerpolicy="no-referrer"
                @error="markBroken(item)"
              />
              <span v-else class="attach-icon-fallback">{{ fallbackLetter(item) }}</span>
            </span>
            <span class="attach-menu-label">{{ item.title || item.id }}</span>
          </button>
        </div>
      </template>
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed, reactive, ref, watch, type Component } from "vue";
import { Bot, ChevronLeft, ChevronRight, FolderOpen, Paintbrush, Zap } from "@lucide/vue";
import type { HashMentionItem } from "@/services/chat/hashMentions";
import { buildWorkspaceFileTree } from "@/services/chat/workspaceFileTree";
import AttachFileTreeNodes from "./AttachFileTreeNodes.vue";
import { TooltipProvider } from "@/components/ui/tooltip";

export type AttachPanelPage = "menu" | "skills" | "mcp" | "files";

const props = defineProps<{
  tab: AttachPanelPage;
  loading: boolean;
  pickingFiles: boolean;
  skills: HashMentionItem[];
  mcpServers: HashMentionItem[];
  selectedIndex: number;
  workspaceFiles: string[];
  filesLoading: boolean;
  hasWorkspace: boolean;
  ariaLabel: string;
  skillsLabel: string;
  mcpLabel: string;
  filesLabel: string;
  pickFilesLabel: string;
  filesLoadingText: string;
  noWorkspaceText: string;
  emptyFilesText: string;
  insertFileTitle: string;
  insertFolderTitle: string;
  loadingText: string;
  emptySkillsText: string;
  emptyMcpText: string;
  showImageTag: boolean;
  imageTagLabel: string;
  imageTagDesc: string;
}>();

const emit = defineEmits<{
  "add-image-tag": [];
  "tab-change": [tab: AttachPanelPage];
  "pick-files": [];
  "select-file": [path: string, isDir?: boolean];
  hover: [index: number];
  select: [item: HashMentionItem];
  "visible-count": [count: number];
}>();

const expandedDirs = ref<Set<string>>(new Set());
const brokenIcons = reactive<Record<string, boolean>>({});

const menuEntries = computed(() => {
  const rows: Array<{
    id: "image" | "skills" | "mcp" | "files";
    label: string;
    icon: Component;
    count?: number;
  }> = [];
  if (props.showImageTag) {
    rows.push({ id: "image", label: props.imageTagLabel, icon: Paintbrush });
  }
  rows.push(
    {
      id: "skills",
      label: props.skillsLabel,
      icon: Zap,
      count: props.loading ? undefined : props.skills.length,
    },
    {
      id: "mcp",
      label: props.mcpLabel,
      icon: Bot,
      count: props.loading ? undefined : props.mcpServers.length,
    },
    { id: "files", label: props.filesLabel, icon: FolderOpen },
  );
  return rows;
});

const activeItems = computed(() => (props.tab === "mcp" ? props.mcpServers : props.skills));

const sectionLabel = computed(() => {
  if (props.tab === "mcp") return props.mcpLabel;
  if (props.tab === "files") return props.filesLabel;
  return props.skillsLabel;
});

const selectableCount = computed(() => {
  if (props.tab === "menu") return menuEntries.value.length;
  if (props.tab === "files") return 0;
  return props.loading ? 0 : activeItems.value.length;
});

const fileTree = computed(() => buildWorkspaceFileTree(props.workspaceFiles));

watch(selectableCount, (count) => emit("visible-count", count), { immediate: true });

watch(
  fileTree,
  (tree) => {
    const next = new Set<string>();
    for (const node of tree) {
      if (node.kind === "dir") next.add(node.path);
    }
    expandedDirs.value = next;
  },
  { immediate: true },
);

watch(
  () =>
    [...props.skills, ...props.mcpServers]
      .map((item) => `${item.kind}:${item.id}:${item.iconUrl ?? ""}`)
      .join("|"),
  () => {
    for (const key of Object.keys(brokenIcons)) {
      delete brokenIcons[key];
    }
  },
);

function chooseMenu(id: "image" | "skills" | "mcp" | "files") {
  if (id === "image") {
    emit("add-image-tag");
    return;
  }
  emit("tab-change", id);
}

function toggleDir(path: string) {
  const next = new Set(expandedDirs.value);
  if (next.has(path)) next.delete(path);
  else next.add(path);
  expandedDirs.value = next;
}

function itemKey(item: HashMentionItem) {
  return `${item.kind}:${item.id}`;
}

function markBroken(item: HashMentionItem) {
  brokenIcons[itemKey(item)] = true;
}

function fallbackLetter(item: HashMentionItem): string {
  const source = item.title || item.id || "?";
  return source.trim().charAt(0).toUpperCase() || "?";
}

function itemTitle(item: HashMentionItem): string {
  const vendor = item.vendor?.trim();
  return vendor ? `${item.title || item.id} · ${vendor}` : item.title || item.id;
}
</script>

<style scoped>
.attach-resource-panel {
  display: flex;
  flex-direction: column;
  gap: 2px;
  margin: 0;
  padding: 6px;
  border-bottom: 1px solid var(--peek-border);
  background: var(--peek-list-bg);
  flex: none;
  max-height: min(420px, 72vh);
  overflow-x: hidden;
  overflow-y: auto;
  overscroll-behavior: contain;
}

.attach-menu-row,
.attach-back-row {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  min-height: 36px;
  padding: 6px 8px;
  border: 0;
  border-radius: 8px;
  background: transparent;
  color: var(--peek-text);
  font: inherit;
  font-size: 13px;
  font-weight: 550;
  text-align: left;
  cursor: pointer;
}

.attach-menu-row.has-copy {
  min-height: 44px;
}

.attach-menu-row:hover,
.attach-menu-row.active,
.attach-back-row:hover,
.attach-back-row:focus-visible {
  background: color-mix(in srgb, var(--peek-text) 6%, transparent);
}

.attach-menu-copy {
  display: flex;
  flex-direction: column;
  min-width: 0;
  gap: 1px;
}

.attach-menu-copy strong {
  font-size: 13px;
  font-weight: 650;
  line-height: 18px;
}

.attach-menu-copy span {
  color: var(--peek-muted);
  font-size: 12px;
  font-weight: 500;
  line-height: 16px;
}

.attach-menu-label {
  min-width: 0;
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.attach-menu-count {
  flex: none;
  color: var(--peek-muted);
  font-size: 12px;
  font-variant-numeric: tabular-nums;
  font-weight: 550;
}

.attach-menu-chevron {
  flex: none;
  margin-left: auto;
  color: var(--peek-muted);
}

.attach-back-row {
  color: var(--peek-muted);
  font-weight: 650;
}

.attach-back-row span {
  color: var(--peek-text);
}

.attach-files-pane {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 8px;
  min-height: 0;
  padding: 4px 2px 2px;
}

.attach-tree-scroll {
  flex: 1;
  min-height: 120px;
  max-height: min(260px, 48vh);
  overflow: auto;
  overscroll-behavior: contain;
  border-radius: 8px;
  background: color-mix(in srgb, var(--peek-text) 2.5%, transparent);
  padding: 4px;
}

.attach-tree {
  list-style: none;
  margin: 0;
  padding: 0;
}

.attach-files-row {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  width: 100%;
  min-height: 36px;
  border: 1px dashed color-mix(in srgb, var(--peek-border) 80%, transparent);
  border-radius: 10px;
  background: color-mix(in srgb, var(--peek-text) 3.5%, transparent);
  color: var(--peek-text);
  font: inherit;
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
}

.attach-files-row:hover:not(:disabled) {
  background: color-mix(in srgb, var(--peek-accent) 10%, transparent);
  border-color: color-mix(in srgb, var(--peek-accent) 35%, var(--peek-border));
  color: var(--peek-accent);
}

.attach-files-row:disabled {
  opacity: 0.6;
  cursor: default;
}

.attach-empty {
  margin: 0;
  padding: 14px 8px;
  color: var(--peek-muted);
  font-size: 12px;
}

.attach-item-list {
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.attach-icon {
  flex: none;
  width: 16px;
  height: 16px;
  display: grid;
  place-items: center;
  overflow: hidden;
  border-radius: 4px;
}

.attach-icon img {
  width: 100%;
  height: 100%;
  object-fit: contain;
  display: block;
}

.attach-icon-fallback {
  font-size: 10px;
  font-weight: 700;
  color: var(--peek-muted);
  line-height: 1;
}
</style>
