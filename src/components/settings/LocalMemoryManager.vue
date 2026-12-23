<template>
  <section class="settings-group">
    <AppConfirmDialog ref="confirmDialog" />
    <h2 class="settings-group-title">{{ t("heading") }}</h2>
    <div class="settings-card" :aria-busy="busy">
      <div class="memory-row">
        <button
          type="button"
          class="memory-path"
          :disabled="busy"
          :title="t('reveal')"
          @click="reveal"
        >
          <FolderOpen :size="16" aria-hidden="true" />
          <span>{{ path || (busy ? "…" : t("reveal")) }}</span>
        </button>
        <Button type="button" variant="outline" size="sm" :disabled="busy" @click="clearMemory">
          <Trash2 :size="14" />
          {{ t("clear") }}
        </Button>
      </div>
      <p v-if="error" class="memory-feedback" role="alert">{{ error }}</p>
      <p v-else-if="feedback" class="memory-feedback" role="status">{{ feedback }}</p>
    </div>
  </section>
</template>

<script setup lang="ts">
import { onMounted, ref } from "vue";
import { FolderOpen, Trash2 } from "@lucide/vue";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";
import { AppConfirmDialog } from "@/components/ui/confirm-dialog";
import { tr } from "@/services/i18n";
import { revealInExplorer } from "@/services/ipc";
import type { ShellI18nKey } from "@/services/locales/shell";
import { useSettingStore } from "@/stores/setting";

type LocalMemoryKey = Extract<ShellI18nKey, `shell.localMemory.${string}`>;
type MemoryLabel = LocalMemoryKey extends `shell.localMemory.${infer Label}` ? Label : never;
const settings = useSettingStore();
const t = (label: MemoryLabel) => tr(settings.language, `shell.localMemory.${label}`);

const path = ref("");
const busy = ref(false);
const error = ref("");
const feedback = ref("");
const confirmDialog = ref<InstanceType<typeof AppConfirmDialog> | null>(null);

async function run(action: () => Promise<void>) {
  if (busy.value) return;
  busy.value = true;
  error.value = "";
  feedback.value = "";
  try {
    await action();
  } catch {
    error.value = t("failed");
  } finally {
    busy.value = false;
  }
}

function loadPath(ensureExists: boolean) {
  return invoke<string>("local_memory_path", { ensureExists });
}

onMounted(() =>
  run(async () => {
    path.value = await loadPath(false);
  }),
);

function reveal() {
  return run(async () => {
    path.value = await loadPath(true);
    await revealInExplorer(path.value);
  });
}

function clearMemory() {
  return run(async () => {
    const confirmed = await confirmDialog.value?.ask({
      title: t("confirm"),
      description: t("description"),
      confirmLabel: t("clear"),
      cancelLabel: t("cancel"),
      tone: "danger",
    });
    if (!confirmed) return;
    const count = await invoke<number>("clear_personal_memories");
    feedback.value = t(count ? "cleared" : "empty");
  });
}
</script>

<style scoped>
.memory-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px 16px;
  padding: 14px 18px;
}
.memory-path {
  display: flex;
  flex: 1 1 220px;
  align-items: center;
  min-width: 0;
  gap: 10px;
  padding-block: 5px;
  color: inherit;
  font-size: var(--peek-font-sm, 13px);
  line-height: 1.5;
  text-align: start;
  cursor: pointer;
  border-radius: 6px;
}
.memory-path svg {
  flex: none;
  color: var(--peek-muted);
}
.memory-path span {
  overflow-wrap: anywhere;
}
.memory-path:hover span,
.memory-path:focus-visible span {
  text-decoration: underline;
  text-underline-offset: 3px;
}
.memory-path:focus-visible {
  outline: 1px solid currentColor;
  outline-offset: 3px;
}
.memory-feedback {
  margin: 0;
  padding: 0 18px 14px;
  color: var(--peek-muted);
  font-size: var(--peek-font-sm, 13px);
}
.memory-feedback[role="alert"] {
  color: var(--peek-danger, var(--destructive));
}
</style>
