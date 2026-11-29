import type { ScheduledTask } from "@/types/schedule";
import { computed, nextTick, ref, watch, type ComputedRef, type Ref } from "vue";

import type ChatInputBar from "@/components/chat/ChatInputBar.vue";
import type { AppConfirmDialog } from "@/components/ui/confirm-dialog";
import type RenameSessionDialog from "@/components/workbench/RenameSessionDialog.vue";
import {
  chatCancel,
  deleteChatSession,
  listChatSessions,
  listScheduledTasks,
  listCheckpoints,
  setChatSessionArchived,
  setChatSessionWorkspace,
} from "@/services/ipc";
import { conversationConsumedTokens } from "@/services/chat/tokenEstimate";
import {
  activeMascotActivity,
  isWaitingForAskUser,
  turnMascotState,
} from "@/services/chat/mascotState";
import type { MascotActivity, MascotState } from "@/types/mascot";
import { formatSessionPreview } from "@/services/chat/sessionPreview";
import {
  isScheduledSessionId,
  isSubagentSessionId,
  rootSessionId,
} from "@/services/chat/subagentSession";
import { isPluginAgentSessionId } from "@/services/chat/pluginSession";
import { findSubagentEntry } from "@/services/chat/subagentPanel";
import { useSubagentSessionStore } from "@/stores/subagentSessions";
import { useSettingStore } from "@/stores/setting";
import { useChatStore } from "@/stores/chat";
import { useChatSessionsStore } from "@/stores/chatSessions";
import {
  clearCurrentWorkspace,
  listWorkspaces,
  trySwitchWorkspace,
  type Workspace,
} from "@/commands/workspace";
import type { AttachedFileChip } from "@/services/chat/attachFiles";
import type { CheckpointInfo, ChatMessage, ChatSessionSummary } from "@/types/chat";
import type { WorkbenchLabels } from "./useWorkbenchLabels";

export type { ArchiveVisualState } from "@/stores/chatSessions";

export interface UseWorkbenchSessionsOptions {
  activeSessionId: Ref<string>;
  activeSessionWorkspaceId: Ref<string | null>;
  workspaces: Ref<Workspace[]>;
  messages: ComputedRef<ChatMessage[]>;
  labels: WorkbenchLabels["labels"];
  navigationLabels: WorkbenchLabels["navigationLabels"];
  confirmDialogRef: Ref<InstanceType<typeof AppConfirmDialog> | null>;
  renameSessionDialogRef: Ref<InstanceType<typeof RenameSessionDialog> | null>;
  inputRef: Ref<InstanceType<typeof ChatInputBar> | null>;
  reviewOpen: Ref<boolean>;
  removePendingInteraction: (sessionId: string, requestId?: string) => boolean;
  clearSessionUnread: (sessionId: string) => void;
}

/**
 * Conversation list, active session/workspace selection, staged-message
 * queue, and checkpoints. Owns everything needed to create, switch to,
 * delete, and send messages within a conversation.
 */
export function useWorkbenchSessions(options: UseWorkbenchSessionsOptions) {
  const {
    activeSessionId,
    activeSessionWorkspaceId,
    workspaces,
    messages,
    labels,
    navigationLabels,
    confirmDialogRef,
    renameSessionDialogRef,
    inputRef,
    reviewOpen,
    removePendingInteraction,
    clearSessionUnread,
  } = options;
  const chatStore = useChatStore();
  const sessionsStore = useChatSessionsStore();
  const subagentSessionStore = useSubagentSessionStore();
  const settingStore = useSettingStore();
  const sessions = computed(() =>
    sessionsStore.summaries.filter((session) => !isPluginAgentSessionId(session.sessionId)),
  );

  const checkpoints = ref<CheckpointInfo[]>([]);
  const pendingStagedEdit = ref<{ sessionId: string; index: number; original: string } | null>(
    null,
  );

  const sessionsLoading = computed(() => sessionsStore.sessionsLoading);
  const titleGeneratingSessionIds = computed(() => sessionsStore.titleGeneratingSessionIds);
  const archiveVisualBySessionId = computed(() => sessionsStore.archiveVisualBySessionId);

  const sessionsWithLiveTokens = computed(() => {
    const base = sessions.value.map((session) => {
      const compose = chatStore.sessionCompose[session.sessionId];
      const workspaceId = session.workspaceId || compose?.draftWorkspaceId || undefined;
      const withWorkspace =
        workspaceId === session.workspaceId ? session : { ...session, workspaceId };
      if (withWorkspace.sessionId !== activeSessionId.value) return withWorkspace;
      return {
        ...withWorkspace,
        estimatedTokens: conversationConsumedTokens(
          messages.value,
          chatStore.sessionConsumedTokens[withWorkspace.sessionId] ?? 0,
        ),
      };
    });
    const knownIds = base.map((session) => session.sessionId);
    // Draft-only rows / draft icons — not every keystroke into sessionCompose.
    void chatStore.draftListVersion;
    const draftOnly = chatStore.listDraftOnlySessions(knownIds).map((draft) => ({
      sessionId: draft.sessionId,
      workspaceId: draft.workspaceId,
      preview: draft.preview,
      messageCount: 0,
      turnCount: 0,
      estimatedTokens: 0,
      updatedAt: draft.updatedAt,
    }));
    const subagentRows = subagentSessionStore.visibleRecords.map((record) => ({
      sessionId: record.sessionId,
      workspaceId: record.workspaceId ?? undefined,
      preview: record.preview,
      messageCount: 0,
      turnCount: 0,
      estimatedTokens: 0,
      updatedAt: Date.now(),
    }));
    return [...subagentRows, ...draftOnly, ...base];
  });

  const draftSessionIds = computed(() => {
    void chatStore.draftListVersion;
    const ids: string[] = [];
    for (const session of sessionsWithLiveTokens.value) {
      if (chatStore.sessionHasDraft(session.sessionId)) {
        ids.push(session.sessionId);
      }
    }
    return ids;
  });
  const scheduledTasks = ref<ScheduledTask[]>([]);
  const tasksBySession = computed(
    () => new Map(scheduledTasks.value.map((task) => [task.sessionId, task])),
  );
  const scheduledSessions = computed(() =>
    sessionsWithLiveTokens.value.filter((s) => isScheduledSessionId(s.sessionId)),
  );
  const ordinarySessions = computed(() =>
    sessionsWithLiveTokens.value.filter(
      (s) => !isScheduledSessionId(s.sessionId) && !isSubagentSessionId(s.sessionId),
    ),
  );
  const quickAskSessions = computed(() =>
    ordinarySessions.value.filter((session) => !session.workspaceId),
  );
  const sessionsByWorkspace = computed(() => {
    const result = new Map<string, ChatSessionSummary[]>();
    for (const session of ordinarySessions.value) {
      if (!session.workspaceId) continue;
      const items = result.get(session.workspaceId) ?? [];
      items.push(session);
      result.set(session.workspaceId, items);
    }
    return result;
  });
  const hasConversationMessages = computed(() =>
    messages.value.some((message) => message.role === "user" || message.role === "assistant"),
  );
  const sending = computed(
    () =>
      Boolean(chatStore.sending[activeSessionId.value]) ||
      chatStore.hasActiveAssistantResponse(activeSessionId.value),
  );
  const runningSessions = computed(() => {
    const states = new Map<string, MascotState>();
    const activities = new Map<string, MascotActivity>();
    const runningTurns = new Map<string, ChatMessage>();
    for (const [sessionId, busy] of Object.entries(chatStore.sending)) {
      if (busy) states.set(sessionId, "thinking");
    }
    for (const [sessionId, messages] of Object.entries(chatStore.sessions)) {
      for (let index = messages.length - 1; index >= 0; index--) {
        const message = messages[index];
        if (
          String(message.role).toLowerCase() === "assistant" &&
          (message.status === "pending" || message.status === "streaming")
        ) {
          const state = turnMascotState(message);
          runningTurns.set(sessionId, message);
          states.set(sessionId, state);
          if (state === "working") {
            activities.set(sessionId, activeMascotActivity(message) ?? "generic");
          }
          break;
        }
      }
    }
    for (const record of subagentSessionStore.visibleRecords) {
      const parentActivities = runningTurns.get(record.parentSessionId)?.toolActivities;
      if (!parentActivities || states.has(record.sessionId)) continue;
      const entry = findSubagentEntry(parentActivities, record.entryId, settingStore.language);
      if (entry?.status === "running") {
        const child = { toolActivities: entry.children };
        if (isWaitingForAskUser(child)) {
          states.set(record.sessionId, "waiting");
        } else {
          states.set(record.sessionId, "working");
          activities.set(record.sessionId, activeMascotActivity(child) ?? "generic");
        }
      }
    }
    return { states, activities };
  });
  const runningSessionStates = computed(() => runningSessions.value.states);
  const runningSessionActivities = computed(() => runningSessions.value.activities);
  const stagedMessages = computed(() => chatStore.stagedMessages[activeSessionId.value] ?? []);
  const contextNotice = computed(() => chatStore.contextNotices[activeSessionId.value] ?? "");
  const activeAssistantMessage = computed(() => {
    const list = messages.value;
    for (let index = list.length - 1; index >= 0; index--) {
      const message = list[index];
      if (
        String(message.role).toLowerCase() === "assistant" &&
        (message.status === "pending" || message.status === "streaming")
      ) {
        return message;
      }
    }
    return undefined;
  });
  const activeAssistantMessageId = computed(() => activeAssistantMessage.value?.id ?? "");

  function createSessionId() {
    return `session-${Date.now()}`;
  }

  function sessionsForWorkspace(workspaceId: string) {
    return sessionsByWorkspace.value.get(workspaceId) ?? [];
  }

  let refreshRevision = 0;
  async function refreshSessions() {
    const revision = ++refreshRevision;
    sessionsStore.sessionsLoading = true;
    try {
      // `null` marks a failed fetch. It used to resolve to [] and get assigned
      // wholesale, so a transient list_workspaces error wiped every workspace
      // off the sidebar until the app was restarted.
      const [tasks, workspaceResponse] = await Promise.all([
        listScheduledTasks().catch(() => null),
        listWorkspaces().catch(() => null),
      ]);
      // Reading the task catalog also creates chats for schedules from older versions.
      const chatResponse = await listChatSessions();
      if (revision !== refreshRevision) return;
      if (tasks) scheduledTasks.value = tasks;
      sessionsStore.setSummaries(chatResponse.sessions);
      sessionsStore.setStartedSessionIds(chatResponse.sessions.map((session) => session.sessionId));
      if (workspaceResponse) workspaces.value = workspaceResponse;
    } catch (error) {
      console.error("list_chat_sessions failed:", error);
    } finally {
      if (revision === refreshRevision) sessionsStore.sessionsLoading = false;
    }
  }

  function createConversation(workspaceId: string | null, sessionId = createSessionId()) {
    chatStore.setSessionMessages(sessionId, []);
    chatStore.ensureCompose(sessionId);
    chatStore.setComposeDraft(sessionId, "", { workspaceId });
    chatStore.setOverlayDraftSession(sessionId);
    activeSessionId.value = sessionId;
    activeSessionWorkspaceId.value = workspaceId;
    checkpoints.value = [];
    reviewOpen.value = false;
    void nextTick(() => inputRef.value?.focusInput());
    return sessionId;
  }

  async function createQuickConversation() {
    await clearCurrentWorkspace();
    createConversation(null);
  }

  async function refreshCheckpoints() {
    const sessionId = activeSessionId.value;
    if (!sessionId) {
      checkpoints.value = [];
      return;
    }
    try {
      checkpoints.value = await listCheckpoints(rootSessionId(sessionId));
    } catch {
      checkpoints.value = [];
    }
  }

  async function selectConversation(sessionId: string) {
    cancelStagedEdit();
    clearSessionUnread(sessionId);
    const parentId = rootSessionId(sessionId);
    const isSubagentView = parentId !== sessionId;
    const historySessionId = isSubagentView ? parentId : sessionId;
    const summary =
      sessions.value.find((session) => session.sessionId === sessionId) ??
      subagentSessionStore.records[sessionId];
    const compose = chatStore.ensureCompose(isSubagentView ? parentId : sessionId);
    const workspaceId =
      (summary && "workspaceId" in summary ? summary.workspaceId : undefined) ??
      compose.draftWorkspaceId ??
      null;
    const previousWorkspaceId = activeSessionWorkspaceId.value;
    if (workspaceId && compose.draftWorkspaceId !== workspaceId) {
      chatStore.setComposeDraft(isSubagentView ? parentId : sessionId, compose.draft ?? "", {
        workspaceId,
      });
    }

    // Switch the visible conversation immediately so the UI is not blocked on IPC.
    activeSessionWorkspaceId.value = workspaceId;
    activeSessionId.value = sessionId;
    chatStore.setOverlayDraftSession(isSubagentView ? parentId : sessionId);
    if (!isSubagentView) {
      void nextTick(() => inputRef.value?.focusInput());
    }

    // Same workspace: skip the round-trip (and workspaces-changed fan-out).
    if (workspaceId !== previousWorkspaceId) {
      if (workspaceId) {
        const switched = await trySwitchWorkspace(workspaceId);
        if (!switched) {
          activeSessionWorkspaceId.value = null;
          chatStore.setComposeDraft(sessionId, compose.draft ?? "", { workspaceId: null });
          console.warn(
            "selectConversation: workspace no longer available, continuing without workspace",
            { sessionId, workspaceId },
          );
        }
      } else {
        try {
          await clearCurrentWorkspace();
        } catch (error) {
          console.warn("selectConversation: clearCurrentWorkspace failed:", error);
        }
      }
    }

    const cached = chatStore.sessions[historySessionId];
    const hasCachedMessages = Array.isArray(cached);
    if (hasCachedMessages) {
      void chatStore.loadHistory(historySessionId);
    } else {
      await chatStore.loadHistory(historySessionId);
    }
    void refreshCheckpoints();
  }

  function dismissSubagentSession(sessionId: string) {
    if (!isSubagentSessionId(sessionId)) return;
    subagentSessionStore.hide(sessionId);
    if (activeSessionId.value === sessionId) {
      const parentId = rootSessionId(sessionId);
      void selectConversation(parentId);
    }
  }

  async function leaveConversation(sessionId: string) {
    pendingStagedEdit.value = null;
    chatStore.removeCompose(sessionId);
    sessionsStore.removeSessionMessages(sessionId);
    clearSessionUnread(sessionId);
    removePendingInteraction(sessionId);
    await refreshSessions();
    if (activeSessionId.value === sessionId) {
      const next = sessionsWithLiveTokens.value.find(
        (session) => session.sessionId !== sessionId,
      )?.sessionId;
      if (next) await selectConversation(next);
      else await createQuickConversation();
    }
  }

  async function moveSessionToWorkspace(sessionId: string, workspaceId: string) {
    if (!sessionId || !workspaceId) return;
    const summary = sessionsWithLiveTokens.value.find((session) => session.sessionId === sessionId);
    const sourceWorkspaceId = summary?.workspaceId ?? null;
    if (sourceWorkspaceId === workspaceId) return;

    const compose = chatStore.ensureCompose(sessionId);
    const previousWorkspaceId = compose.draftWorkspaceId ?? sourceWorkspaceId;
    chatStore.setComposeDraft(sessionId, compose.draft ?? "", { workspaceId });
    sessionsStore.patchSummary(sessionId, { workspaceId });

    try {
      await setChatSessionWorkspace(sessionId, workspaceId);
    } catch (error) {
      console.error("set_chat_session_workspace failed:", error);
      chatStore.setComposeDraft(sessionId, compose.draft ?? "", {
        workspaceId: previousWorkspaceId,
      });
      await refreshSessions();
      return;
    }

    await refreshSessions();
    if (activeSessionId.value === sessionId) {
      activeSessionWorkspaceId.value = workspaceId;
      const switched = await trySwitchWorkspace(workspaceId);
      if (!switched) {
        activeSessionWorkspaceId.value = null;
      }
    }
  }

  async function archiveConversation(sessionId: string) {
    if (sessionsStore.archiveVisualBySessionId[sessionId]) return;

    const known = sessionsStore.summaries.some((session) => session.sessionId === sessionId);
    const wasActive = activeSessionId.value === sessionId;
    const nextSessionId = wasActive
      ? sessionsWithLiveTokens.value.find((session) => session.sessionId !== sessionId)?.sessionId
      : undefined;

    await sessionsStore.playArchiveVisual(sessionId);

    pendingStagedEdit.value = null;
    chatStore.removeCompose(sessionId);
    sessionsStore.removeSessionMessages(sessionId);
    clearSessionUnread(sessionId);
    removePendingInteraction(sessionId);
    sessionsStore.removeSummary(sessionId);

    if (wasActive) {
      if (nextSessionId) void selectConversation(nextSessionId);
      else void createQuickConversation();
    }

    if (known) {
      await setChatSessionArchived(sessionId, true).catch((error) => {
        console.warn("set_chat_session_archived skipped:", error);
      });
    }
    void refreshSessions();
  }

  async function renameConversation(session: ChatSessionSummary) {
    const current = formatSessionPreview(session.preview || "") || labels.value.untitled;
    const saved = await renameSessionDialogRef.value?.edit(session.sessionId, current);
    if (saved) {
      await refreshSessions();
    }
  }

  async function regenerateConversationTitle(sessionId: string) {
    await sessionsStore.regenerateTitle(sessionId);
  }

  async function branchConversation(sessionId: string, messageId?: string) {
    const summary = await sessionsStore.branchSession(sessionId, messageId);
    if (!summary) return;
    const sourceCompose = chatStore.sessionCompose[sessionId];
    if (sourceCompose) {
      chatStore.setCompose(summary.sessionId, {
        chatModel: sourceCompose.chatModel,
        chatModelProvider: sourceCompose.chatModelProvider,
        chatMode: sourceCompose.chatMode === "plan" ? "agent" : sourceCompose.chatMode,
        toolApprovalMode: sourceCompose.toolApprovalMode,
        imageGen: sourceCompose.imageGen,
      });
    } else {
      chatStore.ensureCompose(summary.sessionId);
    }
    chatStore.setComposeDraft(summary.sessionId, "", {
      workspaceId: summary.workspaceId ?? null,
    });
    await refreshSessions();
    await selectConversation(summary.sessionId);
  }

  async function removeConversation(sessionId: string) {
    const confirmed = await confirmDialogRef.value?.ask({
      title: labels.value.deleteConversation,
      description: labels.value.deleteConfirm,
      confirmLabel: navigationLabels.value.confirmDelete,
      cancelLabel: navigationLabels.value.cancel,
    });
    if (!confirmed) return;
    try {
      await deleteChatSession(sessionId);
    } catch (error) {
      // Draft-only sessions may not exist on the backend yet.
      console.warn("delete_chat_session skipped:", error);
    }
    await leaveConversation(sessionId);
  }

  async function guideStaged(index: number) {
    await chatStore.guideStagedMessage(activeSessionId.value, index);
  }

  function startStagedEdit(index: number) {
    // 若正在编辑另一条，先把上一条原文案放回队列，避免覆盖丢失。
    cancelStagedEdit();
    const sessionId = activeSessionId.value;
    const message = chatStore.stagedMessages[sessionId]?.[index];
    if (!message) {
      return;
    }
    // 先移除队列中的原文案并回填输入框；提交或取消时再放回队列，避免丢消息。
    pendingStagedEdit.value = { sessionId, index, original: message };
    chatStore.removeStagedMessage(sessionId, index);
    inputRef.value?.setMessage(message);
    void nextTick(() => inputRef.value?.focusInput());
  }

  function cancelStagedEdit() {
    const pending = pendingStagedEdit.value;
    if (!pending) {
      return;
    }
    pendingStagedEdit.value = null;
    // 编辑未提交：把原文案放回队列原位。
    chatStore.insertStagedMessage(pending.sessionId, pending.index, pending.original);
  }

  function removeStaged(index: number) {
    chatStore.removeStagedMessage(activeSessionId.value, index);
  }

  async function submitMessage(text: string) {
    const trimmed = text.trim();
    if (!trimmed) {
      cancelStagedEdit();
      return;
    }
    const pending = pendingStagedEdit.value;
    if (pending) {
      // 编辑暂存消息：改完的内容放回队列原位，不直接发送（AI 仍在执行中）。
      pendingStagedEdit.value = null;
      chatStore.insertStagedMessage(pending.sessionId, pending.index, trimmed);
      await refreshSessions();
      return;
    }
    let sessionId = activeSessionId.value;
    if (!sessionId) {
      await createQuickConversation();
      sessionId = activeSessionId.value;
    }
    if (!sessionId) return;
    await chatStore.send(trimmed, sessionId, {
      workspaceId: activeSessionWorkspaceId.value ?? undefined,
      quickAsk: !activeSessionWorkspaceId.value,
    });
    await refreshSessions();
    await refreshCheckpoints();
  }

  async function pauseResponse() {
    const messageId = activeAssistantMessageId.value;
    const sessionId = activeSessionId.value;
    if (!messageId) return;
    chatStore.clearSending(sessionId);
    try {
      await chatCancel({ messageId });
    } catch (error) {
      console.error("chat_cancel failed:", error);
      chatStore.settleInterruptedSession(sessionId);
      // No ChatFinished when cancel misses the task — drain the queue here.
      void chatStore.flushStaged(sessionId);
    }
    // Successful cancel emits chat-finished, which flushes the staged queue.
  }

  async function handleRewound(payload: {
    text: string;
    images?: string[];
    attachedFiles?: AttachedFileChip[];
    resend?: boolean;
  }) {
    const sessionId = activeSessionId.value;
    if (sessionId) chatStore.clearSending(sessionId);
    await chatStore.loadHistory(sessionId);
    await refreshCheckpoints();
    if (payload.resend && payload.text) {
      if (activeSessionId.value) chatStore.clearSending(activeSessionId.value);
      await submitMessage(payload.text);
      return;
    }
    if (payload.text) inputRef.value?.setMessage(payload.text);
    if (payload.images?.length || payload.attachedFiles?.length) {
      inputRef.value?.restoreAttachments(payload.images, payload.attachedFiles);
    }
  }

  watch(
    () =>
      messages.value
        .map((message) => `${message.id}:${message.status}:${message.toolActivities?.length ?? 0}`)
        .join("|"),
    () => void refreshCheckpoints(),
  );

  return {
    sessionsLoading,
    checkpoints,
    pendingStagedEdit,
    sessionsWithLiveTokens,
    draftSessionIds,
    quickAskSessions,
    scheduledSessions,
    tasksBySession,
    sessionsByWorkspace,
    hasConversationMessages,
    sending,
    runningSessionStates,
    runningSessionActivities,
    titleGeneratingSessionIds,
    stagedMessages,
    contextNotice,
    activeAssistantMessageId,
    activeAssistantMessage,
    createSessionId,
    sessionsForWorkspace,
    refreshSessions,
    createConversation,
    createQuickConversation,
    refreshCheckpoints,
    selectConversation,
    dismissSubagentSession,
    moveSessionToWorkspace,
    archiveConversation,
    archiveVisualBySessionId,
    renameConversation,
    regenerateConversationTitle,
    branchConversation,
    removeConversation,
    guideStaged,
    startStagedEdit,
    cancelStagedEdit,
    removeStaged,
    submitMessage,
    pauseResponse,
    handleRewound,
  };
}
