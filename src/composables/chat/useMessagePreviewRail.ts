import { ref, type ComputedRef, type Ref } from "vue";
import type { ChatMessage } from "@/types/chat";

export type MessagePreviewUserContent = ReturnType<
  typeof import("@/services/chat/selectionAttachment").parseSelectionAttachment
>;

export type ActiveUserMessageMetrics = {
  isNearBottom: boolean;
  isLastTurnOnScreen: boolean;
};

export function useMessagePreviewRail(options: {
  listRef: Ref<HTMLElement | null>;
  userMessages: ComputedRef<ChatMessage[]>;
  stickToBottom: Ref<boolean>;
  userContent: (message: ChatMessage) => MessagePreviewUserContent;
}) {
  const activeUserMessageId = ref("");

  /** Highlight the user turn that intersects the message list viewport. */
  function updateActiveUserMessage(metrics: ActiveUserMessageMetrics) {
    const element = options.listRef.value;
    const users = options.userMessages.value;
    if (!element || !users.length) {
      activeUserMessageId.value = "";
      return;
    }
    if (options.stickToBottom.value || metrics.isNearBottom || metrics.isLastTurnOnScreen) {
      activeUserMessageId.value = users[users.length - 1]?.id ?? "";
      return;
    }

    // Turn containers keep their document positions even while their headers stick.
    const turns = element.querySelectorAll<HTMLElement>("[data-turn-user-id]");
    if (!turns.length) return;
    const inset = Number.parseFloat(getComputedStyle(element).scrollPaddingTop) || 0;
    const readingLine = element.getBoundingClientRect().top + inset + 16;
    let first = 0;
    let end = turns.length;
    while (first < end) {
      const mid = Math.floor((first + end) / 2);
      if (turns[mid].getBoundingClientRect().top <= readingLine) first = mid + 1;
      else end = mid;
    }
    activeUserMessageId.value = turns[Math.max(0, first - 1)].dataset.turnUserId ?? "";
  }

  function messagePreview(message: ChatMessage, limit = 72) {
    const parsed = options.userContent(message);
    const compact = (parsed.message || parsed.selection || "").replace(/\s+/g, " ").trim();
    if (compact) {
      return compact.length > limit ? `${compact.slice(0, limit)}…` : compact;
    }
    if (parsed.attachedFiles?.length) {
      return parsed.attachedFiles.map((file) => file.name).join(", ");
    }
    if (parsed.images?.length) {
      return parsed.images.length === 1 ? "image" : `${parsed.images.length} images`;
    }
    return "";
  }

  return { activeUserMessageId, messagePreview, updateActiveUserMessage };
}
