<template>
  <div ref="root" @wheel="onWheel" class="split-diff" :class="{ wrap: wrapLines }">
    <template v-for="(row, index) in rows" :key="index">
      <div v-if="isSkip(row)" class="split-skip">
        {{ skipLabel(row) }}
      </div>
      <div v-else class="split-row" :class="{ 'is-change': isChange(row) }">
        <div class="split-cell" :class="cellKind(row, 'left')">
          <span class="split-gutter">{{ lineNo(row.left) }}</span>
          <div class="split-clip">
            <pre class="split-code code-syntax" v-html="lineHtml(row, 'left')" />
          </div>
        </div>
        <div class="split-cell" :class="cellKind(row, 'right')">
          <span class="split-gutter">{{ lineNo(row.right) }}</span>
          <div class="split-clip">
            <pre class="split-code code-syntax" v-html="lineHtml(row, 'right')" />
          </div>
        </div>
      </div>
    </template>
    <div class="split-scroll" ref="rail" @scroll="syncScroll"><div /></div>
  </div>
</template>

<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import { storeToRefs } from "pinia";
import { inlineRangesForRow, type CodeDiffRow } from "@/services/chat/codeDiff";
import { highlightCodeLine } from "@/services/chat/highlightCodeLine";
import { tr } from "@/services/i18n";
import { useSettingStore } from "@/stores/setting";

const props = defineProps<{
  rows: CodeDiffRow[];
  wrapLines: boolean;
  language?: string;
}>();

const root = ref<HTMLElement | null>(null);
const { language: uiLanguage } = storeToRefs(useSettingStore());
let changeIndex = -1;
const rail = ref<HTMLElement>();
let observer: ResizeObserver | undefined;
let frame = 0;
function syncScroll() {
  root.value?.style.setProperty("--split-offset", String(-(rail.value?.scrollLeft ?? 0)) + "px");
}
// Both columns share the longest line's overflow, with fixed gutters.
function measure() {
  frame = 0;
  const host = root.value,
    bar = rail.value;
  if (!host || !bar) return;
  let overflow = 0;
  if (!props.wrapLines) {
    for (const clip of host.querySelectorAll<HTMLElement>(".split-clip")) {
      const code = clip.firstElementChild as HTMLElement;
      overflow = Math.max(overflow, code.offsetWidth - clip.clientWidth);
    }
  }
  const spacer = bar.firstElementChild as HTMLElement;
  spacer.style.width = "calc(100% + " + overflow + "px)";
  if (!overflow) bar.scrollLeft = 0;
  bar.hidden = !overflow;
  syncScroll();
}
function scheduleMeasure() {
  if (!frame) frame = requestAnimationFrame(measure);
}
function onWheel(event: WheelEvent) {
  const bar = rail.value;
  if (!bar || bar.hidden || event.ctrlKey) return;
  const dx = event.deltaX || (event.shiftKey ? event.deltaY : 0);
  if (!dx || (!event.shiftKey && Math.abs(dx) < Math.abs(event.deltaY))) return;
  bar.scrollLeft += dx * (event.deltaMode === 1 ? 20 : event.deltaMode === 2 ? bar.clientWidth : 1);
  event.preventDefault();
}
onMounted(() => {
  observer = new ResizeObserver(scheduleMeasure);
  if (root.value) observer.observe(root.value);
  document.fonts?.addEventListener("loadingdone", scheduleMeasure);
  scheduleMeasure();
});
watch(() => [props.rows, props.wrapLines, props.language], scheduleMeasure, { flush: "post" });
onBeforeUnmount(() => {
  observer?.disconnect();
  document.fonts?.removeEventListener("loadingdone", scheduleMeasure);
  cancelAnimationFrame(frame);
});

function isSkip(row: CodeDiffRow) {
  return row.left?.kind === "skip" || row.right?.kind === "skip";
}

function isChange(row: CodeDiffRow) {
  return row.left?.kind === "deletion" || row.right?.kind === "addition";
}

function skipLabel(row: CodeDiffRow) {
  return tr(uiLanguage.value, "diffUnmodifiedLines", {
    count: row.left?.skipped ?? row.right?.skipped ?? 0,
  });
}

function cellKind(row: CodeDiffRow, side: "left" | "right") {
  const line = row[side];
  if (!line) return "empty";
  if (line.kind === "context" || line.kind === "addition" || line.kind === "deletion") {
    return line.kind;
  }
  return "empty";
}

function lineNo(line: CodeDiffRow["left"]) {
  if (!line?.lineNumber || line.kind === "skip") return "";
  return String(line.lineNumber);
}

function parts(row: CodeDiffRow, side: "left" | "right") {
  const line = row[side];
  if (!line) return [{ text: " ", mark: false }];
  const range = inlineRangesForRow(row)[side];
  const text = line.text.length ? line.text : " ";
  if (!range) return [{ text, mark: false }];
  const segments = [
    { text: text.slice(0, range.from), mark: false },
    { text: text.slice(range.from, range.to), mark: true },
    { text: text.slice(range.to), mark: false },
  ].filter((part) => part.text.length);
  return segments.length ? segments : [{ text: " ", mark: false }];
}

function lineHtml(row: CodeDiffRow, side: "left" | "right") {
  return parts(row, side)
    .map((part) => {
      const html = highlightCodeLine(part.text, props.language);
      return part.mark ? `<span class="mark">${html}</span>` : html;
    })
    .join("");
}

/** Scroll the next added/removed hunk into view. */
function nextChange() {
  const rows = [...(root.value?.querySelectorAll(".split-row") ?? [])];
  const starts = rows.filter(
    (element, index) =>
      element.classList.contains("is-change") && !rows[index - 1]?.classList.contains("is-change"),
  );
  if (!starts.length) return;
  changeIndex = (changeIndex + 1) % starts.length;
  starts[changeIndex]?.scrollIntoView({ block: "center", inline: "nearest" });
}

watch(
  () => props.rows,
  () => {
    changeIndex = -1;
  },
);

defineExpose({ nextChange });
</script>

<style scoped>
.split-diff {
  --gutter: 48px;
  --divider: var(--peek-list-bg, var(--peek-surface));
  min-width: 0;
  display: flex;
  flex-direction: column;
  color: var(--peek-code-fg, var(--peek-text));
  font:
    400 12px/21.5px Consolas,
    "SFMono-Regular",
    "Liberation Mono",
    monospace;
  font-synthesis: none;
  tab-size: 4;
}
.split-skip {
  position: relative;
  padding: 0 7px 0 calc(var(--gutter) + 7px);
  background: linear-gradient(
    to right,
    transparent var(--gutter),
    color-mix(in srgb, var(--peek-text) 5.5%, transparent) var(--gutter)
  );
  color: var(--peek-muted);
  font: 400 12px/32px var(--peek-font-sans, sans-serif);
}
.split-skip::after {
  content: "";
  position: absolute;
  inset: 0 auto 0 50%;
  width: 1px;
  background: var(--divider);
}
.split-row {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
}
.split-cell {
  display: grid;
  grid-template-columns: var(--gutter) minmax(0, 1fr);
  min-width: 0;
}
.split-gutter {
  box-sizing: border-box;
  padding-right: 12px;
  text-align: right;
  font-variant-numeric: tabular-nums;
  color: var(--peek-code-muted, var(--peek-muted));
  user-select: none;
}
.split-scroll {
  position: sticky;
  bottom: 0;
  z-index: 1;
  overflow-x: auto;
  overflow-y: hidden;
  flex: none;
  scrollbar-width: thin;
}
.split-scroll > div {
  height: 1px;
}
.split-clip {
  overflow: clip;
  min-width: 0;
}
.split-code {
  margin: 0;
  min-width: 0;
  padding: 0 7px;
  width: max-content;
  overflow: visible;
  transform: translateX(var(--split-offset, 0px));
  font: inherit;
  white-space: pre;
}
.split-code :deep(span) {
  font-weight: 400;
}
.split-diff.wrap .split-code {
  width: auto;
  transform: none;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
.split-cell.addition {
  --change-color: #32a852;
  --change-ink: #009c39;
}
.split-cell.deletion {
  --change-color: #e44632;
  --change-ink: #c52521;
}
.split-cell:is(.addition, .deletion) {
  background: color-mix(in srgb, var(--change-color) 12%, transparent);
}
.split-cell:is(.addition, .deletion) .split-gutter {
  color: color-mix(in srgb, var(--change-ink) 82%, var(--peek-text));
  box-shadow:
    inset 4px 0 var(--change-ink),
    inset -2px 0 var(--divider);
  background: color-mix(in srgb, var(--divider) 18%, transparent);
}
.split-cell.empty .split-gutter {
  background: color-mix(in srgb, var(--peek-text) 2%, transparent);
}
.split-cell.empty .split-clip {
  background: repeating-linear-gradient(
    -45deg,
    transparent 0 5px,
    color-mix(in srgb, var(--peek-text) 10%, transparent) 5px 6px
  );
}
.split-code :deep(.mark) {
  border-radius: 3px;
  background: color-mix(in srgb, var(--change-color) 18%, transparent);
}
</style>
