import { shallowRef, watch, type Ref } from "vue";
import { useEventListener } from "@vueuse/core";
import type { MessageReply } from "@/services/chat/selectionAttachment";

export function useMessageSelection(
  list: Ref<HTMLElement | null>,
  sessionId: () => string | undefined,
  onReply: (reply: MessageReply) => void,
) {
  const selectionAction = shallowRef<{ reply: MessageReply; x: number; y: number } | null>(null);
  let selecting = false;

  function dismiss() {
    selectionAction.value = null;
  }

  function update() {
    dismiss();
    const selection = document.getSelection();
    if (selecting || !selection || selection.isCollapsed || selection.rangeCount !== 1) return;
    const range = selection.getRangeAt(0);
    if (!list.value?.contains(range.commonAncestorContainer)) return;
    const element = (node: Node) => (node instanceof Element ? node : node.parentElement);
    const start = element(range.startContainer);
    const end = element(range.endContainer);
    const selector = ".message-item[data-message-id]";
    const row = start?.closest<HTMLElement>(selector);
    const id = row?.dataset.messageId;
    if (!id || row !== end?.closest(selector)) return;
    const excluded =
      'button, input, textarea, [contenteditable="true"], .message-actions, .code-block-toolbar';
    if (start?.closest(excluded) || end?.closest(excluded)) return;
    const text = selection.toString().trim();
    if (!text) return;
    const bounds = range.getBoundingClientRect();
    const first = range.getClientRects()[0] ?? bounds;
    const top = Math.max(8, list.value.getBoundingClientRect().top);
    const y =
      first.top >= top + 40 ? first.top - 38 : Math.min(bounds.bottom + 6, window.innerHeight - 40);
    selectionAction.value = { reply: { id, text }, x: first.left + first.width / 2, y };
  }

  function addSelection() {
    const action = selectionAction.value;
    if (!action) return;
    dismiss();
    document.getSelection()?.removeAllRanges();
    onReply(action.reply);
  }

  useEventListener(
    list,
    "pointerdown",
    () => {
      selecting = true;
      dismiss();
    },
    { capture: true },
  );
  useEventListener(
    document,
    "pointerup",
    () => {
      if (!selecting) return;
      selecting = false;
      update();
    },
    { capture: true },
  );
  useEventListener(document, "pointercancel", () => {
    selecting = false;
    dismiss();
  });
  useEventListener(document, "selectionchange", update);
  useEventListener(document, "keydown", (event) => {
    if (event.key === "Escape") dismiss();
  });
  useEventListener(list, "scroll", dismiss, { capture: true });
  useEventListener(window, "resize", dismiss);
  watch(sessionId, dismiss);
  return { selectionAction, addSelection };
}
