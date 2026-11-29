<script setup lang="ts">
import { computed, ref } from "vue";
import { useIntersectionObserver } from "@vueuse/core";
import { CircleHelp, ShieldAlert } from "@lucide/vue";
import WelcomePortrait from "@/components/onboarding/WelcomePortrait.vue";
import type { PendingInteraction } from "@/composables/workbench/types";
import type { MascotActivity, MascotState } from "@/types/mascot";

const props = defineProps<{
  state?: MascotState;
  activity?: MascotActivity;
  statusLabel: string;
  interaction?: PendingInteraction["kind"];
}>();

// Keep the outgoing line in place while the card folds back into a row.
const detail = computed<string>((previous) => (props.state ? props.statusLabel : (previous ?? "")));

// Collapsed navigation groups stay mounted for their expand animation.
const portraitSlot = ref<HTMLElement | null>(null);
const visible = ref(false);
const { isSupported } = useIntersectionObserver(
  portraitSlot,
  ([entry]) => {
    visible.value = entry.isIntersecting && entry.intersectionRatio > 0;
  },
  { threshold: [0, 0.01] },
);
</script>

<template>
  <div class="session-activity" :class="{ 'has-portrait': state, expanded: state }">
    <Transition name="activity-portrait">
      <div v-if="state" ref="portraitSlot" class="session-portrait" aria-hidden="true">
        <WelcomePortrait
          v-if="visible || !isSupported"
          compact
          shared-renderer
          :look-at="null"
          :state="state"
          :activity="activity"
        />
      </div>
    </Transition>
    <div class="session-activity-copy">
      <strong><slot /></strong>
      <div class="session-detail" :aria-hidden="!state">
        <span
          class="session-activity-label"
          :role="state ? 'status' : undefined"
          :title="statusLabel"
        >
          <CircleHelp v-if="interaction === 'ask_user'" :size="12" aria-hidden="true" />
          <ShieldAlert v-else-if="interaction" class="approval" :size="12" aria-hidden="true" />
          <span>{{ detail }}</span>
        </span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.session-activity {
  display: grid;
  grid-template-columns: 0px minmax(0, 1fr);
  flex: 1;
  min-width: 0;
  align-items: center;
  transition: grid-template-columns var(--sidebar-motion, 280ms ease-out);
}
.session-activity.has-portrait {
  grid-template-columns: 58px minmax(0, 1fr);
}
.session-portrait {
  grid-area: 1 / 1;
  width: 52px;
  height: 39px;
}
.session-portrait > .welcome-mascot {
  width: 100%;
  height: 100%;
}
.activity-portrait-enter-active,
.activity-portrait-leave-active {
  transition:
    opacity 160ms ease,
    transform var(--sidebar-motion, 280ms ease-out);
}
.activity-portrait-enter-from,
.activity-portrait-leave-to {
  opacity: 0;
  transform: translateX(-6px) scale(0.8);
}
.session-activity-copy {
  grid-area: 1 / 2;
  display: flex;
  min-width: 0;
  flex-direction: column;
}
.session-detail {
  display: grid;
  grid-template-rows: 0fr;
  opacity: 0;
  transition:
    grid-template-rows var(--sidebar-motion, 280ms ease-out),
    opacity 160ms ease-out;
}
.expanded .session-detail {
  grid-template-rows: 1fr;
  opacity: 1;
}
.session-activity-copy > strong,
.session-activity-label > span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.session-activity-copy > strong {
  display: flex;
  align-items: center;
  font-size: var(--peek-font-sm, 12px);
  font-weight: inherit;
  line-height: 16px;
}
.session-activity-label {
  min-height: 0;
  overflow: hidden;
  display: flex;
  align-items: center;
  gap: 4px;
  color: var(--peek-sidebar-muted, var(--peek-muted));
  font-size: 11px;
  font-weight: 400;
  line-height: 14px;
}
.session-activity-label > span {
  min-width: 0;
}
.session-activity-label svg {
  flex: none;
  color: var(--peek-accent);
}
.session-activity-label .approval {
  color: var(--peek-warning, #d97706);
}
</style>
