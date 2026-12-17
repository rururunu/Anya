/**
 * Per-session compose cache (model / mode / draft / image-gen) + remote sync.
 * Module-level singletons stay process-wide — do not put these in Pinia state.
 */

import type { AttachedFileChip } from "@/services/chat/attachFiles";
import { normalizeChatMode } from "@/types/setting";
import {
  defaultImageGenCompose,
  normalizeImageGenCompose,
  type ImageGenCompose,
} from "@/services/chat/imageGenMode";
import { DEFAULT_CHAT_MODEL, isRetiredDeepseekModel } from "@/constants/chat";
import { useChatModelStore } from "@/stores/chatModel";

/** Per-conversation compose settings. Each conversation remembers its own
 * model / mode / approval choice and input draft; unopened sessions inherit
 * the previous session's values on first open, then stay independent. */
export interface SessionCompose {
  chatModel: string;
  chatModelProvider: string;
  chatMode: "agent" | "image";
  toolApprovalMode: "ask" | "auto" | "alwaysAllow";
  imageGen: ImageGenCompose;
  draft: string;
  /** Workspace binding for draft-only (not-yet-sent) sessions shown in the sidebar. */
  draftWorkspaceId?: string | null;
  draftUpdatedAt?: number;
  /** Unsent image/file chips left in the composer — restored on session switch. */
  draftImages?: string[];
  draftEditSources?: Array<string | null>;
  draftFiles?: AttachedFileChip[];
}

export function defaultCompose(): SessionCompose {
  return {
    chatModel: "",
    chatModelProvider: "",
    chatMode: "agent",
    toolApprovalMode: "ask",
    imageGen: defaultImageGenCompose(),
    draft: "",
    draftImages: [],
    draftEditSources: [],
    draftFiles: [],
  };
}

export function sanitizeCompose(raw: Partial<SessionCompose> | null | undefined): SessionCompose {
  const base = defaultCompose();
  if (!raw || typeof raw !== "object") {
    return base;
  }
  const approval = raw.toolApprovalMode;
  const chatModel = typeof raw.chatModel === "string" ? raw.chatModel : base.chatModel;
  const chatModelProvider =
    typeof raw.chatModelProvider === "string" ? raw.chatModelProvider : base.chatModelProvider;
  const retiredBuiltin =
    isRetiredDeepseekModel(chatModel) &&
    (chatModelProvider === "" || chatModelProvider === "deepseek");
  return {
    chatModel: retiredBuiltin ? DEFAULT_CHAT_MODEL : chatModel,
    chatModelProvider,
    chatMode: normalizeChatMode(raw.chatMode),
    toolApprovalMode:
      approval === "ask" || approval === "auto" || approval === "alwaysAllow"
        ? approval
        : base.toolApprovalMode,
    imageGen: normalizeImageGenCompose(raw.imageGen),
    draft: typeof raw.draft === "string" ? raw.draft : "",
    draftWorkspaceId: raw.draftWorkspaceId ?? null,
    draftUpdatedAt: typeof raw.draftUpdatedAt === "number" ? raw.draftUpdatedAt : undefined,
    draftImages: Array.isArray(raw.draftImages)
      ? raw.draftImages.filter((value): value is string => typeof value === "string")
      : [],
    draftEditSources: Array.isArray(raw.draftEditSources)
      ? raw.draftEditSources.map((value) => (typeof value === "string" ? value : null))
      : [],
    draftFiles: Array.isArray(raw.draftFiles)
      ? raw.draftFiles.filter(
          (value): value is AttachedFileChip =>
            Boolean(value) && typeof value === "object" && typeof value.path === "string",
        )
      : [],
  };
}

const COMPOSE_STORAGE_KEY = "aaa.sessionCompose.v1";

interface ComposeCache {
  entries: Record<string, SessionCompose>;
  last: string;
}

let composeCacheLoaded = false;
export const composeCache: ComposeCache = { entries: {}, last: "" };

export function loadComposeCache(): void {
  if (composeCacheLoaded) {
    return;
  }
  composeCacheLoaded = true;
  try {
    const raw = localStorage.getItem(COMPOSE_STORAGE_KEY);
    if (!raw) {
      return;
    }
    const parsed = JSON.parse(raw) as Partial<ComposeCache>;
    if (parsed && typeof parsed === "object") {
      const entries: Record<string, SessionCompose> = {};
      let retiredModel = false;
      for (const [id, value] of Object.entries(parsed.entries ?? {})) {
        const raw = value as Partial<SessionCompose>;
        const sanitized = sanitizeCompose(raw);
        if (sanitized.chatModel !== raw.chatModel) retiredModel = true;
        entries[id] = sanitized;
      }
      composeCache.entries = entries;
      composeCache.last = typeof parsed.last === "string" ? parsed.last : "";
      if (retiredModel) persistComposeCache();
    }
  } catch {
    // Corrupted cache — start fresh.
  }
}

export function persistComposeCache(): void {
  try {
    localStorage.setItem(COMPOSE_STORAGE_KEY, JSON.stringify(composeCache));
  } catch {
    // Storage unavailable — keep in-memory state only.
  }
}

/** Draft typing hits setComposeDraft often — coalesce localStorage writes. */
let persistComposeCacheTimer: ReturnType<typeof setTimeout> | null = null;
export function schedulePersistComposeCache(delayMs = 1000): void {
  if (persistComposeCacheTimer) {
    clearTimeout(persistComposeCacheTimer);
  }
  persistComposeCacheTimer = setTimeout(() => {
    persistComposeCacheTimer = null;
    persistComposeCache();
  }, delayMs);
}

export function flushPersistComposeCache(): void {
  if (persistComposeCacheTimer) {
    clearTimeout(persistComposeCacheTimer);
    persistComposeCacheTimer = null;
  }
  persistComposeCache();
}

/** Coalesce draft-only sidebar preview refreshes while typing a new chat. */
let draftListBumpTimer: ReturnType<typeof setTimeout> | null = null;
export function scheduleDraftListBump(bump: () => void): void {
  if (draftListBumpTimer) return;
  draftListBumpTimer = setTimeout(() => {
    draftListBumpTimer = null;
    bump();
  }, 1000);
}

export async function syncComposeToRemote(
  sessionId: string,
  compose: SessionCompose,
): Promise<void> {
  try {
    const { remoteSyncSessionCompose } = await import("@/commands/remote");
    const chatModelStore = useChatModelStore();
    const match = chatModelStore.models.find(
      (model) =>
        model.id === compose.chatModel &&
        (!compose.chatModelProvider || model.provider === compose.chatModelProvider),
    );
    await remoteSyncSessionCompose(sessionId, {
      chatMode: compose.chatMode,
      toolApprovalMode: compose.toolApprovalMode,
      chatModel: compose.chatModel,
      chatModelProvider: compose.chatModelProvider,
      chatModelLabel: match?.displayName ?? match?.id ?? null,
    });
  } catch {
    // Gateway may be stopped — compose still lives in Pinia.
  }
}
