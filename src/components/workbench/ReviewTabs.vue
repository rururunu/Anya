<script setup lang="ts">
import { computed, nextTick, ref, watch, type Component } from "vue";
import { Plus, X, File as FileIcon } from "@lucide/vue";
import PluginSidebarIcon from "@/components/plugins/PluginSidebarIcon.vue";
const props = defineProps<{
  session: string;
  files?: { id: string; path: string }[];
  terminals?: { key: number; title: string; exited: boolean }[];
  activeTerminal?: number;
  visible: boolean;
  current: string;
  language: string;
  views: { id: string; label: string; icon: Component }[];
  plugins: { id: string; title: string; icon?: string }[];
}>();
const emit = defineEmits<{
  select: [id: string];
  hide: [];
  closeFile: [id: string];
  addTerminal: [];
  selectTerminal: [key: number];
  closeTerminal: [key: number];
}>();

const strip = ref<HTMLElement>();
const zh = computed(() => props.language === "zh-CN");
const title = computed(() => (zh.value ? "新标签页" : "New tab"));
const hints = computed<Record<string, string>>(() => ({
  subagents: zh.value ? "查看任务进度" : "Track tasks",
  diff: zh.value ? "对比文件改动" : "Compare changes",
  terminal: zh.value ? "运行命令" : "Run commands",
  runtime: zh.value ? "查看运行状态" : "Inspect runtime",
  code: zh.value ? "浏览文件内容" : "Browse code",
}));
const choices = computed(() => [
  ...props.views.map((v) => ({ ...v, pluginIcon: "" })),
  ...props.plugins.map((v) => ({ id: v.id, label: v.title, pluginIcon: v.icon, icon: null })),
]);
const ids = ref<string[]>([]);
const terminalTabs = computed(() => {
  const tool = choices.value.find((v) => v.id === "terminal");
  if (!tool) return [];
  return (props.terminals ?? []).map((tab) => ({
    ...tool,
    id: "terminal:" + tab.key,
    key: tab.key,
    label: tool.label + " " + tab.key + (tab.exited ? (zh.value ? " · 已退出" : " · Exited") : ""),
    shell: tab.title,
  }));
});
const selected = computed(() =>
  props.current === "terminal"
    ? (terminalTabs.value.find((t) => t.key === props.activeTerminal)?.id ?? "terminal")
    : props.current,
);
const fileTabs = computed(() =>
  (props.files ?? []).map((file) => ({
    id: file.id,
    label: file.path.split(/[\\/]/).pop() || file.path,
    icon: FileIcon,
    pluginIcon: "",
    path: file.path,
  })),
);
const entries = computed(() => [...choices.value, ...terminalTabs.value, ...fileTabs.value]);
const tabs = computed(() =>
  ids.value.map(
    (id) =>
      entries.value.find((v) => v.id === id) ?? {
        id,
        label: title.value,
        icon: Plus,
        pluginIcon: "",
      },
  ),
);
function activate(id: string) {
  if (id === "terminal" && terminalTabs.value.length) {
    emit("addTerminal");
    emit("select", "terminal");
    return;
  }
  if (!ids.value.includes(id)) {
    const empty = ids.value.indexOf("new");
    if (empty >= 0 && props.current === "new") ids.value.splice(empty, 1, id);
    else ids.value.push(id);
  }
  const terminal = terminalTabs.value.find((t) => t.id === id);
  if (terminal) emit("selectTerminal", terminal.key);
  emit("select", terminal ? "terminal" : id);
}
function close(id: string) {
  const index = ids.value.indexOf(id);
  if (index < 0) return;
  const wasSelected = selected.value === id;
  const terminal = terminalTabs.value.find((t) => t.id === id);
  if (terminal) emit("closeTerminal", terminal.key);
  if (fileTabs.value.some((t) => t.id === id)) emit("closeFile", id);
  ids.value.splice(index, 1);
  if (!ids.value.length) {
    emit("hide");
  } else if (wasSelected) activate(ids.value[index] ?? ids.value[index - 1]);
}
watch(
  () => props.session,
  () => {
    ids.value = [];
  },
);
watch(
  () => [props.session, props.visible, selected.value, entries.value] as const,
  async () => {
    if (!props.visible) return;
    const available = (id: string) => id === "new" || entries.value.some((c) => c.id === id);
    const pending = ids.value.indexOf("terminal");
    if (pending >= 0 && terminalTabs.value.length)
      ids.value.splice(
        pending,
        1,
        selected.value === "terminal" || props.current !== "terminal"
          ? terminalTabs.value[0].id
          : selected.value,
      );
    ids.value = ids.value.filter(available);
    if (!available(selected.value)) {
      activate(ids.value[ids.value.length - 1] ?? "new");
      return;
    }
    if (!ids.value.includes(selected.value)) {
      const empty = ids.value.indexOf("new");
      if (empty >= 0) ids.value.splice(empty, 1, selected.value);
      else ids.value.push(selected.value);
    }

    for (const tab of [...terminalTabs.value, ...fileTabs.value])
      if (!ids.value.includes(tab.id)) ids.value.push(tab.id);
    await nextTick();
    strip.value
      ?.querySelector<HTMLElement>(".selected")
      ?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
  },
  { immediate: true },
);
</script>
<template>
  <header class="review-strip">
    <div ref="strip" class="opened peek-scrollbar">
      <div
        v-for="tab in tabs"
        :key="tab.id"
        class="entry"
        :class="{ selected: tab.id === selected }"
        @auxclick.middle.prevent="close(tab.id)"
      >
        <button
          class="pick"
          :aria-pressed="tab.id === selected"
          :title="'path' in tab ? String(tab.path) : 'shell' in tab ? String(tab.shell) : tab.label"
          @click="activate(tab.id)"
        >
          <component v-if="tab.icon" :is="tab.icon" :size="15" />
          <PluginSidebarIcon v-else :name="tab.pluginIcon" :size="15" />
          <span>{{ tab.label }}</span>
        </button>
        <button
          class="close"
          :aria-label="(zh ? '关闭 ' : 'Close ') + tab.label"
          @click="close(tab.id)"
        >
          <X :size="13" />
        </button>
      </div>
    </div>
    <button class="plus" :title="title" :aria-label="title" @click="activate('new')">
      <Plus :size="17" />
    </button>
  </header>
  <div v-if="current === 'new'" class="guide peek-scrollbar">
    <section :aria-label="title">
      <div class="choices">
        <button
          v-for="item in choices"
          :key="item.id"
          type="button"
          :aria-label="item.label"
          @click="activate(item.id)"
        >
          <span class="tool-icon">
            <component v-if="item.icon" :is="item.icon" :size="19" :stroke-width="1.65" />
            <PluginSidebarIcon v-else :name="item.pluginIcon" :size="19" />
          </span>
          <span class="tool-copy">
            <span class="tool-label">{{ item.label }}</span>
            <span v-if="hints[item.id]" class="tool-hint">{{ hints[item.id] }}</span>
          </span>
        </button>
      </div>
    </section>
  </div>
</template>
<style scoped>
.review-strip,
.opened,
.entry,
button {
  display: flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
}
.review-strip {
  flex: none;
  height: 44px;
  padding: 0 9px;
  border-bottom: 1px solid var(--peek-border);
}
.opened {
  overflow-x: auto;
  scrollbar-width: none;
}
.entry {
  flex: 0 1 auto;
  min-width: 106px;
  max-width: 200px;
  height: 30px;
  border-radius: 8px;
  padding: 0 5px;
  color: var(--peek-muted);
}
.entry:hover,
.selected {
  background: color-mix(in srgb, var(--peek-text) 5%, transparent);
  color: var(--peek-text);
}
button {
  font: inherit;
  color: inherit;
  cursor: pointer;
  font-size: 13px;
  border-radius: 6px;
}
.pick {
  flex: 1;
  padding: 5px;
}
button :deep(svg) {
  flex: none;
}
span {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.close,
.plus {
  flex: none;
  justify-content: center;
  width: 22px;
  height: 22px;
}
.plus {
  width: 28px;
  height: 28px;
}
.entry:not(.selected):not(:hover):not(:focus-within) .close {
  opacity: 0;
}
.entry:not(.selected):not(:hover) + .entry:not(.selected) {
  position: relative;
}
.entry:not(.selected):not(:hover) + .entry:not(.selected)::before {
  content: "";
  position: absolute;
  left: -3px;
  height: 16px;
  width: 1px;
  background: var(--peek-border);
}
.close:hover,
.plus:hover {
  background: color-mix(in srgb, var(--peek-text) 10%, transparent);
}
.guide {
  display: flex;
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow: auto;
  padding: 24px 18px;
  container-type: inline-size;
  color: var(--peek-text);
}
.guide section {
  margin: auto;
  min-width: 0;
  width: min(100%, 456px);
}
.choices {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
}
.choices button {
  display: flex;
  align-items: center;
  gap: 13px;
  padding: 16px;
  min-height: 78px;
  text-align: left;
  border-radius: 16px;
  background: color-mix(in srgb, var(--peek-text) 3%, transparent);
  border: 1px solid transparent;
  transition:
    background-color 140ms,
    border-color 140ms;
}
.tool-icon {
  display: grid;
  place-items: center;
  width: 36px;
  height: 36px;
  flex: none;
  border-radius: 12px;
  background: var(--peek-surface);
  color: var(--peek-text);
  box-shadow:
    0 1px 3px rgb(0 0 0 / 6%),
    0 0 0 1px var(--peek-border);
}
.choices span {
  white-space: normal;
  overflow: visible;
  overflow-wrap: anywhere;
}
.tool-copy {
  display: grid;
  gap: 4px;
  min-width: 0;
}
.tool-label {
  font-size: 14px;
  line-height: 20px;
  font-weight: 550;
}
.tool-hint {
  color: var(--peek-muted);
  font-size: 12px;
  line-height: 17px;
}
.choices button:is(:hover, :focus-visible) {
  background: color-mix(in srgb, var(--peek-text) 6%, transparent);
  border-color: var(--peek-border);
}
.choices button:focus-visible {
  outline: 2px solid var(--peek-accent);
  outline-offset: 2px;
}
.choices button:active {
  background: color-mix(in srgb, var(--peek-text) 9%, transparent);
}
@container (max-width:379px) {
  .guide section {
    max-width: 304px;
  }
  .choices {
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
  }
  .choices button {
    min-height: 64px;
    padding: 11px 14px;
  }
  .tool-copy {
    gap: 2px;
  }
}
@media (prefers-reduced-motion: reduce) {
  .choices button {
    transition: none;
  }
}
</style>
