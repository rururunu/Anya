<template>
  <main class="cu-hud" aria-hidden="true">
    <div class="cu-glow" />
    <MousePointer2 class="cu-pointer" :size="31" :stroke-width="1.8" />
  </main>
</template>

<script setup lang="ts">
import { onMounted } from "vue";
import { MousePointer2 } from "@lucide/vue";

onMounted(() => {
  if (typeof document !== "undefined") {
    document.documentElement.style.removeProperty("zoom");
    document.documentElement.style.setProperty("--ui-zoom", "1");
    document.documentElement.classList.add("peek-window");
  }
});
</script>

<style scoped>
.cu-hud {
  position: fixed;
  inset: 0;
  margin: 0;
  overflow: hidden;
  background: transparent;
  pointer-events: none;
  user-select: none;
}

.cu-glow {
  position: absolute;
  inset: 0;
  --edge: color-mix(in srgb, var(--peek-accent, #476cfa) 48%, #5168ff);
  border: 3px solid var(--edge);
  box-shadow:
    inset 0 0 0 1px rgb(255 255 255 / 80%),
    inset 0 0 16px 5px color-mix(in srgb, var(--edge) 72%, transparent),
    inset 0 0 52px 10px color-mix(in srgb, var(--edge) 26%, transparent);
  animation: cu-glow-breathe 2.8s ease-in-out infinite;
}

.cu-pointer {
  position: absolute;
  left: var(--cu-pointer-x, -50px);
  top: var(--cu-pointer-y, -50px);
  transform: translate(-4px, -4px);
  fill: #4459df;
  color: white;
  filter: drop-shadow(0 1px 2px rgb(0 0 0 / 80%));
  transition:
    left 140ms ease-out,
    top 140ms ease-out;
}

@keyframes cu-glow-breathe {
  0%,
  100% {
    opacity: 0.92;
  }
  50% {
    opacity: 1;
  }
}

@media (prefers-reduced-motion: reduce) {
  .cu-glow {
    animation: none;
  }
  .cu-pointer {
    transition: none;
  }
}
</style>
