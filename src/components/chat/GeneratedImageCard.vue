<template>
  <section class="generated-image-card" :class="[activity.status]">
    <div
      v-if="activity.status === 'running'"
      class="generated-image-pending"
      role="status"
      :aria-label="generatingLabel"
    >
      <div
        class="generated-image-pending-frames"
        :class="{ multiple: pendingSlots.length > 1 }"
        :style="{ '--image-ratio': pendingAspect }"
      >
        <div
          v-for="slot in pendingSlots"
          :key="slot"
          class="generated-image-pending-frame"
          aria-hidden="true"
        >
          <Sparkles :size="30" :stroke-width="1.5" />
          <span v-if="pendingSlots.length === 1">{{ generatingLabel }}</span>
        </div>
      </div>
      <span v-if="pendingSlots.length > 1" class="generated-image-pending-label">
        {{ generatingLabel }}
      </span>
    </div>
    <div v-else-if="activity.status === 'error' && errorText" class="generated-image-error">
      <Markdown :content="errorMarkdown" />
    </div>
    <div v-for="source in sources" :key="source" class="generated-image-media">
      <div class="generated-image-frame">
        <button
          type="button"
          class="generated-image-hit"
          data-chat-image
          :aria-label="previewLabel"
          @click="emit('previewImage', source)"
        >
          <img :src="resolveChatImageSrc(source)" alt="" draggable="false" />
        </button>

        <div class="generated-image-overlay">
          <PopoverRoot v-if="promptFor(source)">
            <PopoverTrigger as-child>
              <button
                type="button"
                class="overlay-icon overlay-prompt"
                :aria-label="viewPromptLabel"
                :title="viewPromptLabel"
                @click.stop
              >
                <TextQuote :size="13" :stroke-width="2.2" aria-hidden="true" />
              </button>
            </PopoverTrigger>
            <PopoverPortal>
              <PopoverContent
                class="generated-image-prompt-card"
                side="bottom"
                align="end"
                :side-offset="8"
                :collision-padding="12"
                data-tauri-drag-region="false"
                @click.stop
              >
                <header>{{ promptLabel }}</header>
                <p>{{ promptFor(source) }}</p>
              </PopoverContent>
            </PopoverPortal>
          </PopoverRoot>
          <button
            type="button"
            class="overlay-save"
            :disabled="savingSource === source"
            :aria-label="saveAsLabel"
            @click.stop="saveAs(source)"
          >
            {{ saveAsLabel }}
          </button>
          <button
            type="button"
            class="overlay-icon overlay-expand"
            :aria-label="previewLabel"
            :title="previewLabel"
            @click.stop="emit('previewImage', source)"
          >
            <Maximize2 :size="13" :stroke-width="2.2" aria-hidden="true" />
          </button>
        </div>
      </div>

      <div v-if="activity.status === 'done'" class="generated-image-actions">
        <button
          type="button"
          class="action-btn"
          :disabled="busySource === source"
          :title="editFromImageTitle"
          @click="editFull(source)"
        >
          <Paintbrush :size="13" :stroke-width="1.75" aria-hidden="true" />
          {{ editFromImageLabel }}
        </button>
        <button
          type="button"
          class="action-btn"
          :disabled="busySource === source"
          :title="selectRegionTitle"
          @click="selectingSource = source"
        >
          <Brush :size="13" :stroke-width="1.75" aria-hidden="true" />
          {{ selectRegionLabel }}
        </button>
      </div>
    </div>
    <p v-if="saveError || editError" class="generated-image-save-error" role="alert">
      {{ saveError || editError }}
    </p>
    <RegionEditor
      v-if="selectingSource"
      :source="selectingSource"
      @close="selectingSource = ''"
      @attach="emit('editFromImage', $event)"
    />
  </section>
</template>

<script setup lang="ts">
import { computed, ref } from "vue";
import { Brush, Maximize2, Paintbrush, Sparkles, TextQuote } from "@lucide/vue";
import { PopoverContent, PopoverPortal, PopoverRoot, PopoverTrigger } from "reka-ui";
import Markdown from "@/components/chat/Markdown.vue";
import RegionEditor from "./RegionEditor.vue";
import type { ToolActivity } from "@/types/chat";
import { useSettingStore } from "@/stores/setting";
import { tr } from "@/services/i18n";
import {
  generatedImagePrompt,
  parseGeneratedImageSources,
  resolveChatImageSrc,
} from "@/services/chat/localImageSrc";
import {
  prepareFullImageEdit,
  type ImageEditReferencePayload,
} from "@/services/chat/imageEditReference";
import { saveChatImage } from "@/services/chat/saveChatImage";

const props = defineProps<{
  activity: ToolActivity;
  pendingLabel?: string;
}>();
const emit = defineEmits<{
  previewImage: [source: string];
  editFromImage: [payload: ImageEditReferencePayload];
}>();

const settingStore = useSettingStore();
const savingSource = ref("");
const busySource = ref("");
const saveError = ref("");
const editError = ref("");

const selectingSource = ref("");
const sources = computed(() => parseGeneratedImageSources(props.activity.result));
const pendingSlots = computed(() => {
  const count = Number(props.activity.arguments?.n);
  const slots = Number.isFinite(count) ? Math.trunc(count) : 1;
  return Array.from({ length: Math.min(4, Math.max(1, slots)) }, (_, index) => index);
});
const pendingAspect = computed(() => {
  const size = String(props.activity.arguments?.size ?? "");
  const match = size.match(/(\d+)\s*x\s*(\d+)/i);
  const width = Number(match?.[1]);
  const height = Number(match?.[2]);
  return width && height ? width / height : 1;
});
const errorText = computed(() => {
  const result = props.activity.result?.trim();
  if (result) return result;
  return props.activity.detail?.trim() ?? "";
});
const errorMarkdown = computed(() => {
  const text = errorText.value;
  if (!text) return "";
  return text.startsWith("```") ? text : `\`\`\`\n${text}\n\`\`\``;
});
const generatingLabel = computed(
  () => props.pendingLabel ?? tr(settingStore.language, "image.generating"),
);
const previewLabel = computed(() => tr(settingStore.language, "image.preview"));
const saveAsLabel = computed(() => tr(settingStore.language, "image.saveAs"));
const viewPromptLabel = computed(() => tr(settingStore.language, "image.viewPrompt"));
const promptLabel = computed(() => tr(settingStore.language, "image.prompt"));
const editFromImageLabel = computed(() => tr(settingStore.language, "image.editFrom"));
const editFromImageTitle = computed(() => tr(settingStore.language, "image.editFromTitle"));
const selectRegionLabel = computed(() => tr(settingStore.language, "image.selectRegion"));
const selectRegionTitle = computed(() => tr(settingStore.language, "image.selectRegionTitle"));
function promptFor(source: string) {
  return generatedImagePrompt(props.activity.result, props.activity.arguments, source);
}

async function editFull(source: string) {
  if (busySource.value) return;
  busySource.value = source;
  editError.value = "";
  try {
    const payload = await prepareFullImageEdit(source);
    emit("editFromImage", payload);
  } catch (error) {
    console.error("editFromImage failed:", error);
    editError.value = tr(settingStore.language, "image.editPrepareFailed");
  } finally {
    busySource.value = "";
  }
}

async function saveAs(source: string) {
  if (savingSource.value) return;
  savingSource.value = source;
  saveError.value = "";
  try {
    const result = await saveChatImage(source);
    if (result === "failed") {
      saveError.value = tr(settingStore.language, "image.saveFailed");
    }
  } finally {
    savingSource.value = "";
  }
}
</script>

<style scoped>
.generated-image-card {
  display: flex;
  flex-flow: row wrap;
  align-items: flex-start;
  align-self: flex-start;
  gap: 10px;
  width: fit-content;
  max-width: 100%;
}
.generated-image-pending {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 10px;
  width: 460px;
  max-width: 100%;
  min-width: 0;
  margin-block: 6px;
  color: var(--peek-text);
  font-size: 14px;
  font-weight: 500;
  line-height: 1.5;
}
.generated-image-pending-frames {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  width: min(100%, max(220px, calc(min(52vh, 420px) * var(--image-ratio))));
  gap: 10px;
}
.generated-image-pending-frames.multiple {
  width: 100%;
  grid-template-columns: repeat(2, minmax(0, 1fr));
}
.generated-image-pending-frame {
  --glow: color-mix(in srgb, var(--peek-accent) 22%, transparent);
  position: relative;
  isolation: isolate;
  overflow: hidden;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 14px;
  width: 100%;
  aspect-ratio: var(--image-ratio);
  min-height: 120px;
  max-height: min(52vh, 420px);
  border-radius: 18px;
  background: color-mix(in srgb, var(--peek-text) 5%, var(--peek-surface));
  box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--peek-text) 7%, transparent);
  text-align: center;
}
.generated-image-pending-frame::before,
.generated-image-pending-frame::after {
  content: "";
  position: absolute;
  z-index: -1;
  inset: -25%;
  pointer-events: none;
}
.generated-image-pending-frame::before {
  background:
    radial-gradient(ellipse 40% 43% at 22% 28%, var(--glow), transparent),
    radial-gradient(ellipse 32% 42% at 74% 75%, var(--glow), transparent),
    radial-gradient(ellipse 40% 34% at 51% 48%, var(--peek-surface), transparent);
  animation: image-bloom 8s ease-in-out infinite alternate;
}
.generated-image-pending-frame::after {
  background: repeating-radial-gradient(
    ellipse 74% 75% at 42% 102%,
    transparent 0 8px,
    color-mix(in srgb, var(--peek-accent) 11%, transparent) 9px,
    transparent 10px
  );
  mask-image: linear-gradient(165deg, transparent 46%, black 75%, transparent 92%);
  animation: image-waves 10s ease-in-out infinite alternate;
}
.generated-image-pending-frame:nth-child(even)::before,
.generated-image-pending-frame:nth-child(even)::after {
  animation-delay: -5s;
}
.generated-image-pending-frame :deep(svg) {
  color: var(--peek-accent);
  animation: image-spark 2.4s ease-in-out infinite alternate;
}
.multiple .generated-image-pending-frame {
  min-height: 80px;
  max-height: 245px;
  border-radius: 14px;
}
.generated-image-pending-label {
  grid-row: 1;
  color: var(--peek-muted);
}
@keyframes image-bloom {
  from {
    transform: translate(-5%, -6%) rotate(-12deg);
  }
  to {
    transform: translate(7%, 4%) rotate(24deg);
  }
}
@keyframes image-waves {
  from {
    transform: translateY(4%) rotate(-9deg);
  }
  to {
    transform: translateY(-4%) rotate(12deg);
  }
}
@keyframes image-spark {
  from {
    transform: scale(0.94);
    opacity: 0.65;
  }
  to {
    transform: scale(1.06);
    opacity: 1;
  }
}
@media (prefers-reduced-motion: reduce) {
  .generated-image-pending-frame::before,
  .generated-image-pending-frame::after,
  .generated-image-pending-frame :deep(svg) {
    animation: none;
  }
}
.generated-image-error {
  max-width: 100%;
  color: var(--destructive);
  font-size: 12px;
  line-height: 1.45;
  word-break: break-word;
}
.generated-image-error :deep(p) {
  margin: 0;
}
.generated-image-media {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 6px;
  max-width: 100%;
  line-height: 0;
}
.generated-image-frame {
  position: relative;
  width: fit-content;
  max-width: min(100%, 460px);
  border: 0;
  background: transparent;
  box-shadow: none;
  transition:
    max-width 160ms ease,
    transform 160ms ease;
}
.generated-image-hit {
  display: block;
  width: fit-content;
  max-width: 100%;
  margin: 0;
  padding: 0;
  overflow: hidden;
  border: 0;
  border-radius: 14px;
  outline: none;
  box-shadow: none;
  background: transparent;
  appearance: none;
  cursor: zoom-in;
  line-height: 0;
}
.generated-image-hit img {
  display: block;
  width: auto;
  height: auto;
  max-width: 100%;
  max-height: min(52vh, 420px);
  object-fit: contain;
  border: 0;
  border-radius: 14px;
  outline: none;
  box-shadow: none;
  color-scheme: only light;
}
.generated-image-overlay {
  position: absolute;
  inset: 0;
  pointer-events: none;
}
.generated-image-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px;
  margin-top: 4px;
  line-height: 1.2;
}
.action-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 28px;
  margin: 0;
  padding: 0 8px;
  border: 0;
  border-radius: 8px;
  background: transparent;
  color: color-mix(in srgb, var(--peek-text) 58%, transparent);
  font-size: 12.5px;
  font-weight: 500;
  letter-spacing: -0.01em;
  cursor: pointer;
}
.action-btn:hover:not(:disabled) {
  background: color-mix(in srgb, var(--peek-text) 6%, transparent);
  color: var(--peek-text);
}
.action-btn:disabled {
  opacity: 0.55;
  cursor: not-allowed;
}
.action-btn.primary {
  background: color-mix(in srgb, var(--peek-accent) 10%, transparent);
  color: var(--peek-accent);
}
.action-btn.primary:hover:not(:disabled) {
  background: color-mix(in srgb, var(--peek-accent) 16%, transparent);
  color: var(--peek-accent);
}
.action-btn.primary:disabled {
  cursor: wait;
}
.action-btn.ghost {
  color: var(--peek-muted);
}
.overlay-save,
.overlay-icon {
  pointer-events: auto;
  margin: 0;
  border: 0;
  color: #fff;
  background: rgb(20 20 20 / 72%);
  backdrop-filter: blur(10px);
  cursor: pointer;
}
.overlay-save {
  position: absolute;
  left: 6px;
  bottom: 6px;
  height: 26px;
  padding: 0 10px;
  border-radius: 999px;
  font-size: 11px;
  font-weight: 500;
  letter-spacing: 0.02em;
}
.overlay-icon {
  position: absolute;
  top: 6px;
  right: 6px;
  width: 26px;
  height: 26px;
  display: grid;
  place-items: center;
  padding: 0;
  border-radius: 50%;
}
.overlay-expand {
  top: auto;
  bottom: 6px;
}
.overlay-save:hover,
.overlay-icon:hover,
.overlay-icon[data-state="open"] {
  background: rgb(20 20 20 / 86%);
}
.overlay-save:disabled {
  opacity: 0.65;
  cursor: wait;
}
.generated-image-save-error {
  margin: 0;
  color: var(--destructive);
  font-size: 12px;
  line-height: 1.4;
}
</style>

<style>
.generated-image-prompt-card {
  z-index: 80;
  width: min(360px, calc(100vw - 24px));
  max-height: min(50vh, 320px);
  overflow: auto;
  padding: 12px 14px 10px;
  border: 1px solid var(--border);
  border-radius: 12px;
  background: var(--popover);
  color: var(--popover-foreground);
  box-shadow: var(--peek-shadow, 0 10px 30px rgb(0 0 0 / 12%));
  outline: none;
}
.generated-image-prompt-card header {
  margin: 0 0 8px;
  color: var(--peek-muted);
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.02em;
}
.generated-image-prompt-card p {
  margin: 0;
  font-size: 12px;
  line-height: 1.5;
  white-space: pre-wrap;
  word-break: break-word;
}
</style>
