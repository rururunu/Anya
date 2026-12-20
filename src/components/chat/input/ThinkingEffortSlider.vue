<template>
  <div
    class="thinking-effort-panel"
    :class="inline ? 'inline' : 'command-list'"
    :style="sliderStyle"
    data-tauri-drag-region="false"
    @wheel="onWheel"
  >
    <span v-if="inline" class="thinking-slider-title">{{ title }}</span>
    <div v-else class="thinking-slider-heading">
      <strong class="thinking-level">{{ previewLabel }}</strong>
      <div v-if="$slots.headingAction" class="thinking-action">
        <slot name="headingAction" />
      </div>
      <slot name="model" />
    </div>
    <div
      class="thinking-slider-hit"
      role="slider"
      :aria-label="title"
      :aria-valuemin="0"
      :aria-valuemax="maxIndex"
      :aria-valuenow="index"
      :aria-valuetext="currentLabel"
      tabindex="0"
      @keydown="onKeydown"
      @pointerdown.stop.prevent="onPointerDown"
      @pointermove="onPointerMove"
      @pointerleave="hoverIndex = null"
      @pointerup="onPointerUp"
      @pointercancel="onPointerUp"
    >
      <div class="thinking-slider-track">
        <div class="thinking-slider-fill" />
        <div class="thinking-slider-positions">
          <span
            v-for="(_, tickIndex) in options"
            :key="tickIndex"
            class="thinking-slider-stop"
            :class="{ reached: tickIndex <= index, preview: hoverIndex === tickIndex }"
            :style="{ left: tickLeft(tickIndex) }"
          />
          <div class="thinking-slider-thumb" :class="{ dragging }" />
        </div>
      </div>
    </div>
    <span v-if="inline" class="thinking-slider-value">{{ currentLabel }}</span>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from "vue";

const props = defineProps<{
  options: Array<{ id: string; label: string }>;
  selectedId: string;
  title: string;
  /**
   * Embedded inside another list (e.g. under the current model in the model picker):
   * no panel chrome, title + value on one line, and the wheel scrolls the list instead.
   */
  inline?: boolean;
}>();

const emit = defineEmits<{
  select: [id: string];
}>();

const dragging = ref(false);
const dragIndex = ref(0);
const hoverIndex = ref<number | null>(null);

const index = computed(() => {
  if (dragging.value) return dragIndex.value;
  const found = props.options.findIndex((option) => option.id === props.selectedId);
  return found >= 0 ? found : 0;
});

const maxIndex = computed(() => Math.max(props.options.length - 1, 0));

const currentLabel = computed(() => props.options[index.value]?.label ?? "");

const previewLabel = computed(() =>
  hoverIndex.value === null || dragging.value
    ? currentLabel.value
    : (props.options[hoverIndex.value]?.label ?? currentLabel.value),
);

const sliderStyle = computed(() => ({
  "--index": String(index.value),
  "--max": String(Math.max(maxIndex.value, 1)),
}));

function tickLeft(tickIndex: number) {
  if (maxIndex.value <= 0) {
    return "0%";
  }
  return `${(tickIndex / maxIndex.value) * 100}%`;
}

function selectIndex(next: number) {
  const clamped = Math.max(0, Math.min(maxIndex.value, next));
  const option = props.options[clamped];
  if (option && option.id !== props.selectedId) {
    emit("select", option.id);
  }
}

function indexFromClientX(event: PointerEvent) {
  const hit = event.currentTarget as HTMLElement | null;
  if (!hit || props.options.length <= 1) {
    return 0;
  }
  const rect = (
    hit.querySelector<HTMLElement>(".thinking-slider-positions") ?? hit
  ).getBoundingClientRect();
  const ratio = rect.width <= 0 ? 0 : (event.clientX - rect.left) / rect.width;
  return Math.round(Math.min(1, Math.max(0, ratio)) * maxIndex.value);
}

function onPointerDown(event: PointerEvent) {
  if (event.button !== 0) {
    return;
  }
  hoverIndex.value = null;
  dragIndex.value = indexFromClientX(event);
  dragging.value = true;
  const hit = event.currentTarget as HTMLElement;
  hit.focus({ preventScroll: true });
  hit.setPointerCapture(event.pointerId);
}

function onPointerMove(event: PointerEvent) {
  if (!dragging.value) {
    if (!props.inline && event.pointerType === "mouse") {
      hoverIndex.value = indexFromClientX(event);
    }
    return;
  }
  dragIndex.value = indexFromClientX(event);
}

function onPointerUp(event: PointerEvent) {
  if (!dragging.value) return;
  const selected = dragIndex.value;
  dragging.value = false;
  if (event.type !== "pointercancel") selectIndex(selected);
  const hit = event.currentTarget as HTMLElement | null;
  if (hit?.hasPointerCapture(event.pointerId)) {
    hit.releasePointerCapture(event.pointerId);
  }
}

function onWheel(event: WheelEvent) {
  if (props.inline || maxIndex.value <= 0) {
    return;
  }
  event.preventDefault();
  const delta = event.deltaY === 0 ? event.deltaX : event.deltaY;
  if (delta === 0) {
    return;
  }
  selectIndex(index.value + (delta < 0 ? 1 : -1));
}

function onKeydown(event: KeyboardEvent) {
  hoverIndex.value = null;
  const next =
    event.key === "Home"
      ? 0
      : event.key === "End"
        ? maxIndex.value
        : event.key === "ArrowRight" || event.key === "ArrowUp"
          ? index.value + 1
          : event.key === "ArrowLeft" || event.key === "ArrowDown"
            ? index.value - 1
            : null;
  if (next === null) return;
  event.preventDefault();
  event.stopPropagation();
  selectIndex(next);
}
</script>

<style scoped>
.thinking-effort-panel {
  --index: 0;
  --max: 1;
  --command-row-height: 44px;
  box-sizing: border-box;
  width: min(var(--chip-picker-width, 220px), 100%);
  max-width: 240px;
  padding: 10px 12px 12px;
  border-bottom: 1px solid var(--peek-border);
  background: var(--peek-list-bg);
  outline: none;
}

/* Inline: one compact row  [title] [========track========] [value]  matching list rows. */
.thinking-effort-panel.inline {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  max-width: none;
  height: 30px;
  padding: 0 14px 0 33px;
  border-bottom: 0;
  background: transparent;
}

.thinking-slider-value {
  margin-bottom: 8px;
  font-size: 13px;
  font-weight: 500;
  line-height: 16px;
  color: var(--peek-text);
}

.thinking-slider-title {
  flex: none;
  font-size: 11px;
  line-height: 14px;
  color: var(--peek-muted);
  white-space: nowrap;
}

.inline .thinking-slider-hit {
  flex: 1;
  min-width: 0;
}

.inline .thinking-slider-value {
  flex: none;
  min-width: 2.5em;
  margin: 0;
  font-size: 11px;
  line-height: 14px;
  text-align: right;
  font-variant-numeric: tabular-nums;
}

.thinking-slider-hit {
  height: 18px;
  display: flex;
  align-items: center;
  cursor: pointer;
  touch-action: none;
  user-select: none;
}

.thinking-slider-track {
  position: relative;
  width: 100%;
  height: 3px;
  border-radius: 99px;
  background: color-mix(in srgb, var(--peek-text) 12%, transparent);
}
.thinking-slider-positions {
  position: absolute;
  inset: 0;
}

.thinking-slider-fill {
  position: absolute;
  top: 0;
  bottom: 0;
  left: 0;
  width: 100%;
  border-radius: inherit;
  background: color-mix(in srgb, var(--peek-text) 48%, transparent);
  transform: scaleX(calc(var(--index) / var(--max)));
  transform-origin: left center;
  transition: transform 140ms cubic-bezier(0.2, 0.8, 0.2, 1);
  pointer-events: none;
}

.thinking-slider-stop {
  position: absolute;
  top: 50%;
  width: 3px;
  height: 3px;
  border-radius: 50%;
  background: color-mix(in srgb, var(--peek-text) 28%, transparent);
  transform: translate(-50%, -50%);
  pointer-events: none;
}

.thinking-slider-stop.reached {
  background: color-mix(in srgb, var(--peek-surface) 70%, var(--peek-text));
}

.thinking-slider-thumb {
  position: absolute;
  top: 50%;
  left: calc(var(--index) / var(--max) * 100%);
  z-index: 1;
  width: 12px;
  height: 12px;
  border-radius: 50%;
  background: var(--peek-text);
  transform: translate(-50%, -50%);
  transition: left 140ms cubic-bezier(0.2, 0.8, 0.2, 1);
  pointer-events: none;
}

.thinking-slider-hit:hover .thinking-slider-thumb,
.thinking-slider-thumb.dragging {
  transform: translate(-50%, -50%) scale(1.08);
}

.thinking-slider-thumb.dragging,
.thinking-slider-hit:has(.dragging) .thinking-slider-fill {
  transition: none;
}

.thinking-effort-panel:not(.inline) {
  --thinking-color: var(--peek-accent);
  --rail-inset: 13px;
  max-width: none;
}

.thinking-slider-heading {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
  align-items: center;
  row-gap: 2px;
  margin-bottom: 8px;
  text-align: center;
}

.thinking-level {
  grid-column: 2;
  max-width: 11em;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 15px;
  line-height: 20px;
  font-weight: 600;
  color: var(--thinking-color);
}

.thinking-action {
  grid-column: 3;
  justify-self: end;
  display: flex;
  align-items: center;
}

.thinking-effort-panel:not(.inline) .thinking-slider-hit {
  height: 36px;
}

.thinking-effort-panel:not(.inline) .thinking-slider-track {
  height: 26px;
  background: color-mix(in srgb, var(--peek-text) 10%, var(--peek-surface));
  box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--peek-text) 5%, transparent);
}

.thinking-effort-panel:not(.inline) .thinking-slider-positions {
  inset-inline: var(--rail-inset);
}

.thinking-effort-panel:not(.inline) .thinking-slider-fill {
  width: calc(var(--rail-inset) + (100% - 2 * var(--rail-inset)) * var(--index) / var(--max));
  border-radius: 99px 0 0 99px;
  transform: none;
  background: var(--thinking-color);
  transition: width 140ms cubic-bezier(0.2, 0.8, 0.2, 1);
}

.thinking-effort-panel:not(.inline) .thinking-slider-stop {
  width: 5px;
  height: 5px;
  background: color-mix(in srgb, var(--peek-text) 32%, transparent);
  transition: scale 120ms ease;
  transform-origin: 0 0;
}

.thinking-effort-panel:not(.inline) .thinking-slider-stop.reached {
  background: color-mix(in srgb, var(--peek-accent-fg) 65%, transparent);
}

.thinking-slider-stop.preview {
  scale: 1.65;
}

.thinking-effort-panel:not(.inline) .thinking-slider-thumb {
  box-sizing: border-box;
  width: 29px;
  height: 29px;
  background: #fff;
  border: 1px solid rgb(0 0 0 / 9%);
  box-shadow: 0 1px 4px rgb(0 0 0 / 15%);
}

.thinking-effort-panel:not(.inline) .thinking-slider-hit:has(.dragging) .thinking-slider-fill {
  transition: none;
}

.thinking-slider-hit:focus-visible {
  outline: none;
}
.thinking-slider-hit:focus-visible .thinking-slider-thumb {
  outline: 2px solid var(--peek-accent);
  outline-offset: 2px;
}

@media (prefers-reduced-motion: reduce) {
  .thinking-effort-panel .thinking-slider-hit .thinking-slider-fill,
  .thinking-effort-panel .thinking-slider-hit .thinking-slider-stop,
  .thinking-slider-thumb {
    transition: none;
  }
}
</style>
