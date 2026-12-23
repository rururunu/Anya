import { computed, onScopeDispose, ref, watch } from "vue";
import {
  codeChangesFromUnifiedDiff,
  extractCodeChanges,
  lastRoundMessages,
  type CodeChangeEntry,
} from "@/services/chat/codeChanges";
import { workingTreeDiff } from "@/services/ipc/commands";
import type { ChatMessage } from "@/types/chat";

export type DiffScope = "round" | "uncommitted" | "session";

const STORAGE_KEY = "anya.diffScope";

/** Statuses that mean the round has stopped touching files. */
const TERMINAL_STATUSES = new Set<ChatMessage["status"]>(["done", "error", "cancelled"]);
/** Collapses a burst of rounds settling at the same time into one refresh. */
const REFRESH_DEBOUNCE_MS = 400;

function readStoredScope(): DiffScope {
  const stored = localStorage.getItem(STORAGE_KEY);
  if (stored === "round" || stored === "uncommitted" || stored === "session") return stored;
  return "round";
}

/** Agent-edit vs git working-tree source for the review diff pane. */
export function useDiffScope(
  messages: () => ChatMessage[],
  workspaceRoot: () => string | undefined = () => undefined,
) {
  const scope = ref<DiffScope>(readStoredScope());
  const uncommitted = ref<CodeChangeEntry[]>([]);
  const loading = ref(false);
  const showUntracked = ref(false);
  const untrackedIds = ref(new Set<string>());
  const sessionPaths = computed(() => {
    const root = (workspaceRoot() ?? "").replace(/\\/g, "/").replace(/\/+$/, "");
    return [
      ...new Set(
        extractCodeChanges(messages()).map((change) => {
          const path = change.path.replace(/\\/g, "/").replace(/^\.\//, "");
          const prefix = root + "/";
          const inside = /^[a-z]:/i.test(root)
            ? path.toLowerCase().startsWith(prefix.toLowerCase())
            : path.startsWith(prefix);
          return root && inside ? path.slice(prefix.length) : path;
        }),
      ),
    ];
  });
  function toggleUntracked() {
    showUntracked.value = !showUntracked.value;
    if (!showUntracked.value) uncommitted.value = [];
    void refreshUncommitted();
  }
  watch([workspaceRoot, () => messages()[0]?.sessionId], () => {
    showUntracked.value = false;
    uncommitted.value = [];
    if (scope.value === "uncommitted") void refreshUncommitted();
  });

  function setScope(next: DiffScope) {
    if (scope.value === next) return;
    scope.value = next;
    localStorage.setItem(STORAGE_KEY, next);
  }

  let revision = 0;
  async function refreshUncommitted() {
    const request = ++revision;
    loading.value = true;
    try {
      const [tracked, untracked] = await workingTreeDiff(
        showUntracked.value ? undefined : sessionPaths.value,
      );
      if (request !== revision) return;
      const regular = codeChangesFromUnifiedDiff(tracked);
      const extra = codeChangesFromUnifiedDiff(untracked).map((entry) => ({
        ...entry,
        id: "untracked:" + entry.id,
      }));
      untrackedIds.value = new Set(extra.map((entry) => entry.id));
      uncommitted.value = [...regular, ...extra];
    } catch {
      if (request === revision) uncommitted.value = [];
    } finally {
      if (request === revision) loading.value = false;
    }
  }

  let refreshTimer: ReturnType<typeof setTimeout> | undefined;

  function scheduleRefresh() {
    if (refreshTimer) clearTimeout(refreshTimer);
    refreshTimer = setTimeout(() => {
      refreshTimer = undefined;
      void refreshUncommitted();
    }, REFRESH_DEBOUNCE_MS);
  }

  // Git excludes may change externally without a chat activity.
  function onFocus() {
    if (scope.value === "uncommitted") scheduleRefresh();
  }
  window.addEventListener("focus", onFocus);
  onScopeDispose(() => {
    revision++;
    window.removeEventListener("focus", onFocus);
    if (refreshTimer) clearTimeout(refreshTimer);
  });

  watch(
    scope,
    (value) => {
      if (refreshTimer) clearTimeout(refreshTimer);
      showUntracked.value = false;
      if (value === "uncommitted") void refreshUncommitted();
      else {
        revision++;
        loading.value = false;
        uncommitted.value = [];
      }
    },
    { immediate: true },
  );

  watch(
    () => {
      const list = messages();
      const last = list[list.length - 1];
      return `${list.length}:${last?.id ?? ""}:${last?.status ?? ""}`;
    },
    () => {
      if (scope.value !== "uncommitted") return;
      const list = messages();
      const last = list[list.length - 1];
      // A streaming round rewrites files continuously, so re-running the whole
      // working-tree diff on every status tick is wasted work. Wait for the
      // round to settle, then collapse a burst of settles into one refresh.
      if (last && !TERMINAL_STATUSES.has(last.status)) return;
      scheduleRefresh();
    },
  );

  const changes = computed(() => {
    if (scope.value === "uncommitted") return uncommitted.value;
    const list = messages();
    const source = scope.value === "round" ? lastRoundMessages(list) : list;
    const entries = extractCodeChanges(source);
    return [...entries].reverse();
  });

  return { scope, setScope, changes, loading, showUntracked, toggleUntracked, untrackedIds };
}
