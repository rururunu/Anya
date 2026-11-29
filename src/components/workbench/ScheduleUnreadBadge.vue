<script setup lang="ts">
import { computed } from "vue";
const props = defineProps<{ count: number; language: string; dot?: boolean }>();
const label = computed(() =>
  props.language === "zh-CN"
    ? `${props.count} 条未读消息`
    : `${props.count} unread ${props.count === 1 ? "message" : "messages"}`,
);
</script>
<template>
  <span
    v-if="count > 0"
    :class="dot ? 'unread-indicator' : 'unread-badge'"
    :title="label"
    :aria-label="label"
    role="img"
  >
    {{ dot ? "" : count }}
  </span>
</template>
<style scoped>
.unread-indicator {
  flex: none;
  align-self: center;
  width: 7px;
  height: 7px;
  margin-inline-start: 8px;
  border-radius: 50%;
  background: var(--peek-accent);
}
.unread-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex: none;
  min-width: 17px;
  height: 17px;
  padding-inline: 5px;
  box-sizing: border-box;
  border-radius: 999px;
  color: var(--peek-accent-fg);
  background: var(--peek-accent);
  font-size: 10px;
  font-weight: 650;
  font-variant-numeric: tabular-nums;
}
</style>
