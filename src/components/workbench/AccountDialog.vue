<script setup lang="ts">
import { computed } from "vue";
import { X } from "@lucide/vue";
import {
  DialogClose,
  DialogContent,
  DialogOverlay,
  DialogPortal,
  DialogRoot,
  DialogTitle,
} from "reka-ui";
import AccountShortcutsPage from "./account/AccountShortcutsPage.vue";
import AccountKeysPage from "@/components/workbench/account/AccountKeysPage.vue";
import AccountProfilePage from "@/components/workbench/account/AccountProfilePage.vue";
import AccountUsagePage from "@/components/workbench/account/AccountUsagePage.vue";
import { tr } from "@/services/i18n";
import { useSettingStore } from "@/stores/setting";

export type AccountCategory = "profile" | "usage" | "provider" | "shortcuts";

const open = defineModel<boolean>("open", { default: false });
const category = defineModel<AccountCategory>("category", { default: "profile" });

const settingStore = useSettingStore();
function keepNestedLayer(event: Event) {
  const original = (event as CustomEvent<{ originalEvent?: Event }>).detail?.originalEvent;
  const target = original?.target ?? event.target;
  if (!(target instanceof Element)) return;
  const nested = target.closest(
    "[data-slot='select-content'], .confirm-dialog, .confirm-overlay, .key-transfer-layer",
  );
  if (nested) event.preventDefault();
}

const title = computed(() => {
  const language = settingStore.language;
  if (category.value === "shortcuts") return tr(language, "shell.profile.shortcuts");
  if (category.value === "usage") return tr(language, "shell.profile.menuUsage");
  if (category.value === "provider") return tr(language, "shell.profile.menuKeys");
  return tr(language, "shell.profile.menuProfile");
});
</script>

<template>
  <DialogRoot :open="open" @update:open="open = $event">
    <DialogPortal>
      <DialogOverlay class="account-dialog-overlay" />
      <DialogContent
        class="account-dialog"
        :aria-describedby="undefined"
        @pointer-down-outside="keepNestedLayer"
        @interact-outside="keepNestedLayer"
        @focus-outside="keepNestedLayer"
      >
        <DialogTitle class="account-dialog-title">{{ title }}</DialogTitle>
        <div class="account-dialog-main">
          <header class="account-dialog-toolbar">
            <DialogClose
              class="account-dialog-close"
              :aria-label="tr(settingStore.language, 'settings.close')"
            >
              <X :size="18" />
            </DialogClose>
          </header>
          <div class="account-dialog-scroll peek-scrollbar">
            <AccountProfilePage v-if="category === 'profile'" />
            <AccountUsagePage v-else-if="category === 'usage'" />
            <AccountShortcutsPage v-else-if="category === 'shortcuts'" />
            <AccountKeysPage v-else />
          </div>
        </div>
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>

<style>
.account-dialog-overlay,
.account-dialog {
  position: fixed;
}
.account-dialog-overlay {
  inset: 0;
  z-index: 72;
  background: rgb(15 16 20 / 32%);
}
.account-dialog {
  z-index: 73;
  inset: 50% auto auto 50%;
  transform: translate(-50%, -50%);
  box-sizing: border-box;
  display: flex;
  flex-direction: column;
  width: min(920px, calc(100vw - 40px));
  height: min(680px, calc(100dvh - 40px));
  overflow: hidden;
  border: 1px solid var(--peek-border);
  border-radius: 20px;
  background: var(--peek-list-bg, var(--peek-surface));
  box-shadow: 0 24px 70px rgb(0 0 0 / 22%);
  color: var(--peek-text);
  outline: none;
}
.account-dialog-title {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0 0 0 0);
}
.account-dialog-main {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
}
.account-dialog-toolbar {
  display: flex;
  flex: none;
  align-items: center;
  justify-content: flex-end;
  height: 52px;
  padding: 0 10px;
}
.account-dialog-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  overscroll-behavior: contain;
  padding: 0 28px 28px;
}
.account-dialog-close {
  display: grid;
  place-items: center;
  width: 32px;
  height: 32px;
  border: 0;
  border-radius: 8px;
  background: transparent;
  color: var(--peek-muted);
  cursor: pointer;
}
.account-dialog-close:hover {
  background: var(--peek-row-hover);
  color: var(--peek-text);
}
</style>
