<script setup lang="ts">
import { computed, ref } from "vue";
import { Bot, Paperclip, Paintbrush, Plus } from "@lucide/vue";
import { PopoverContent, PopoverPortal, PopoverRoot, PopoverTrigger } from "reka-ui";
import ComposerThinkingPanel from "./input/ComposerThinkingPanel.vue";
import FastModeButton from "./input/FastModeButton.vue";
import ContextUsageRing from "@/components/chat/ContextUsageRing.vue";
import ModelPicker from "@/components/chat/input/ModelPicker.vue";
import OptionPicker from "@/components/chat/input/OptionPicker.vue";
import { AppConfirmDialog } from "@/components/ui/confirm-dialog";
import { useComposerFooterDisplay } from "@/composables/chat/useComposerFooterDisplay";
import { useSettingStore } from "@/stores/setting";
import { fullApprovalConfirmOptions } from "@/services/chat/fullApprovalConfirm";
import { tr } from "@/services/i18n";

const props = defineProps<{
  sessionId: string;
  canSend: boolean;
  busy: boolean;
}>();

const emit = defineEmits<{
  attach: [];
  send: [];
}>();

const settingStore = useSettingStore();
const modelOpen = ref(false);
const attachOpen = ref(false);
const choosingModel = ref(false);
const approvalOpen = ref(false);
const approvalConfirmDialogRef = ref<InstanceType<typeof AppConfirmDialog> | null>(null);

const {
  language,
  chatMode,
  modelDisplayName,
  modelProviderIcon,
  chatModel,
  chatModelProvider,
  availableModels,
  modelPickerProvider,
  pickerIndex,
  showThinkingTier,
  thinkingTierLabel,
  thinkingOptions,
  thinkingSelectedId,
  approvalModeLabel,
  approvalIcon,
  approvalOptions,
  toolApprovalMode,
  showApproval,
  conversationTokenCount,
  conversationTokenTitle,
  cacheHitPercent,
  cacheHitTitle,
  contextUsage,
  formatTokenCount,
  chatModelStore,
  selectChatMode,
  selectApprovalMode,
  selectModel,
  applyThinkingTier,
  ensureModels,
} = useComposerFooterDisplay(() => props.sessionId, {
  confirmFullApproval: async () =>
    Boolean(await approvalConfirmDialogRef.value?.ask(fullApprovalConfirmOptions(language.value))),
});

const modelTitle = computed(() =>
  showThinkingTier.value
    ? [
        modelDisplayName.value,
        tr(language.value, "currentThinkingTier", { tier: thinkingTierLabel.value }),
      ].join(" · ")
    : modelDisplayName.value,
);

function onModelOpen(open: boolean) {
  modelOpen.value = open;
  choosingModel.value = false;
  if (open) {
    pickerIndex.value = 0;
    ensureModels();
  } else {
    modelPickerProvider.value = null;
  }
}
</script>

<template>
  <div class="user-message-footer" data-tauri-drag-region="false" @mousedown.stop @click.stop>
    <AppConfirmDialog ref="approvalConfirmDialogRef" />
    <div class="input-footer-primary">
      <PopoverRoot v-model:open="attachOpen">
        <PopoverTrigger as-child>
          <button
            type="button"
            class="attach-trigger-btn"
            data-tauri-drag-region="false"
            :title="tr(language, 'chatInput.attachPanelTitle')"
            :aria-label="tr(language, 'chatInput.attachPanelTitle')"
            :class="{ open: attachOpen }"
          >
            <Plus :size="18" :stroke-width="2" aria-hidden="true" />
          </button>
        </PopoverTrigger>
        <PopoverPortal>
          <PopoverContent
            class="user-footer-picker user-footer-picker-attach"
            side="bottom"
            align="start"
            :side-offset="6"
          >
            <div class="command-list">
              <button
                type="button"
                @click="
                  attachOpen = false;
                  emit('attach');
                "
              >
                <Paperclip :size="15" />
                {{ tr(language, "chatInput.attachPickFiles") }}
              </button>
              <button
                v-if="chatMode !== 'image'"
                type="button"
                :title="tr(language, 'chatModeImageDesc')"
                @click="
                  attachOpen = false;
                  selectChatMode('image');
                "
              >
                <Paintbrush :size="15" />
                {{ tr(language, "chatModeImage") }}
              </button>
            </div>
          </PopoverContent>
        </PopoverPortal>
      </PopoverRoot>
      <PopoverRoot v-if="showApproval" v-model:open="approvalOpen">
        <PopoverTrigger as-child>
          <button
            type="button"
            class="model-badge footer-chip footer-chip-icon-only"
            :class="{ open: approvalOpen, 'is-full-approve': toolApprovalMode === 'alwaysAllow' }"
            data-tauri-drag-region="false"
            :title="approvalModeLabel"
            :aria-label="approvalModeLabel"
          >
            <component :is="approvalIcon" :size="15" class="footer-chip-icon" />
          </button>
        </PopoverTrigger>
        <PopoverPortal>
          <PopoverContent
            class="user-footer-picker user-footer-picker-approval"
            side="bottom"
            align="start"
            :side-offset="6"
          >
            <OptionPicker
              compact
              :options="approvalOptions"
              :selected-id="toolApprovalMode"
              :selected-index="pickerIndex"
              :ariaLabel="tr(language, 'toolApprovalMode')"
              @hover="pickerIndex = $event"
              @select="
                (id) => {
                  selectApprovalMode(id);
                  approvalOpen = false;
                }
              "
            />
          </PopoverContent>
        </PopoverPortal>
      </PopoverRoot>
      <FastModeButton />
    </div>

    <div class="input-footer-actions">
      <div class="composer-model-controls">
        <PopoverRoot :open="modelOpen" @update:open="onModelOpen">
          <PopoverTrigger as-child>
            <button
              type="button"
              class="model-badge footer-chip model-control"
              :class="{ open: modelOpen }"
              data-tauri-drag-region="false"
              :title="modelTitle"
              :aria-label="modelTitle"
            >
              <component :is="modelProviderIcon || Bot" :size="16" aria-hidden="true" />
              <span class="model-name">{{ modelDisplayName }}</span>
              <span v-if="showThinkingTier" class="model-effort">{{ thinkingTierLabel }}</span>
            </button>
          </PopoverTrigger>
          <PopoverPortal>
            <PopoverContent
              class="user-footer-picker user-footer-picker-model"
              side="bottom"
              align="start"
              :side-offset="6"
            >
              <ComposerThinkingPanel
                v-if="showThinkingTier && !choosingModel"
                :options="thinkingOptions"
                :selected-id="thinkingSelectedId"
                :model-id="chatModel"
                :model-icon="modelProviderIcon || Bot"
                :model-name="modelDisplayName"
                :model-title="tr(language, 'chooseModel')"
                @choose-model="choosingModel = true"
                @select="
                  (id) => {
                    applyThinkingTier(id);
                    onModelOpen(false);
                  }
                "
              />
              <ModelPicker
                v-else
                :models="availableModels"
                :selected-model-id="chatModel"
                :selected-provider="chatModelProvider"
                :selected-index="pickerIndex"
                :active-provider="modelPickerProvider"
                :loading="chatModelStore.loading"
                :refreshing="chatModelStore.refreshing"
                :error="chatModelStore.error"
                :loading-text="tr(language, 'loadingModels')"
                :empty-text="tr(language, 'noModels')"
                :refresh-text="tr(language, 'refreshModels')"
                :back-text="tr(language, 'backToProviders')"
                :model-count-text="tr(language, 'providerModelCount')"
                :ariaLabel="tr(language, 'chooseModel')"
                :thinking-options="[]"
                :thinking-selected-id="thinkingSelectedId"
                :thinking-title="tr(language, 'thinkingTierLabel')"
                @hover="pickerIndex = $event"
                @select="
                  (entry) => {
                    selectModel(entry);
                    onModelOpen(false);
                  }
                "
                @select-group="modelPickerProvider = $event"
                @back="modelPickerProvider = null"
                @refresh="void chatModelStore.reload()"
              />
            </PopoverContent>
          </PopoverPortal>
        </PopoverRoot>
      </div>

      <span
        v-if="
          (settingStore.showTokenBudget && conversationTokenCount) ||
          (settingStore.showCacheHit && cacheHitPercent != null)
        "
        class="conversation-token-meta"
      >
        <span
          v-if="settingStore.showTokenBudget && conversationTokenCount"
          class="conversation-token-count"
          :title="conversationTokenTitle"
        >
          {{ formatTokenCount(conversationTokenCount, language) }}
        </span>
        <span
          v-if="
            settingStore.showTokenBudget &&
            conversationTokenCount &&
            settingStore.showCacheHit &&
            cacheHitPercent != null
          "
          class="conversation-token-sep"
          aria-hidden="true"
        >
          |
        </span>
        <span
          v-if="settingStore.showCacheHit && cacheHitPercent != null"
          class="conversation-cache-hit"
          :title="cacheHitTitle"
        >
          {{ cacheHitPercent }}%
        </span>
      </span>

      <ContextUsageRing
        v-if="settingStore.showContextUsage && contextUsage.contextWindowTokens > 0"
        :usage="contextUsage"
      />

      <button
        type="button"
        class="send-btn"
        :class="{ active: canSend }"
        data-tauri-drag-region="false"
        :aria-label="tr(language, 'send')"
        :disabled="!canSend || busy"
        @click.stop="emit('send')"
      >
        <svg viewBox="0 0 16 16" fill="none" aria-hidden="true">
          <path
            d="M8 13V3M3.5 7.5L8 3L12.5 7.5"
            stroke="currentColor"
            stroke-width="1.35"
            stroke-linejoin="round"
          />
        </svg>
      </button>
    </div>
  </div>
</template>

<style scoped>
.user-message-footer,
.input-footer-primary,
.input-footer-actions {
  display: flex;
  align-items: center;
}
.user-message-footer {
  width: 100%;
  min-width: 0;
  min-height: 30px;
  justify-content: space-between;
  gap: 8px;
  padding-top: 4px;
  container-type: inline-size;
  container-name: user-composer;
}
.input-footer-primary {
  flex: none;
  gap: 3px;
  flex-wrap: wrap;
  overflow: visible;
}
.input-footer-actions {
  flex: 0 1 auto;
  min-width: 0;
  gap: 8px;
  flex-wrap: nowrap;
}
.composer-model-controls {
  display: flex;
  flex: 0 1 auto;
  align-items: center;
  gap: 0;
  min-width: 0;
}
.attach-trigger-btn {
  flex: none;
  width: var(--peek-control-icon, 28px);
  height: var(--peek-control-icon, 28px);
  margin-left: -6px;
  margin-right: 6px;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--peek-composer-chip-text, var(--peek-muted));
  box-shadow: none;
  padding: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  transition:
    background-color var(--motion-fast, 110ms) ease,
    color var(--motion-fast, 110ms) ease;
}
.attach-trigger-btn:hover,
.attach-trigger-btn.open {
  background: color-mix(in srgb, var(--peek-text) 8%, transparent);
  color: var(--peek-composer-chip-hover-text, var(--peek-text));
}
.attach-trigger-btn:focus-visible {
  outline: 2px solid var(--peek-focus);
  outline-offset: 2px;
}
.send-btn {
  flex: none;
  width: 34px;
  height: 34px;
  border: 0;
  border-radius: var(--peek-send-radius, 50%);
  background: var(--peek-send-bg);
  color: var(--peek-send-fg);
  box-shadow: var(--peek-send-shadow, none);
  padding: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: default;
  transform: translateZ(0);
  transition:
    background 120ms ease,
    color 120ms ease,
    box-shadow 120ms ease,
    transform 140ms cubic-bezier(0.22, 1, 0.36, 1);
}
.send-btn.active:hover:not(:disabled) {
  transform: scale(1.03);
}
.send-btn.active:active:not(:disabled) {
  transform: scale(0.97);
}
.footer-chip {
  height: var(--peek-control-icon, 28px);
  padding: 0 8px;
  border: 0;
  border-radius: var(--peek-composer-chip-radius, var(--peek-radius-md, 8px));
  background: var(--peek-composer-chip-bg, transparent);
  color: var(--peek-composer-chip-text, var(--peek-muted));
  box-shadow: var(--peek-composer-chip-shadow, none);
  font-family: var(--peek-font-sans);
  font-size: 13px;
  font-weight: 500;
  letter-spacing: 0.01em;
  line-height: 1.2;
  cursor: pointer;
  transition:
    color var(--motion-fast, 110ms) ease,
    background-color var(--motion-fast, 110ms) ease,
    box-shadow var(--motion-fast, 110ms) ease,
    opacity var(--motion-fast, 110ms) ease;
}
.footer-chip:hover,
.footer-chip:focus-visible,
.footer-chip:active {
  color: var(--peek-composer-chip-hover-text, var(--peek-text));
  background: color-mix(in srgb, var(--peek-text) 6%, var(--peek-composer-chip-bg, transparent));
  border: 0;
  box-shadow: var(--peek-composer-chip-shadow, none);
  outline: none;
}
.footer-chip.open {
  color: var(--peek-composer-chip-hover-text, var(--peek-text));
  background: color-mix(in srgb, var(--peek-accent) 10%, var(--peek-surface));
}
.footer-chip:focus-visible {
  outline: 2px solid color-mix(in srgb, var(--peek-accent) 45%, transparent);
  outline-offset: 2px;
}
.footer-chip.is-full-approve,
.footer-chip.is-full-approve:hover,
.footer-chip.is-full-approve.open,
.footer-chip.is-full-approve:focus-visible,
.footer-chip.is-full-approve:active {
  color: var(--peek-composer-full-access-text, var(--peek-danger, #ef4444));
}
.footer-chip.is-full-approve .footer-chip-icon {
  opacity: 1;
  color: var(--peek-composer-full-access-text, var(--peek-danger, #ef4444));
}
.footer-chip-icon {
  flex: none;
  opacity: 0.78;
  transition:
    opacity 140ms ease,
    color 140ms ease;
}
.footer-chip:hover .footer-chip-icon,
.footer-chip.open .footer-chip-icon {
  opacity: 1;
}
.model-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  max-width: 164px;
  min-width: 0;
  user-select: none;
}
.footer-chip-icon-only {
  width: 26px;
  padding: 0;
  justify-content: center;
  max-width: none;
}
.model-control {
  gap: 6px;
  padding-inline: 6px;
  color: var(--peek-text);
  max-width: 100%;
}
.model-control > svg,
.model-effort {
  flex: none;
}
.model-effort {
  color: var(--peek-muted);
  font-weight: 400;
}
.model-name {
  display: block;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  line-height: 1.5;
  padding-block: 1px;
}
@container user-composer (max-width: 440px) {
  .model-control .model-name {
    display: none;
  }
}
@container user-composer (max-width: 340px) {
  .input-footer-actions .conversation-token-meta {
    display: none;
  }
}
.conversation-token-meta {
  display: inline-flex;
  align-items: baseline;
  gap: 5px;
  flex: none;
  min-width: 0;
  color: var(--peek-composer-meta-text, var(--peek-faint));
  font-family: var(--peek-font-sans);
  font-size: 10px;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
  user-select: none;
}
.conversation-token-sep {
  flex: none;
  opacity: 0.45;
}
.send-btn svg {
  width: 18px;
  height: 18px;
}
.send-btn:focus-visible {
  outline: 2px solid var(--peek-accent);
  outline-offset: 3px;
}
.send-btn.active {
  background: var(--peek-send-active-bg, var(--peek-send-bg));
  color: var(--peek-send-active-fg, var(--peek-send-fg));
  cursor: pointer;
}
.send-btn:disabled {
  opacity: 0.45;
  cursor: default;
  transform: none;
}
@media (prefers-reduced-motion: reduce) {
  .attach-trigger-btn,
  .attach-trigger-btn:hover,
  .attach-trigger-btn:active,
  .send-btn,
  .send-btn.active:hover:not(:disabled),
  .send-btn.active:active:not(:disabled) {
    transition: none;
    transform: none;
  }
}
</style>

<style>
.user-footer-picker {
  z-index: 60;
  width: min(260px, 82vw);
  padding: 0;
  border: 0;
  background: transparent;
  outline: none;
}
.user-footer-picker-model {
  width: min(320px, 86vw);
}
.user-footer-picker-approval {
  width: min(160px, 70vw);
}
.user-footer-picker-attach .command-list {
  padding: 4px;
}
.user-footer-picker-attach button {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 7px 9px;
  border-radius: 8px;
  font-size: 13px;
  color: var(--peek-text);
  cursor: pointer;
}
.user-footer-picker-attach button:is(:hover, :focus-visible) {
  background: color-mix(in srgb, var(--peek-text) 8%, transparent);
}
.user-footer-picker-attach {
  width: min(160px, 70vw);
}
.user-footer-picker .command-list {
  border: 1px solid color-mix(in srgb, var(--peek-text) 12%, transparent);
  border-radius: 12px;
  background: var(--peek-surface, var(--peek-list-bg));
  box-shadow: 0 10px 28px color-mix(in srgb, #000 16%, transparent);
  max-height: min(320px, 44vh);
}
</style>
