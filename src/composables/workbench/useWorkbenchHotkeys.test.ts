// @vitest-environment happy-dom
import { ref } from "vue";
import { expect, it, vi } from "vitest";
import { installBrowserGuards } from "@/services/browserGuards";
import { useWorkbenchHotkeys } from "./useWorkbenchHotkeys";

it("dispatches configured workbench shortcuts with the WebView browser guards installed", () => {
  const shortcuts = ref<Record<string, string>>({});
  const { handleWorkbenchHotkey, searchPaletteOpen } = useWorkbenchHotkeys({
    shortcuts,
    settingsOpen: ref(false),
    initializing: ref(false),
    navigationOpen: ref(true),
    inputRef: ref(null),
    toggleReviewSidebar: vi.fn(),
    openSettings: vi.fn(),
    createQuickConversation: vi.fn(),
  });
  const input = document.body.appendChild(document.createElement("textarea"));
  installBrowserGuards(window);
  window.addEventListener("keydown", handleWorkbenchHotkey);
  function press(key: string) {
    const event = new KeyboardEvent("keydown", {
      key,
      ctrlKey: true,
      bubbles: true,
      cancelable: true,
    });
    input.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(true);
  }
  try {
    press("k");
    expect(searchPaletteOpen.value).toBe(true);
    shortcuts.value = { search: "Ctrl+J" };
    press("k");
    expect(searchPaletteOpen.value).toBe(true);
    press("j");
    expect(searchPaletteOpen.value).toBe(false);
    shortcuts.value = { search: "" };
    press("j");
    expect(searchPaletteOpen.value).toBe(false);
  } finally {
    window.removeEventListener("keydown", handleWorkbenchHotkey);
    input.remove();
  }
});
