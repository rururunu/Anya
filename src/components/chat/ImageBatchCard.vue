<template>
  <GeneratedImageCard
    v-if="!busy && !saved"
    :activity="activity"
    @preview-image="emit('previewImage', $event)"
    @edit-from-image="emit('editFromImage', $event)"
  />
  <section v-else class="batch">
    <header>
      <Images :size="17" />
      <strong>{{ label("title") }}</strong>
      <span role="status">{{ sources.length }} / {{ jobs.length }}</span>
      <button v-if="sources.length" :disabled="saving" @click="saveAll">
        <Download :size="14" />
        {{ label(saving ? "saving" : "save") }}
      </button>
    </header>
    <p v-if="error || syncError" role="alert">{{ error || syncError }}</p>
    <div class="gallery" :class="{ quartet: jobs.length === 4 }">
      <article v-for="(job, index) in jobs" :key="index">
        <div class="tile">
          <GeneratedImageCard
            v-if="job.image || pending(job)"
            :activity="child(job)"
            :pending-label="job.status === 'queued' ? label('queued') : undefined"
            @preview-image="emit('previewImage', $event)"
            @edit-from-image="emit('editFromImage', $event)"
          />
          <div v-else class="placeholder" :style="{ aspectRatio: ratio(job.size) }">
            <ImageOff :size="23" />
            {{ label(job.status) }}
          </div>
          <div v-if="pending(job)" class="tools">
            <PopoverRoot>
              <PopoverTrigger as-child>
                <button
                  :aria-label="tr(settings.language, 'image.viewPrompt')"
                  :title="tr(settings.language, 'image.viewPrompt')"
                >
                  <TextQuote :size="15" />
                </button>
              </PopoverTrigger>
              <PopoverPortal>
                <PopoverContent class="batch-prompt" :side-offset="6" :collision-padding="12">
                  {{ job.prompt }}
                </PopoverContent>
              </PopoverPortal>
            </PopoverRoot>
            <button
              :aria-label="label('cancel')"
              :title="label('cancel')"
              :disabled="!live"
              @click="refresh(index)"
            >
              <X :size="16" />
            </button>
          </div>
          <button v-else-if="!busy && isTauri()" class="retry" @click="retry(index)">
            <RotateCw :size="13" />
            {{ label(job.status === "done" ? "regenerate" : "retry") }}
          </button>
        </div>
        <p v-if="job.error" role="alert">{{ job.error }}</p>
        <details v-if="!job.image && !pending(job)">
          <summary>{{ tr(settings.language, "image.viewPrompt") }}</summary>
          {{ job.prompt }}
        </details>
      </article>
    </div>
  </section>
</template>
<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { PopoverRoot, PopoverTrigger, PopoverPortal, PopoverContent } from "reka-ui";
import { X, TextQuote, Images, Download, ImageOff, RotateCw } from "@lucide/vue";
import { invoke } from "@tauri-apps/api/core";
import { isTauri } from "@/services/platform";
import { useChatStore } from "@/stores/chat";
import { useSettingStore } from "@/stores/setting";
import { tr } from "@/services/i18n";
import { saveImageBatch } from "@/services/chat/saveChatImage";
import type { ToolActivity } from "@/types/chat";
import type { ImageEditReferencePayload } from "@/services/chat/imageEditReference";
import GeneratedImageCard from "./GeneratedImageCard.vue";

type Job = {
  status: "queued" | "running" | "done" | "error" | "cancelled";
  prompt: string;
  size: string;
  error?: string;
  image?: { path: string; revised_prompt?: string };
};
const props = defineProps<{ activity: ToolActivity }>();
const emit = defineEmits<{
  previewImage: [source: string];
  editFromImage: [payload: ImageEditReferencePayload];
}>();
const settings = useSettingStore();
const chat = useChatStore();
const label = (
  key: Job["status"] | "title" | "save" | "saving" | "retry" | "cancel" | "regenerate",
) => tr(settings.language, `image.batch.${key}` as const);
const error = ref("");
const syncError = ref("");
const saving = ref(false);
const retrying = ref(false);
const live = ref<Job[]>();
const busy = computed(() => props.activity.status === "running" || retrying.value);
const saved = computed(() => {
  const raw = props.activity.result?.split("```anya-images\n").pop()?.split("\n```")[0];
  if (!raw) return undefined;
  try {
    const batch = JSON.parse(raw).batch;
    if (Array.isArray(batch?.jobs)) return batch as { jobs: Job[]; message_id: string };
  } catch {
    return undefined;
  }
  return undefined;
});
const jobs = computed<Job[]>(() => {
  if (busy.value && live.value) return live.value;
  if (saved.value) return saved.value.jobs;
  const args = props.activity.arguments!;
  return (args.prompts as Array<string | Partial<Job>>).slice(0, 10).map((entry) => ({
    status: "queued",
    prompt: typeof entry === "string" ? entry : (entry?.prompt ?? ""),
    size: (typeof entry === "object" && entry?.size) || String(args.size ?? "auto"),
  }));
});
const sources = computed(() =>
  jobs.value.flatMap((j) => (j.image ? ["path:" + j.image.path] : [])),
);
const pending = (j: Job) => j.status === "queued" || j.status === "running";
function ratio(size: string) {
  return /^\d+x\d+$/.test(size) ? size.replace("x", " / ") : "1";
}
function child(j: Job): ToolActivity {
  return {
    ...props.activity,
    status: pending(j) ? "running" : "done",
    arguments: { prompt: j.prompt, size: j.size },
    result:
      j.image && !pending(j)
        ? "```anya-images\n" + JSON.stringify({ images: [j.image] }) + "\n```"
        : undefined,
  };
}
let sequence = 0;
async function refresh(cancel?: number) {
  const ticket = ++sequence;
  try {
    const data = await invoke<Job[] | null>("image_batch_state", {
      activityId: props.activity.id,
      cancel,
    });
    if (ticket !== sequence || !busy.value) return;
    syncError.value = "";
    if (data) live.value = data;
  } catch (e) {
    if (ticket === sequence) syncError.value = String(e);
  }
}
watch(
  [busy, () => props.activity.id],
  ([active], _, cleanup) => {
    live.value = undefined;
    syncError.value = "";
    if (!active || !isTauri()) return;
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    async function poll() {
      await refresh();
      if (!stopped) timer = setTimeout(poll, 600);
    }
    void poll();
    cleanup(() => {
      stopped = true;
      sequence++;
      clearTimeout(timer);
    });
  },
  { immediate: true },
);
async function retry(index: number) {
  const messageId = saved.value?.message_id;
  if (!messageId || busy.value) return;
  const activity = props.activity;
  error.value = "";
  retrying.value = true;
  try {
    const [sessionId, result] = await invoke<[string, string]>("retry_batch_image", {
      messageId,
      activityId: activity.id,
      index,
    });
    const success = !result.startsWith("Image batch: 0/");
    chat.upsertToolActivity(sessionId, messageId, {
      ...activity,
      result,
      success,
      status: success ? "done" : "error",
    });
  } catch (e) {
    error.value = String(e);
  } finally {
    retrying.value = false;
  }
}
async function saveAll() {
  saving.value = true;
  error.value = "";
  if ((await saveImageBatch(sources.value)) === "failed")
    error.value = tr(settings.language, "image.saveFailed");
  saving.value = false;
}
</script>
<style scoped>
.batch {
  width: min(100%, 940px);
  min-width: 0;
  color: var(--peek-text);
  font-size: 13px;
}
header,
button,
.placeholder {
  display: flex;
  align-items: center;
  gap: 8px;
}
header {
  margin-bottom: 14px;
  font-size: 14px;
  min-height: 32px;
}
header > svg {
  color: var(--peek-accent);
}
header span,
details,
.placeholder {
  color: var(--peek-muted);
  font-size: 12px;
  font-variant-numeric: tabular-nums;
}
button {
  margin-left: auto;
  border: 0;
  padding: 6px 9px;
  border-radius: 9px;
  cursor: pointer;
  color: var(--peek-text);
  background: color-mix(in srgb, var(--peek-text) 5%, transparent);
  font: inherit;
}
button:hover {
  color: var(--peek-accent);
  background: color-mix(in srgb, var(--peek-accent) 12%, transparent);
}
button:disabled {
  opacity: 0.55;
  cursor: default;
}
.gallery {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 268px), 1fr));
  gap: 22px 16px;
  align-items: start;
}
article {
  min-width: 0;
  overflow-wrap: anywhere;
}
article:has(.enlarged) {
  grid-column: 1/-1;
}
.tile {
  position: relative;
}
.batch {
  container-type: inline-size;
}
@container (min-width: 552px) {
  .gallery.quartet {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
.tools,
.retry {
  position: absolute;
  top: 12px;
  right: 12px;
  display: flex;
  gap: 6px;
  z-index: 2;
}
.retry {
  right: auto;
  left: 12px;
}
.tools button,
.retry {
  background: color-mix(in srgb, var(--peek-surface) 92%, transparent);
  box-shadow: 0 1px 5px #0002;
  min-height: 30px;
}
.tools button {
  border-radius: 50%;
  padding: 7px;
}
.tile:has(.enlarged) .retry {
  display: none;
}
@media (hover: hover) and (pointer: fine) {
  .tile:not(:hover):not(:focus-within) :is(.tools, .retry) {
    opacity: 0;
    pointer-events: none;
  }
}
.batch-prompt {
  z-index: 9999;
  max-width: min(360px, 85vw);
  max-height: 40vh;
  overflow: auto;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  font-size: 13px;
  line-height: 1.55;
  padding: 14px;
  border-radius: 14px;
  background: var(--peek-surface);
  color: var(--peek-text);
  box-shadow: 0 4px 24px #0003;
}
.placeholder {
  flex-direction: column;
  justify-content: center;
  border-radius: 18px;
  min-height: 112px;
  max-height: 420px;
  width: 100%;
  background: color-mix(in srgb, var(--peek-text) 4%, var(--peek-surface));
  border: 1px dashed color-mix(in srgb, var(--peek-text) 13%, transparent);
}
details {
  margin-top: 8px;
  white-space: pre-wrap;
}
summary {
  cursor: pointer;
}
.error,
p {
  color: var(--destructive);
}
p {
  max-height: 96px;
  overflow: auto;
  overflow-wrap: anywhere;
}
article :deep(.generated-image-card),
article :deep(.generated-image-pending-frames) {
  width: 100%;
}
</style>
