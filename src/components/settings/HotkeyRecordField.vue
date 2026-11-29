<script setup lang="ts">
import { ref, watch, onBeforeUnmount, nextTick } from "vue";
import { RotateCcw } from "@lucide/vue";
import { tr } from "@/services/i18n";
import { useSettingStore } from "@/stores/setting";
import SettingsToggle from "@/components/settings/SettingsToggle.vue";

import {
  binding,
  eventToHotkey,
  shortcutActions,
  type ShortcutAction,
} from "@/services/settings/workbenchShortcuts";

const props = withDefaults(
  defineProps<{
    modelValue: string;
    enabled?: boolean;
    settingKey: "primaryHotkey" | "secondaryHotkey" | ShortcutAction;
    mode?: "double-modifier" | "chord";
    defaultValue: string;
  }>(),
  {
    mode: "chord",
    enabled: true,
  },
);

const settingStore = useSettingStore();
const recording = ref(false);
const draft = ref("");
const buttonRef = ref<HTMLButtonElement | null>(null);

const errorMessage = ref("");
const isGlobal = () =>
  props.settingKey === "primaryHotkey" || props.settingKey === "secondaryHotkey";
const formattedDisplayValue = () => {
  if (!props.modelValue) return tr(settingStore.language, "shell.shortcuts.unbound");
  return props.mode === "double-modifier"
    ? props.modelValue + " × 2"
    : props.modelValue.split("+").join(" + ");
};

function startRecording() {
  errorMessage.value = "";
  recording.value = true;
  draft.value = "";
  void nextTick(() => buttonRef.value?.focus());
}

function cancelRecording() {
  recording.value = false;
  draft.value = "";
}

async function commitHotkey(value: string) {
  recording.value = false;
  draft.value = "";
  if (value === props.modelValue) return;
  const key = props.settingKey;
  if (
    value &&
    (shortcutActions.some(
      (action) => action !== key && binding(action, settingStore.workbenchShortcuts) === value,
    ) ||
      (key !== "secondaryHotkey" && settingStore.secondaryHotkey === value))
  ) {
    errorMessage.value = tr(settingStore.language, "shell.shortcuts.conflict");
    return;
  }
  errorMessage.value = "";
  try {
    if (key === "primaryHotkey" || key === "secondaryHotkey") {
      await settingStore.update({ [key]: value });
    } else {
      await settingStore.update({
        workbenchShortcuts: { ...settingStore.workbenchShortcuts, [key]: value },
      });
    }
  } catch (error) {
    errorMessage.value = String(error);
  }
}

async function toggleEnabled() {
  cancelRecording();
  try {
    await settingStore.update(
      props.settingKey === "primaryHotkey"
        ? { primaryHotkeyEnabled: !props.enabled }
        : { secondaryHotkeyEnabled: !props.enabled },
    );
  } catch (error) {
    errorMessage.value = String(error);
  }
}

function onKeyDown(event: KeyboardEvent) {
  if (!recording.value) return;
  event.preventDefault();
  event.stopPropagation();

  if (event.key === "Escape") {
    cancelRecording();
    return;
  }

  if (props.mode === "double-modifier") {
    const modifier = event.key === "Control" ? "Ctrl" : event.key;
    if (["Ctrl", "Shift", "Alt", "Meta"].includes(modifier)) {
      draft.value = `${modifier} x 2`;
      void commitHotkey(modifier);
    }
    return;
  }

  if (["Control", "Shift", "Alt", "Meta"].includes(event.key)) {
    const parts: string[] = [];
    if (event.ctrlKey) parts.push("Ctrl");
    if (event.shiftKey) parts.push("Shift");
    if (event.altKey) parts.push("Alt");
    if (event.metaKey) parts.push("Meta");
    draft.value = parts.join(" + ") + (parts.length ? " + …" : "…");
    return;
  }

  const hotkey = eventToHotkey(event);
  if (!hotkey) return;
  draft.value = hotkey.split("+").join(" + ");
  void commitHotkey(hotkey);
}

function onBlur() {
  if (recording.value) {
    cancelRecording();
  }
}

watch(
  () => props.modelValue,
  () => {
    if (!recording.value) draft.value = "";
  },
);

watch(
  () => props.enabled,
  (enabled) => {
    if (!enabled) cancelRecording();
  },
);

onBeforeUnmount(() => {
  cancelRecording();
});
</script>

<template>
  <div class="flex w-full flex-col gap-2" :class="{ disabled: !enabled }">
    <div v-if="isGlobal()" class="flex items-center justify-between gap-3">
      <span class="text-[11px] text-muted-foreground">
        {{
          tr(
            settingStore.language,
            enabled ? "settings.hotkey.listenOn" : "settings.hotkey.listenOff",
          )
        }}
      </span>
      <SettingsToggle
        :model-value="enabled"
        :aria-label="tr(settingStore.language, 'settings.hotkey.toggleListen')"
        :title="tr(settingStore.language, 'settings.hotkey.toggleListen')"
        @click.prevent="toggleEnabled"
      />
    </div>

    <button
      ref="buttonRef"
      type="button"
      class="hotkey-record-btn"
      :class="{ recording }"
      :aria-pressed="recording"
      @click="startRecording"
      @keydown="onKeyDown"
      @blur="onBlur"
    >
      <span v-if="recording" class="text-muted-foreground">
        {{ draft || tr(settingStore.language, "settings.hotkey.recording") }}
      </span>
      <span v-else class="font-mono text-xs tracking-wide">
        {{ formattedDisplayValue() }}
      </span>
    </button>
    <div class="flex items-center gap-2">
      <button
        type="button"
        class="text-muted-foreground hover:text-foreground text-[11px] underline-offset-2 hover:underline disabled:pointer-events-none disabled:opacity-40"
        @click="startRecording"
      >
        {{ tr(settingStore.language, "settings.hotkey.record") }}
      </button>
      <button
        type="button"
        class="text-muted-foreground hover:text-foreground inline-flex items-center gap-1 text-[11px] underline-offset-2 hover:underline disabled:pointer-events-none disabled:opacity-40"
        :title="tr(settingStore.language, 'settings.hotkey.reset')"
        @click="commitHotkey(defaultValue)"
      >
        <RotateCcw class="size-3" />
        {{ tr(settingStore.language, "settings.hotkey.reset") }}
      </button>
      <button
        type="button"
        class="text-muted-foreground text-[11px] hover:underline disabled:opacity-40"
        :disabled="!modelValue"
        @click="commitHotkey('')"
      >
        {{ tr(settingStore.language, "shell.shortcuts.clear") }}
      </button>
    </div>
    <span v-if="errorMessage" role="alert" class="text-xs text-destructive">
      {{ errorMessage }}
    </span>
  </div>
</template>

<style scoped>
.disabled .hotkey-record-btn {
  opacity: 0.45;
}

.hotkey-record-btn {
  display: flex;
  width: 100%;
  min-height: 2rem;
  align-items: center;
  justify-content: center;
  border-radius: 0.5rem;
  border: 1px solid var(--border);
  background: var(--background);
  padding: 0.35rem 0.6rem;
  text-align: center;
  transition:
    border-color 120ms ease,
    box-shadow 120ms ease;
}

.hotkey-record-btn:hover:not(:disabled) {
  border-color: color-mix(in srgb, var(--peek-accent, var(--primary)) 45%, var(--border));
}

.hotkey-record-btn.recording {
  border-color: var(--peek-accent, var(--primary));
  box-shadow: 0 0 0 1px color-mix(in srgb, var(--peek-accent, var(--primary)) 35%, transparent);
}
</style>
