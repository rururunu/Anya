<template>
  <Teleport to="body">
    <Transition name="image-lightbox">
      <div
        v-if="open"
        class="image-lightbox lightbox"
        data-tauri-drag-region="false"
        role="dialog"
        aria-modal="true"
        :aria-label="previewLabel"
        @mousedown.self="onBackdropClick"
      >
        <div class="image-lightbox-actions">
          <button
            type="button"
            class="image-lightbox-action"
            :class="{ active: paintMode }"
            :title="selectRegionTitle"
            :disabled="editBusy || !resolvedSource"
            @click="togglePaintMode"
          >
            <Brush :size="18" />
          </button>
          <button
            type="button"
            class="image-lightbox-action"
            :title="editFromTitle"
            :disabled="editBusy || paintMode"
            @click="editFromActive"
          >
            <Pencil :size="18" />
          </button>
          <button
            type="button"
            class="image-lightbox-action"
            :title="saveAsLabel"
            :disabled="saving || paintMode"
            @click="saveAs"
          >
            <Download :size="18" />
          </button>
          <button
            type="button"
            class="image-lightbox-action image-lightbox-action-close"
            :title="closeLabel"
            @click="emit('close')"
          >
            <X :size="18" />
          </button>
        </div>

        <div
          ref="stageRef"
          class="image-lightbox-stage"
          :class="{
            dragging: dragging && !paintMode,
            pannable: !paintMode && scale > 1,
            painting: paintMode,
          }"
          @wheel.prevent="onStageWheel"
          @pointerdown="onStagePointerDown"
          @pointermove="onStagePointerMove"
          @pointerup="onStagePointerUp"
          @pointercancel="onStagePointerUp"
          @dblclick="onStageDoubleClick"
        >
          <button
            v-if="canGoPrev && !paintMode"
            type="button"
            class="image-lightbox-nav image-lightbox-nav-prev"
            :title="prevLabel"
            @click.stop="goPrev"
          >
            <ChevronLeft :size="20" />
          </button>

          <div
            v-if="resolvedSource"
            class="image-lightbox-frame"
            data-chat-image
            :class="{ 'is-painting': paintMode }"
            :style="frameStyle"
          >
            <img
              ref="imageRef"
              :src="resolvedSource"
              alt=""
              draggable="false"
              @load="handleImageLoad"
            />
          </div>
          <p v-else class="image-lightbox-empty">{{ emptyLabel }}</p>

          <button
            v-if="canGoNext && !paintMode"
            type="button"
            class="image-lightbox-nav image-lightbox-nav-next"
            :title="nextLabel"
            @click.stop="goNext"
          >
            <ChevronRight :size="20" />
          </button>
        </div>

        <div class="image-lightbox-zoom">
          <button type="button" :title="zoomOutLabel" @click="zoomOut">
            <Minus :size="16" />
          </button>
          <span>{{ Math.round(scale * 100) }}%</span>
          <button type="button" :title="zoomInLabel" @click="zoomIn">
            <Plus :size="16" />
          </button>
          <button type="button" :title="fitLabel" @click="resetView">
            <Scan :size="15" />
          </button>
        </div>
      </div>
    </Transition>
  </Teleport>
  <RegionEditor
    v-if="open && paintMode"
    :source="activeSource"
    @close="paintMode = false"
    @attach="
      emit('editFromImage', $event);
      emit('close');
    "
  />
</template>

<script setup lang="ts">
import { computed, nextTick, onUnmounted, ref, watch, type CSSProperties } from "vue";
import {
  Brush,
  ChevronLeft,
  ChevronRight,
  Download,
  Minus,
  Pencil,
  Plus,
  Scan,
  X,
} from "@lucide/vue";
import RegionEditor from "./RegionEditor.vue";
import {
  prepareFullImageEdit,
  type ImageEditReferencePayload,
} from "@/services/chat/imageEditReference";
import { saveChatImage } from "@/services/chat/saveChatImage";
import { tr } from "@/services/i18n";
import { useSettingStore } from "@/stores/setting";
import { useResolvedChatImageSrc } from "@/composables/chat/useResolvedChatImageSrc";

const props = defineProps<{
  open: boolean;
  sources: string[];
  selectedSource: string;
}>();

const emit = defineEmits<{
  close: [];
  select: [source: string];
  editFromImage: [payload: ImageEditReferencePayload];
}>();

const settingStore = useSettingStore();
const stageRef = ref<HTMLElement | null>(null);
const imageRef = ref<HTMLImageElement | null>(null);
const scale = ref(1);
const offsetX = ref(0);
const offsetY = ref(0);
const dragging = ref(false);
const dragStartX = ref(0);
const dragStartY = ref(0);
const saving = ref(false);
const editBusy = ref(false);
let activePointerId: number | null = null;
let stageResizeObserver: ResizeObserver | undefined;

const paintMode = ref(false);
const activeSource = computed(() =>
  props.sources.includes(props.selectedSource) ? props.selectedSource : (props.sources[0] ?? ""),
);
const activeIndex = computed(() => props.sources.indexOf(activeSource.value));
const canGoPrev = computed(() => activeIndex.value > 0);
const canGoNext = computed(
  () => activeIndex.value >= 0 && activeIndex.value < props.sources.length - 1,
);
const { resolvedSource } = useResolvedChatImageSrc(() => activeSource.value);

const previewLabel = computed(() => tr(settingStore.language, "image.preview"));
const closeLabel = computed(() => tr(settingStore.language, "image.close"));
const zoomInLabel = computed(() => tr(settingStore.language, "image.zoomIn"));
const zoomOutLabel = computed(() => tr(settingStore.language, "image.zoomOut"));
const fitLabel = computed(() => tr(settingStore.language, "image.fit"));
const saveAsLabel = computed(() => tr(settingStore.language, "image.saveAs"));
const emptyLabel = computed(() => tr(settingStore.language, "image.empty"));
const editFromTitle = computed(() => tr(settingStore.language, "image.editFromTitle"));
const selectRegionTitle = computed(() => tr(settingStore.language, "image.selectRegionTitle"));
const prevLabel = computed(() => tr(settingStore.language, "findPrevious"));
const nextLabel = computed(() => tr(settingStore.language, "findNext"));

const frameStyle = computed<CSSProperties>(() => ({
  transform: `translate3d(${offsetX.value}px, ${offsetY.value}px, 0) scale(${scale.value})`,
}));

function stageInsets() {
  const stage = stageRef.value;
  if (!stage) return { width: 0, height: 0 };
  const style = getComputedStyle(stage);
  return {
    width:
      stage.clientWidth -
      Number.parseFloat(style.paddingLeft) -
      Number.parseFloat(style.paddingRight),
    height:
      stage.clientHeight -
      Number.parseFloat(style.paddingTop) -
      Number.parseFloat(style.paddingBottom),
  };
}

function panBounds() {
  const image = imageRef.value;
  const { width, height } = stageInsets();
  if (!image || scale.value <= 1 || width <= 0 || height <= 0) return { x: 0, y: 0 };
  return {
    x: Math.max(0, (image.offsetWidth * scale.value - width) / 2),
    y: Math.max(0, (image.offsetHeight * scale.value - height) / 2),
  };
}

function clampOffsets() {
  const bounds = panBounds();
  offsetX.value = Math.min(bounds.x, Math.max(-bounds.x, offsetX.value));
  offsetY.value = Math.min(bounds.y, Math.max(-bounds.y, offsetY.value));
}

function setScale(next: number) {
  scale.value = Math.min(8, Math.max(0.1, next));
  if (scale.value <= 1) {
    offsetX.value = 0;
    offsetY.value = 0;
  } else {
    void nextTick(clampOffsets);
  }
}

function zoomIn() {
  setScale(scale.value + 0.25);
}
function zoomOut() {
  setScale(scale.value - 0.25);
}
function resetView() {
  scale.value = 1;
  offsetX.value = 0;
  offsetY.value = 0;
  dragging.value = false;
  activePointerId = null;
}
function toggleZoom() {
  if (scale.value === 1) setScale(2);
  else resetView();
}

function onStageWheel(event: WheelEvent) {
  setScale(scale.value + (event.deltaY < 0 ? 0.12 : -0.12));
}

function onStagePointerDown(event: PointerEvent) {
  startDrag(event);
}

function onStagePointerMove(event: PointerEvent) {
  moveDrag(event);
}

function onStagePointerUp(event: PointerEvent) {
  endDrag(event);
}

function onStageDoubleClick() {
  if (paintMode.value) return;
  toggleZoom();
}

function startDrag(event: PointerEvent) {
  if (!resolvedSource.value || event.button !== 0 || scale.value <= 1) return;
  event.preventDefault();
  dragging.value = true;
  activePointerId = event.pointerId;
  dragStartX.value = event.clientX - offsetX.value;
  dragStartY.value = event.clientY - offsetY.value;
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
}

function moveDrag(event: PointerEvent) {
  if (!dragging.value || event.pointerId !== activePointerId) return;
  event.preventDefault();
  offsetX.value = event.clientX - dragStartX.value;
  offsetY.value = event.clientY - dragStartY.value;
  clampOffsets();
}

function endDrag(event: PointerEvent) {
  if (event.pointerId !== activePointerId) return;
  const target = event.currentTarget as HTMLElement;
  if (target.hasPointerCapture(event.pointerId)) target.releasePointerCapture(event.pointerId);
  dragging.value = false;
  activePointerId = null;
  clampOffsets();
}

function handleImageLoad() {
  resetView();
  void nextTick(clampOffsets);
}

function goPrev() {
  const index = activeIndex.value;
  if (index <= 0) return;
  emit("select", props.sources[index - 1]!);
}

function goNext() {
  const index = activeIndex.value;
  if (index < 0 || index >= props.sources.length - 1) return;
  emit("select", props.sources[index + 1]!);
}

async function saveAs() {
  if (!activeSource.value || saving.value) return;
  saving.value = true;
  try {
    await saveChatImage(activeSource.value);
  } finally {
    saving.value = false;
  }
}

async function editFromActive() {
  if (!activeSource.value || editBusy.value) return;
  editBusy.value = true;
  try {
    const payload = await prepareFullImageEdit(activeSource.value);
    emit("editFromImage", payload);
    emit("close");
  } catch (error) {
    console.error("editFromImage failed:", error);
  } finally {
    editBusy.value = false;
  }
}

function togglePaintMode() {
  paintMode.value = true;
}
function cancelPaintMode() {
  paintMode.value = false;
}
function onBackdropClick() {
  if (paintMode.value) {
    cancelPaintMode();
    return;
  }
  emit("close");
}

function onKeydown(event: KeyboardEvent) {
  if (!props.open) return;
  if (event.key === "Escape") {
    event.preventDefault();
    if (paintMode.value) {
      cancelPaintMode();
      return;
    }
    emit("close");
    return;
  }
  if (paintMode.value) return;
  if (event.key === "ArrowLeft") {
    event.preventDefault();
    goPrev();
    return;
  }
  if (event.key === "ArrowRight") {
    event.preventDefault();
    goNext();
  }
}

watch(
  () => props.open,
  (isOpen) => {
    if (isOpen) {
      resetView();
      window.addEventListener("keydown", onKeydown);
      if (stageRef.value) {
        stageResizeObserver?.disconnect();
        stageResizeObserver = new ResizeObserver(() => {
          clampOffsets();
        });
        stageResizeObserver.observe(stageRef.value);
      }
      return;
    }
    cancelPaintMode();
    window.removeEventListener("keydown", onKeydown);
    stageResizeObserver?.disconnect();
    stageResizeObserver = undefined;
  },
  { immediate: true },
);

watch(activeSource, () => {
  cancelPaintMode();
  resetView();
});

onUnmounted(() => {
  window.removeEventListener("keydown", onKeydown);
  stageResizeObserver?.disconnect();
});
</script>

<style scoped>
.image-lightbox {
  position: fixed;
  inset: 0;
  z-index: 80;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  /* Opt out of Chromium forced-dark so zoomed photos keep true colors. */
  color-scheme: only light;
  background: color-mix(in srgb, var(--peek-bg) 6%, rgb(0 0 0 / 78%));
  backdrop-filter: blur(2px);
  user-select: none;
  touch-action: none;
}

.image-lightbox-actions {
  position: absolute;
  top: 18px;
  right: 18px;
  z-index: 2;
  display: flex;
  align-items: center;
  gap: 10px;
}

.image-lightbox-action {
  width: 40px;
  height: 40px;
  display: grid;
  place-items: center;
  padding: 0;
  border: 1px solid var(--peek-border);
  border-radius: 50%;
  background: var(--peek-surface);
  color: var(--peek-text);
  cursor: pointer;
  box-shadow: 0 8px 28px color-mix(in srgb, #000 24%, transparent);
  transition:
    background-color var(--motion-fast, 110ms) var(--motion-ease-out, ease),
    color var(--motion-fast, 110ms) var(--motion-ease-out, ease),
    transform var(--motion-instant, 80ms) var(--motion-ease-out, ease),
    border-color var(--motion-fast, 110ms) var(--motion-ease-out, ease);
}

.image-lightbox-action:hover {
  background: var(--peek-hover-bg);
}

.image-lightbox-action.active {
  color: var(--peek-accent);
  border-color: color-mix(in srgb, var(--peek-accent) 45%, var(--peek-border));
  background: color-mix(in srgb, var(--peek-accent) 12%, var(--peek-surface));
}

.image-lightbox-action:active:not(:disabled) {
  transform: scale(0.96);
}

.image-lightbox-action:disabled {
  opacity: 0.55;
  cursor: wait;
}

.image-lightbox-action-close:hover {
  color: var(--peek-primary-foreground, #fff);
  background: var(--peek-danger);
  border-color: color-mix(in srgb, var(--peek-danger) 72%, var(--peek-border));
}

.image-lightbox-stage {
  box-sizing: border-box;
  flex: 1;
  min-height: 0;
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 56px 72px 72px;
  overflow: hidden;
  cursor: default;
}

.image-lightbox-stage.pannable {
  cursor: grab;
}

.image-lightbox-stage.dragging {
  cursor: grabbing;
}

.image-lightbox-stage.painting {
  cursor: crosshair;
}

.image-lightbox-frame {
  position: relative;
  display: inline-flex;
  max-width: min(calc(100vw - 144px), 960px);
  max-height: calc(100vh - 132px);
  transform-origin: center center;
  transition: transform 100ms ease-out;
  will-change: transform;
}

.image-lightbox-stage.dragging .image-lightbox-frame {
  transition: none;
}

.image-lightbox-frame img {
  display: block;
  width: auto;
  height: auto;
  max-width: min(calc(100vw - 144px), 960px);
  max-height: calc(100vh - 132px);
  object-fit: contain;
  pointer-events: none;
  color-scheme: only light;
}

.image-lightbox-empty {
  margin: 0;
  color: var(--peek-faint);
  font-size: 13px;
}

.image-lightbox-nav {
  position: absolute;
  top: 50%;
  z-index: 1;
  width: 40px;
  height: 40px;
  display: grid;
  place-items: center;
  padding: 0;
  border: 1px solid var(--peek-border);
  border-radius: 50%;
  background: color-mix(in srgb, var(--peek-surface) 92%, transparent);
  color: var(--peek-text);
  cursor: pointer;
  transform: translateY(-50%);
  box-shadow: 0 8px 28px color-mix(in srgb, #000 20%, transparent);
}

.image-lightbox-nav:hover {
  background: var(--peek-hover-bg);
}

.image-lightbox-nav-prev {
  left: 20px;
}

.image-lightbox-nav-next {
  right: 20px;
}

.image-lightbox-zoom {
  position: absolute;
  left: 50%;
  bottom: 24px;
  z-index: 2;
  transform: translateX(-50%);
  border: 1px solid var(--peek-border);
  border-radius: 999px;
  background: var(--peek-surface);
  color: var(--peek-text);
  box-shadow: 0 8px 28px color-mix(in srgb, #000 24%, transparent);
}

.image-lightbox-zoom {
  display: flex;
  align-items: center;
  gap: 2px;
  min-width: 156px;
  padding: 6px 10px;
}

.image-lightbox-zoom button {
  width: 32px;
  height: 32px;
  display: grid;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--peek-muted);
  cursor: pointer;
}

.image-lightbox-zoom button:hover {
  color: var(--peek-text);
  background: var(--peek-hover-bg);
}

.image-lightbox-zoom span {
  flex: 1;
  min-width: 52px;
  text-align: center;
  font-size: 12px;
  font-weight: 600;
  color: var(--peek-text);
}

.image-lightbox-enter-active,
.image-lightbox-leave-active {
  transition: opacity 180ms ease;
}

.image-lightbox-enter-from,
.image-lightbox-leave-to {
  opacity: 0;
}

@media (max-width: 720px) {
  .image-lightbox-stage {
    padding: 52px 16px 68px;
  }

  .image-lightbox-frame,
  .image-lightbox-frame img {
    max-width: calc(100vw - 32px);
    max-height: calc(100vh - 120px);
  }

  .image-lightbox-nav-prev {
    left: 10px;
  }

  .image-lightbox-nav-next {
    right: 10px;
  }
}
</style>
