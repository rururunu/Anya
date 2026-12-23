<template>
  <div ref="root" class="diff-stack peek-scrollbar">
    <article
      v-for="file in files"
      :key="file.id"
      :ref="(el) => registerArticle(file.id, el)"
      class="split-file"
      :data-collapsed="collapsed.has(file.path)"
      :class="{ active: file.id === activeId }"
      :data-change-id="file.id"
    >
      <div class="file-header">
        <button
          type="button"
          class="split-file-head"
          :aria-expanded="!collapsed.has(file.path)"
          @click="toggleFile(file.path)"
        >
          <img
            v-if="file.language.icon"
            class="split-file-icon"
            :src="file.language.icon"
            alt=""
            aria-hidden="true"
          />
          <span v-else class="split-file-icon fallback" aria-hidden="true">
            {{ file.language.badge }}
          </span>
          <strong class="split-file-path" :title="file.path">
            <span>{{ file.displayPath.slice(0, file.displayPath.lastIndexOf("/") + 1) }}</span>
            <b>{{ file.displayPath.slice(file.displayPath.lastIndexOf("/") + 1) }}</b>
          </strong>
          <ChevronDown class="fold" :size="14" />
          <span class="split-file-stats">
            <span class="added">+{{ file.added }}</span>
            <span class="removed">-{{ file.removed }}</span>
          </span>
        </button>
        <div v-if="$slots.actions" class="row-actions">
          <slot
            name="actions"
            :file="file"
            :collapsed="collapsed.has(file.path)"
            :toggle="() => toggleFile(file.path)"
          />
        </div>
      </div>
      <CodeDiffEditor
        v-if="!collapsed.has(file.path) && mountedIds.has(file.id)"
        :old-text="file.oldText"
        :new-text="file.newText"
        :unified-diff="file.diff"
        :language="file.language.id"
        :wrap-lines="wrapLines"
        :view-mode="viewMode"
      />
      <div
        v-else-if="!collapsed.has(file.path)"
        class="split-file-pending"
        :style="{ height: `${placeholderHeight(file)}px` }"
      />
    </article>
  </div>
</template>

<script setup lang="ts">
import { computed } from "vue";
import { ChevronDown } from "@lucide/vue";
import {
  nextTick,
  onBeforeUnmount,
  onMounted,
  ref,
  watch,
  type ComponentPublicInstance,
} from "vue";
import CodeDiffEditor from "@/components/chat/CodeDiffEditor.vue";
import type { CodeChangeEntry } from "@/services/chat/codeChanges";
import type { CodeLanguageInfo } from "@/services/chat/codeLanguage";

const collapsed = ref(new Set<string>());
function toggleFile(path: string) {
  if (collapsed.value.has(path)) collapsed.value.delete(path);
  else collapsed.value.add(path);
}
type SplitDiffFile = CodeChangeEntry & {
  language: CodeLanguageInfo;
  displayPath: string;
};

const props = defineProps<{
  files: SplitDiffFile[];
  activeId: string;
  wrapLines: boolean;
  viewMode: "split" | "unified";
  active: boolean;
}>();

/** Rough split-row height; only used while a body is still a placeholder. */
const ROW_HEIGHT = 18;
const MAX_ESTIMATE_ROWS = 2000;
/** Mount bodies this far ahead so the placeholder swap happens off-screen. */
const PREMOUNT_MARGIN = "800px 0px";

const root = ref<HTMLElement | null>(null);
const mountedIds = ref<Set<string>>(new Set());
const articles = new Map<string, HTMLElement>();
const measuredHeights = new Map<string, number>();
let observer: IntersectionObserver | null = null;
let cursorFile = 0;
let cursorHunk = -1;

/** Keep only nearby diff bodies mounted while retaining file headers and heights. */
function registerArticle(id: string, element: Element | ComponentPublicInstance | null) {
  const host = element instanceof HTMLElement ? element : null;
  const previous = articles.get(id);
  if (previous && previous !== host) {
    observer?.unobserve(previous);
    articles.delete(id);
  }
  if (!host) return;
  articles.set(id, host);
  if (props.active) observer?.observe(host);
}

function mount(id: string) {
  if (!props.active) return;
  if (mountedIds.value.has(id)) return;
  mountedIds.value = new Set(mountedIds.value).add(id);
}

function placeholderHeight(file: SplitDiffFile): number {
  return measuredHeights.get(file.id) ?? estimateHeight(file);
}

function unmount(id: string) {
  if (!mountedIds.value.has(id)) return;
  const body = articles.get(id)?.querySelector<HTMLElement>(".code-diff-editor");
  if (body && body.offsetHeight > 0) measuredHeights.set(id, body.offsetHeight);
  const next = new Set(mountedIds.value);
  next.delete(id);
  mountedIds.value = next;
}

function countLines(text: string): number {
  if (!text) return 0;
  let count = 1;
  for (let index = 0; index < text.length; index += 1) {
    if (text.charCodeAt(index) === 10) count += 1;
  }
  return count;
}

function estimateHeight(file: SplitDiffFile): number {
  const lines =
    file.oldText != null && file.newText != null
      ? Math.max(countLines(file.oldText), countLines(file.newText))
      : (file.added + file.removed) * 2 + 4;
  return Math.max(72, Math.min(lines, MAX_ESTIMATE_ROWS) * ROW_HEIGHT);
}

function changeStarts(fileId: string): HTMLElement[] {
  const article = root.value?.querySelector<HTMLElement>(
    `[data-change-id="${CSS.escape(fileId)}"]`,
  );
  const selector = props.viewMode === "split" ? ".split-row" : ".cm-line";
  const rows = [...(article?.querySelectorAll<HTMLElement>(selector) ?? [])];
  const changed = (element: HTMLElement) =>
    props.viewMode === "split"
      ? element.classList.contains("is-change")
      : element.classList.contains("diff-addition") || element.classList.contains("diff-deletion");
  return rows.filter(
    (element, index) => changed(element) && !(rows[index - 1] && changed(rows[index - 1]!)),
  );
}

/**
 * Jump to the next added/removed hunk across stacked files. A file is mounted on
 * the way in, so hunks in a not-yet-rendered block are still reachable.
 */
function nextChange(): string {
  const total = props.files.length;
  if (!total) return "";

  for (let step = 0; step < total; step += 1) {
    const index = (cursorFile + step) % total;
    const file = props.files[index];
    if (!file) continue;

    if (collapsed.value.delete(file.path) || !mountedIds.value.has(file.id)) {
      mount(file.id);
      cursorFile = index;
      cursorHunk = 0;
      void nextTick(() => {
        const starts = changeStarts(file.id);
        if (!starts.length) return;
        starts[0]?.scrollIntoView({ block: "center", inline: "nearest" });
        if (starts.length === 1) {
          cursorFile = (index + 1) % total;
          cursorHunk = -1;
        }
      });
      return file.id;
    }

    const starts = changeStarts(file.id);
    if (!starts.length) continue;

    cursorFile = index;
    cursorHunk = (cursorHunk + 1) % starts.length;
    starts[cursorHunk]?.scrollIntoView({ block: "center", inline: "nearest" });
    if (cursorHunk === starts.length - 1) {
      cursorFile = (index + 1) % total;
      cursorHunk = -1;
    }
    return file.id;
  }

  return "";
}

/** Scroll the stacked file block to the top of the pane. */
function scrollToFile(id: string) {
  const file = props.files.find((f) => f.id === id);
  if (file) collapsed.value.delete(file.path);
  root.value
    ?.querySelector<HTMLElement>(`[data-change-id="${CSS.escape(id)}"]`)
    ?.scrollIntoView({ block: "start" });
}

const allCollapsed = computed(
  () => props.files.length > 0 && props.files.every((file) => collapsed.value.has(file.path)),
);
function toggleAll() {
  collapsed.value = allCollapsed.value
    ? new Set<string>()
    : new Set(props.files.map((file) => file.path));
}

defineExpose({ allCollapsed, toggleAll, nextChange, scrollToFile });

watch(
  () => props.files,
  () => {
    cursorFile = 0;
    cursorHunk = -1;
    const live = new Set(props.files.map((file) => file.id));
    for (const id of measuredHeights.keys()) if (!live.has(id)) measuredHeights.delete(id);
  },
);
watch(
  () => [props.viewMode, props.wrapLines],
  () => measuredHeights.clear(),
);

watch(
  () => props.active,
  (active) => {
    if (!active) {
      observer?.disconnect();
      for (const id of [...mountedIds.value]) unmount(id);
    } else {
      if (!observer && typeof IntersectionObserver === "undefined") {
        mountedIds.value = new Set(props.files.map((file) => file.id));
      }
      for (const article of articles.values()) observer?.observe(article);
    }
  },
);

onMounted(() => {
  if (typeof IntersectionObserver === "undefined") {
    // Without an observer, render everything rather than nothing.
    if (props.active) mountedIds.value = new Set(props.files.map((file) => file.id));
    return;
  }
  observer = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        const id = (entry.target as HTMLElement).dataset.changeId;
        if (!id) continue;
        if (entry.isIntersecting) mount(id);
        else unmount(id);
      }
    },
    { root: root.value, rootMargin: PREMOUNT_MARGIN },
  );
  if (props.active) {
    for (const element of articles.values()) observer.observe(element);
  }
});

onBeforeUnmount(() => {
  observer?.disconnect();
  observer = null;
  articles.clear();
});
</script>

<style scoped>
.diff-stack {
  flex: 1;
  min-height: 0;
  overflow: auto;
  overscroll-behavior: contain;
}
.split-file {
  display: flex;
  flex-direction: column;
}

.file-header {
  position: sticky;
  top: 0;
  z-index: 2;
  background: var(--peek-list-bg, var(--peek-bg));
}
.file-header:has(details[open]) {
  z-index: 4;
}
.split-file[data-collapsed="true"] .file-header {
  position: relative;
  background: transparent;
}
.split-file[data-collapsed="true"] .fold {
  transform: rotate(-90deg);
}
.split-file-head {
  position: relative;
  top: 0;
  z-index: 2;
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
  text-align: left;
  cursor: pointer;
  padding: 0 14px;
  min-height: 40px;
  color: var(--peek-text);
  background: var(--peek-list-bg, var(--peek-bg));
  border-block: 1px solid var(--peek-border);
}
.split-file-head:hover {
  background: color-mix(in srgb, var(--peek-text) 4%, var(--peek-surface));
}
.fold {
  flex: none;
  color: var(--peek-muted);
}

.split-file-icon {
  flex: none;
  width: 15px;
  height: 15px;
  display: grid;
  place-items: center;
  object-fit: contain;
}
.split-file-icon.fallback {
  border-radius: 3px;
  background: color-mix(in srgb, var(--peek-muted) 11%, transparent);
  color: var(--peek-muted);
  font: 700 8px/1 var(--font-mono);
}

.split-file-path {
  display: flex;
  min-width: 0;
  font-size: 13px;
  font-weight: 400;
  white-space: nowrap;
}
.split-file-path span,
.split-file-path b {
  overflow: hidden;
  text-overflow: ellipsis;
}
.split-file-path span {
  color: var(--peek-muted);
}
.split-file-path b {
  flex: none;
  max-width: 100%;
  font-weight: 500;
}
.split-file-stats {
  margin-left: auto;
  flex: none;
  display: inline-flex;
  gap: 6px;
  font: 500 12px/1 var(--font-mono);
  font-variant-numeric: tabular-nums;
}
.added {
  color: color-mix(in srgb, #16af54 80%, var(--peek-text));
}
.removed {
  color: color-mix(in srgb, #ef4242 85%, var(--peek-text));
}
.diff-stack :deep(.code-diff-editor) {
  flex: none;
  overflow: visible;
}
.diff-stack :deep(.code-diff-editor.is-unified) {
  height: auto;
}
.diff-stack :deep(.code-diff-editor.is-unified .editor-pane) {
  height: auto;
  overflow: visible;
}
.split-file-pending {
  margin: 0 6px;
  border-radius: 6px;
  background: color-mix(in srgb, var(--peek-text) 4%, transparent);
}
.diff-stack :deep(.code-diff-editor.is-unified .cm-scroller) {
  overflow-x: auto;
  overflow-y: hidden;
  height: auto;
}
.diff-stack :deep(.unified-editor) {
  margin: 0;
  border-radius: 0;
  background: transparent;
}

.split-file[data-collapsed="true"] {
  flex: none;
  min-height: 0;
}
.split-file[data-collapsed="true"] .split-file-head {
  position: static;
  height: 38px;
  min-height: 38px;
  padding: 0 12px 0 16px;
  gap: 9px;
  border-top: 0;
  border-bottom: 1px solid color-mix(in srgb, var(--peek-text) 9%, transparent);
  background: transparent;
  border-radius: 0;
}
.split-file[data-collapsed="true"]:first-child .split-file-head {
  border-top: 1px solid color-mix(in srgb, var(--peek-text) 9%, transparent);
}
.split-file[data-collapsed="true"] .split-file-head:hover {
  background: color-mix(in srgb, var(--peek-text) 3%, transparent);
}
.split-file[data-collapsed="true"] .split-file-path b {
  font-weight: 400;
}
.split-file[data-collapsed="true"] .split-file-path span {
  color: color-mix(in srgb, var(--peek-text) 52%, transparent);
}
.split-file[data-collapsed="true"] .split-file-stats {
  font: 400 13px/1.4 var(--peek-font-sans, sans-serif);
  gap: 4px;
}

.split-file[data-collapsed="true"] {
  position: relative;
}
.split-file:has(.row-actions) .split-file-head {
  padding-right: 56px;
}
.row-actions {
  z-index: 3;
  position: absolute;
  right: 5px;
  top: 7px;
  display: flex;
  color: var(--peek-muted);
}
.row-actions :deep(> button),
.row-actions :deep(summary) {
  display: grid;
  place-items: center;
  cursor: pointer;
  width: 24px;
  height: 24px;
  border-radius: 5px;
  list-style: none;
}
.row-actions :deep(summary:hover),
.row-actions :deep(> button:hover) {
  background: var(--peek-hover-bg);
  color: var(--peek-text);
}
</style>
