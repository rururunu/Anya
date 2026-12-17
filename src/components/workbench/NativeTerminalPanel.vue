<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { Plus, RotateCcw, TerminalSquare, X } from "@lucide/vue";
import { useSettingStore } from "@/stores/setting";
import {
  bindTerminalKeys,
  copySelection,
  loadWorkbenchTerminal,
  pasteInto,
  terminalAppearance,
  terminalSnapshot,
  type WorkbenchTerminal,
} from "./terminal/terminalHost";
import "./terminal/xterm.css";
import xtermUrl from "./terminal/xterm.js?url";

type TerminalOutput = { event: "pty.data" | "pty.exit"; session: string; data?: string };
type TabState = { key: number; title: string; exited: boolean; starting: boolean };
type Desk = { id: string; cwd?: string; tabs: TabState[]; activeKey: number };
type Runtime = {
  pty?: string;
  term?: WorkbenchTerminal;
  surface?: HTMLElement;
  cwd?: string;
  exited: boolean;
  starting: boolean;
  size: { cols: number; rows: number };
  operation: Promise<void>;
};

const props = defineProps<{ cwd?: string; visible: boolean; chatId?: string | null }>();
const settingStore = useSettingStore();
const zh = computed(() => settingStore.language === "zh-CN");
const shellTitle = computed(() =>
  navigator.userAgent.includes("Windows") ? "powershell.exe" : "bash",
);
const desks = ref<Desk[]>([]);
const currentChat = ref("");
const menu = ref<{ x: number; y: number } | null>(null);
const stage = ref<HTMLElement>();
const runtimes = new Map<number, Runtime>();
const pendingOutput = new Map<string, TerminalOutput[]>();
let nextKey = 1;
let active = true;
let off: UnlistenFn | undefined;
let resize: ResizeObserver | undefined;
let themeObserver: MutationObserver | undefined;
let fitFrame = 0;

const desk = computed(() => desks.value.find((item) => item.id === currentChat.value));
const tabs = computed(() => desk.value?.tabs ?? []);
const activeKey = computed(() => desk.value?.activeKey ?? 0);
const activeTab = computed(() => tabs.value.find((tab) => tab.key === activeKey.value));
const mountedTabs = computed(() =>
  desks.value.flatMap((item) => item.tabs.map((tab) => ({ ...tab, chatId: item.id }))),
);

function chatKey(id = props.chatId) {
  return id?.trim() || "";
}

function deskFor(key: number) {
  return desks.value.find((item) => item.tabs.some((tab) => tab.key === key));
}

const send = <T,>(operation: string, args = {}) =>
  invoke<T>("workbench_terminal", { operation, ...args });

function runtimeFor(key: number) {
  let runtime = runtimes.get(key);
  if (!runtime) {
    runtime = {
      exited: false,
      starting: true,
      size: { cols: 80, rows: 24 },
      operation: Promise.resolve(),
    };
    runtimes.set(key, runtime);
  }
  return runtime;
}

function publish(key: number) {
  const runtime = runtimes.get(key);
  const owner = deskFor(key);
  if (!runtime || !owner) return;
  const index = owner.tabs.findIndex((tab) => tab.key === key);
  const current = owner.tabs[index];
  if (!current || (current.exited === runtime.exited && current.starting === runtime.starting))
    return;
  const next = owner.tabs.slice();
  next[index] = { ...current, exited: runtime.exited, starting: runtime.starting };
  owner.tabs = next;
}

function fitTerminal(key = activeKey.value) {
  const runtime = runtimes.get(key);
  const element = runtime?.surface;
  const term = runtime?.term;
  if (!props.visible || key !== activeKey.value || !runtime || !term || !element?.clientWidth)
    return;
  const { width, height } = term._core._renderService.dimensions.css.cell;
  if (!width || !height) return;
  const box = getComputedStyle(element);
  const innerWidth =
    element.clientWidth - parseFloat(box.paddingLeft) - parseFloat(box.paddingRight);
  const innerHeight =
    element.clientHeight - parseFloat(box.paddingTop) - parseFloat(box.paddingBottom);
  const scrollbarWidth = term._core.viewport?.scrollBarWidth ?? 12;
  const next = {
    cols: Math.max(8, Math.floor((innerWidth - scrollbarWidth) / width)),
    rows: Math.max(2, Math.floor(innerHeight / height)),
  };
  if (next.cols === runtime.size.cols && next.rows === runtime.size.rows) return;
  runtime.size = next;
  term.resize(next.cols, next.rows);
  queueOperation(runtime, "resize", next);
}

function scheduleFit() {
  if (fitFrame) return;
  fitFrame = requestAnimationFrame(() => {
    fitFrame = 0;
    fitTerminal();
  });
}

function queueOperation(runtime: Runtime, operation: "resize" | "write", args: object) {
  const id = runtime.pty;
  if (!id || runtime.exited) return;
  runtime.operation = runtime.operation
    .then(async () => {
      if (active && runtime.pty === id && !runtime.exited)
        await send(operation, { session: id, ...args });
    })
    .catch(() => {});
}

function applyTerminalAppearance(term: WorkbenchTerminal, surface?: HTMLElement) {
  const appearance = terminalAppearance(surface);
  term.options.fontFamily = appearance.fontFamily;
  term.options.theme = appearance.theme;
  term.options.fontSize = appearance.fontSize;
  term.options.fontWeight = appearance.fontWeight;
  term.options.fontWeightBold = appearance.fontWeightBold;
  term.options.minimumContrastRatio = appearance.minimumContrastRatio;
}

function refreshAppearance() {
  for (const runtime of runtimes.values()) {
    if (!runtime.term) continue;
    applyTerminalAppearance(runtime.term, runtime.surface);
  }
  scheduleFit();
}

function onFontsLoaded() {
  for (const runtime of runtimes.values()) runtime.term?._core._charSizeService.measure();
  scheduleFit();
}

function onOutput(output: TerminalOutput) {
  if (!active) return;
  for (const [key, runtime] of runtimes) {
    if (!runtime.pty || output.session !== runtime.pty) continue;
    if (output.event === "pty.exit") {
      runtime.exited = true;
      publish(key);
    } else if (output.data) runtime.term?.write(output.data);
    return;
  }
  if (![...runtimes.values()].some((runtime) => runtime.starting && !runtime.pty)) return;
  const queued = pendingOutput.get(output.session) ?? [];
  queued.push(output);
  pendingOutput.set(output.session, queued);
}

async function start(key: number) {
  const runtime = runtimeFor(key);
  runtime.starting = true;
  runtime.exited = false;
  publish(key);
  try {
    if (runtime.pty) {
      await send("close", { session: runtime.pty });
      runtime.pty = undefined;
    }
    runtime.term?.reset();
    fitTerminal(key);
    runtime.cwd = deskFor(key)?.cwd ?? props.cwd;
    const id = await send<string>("open", { cwd: runtime.cwd, ...runtime.size });
    if (!active || !runtimes.has(key)) {
      await send("close", { session: id });
      return;
    }
    runtime.pty = id;
    const pending = pendingOutput.get(id) ?? [];
    pendingOutput.delete(id);
    for (const output of pending) onOutput(output);
    if (props.visible && key === activeKey.value) runtime.term?.focus();
  } catch {
    runtime.exited = true;
  } finally {
    runtime.starting = false;
    publish(key);
  }
}

function snapshot(chatId: string, id: string | null, lines: number) {
  return terminalSnapshot(desks.value, runtimes, chatKey(chatId), id, lines, shellTitle.value);
}
defineExpose({ snapshot });

async function openSurface(key: number) {
  const runtime = runtimes.get(key);
  if (!runtime?.surface || runtime.term) return;
  const Terminal = await loadWorkbenchTerminal(xtermUrl);
  if (!active || runtime.surface !== runtimes.get(key)?.surface) return;
  const term = new Terminal({
    cursorBlink: true,
    cursorStyle: "bar",
    cursorWidth: 2,
    lineHeight: 1.2,
    scrollback: 8000,
    windowsPty: { backend: "conpty" },
    ...terminalAppearance(runtime.surface),
  });
  runtime.term = term;
  term.open(runtime.surface);
  term.onData((data) => queueOperation(runtime, "write", { data }));
  bindTerminalKeys(term, {
    exited: () => Boolean(runtimes.get(key)?.exited),
    restart: () => void start(key),
  });
  await start(key);
}

function bindSurface(key: number, element: Element | null) {
  if (!(element instanceof HTMLElement)) return;
  const runtime = runtimeFor(key);
  if (runtime.surface === element) return;
  runtime.surface = element;
  if (!runtime.term) void openSurface(key);
}

async function addTab() {
  const owner = desk.value;
  if (!owner) return;
  const key = nextKey++;
  owner.tabs = [...owner.tabs, { key, title: shellTitle.value, exited: false, starting: true }];
  owner.activeKey = key;
  menu.value = null;
  await nextTick();
  scheduleFit();
}

async function selectTab(key: number) {
  const owner = desk.value;
  if (!owner) return;
  owner.activeKey = key;
  menu.value = null;
  await nextTick();
  scheduleFit();
  runtimes.get(key)?.term?.focus();
}

async function closeTab(key: number) {
  const owner = deskFor(key);
  const runtime = runtimes.get(key);
  if (!owner) return;
  if (owner.tabs.length <= 1) {
    await start(key);
    return;
  }
  runtime?.term?.dispose();
  if (runtime?.pty) void send("close", { session: runtime.pty }).catch(() => {});
  runtimes.delete(key);
  owner.tabs = owner.tabs.filter((tab) => tab.key !== key);
  if (owner.activeKey === key) owner.activeKey = owner.tabs[owner.tabs.length - 1]?.key ?? 0;
  menu.value = null;
  await nextTick();
  scheduleFit();
}

let showing = Promise.resolve();

function showChat() {
  const run = showing.then(showChatNow);
  showing = run.then(
    () => undefined,
    () => undefined,
  );
  return run;
}

async function showChatNow() {
  const id = chatKey();
  if (currentChat.value === "" && id) {
    const blank = desks.value.find((item) => item.id === "");
    if (blank && !desks.value.some((item) => item.id === id)) {
      blank.id = id;
      if (props.cwd) blank.cwd = props.cwd;
      currentChat.value = id;
      menu.value = null;
      await nextTick();
      scheduleFit();
      runtimes.get(blank.activeKey)?.term?.focus();
      return;
    }
  }
  currentChat.value = id;
  let owner = desks.value.find((item) => item.id === id);
  if (!owner) {
    owner = { id, cwd: props.cwd, tabs: [], activeKey: 0 };
    desks.value = [...desks.value, owner];
    await addTab();
    return;
  }
  if (props.cwd) owner.cwd = props.cwd;
  menu.value = null;
  await nextTick();
  scheduleFit();
  if (props.visible) runtimes.get(owner.activeKey)?.term?.focus();
}

function onContextMenu(event: MouseEvent) {
  const term = runtimes.get(activeKey.value)?.term;
  if (!term) return;
  event.preventDefault();
  menu.value = { x: event.clientX, y: event.clientY };
}

async function menuAction(action: "copy" | "paste" | "all" | "clear") {
  const term = runtimes.get(activeKey.value)?.term;
  menu.value = null;
  if (!term) return;
  if (action === "copy") await copySelection(term);
  if (action === "paste") await pasteInto(term);
  if (action === "all") term.selectAll();
  if (action === "clear") term.clear();
  term.focus();
}

function closeMenu() {
  menu.value = null;
}

async function initialize() {
  resize = new ResizeObserver(scheduleFit);
  if (stage.value) resize.observe(stage.value);
  themeObserver = new MutationObserver(refreshAppearance);
  themeObserver.observe(document.documentElement, {
    attributes: true,
    attributeFilter: ["data-theme", "data-theme-mode", "style"],
  });
  document.fonts.addEventListener("loadingdone", onFontsLoaded);
  document.addEventListener("pointerdown", closeMenu);
  const unlisten = await listen<TerminalOutput>("terminal-output", (event) =>
    onOutput(event.payload),
  );
  if (!active) {
    unlisten();
    return;
  }
  off = unlisten;
  await showChat();
}

onMounted(initialize);
watch(
  () => props.chatId,
  () => void showChat(),
);
watch(
  () => props.visible,
  (visible) => {
    if (visible) {
      scheduleFit();
      runtimes.get(activeKey.value)?.term?.focus();
    }
  },
  { flush: "post" },
);

onBeforeUnmount(() => {
  active = false;
  off?.();
  resize?.disconnect();
  themeObserver?.disconnect();
  document.fonts.removeEventListener("loadingdone", onFontsLoaded);
  document.removeEventListener("pointerdown", closeMenu);
  cancelAnimationFrame(fitFrame);
  for (const runtime of runtimes.values()) {
    runtime.term?.dispose();
    if (runtime.pty) void send("close", { session: runtime.pty }).catch(() => {});
  }
  runtimes.clear();
});
</script>

<template>
  <div class="terminal-panel">
    <header class="terminal-bar">
      <div class="terminal-tabs" role="tablist">
        <div
          v-for="tab in tabs"
          :key="tab.key"
          class="terminal-tab"
          role="tab"
          :class="{ active: tab.key === activeKey }"
          :aria-selected="tab.key === activeKey"
          @click="selectTab(tab.key)"
        >
          <TerminalSquare :size="13" />
          <span>{{ tab.title }}</span>
          <span v-if="tab.exited" class="terminal-tab-exit">{{ zh ? "已退出" : "Exited" }}</span>
          <button
            v-if="tabs.length > 1"
            type="button"
            class="terminal-tab-close"
            :aria-label="zh ? '关闭终端' : 'Close terminal'"
            @click.stop="closeTab(tab.key)"
          >
            <X :size="12" />
          </button>
        </div>
      </div>
      <div class="terminal-actions">
        <button
          type="button"
          class="terminal-action"
          :title="zh ? '新建终端' : 'New terminal'"
          :aria-label="zh ? '新建终端' : 'New terminal'"
          @click="addTab"
        >
          <Plus :size="15" />
        </button>
        <button
          type="button"
          class="terminal-action"
          :disabled="activeTab?.starting"
          :title="zh ? '重启终端' : 'Restart terminal'"
          :aria-label="zh ? '重启终端' : 'Restart terminal'"
          @click="start(activeKey)"
        >
          <RotateCcw :size="14" />
        </button>
      </div>
    </header>
    <div ref="stage" class="terminal-stage">
      <div
        v-for="tab in mountedTabs"
        :key="tab.key"
        v-show="tab.chatId === currentChat && tab.key === activeKey"
        class="terminal-surface"
        :ref="(element) => bindSurface(tab.key, element as Element | null)"
        @contextmenu="onContextMenu"
      />
      <button
        v-if="activeTab?.exited"
        type="button"
        class="terminal-exit"
        @click="start(activeKey)"
      >
        {{
          zh ? "进程已退出，回车或点击重新启动" : "Process exited. Press Enter or click to restart"
        }}
      </button>
      <div
        v-if="menu"
        class="terminal-menu"
        :style="{ left: `${menu.x}px`, top: `${menu.y}px` }"
        @pointerdown.stop
      >
        <button type="button" @click="menuAction('copy')">{{ zh ? "复制" : "Copy" }}</button>
        <button type="button" @click="menuAction('paste')">{{ zh ? "粘贴" : "Paste" }}</button>
        <button type="button" @click="menuAction('all')">{{ zh ? "全选" : "Select all" }}</button>
        <button type="button" @click="menuAction('clear')">{{ zh ? "清屏" : "Clear" }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.terminal-panel {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-width: 0;
  min-height: 0;
  background: transparent;
  color: var(--peek-code-fg, var(--peek-text));
}
.terminal-bar {
  display: flex;
  align-items: center;
  gap: 6px;
  height: 34px;
  flex: none;
  padding: 0 6px 0 8px;
}
.terminal-tabs {
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 2px;
  overflow-x: auto;
}
.terminal-tab {
  height: 26px;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 0 8px;
  border-radius: 6px;
  background: transparent;
  color: var(--peek-muted);
  font-size: 12px;
  white-space: nowrap;
  cursor: pointer;
}
.terminal-tab.active {
  background: var(--peek-code-body-bg, var(--peek-code-bg));
  color: var(--peek-text);
}
.terminal-tab-exit {
  color: var(--peek-warning, var(--peek-muted));
  font-size: 11px;
}
.terminal-tab-close {
  width: 16px;
  height: 16px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--peek-muted);
}
.terminal-actions {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 2px;
}
.terminal-action {
  width: 26px;
  height: 26px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: 6px;
  background: transparent;
  color: var(--peek-muted);
}
.terminal-action:hover:not(:disabled),
.terminal-tab:hover,
.terminal-tab-close:hover {
  background: var(--peek-hover-bg);
  color: var(--peek-text);
}
.terminal-stage {
  position: relative;
  flex: 1 1 0;
  min-height: 0;
  margin: 0 8px 8px;
  border-radius: 8px;
  overflow: hidden;
  background: var(--peek-code-body-bg, var(--peek-code-bg));
}
.terminal-surface {
  height: 100%;
  padding: 8px 4px 8px 12px;
  overflow: hidden;
  cursor: text;
}
.terminal-surface :deep(.xterm) {
  height: 100%;
}
.terminal-exit {
  position: absolute;
  left: 12px;
  bottom: 10px;
  max-width: calc(100% - 24px);
  padding: 6px 10px;
  border-radius: 8px;
  background: var(--peek-surface);
  color: var(--peek-text);
  border: 1px solid var(--peek-border);
  font-size: 12px;
}
.terminal-menu {
  position: fixed;
  z-index: 30;
  min-width: 132px;
  padding: 4px;
  border-radius: 8px;
  background: var(--peek-surface);
  border: 1px solid var(--peek-border);
  box-shadow: var(--peek-code-shadow, 0 8px 24px rgb(0 0 0 / 16%));
}
.terminal-menu button {
  width: 100%;
  height: 28px;
  padding: 0 8px;
  border-radius: 5px;
  background: transparent;
  color: var(--peek-text);
  font-size: 12px;
  text-align: left;
}
.terminal-menu button:hover {
  background: var(--peek-hover-bg);
}
</style>
