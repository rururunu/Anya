<template>
  <Teleport to="body">
    <dialog
      ref="dialog"
      @cancel.prevent="close"
      @keydown.stop="key"
      :aria-label="t('局部重绘', 'Region editor')"
    >
      <header>
        <strong>{{ t("局部重绘", "Region editor") }}</strong>
        <button @click="zoom(-0.25)" :title="t('缩小', 'Zoom out')"><Minus /></button>
        <button @click="fit" :title="t('适应窗口', 'Fit')">
          {{ Math.round(scale * 100) }}%
          <Scan />
        </button>
        <button @click="zoom(0.25)" :title="t('放大', 'Zoom in')"><Plus /></button>
        <button :disabled="busy" @click="close" :title="t('关闭', 'Close')"><X /></button>
      </header>
      <div class="viewport" @wheel.prevent="wheel">
        <div
          class="frame"
          :style="{ transform: 'translate(' + dx + 'px,' + dy + 'px) scale(' + scale + ')' }"
        >
          <img
            ref="base"
            :src="src"
            draggable="false"
            @load="init"
            @error="error = t('无法读取原图', 'Cannot load image')"
          />
          <img
            v-if="result && !before"
            class="after"
            :src="resolveChatImageSrc(result)"
            draggable="false"
          />
          <canvas
            ref="canvas"
            :class="{ pan: pan || result }"
            :style="{ opacity: result ? 0 : 0.48 }"
            @pointerdown="down"
            @pointermove="move"
            @pointerup="end"
            @pointercancel="end"
            @lostpointercapture="end"
            @pointerleave="cursor = false"
          />
          <i
            v-if="cursor && !pan && !result && !busy"
            :style="{ width: diameter + '%', left: cx + '%', top: cy + '%' }"
          ></i>
        </div>
      </div>
      <footer>
        <p v-if="error" role="alert">{{ error }}</p>
        <template v-if="result">
          <div class="bar">
            <button :class="{ active: before }" @click="before = true">
              {{ t("原图", "Before") }}
            </button>
            <button :class="{ active: !before }" @click="before = false">
              {{ t("重绘后", "After") }}
            </button>
            <button
              @click="
                result = '';
                before = false;
              "
            >
              {{ t("返回编辑", "Edit selection") }}
            </button>
            <button @click="save">
              <Download />
              {{ t("另存为", "Save as") }}
            </button>
            <button class="primary" @click="attach">{{ t("带回聊天", "Use in chat") }}</button>
          </div>
        </template>
        <template v-else>
          <fieldset :disabled="busy || !src">
            <div class="bar">
              <button
                v-for="tool in tools"
                :key="tool.id"
                :aria-pressed="mode === tool.id"
                :title="tool.label"
                @click="mode = tool.id"
              >
                <component :is="tool.icon" />
              </button>
              <input
                type="range"
                v-model.number="diameter"
                min=".2"
                max="25"
                step=".1"
                :aria-label="t('画笔大小', 'Brush size')"
              />
              <button :disabled="!history.length" @click="undo" :title="t('撤销', 'Undo')">
                <Undo2 />
              </button>
              <button :disabled="!future.length" @click="redo" :title="t('重做', 'Redo')">
                <Redo2 />
              </button>
              <button :disabled="!history.length" @click="clear" :title="t('清除', 'Clear')">
                <Trash2 />
              </button>
            </div>
            <div class="entry">
              <input
                v-model="instruction"
                :placeholder="
                  t(
                    '涂抹需要修改的区域，描述你想要的效果…',
                    'Paint an area and describe your changes…',
                  )
                "
                @keydown.enter.prevent="!$event.isComposing && submit()"
              />
              <button
                class="primary"
                :disabled="!instruction.trim() || !history.length"
                @click="submit"
              >
                <Sparkles />
                {{ busy ? t("生成中…", "Generating…") : t("重绘", "Generate") }}
              </button>
            </div>
            <label>
              <input type="checkbox" v-model="compatibility" />
              {{
                t(
                  "兼容模式 · 仅在服务商不支持蒙版时开启",
                  "Compatibility mode for providers without masks",
                )
              }}
            </label>
          </fieldset>
        </template>
      </footer>
    </dialog>
  </Teleport>
</template>
<script setup lang="ts">
import { computed, ref, onMounted, shallowRef } from "vue";
import {
  Brush,
  Eraser,
  Hand,
  Undo2,
  Redo2,
  Plus,
  Minus,
  X,
  Scan,
  Trash2,
  Download,
  Sparkles,
} from "@lucide/vue";
import { invoke } from "@tauri-apps/api/core";
import { useSettingStore } from "@/stores/setting";
import { resolveChatImageSrc } from "@/services/chat/localImageSrc";
import { saveChatImage } from "@/services/chat/saveChatImage";
import {
  loadImageSourceAsDataUrl,
  prepareFullImageEdit,
  type ImageEditReferencePayload,
} from "@/services/chat/imageEditReference";
const props = defineProps<{ source: string }>();
const emit = defineEmits<{ close: []; attach: [payload: ImageEditReferencePayload] }>();
const settings = useSettingStore();
const t = (zh: string, en: string) => (settings.language === "zh-CN" ? zh : en);
const dialog = ref<HTMLDialogElement>(),
  base = ref<HTMLImageElement>(),
  canvas = ref<HTMLCanvasElement>();
const src = ref(""),
  result = ref(""),
  instruction = ref(""),
  error = ref("");
const before = ref(false),
  busy = ref(false),
  compatibility = ref(false);
const tools = [
  { id: "brush", icon: Brush, label: t("画笔", "Brush") },
  { id: "erase", icon: Eraser, label: t("橡皮擦", "Eraser") },
  { id: "pan", icon: Hand, label: t("拖动", "Pan") },
];
const mode = ref("brush"),
  pan = computed(() => mode.value === "pan");
const scale = ref(1),
  dx = ref(0),
  dy = ref(0),
  diameter = ref(5),
  cursor = ref(false),
  cx = ref(0),
  cy = ref(0);
type Point = { x: number; y: number };
type Stroke = { mode: string; width: number; points: Point[] };
const history = shallowRef<Stroke[]>([]),
  future = shallowRef<Stroke[]>([]);
let active: Stroke | undefined,
  pointer: number | undefined,
  lastX = 0,
  lastY = 0;
onMounted(async () => {
  dialog.value?.showModal();
  try {
    src.value = await loadImageSourceAsDataUrl(props.source);
  } catch (e) {
    error.value = String(e);
  }
});
function close() {
  if (!busy.value) {
    dialog.value?.close();
    emit("close");
  }
}
function init() {
  const c = canvas.value!,
    img = base.value!;
  c.width = img.naturalWidth;
  c.height = img.naturalHeight;
  redraw();
}
function fit() {
  scale.value = 1;
  dx.value = dy.value = 0;
}
function zoom(delta: number) {
  scale.value = Math.min(8, Math.max(0.25, scale.value + delta));
}
function wheel(e: WheelEvent) {
  const d = Math.sign(-e.deltaY);
  if (e.ctrlKey || pan.value || result.value) zoom(d * 0.25);
  else diameter.value = Math.min(25, Math.max(0.2, diameter.value + d * 0.4));
}
function draw(s: Stroke, points = s.points) {
  const c = canvas.value!,
    ctx = c.getContext("2d")!;
  if (s.mode === "clear") {
    ctx.clearRect(0, 0, c.width, c.height);
    return;
  }
  ctx.globalCompositeOperation = s.mode === "erase" ? "destination-out" : "source-over";
  ctx.strokeStyle = ctx.fillStyle = getComputedStyle(c).color;
  ctx.lineCap = ctx.lineJoin = "round";
  ctx.lineWidth = s.width;
  const first = points[0]!;
  ctx.beginPath();
  if (points.length === 1) {
    ctx.arc(first.x, first.y, s.width / 2, 0, Math.PI * 2);
    ctx.fill();
  } else {
    ctx.moveTo(first.x, first.y);
    for (const p of points.slice(1)) ctx.lineTo(p.x, p.y);
    ctx.stroke();
  }
}
function redraw() {
  const c = canvas.value!;
  c.getContext("2d")!.clearRect(0, 0, c.width, c.height);
  for (const s of history.value) draw(s);
}
function undo() {
  if (active || !history.value.length) return;
  future.value = [...future.value, history.value[history.value.length - 1]!];
  history.value = history.value.slice(0, -1);
  redraw();
}
function redo() {
  if (active || !future.value.length) return;
  history.value = [...history.value, future.value[future.value.length - 1]!];
  future.value = future.value.slice(0, -1);
  redraw();
}
function clear() {
  history.value = [...history.value, { mode: "clear", width: 0, points: [] }];
  future.value = [];
  redraw();
}
function key(e: KeyboardEvent) {
  if (busy.value || result.value || e.target instanceof HTMLInputElement) return;
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
    e.preventDefault();
    if (e.shiftKey) redo();
    else undo();
  }
}
function point(e: PointerEvent) {
  const c = canvas.value!,
    r = c.getBoundingClientRect();
  cx.value = ((e.clientX - r.left) / r.width) * 100;
  cy.value = ((e.clientY - r.top) / r.height) * 100;
  return { x: (cx.value * c.width) / 100, y: (cy.value * c.height) / 100 };
}
function down(e: PointerEvent) {
  if (!base.value?.naturalWidth || busy.value || pointer !== undefined || e.button !== 0) return;
  const c = canvas.value!;
  c.setPointerCapture(e.pointerId);
  pointer = e.pointerId;
  lastX = e.clientX;
  lastY = e.clientY;
  if (pan.value || result.value) return;
  active = { mode: mode.value, width: (diameter.value * c.width) / 100, points: [point(e)] };
  draw(active);
}
function move(e: PointerEvent) {
  cursor.value = true;
  const p = point(e);
  if (pointer !== e.pointerId) return;
  if (!active) {
    dx.value += e.clientX - lastX;
    dy.value += e.clientY - lastY;
    lastX = e.clientX;
    lastY = e.clientY;
    return;
  }
  active.points.push(p);
  draw(active, active.points.slice(-2));
}
function end(e: PointerEvent) {
  if (pointer !== e.pointerId) return;
  if (active) {
    history.value = [...history.value, active];
    future.value = [];
    active = undefined;
    redraw();
  }
  pointer = undefined;
}
async function submit() {
  if (busy.value || active || !instruction.value.trim()) return;
  error.value = "";
  const c = canvas.value!,
    out = document.createElement("canvas");
  out.width = c.width;
  out.height = c.height;
  const ctx = out.getContext("2d")!;
  ctx.drawImage(base.value!, 0, 0);
  const original = out.toDataURL("image/png");
  ctx.fillStyle = "#fff";
  ctx.fillRect(0, 0, c.width, c.height);
  ctx.globalCompositeOperation = "destination-out";
  ctx.drawImage(c, 0, 0);
  const pixels = ctx.getImageData(0, 0, c.width, c.height).data;
  let left = c.width,
    right = -1,
    top = c.height,
    bottom = -1;
  for (let i = 3; i < pixels.length; i += 4) {
    if (pixels[i] === 255) continue;
    const index = (i - 3) / 4,
      x = index % c.width,
      y = Math.floor(index / c.width);
    left = Math.min(left, x);
    right = Math.max(right, x);
    top = Math.min(top, y);
    bottom = Math.max(bottom, y);
  }
  if (right < 0) {
    error.value = t("请先涂抹需要修改的区域", "Paint an area first");
    return;
  }
  const bounds = [
    left / c.width,
    top / c.height,
    (right + 1) / c.width,
    (bottom + 1) / c.height,
  ].map((n) => Math.round(n * 100) + "%");
  busy.value = true;
  try {
    result.value = await invoke<string>("edit_image_region", {
      original,
      mask: out.toDataURL("image/png"),
      compatibility: compatibility.value,
      instruction:
        instruction.value.trim() +
        "\nTarget bounds (left, top, right, bottom): " +
        bounds.join(", "),
    });
    fit();
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}
async function attach() {
  try {
    emit("attach", await prepareFullImageEdit(result.value));
    close();
  } catch (e) {
    error.value = String(e);
  }
}
async function save() {
  if ((await saveChatImage(result.value)) === "failed") error.value = t("保存失败", "Save failed");
}
</script>
<style scoped>
dialog {
  background: var(--peek-surface, #202124);
  color: var(--peek-text, #fafafa);
  width: 100vw;
  height: 100dvh;
  max-width: none;
  max-height: none;
  border: 0;
  padding: 0;
  margin: 0;
  font: inherit;
  font-size: 14px;
  overflow: hidden;
}
dialog[open] {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr) auto;
}
header,
footer,
.bar,
.entry,
button,
fieldset,
label {
  display: flex;
  align-items: center;
  gap: 8px;
}
header {
  padding: 10px 18px;
}
strong {
  margin-right: auto;
}
header button:last-child {
  margin-left: auto;
}
.viewport {
  display: grid;
  place-items: center;
  overflow: hidden;
  container-type: size;
  background: color-mix(in srgb, var(--peek-text) 4%, transparent);
}
.frame {
  position: relative;
  line-height: 0;
  user-select: none;
}
img {
  display: block;
  max-width: 96cqw;
  max-height: 96cqh;
  pointer-events: none;
}
canvas,
.after {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
}
canvas {
  color: var(--peek-accent, #ad72ff);
  touch-action: none;
  cursor: crosshair;
}
canvas.pan {
  cursor: grab;
}
i {
  position: absolute;
  pointer-events: none;
  transform: translate(-50%, -50%);
  aspect-ratio: 1;
  border-radius: 50%;
  border: 1px solid white;
  box-shadow:
    0 0 0 1px #0009,
    inset 0 0 0 1px #0009;
}
footer,
fieldset {
  flex-direction: column;
  min-width: 0;
  padding: 0;
  border: 0;
  width: 100%;
  margin: 0;
}
footer {
  padding: 12px 10px;
  box-sizing: border-box;
}
.bar,
.entry {
  border: 1px solid color-mix(in srgb, currentColor 13%, transparent);
  border-radius: 24px;
  padding: 5px;
  box-shadow: 0 6px 20px #0001;
  flex-wrap: wrap;
  justify-content: center;
  max-width: 100%;
  box-sizing: border-box;
}
.entry {
  width: min(680px, 100%);
  padding-left: 16px;
  flex-wrap: nowrap;
}
input {
  accent-color: var(--peek-accent);
}
.entry input {
  min-width: 0;
  flex: 1;
  background: none;
  border: 0;
  color: inherit;
  font: inherit;
}
button {
  border: 0;
  border-radius: 18px;
  padding: 8px;
  background: transparent;
  color: inherit;
  cursor: pointer;
  font: inherit;
  justify-content: center;
}
button:hover,
button.active,
button[aria-pressed="true"] {
  background: color-mix(in srgb, var(--peek-accent) 18%, transparent);
  color: var(--peek-accent);
}
button.primary {
  background: var(--peek-text);
  color: var(--peek-surface);
  padding-inline: 15px;
}
button:disabled {
  opacity: 0.42;
  cursor: default;
}
svg {
  width: 17px;
  height: 17px;
}
label {
  font-size: 12px;
  color: var(--peek-muted);
}
p {
  max-height: 70px;
  overflow: auto;
  margin: 0;
  overflow-wrap: anywhere;
  color: var(--destructive);
}
</style>
