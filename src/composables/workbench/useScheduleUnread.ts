import { computed, onScopeDispose, shallowRef, watch } from "vue";
import { useIntervalFn } from "@vueuse/core";
import { invoke } from "@tauri-apps/api/core";
import type { ChatMessage } from "@/types/chat";

interface ScheduleUnread {
  sessionId: string;
  messageId: string;
  count: number;
  through: number;
}

export function useScheduleUnread(viewedSession: () => string, messages: () => ChatMessage[]) {
  const rows = shallowRef(new Map<string, ScheduleUnread>());
  let revision = 0;
  async function refresh() {
    const request = ++revision;
    try {
      const result = await invoke<ScheduleUnread[]>("list_unread_schedules");
      if (request === revision) rows.value = new Map(result.map((row) => [row.sessionId, row]));
    } catch (error) {
      console.warn("list_unread_schedules failed", error);
    }
  }
  const visibleReceipt = computed(() => {
    const row = rows.value.get(viewedSession());
    if (!row) return undefined;
    if (
      messages().some(
        (m) => m.id === row.messageId && (m.status === "done" || m.status === "error"),
      )
    )
      return row;
    return undefined;
  });
  watch(
    visibleReceipt,
    async (row) => {
      if (!row) return;
      try {
        await invoke("mark_schedule_read", { sessionId: row.sessionId, through: row.through });
        // A newer delivery might already be present. Reconcile with the database.
        await refresh();
      } catch (error) {
        console.warn("mark_schedule_read failed", error);
      }
    },
    { flush: "post" },
  );
  // Also reconcile messages committed while this webview was closed or before its listeners attached.
  useIntervalFn(refresh, 15000, { immediateCallback: true });
  onScopeDispose(() => {
    revision++;
  });
  return { rows, refresh };
}
