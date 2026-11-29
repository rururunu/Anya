<template>
  <div class="nav-collapse" :class="{ 'is-collapsed': collapsed }">
    <div class="nav-collapse-inner" :inert="collapsed" :aria-hidden="collapsed || undefined">
      <div class="nav-collapse-content"><slot /></div>
    </div>
  </div>
</template>

<script setup lang="ts">
defineProps<{
  collapsed: boolean;
}>();
</script>

<style scoped>
.nav-collapse {
  display: grid;
  grid-template-rows: 1fr;
  min-width: 0;
  max-width: 100%;
  opacity: 1;
  transition:
    grid-template-rows var(--sidebar-motion, 280ms ease-out),
    opacity 180ms ease-out;
}

.nav-collapse.is-collapsed {
  grid-template-rows: 0fr;
  opacity: 0;
  pointer-events: none;
}

.nav-collapse-inner {
  overflow: hidden;
  min-width: 0;
  min-height: 0;
}
.nav-collapse-content {
  display: flow-root;
  padding-top: var(--nav-collapse-gap, 0px);
  transition: transform var(--sidebar-motion, 280ms ease-out);
}
.nav-collapse.is-collapsed > .nav-collapse-inner > .nav-collapse-content {
  transform: translateY(-6px);
}

@media (prefers-reduced-motion: reduce) {
  .nav-collapse {
    transition-duration: 1ms;
  }
}
</style>
