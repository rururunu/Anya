import { boundAction, type ShortcutOverrides } from "@/services/settings/workbenchShortcuts";
import { isBrowserShortcut } from "@/services/browserGuards";
import { nextTick, ref, type Ref } from "vue";

import type ChatInputBar from "@/components/chat/ChatInputBar.vue";

export interface UseWorkbenchHotkeysOptions {
  shortcuts: Ref<ShortcutOverrides>;
  settingsOpen: Ref<boolean>;
  initializing: Ref<boolean>;
  navigationOpen: Ref<boolean>;
  inputRef: Ref<InstanceType<typeof ChatInputBar> | null>;
  toggleReviewSidebar: () => void;
  openSettings: () => void;
  createQuickConversation: () => Promise<void>;
}

/**
 * Global keyboard shortcuts for the workbench (search, new chat, toggle
 * panes, settings, focus composer, shortcut help) plus the search palette
 * open flag they share with the titlebar search button.
 */
export function useWorkbenchHotkeys(options: UseWorkbenchHotkeysOptions) {
  const {
    settingsOpen,
    initializing,
    navigationOpen,
    inputRef,
    toggleReviewSidebar,
    openSettings,
    createQuickConversation,
  } = options;

  const searchPaletteOpen = ref(false);
  const shortcutHelpOpen = ref(false);

  function openSearchPalette() {
    shortcutHelpOpen.value = false;
    searchPaletteOpen.value = true;
  }

  function focusComposer() {
    shortcutHelpOpen.value = false;
    void nextTick(() => inputRef.value?.focusInput());
  }

  function handleWorkbenchHotkey(event: KeyboardEvent) {
    if (event.key === "Escape" && shortcutHelpOpen.value) {
      event.preventDefault();
      shortcutHelpOpen.value = false;
      return;
    }

    if (event.isComposing || settingsOpen.value || initializing.value) return;
    // The browser guard cancels WebView defaults during capture, before app shortcuts run.
    if (event.defaultPrevented && !isBrowserShortcut(event)) return;

    const action = boundAction(event, options.shortcuts.value);
    if (!action) return;
    event.preventDefault();
    switch (action) {
      case "search":
      case "searchAlternate":
        searchPaletteOpen.value = !searchPaletteOpen.value;
        break;
      case "find":
        searchPaletteOpen.value = false;
        break;
      case "newChat":
        void createQuickConversation();
        break;
      case "navigation":
        navigationOpen.value = !navigationOpen.value;
        break;
      case "review":
        toggleReviewSidebar();
        break;
      case "settings":
        openSettings();
        break;
      case "focus":
        focusComposer();
        break;
      case "help":
        shortcutHelpOpen.value = !shortcutHelpOpen.value;
        break;
    }
  }

  return {
    searchPaletteOpen,
    shortcutHelpOpen,
    openSearchPalette,
    focusComposer,
    handleWorkbenchHotkey,
  };
}
