<template>
  <button v-if="visible" type="button" class="sidebar-update-button" @click="emit('open')">
    {{ tr(settingStore.language, "updater.confirmAction") }}
  </button>
</template>

<script setup lang="ts">
import { computed } from "vue";
import { tr } from "@/services/i18n";
import { useSettingStore } from "@/stores/setting";
import { useUpdaterStore } from "@/stores/updater";

const emit = defineEmits<{ open: [] }>();
const settingStore = useSettingStore();
const updaterStore = useUpdaterStore();
const visible = computed(() => updaterStore.updateAvailable || import.meta.env.DEV);
</script>

<style scoped>
.sidebar-update-button {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  height: 28px;
  padding: 0 10px;
  border: 0;
  border-radius: 999px;
  background: var(--peek-accent);
  color: var(--peek-primary-foreground, #fff);
  font: inherit;
  font-size: 12px;
  font-weight: 650;
  line-height: 1;
  cursor: pointer;
}
.sidebar-update-button:hover {
  background: color-mix(in srgb, var(--peek-accent) 86%, #000);
}
.sidebar-update-button:focus-visible {
  outline: 2px solid var(--peek-accent);
  outline-offset: 2px;
}
</style>
