<template>
  <div class="overlay-shell" data-tauri-drag-region>
    <PeekPanel
      :mode="mode"
      :session-id="sessionId"
      :captured-context="capturedContext"
      :context-ready="contextReady"
      @layout-change="handleLayoutChange"
      @content-height="handleContentHeight"
      @enter-chat="enterChatMode"
      @context-consumed="capturedContext = null"
      @selection-removed="removeCapturedSelection"
      @close="close"
    />
  </div>
</template>

<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from "vue";
import { LogicalPosition, LogicalSize } from "@tauri-apps/api/dpi";
import { currentMonitor } from "@tauri-apps/api/window";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import PeekPanel from "@/components/chat/PeekPanel.vue";
import {
  closeOverlay,
  expandOverlayForChat,
  resizeOverlayInput,
  setOverlayChatMode,
  takeOverlayContext,
} from "@/services/ipc";
import { createLogger } from "@/services/logger";
import { useChatStore } from "@/stores/chat";
import { useSettingStore } from "@/stores/setting";
import type { CapturedContext } from "@/types/chat";
import { IPC_EVENTS } from "@/types/ipc";

const log = createLogger("overlay");

const chatStore = useChatStore();
const settingStore = useSettingStore();

const capturedContext = ref<CapturedContext | null>(null);
const contextReady = ref(false);

function removeCapturedSelection() {
  if (!capturedContext.value) return;
  capturedContext.value = {
    ...capturedContext.value,
    selection: undefined,
  };
}

const PANEL_WIDTH = 640;
// 52px draft row, 2px of dock borders and 12px of window margins.
const INPUT_HEIGHT = 66;
const CHAT_HEIGHT_PREFERRED = 240;
const OVERLAY_MIN_HEIGHT_CHAT = 240;
const SUGGESTION_ROW_HEIGHT = 30;
const SUGGESTION_PADDING = 9;
const PICKER_VISIBLE_ROWS = 8;
const CONTEXT_PREVIEW_HEIGHT = 30;
const INPUT_BAR_HEIGHT = INPUT_HEIGHT;

const mode = ref<"input" | "chat">("input");
const sessionId = ref("");
const lastComposerExtraHeight = ref(0);
const chatWindowInitialized = ref(false);
const diffSidebarOpen = ref(false);
const subagentSidebarOpen = ref(false);
const runtimeSidebarOpen = ref(false);
const imageSidebarOpen = ref(false);
let layoutResizeQueue = Promise.resolve();
let chatGrowthFrame = 0;
let chatGrowthInFlight = 0;
let pendingContentHeight = 0;
let grownChatHeight = OVERLAY_MIN_HEIGHT_CHAT;
let chatGrowthLimit = 520;
function handleContentHeight(height: number) {
  if (mode.value !== "chat") return;
  pendingContentHeight = height;
  if (chatGrowthFrame) return;
  chatGrowthFrame = requestAnimationFrame(() => {
    chatGrowthFrame = 0;
    const target = Math.min(chatGrowthLimit, Math.max(grownChatHeight, pendingContentHeight));
    if (target <= grownChatHeight + 1) {
      if (chatGrowthInFlight === 0) {
        window.dispatchEvent(new Event("overlay-content-growth-settled"));
      }
      return;
    }
    grownChatHeight = target;
    chatGrowthInFlight++;
    const revision = chatEntryRevision;
    void queueLayoutResize(async () => {
      try {
        if (mode.value !== "chat" || revision !== chatEntryRevision) return;
        const overlayWindow = getCurrentWebviewWindow();
        const size = (await overlayWindow.outerSize()).toLogical(await overlayWindow.scaleFactor());
        await resizeWindow(
          size.width / ((settingStore.zoom || 100) / 100),
          target,
          true,
          false,
          "bottom",
        );
      } finally {
        chatGrowthInFlight = Math.max(0, chatGrowthInFlight - 1);
        if (chatGrowthInFlight === 0) {
          window.dispatchEvent(new Event("overlay-content-growth-settled"));
        }
      }
    });
  });
}
let windowWidthBeforeSidebar = PANEL_WIDTH;
let windowWidthWithSidebar = PANEL_WIDTH;
/** Last applied input-mode design size — skip redundant Win32 setMinSize/setSize. */
let lastInputDesignHeight = 0;
let pendingInputDesignHeight: number | null = null;
let inputResizeRevision = 0;
let lastConstraints = "";
let lastResizable: boolean | undefined;
let chatEntryRevision = 0;
let enteringChat = false;

const windowLabel = getCurrentWebviewWindow().label;

onUnmounted(() => {
  if (chatGrowthFrame) cancelAnimationFrame(chatGrowthFrame);
  ++chatEntryRevision;
  ++inputResizeRevision;
});

function computePickerHeight(rowCount: number) {
  if (rowCount <= 0) {
    return 0;
  }
  const visibleRows = Math.min(rowCount, PICKER_VISIBLE_ROWS);
  return SUGGESTION_PADDING + visibleRows * SUGGESTION_ROW_HEIGHT;
}

async function applySizeConstraints(
  layout: "input" | "chat",
  minHeight: number,
  designWidth = PANEL_WIDTH,
) {
  const window = getCurrentWebviewWindow();
  // Native size and constraint changes restore a maximized window. Layout
  // updates still occur while a user is interacting with the chat, so they
  // must become no-ops until the user explicitly restores the window.
  if (await window.isMaximized()) {
    return;
  }
  const zoom = (settingStore.zoom || 100) / 100;

  const panelWidth = designWidth * zoom;
  const height = minHeight * zoom;
  const constraints = `${layout}:${panelWidth}:${height}`;
  if (constraints === lastConstraints) return;
  try {
    await window.setMaxSize(null);
  } catch (error) {
    console.warn("Failed to clear overlay maximum size; continuing resize:", error);
  }
  await window.setMinSize(new LogicalSize(panelWidth, height));

  if (layout === "chat") {
    try {
      await window.setMaxSize(new LogicalSize(10000 * zoom, 10000 * zoom));
    } catch (error) {
      console.warn("Failed to set overlay maximum size; continuing resize:", error);
    }
  }
  lastConstraints = constraints;
}

async function resizeWindow(
  width: number,
  height: number,
  resizable: boolean,
  skipPositionCorrection = false,
  verticalAnchor: "top" | "bottom" = "top",
) {
  const window = getCurrentWebviewWindow();
  if (await window.isMaximized()) {
    return;
  }
  const [scaleFactor, physicalPosition, physicalSize, monitor] = await Promise.all([
    window.scaleFactor(),
    window.outerPosition(),
    window.outerSize(),
    skipPositionCorrection ? Promise.resolve(null) : currentMonitor(),
  ]);

  const logicalPos = physicalPosition.toLogical(scaleFactor);
  const logicalSize = physicalSize.toLogical(scaleFactor);

  const zoom = (settingStore.zoom || 100) / 100;
  const scaledWidth = width * zoom;
  const scaledHeight = height * zoom;

  const currentHeight = logicalSize.height;
  const currentWidth = logicalSize.width;

  const delta = scaledHeight - currentHeight;
  const deltaWidth = scaledWidth - currentWidth;

  if (lastResizable !== resizable) {
    await window.setResizable(resizable);
    lastResizable = resizable;
  }
  // Skip no-op resizes — setSize on every keystroke causes jitter.
  if (Math.abs(delta) < 0.5 && Math.abs(deltaWidth) < 0.5) {
    return;
  }

  await window.setSize(new LogicalSize(scaledWidth, scaledHeight));

  if (!skipPositionCorrection) {
    // 水平：居中扩展，并 clamp 到当前显示器左右边界
    let newX = logicalPos.x - deltaWidth / 2;

    if (monitor) {
      const monitorPosition = monitor.position.toLogical(scaleFactor);
      const monitorSize = monitor.size.toLogical(scaleFactor);
      const monitorRight = monitorPosition.x + monitorSize.width;
      newX = Math.max(monitorPosition.x, newX);
      newX = Math.min(newX, monitorRight - scaledWidth);
    } else {
      newX = Math.max(0, newX);
    }

    // Keep the top edge stable as the inline draft grows downward.
    let newY = verticalAnchor === "bottom" ? logicalPos.y - delta : logicalPos.y;

    if (monitor) {
      const monitorPosition = monitor.position.toLogical(scaleFactor);
      const monitorSize = monitor.size.toLogical(scaleFactor);
      const monitorBottom = monitorPosition.y + monitorSize.height;
      if (resizable && verticalAnchor === "top" && newY + scaledHeight > monitorBottom) {
        newY = Math.max(monitorPosition.y, monitorBottom - scaledHeight);
      } else if (verticalAnchor === "bottom") {
        newY = Math.max(monitorPosition.y, newY);
      }
    }

    await window.setPosition(new LogicalPosition(newX, newY));
  }
}

function queueLayoutResize(operation: () => Promise<void>) {
  layoutResizeQueue = layoutResizeQueue
    .then(operation)
    .catch((error) => console.error("Failed to resize overlay:", error));
  return layoutResizeQueue;
}

function requestInputResize(height: number, fitAttempt = 0) {
  if (pendingInputDesignHeight !== null && Math.abs(height - pendingInputDesignHeight) < 1) {
    return layoutResizeQueue;
  }
  if (pendingInputDesignHeight === null && Math.abs(height - lastInputDesignHeight) < 1) {
    return layoutResizeQueue;
  }
  const revision = ++inputResizeRevision;
  pendingInputDesignHeight = height;
  return queueLayoutResize(async () => {
    if (revision !== inputResizeRevision || mode.value !== "input") return;
    try {
      try {
        await resizeOverlayInput(height, (settingStore.zoom || 100) / 100);
      } catch (error) {
        // During dev hot reload, the frontend may update before the Rust
        // process registers the new command. Keep the input usable until restart.
        log.warn("Native input resize unavailable; using window resize", error);
        await applySizeConstraints("input", INPUT_HEIGHT);
        await resizeWindow(PANEL_WIDTH, height, false);
      }
      lastConstraints = "";
      lastResizable = false;
      if (revision === inputResizeRevision) {
        lastInputDesignHeight = height;
        // Tauri's reported inner size can still differ from the WebView's
        // actual viewport. Check the rendered dock against the visible edge.
        if (fitAttempt < 2) {
          requestAnimationFrame(() => {
            if (revision !== inputResizeRevision || mode.value !== "input") return;
            const dock = document.querySelector<HTMLElement>(".composer-dock");
            if (!dock) return;
            const zoom = (settingStore.zoom || 100) / 100;
            const missingPixels =
              dock.getBoundingClientRect().bottom + 6 * zoom - window.innerHeight;
            if (missingPixels > 1) {
              void requestInputResize(height + Math.ceil(missingPixels / zoom) + 2, fitAttempt + 1);
            }
          });
        }
      }
    } finally {
      if (revision === inputResizeRevision) pendingInputDesignHeight = null;
    }
  });
}

function handleLayoutChange(payload: {
  showSuggestions: boolean;
  suggestionCount: number;
  showModelMenu: boolean;
  modelMenuHeight: number;
  askUserRowCount?: number;
  pickerRowCount?: number;
  /** Measured/estimated picker height in design px — preferred over rowCount. */
  pickerHeight?: number;
  hasContextPreview?: boolean;
  mode?: "input" | "chat";
  hasImages?: boolean;
  hasFiles?: boolean;
  /** Measured composer .input-bar height (multi-line text, chips, images). */
  inputBarHeight?: number;
  diffSidebarOpen?: boolean;
  subagentSidebarOpen?: boolean;
  runtimeSidebarOpen?: boolean;
  imageSidebarOpen?: boolean;
  sidebarWidth?: number;
}) {
  const modeValue = payload.mode ?? mode.value;
  if (enteringChat) return;
  // Ignore a child layout emitted before the latest mode change was rendered.
  if (modeValue !== mode.value) return;
  const pickerHeight =
    (payload.pickerHeight ?? 0) > 0
      ? payload.pickerHeight!
      : (payload.pickerRowCount ?? 0) > 0
        ? computePickerHeight(payload.pickerRowCount ?? 0)
        : payload.showSuggestions
          ? SUGGESTION_PADDING + payload.suggestionCount * SUGGESTION_ROW_HEIGHT
          : 0;
  const wasSidebarOpen =
    diffSidebarOpen.value ||
    subagentSidebarOpen.value ||
    runtimeSidebarOpen.value ||
    imageSidebarOpen.value;
  diffSidebarOpen.value = modeValue === "chat" && Boolean(payload.diffSidebarOpen);
  subagentSidebarOpen.value = modeValue === "chat" && Boolean(payload.subagentSidebarOpen);
  runtimeSidebarOpen.value = modeValue === "chat" && Boolean(payload.runtimeSidebarOpen);
  imageSidebarOpen.value = modeValue === "chat" && Boolean(payload.imageSidebarOpen);
  const willSidebarOpen =
    diffSidebarOpen.value ||
    subagentSidebarOpen.value ||
    runtimeSidebarOpen.value ||
    imageSidebarOpen.value;
  const sidebarOpening = !wasSidebarOpen && willSidebarOpen;
  const sidebarClosing = wasSidebarOpen && !willSidebarOpen;
  const sidebarWidth = willSidebarOpen ? Math.max(0, payload.sidebarWidth ?? 0) : 0;
  if (sidebarOpening) {
    windowWidthWithSidebar = Math.max(windowWidthBeforeSidebar, sidebarWidth * 2);
  }
  const initialDesignWidth =
    modeValue === "chat" && willSidebarOpen ? windowWidthWithSidebar : PANEL_WIDTH;
  // Chip menus are in-panel pickers now; height comes from pickerHeight.
  // Keep modelMenuHeight only for any leftover floating chrome in input mode.
  const modelMenuHeight =
    modeValue === "input" && payload.showModelMenu ? payload.modelMenuHeight : 0;
  const contextHeight = payload.hasContextPreview ? CONTEXT_PREVIEW_HEIGHT : 0;
  // Prefer measured composer dock height so multi-line Alt+Alt input grows the
  // window and the 1px top/bottom dock borders are never clipped.
  const measuredBarHeight =
    typeof payload.inputBarHeight === "number" && payload.inputBarHeight > 0
      ? payload.inputBarHeight
      : 0;
  const imagesHeight = measuredBarHeight > 0 ? 0 : payload.hasImages ? 60 : 0;
  const filesHeight = measuredBarHeight > 0 ? 0 : payload.hasFiles ? 34 : 0;
  const inputBarHeight = measuredBarHeight > 0 ? measuredBarHeight : INPUT_BAR_HEIGHT;
  // Input mode: grow the native window around in-flow pickers.
  // Chat mode: pickers stay in-flow inside the composer (thread shrinks) so they
  // are never clipped by absolute positioning against overflow:hidden ancestors.
  // Do not resize the chat window for picker chrome.
  const extraHeight =
    (modeValue === "chat" ? 0 : pickerHeight) +
    modelMenuHeight +
    contextHeight +
    imagesHeight +
    filesHeight;

  if (modeValue === "input") {
    chatWindowInitialized.value = false;
    lastComposerExtraHeight.value = 0;
    const nextHeight = inputBarHeight + extraHeight;
    void requestInputResize(nextHeight);
    return;
  }

  if (modeValue === "chat") {
    const deltaExtra = extraHeight - lastComposerExtraHeight.value;

    if (!chatWindowInitialized.value) {
      chatWindowInitialized.value = true;
      lastComposerExtraHeight.value = extraHeight;
      queueLayoutResize(async () => {
        await applySizeConstraints("chat", OVERLAY_MIN_HEIGHT_CHAT, initialDesignWidth);
        await resizeWindow(initialDesignWidth, await preferredChatHeight(extraHeight), true);
      });
      return;
    }

    lastComposerExtraHeight.value = extraHeight;
    if (!sidebarOpening && !sidebarClosing && Math.abs(deltaExtra) < 0.5) return;
    queueLayoutResize(async () => {
      const window = getCurrentWebviewWindow();
      const scaleFactor = await window.scaleFactor();
      const logicalSize = (await window.outerSize()).toLogical(scaleFactor);
      const zoom = (settingStore.zoom || 100) / 100;
      const currentDesignHeight = logicalSize.height / zoom;
      const currentDesignWidth = logicalSize.width / zoom;

      if (sidebarOpening) {
        windowWidthBeforeSidebar = Math.max(PANEL_WIDTH, currentDesignWidth);
        windowWidthWithSidebar = Math.max(windowWidthBeforeSidebar, sidebarWidth * 2);
      }

      const targetDesignWidth = willSidebarOpen
        ? windowWidthWithSidebar
        : sidebarClosing
          ? windowWidthBeforeSidebar
          : currentDesignWidth;
      const minimumDesignWidth = willSidebarOpen ? targetDesignWidth : PANEL_WIDTH;

      // Opening/closing changes the resize constraints even when the current
      // window is already wide enough and no physical resize is necessary.
      if (sidebarOpening || sidebarClosing) {
        await applySizeConstraints("chat", OVERLAY_MIN_HEIGHT_CHAT, minimumDesignWidth);
      }
      if (Math.abs(deltaExtra) < 0.5 && Math.abs(currentDesignWidth - targetDesignWidth) < 0.5) {
        return;
      }
      if (!sidebarOpening && !sidebarClosing) {
        await applySizeConstraints("chat", OVERLAY_MIN_HEIGHT_CHAT, minimumDesignWidth);
      }
      const nextHeight = await constrainedChatHeight(currentDesignHeight + deltaExtra);
      await resizeWindow(targetDesignWidth, nextHeight, true);
    });
  }
}

async function monitorHeightLimit() {
  const window = getCurrentWebviewWindow();
  const monitor = await currentMonitor();
  if (!monitor) return null;
  const scaleFactor = await window.scaleFactor();
  const monitorSize = monitor.size.toLogical(scaleFactor);
  const zoom = (settingStore.zoom || 100) / 100;
  return Math.max(OVERLAY_MIN_HEIGHT_CHAT, (monitorSize.height * 0.5) / zoom);
}

async function preferredChatHeight(extraHeight = 0) {
  const limit = await monitorHeightLimit();
  const preferred = CHAT_HEIGHT_PREFERRED + extraHeight;
  return limit == null ? preferred : Math.min(preferred, limit);
}

async function constrainedChatHeight(height: number) {
  const limit = await monitorHeightLimit();
  return limit == null ? height : Math.min(height, limit);
}

async function enterChatMode(nextSessionId: string) {
  const entry = ++chatEntryRevision;
  enteringChat = true;
  ++inputResizeRevision;
  // Own the initial expansion before the mode watcher emits its layout event.
  chatWindowInitialized.value = true;
  sessionId.value = nextSessionId;
  chatStore.setOverlayDraftSession(nextSessionId);
  lastComposerExtraHeight.value = 0;
  diffSidebarOpen.value = false;
  subagentSidebarOpen.value = false;
  runtimeSidebarOpen.value = false;
  imageSidebarOpen.value = false;
  windowWidthBeforeSidebar = PANEL_WIDTH;
  windowWidthWithSidebar = PANEL_WIDTH;
  await queueLayoutResize(async () => {
    if (entry !== chatEntryRevision) return;
    try {
      // Commit the native rectangle before mounting the transcript.
      await expandOverlayForChat((settingStore.zoom || 100) / 100);
      grownChatHeight = OVERLAY_MIN_HEIGHT_CHAT;
      chatGrowthLimit = (await monitorHeightLimit()) ?? 520;
      lastConstraints = "";
      lastResizable = true;
    } catch (error) {
      log.warn("Native chat expansion failed; using fallback resize", error);
      if (entry !== chatEntryRevision) return;
      await setOverlayChatMode(windowLabel, true);
      await resizeWindow(PANEL_WIDTH, await preferredChatHeight(), true);
      await applySizeConstraints("chat", OVERLAY_MIN_HEIGHT_CHAT);
      chatGrowthLimit = (await monitorHeightLimit()) ?? 520;
    } finally {
      if (entry === chatEntryRevision) {
        enteringChat = false;
        mode.value = "chat";
      }
    }
  });
}

async function resetToInputMode() {
  if (chatGrowthFrame) cancelAnimationFrame(chatGrowthFrame);
  chatGrowthFrame = 0;
  chatGrowthInFlight = 0;
  grownChatHeight = OVERLAY_MIN_HEIGHT_CHAT;
  ++chatEntryRevision;
  enteringChat = false;
  ++inputResizeRevision;
  pendingInputDesignHeight = null;
  lastInputDesignHeight = 0;
  mode.value = "input";
  sessionId.value = "";
  chatWindowInitialized.value = false;
  lastComposerExtraHeight.value = 0;
  diffSidebarOpen.value = false;
  subagentSidebarOpen.value = false;
  runtimeSidebarOpen.value = false;
  imageSidebarOpen.value = false;
  windowWidthBeforeSidebar = PANEL_WIDTH;
  windowWidthWithSidebar = PANEL_WIDTH;
  chatStore.setOverlayDraftSession("");
  await setOverlayChatMode(windowLabel, false);
  if (pendingInputDesignHeight === null && lastInputDesignHeight === 0) {
    await requestInputResize(INPUT_HEIGHT);
  }
}

async function close() {
  ++chatEntryRevision;
  enteringChat = false;
  // 直接通知 Rust 关闭/销毁，由 Rust 侧负责清理状态
  // 不能先 resetToInputMode()，否则会提前清除 chat mode 导致竞态
  await closeOverlay(windowLabel);
}

onMounted(async () => {
  const window = getCurrentWebviewWindow();
  void window.setMaximizable(false);
  // Sync native size with design px + UI zoom before the first paint settles.
  // tauri.conf / window.rs create the unzoomed input size, but zoomed shells still need a
  // matching LogicalSize or the first Alt+Alt frame looks clipped.
  if (mode.value === "input") {
    void requestInputResize(INPUT_HEIGHT);
  }
  void window.listen<CapturedContext>(IPC_EVENTS.contextCaptured, (event) => {
    if (mode.value === "chat") {
      return;
    }
    capturedContext.value = event.payload;
    contextReady.value = true;
    log.debug("overlay interactive ready", { windowLabel, source: "context-captured" });
  });
  const pendingContext = await takeOverlayContext(windowLabel);
  if (pendingContext && mode.value === "input") {
    capturedContext.value = pendingContext;
    contextReady.value = true;
    log.debug("overlay interactive ready", { windowLabel, source: "pending-context" });
  }
  // 基础 overlay 窗口：监听 overlay-hidden 重置 UI
  // 动态窗口（overlay-N）即将被销毁，不需要 reset UI/resize
  const isBaseOverlay = windowLabel === "overlay";
  if (isBaseOverlay) {
    void window.listen("overlay-hidden", () => {
      capturedContext.value = null;
      contextReady.value = false;
      void resetToInputMode();
    });
  }
});

watch(
  () => settingStore.zoom,
  async () => {
    if (mode.value === "chat") {
      const sidebarOpen =
        diffSidebarOpen.value ||
        subagentSidebarOpen.value ||
        runtimeSidebarOpen.value ||
        imageSidebarOpen.value;
      const designWidth = sidebarOpen ? windowWidthWithSidebar : windowWidthBeforeSidebar;
      await applySizeConstraints("chat", OVERLAY_MIN_HEIGHT_CHAT, designWidth);
      const window = getCurrentWebviewWindow();
      const scaleFactor = await window.scaleFactor();
      const logicalSize = (await window.outerSize()).toLogical(scaleFactor);
      const zoom = (settingStore.zoom || 100) / 100;
      await resizeWindow(designWidth, logicalSize.height / zoom, true);
    } else {
      lastInputDesignHeight = 0;
      pendingInputDesignHeight = null;
      void requestInputResize(INPUT_HEIGHT);
    }
  },
);
</script>

<style scoped>
.overlay-shell {
  box-sizing: border-box;
  padding: 6px;
  width: 100%;
  height: 100%;
  overflow: hidden;
  background: transparent;
}
</style>
