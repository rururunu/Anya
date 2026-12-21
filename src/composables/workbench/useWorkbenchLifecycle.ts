import { nextTick, onMounted, onUnmounted, watch, type Ref } from "vue";
import type { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type ChatInputBar from "@/components/chat/ChatInputBar.vue";
import {
  listenAskUser,
  listenChatFinished,
  listenInteractionResolved,
  listenPathPermission,
  listenToolApproval,
  listenToolFinished,
  setWindowSessionView,
  takeInterruptedTurns,
} from "@/services/ipc";
import { tr } from "@/services/i18n";
import { useAppStore } from "@/stores/app";
import { useChatStore } from "@/stores/chat";
import { useChatModelStore } from "@/stores/chatModel";
import { useSettingStore } from "@/stores/setting";
import { useUpdaterStore } from "@/stores/updater";
import type { Workspace } from "@/commands/workspace";
import { DEFAULT_SETTINGS_CATEGORY, type CategoryId } from "@/types/setting";
import type { ChatSessionSummary } from "@/types/chat";
import { isPluginAgentSessionId } from "@/services/chat/pluginSession";
import type { PendingInteraction } from "./types";

export interface UseWorkbenchLifecycleOptions {
  appWindow: WebviewWindow;
  activeSessionId: Ref<string>;
  sessions: Ref<ChatSessionSummary[]>;
  workspaces: Ref<Workspace[]>;
  activeSessionWorkspaceId: Ref<string | null>;
  initializing: Ref<boolean>;
  inputRef: Ref<InstanceType<typeof ChatInputBar> | null>;
  settingsOpen: Ref<boolean>;
  windowFocused?: Ref<boolean>;
  refreshScheduleUnread: () => Promise<void>;
  openSettings: (category?: CategoryId) => void;
  syncMaximizedState: () => Promise<void>;
  refreshSessions: () => Promise<void>;
  selectConversation: (sessionId: string) => Promise<void>;
  createQuickConversation: () => Promise<void>;
  refreshCheckpoints: () => Promise<void>;
  clearSessionUnread: (sessionId: string) => void;
  markSessionUnread: (sessionId: string) => void;
  isSessionBeingViewed: (sessionId: string) => Promise<boolean>;
  notifyWhenNotViewed: (
    sessionId: string,
    title: string,
    body: string,
    requestId?: string,
  ) => Promise<boolean>;
  dismissNotificationForInteraction: (requestId?: string, sessionId?: string) => Promise<void>;
  pendingInteractions: Ref<Record<string, PendingInteraction>>;
  setPendingInteraction: (sessionId: string, interaction: PendingInteraction) => void;
  removePendingInteraction: (sessionId: string, requestId?: string) => boolean;
  syncPendingInteractions: (sessionId: string) => Promise<void>;
  resolvePendingInteraction: (requestId: string, sessionId?: string) => void;
  sessionDisplayName: (sessionId: string) => string;
  updateReviewWidth: () => void;
  updateNavigationWidth: () => void;
  handleWorkbenchHotkey: (event: KeyboardEvent) => void;
  moveWorkspacePointerDrag: (event: PointerEvent) => void;
  finishWorkspacePointerDrag: (event: PointerEvent) => void;
  cancelWorkspacePointerDrag: (event: PointerEvent) => void;
}

/**
 * Boot sequence (restore last session, fade out the loader) and every
 * window / IPC event listener the workbench keeps alive for its lifetime.
 * Registered here so `Main.vue` only has to call this once.
 */
export function useWorkbenchLifecycle(options: UseWorkbenchLifecycleOptions) {
  const {
    appWindow,
    activeSessionId,
    sessions,
    workspaces,
    activeSessionWorkspaceId,
    initializing,
    inputRef,
    settingsOpen,
    openSettings,
    syncMaximizedState,
    refreshSessions,
    selectConversation,
    createQuickConversation,
    refreshCheckpoints,
    clearSessionUnread,
    markSessionUnread,
    isSessionBeingViewed,
    notifyWhenNotViewed,
    dismissNotificationForInteraction,
    pendingInteractions,
    setPendingInteraction,
    removePendingInteraction,
    syncPendingInteractions,
    resolvePendingInteraction,
    sessionDisplayName,
    updateReviewWidth,
    updateNavigationWidth,
    handleWorkbenchHotkey,
    moveWorkspacePointerDrag,
    finishWorkspacePointerDrag,
    cancelWorkspacePointerDrag,
  } = options;

  const appStore = useAppStore();
  const chatStore = useChatStore();
  const settingStore = useSettingStore();
  const unlisteners: UnlistenFn[] = [];
  let pendingWorkbenchSessionId = "";

  const handleLayoutResize = () => {
    updateNavigationWidth();
    updateReviewWidth();
  };

  watch(activeSessionId, (sessionId) => void setWindowSessionView(sessionId), { immediate: true });

  onMounted(async () => {
    await syncMaximizedState();
    unlisteners.push(await appWindow.onResized(() => void syncMaximizedState()));
    unlisteners.push(
      await appWindow.onFocusChanged(({ payload: focused }) => {
        if (options.windowFocused) {
          options.windowFocused.value = focused;
        }
        if (focused && !settingsOpen.value) {
          clearSessionUnread(activeSessionId.value);
          void syncPendingInteractions("").catch(console.warn);
        }
      }),
    );
    unlisteners.push(
      await listen("open-workbench-settings", () => {
        openSettings(appStore.settingsCategory || DEFAULT_SETTINGS_CATEGORY);
      }),
    );
    unlisteners.push(
      await listen<string>("workbench-open-session", async (event) => {
        pendingWorkbenchSessionId = event.payload;
        settingsOpen.value = false;
        if (initializing.value) return;
        await refreshSessions();
        await selectConversation(event.payload);
      }),
    );

    try {
      await refreshSessions();
      if (pendingWorkbenchSessionId) await selectConversation(pendingWorkbenchSessionId);
      else if (sessions.value[0]) await selectConversation(sessions.value[0].sessionId);
      else await createQuickConversation();
    } finally {
      // Let the first content frame paint under the loader before fading it out.
      await nextTick();
      await new Promise<void>((resolve) => {
        requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
      });
      initializing.value = false;
    }

    if (pendingWorkbenchSessionId && activeSessionId.value !== pendingWorkbenchSessionId) {
      await refreshSessions();
      await selectConversation(pendingWorkbenchSessionId);
    }

    unlisteners.push(
      await listenChatFinished(async (payload) => {
        if (!payload.sessionId || payload.finishReason === "cancelled") return;
        if (payload.sessionId.startsWith("session-task-")) void options.refreshScheduleUnread();
        if (payload.sessionId === activeSessionId.value) void refreshCheckpoints();
        if (await isSessionBeingViewed(payload.sessionId)) clearSessionUnread(payload.sessionId);
        else markSessionUnread(payload.sessionId);
      }),
    );
    unlisteners.push(
      await listenToolFinished(({ toolName }) => {
        if (toolName === "manage_schedule" || toolName === "schedule_edit") void refreshSessions();
      }),
    );
    unlisteners.push(
      await listen("history-updated", async () => {
        await refreshSessions();
        if (
          activeSessionId.value &&
          !sessions.value.some((session) => session.sessionId === activeSessionId.value)
        ) {
          const next = sessions.value[0]?.sessionId;
          if (next) await selectConversation(next);
          else await createQuickConversation();
        }
      }),
    );
    unlisteners.push(
      await listen("workspaces-changed", async () => {
        await refreshSessions();
        if (
          activeSessionWorkspaceId.value &&
          !workspaces.value.some((workspace) => workspace.id === activeSessionWorkspaceId.value)
        ) {
          activeSessionWorkspaceId.value = null;
        }
      }),
    );
    unlisteners.push(
      await listenAskUser((payload) => {
        const sessionId = payload.sessionId || activeSessionId.value;
        if (isPluginAgentSessionId(sessionId)) return;
        setPendingInteraction(sessionId, {
          kind: "ask_user",
          value: { requestId: payload.requestId, questions: payload.questions },
        });
        void notifyWhenNotViewed(
          sessionId,
          tr(settingStore.language, "notification.needsInput"),
          payload.questions[0]?.question || sessionDisplayName(sessionId),
          payload.requestId,
        );
      }),
    );
    unlisteners.push(
      await listenPathPermission((payload) => {
        const sessionId = payload.sessionId || activeSessionId.value;
        if (isPluginAgentSessionId(sessionId)) return;
        setPendingInteraction(sessionId, { kind: "path_permission", value: payload });
        void notifyWhenNotViewed(
          sessionId,
          tr(settingStore.language, "notification.pathPermission"),
          payload.path,
          payload.requestId,
        );
      }),
    );
    unlisteners.push(
      await listenToolApproval((payload) => {
        const sessionId = payload.sessionId || activeSessionId.value;
        if (isPluginAgentSessionId(sessionId)) return;
        setPendingInteraction(sessionId, { kind: "tool_approval", value: payload });
        chatStore.attachToolApprovalPreview(
          sessionId,
          payload.toolName,
          payload.preview ?? null,
          activeSessionId.value,
        );
        void notifyWhenNotViewed(
          sessionId,
          tr(settingStore.language, "notification.approval"),
          payload.title || payload.toolName,
          payload.requestId,
        );
      }),
    );
    unlisteners.push(
      await listenInteractionResolved((payload) => {
        const matchedSessionId =
          payload.sessionId ??
          Object.entries(pendingInteractions.value).find(
            ([, interaction]) => interaction.value.requestId === payload.requestId,
          )?.[0];
        resolvePendingInteraction(payload.requestId, payload.sessionId);
        void dismissNotificationForInteraction(payload.requestId, matchedSessionId);
        if (!matchedSessionId) return;
        removePendingInteraction(matchedSessionId, payload.requestId);
        if (matchedSessionId === activeSessionId.value)
          void nextTick(() => inputRef.value?.focusInput());
      }),
    );
    unlisteners.push(
      await appWindow.listen("workbench-opened", () => {
        void refreshSessions();
        void syncPendingInteractions("").catch(console.warn);
        void inputRef.value?.focusInput();
      }),
    );

    await syncPendingInteractions("").catch(console.warn);
    globalThis.addEventListener("resize", handleLayoutResize);
    globalThis.addEventListener("keydown", handleWorkbenchHotkey);
    globalThis.addEventListener("pointermove", moveWorkspacePointerDrag);
    globalThis.addEventListener("pointerup", finishWorkspacePointerDrag);
    globalThis.addEventListener("pointercancel", cancelWorkspacePointerDrag);
    handleLayoutResize();
    useUpdaterStore().startPolling();

    // Claim once, after chat listeners and the session/workspace catalog are ready.
    const interrupted = await takeInterruptedTurns().catch((error) => {
      console.warn("Could not load interrupted tasks", error);
      return {} as Record<string, string>;
    });
    if (Object.keys(interrupted).length === 0) return;
    const models = useChatModelStore();
    if (models.loading && !models.models.length) {
      await new Promise<void>((resolve) => {
        const stop = watch(
          () => models.loading,
          (loading) => {
            if (!loading) {
              stop();
              resolve();
            }
          },
        );
      });
    }
    if (!models.models.length) await models.fetch();
    // Leave the manual action available if providers are unavailable at startup.
    if (!models.models.length) return;
    for (const [sessionId, messageId] of Object.entries(interrupted)) {
      const session = sessions.value.find((item) => item.sessionId === sessionId);
      if (!session || session.archived || chatStore.sending[sessionId]) continue;
      if (session.workspaceId && !workspaces.value.some((w) => w.id === session.workspaceId))
        continue;
      await chatStore.loadHistory(sessionId);
      await chatStore.resumeTask(sessionId, messageId);
    }
  });

  onUnmounted(() => {
    useUpdaterStore().stopPolling();
    for (const unlisten of unlisteners) unlisten();
    globalThis.removeEventListener("resize", handleLayoutResize);
    globalThis.removeEventListener("keydown", handleWorkbenchHotkey);
    globalThis.removeEventListener("pointermove", moveWorkspacePointerDrag);
    globalThis.removeEventListener("pointerup", finishWorkspacePointerDrag);
    globalThis.removeEventListener("pointercancel", cancelWorkspacePointerDrag);
  });
}
