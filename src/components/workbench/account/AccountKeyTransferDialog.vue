<script setup lang="ts">
import { ref, watch } from "vue";
import { X } from "@lucide/vue";
import { copyText } from "@/services/clipboard";
import { tr } from "@/services/i18n";
import { useSettingStore } from "@/stores/setting";

const open = defineModel<boolean>("open", { default: false });
const props = defineProps<{
  mode: "export" | "import";
  cipher: string;
  error: string;
  busy: boolean;
}>();
const emit = defineEmits<{ apply: [text: string] }>();

const settingStore = useSettingStore();
const draft = ref("");
const copied = ref(false);

watch(open, (visible) => {
  if (!visible) return;
  draft.value = props.mode === "import" ? "" : props.cipher;
  copied.value = false;
});

async function copy() {
  await copyText(props.cipher);
  copied.value = true;
}

function apply() {
  emit("apply", draft.value);
}
</script>

<template>
  <div v-if="open" class="key-transfer-layer">
    <button type="button" class="key-transfer-overlay" tabindex="-1" @click="open = false" />
    <section class="key-transfer-dialog" role="dialog" aria-modal="true">
      <header class="key-transfer-head">
        <h2>
          {{
            tr(settingStore.language, mode === "export" ? "keys.exportTitle" : "keys.importTitle")
          }}
        </h2>
        <button
          type="button"
          class="key-transfer-close"
          :aria-label="tr(settingStore.language, 'keys.close')"
          @click="open = false"
        >
          <X :size="16" />
        </button>
      </header>
      <p v-if="mode === 'import'">
        {{ tr(settingStore.language, "keys.importHint") }}
      </p>
      <textarea v-if="mode === 'export'" class="key-transfer-text" readonly :value="cipher" />
      <textarea v-else v-model="draft" class="key-transfer-text" spellcheck="false" />
      <p v-if="error" class="key-transfer-error">{{ error }}</p>
      <div class="key-transfer-actions">
        <button
          v-if="mode === 'export'"
          type="button"
          class="key-transfer-primary"
          :disabled="!cipher"
          @click="copy"
        >
          {{ tr(settingStore.language, copied ? "keys.copied" : "keys.copy") }}
        </button>
        <button
          v-else
          type="button"
          class="key-transfer-primary"
          :disabled="busy || !draft.trim()"
          @click="apply"
        >
          {{ tr(settingStore.language, "keys.apply") }}
        </button>
        <button type="button" class="key-transfer-secondary" @click="open = false">
          {{ tr(settingStore.language, "keys.close") }}
        </button>
      </div>
    </section>
  </div>
</template>

<style scoped>
.key-transfer-layer {
  position: fixed;
  inset: 0;
  z-index: 120;
}
.key-transfer-overlay {
  position: absolute;
  inset: 0;
  border: 0;
  background: rgb(15 16 20 / 36%);
}
.key-transfer-dialog {
  position: absolute;
  top: 50%;
  left: 50%;
  box-sizing: border-box;
  display: flex;
  flex-direction: column;
  gap: 12px;
  width: min(520px, calc(100vw - 48px));
  padding: 18px;
  border: 1px solid var(--peek-border);
  border-radius: 16px;
  background: var(--peek-list-bg, var(--peek-surface));
  color: var(--peek-text);
  box-shadow: 0 24px 70px rgb(0 0 0 / 22%);
  transform: translate(-50%, -50%);
}
.key-transfer-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}
.key-transfer-head h2 {
  margin: 0;
  font-size: 16px;
  font-weight: 650;
}
.key-transfer-dialog p {
  margin: 0;
  color: var(--peek-muted);
  font-size: 12px;
  line-height: 1.5;
}
.key-transfer-close {
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  border: 0;
  border-radius: 8px;
  background: transparent;
  color: var(--peek-muted);
  cursor: pointer;
}
.key-transfer-text {
  box-sizing: border-box;
  width: 100%;
  min-height: 148px;
  padding: 10px;
  border: 1px solid var(--peek-border);
  border-radius: 10px;
  background: transparent;
  color: var(--peek-text);
  font-family: ui-monospace, monospace;
  font-size: 12px;
  line-height: 1.45;
  resize: vertical;
}
.key-transfer-error {
  color: var(--destructive, #ef4444);
}
.key-transfer-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
.key-transfer-primary,
.key-transfer-secondary {
  height: 32px;
  padding: 0 14px;
  border-radius: 999px;
  font-size: 13px;
  cursor: pointer;
}
.key-transfer-primary {
  border: 0;
  background: var(--peek-accent, var(--primary));
  color: var(--peek-primary-foreground, #151516);
  font-weight: 650;
}
.key-transfer-primary:disabled {
  opacity: 0.5;
  cursor: default;
}
.key-transfer-secondary {
  border: 1px solid var(--peek-border);
  background: transparent;
  color: var(--peek-text);
}
</style>
