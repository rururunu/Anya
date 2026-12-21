<script setup lang="ts">
import { Zap } from "@lucide/vue";
import { storeToRefs } from "pinia";
import { useSettingStore } from "@/stores/setting";
import { tr } from "@/services/i18n";
import { createLogger } from "@/services/logger";
const settingStore = useSettingStore();
const { language } = storeToRefs(settingStore);
const log = createLogger("chat-input");
function toggleFastMode() {
  void settingStore.update({ fastMode: !settingStore.fastMode }).catch((error) => {
    log.warn("update fast mode failed", error);
  });
}
</script>
<template>
  <button
    type="button"
    class="model-badge footer-chip footer-chip-icon-only fast-mode-btn"
    data-tauri-drag-region="false"
    :title="tr(language, settingStore.fastMode ? 'disableFastMode' : 'enableFastMode')"
    :aria-label="tr(language, 'fastModeLabel')"
    :aria-pressed="settingStore.fastMode"
    @mousedown.prevent.stop
    @click.stop="toggleFastMode"
  >
    <Zap
      :size="15"
      class="footer-chip-icon"
      :fill="settingStore.fastMode ? 'currentColor' : 'none'"
      aria-hidden="true"
    />
  </button>
</template>
<style scoped>
.fast-mode-btn[aria-pressed="true"] .footer-chip-icon {
  color: #3b82f6;
  opacity: 1;
}

.fast-mode-btn:focus-visible {
  outline: 2px solid currentColor;
  outline-offset: 1px;
}

.footer-chip-icon {
  opacity: 0.78;
}
.fast-mode-btn:hover .footer-chip-icon {
  opacity: 1;
}
</style>
