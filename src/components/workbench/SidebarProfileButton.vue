<script setup lang="ts">
import { computed, ref } from "vue";
import {
  BarChart3,
  FileText,
  FolderOpen,
  Keyboard,
  KeyRound,
  Settings,
  UserRound,
} from "@lucide/vue";
import { PopoverContent, PopoverPortal, PopoverRoot, PopoverTrigger } from "reka-ui";
import UserAvatar from "@/components/chat/UserAvatar.vue";
import { useLocalProfile } from "@/services/settings/localProfile";
import { useSettingStore } from "@/stores/setting";
import type { AccountCategory } from "./AccountDialog.vue";
import { invoke } from "@tauri-apps/api/core";
import { message } from "@tauri-apps/plugin-dialog";
import { tr } from "@/services/i18n";

const emit = defineEmits<{
  open: [];
  select: [category: AccountCategory];
}>();
const props = defineProps<{ settingsLabel: string }>();
const profile = useLocalProfile();
const settingStore = useSettingStore();
const menuOpen = ref(false);
const nickname = computed(
  () => profile.value.displayName.trim() || tr(settingStore.language, "shell.profile.localUser"),
);
const menuItems = computed(() => {
  const language = settingStore.language;
  return [
    { id: "profile" as const, label: tr(language, "shell.profile.menuProfile"), icon: UserRound },
    { id: "usage" as const, label: tr(language, "shell.profile.menuUsage"), icon: BarChart3 },
    { id: "provider" as const, label: tr(language, "shell.profile.menuKeys"), icon: KeyRound },
    { id: "shortcuts" as const, label: tr(language, "shell.profile.shortcuts"), icon: Keyboard },
    { id: "directory" as const, label: tr(language, "shell.profile.directory"), icon: FolderOpen },
    { id: "logs" as const, label: tr(language, "shell.profile.logs"), icon: FileText },
  ];
});

async function choose(category: AccountCategory | "directory" | "logs") {
  menuOpen.value = false;
  if (category === "directory" || category === "logs") {
    try {
      await invoke(category === "logs" ? "open_runtime_log" : "open_anya_user_dir");
    } catch (error) {
      await message(String(error), {
        title: tr(settingStore.language, `shell.profile.${category}`),
        kind: "error",
      });
    }
    return;
  }
  emit("select", category);
}
</script>

<template>
  <div class="sidebar-profile-row">
    <PopoverRoot v-model:open="menuOpen">
      <PopoverTrigger as-child>
        <button
          class="sidebar-profile-button"
          type="button"
          :aria-label="nickname"
          aria-haspopup="menu"
          :aria-expanded="menuOpen"
        >
          <UserAvatar class="sidebar-profile-avatar" />
          <span class="sidebar-profile-name">{{ nickname }}</span>
        </button>
      </PopoverTrigger>
      <PopoverPortal>
        <PopoverContent
          class="sidebar-profile-menu"
          side="top"
          align="start"
          :side-offset="8"
          :collision-padding="12"
        >
          <button
            v-for="item in menuItems"
            :key="item.id"
            type="button"
            class="sidebar-profile-menu-item"
            role="menuitem"
            @click="choose(item.id)"
          >
            <component :is="item.icon" :size="16" :stroke-width="1.75" aria-hidden="true" />
            <span>{{ item.label }}</span>
          </button>
        </PopoverContent>
      </PopoverPortal>
    </PopoverRoot>
    <span class="sidebar-profile-spacer" />
    <slot name="actions" />
    <button
      class="sidebar-settings-button"
      type="button"
      :title="props.settingsLabel"
      :aria-label="props.settingsLabel"
      @click="emit('open')"
    >
      <Settings :size="17" :stroke-width="1.75" aria-hidden="true" />
    </button>
  </div>
</template>

<style scoped>
.sidebar-profile-button {
  display: flex;
  align-items: center;
  gap: 10px;
  flex: 0 1 auto;
  max-width: 100%;
  min-width: 52px;
  overflow: hidden;
  padding: 6px;
  border-radius: 10px;
  color: var(--peek-text);
  text-align: left;
  cursor: pointer;
}
.sidebar-profile-row {
  display: flex;
  flex: none;
  align-items: center;
  gap: 4px;
  margin-top: 12px;
  padding-inline: 4px;
}
.sidebar-profile-spacer {
  flex: 1;
  min-width: 8px;
}
.sidebar-settings-button {
  display: inline-grid;
  flex: none;
  place-items: center;
  width: var(--peek-control-icon);
  height: var(--peek-control-icon);
  border-radius: var(--peek-radius-sm);
  color: var(--peek-muted);
  cursor: pointer;
}
.sidebar-profile-button:hover,
.sidebar-settings-button:hover,
.sidebar-profile-button[data-state="open"] {
  background: var(--peek-row-hover);
}
.sidebar-profile-button:focus-visible,
.sidebar-settings-button:focus-visible {
  outline: 2px solid var(--peek-accent);
  outline-offset: 2px;
}
.sidebar-profile-avatar {
  flex: none;
  width: 30px;
  height: 30px;
}
.sidebar-profile-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 13px;
  font-weight: 500;
}
</style>

<style>
.sidebar-profile-menu {
  z-index: 90;
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 196px;
  padding: 6px;
  border: 1px solid var(--peek-border);
  border-radius: 16px;
  background: var(--peek-dialog-bg, var(--peek-surface));
  box-shadow: var(--peek-elev-md);
  outline: none;
}
.sidebar-profile-menu-item {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  min-height: 40px;
  padding: 0 10px;
  border: 0;
  border-radius: 10px;
  background: transparent;
  color: var(--peek-text);
  font: inherit;
  font-size: 14px;
  text-align: left;
  cursor: pointer;
}
.sidebar-profile-menu-item:hover,
.sidebar-profile-menu-item:focus-visible {
  background: var(--peek-row-hover);
  outline: none;
}
.sidebar-profile-menu-item svg {
  flex: none;
  color: var(--peek-muted);
}
</style>
