// @vitest-environment happy-dom
import { effectScope, ref } from "vue";
import { flushPromises } from "@vue/test-utils";
import { expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { useScheduleUnread } from "./useScheduleUnread";
import type { ChatMessage } from "@/types/chat";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

it("keeps background replies unread until the viewed chat contains the finished message", async () => {
  const scope = effectScope();
  const viewed = ref("");
  const messages = ref<ChatMessage[]>([]);
  const sessionId = "session-task-a";
  const receipt = { sessionId, count: 2, messageId: "reply", through: 40 };
  let read = false;
  vi.mocked(invoke).mockImplementation(async (cmd) => {
    if (cmd === "mark_schedule_read") read = true;
    return read ? [] : [receipt];
  });
  try {
    const inbox = scope.run(() =>
      useScheduleUnread(
        () => viewed.value,
        () => messages.value,
      ),
    )!;
    await inbox.refresh();
    expect(inbox.rows.value.get(sessionId)?.count).toBe(2);
    viewed.value = sessionId;
    await flushPromises();
    expect(read).toBe(false);
    viewed.value = "";
    messages.value = [
      { id: "reply", role: "assistant", sessionId, status: "done", content: "好了", timestamp: 40 },
    ];
    await flushPromises();
    expect(read).toBe(false);
    viewed.value = sessionId;
    await flushPromises();
    expect(invoke).toHaveBeenCalledWith("mark_schedule_read", { sessionId, through: 40 });
    expect(inbox.rows.value.size).toBe(0);
  } finally {
    scope.stop();
  }
});
