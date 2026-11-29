// @vitest-environment happy-dom
import { createPinia, setActivePinia } from "pinia";
import { computed, ref } from "vue";
import { expect, it, vi } from "vitest";
import * as workspace from "@/commands/workspace";
import * as ipc from "@/services/ipc";
import { useChatStore } from "@/stores/chat";
import { useSubagentSessionStore } from "@/stores/subagentSessions";
import type { ChatMessage, ToolActivity } from "@/types/chat";
import { useWorkbenchLabels } from "./useWorkbenchLabels";
import { useWorkbenchSessions } from "./useWorkbenchSessions";

function tool(toolName: string, kind: string): ToolActivity {
  return { id: toolName, toolName, kind, status: "running", title: toolName, success: true };
}

function reply(sessionId: string, toolActivities: ToolActivity[]): ChatMessage {
  return {
    sessionId,
    id: sessionId,
    role: "assistant",
    content: "",
    status: "streaming",
    timestamp: 1,
    toolActivities,
  };
}

it("tracks simultaneous conversation and child activities independently until each finishes", () => {
  const {
    store,
    sessions: { runningSessionStates, runningSessionActivities },
  } = setup();
  const childTool = {
    ...tool("read_file", "read"),
    parentActivityId: "run_subagent",
    subagentId: "child",
  };
  store.setSessionMessages("selected", [reply("selected", [tool("apply_patch", "edit")])]);
  const parentTurn = reply("background", [
    tool("run_subagent", "other"),
    childTool,
    tool("run_shell", "shell"),
  ]);
  store.setSessionMessages("background", [parentTurn]);
  useSubagentSessionStore().upsert({
    sessionId: "child",
    parentSessionId: "background",
    entryId: "run_subagent:0",
    preview: "Child",
  });
  expect(Object.fromEntries(runningSessionActivities.value)).toEqual({
    selected: "editing",
    background: "executing",
    child: "reading",
  });
  store.setSessionMessages("selected", [{ ...reply("selected", []), status: "done" }]);
  store.setSessionMessages("background", [
    { ...parentTurn, status: "cancelled" },
    { ...reply("background", [tool("ask_user", "other")]), id: "next-turn" },
  ]);
  expect(Object.fromEntries(runningSessionStates.value)).toEqual({ background: "waiting" });
  expect(runningSessionActivities.value.size).toBe(0);
});

function setup() {
  setActivePinia(createPinia());
  const store = useChatStore();
  const activeSessionWorkspaceId = ref(null);
  const workspaces = ref([]);
  const { labels, navigationLabels } = useWorkbenchLabels({
    language: ref("en-US"),
    activeSessionId: ref("selected"),
    activeSessionWorkspaceId,
    workspaces,
  });
  const sessions = useWorkbenchSessions({
    activeSessionId: ref("selected"),
    activeSessionWorkspaceId,
    workspaces,
    labels,
    navigationLabels,
    messages: computed(() => []),
    confirmDialogRef: ref(null),
    renameSessionDialogRef: ref(null),
    inputRef: ref(null),
    reviewOpen: ref(false),
    removePendingInteraction: () => false,
    clearSessionUnread: vi.fn(),
  });
  return { store, sessions };
}

it("lists tasks only in their own group, including tasks bound to a workspace", async () => {
  const { store, sessions } = setup();
  const summaries = [
    "project",
    "quick",
    "session-task-1",
    "session-task-2",
    "session-task-restored",
  ].map((sessionId, i) => ({
    sessionId,
    workspaceId: [0, 2, 4].includes(i) ? "ws" : undefined,
    preview: sessionId,
    updatedAt: 0,
    messageCount: 0,
    turnCount: 0,
    estimatedTokens: 0,
  }));
  vi.spyOn(ipc, "listChatSessions").mockResolvedValue({ sessions: summaries });
  vi.spyOn(ipc, "listScheduledTasks").mockResolvedValue(
    summaries.slice(2, 4).map((s) => ({
      id: s.sessionId,
      sessionId: s.sessionId,
      title: s.preview,
      instruction: "check",
      enabled: true,
      nextRunMs: 1,
      lastStatus: "idle",
      lastResult: "",
      spec: { type: "interval", everyMinutes: 1 },
    })),
  );
  try {
    await sessions.refreshSessions();
    vi.spyOn(workspace, "trySwitchWorkspace").mockResolvedValue(true);
    vi.spyOn(ipc, "listCheckpoints").mockResolvedValue([]);
    vi.spyOn(store, "loadHistory").mockResolvedValue(undefined);
    const send = vi.spyOn(store, "send").mockResolvedValue(undefined);
    await sessions.selectConversation("session-task-1");
    // The chat survives even if the active schedule disappears before the send refresh.
    vi.mocked(ipc.listScheduledTasks).mockResolvedValue([]);
    await sessions.submitMessage("hi");
    expect(send).toHaveBeenCalledWith("hi", "session-task-1", {
      workspaceId: "ws",
      quickAsk: false,
    });
    expect(sessions.scheduledSessions.value.map((s) => s.sessionId)).toEqual([
      "session-task-1",
      "session-task-2",
      "session-task-restored",
    ]);
    expect(sessions.quickAskSessions.value.map((s) => s.sessionId)).toEqual(["quick"]);
    expect(sessions.sessionsForWorkspace("ws").map((s) => s.sessionId)).toEqual(["project"]);
  } finally {
    vi.restoreAllMocks();
  }
});
