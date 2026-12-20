<script setup lang="ts">
import { computed } from "vue";
import { avatarStylePreview } from "@/services/chat/userAvatar";

const props = defineProps<{ entryId: string; size: number }>();
const src = computed(() => avatarStylePreview("bottts", `subagent:${props.entryId}`));
</script>

<template>
  <img class="subagent-avatar" :src="src" :width="size" :height="size" alt="" draggable="false" />
</template>

<style scoped>
.subagent-avatar {
  flex: none;
  display: block;
  border-radius: 50%;
}
</style>
