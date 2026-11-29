<template>
  <span
    v-if="brand"
    class="brand-icon"
    :data-provider="id"
    :style="{ maskImage: `url(&quot;${brand}&quot;)` }"
    aria-hidden="true"
  />
  <svg v-else-if="id === 'microsoft-learn'" viewBox="0 0 22 22" class="size-6" aria-hidden="true">
    <path fill="#f25022" d="M0 0h10v10H0z" />
    <path fill="#7fba00" d="M12 0h10v10H12z" />
    <path fill="#00a4ef" d="M0 12h10v10H0z" />
    <path fill="#ffb900" d="M12 12h10v10H12z" />
  </svg>
  <component
    v-else
    :is="tools[id] ?? Cable"
    class="size-5 text-muted-foreground"
    aria-hidden="true"
  />
</template>

<script setup lang="ts">
import { computed, type Component } from "vue";
import {
  Cable,
  Folder,
  Brain,
  ListTree,
  Boxes,
  Globe,
  Clock,
  Database,
  GitBranch,
  Monitor,
} from "@lucide/vue";
import notion from "@/assets/mcp/notion.svg";
import github from "@/assets/mcp/github.svg";
import linear from "@/assets/mcp/linear.svg";
import gmail from "@/assets/mcp/gmail.svg";
const props = defineProps<{ id: string }>();
const brands: Record<string, string> = { notion, github, linear, gmail };
const brand = computed(() =>
  Object.prototype.hasOwnProperty.call(brands, props.id) ? brands[props.id] : undefined,
);
const tools: Record<string, Component> = Object.assign(Object.create(null), {
  filesystem: Folder,
  memory: Brain,
  "sequential-thinking": ListTree,
  everything: Boxes,
  fetch: Globe,
  time: Clock,
  sqlite: Database,
  postgres: Database,
  redis: Database,
  git: GitBranch,
  puppeteer: Monitor,
});
</script>

<style scoped>
.brand-icon {
  display: block;
  width: 26px;
  height: 26px;
  background: var(--foreground);
  mask-size: contain;
  mask-repeat: no-repeat;
  mask-position: center;
}
.brand-icon[data-provider="linear"] {
  background: #7976e8;
}
.brand-icon[data-provider="gmail"] {
  background: #dc493c;
}
</style>
