<script setup lang="ts">
import { computed, onScopeDispose, shallowRef, useId, watch } from "vue";
import {
  useDocumentVisibility,
  useEventListener,
  useIdle,
  usePreferredReducedMotion,
} from "@vueuse/core";
import MascotFace from "@/components/icons/MascotFace.vue";
import type { MascotActivity, MascotState } from "@/types/mascot";
import { fallbackEyePaths, type WelcomeExpression } from "./welcomeEyeShapes";
import { portraitStatus } from "./portraitStatus";
import WelcomeModel from "./WelcomeModel.vue";
import { reactionDurations, welcomeReactions, type ActiveReaction } from "./welcomeReactions";

const props = defineProps<{
  lookAt: HTMLElement | null;
  compact?: boolean;
  sharedRenderer?: boolean;
  state?: MascotState;
  activity?: MascotActivity | null;
  interactionLabel?: string;
}>();
const inkGradient = useId();
const fallbackPortraitUrl = "/mascot/welcome-portrait.webp";
const eyeCenters = [214, 298] as const;
const state = computed(() => props.state ?? "idle");
const inspectedEditor = computed(() => (state.value === "idle" ? props.lookAt : null));
const status = computed(() =>
  portraitStatus(state.value, props.activity, Boolean(inspectedEditor.value)),
);
const { idle, stop } = useIdle(2400, {
  initialState: true,
  events: ["pointermove", "pointerdown", "keydown"],
});
onScopeDispose(stop);
const visibility = useDocumentVisibility();
const motion = usePreferredReducedMotion();
const reaction = shallowRef<ActiveReaction | null>(null);
let nextReaction = 0;
let releaseTimer: ReturnType<typeof setTimeout> | undefined;

function releaseReaction() {
  clearTimeout(releaseTimer);
  reaction.value = null;
}

function reactToClick() {
  if (props.compact || state.value !== "idle") return;
  const kind = welcomeReactions[nextReaction];
  nextReaction = (nextReaction + 1) % welcomeReactions.length;
  clearTimeout(releaseTimer);
  reaction.value = { kind, startedAt: performance.now() };
  releaseTimer = setTimeout(releaseReaction, reactionDurations[kind] * 1000);
}

useEventListener(inspectedEditor, "input", releaseReaction);
watch(inspectedEditor, (editor) => {
  if (editor) releaseReaction();
});
onScopeDispose(() => clearTimeout(releaseTimer));

const forward = { x: 0, y: 0, tilt: 0, nod: 0, expression: "neutral" as WelcomeExpression };
const gestures = [
  { x: -3.8, y: -0.8, tilt: -3, nod: 0, expression: "curious" },
  { x: 3.2, y: -2.5, tilt: 3.5, nod: -0.5, expression: "bright" },
  { x: 0.4, y: 0.8, tilt: 0, nod: 0.8, expression: "neutral" },
  { x: -1.2, y: -0.7, tilt: 1.4, nod: -0.5, expression: "curious" },
] satisfies (typeof forward)[];
const pose = shallowRef(forward);
const expression = computed(() => {
  if (inspectedEditor.value) return "watching";
  return idle.value ? pose.value.expression : "neutral";
});
let nextGesture = 0;

watch(
  () =>
    state.value === "idle" &&
    idle.value &&
    !inspectedEditor.value &&
    visibility.value === "visible" &&
    motion.value !== "reduce",
  (canIdle, _, onCleanup) => {
    pose.value = forward;
    if (!canIdle) return;
    let timer: ReturnType<typeof setTimeout>;
    function glance() {
      const gesture = gestures[nextGesture];
      pose.value = props.compact
        ? { ...gesture, x: gesture.x * 0.38, y: gesture.y * 0.38, tilt: gesture.tilt * 0.4 }
        : gesture;
      nextGesture = (nextGesture + 1) % gestures.length;
      timer = setTimeout(
        () => {
          pose.value = forward;
          timer = setTimeout(glance, 1600 + Math.random() * 1500);
        },
        650 + Math.random() * 550,
      );
    }
    timer = setTimeout(glance, 900);
    onCleanup(() => clearTimeout(timer));
  },
  { immediate: true },
);
</script>

<template>
  <component
    :is="compact ? 'div' : 'button'"
    :type="compact ? undefined : 'button'"
    :aria-label="compact ? undefined : interactionLabel"
    class="welcome-mascot"
    :class="{ compact, inspecting: Boolean(inspectedEditor) }"
    :data-state="state"
    :data-reaction="reaction?.kind"
    :data-portrait-status="status"
    :data-activity="state === 'working' ? activity : undefined"
    :data-onboarding-logo-target="compact ? undefined : ''"
    @click="reactToClick"
    @mousedown="!compact && inspectedEditor && $event.preventDefault()"
  >
    <MascotFace v-slot="{ gaze, blinking }" :follow-pointer="!compact" :look-at="inspectedEditor">
      <WelcomeModel
        v-slot="{ frame }"
        :compact="compact"
        :shared-renderer="sharedRenderer"
        :state="state"
        :status="status"
        :activity="activity"
        :expression="expression"
        :gaze-x="idle && !inspectedEditor ? pose.x / 5 : gaze.x / 30"
        :gaze-y="idle && !inspectedEditor ? pose.y / 4 : gaze.y / 22"
        :tilt="pose.tilt"
        :nod="pose.nod"
        :blinking="blinking"
        :reaction="reaction"
        :reduced-motion="motion === 'reduce'"
      >
        <span class="portrait-breath">
          <span
            class="portrait-head"
            :style="{
              rotate: `${-frame.roll}rad`,
              translate: `0 ${12 * frame.pitch - 60 * frame.lift}%`,
              scale: `1 ${1 + frame.stretch - 0.2 * frame.pitch}`,
            }"
          >
            <img :src="fallbackPortraitUrl" alt="" draggable="false" />
            <svg
              class="welcome-mascot-eyes"
              :class="[frame.expression, { blinking: frame.eyeOpen < 0.55 }]"
              viewBox="0 0 512 384"
              aria-hidden="true"
              :style="{ translate: `${frame.gazeX * 3.8}% ${frame.gazeY * 3.6}%` }"
            >
              <defs>
                <radialGradient :id="inkGradient" cx="28%" cy="20%" r="80%">
                  <stop offset="0" stop-color="#4a4941" />
                  <stop offset="0.32" stop-color="#393a34" />
                  <stop offset="0.82" stop-color="#272922" />
                  <stop offset="1" stop-color="#373831" />
                </radialGradient>
              </defs>
              <g
                v-for="(center, i) in eyeCenters"
                :key="center"
                :transform="`translate(${center} 226.5) scale(1 ${0.24 + 0.76 * frame.eyeOpen})`"
              >
                <path :d="fallbackEyePaths[frame.expression][i]" :fill="`url(#${inkGradient})`" />
              </g>
            </svg>
          </span>
        </span>
      </WelcomeModel>
    </MascotFace>
  </component>
</template>

<style scoped>
.welcome-mascot {
  position: relative;
  width: clamp(116px, 18vh, 152px);
  aspect-ratio: 4 / 3;
  flex: none;
}

button.welcome-mascot {
  appearance: none;
  padding: 0;
  border: 0;
  background: transparent;
  cursor: pointer;
}
button.welcome-mascot:focus-visible {
  outline: 2px solid var(--peek-text);
  outline-offset: 4px;
  border-radius: 8px;
}

@media (prefers-reduced-motion: no-preference) {
  .welcome-mascot-eyes path {
    transition: d 200ms ease-out;
  }
}

.welcome-mascot.compact {
  overflow: hidden;
  border-radius: 8px;
  pointer-events: none;
}

.compact :deep(.welcome-canvas),
.compact .portrait-breath {
  /* The canvas backing buffer follows this size, including on high-DPI displays. */
  inset: 0 auto auto 50%;
  width: auto;
  height: 100%;
  aspect-ratio: 4 / 3;
  translate: -50% 0;
  transform-origin: 50% 0;
  pointer-events: none;
}

.portrait-breath,
.portrait-head,
.welcome-mascot-eyes,
.welcome-mascot img {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  pointer-events: none;
}

.portrait-breath,
.portrait-head {
  transform-origin: 50% 92%;
}
</style>
