<template>
  <nav
    ref="layer"
    class="message-history"
    :aria-label="tr(language, 'userMessageNav')"
    @focusout="onFocusOut"
    @keydown.esc="dismissFromKeyboard"
  >
    <div
      ref="rail"
      class="message-preview-rail"
      @scroll.passive="positionCard"
      @pointerleave="scheduleClose"
      @wheel="onWheel"
      @keydown="navigate"
    >
      <div class="message-preview-track">
        <button
          v-for="(entry, index) in entries"
          :key="entry.message.id"
          type="button"
          class="message-preview-mark"
          :data-preview-id="entry.message.id"
          :data-distance="markDistance(index)"
          :tabindex="entry.message.id === tabStop ? 0 : -1"
          :aria-label="markLabel(index) + ' · ' + entry.title"
          :aria-current="entry.message.id === activeId ? 'location' : undefined"
          @pointerenter="onPointerEnter($event, entry.message.id)"
          @focus="show(entry.message.id)"
          @click="jump(entry.message.id)"
        >
          <span class="mark-line" aria-hidden="true" />
        </button>
      </div>
    </div>
    <Transition name="preview-card">
      <div
        v-if="preview"
        ref="card"
        class="message-preview-card"
        :style="{ translate: '0 ' + cardTop + 'px' }"
        @pointerenter="cancelClose"
        @pointerleave="scheduleClose"
      >
        <button
          type="button"
          class="preview-jump"
          :aria-label="markLabel(previewIndex)"
          @click="jump(preview.message.id)"
        >
          <span class="preview-title">{{ preview.title }}</span>
          <span v-if="reply" class="preview-reply">{{ reply }}</span>
        </button>
        <slot name="actions" :message="preview.message" />
      </div>
    </Transition>
  </nav>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch, watchPostEffect } from "vue";
import { useResizeObserver } from "@vueuse/core";
import { tr } from "@/services/i18n";
import type { ChatMessage } from "@/types/chat";

const props = defineProps<{
  messages: ChatMessage[];
  activeId: string;
  language: Parameters<typeof tr>[0];
  messageTitle: (message: ChatMessage, limit: number) => string;
  replySummary: (id: string) => string;
}>();
const emit = defineEmits<{ jump: [id: string]; wheelList: [event: WheelEvent] }>();

const layer = ref<HTMLElement | null>(null);
const rail = ref<HTMLElement | null>(null);
const card = ref<HTMLElement | null>(null);
const cardTop = ref(0);
const previewId = ref("");
const pointedId = ref("");
let openTimer: number | undefined;
let closeTimer: number | undefined;

function markLabel(index: number) {
  return tr(props.language, "jumpMessage", { count: index + 1 });
}
const entries = computed(() =>
  props.messages.map((message, index) => {
    const title = props.messageTitle(message, 160) || markLabel(index);
    return { message, title };
  }),
);
const activeIndex = computed(() =>
  entries.value.findIndex((entry) => entry.message.id === props.activeId),
);
const previewIndex = computed(() =>
  previewId.value ? entries.value.findIndex((entry) => entry.message.id === previewId.value) : -1,
);
const preview = computed(() => entries.value[previewIndex.value]);
const reply = computed(() => (preview.value ? props.replySummary(preview.value.message.id) : ""));
const pointedIndex = computed(() =>
  props.messages.findIndex((message) => message.id === pointedId.value),
);
const tabStop = computed(
  () => preview.value?.message.id ?? entries.value[Math.max(0, activeIndex.value)]?.message.id,
);

function markDistance(index: number) {
  const distance = Math.abs(pointedIndex.value - index);
  return pointedIndex.value >= 0 && distance <= 3 ? distance : undefined;
}

function markAt(index: number) {
  return rail.value?.querySelector<HTMLButtonElement>(
    `[data-preview-id="${CSS.escape(entries.value[index]?.message.id ?? "")}"]`,
  );
}
function revealMark(mark: HTMLElement) {
  const viewport = rail.value;
  if (!viewport) return;
  const top = mark.offsetTop;
  if (top < viewport.scrollTop) viewport.scrollTop = top;
  else if (top + mark.offsetHeight > viewport.scrollTop + viewport.clientHeight)
    viewport.scrollTop = top + mark.offsetHeight - viewport.clientHeight;
}
function positionCard() {
  const mark = preview.value && markAt(previewIndex.value);
  if (!mark || !card.value || !layer.value || !rail.value) return;
  const rect = mark.getBoundingClientRect();
  const viewport = rail.value.getBoundingClientRect();
  if (rect.bottom <= viewport.top || rect.top >= viewport.bottom) {
    close();
    return;
  }
  // Keep the anchor in the card's coordinate system at every workbench zoom level.
  const center =
    rail.value.offsetTop + mark.offsetTop + mark.offsetHeight / 2 - rail.value.scrollTop;
  cardTop.value = Math.max(
    0,
    Math.min(
      center - card.value.offsetHeight / 2,
      layer.value.clientHeight - card.value.offsetHeight,
    ),
  );
}
function syncLayout() {
  if (preview.value) positionCard();
  else if (!rail.value?.matches(":hover")) {
    const mark = markAt(activeIndex.value);
    if (mark) revealMark(mark);
  }
}
watchPostEffect(syncLayout);
useResizeObserver([layer, rail, card], syncLayout);

function cancelClose() {
  window.clearTimeout(closeTimer);
}
function close() {
  cancelClose();
  window.clearTimeout(openTimer);
  pointedId.value = "";
  previewId.value = "";
}
function scheduleClose() {
  cancelClose();
  window.clearTimeout(openTimer);
  if (layer.value?.querySelector(":focus-visible")) return;
  if (!preview.value) {
    pointedId.value = "";
    return;
  }
  closeTimer = window.setTimeout(close, 120);
}
function onFocusOut(event: FocusEvent) {
  if (!(event.relatedTarget instanceof Node) || !layer.value?.contains(event.relatedTarget))
    close();
}
function show(id: string) {
  cancelClose();
  window.clearTimeout(openTimer);
  pointedId.value = id;
  previewId.value = id;
}
function onPointerEnter(event: PointerEvent, id: string) {
  if (event.pointerType === "touch") return;
  cancelClose();
  window.clearTimeout(openTimer);
  pointedId.value = id;
  if (previewId.value !== id) openTimer = window.setTimeout(() => show(id), 150);
}
function jump(id: string) {
  if (card.value?.contains(document.activeElement))
    markAt(previewIndex.value)?.focus({ preventScroll: true });
  close();
  emit("jump", id);
}
function dismissFromKeyboard(event: KeyboardEvent) {
  if (!preview.value) return;
  event.stopPropagation();
  markAt(previewIndex.value)?.focus({ preventScroll: true });
  close();
}
function navigate(event: KeyboardEvent) {
  const index = entries.value.findIndex(
    (entry) => entry.message.id === (event.target as HTMLElement).dataset.previewId,
  );
  if (index < 0) return;
  const last = entries.value.length - 1;
  const targets: Record<string, number> = {
    ArrowUp: Math.max(0, index - 1),
    ArrowDown: Math.min(last, index + 1),
    Home: 0,
    End: last,
  };
  const next = targets[event.key];
  if (next === undefined) return;
  event.preventDefault();
  const mark = markAt(next);
  if (!mark) return;
  revealMark(mark);
  mark.focus({ preventScroll: true });
  emit("jump", entries.value[next].message.id);
}
function onWheel(event: WheelEvent) {
  if (event.ctrlKey || !rail.value || rail.value.scrollHeight > rail.value.clientHeight) return;
  emit("wheelList", event);
}
watch(
  () => props.messages,
  () => {
    if (pointedId.value && pointedIndex.value < 0) close();
  },
);
onBeforeUnmount(() => {
  window.clearTimeout(openTimer);
  cancelClose();
});
</script>

<style scoped>
.message-history {
  --mark-step: 10px;
  --rail-ease: cubic-bezier(0.2, 0.8, 0.2, 1);
  position: absolute;
  z-index: 6;
  inset: var(--history-top, 12px) 8px var(--history-bottom, 12px) var(--history-left);
  display: flex;
  align-items: center;
  pointer-events: none;
}
.message-preview-rail {
  width: var(--history-hit-width);
  max-height: min(100%, 70vh, 40rem);
  overflow: hidden auto;
  overscroll-behavior: contain;
  scrollbar-width: none;
  pointer-events: auto;
}
.message-preview-track {
  position: relative;
}
.message-preview-mark {
  display: flex;
  align-items: center;
  width: 100%;
  height: var(--mark-step);
  padding: 0;
  border: 0;
  border-radius: 4px;
  background: transparent;
  cursor: pointer;
}
.message-preview-mark:focus-visible,
.preview-jump:focus-visible {
  outline: 1px solid var(--peek-muted);
  outline-offset: -1px;
}
.mark-line {
  width: 26px;
  height: 2px;
  border-radius: 2px;
  background: var(--peek-text);
  opacity: 0.3;
  transform-origin: left center;
  transform: scaleX(var(--mark-scale, 0.23));
  transition:
    transform 160ms cubic-bezier(0.18, 0.9, 0.32, 1.06),
    opacity 120ms ease-out;
}
.message-preview-mark[aria-current] .mark-line {
  opacity: 0.75;
}
.message-preview-mark[data-distance="3"] .mark-line {
  --mark-scale: 0.38;
}
.message-preview-mark[data-distance="2"] .mark-line {
  --mark-scale: 0.54;
}
.message-preview-mark[data-distance="1"] .mark-line {
  --mark-scale: 0.77;
}
.message-preview-mark[data-distance="0"] .mark-line {
  --mark-scale: 1;
  opacity: 1;
}
.message-preview-card {
  position: absolute;
  top: 0;
  left: var(--history-hit-width);
  display: flex;
  align-items: flex-start;
  gap: 6px;
  width: min(320px, calc(100% - var(--history-hit-width)));
  max-height: 100%;
  overflow: hidden;
  box-sizing: border-box;
  padding: 10px;
  border: 1px solid var(--peek-border);
  border-radius: 12px;
  background: var(--peek-list-bg, Canvas);
  color: var(--peek-text);
  box-shadow: var(--peek-elev-md);
  pointer-events: auto;
  transform-origin: left center;
  transition:
    translate 160ms var(--rail-ease),
    opacity 110ms ease-out,
    transform 140ms var(--rail-ease);
}
.preview-card-enter-from,
.preview-card-leave-to {
  opacity: 0;
  transform: translateX(-3px) scale(0.985);
}
.preview-card-enter-active {
  transition-property: opacity, transform;
}
.preview-card-leave-active {
  pointer-events: none;
}
.preview-jump {
  flex: 1;
  min-width: 0;
  display: grid;
  gap: 4px;
  padding: 1px 2px;
  border: 0;
  background: transparent;
  color: inherit;
  font: inherit;
  text-align: start;
  cursor: pointer;
}
.preview-title,
.preview-reply {
  display: -webkit-box;
  -webkit-box-orient: vertical;
  overflow: hidden;
  overflow-wrap: anywhere;
}
.preview-title {
  -webkit-line-clamp: 2;
  font-size: 13px;
  font-weight: 600;
  line-height: 1.45;
}
.preview-reply {
  -webkit-line-clamp: 2;
  color: var(--peek-muted);
  font-size: 12px;
  line-height: 1.5;
}
@media (pointer: coarse) {
  .message-history {
    --mark-step: 26px;
  }
}
@media (prefers-reduced-motion: reduce) {
  .message-preview-card,
  .mark-line {
    transition: none;
  }
}
</style>
