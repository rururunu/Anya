<template>
  <section class="settings-group">
    <AppConfirmDialog ref="confirmDialog" />
    <h2 class="settings-group-title">{{ t("heading") }}</h2>
    <div class="settings-card" :aria-busy="busy">
      <div class="memory-toolbar">
        <input
          v-model="query"
          type="search"
          class="memory-field"
          :placeholder="t('search')"
          :aria-label="t('search')"
        />
        <Button
          variant="ghost"
          size="icon"
          :title="t('refresh')"
          :aria-label="t('refresh')"
          :disabled="busy || !!draft"
          @click="reload"
        >
          <RefreshCw :size="15" />
        </Button>
        <Button size="sm" :disabled="busy || !!draft" @click="edit()">
          <Plus :size="15" />
          {{ t("add") }}
        </Button>
      </div>
      <form v-if="draft" class="memory-form" @submit.prevent="save">
        <label>
          {{ t("title") }}
          <input
            ref="titleInput"
            v-model="draft.title"
            class="memory-field"
            required
            :disabled="busy"
          />
        </label>
        <label>
          {{ t("content") }}
          <textarea
            v-model="draft.content"
            class="memory-field"
            rows="3"
            required
            :disabled="busy"
          />
        </label>
        <div class="memory-actions">
          <Button type="button" variant="ghost" size="sm" :disabled="busy" @click="draft = null">
            {{ t("cancel") }}
          </Button>
          <Button
            type="submit"
            size="sm"
            :disabled="busy || !draft.title.trim() || !draft.content.trim()"
          >
            {{ t("save") }}
          </Button>
        </div>
      </form>
      <p v-if="error" class="memory-error" role="alert">{{ error }}</p>
      <p v-if="!busy && !error && !matches.length && !draft" class="memory-empty">
        {{ entries.length ? t("noMatch") : t("empty") }}
      </p>
      <ul v-if="matches.length" class="memory-list peek-scrollbar">
        <li v-for="item in matches" :key="item.id">
          <div class="memory-copy">
            <strong>{{ item.title }}</strong>
            <p>{{ item.content }}</p>
          </div>
          <div class="memory-actions">
            <Button
              size="icon"
              variant="ghost"
              :disabled="busy || !!draft"
              :title="t('edit')"
              :aria-label="t('edit') + ' ' + item.title"
              @click="edit(item)"
            >
              <Pencil :size="15" />
            </Button>
            <Button
              size="icon"
              variant="ghost"
              :disabled="busy || !!draft"
              :title="t('delete')"
              :aria-label="t('delete') + ' ' + item.title"
              @click="remove(item)"
            >
              <Trash2 :size="15" />
            </Button>
          </div>
        </li>
      </ul>
    </div>
  </section>
</template>

<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from "vue";
import { Pencil, Plus, RefreshCw, Trash2 } from "@lucide/vue";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";
import { AppConfirmDialog } from "@/components/ui/confirm-dialog";
import { tr } from "@/services/i18n";
import type { ShellI18nKey } from "@/services/locales/shell";
import { useSettingStore } from "@/stores/setting";

interface Memory {
  id: string;
  title: string;
  content: string;
}
type LocalMemoryKey = Extract<ShellI18nKey, `shell.localMemory.${string}`>;
type MemoryLabel = LocalMemoryKey extends `shell.localMemory.${infer Label}` ? Label : never;
const settings = useSettingStore();
const t = (label: MemoryLabel) => tr(settings.language, `shell.localMemory.${label}`);
const entries = ref<Memory[]>([]);
const query = ref("");
const busy = ref(false);
const error = ref("");
const draft = ref<{ id: string | null; title: string; content: string } | null>(null);
const titleInput = ref<HTMLInputElement | null>(null);
const confirmDialog = ref<InstanceType<typeof AppConfirmDialog> | null>(null);
const matches = computed(() => {
  const term = query.value.trim().toLocaleLowerCase();
  return entries.value.filter((item) =>
    (item.title + "\n" + item.content).toLocaleLowerCase().includes(term),
  );
});

async function run(action?: () => Promise<void>) {
  if (busy.value) return;
  busy.value = true;
  error.value = "";
  try {
    if (action) await action();
    entries.value = await invoke<Memory[]>("list_local_memories");
  } catch (cause) {
    error.value = String(cause);
  } finally {
    busy.value = false;
  }
}
function reload() {
  return run();
}
onMounted(reload);

async function edit(item?: Memory) {
  draft.value = item
    ? { id: item.id, title: item.title, content: item.content }
    : { id: null, title: "", content: "" };
  error.value = "";
  await nextTick();
  titleInput.value?.focus();
}
async function save() {
  const item = draft.value;
  if (!item) return;
  await run(async () => {
    await invoke("save_local_memory", {
      id: item.id,
      title: item.title.trim(),
      content: item.content.trim(),
    });
    draft.value = null;
    query.value = "";
  });
}
async function remove(item: Memory) {
  if (
    await confirmDialog.value?.ask({
      title: t("confirm"),
      description: item.title,
      confirmLabel: t("delete"),
      cancelLabel: t("cancel"),
      tone: "danger",
    })
  ) {
    await run(async () => {
      await invoke("delete_local_memory", { id: item.id });
    });
  }
}
</script>

<style scoped>
.memory-toolbar,
.memory-list li,
.memory-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}
.memory-toolbar,
.memory-list li,
.memory-form {
  padding: 12px 18px;
}
.memory-toolbar .memory-field {
  flex: 1;
  width: 0;
}
.memory-field {
  width: 100%;
  min-width: 0;
  border: 1px solid var(--peek-border);
  border-radius: 8px;
  padding: 7px 10px;
  background: transparent;
  color: inherit;
  font: inherit;
}
.memory-form,
.memory-form label {
  display: grid;
  gap: 6px;
}
.memory-form {
  gap: 12px;
}
.memory-form textarea {
  resize: vertical;
}
.memory-actions {
  flex: none;
  justify-content: flex-end;
}
.memory-list {
  max-height: 23rem;
  overflow-y: auto;
  margin: 0;
  padding: 0;
  list-style: none;
}
.memory-list li,
.memory-form {
  border-top: 1px solid var(--peek-border);
}
.memory-list li {
  justify-content: space-between;
  align-items: flex-start;
}
.memory-copy {
  min-width: 0;
  overflow-wrap: anywhere;
}
.memory-copy p {
  margin: 4px 0 0;
  white-space: pre-wrap;
}
.memory-empty,
.memory-error {
  margin: 0;
  padding: 8px 18px 16px;
  font-size: 13px;
}
.memory-copy p,
.memory-empty {
  color: var(--peek-text-secondary);
}
.memory-error {
  color: var(--destructive);
  overflow-wrap: anywhere;
}
</style>
