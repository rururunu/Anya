import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { useChatStore } from "./chat";
import { useChatSessionsStore } from "./chatSessions";

import { chat } from "@/services/ipc";

vi.mock("@/services/ipc", () => ({ chat: vi.fn() }));

describe("interrupted chat recovery", () => {
  const sessionId = "session-123";
  const reply = {
    id: "reply",
    role: "assistant",
    content: "partial",
    sessionId,
    timestamp: 2,
    status: "cancelled",
  } as const;
  beforeEach(() => {
    vi.clearAllMocks();
    setActivePinia(createPinia());
    useChatStore().setSessionMessages(sessionId, [
      { id: "user", role: "user", content: "original", sessionId, timestamp: 1, status: "done" },
      reply,
    ]);
  });

  it("continues in the original workspace without switching the overlay", async () => {
    const store = useChatStore();
    useChatSessionsStore().setSummaries([
      {
        sessionId,
        workspaceId: "original-folder",
        preview: "",
        messageCount: 2,
        turnCount: 1,
        estimatedTokens: 10,
        updatedAt: 2,
      },
    ]);
    const send = vi.spyOn(store, "send");
    expect(await store.resumeTask(sessionId, reply.id)).toBe(true);
    expect(send).not.toHaveBeenCalled();
    expect(chat).toHaveBeenCalledWith(
      expect.objectContaining({
        sessionId,
        workspaceId: "original-folder",
        resumeMessageId: reply.id,
      }),
    );
    expect(vi.mocked(chat).mock.calls[0][0]).not.toHaveProperty("message");
    expect(store.sessions[sessionId]).toHaveLength(2);
    store.applyChatStarted({
      sessionId,
      userMessage: null,
      assistantMessage: { ...reply, status: "pending" },
    });
    expect(store.sessions[sessionId][1].status).toBe("pending");
    store.applyStreamDeltas([{ sessionId, messageId: reply.id, contentDelta: "\n\ncontinued" }]);
    expect(store.sessions[sessionId][1].content).toBe("partial\n\ncontinued");
    store.finishMessage(sessionId, reply.id, "partial\n\ncontinued");
    expect(store.sessions[sessionId].map((m) => m.id)).toEqual(["user", "reply"]);
    expect(store.sessions[sessionId][1].status).toBe("done");
  });

  it("does not queue stale recovery after new work or during a live turn", async () => {
    const store = useChatStore();
    const send = vi.spyOn(store, "send").mockResolvedValue(true);
    expect(await store.resumeTask(sessionId, "older")).toBe(false);
    store.sending[sessionId] = true;
    expect(await store.resumeTask(sessionId, reply.id)).toBe(false);
    store.sending[sessionId] = false;
    store.setSessionMessages(sessionId, [{ ...reply, status: "done" }]);
    expect(await store.resumeTask(sessionId, reply.id)).toBe(false);
    expect(send).not.toHaveBeenCalled();
    expect(chat).not.toHaveBeenCalled();
  });
});
