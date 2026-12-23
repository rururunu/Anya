<template>
  <aside
    class="diff-sidebar"
    :class="{ embedded }"
    :style="{ width: `${props.width}px` }"
    data-tauri-drag-region="false"
    data-no-drag
    :aria-label="tr(settingStore.language, 'codeChanges')"
  >
    <div class="diff-sidebar-body">
      <header class="diff-summary">
        <div class="diff-summary-title">
          <DiffScopePicker :model-value="diffScope" @update:model-value="setScope" />
          <span v-if="visibleChanges.length" class="diff-summary-stats">
            <span class="added">+{{ totals.added }}</span>
            <span class="removed">-{{ totals.removed }}</span>
          </span>
        </div>
        <div v-if="activeChange" class="diff-view-actions" :title="activeDisplayPath">
          <button
            type="button"
            class="icon-button"
            :title="toggleAllLabel"
            :aria-label="toggleAllLabel"
            @click="diffStackRef?.toggleAll()"
          >
            <ChevronsUpDown v-if="diffStackRef?.allCollapsed" :size="15" aria-hidden="true" />
            <ChevronsDownUp v-else :size="15" aria-hidden="true" />
          </button>
          <button
            type="button"
            class="icon-button"
            :title="settingStore.language === 'zh-CN' ? '下一处修改' : 'Next change'"
            :aria-label="settingStore.language === 'zh-CN' ? '下一处修改' : 'Next change'"
            @click="goNextChange"
          >
            ↓
          </button>
          <button
            v-if="visibleChanges.length > 1"
            type="button"
            class="icon-button"
            :title="settingStore.language === 'zh-CN' ? '下一个文件' : 'Next file'"
            :aria-label="settingStore.language === 'zh-CN' ? '下一个文件' : 'Next file'"
            @click="nextFile"
          >
            →
          </button>
          <button
            type="button"
            class="icon-button"
            :aria-label="tr(settingStore.language, 'diff.openFile')"
            :title="tr(settingStore.language, 'diff.openFile')"
            @click.stop="openActiveFile()"
          >
            <ExternalLink :size="13" aria-hidden="true" />
          </button>
          <button
            type="button"
            class="icon-button"
            :aria-label="tr(settingStore.language, 'diff.showInFolder')"
            :title="tr(settingStore.language, 'diff.showInFolder')"
            @click.stop="revealActiveFile()"
          >
            <FolderOpen :size="13" aria-hidden="true" />
          </button>
          <div
            class="view-mode-switch"
            role="group"
            :aria-label="tr(settingStore.language, 'diffViewMode')"
          >
            <button
              type="button"
              :class="{ active: viewMode === 'unified' }"
              :aria-label="tr(settingStore.language, 'diffUnified')"
              :title="tr(settingStore.language, 'diffUnified')"
              @click.stop="setViewMode('unified')"
            >
              <Rows3 :size="14" aria-hidden="true" />
            </button>
            <button
              type="button"
              :class="{ active: viewMode === 'split' }"
              :aria-label="tr(settingStore.language, 'diffSplit')"
              :title="tr(settingStore.language, 'diffSplit')"
              @click.stop="setViewMode('split')"
            >
              <Columns2 :size="14" aria-hidden="true" />
            </button>
          </div>
          <button
            type="button"
            class="icon-button"
            :class="{ active: wrapLines }"
            :aria-pressed="wrapLines"
            :aria-label="
              tr(settingStore.language, wrapLines ? 'disableDiffWrap' : 'enableDiffWrap')
            "
            :title="tr(settingStore.language, wrapLines ? 'disableDiffWrap' : 'enableDiffWrap')"
            @click.stop="toggleLineWrap"
          >
            <TextWrap :size="14" aria-hidden="true" />
          </button>
          <button
            type="button"
            class="icon-button"
            :class="{ copied: copiedId === activeChange.id }"
            :aria-label="
              tr(settingStore.language, copiedId === activeChange.id ? 'copied' : 'copyDiff')
            "
            :title="tr(settingStore.language, copiedId === activeChange.id ? 'copied' : 'copyDiff')"
            @click.stop="copyActiveDiff()"
          >
            <Check v-if="copiedId === activeChange.id" :size="14" aria-hidden="true" />
            <Copy v-else :size="14" aria-hidden="true" />
          </button>
          <button
            v-if="canShowTree"
            type="button"
            class="icon-button tree-toggle"
            :aria-label="
              treeHidden
                ? settingStore.language === 'zh-CN'
                  ? '展开文件树'
                  : 'Show file tree'
                : settingStore.language === 'zh-CN'
                  ? '收起文件树'
                  : 'Hide file tree'
            "
            :title="
              treeHidden
                ? settingStore.language === 'zh-CN'
                  ? '展开文件树'
                  : 'Show file tree'
                : settingStore.language === 'zh-CN'
                  ? '收起文件树'
                  : 'Hide file tree'
            "
            :aria-pressed="!treeHidden"
            @click="treeHidden = !treeHidden"
          >
            <PanelRightClose :size="15" aria-hidden="true" />
          </button>
        </div>
        <button
          v-if="diffScope === 'uncommitted' && visibleChanges.length && treeHidden"
          type="button"
          class="untracked-toggle"
          :aria-expanded="showUntracked"
          @click="toggleUntracked"
        >
          <ChevronRight :size="14" :class="{ expanded: showUntracked }" aria-hidden="true" />
          {{ settingStore.language === "zh-CN" ? "未进行版本管理" : "Untracked files" }}
        </button>
      </header>

      <div v-if="visibleChanges.length" class="diff-workspace">
        <section v-if="activeChange" class="diff-view">
          <SplitDiffStack
            ref="diffStackRef"
            :files="stackedFiles"
            :active-id="activeId"
            :wrap-lines="wrapLines"
            :view-mode="viewMode"
            :active="active"
          >
            <template #actions="{ file, collapsed, toggle }">
              <DiffFileActions
                :collapsed="collapsed"
                :zh="settingStore.language === 'zh-CN'"
                @tab="emit('openTab', file, diffScope)"
                @copy="
                  copyText(
                    resolveChangeFilePath(file, props.messages, props.workspaceRoot) || file.path,
                  )
                "
                @editor="openActiveFile(file)"
                @toggle="toggle"
              />
            </template>
          </SplitDiffStack>
        </section>
        <div
          v-if="canShowTree && !treeHidden"
          class="change-tree-resize"
          :class="{ active: treeResizing }"
          role="separator"
          aria-orientation="vertical"
          :aria-label="tr(settingStore.language, 'resizeChangeTree')"
          :title="tr(settingStore.language, 'resizeChangeTree')"
          :aria-valuemin="CHANGE_TREE_MIN_WIDTH"
          :aria-valuemax="CHANGE_TREE_MAX_WIDTH"
          :aria-valuenow="Math.round(treeWidth)"
          tabindex="0"
          @pointerdown="startResize"
          @dblclick="resetWidth"
          @keydown="handleResizeKey"
        />
        <nav
          v-if="canShowTree && !treeHidden"
          ref="changeFilesRef"
          class="change-tree peek-scrollbar"
          :style="{ width: `${treeWidth}px` }"
          :aria-label="tr(settingStore.language, 'changedFiles')"
        >
          <template v-for="group in treeGroups" :key="group.id">
            <button
              v-if="group.id === 'untracked'"
              type="button"
              class="untracked-toggle"
              :aria-expanded="showUntracked"
              @click="toggleUntracked"
            >
              <ChevronRight :size="14" :class="{ expanded: showUntracked }" aria-hidden="true" />
              {{ settingStore.language === "zh-CN" ? "未进行版本管理" : "Untracked files" }}
            </button>
            <div
              v-for="row in group.rows"
              :key="row.type === 'dir' ? `dir:${row.path}` : row.changeId"
              class="change-tree-row"
              :class="{
                dir: row.type === 'dir',
                file: row.type === 'file',
                active: row.type === 'file' && row.changeId === activeId,
              }"
              :style="{ paddingLeft: `${8 + (row.depth + group.indent) * 12}px` }"
            >
              <button
                v-if="row.type === 'dir'"
                type="button"
                class="change-tree-dir"
                @click="group.indent ? toggleUntrackedFolder(row.path) : toggleFolder(row.path)"
              >
                <ChevronRight
                  class="change-tree-chevron"
                  :class="{ open: row.expanded }"
                  :size="12"
                  :stroke-width="2.2"
                  aria-hidden="true"
                />
                <span>{{ row.name }}</span>
              </button>
              <button
                v-else
                type="button"
                class="change-tree-file"
                :title="changeById(row.changeId)?.path"
                @click="selectFile(row.changeId)"
              >
                <img
                  v-if="changeById(row.changeId)?.language.icon"
                  class="language-file-icon"
                  :src="changeById(row.changeId)?.language.icon"
                  alt=""
                  aria-hidden="true"
                />
                <span
                  v-else
                  class="language-file-icon language-file-icon-fallback"
                  aria-hidden="true"
                >
                  {{ changeById(row.changeId)?.language.badge }}
                </span>
                <span class="change-tree-name">{{ row.name }}</span>
                <component
                  :is="changeKindIcon(row.changeId)"
                  class="change-tree-mark"
                  :data-kind="changeKind(row.changeId)"
                  :size="12"
                  :stroke-width="2.25"
                  aria-hidden="true"
                />
              </button>
            </div>
          </template>
        </nav>
      </div>
      <div v-else class="diff-empty">
        <button
          v-if="diffScope === 'uncommitted'"
          type="button"
          class="untracked-toggle"
          :aria-expanded="showUntracked"
          @click="toggleUntracked"
        >
          <ChevronRight :size="14" :class="{ expanded: showUntracked }" aria-hidden="true" />
          {{ settingStore.language === "zh-CN" ? "未进行版本管理" : "Untracked files" }}
        </button>
        <FileDiff :size="28" :stroke-width="1.35" aria-hidden="true" />
        <p>{{ emptyTitle }}</p>
        <span>{{ emptyHint }}</span>
      </div>
    </div>
  </aside>
</template>

<script setup lang="ts">
import { computed, nextTick, ref, toRef, watch } from "vue";
import {
  Check,
  ChevronRight,
  Columns2,
  Copy,
  ExternalLink,
  FileDiff,
  FolderOpen,
  Rows3,
  SquareMinus,
  SquarePen,
  SquarePlus,
  TextWrap,
  ChevronsDownUp,
  ChevronsUpDown,
  PanelRightClose,
} from "@lucide/vue";
import DiffFileActions from "./DiffFileActions.vue";
import type { DiffScope } from "@/composables/chat/useDiffScope";
const emit = defineEmits<{ openTab: [file: CodeChangeEntry, scope: DiffScope] }>();
import DiffScopePicker from "@/components/chat/DiffScopePicker.vue";
import SplitDiffStack from "@/components/chat/SplitDiffStack.vue";
import { useDiffScope } from "@/composables/chat/useDiffScope";
import {
  CHANGE_TREE_MAX_WIDTH,
  CHANGE_TREE_MIN_WIDTH,
  useChangeTreeResize,
} from "@/composables/useChangeTreeResize";
import { copyText } from "@/services/clipboard";
import { resolveChangeFilePath, type CodeChangeEntry } from "@/services/chat/codeChanges";
import { buildChangeFileTree, flattenChangeFileTree } from "@/services/chat/changeFileTree";
import { codeLanguageForPath, type CodeLanguageInfo } from "@/services/chat/codeLanguage";
import { openInDefaultApp, revealInExplorer } from "@/services/ipc";
import { tr } from "@/services/i18n";
import { useSettingStore } from "@/stores/setting";
import type { ChatMessage } from "@/types/chat";

type DiffViewMode = "unified" | "split";
type ChangeEntry = CodeChangeEntry & { language: CodeLanguageInfo };

const props = withDefaults(
  defineProps<{
    workspaceRoot?: string;
    messages: ChatMessage[];
    width: number;
    embedded?: boolean;
    active?: boolean;
    focusPath?: string;
    focusAt?: number;
  }>(),
  { active: true },
);
const settingStore = useSettingStore();
const activeId = ref("");
const treeHidden = ref(localStorage.getItem("anya.diffTreeHidden") !== "false");
const diffStackRef = ref<InstanceType<typeof SplitDiffStack> | null>(null);
const toggleAllLabel = computed(() => {
  const zh = settingStore.language === "zh-CN";
  return diffStackRef.value?.allCollapsed
    ? zh
      ? "展开所有变更"
      : "Expand all changes"
    : zh
      ? "收起所有变更"
      : "Collapse all changes";
});
const closedIds = ref<Set<string>>(new Set());
const changeFilesRef = ref<HTMLElement | null>(null);
const collapsedFolders = ref<Set<string>>(new Set());
const copiedId = ref("");
const storedViewMode = localStorage.getItem("anya.diffViewMode");
const preferredViewMode = ref<DiffViewMode | null>(
  storedViewMode === "unified" || storedViewMode === "split" ? storedViewMode : null,
);
const viewMode = computed<DiffViewMode>(() => preferredViewMode.value ?? "unified");
watch(
  () => props.width < 620,
  (narrow) => {
    if (narrow) treeHidden.value = true;
  },
  { immediate: true },
);
watch(treeHidden, (hidden) => localStorage.setItem("anya.diffTreeHidden", String(hidden)));
const wrapLines = ref(localStorage.getItem("anya.diffWrapLines") !== "false");
let copyResetTimer: ReturnType<typeof setTimeout> | null = null;
let skipFileScroll = false;

const {
  scope: diffScope,
  setScope,
  changes: scopedChanges,
  showUntracked,
  toggleUntracked,
  untrackedIds,
} = useDiffScope(
  () => props.messages,
  () => props.workspaceRoot,
);
const canShowTree = computed(
  () => diffScope.value === "uncommitted" || visibleChanges.value.length > 1,
);

const { treeWidth, treeResizing, startResize, handleResizeKey, resetWidth } = useChangeTreeResize({
  paneWidth: toRef(props, "width"),
});

const allChanges = computed<ChangeEntry[]>(() =>
  scopedChanges.value.map((change) => ({ ...change, language: codeLanguageForPath(change.path) })),
);

const visibleChanges = computed(() =>
  allChanges.value.filter((change) => !closedIds.value.has(change.id)),
);

const activeChange = computed(
  () =>
    visibleChanges.value.find((change) => change.id === activeId.value) ?? visibleChanges.value[0],
);
const totals = computed(() =>
  visibleChanges.value.reduce(
    (result, change) => ({
      added: result.added + change.added,
      removed: result.removed + change.removed,
    }),
    { added: 0, removed: 0 },
  ),
);

const changeLookup = computed(() =>
  Object.fromEntries(visibleChanges.value.map((change) => [change.id, change])),
);

const untrackedFolders = ref(new Set<string>());
function toggleUntrackedFolder(path: string) {
  if (untrackedFolders.value.has(path)) untrackedFolders.value.delete(path);
  else untrackedFolders.value.add(path);
}
const treeGroups = computed(() => {
  const git = diffScope.value === "uncommitted";
  const regular: { id: string; path: string }[] = [];
  const extra: typeof regular = [];
  for (const change of visibleChanges.value) {
    const target = git && untrackedIds.value.has(change.id) ? extra : regular;
    target.push({ id: change.id, path: change.path });
  }
  const groups = [
    {
      id: "regular",
      indent: 0,
      rows: flattenChangeFileTree(buildChangeFileTree(regular), collapsedFolders.value),
    },
  ];
  if (git)
    groups.push({
      id: "untracked",
      indent: 1,
      rows: flattenChangeFileTree(buildChangeFileTree(extra), untrackedFolders.value),
    });
  return groups;
});

const activeDisplayPath = computed(() => fileDisplayPath(activeChange.value?.id ?? ""));

const stackedFiles = computed(() =>
  visibleChanges.value.map((change) => ({
    ...change,
    displayPath: fileDisplayPath(change.id),
  })),
);

watch(
  allChanges,
  (next) => {
    const liveIds = new Set(next.map((change) => change.id));
    // Drop dismissals for files that are no longer in the change set.
    const pruned = new Set([...closedIds.value].filter((id) => liveIds.has(id)));
    if (pruned.size !== closedIds.value.size) {
      closedIds.value = pruned;
    }
  },
  { immediate: true },
);

watch(
  visibleChanges,
  (next) => {
    if (!next.some((change) => change.id === activeId.value)) {
      activeId.value = next[0]?.id ?? "";
    }
  },
  { immediate: true },
);

watch(
  () => [props.focusPath, props.focusAt] as const,
  ([path]) => {
    if (!path) return;
    focusChange(path);
  },
  { immediate: true },
);

watch(activeId, () => {
  void nextTick(() => {
    changeFilesRef.value
      ?.querySelector<HTMLElement>(".change-tree-row.active")
      ?.scrollIntoView({ block: "nearest" });
    if (!skipFileScroll) {
      diffStackRef.value?.scrollToFile(activeId.value);
    }
    skipFileScroll = false;
  });
});

function normalizeChangePath(path: string) {
  return path.replace(/\\/g, "/").replace(/\/+$/, "");
}

function focusChange(path: string) {
  const needle = normalizeChangePath(path);
  const match =
    allChanges.value.find((change) => normalizeChangePath(change.path) === needle) ??
    allChanges.value.find((change) => {
      const current = normalizeChangePath(change.path);
      return current.endsWith(`/${needle}`) || needle.endsWith(`/${current}`);
    });
  if (!match) return;
  if (closedIds.value.has(match.id)) {
    const next = new Set(closedIds.value);
    next.delete(match.id);
    closedIds.value = next;
  }
  activeId.value = match.id;
}

function changeById(id: string) {
  return changeLookup.value[id];
}

function changeKind(id: string) {
  const change = changeById(id);
  if (!change) return "modified";
  if (change.added > 0 && change.removed === 0) return "added";
  if (change.added === 0 && change.removed > 0) return "deleted";
  return "modified";
}

function changeKindIcon(id: string) {
  const kind = changeKind(id);
  if (kind === "added") return SquarePlus;
  if (kind === "deleted") return SquareMinus;
  return SquarePen;
}

function toggleFolder(path: string) {
  const next = new Set(collapsedFolders.value);
  if (next.has(path)) next.delete(path);
  else next.add(path);
  collapsedFolders.value = next;
}

function fileDisplayPath(id: string) {
  const row = treeGroups.value
    .flatMap((group) => group.rows)
    .find((item) => item.type === "file" && item.changeId === id);
  return row?.path ?? changeById(id)?.path ?? "";
}

const emptyTitle = computed(() =>
  tr(
    settingStore.language,
    diffScope.value === "uncommitted" ? "noUncommittedChanges" : "noCodeChanges",
  ),
);
const emptyHint = computed(() =>
  tr(
    settingStore.language,
    diffScope.value === "uncommitted" ? "uncommittedChangesHint" : "changesAppearHere",
  ),
);

function setViewMode(mode: DiffViewMode) {
  preferredViewMode.value = mode;
  localStorage.setItem("anya.diffViewMode", mode);
}
function nextFile() {
  const index = visibleChanges.value.findIndex((change) => change.id === activeChange.value?.id);
  activeId.value = visibleChanges.value[(index + 1) % visibleChanges.value.length]?.id ?? "";
}
function selectFile(id: string) {
  activeId.value = id;
  void nextTick(() => diffStackRef.value?.scrollToFile(id));
}
function goNextChange() {
  const id = diffStackRef.value?.nextChange() ?? "";
  if (id && id !== activeId.value) {
    skipFileScroll = true;
    activeId.value = id;
  }
}
function toggleLineWrap() {
  wrapLines.value = !wrapLines.value;
  localStorage.setItem("anya.diffWrapLines", String(wrapLines.value));
}
async function openActiveFile(file = activeChange.value) {
  const change = file;
  if (!change) return;
  const path = resolveChangeFilePath(change, props.messages, props.workspaceRoot);
  if (!path) return;
  try {
    await openInDefaultApp(path);
  } catch {
    try {
      await revealInExplorer(path);
    } catch {
      /* ignore */
    }
  }
}
async function revealActiveFile(file = activeChange.value) {
  const change = file;
  if (!change) return;
  const path = resolveChangeFilePath(change, props.messages, props.workspaceRoot);
  if (!path) return;
  try {
    await revealInExplorer(path);
  } catch {
    try {
      await openInDefaultApp(path);
    } catch {
      /* ignore */
    }
  }
}
async function copyActiveDiff(file = activeChange.value) {
  const change = file;
  if (!change) return;
  await copyText(change.diff);
  copiedId.value = change.id;
  if (copyResetTimer) clearTimeout(copyResetTimer);
  copyResetTimer = setTimeout(() => {
    copiedId.value = "";
    copyResetTimer = null;
  }, 1600);
}
</script>

<style scoped>
.diff-sidebar {
  flex: none;
  box-sizing: border-box;
  width: 520px;
  min-width: 320px;
  height: 100%;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  padding-top: 34px;
  background: transparent;
  color: var(--peek-text);
}
.diff-sidebar.embedded {
  flex: 1;
  width: 100% !important;
  min-width: 0;
  padding-top: 0;
}
.diff-sidebar-body {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
.diff-workspace {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
}
.diff-view {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: transparent;
}
.diff-view :deep(.code-diff-editor) {
  flex: 1;
  min-height: 0;
}

.diff-summary {
  flex: none;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  padding: 10px 14px 10px 9px;
}
.diff-summary-title,
.diff-view-actions {
  display: flex;
  align-items: center;
  gap: 3px;
  min-height: 34px;
  padding: 3px 5px;
  background: var(--peek-surface);
  border: 1px solid var(--peek-border);
  border-radius: 18px;
  box-shadow: 0 1px 3px #0000000a;
}
.diff-summary-stats {
  display: inline-flex;
  gap: 5px;
  padding-right: 8px;
  font-size: 13px;
  font-weight: 500;
  font-variant-numeric: tabular-nums;
}
.change-tree-resize {
  position: relative;
  z-index: 3;
  flex: none;
  width: 7px;
  min-width: 7px;
  cursor: col-resize;
  outline: none;
  touch-action: none;
}
.change-tree-resize::after {
  content: "";
  position: absolute;
  top: calc(50% - 18px);
  left: 2px;
  width: 3px;
  height: 36px;
  border-radius: 2px;
  background: transparent;
  transition:
    background 100ms ease,
    transform 100ms ease;
}
.change-tree-resize:hover::after,
.change-tree-resize:focus-visible::after,
.change-tree-resize.active::after {
  background: color-mix(in srgb, var(--peek-accent) 68%, var(--peek-border));
  transform: scaleY(1.15);
}
.change-tree {
  flex: none;
  box-sizing: border-box;
  width: 196px;
  min-width: 148px;
  min-height: 0;
  overflow: auto;
  padding: 4px 4px 8px;
  border-left: 1px solid color-mix(in srgb, var(--peek-text) 8%, transparent);
}
.change-tree-row {
  min-height: 24px;
  display: flex;
  align-items: center;
}
.change-tree-dir,
.change-tree-file {
  width: 100%;
  min-width: 0;
  height: 24px;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 0 6px 0 2px;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--peek-muted);
  text-align: left;
  cursor: pointer;
}
.change-tree-dir {
  font-size: 11px;
  font-weight: 550;
}
.change-tree-file {
  color: var(--peek-text);
}
.change-tree-dir:hover,
.change-tree-file:hover,
.change-tree-row.active .change-tree-file {
  background: color-mix(in srgb, var(--peek-text) 6%, transparent);
}
.change-tree-chevron {
  flex: none;
  color: var(--peek-faint);
  transition: transform 120ms ease;
}
.change-tree-chevron.open {
  transform: rotate(90deg);
}
.change-tree-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 11px;
}
.change-tree-mark {
  flex: none;
}
.change-tree-mark[data-kind="added"] {
  color: #3fb950;
}
.change-tree-mark[data-kind="modified"] {
  color: #d29922;
}
.change-tree-mark[data-kind="deleted"] {
  color: #f85149;
}
.language-file-icon {
  flex: none;
  width: 14px;
  height: 14px;
  display: inline-grid;
  place-items: center;
  border-radius: 3px;
  object-fit: contain;
}
.language-file-icon-fallback {
  background: color-mix(in srgb, var(--peek-muted) 11%, transparent);
  color: var(--peek-muted);
  font: 700 8px/1 var(--font-mono);
}

.added {
  color: color-mix(in srgb, #16af54 80%, var(--peek-text));
}
.removed {
  color: color-mix(in srgb, #ef4242 85%, var(--peek-text));
}
.diff-view-actions {
  margin-left: auto;
  flex-wrap: wrap;
}
.view-mode-switch {
  display: flex;
  gap: 2px;
  padding-inline: 4px;
  border-inline: 1px solid var(--peek-border);
}
.view-mode-switch button,
.icon-button {
  display: grid;
  place-items: center;
  width: 26px;
  height: 26px;
  cursor: pointer;
  border-radius: 50%;
  color: var(--peek-muted);
  background: transparent;
}
.view-mode-switch button:is(:hover, .active),
.icon-button:is(:hover, .active) {
  background: color-mix(in srgb, var(--peek-text) 7%, transparent);
  color: var(--peek-text);
}
.icon-button.copied {
  color: #4ade80;
}
.diff-empty {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 7px;
  padding: 28px;
  color: var(--peek-muted);
  text-align: center;
}
.diff-empty p {
  margin: 5px 0 0;
  color: var(--peek-text);
  font-size: 12px;
}
.diff-empty span {
  max-width: 240px;
  font-size: 10px;
  line-height: 1.5;
}
.untracked-toggle {
  display: flex;
  align-items: center;
  gap: 6px;
  min-height: 30px;
  padding: 4px 8px;
  border-radius: 8px;
  color: var(--peek-muted);
  font-size: 12px;
  cursor: pointer;
}
.untracked-toggle:hover,
.untracked-toggle[aria-expanded="true"] {
  color: var(--peek-text);
  background: var(--peek-hover-bg);
}
.untracked-toggle .expanded {
  transform: rotate(90deg);
}
.change-tree .untracked-toggle {
  width: 100%;
  margin-top: 4px;
}
.diff-summary .untracked-toggle {
  order: 1;
}
.diff-summary .diff-view-actions {
  order: 2;
}
</style>
