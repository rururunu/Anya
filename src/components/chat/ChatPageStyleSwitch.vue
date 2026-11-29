<script setup lang="ts">
/** 在工作、聊天、流三种对话页之间切换。 */
import { tr } from "@/services/i18n";
import { computed } from "vue";
import { useSettingStore } from "@/stores/setting";
import type { ChatPageStyle } from "@/types/setting";

const settingStore = useSettingStore();
const props = defineProps<{ overlay?: boolean }>();
const settingKey = computed(() => (props.overlay ? "overlayPageStyle" : "chatPageStyle"));
const selected = computed(() => settingStore[settingKey.value]);

const options: Array<{
  id: ChatPageStyle;
  label: "chatPageWork" | "chatPageChat" | "chatPageStream";
}> = [
  { id: "work", label: "chatPageWork" },
  { id: "chat", label: "chatPageChat" },
  { id: "stream", label: "chatPageStream" },
];

function select(style: ChatPageStyle) {
  if (selected.value === style) return;
  void settingStore.update({ [settingKey.value]: style });
}
</script>

<template>
  <div
    class="page-style-switch"
    :style="{ '--selected-index': options.findIndex((option) => option.id === selected) }"
    role="tablist"
    :aria-label="tr(settingStore.language, 'chatPageStyleLabel')"
  >
    <button
      v-for="option in options"
      :key="option.id"
      type="button"
      role="tab"
      class="page-style-option"
      :class="{ active: selected === option.id }"
      :aria-selected="selected === option.id"
      @click="select(option.id)"
    >
      {{ tr(settingStore.language, option.label) }}
    </button>
  </div>
</template>

<style scoped>
.page-style-switch {
  position: relative;
  display: inline-grid;
  grid-template-columns: repeat(3, 1fr);
  flex: none;
  align-items: center;
  padding: 2px;
  border-radius: 999px;
  background: color-mix(in srgb, var(--peek-text) 6%, transparent);
}

.page-style-switch::before {
  content: "";
  position: absolute;
  inset: 2px auto 2px 2px;
  width: calc((100% - 4px) / 3);
  border-radius: inherit;
  background: var(--peek-surface, #fff);
  box-shadow: 0 1px 2px rgb(0 0 0 / 8%);
  transform: translateX(calc(var(--selected-index) * 100%));
  transition: transform 200ms cubic-bezier(0.22, 0.78, 0.22, 1);
  pointer-events: none;
}

.page-style-option {
  position: relative;
  appearance: none;
  height: 22px;
  margin: 0;
  padding: 0 8px;
  border: 0;
  border-radius: 999px;
  background: transparent;
  color: color-mix(in srgb, var(--peek-text) 62%, transparent);
  font-size: 11.5px;
  font-weight: 520;
  line-height: 22px;
  cursor: pointer;
  transition: color 140ms ease;
}

.page-style-option.active {
  color: var(--peek-text);
}

@media (prefers-reduced-motion: reduce) {
  .page-style-switch::before,
  .page-style-option {
    transition: none;
  }
}

.page-style-option:hover:not(.active) {
  color: var(--peek-text);
}
</style>
