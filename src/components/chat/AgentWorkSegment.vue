<template>
  <ReasoningBlock
    v-if="segment.type === 'reasoning'"
    :reasoning="segment.content"
    :streaming="streaming"
    :follow="follow"
    :language="language"
    show-summary
    hide-preview
    embedded
  />

  <p
    v-else-if="segment.type === 'progress'"
    class="agent-progress"
    :role="streaming ? 'status' : undefined"
  >
    {{ segment.content }}
  </p>

  <Markdown
    v-else-if="segment.type === 'narration'"
    :content="segment.content"
    :streaming="false"
    class="agent-work-content agent-narration"
    @preview-image="emit('previewImage', $event)"
  />

  <Markdown
    v-else-if="segment.type === 'content'"
    :content="segment.content"
    :streaming="streaming"
    class="agent-work-content"
    @preview-image="emit('previewImage', $event)"
  />

  <AskUserAnswerCard v-else-if="segment.type === 'ask-answer'" :items="segment.items" />

  <SoftInjectCard v-else-if="segment.type === 'inject'" :content="segment.content" />

  <ToolActivityList
    v-else-if="segment.type === 'inline'"
    :activities="segment.activities"
    :all-activities="allActivities"
    :operations="segment.operations"
    :cards-collapsed="false"
    @inspect-subagent="emit('inspectSubagent', $event)"
    @preview-image="emit('previewImage', $event)"
    @edit-from-image="emit('editFromImage', $event)"
  />

  <ToolActivityList
    v-else-if="segment.type === 'process' && !collapsible"
    :activities="segment.activities"
    :all-activities="allActivities"
    :operations="segment.operations"
    :cards-collapsed="cardsCollapsed"
    flat
    @inspect-subagent="emit('inspectSubagent', $event)"
    @preview-image="emit('previewImage', $event)"
    @edit-from-image="emit('editFromImage', $event)"
  />

  <section v-else-if="segment.type === 'process'" class="agent-work-details">
    <button
      type="button"
      class="agent-work-toggle"
      :aria-expanded="processOpen"
      @click="emit('toggleProcess', segment.id)"
    >
      <FilePenLine v-if="segment.activities.some(isFileChange)" :size="14" aria-hidden="true" />
      <Terminal
        v-else-if="segment.activities.some((a) => a.kind === 'shell')"
        :size="14"
        aria-hidden="true"
      />
      <ListChecks v-else :size="14" aria-hidden="true" />
      <span class="agent-work-label">{{ headline }}</span>
      <ChevronRight class="agent-work-chevron" :class="{ open: processOpen }" :size="12" />
    </button>
    <div v-if="processOpen" class="agent-work-body">
      <template v-for="part in segment.parts ?? [segment]" :key="part.id">
        <ReasoningBlock
          v-if="part.type === 'reasoning'"
          :reasoning="part.content"
          :streaming="false"
          :language="language"
          show-summary
          hide-preview
          embedded
        />
        <ToolActivityList
          v-else
          :activities="part.activities"
          :all-activities="allActivities"
          :operations="part.operations"
          :cards-collapsed="cardsCollapsed"
          flat
          @inspect-subagent="emit('inspectSubagent', $event)"
          @preview-image="emit('previewImage', $event)"
          @edit-from-image="emit('editFromImage', $event)"
        />
      </template>
    </div>
  </section>
</template>

<script setup lang="ts">
import { ChevronRight, FilePenLine, ListChecks, Terminal } from "@lucide/vue";
import { isFileChange } from "@/services/chat/toolActivityDisplay";
import AskUserAnswerCard from "@/components/chat/AskUserAnswerCard.vue";
import Markdown from "@/components/chat/Markdown.vue";
import ReasoningBlock from "@/components/chat/ReasoningBlock.vue";
import SoftInjectCard from "@/components/chat/SoftInjectCard.vue";
import ToolActivityList from "@/components/chat/ToolActivityList.vue";
import type { WorkSegment } from "@/services/chat/workSegments";
import type { ToolActivity } from "@/types/chat";
import type { AppLanguage } from "@/types/setting";

defineProps<{
  segment: WorkSegment;
  streaming: boolean;
  follow: boolean;
  language?: AppLanguage;
  allActivities: ToolActivity[];
  collapsible: boolean;
  processOpen: boolean;
  headline: string;
  cardsCollapsed: boolean;
}>();

const emit = defineEmits<{
  inspectSubagent: [activityId: string];
  previewImage: [source: string];
  editFromImage: [payload: import("@/services/chat/imageEditReference").ImageEditReferencePayload];
  toggleProcess: [id: string];
}>();
</script>

<style scoped>
.agent-progress,
.agent-narration {
  margin: 10px 0 2px;
  color: var(--peek-text);
  line-height: 1.65;
  overflow-wrap: anywhere;
}

.agent-work-details {
  display: flex;
  flex-direction: column;
  gap: 2px;
  width: 100%;
}

.agent-work-toggle {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
  min-height: 24px;
  padding: 0 2px;
  border: 0;
  border-radius: 0;
  background: transparent;
  color: var(--peek-muted);
  font-size: var(--peek-font-sm, 12px);
  font-weight: 500;
  line-height: 24px;
  cursor: pointer;
  text-align: left;
}

.agent-work-toggle:hover {
  color: var(--peek-text);
  background: color-mix(in srgb, var(--peek-text) 4%, transparent);
}

.agent-work-chevron {
  flex: none;
  color: var(--peek-faint);
  transition: transform 160ms ease;
}

.agent-work-chevron.open {
  transform: rotate(90deg);
}

.agent-work-label {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.agent-work-body {
  display: flex;
  flex-direction: column;
  gap: 4px;
  margin-inline-start: 7px;
  padding: 2px 0 2px 12px;
  border-left: 1px solid color-mix(in srgb, var(--peek-border) 36%, transparent);
}

.agent-work-content :deep(> *:first-child) {
  margin-top: 0;
}

.agent-work-content :deep(> *:last-child) {
  margin-bottom: 0;
}
</style>
