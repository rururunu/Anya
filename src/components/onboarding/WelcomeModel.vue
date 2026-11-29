<script setup lang="ts">
import { onMounted, onScopeDispose, ref, shallowRef, watch } from "vue";
import { useDocumentVisibility, useRafFn, useResizeObserver } from "@vueuse/core";
import type { MascotActivity, MascotState } from "@/types/mascot";
import type { WelcomeExpression } from "./welcomeEyes";
import { welcomePose } from "./welcomePose";
import { reactionPose, reactionStrength, type ActiveReaction } from "./welcomeReactions";
import type { PortraitStatus } from "./portraitStatus";
import type { WelcomeFrame } from "./welcomeScene";

const props = defineProps<{
  compact?: boolean;
  sharedRenderer?: boolean;
  state: MascotState;
  status: PortraitStatus;
  activity?: MascotActivity | null;
  expression: WelcomeExpression;
  gazeX: number;
  gazeY: number;
  tilt: number;
  nod: number;
  blinking: boolean;
  reaction: ActiveReaction | null;
  reducedMotion: boolean;
}>();
const canvas = ref<HTMLCanvasElement | null>(null);
const ready = ref(false);
const dragging = ref(false);
const visibility = useDocumentVisibility();
const lifetime = new AbortController();
let scene: Awaited<ReturnType<typeof import("./welcomeScene").createWelcomeScene>> | undefined;
let pointer: { id: number; x: number; y: number } | null = null;
let dragYaw = 0;
let dragPitch = 0;
let lastFrame = 0;
let poseTime = 0;
let previousState: MascotState = "idle";
let previousActivity: MascotActivity | null | undefined;
const frame: WelcomeFrame = {
  status: props.status,
  reaction: null,
  reactionTime: 0,
  reactionStrength: 0,
  expression: "neutral",
  gazeX: 0,
  gazeY: 0,
  yaw: 0,
  pitch: 0,
  roll: 0,
  lift: 0,
  stretch: 0,
  eyeOpen: 1,
};
const fallbackFrame = shallowRef({ ...frame });
let lastStatus: PortraitStatus = props.status;
let smoothUntil = 0;

function draw(now: number, force = false) {
  if (!canvas.value || visibility.value !== "visible") return;
  const dt = lastFrame ? Math.min(100, now - lastFrame) : 100;
  if (props.status !== lastStatus) {
    lastStatus = props.status;
    smoothUntil = now + 700;
  }
  const frameInterval = props.compact && now >= smoothUntil ? 80 : 30;
  if (!force && dt < frameInterval && lastFrame !== 0) return;
  lastFrame = now;
  const ease = props.reducedMotion ? 1 : 1 - Math.exp(-dt / 85);
  const follow = props.reducedMotion ? 1 : 1 - Math.exp(-dt / (dragging.value ? 55 : 195));
  const breath = props.reducedMotion ? 0 : (1 - Math.cos((now * Math.PI) / 2250)) / 2;
  const continuing = props.state === previousState && props.activity === previousActivity;
  poseTime = continuing && !props.reducedMotion ? poseTime + dt / 1000 : 0;
  previousState = props.state;
  previousActivity = props.activity;
  const reaction = props.reaction;
  const time = reaction ? Math.max(0, (now - reaction.startedAt) / 1000) : 0;
  const sample = reaction && props.reducedMotion ? 0.85 : time;
  const pose = reaction
    ? reactionPose(reaction.kind, sample)
    : welcomePose(props.state, props.activity, poseTime, {
        expression: props.expression,
        x: props.gazeX,
        y: props.gazeY,
        pitch: props.nod * 0.025,
        roll: (props.tilt * Math.PI) / 180,
      });
  frame.gazeX += (pose.x - frame.gazeX) * ease;
  frame.gazeY += (pose.y - frame.gazeY) * ease;
  frame.yaw += (dragYaw + pose.x * 0.12 - frame.yaw) * follow;
  frame.pitch += (dragPitch + pose.pitch - frame.pitch) * follow;
  frame.roll += (pose.roll - frame.roll) * follow;
  frame.lift += ((pose.lift ?? 0) + 0.01 * breath - frame.lift) * follow;
  frame.stretch = 0.009 * breath;
  frame.status = props.status;
  frame.reaction = reaction?.kind ?? null;
  frame.reactionTime = sample;
  frame.reactionStrength = reaction ? reactionStrength(reaction.kind, sample) : 0;
  frame.expression = pose.expression;
  const closedEyes = pose.expression === "smile" || pose.expression === "concerned";
  const blink = props.blinking && !props.reducedMotion && !closedEyes && (!reaction || time > 0.6);
  const eyeOpen = blink ? 0 : (pose.eyeOpen ?? 1);
  frame.eyeOpen += (eyeOpen - frame.eyeOpen) * (props.reducedMotion ? 1 : 1 - Math.exp(-dt / 36));
  if (scene) scene.draw(frame, dt / 1000, props.reducedMotion);
  else fallbackFrame.value = { ...frame };
}

const { pause, resume } = useRafFn(({ timestamp }) => draw(timestamp), { immediate: false });
function resize() {
  const el = canvas.value;
  if (!scene || !el || !el.clientWidth || !el.clientHeight) return;
  scene.resize(el.clientWidth, el.clientHeight);
  lastFrame = 0;
  draw(performance.now());
}
useResizeObserver(canvas, resize);

function begin(event: PointerEvent) {
  if (props.compact || !event.isPrimary || event.button !== 0) return;
  wasDrag = false;
  pointer = { id: event.pointerId, x: event.clientX, y: event.clientY };
  canvas.value?.setPointerCapture(event.pointerId);
}
function move(event: PointerEvent) {
  if (!pointer || pointer.id !== event.pointerId || !canvas.value) return;
  const dx = event.clientX - pointer.x;
  const dy = event.clientY - pointer.y;
  if (!dragging.value && Math.hypot(dx, dy) < 3) return;
  dragging.value = true;
  const width = canvas.value.parentElement?.clientWidth || canvas.value.clientWidth;
  dragYaw = Math.max(-1.25, Math.min(1.25, (dx * 2.1) / width));
  dragPitch = Math.max(-0.28, Math.min(0.28, (dy * 1.45) / width));
  if (props.reducedMotion) draw(performance.now(), true);
}
let wasDrag = false;
function end(event: PointerEvent) {
  if (pointer?.id !== event.pointerId) return;
  wasDrag = dragging.value || event.type !== "pointerup";
  pointer = null;
  dragging.value = false;
  dragYaw = dragPitch = 0;
  if (props.reducedMotion) draw(performance.now(), true);
}
function handleClick(event: MouseEvent) {
  if (wasDrag) event.stopPropagation();
  wasDrag = false;
}
function clear() {
  fallbackFrame.value = { ...frame };
  ready.value = false;
  scene?.dispose();
  scene = undefined;
}

watch(
  [visibility, () => props.reducedMotion],
  () => {
    if (document.hidden || props.reducedMotion) pause();
    else {
      lastFrame = 0;
      resume();
    }
    draw(performance.now(), true);
  },
  { immediate: true, flush: "post" },
);
// With reduced motion each change gets one static frame, including pointer tracking.
watch(
  () => ({ ...props }),
  () => {
    if (props.reducedMotion) draw(performance.now(), true);
  },
  { flush: "post" },
);
onMounted(async () => {
  if (!canvas.value) return;
  draw(performance.now(), true);
  try {
    const { createWelcomeScene } = await import("./welcomeScene");
    if (lifetime.signal.aborted || !canvas.value) return;
    scene = await createWelcomeScene(
      canvas.value,
      lifetime.signal,
      props.compact,
      props.sharedRenderer,
    );
    if (lifetime.signal.aborted) {
      clear();
      return;
    }
    resize();
    ready.value = true;
  } catch {
    clear();
  }
});
onScopeDispose(() => {
  pause();
  lifetime.abort();
  clear();
});
</script>

<template>
  <slot v-if="!ready" :frame="fallbackFrame" />
  <canvas
    ref="canvas"
    class="welcome-canvas"
    :class="{ ready, dragging }"
    aria-hidden="true"
    @pointerdown="begin"
    @pointermove="move"
    @pointerup="end"
    @pointercancel="end"
    @lostpointercapture="end"
    @click="handleClick"
    @webglcontextlost.prevent="clear"
  />
</template>

<style scoped>
.welcome-canvas {
  position: absolute;
  top: 0;
  left: -40%;
  width: 180%;
  height: 100%;
  opacity: 0;
  pointer-events: auto;
  touch-action: none;
  mask-image: linear-gradient(to bottom, black 89%, transparent 100%);
}
.welcome-canvas.ready {
  opacity: 1;
  cursor: grab;
}
.welcome-canvas.dragging {
  cursor: grabbing;
}
</style>
