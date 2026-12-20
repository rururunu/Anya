<script setup lang="ts">
import SubagentAvatar from "./SubagentAvatar.vue";
import { computed, ref } from "vue";
import { ArrowLeft, Copy } from "@lucide/vue";
import {
  subagentActivitiesForMessage,
  listSubagentEntries,
  buildSubagentViewMessage,
} from "@/services/chat/subagentPanel";
import { tr } from "@/services/i18n";
import { useSettingStore } from "@/stores/setting";
import type { ChatMessage } from "@/types/chat";
import Markdown from "./Markdown.vue";
import AgentWorkDetails from "./AgentWorkDetails.vue";
import CodeChangesSummary from "./CodeChangesSummary.vue";
import PresentedFiles from "./PresentedFiles.vue";

const props = defineProps<{ messages: ChatMessage[] }>();
const selected = defineModel<string>({ required: true });
defineEmits<{ review: []; reviewFile: [path: string]; previewImage: [source: string] }>();
const settings = useSettingStore();
const limit = ref(10);
const runs = computed(() =>
  props.messages
    .flatMap((message) => {
      const activities = subagentActivitiesForMessage(message);
      return listSubagentEntries(activities, settings.language).map((entry) => {
        const parent = activities.find((activity) => activity.id === entry.parentActivityId)!;
        const reply = buildSubagentViewMessage(entry, parent, activities);
        reply.timestamp = message.timestamp;
        reply.sessionId = message.sessionId;
        return { ...entry, reply };
      });
    })
    .reverse(),
);
const active = computed(() => runs.value.find((run) => run.entryId === selected.value));
const groups = computed(() =>
  (["running", "error", "cancelled", "done"] as const)
    .map((status) => ({
      status,
      label: tr(
        settings.language,
        status === "cancelled"
          ? "mascotState.cancelled"
          : status === "running"
            ? "subagent.running"
            : status === "error"
              ? "subagent.failed"
              : "subagent.done",
      ),
      items: runs.value.filter((run) => run.status === status),
    }))
    .filter((group) => group.items.length),
);
function time(timestamp: number) {
  return new Date(timestamp).toLocaleString(settings.language, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}
function copy(text: string) {
  void navigator.clipboard.writeText(text);
}
</script>

<template>
  <section class="runs">
    <header>
      <button
        v-if="active"
        :aria-label="tr(settings.language, 'subagent.title')"
        @click="selected = ''"
      >
        <ArrowLeft :size="16" />
      </button>
      <SubagentAvatar v-if="active" :entry-id="active.entryId" :size="22" />
      <strong>{{ active?.title ?? tr(settings.language, "subagent.title") }}</strong>
      <small v-if="active">
        {{ groups.find((group) => group.status === active?.status)?.label }} {{ active.model }}
      </small>
    </header>
    <article v-if="active" :key="active.entryId" class="peek-scrollbar">
      <details>
        <summary>{{ tr(settings.language, "subagent.taskDetails") }}</summary>
        <Markdown :content="active.task" />
      </details>
      <AgentWorkDetails
        :message="active.reply"
        :language="settings.language"
        :show-reasoning="settings.showReasoning"
        :show-execution-process="settings.showExecutionProcess"
        :display-mode="settings.agentWorkDisplay"
      />
      <Markdown v-if="active.reply.content" :content="active.reply.content" />
      <p v-else-if="active.status === 'running' && !active.children.length">
        {{ tr(settings.language, "subagent.waiting") }}
      </p>
      <template v-if="active.status === 'done'">
        <CodeChangesSummary
          :message="active.reply"
          :can-undo="false"
          :busy="false"
          @review="$emit('review')"
          @review-file="$emit('reviewFile', $event)"
        />
        <PresentedFiles :message="active.reply" @preview-image="$emit('previewImage', $event)" />
      </template>
      <footer>
        <button
          v-if="active.reply.content"
          :aria-label="settings.language === 'zh-CN' ? '复制回复' : 'Copy reply'"
          @click="copy(active.reply.content)"
        >
          <Copy :size="14" />
        </button>
        {{ time(active.reply.timestamp) }}
      </footer>
    </article>
    <div v-else class="list peek-scrollbar">
      <p v-if="!runs.length">{{ tr(settings.language, "subagent.empty") }}</p>
      <section v-for="group in groups" :key="group.status">
        <p>{{ group.label }} · {{ group.items.length }}</p>
        <button
          v-for="run in group.items.slice(0, group.status === 'done' ? limit : undefined)"
          :key="run.entryId"
          class="row"
          @click="selected = run.entryId"
        >
          <SubagentAvatar :entry-id="run.entryId" :size="22" />
          <span>{{ run.title }}</span>
          <small>{{ time(run.reply.timestamp) }}</small>
          <span class="preview">
            {{ run.reply.content || run.children[run.children.length - 1]?.title || run.task }}
          </span>
        </button>
        <button
          v-if="group.status === 'done' && group.items.length > limit"
          class="more"
          @click="limit = group.items.length"
        >
          {{
            settings.language === "zh-CN"
              ? "再显示 " + (group.items.length - limit) + " 个"
              : "Show " + (group.items.length - limit) + " more"
          }}
        </button>
      </section>
    </div>
  </section>
</template>

<style scoped>
.runs {
  display: flex;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
  flex: 1;
  color: var(--peek-text);
  font-size: 13px;
}
header,
footer {
  display: flex;
  align-items: center;
  gap: 8px;
}
header {
  padding: 8px 12px;
  border-bottom: 1px solid var(--peek-border);
  min-height: 40px;
}
strong,
span,
small {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
strong {
  flex: 1;
}
small,
footer,
.preview,
p,
summary,
.more {
  color: var(--peek-muted);
}
button {
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 6px;
  border: 0;
  border-radius: 8px;
  color: inherit;
  background: transparent;
  cursor: pointer;
  font: inherit;
}
button:hover {
  background: color-mix(in srgb, var(--peek-text) 6%, transparent);
}
.list,
article {
  overflow: auto;
  min-height: 0;
  padding: 8px;
}
article {
  padding: 16px;
  overflow-wrap: anywhere;
}
details,
summary {
  margin-bottom: 12px;
}
summary {
  list-style: none;
  cursor: pointer;
}
footer {
  margin-top: 16px;
  font-size: 12px;
}
p {
  margin: 14px 8px 6px;
}
.row {
  width: 100%;
  display: grid;
  grid-template-columns: 22px minmax(0, 1fr) auto;
  gap: 4px 9px;
  text-align: left;
  padding: 11px 9px;
}
.row > :first-child {
  grid-row: 1 / 3;
}
.preview {
  grid-column: 2 / 4;
}
.more {
  margin-left: 34px;
}
summary::after {
  content: " ›";
}
details[open] summary::after {
  content: " ⌄";
}
</style>
