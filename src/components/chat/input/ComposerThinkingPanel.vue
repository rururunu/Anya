<script setup lang="ts">
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@/components/ui/tooltip";
import { ChevronRight } from "@lucide/vue";
import type { Component } from "vue";
import ThinkingEffortSlider from "./ThinkingEffortSlider.vue";
import { storeToRefs } from "pinia";
import { useSettingStore } from "@/stores/setting";
import { tr } from "@/services/i18n";
import { createLogger } from "@/services/logger";
const settingStore = useSettingStore();
const { language } = storeToRefs(settingStore);
const log = createLogger("chat-input");
function toggleDshMode() {
  void settingStore
    .update({ deepseekDshEnabled: !settingStore.deepseekDshEnabled })
    .catch((error) => {
      log.warn("update dsh mode failed", error);
    });
}

defineProps<{
  options: Array<{ id: string; label: string }>;
  selectedId: string;
  modelId: string;
  modelIcon: Component;
  modelName: string;
  modelTitle: string;
}>();
defineEmits<{ select: [id: string]; chooseModel: [] }>();
</script>
<template>
  <ThinkingEffortSlider
    :options="options"
    :selected-id="selectedId"
    :title="tr(language, 'thinkingTierLabel')"
    @select="$emit('select', $event)"
  >
    <template #model>
      <button
        type="button"
        class="thinking-model-link"
        :aria-label="modelTitle"
        @mousedown.prevent.stop
        @click.stop="$emit('chooseModel')"
      >
        <component :is="modelIcon" :size="14" aria-hidden="true" />
        <span>{{ modelName }}</span>
        <ChevronRight :size="12" aria-hidden="true" />
      </button>
    </template>
    <template v-if="/deepseek/i.test(modelId)" #headingAction>
      <TooltipProvider :delay-duration="220">
        <Tooltip>
          <TooltipTrigger as-child>
            <button
              type="button"
              role="switch"
              class="dsh-switch"
              data-tauri-drag-region="false"
              :aria-checked="settingStore.deepseekDshEnabled"
              :aria-label="tr(language, 'dshModeLabel')"
              @mousedown.prevent.stop
              @click.stop="toggleDshMode"
            >
              DSH
              <span class="dsh-track" aria-hidden="true" />
            </button>
          </TooltipTrigger>
          <TooltipContent
            side="top"
            align="end"
            :side-offset="8"
            :collision-padding="10"
            class="z-[100] max-w-[260px] gap-1 rounded-lg px-3 py-2 leading-5"
          >
            <strong>{{ tr(language, "dshModeLabel") }}</strong>
            <span>{{ tr(language, "dshModeDescription") }}</span>
            <span class="text-muted-foreground">{{ tr(language, "dshModeScope") }}</span>
          </TooltipContent>
        </Tooltip>
      </TooltipProvider>
    </template>
  </ThinkingEffortSlider>
</template>
<style scoped>
.thinking-model-link {
  grid-column: 1 / -1;
  grid-row: 2;
  justify-self: center;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
  max-width: 100%;
  padding: 0 4px;
  border: none;
  border-radius: 5px;
  background: transparent;
  color: var(--peek-muted);
  font-size: 12px;
  line-height: 18px;
  cursor: pointer;
}

.thinking-model-link > svg {
  flex: none;
}

.thinking-model-link span {
  overflow-wrap: anywhere;
  white-space: normal;
}

.thinking-model-link:hover {
  color: var(--peek-text);
}

.dsh-switch {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: 7px;
  margin: -4px 0;
  padding: 4px 0;
  border: 0;
  background: transparent;
  color: var(--peek-muted);
  font: inherit;
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.04em;
  cursor: pointer;
}

.dsh-switch[aria-checked="true"],
.dsh-switch:hover {
  color: var(--peek-text);
}

.thinking-model-link:focus-visible,
.dsh-switch:focus-visible {
  outline: 2px solid var(--peek-accent);
  outline-offset: 3px;
  border-radius: 4px;
}

.dsh-track {
  display: flex;
  align-items: center;
  box-sizing: border-box;
  width: 28px;
  height: 16px;
  padding: 2px;
  border-radius: 999px;
  background: color-mix(in srgb, var(--peek-text) 32%, transparent);
  transition: background-color 140ms ease;
}

.dsh-track::before {
  content: "";
  width: 12px;
  height: 12px;
  border-radius: 50%;
  background: white;
  box-shadow: 0 1px 2px rgb(0 0 0 / 16%);
  transition: transform 140ms ease;
}

.dsh-switch[aria-checked="true"] .dsh-track {
  background: var(--thinking-color);
}

.dsh-switch[aria-checked="true"] .dsh-track::before {
  background: var(--peek-accent-fg);
  transform: translateX(12px);
}
</style>
