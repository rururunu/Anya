<template>
  <span class="composer-image-tag" data-tauri-drag-region="false">
    <Paintbrush :size="13" :stroke-width="2" aria-hidden="true" />
    <span>{{ label }}</span>
    <button
      type="button"
      :aria-label="removeLabel"
      :title="removeLabel"
      @click.stop="emit('remove')"
    >
      <X :size="12" :stroke-width="2.25" aria-hidden="true" />
    </button>
  </span>
</template>

<script setup lang="ts">
import { Paintbrush, X } from "@lucide/vue";

defineProps<{
  label: string;
  removeLabel: string;
}>();

const emit = defineEmits<{
  remove: [];
}>();
</script>

<style scoped>
.composer-image-tag {
  display: inline-flex;
  flex: 0 0 auto;
  align-items: center;
  align-self: center;
  gap: 4px;
  height: 24px;
  margin: 0;
  padding: 0 4px 0 8px;
  border-radius: 999px;
  background: color-mix(in srgb, #3b82f6 16%, transparent);
  color: #3b82f6;
  font-size: 13px;
  font-weight: 600;
  line-height: 24px;
  white-space: nowrap;
  user-select: none;
}

.composer-image-tag button {
  display: grid;
  place-items: center;
  width: 16px;
  height: 16px;
  margin: 0;
  padding: 0;
  border: 0;
  border-radius: 999px;
  background: transparent;
  color: inherit;
  cursor: pointer;
  opacity: 0.75;
}

.composer-image-tag button:hover,
.composer-image-tag button:focus-visible {
  opacity: 1;
  background: color-mix(in srgb, #3b82f6 18%, transparent);
}
</style>
