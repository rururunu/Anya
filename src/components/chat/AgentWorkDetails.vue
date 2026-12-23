<template>
  <div
    v-if="segments.length"
    class="agent-work"
    :class="{
      'has-running-subagent': hasRunningSubagent,
      'live-timeline': liveTimeline,
      'has-duration': foldSegments.length && showDuration,
    }"
  >
    <!-- Live turn: keep chronological interleaving for follow-along. -->
    <template v-if="liveTimeline">
      <AgentWorkSegment
        v-for="segment in liveSegments"
        :key="segment.id"
        :segment="segment"
        :streaming="streaming"
        :follow="streaming && segment.id === lastSegmentId"
        :language="language"
        :all-activities="activityPool"
        :collapsible="segment.type === 'process' && processSegmentCollapsible(segment)"
        :process-open="segment.type === 'process' && isProcessOpen(segment.id)"
        :headline="segment.type === 'process' ? processHeadline(segment) : ''"
        :cards-collapsed="displayMode === 'compact'"
        @inspect-subagent="emit('inspectSubagent', $event)"
        @preview-image="emit('previewImage', $event)"
        @edit-from-image="emit('editFromImage', $event)"
        @toggle-process="toggleProcess"
      />
    </template>

    <!-- Compact and settled turns share the same disclosure for internal work. -->
    <template v-else>
      <details
        v-if="foldSegments.length"
        class="agent-work-fold"
        :open="foldOpen"
        @toggle="handleFoldToggle"
      >
        <summary class="agent-work-fold-summary" :class="{ pinned: foldOpen }">
          <span class="agent-work-fold-label" :title="streaming ? foldLabel : undefined">
            {{ foldLabel }}
          </span>
          <ChevronRight class="agent-work-fold-chevron" :class="{ open: foldOpen }" :size="12" />
          <span v-if="foldMeta && !(streaming && isCompact)" class="agent-work-fold-meta">
            {{ foldMeta }}
          </span>
        </summary>
        <div v-if="foldOpen" class="agent-work-fold-body" :class="{ compact: isCompact }">
          <AgentWorkSegment
            v-for="segment in foldSegments"
            :key="segment.id"
            :segment="segment"
            :streaming="false"
            :follow="false"
            :language="language"
            :all-activities="activityPool"
            :collapsible="segment.type === 'process' && processSegmentCollapsible(segment)"
            :process-open="segment.type === 'process' && isProcessOpen(segment.id)"
            :headline="segment.type === 'process' ? processHeadline(segment) : ''"
            :cards-collapsed="displayMode === 'compact'"
            @inspect-subagent="emit('inspectSubagent', $event)"
            @preview-image="emit('previewImage', $event)"
            @edit-from-image="emit('editFromImage', $event)"
            @toggle-process="toggleProcess"
          />
        </div>
      </details>

      <AgentWorkSegment
        v-for="segment in isCompact ? [] : quietPreamble"
        :key="segment.id"
        :segment="segment"
        :streaming="false"
        :follow="false"
        :language="language"
        :all-activities="activityPool"
        :collapsible="false"
        :process-open="false"
        headline=""
        :cards-collapsed="displayMode === 'compact'"
        @inspect-subagent="emit('inspectSubagent', $event)"
        @preview-image="emit('previewImage', $event)"
        @edit-from-image="emit('editFromImage', $event)"
        @toggle-process="toggleProcess"
      />

      <AgentWorkSegment
        v-for="segment in replySegments"
        :key="segment.id"
        :segment="segment"
        :streaming="streaming"
        :follow="false"
        :language="language"
        :all-activities="activityPool"
        :collapsible="false"
        :process-open="false"
        headline=""
        :cards-collapsed="displayMode === 'compact'"
        @inspect-subagent="emit('inspectSubagent', $event)"
        @preview-image="emit('previewImage', $event)"
        @edit-from-image="emit('editFromImage', $event)"
        @toggle-process="toggleProcess"
      />
    </template>
  </div>
</template>

<script setup lang="ts">
import { replyIndexes } from "@/services/chat/finalReply";
import { ChevronRight } from "@lucide/vue";
import { useShellWaits } from "@/composables/chat/useShellWaits";
import { computed, inject, reactive, ref, watch } from "vue";
import {
  type WorkSegment,
  groupWorkRuns,
  isGeneratedImageSegment,
  TASK_LIST_TOOLS,
} from "@/services/chat/workSegments";
import AgentWorkSegment from "@/components/chat/AgentWorkSegment.vue";
import type { ChatMessage, ToolActivity } from "@/types/chat";
import type { AgentWorkDisplay, AppLanguage } from "@/types/setting";
import { askUserAnswersForActivity, isAskUserTool } from "@/services/chat/askUserAnswer";
import { subagentActivitiesForMessage } from "@/services/chat/subagentPanel";
import { SUBAGENT_TOOLS } from "@/services/chat/subagentTools";
import {
  liveToolLabel,
  countReasoningSegments,
  isFileChange,
  isProcessSegmentCollapsible,
  summarizeProcessActivities,
  summarizeWorkFoldMeta,
} from "@/services/chat/toolActivityDisplay";
import { activityMatchesQuery, textIncludesQuery } from "@/services/chat/conversationFind";
import { conversationFindKey } from "@/composables/chat/useConversationFind";
import { isImageGenActivity } from "@/services/chat/toolActivityEnrichment";
import { omitToolRenderedImages } from "@/services/chat/localImageSrc";
import { tr } from "@/services/i18n";
import { hasSynchronizedLiveTimeline } from "@/stores/chatStream";

const props = withDefaults(
  defineProps<{
    message: ChatMessage;
    duration?: string;
    language?: AppLanguage;
    showReasoning?: boolean;
    /** Show the completed-work summary and live tool activity. */
    showExecutionProcess?: boolean;
    /** detailed = shell/diff inline; compact = fold into process details. */
    displayMode?: AgentWorkDisplay;
    /** Content is a special-cased marker (e.g. "configure a provider") rendered
     * elsewhere, so skip showing it as regular inline text here. */
    suppressContent?: boolean;
    /** The overlay displays injected user guidance as its own message row. */
    hideTimelineInject?: boolean;
  }>(),
  {
    displayMode: "detailed",
    showExecutionProcess: false,
  },
);
const emit = defineEmits<{
  inspectSubagent: [activityId: string];
  previewImage: [source: string];
  editFromImage: [payload: import("@/services/chat/imageEditReference").ImageEditReferencePayload];
}>();

type TimelineSegment = WorkSegment;

const SHOWCASE_KINDS = new Set(["shell", "create", "edit", "delete", "move", "image"]);

const processOpen = reactive(new Map<string, boolean>());
const userToggledProcess = reactive(new Set<string>());

const foldOpen = ref(false);
const foldPinned = ref(false);

const streaming = computed(
  () => props.message.status === "pending" || props.message.status === "streaming",
);
const isCompact = computed(() => props.displayMode === "compact");
const liveTimeline = computed(
  () =>
    streaming.value &&
    (!isCompact.value ||
      (props.showExecutionProcess &&
        (recordedActivities.value.length > 0 ||
          !!props.message.content ||
          !!props.message.workTimeline?.some(
            (item) => item.type === "progress" || item.type === "content",
          )))),
);
const waitingForAskUser = computed(
  () =>
    props.message.toolActivities?.some(
      (activity) =>
        isAskUserTool(activity.toolName) &&
        activity.status === "running" &&
        askUserAnswersForActivity(activity, props.message.askUserAnswer).length === 0,
    ) ?? false,
);
const activityPool = useShellWaits(
  computed(() => subagentActivitiesForMessage(props.message)),
  () => props.language ?? "zh-CN",
  () => streaming.value,
);
const recordedActivities = computed(() =>
  activityPool.value.filter((activity) => !activity.parentActivityId),
);
const visibleActivities = computed(() =>
  recordedActivities.value.filter(
    (activity) => !(isAskUserTool(activity.toolName) && activity.status !== "running"),
  ),
);
const activityById = computed(
  () => new Map(recordedActivities.value.map((activity) => [activity.id, activity])),
);

const hasRunningSubagent = computed(() =>
  recordedActivities.value.some(
    (activity) => activity.status === "running" && SUBAGENT_TOOLS.has(activity.toolName),
  ),
);

/** Task lists, image generation, and (in detailed mode) shell/file edits stay in the open stream. */
function isInlineActivity(activity: ToolActivity): boolean {
  if (isImageGenActivity(activity)) return true;
  if (TASK_LIST_TOOLS.has(activity.toolName)) return true;
  if (streaming.value && isFileChange(activity)) return true;
  if (!streaming.value || isCompact.value) return false;
  return SHOWCASE_KINDS.has(activity.kind);
}

function segmentKind(activity: ToolActivity): "inline" | "process" {
  return isInlineActivity(activity) ? "inline" : "process";
}

function canMergeActivities(last: ToolActivity, next: ToolActivity): boolean {
  // Keep image cards in their own segment so the completed fold can leave
  // them visible without also un-collapsing adjacent shell/file work.
  if (isImageGenActivity(last) || isImageGenActivity(next)) {
    return isImageGenActivity(last) && isImageGenActivity(next);
  }
  if (!streaming.value) {
    return ![last, next].some(
      (item) => TASK_LIST_TOOLS.has(item.toolName) || SUBAGENT_TOOLS.has(item.toolName),
    );
  }
  return last.kind === next.kind && isFileChange(last) === isFileChange(next);
}

function pushActivity(segments: TimelineSegment[], activity: ToolActivity) {
  const kind = segmentKind(activity);
  const operations = isFileChange(activity);
  const last = segments[segments.length - 1];
  if (
    last &&
    last.type === kind &&
    last.activities[0] &&
    canMergeActivities(last.activities[0], activity)
  ) {
    if (!last.activities.some((item) => item.id === activity.id)) {
      last.activities.push(activity);
      last.operations &&= operations;
    }
    return;
  }
  const base = {
    id: `${kind}-${activity.id}`,
    activities: [activity],
    operations,
  };
  segments.push(kind === "inline" ? { type: "inline", ...base } : { type: "process", ...base });
}

function considerAskUser(segments: TimelineSegment[], seen: Set<string>, activity: ToolActivity) {
  if (seen.has(activity.id)) return;
  seen.add(activity.id);
  const items = askUserAnswersForActivity(activity, props.message.askUserAnswer);
  if (items.length > 0) {
    segments.push({
      type: "ask-answer",
      id: `ask-answer-${activity.id}`,
      items,
    });
    return;
  }
  if (activity.status === "running") {
    pushActivity(segments, activity);
  }
}

/** Same parallel batch can be recorded under new activity ids on stream retry. */
function parallelSubagentFingerprint(activity: ToolActivity): string | undefined {
  if (activity.toolName !== "run_parallel_subagents" && activity.toolName !== "subagent")
    return undefined;
  const tasks = activity.arguments?.tasks;
  if (!Array.isArray(tasks)) return undefined;
  const prompts = tasks.map((value) => {
    if (typeof value !== "object" || value == null) return "";
    const { name, prompt, model, subagent_type, mode, writable_paths } = value as Record<
      string,
      unknown
    >;
    return JSON.stringify([name, prompt, model, subagent_type, mode, writable_paths]);
  });
  return `${activity.toolName}:${prompts.join("\0")}`;
}

function considerActivity(segments: TimelineSegment[], seen: Set<string>, activity: ToolActivity) {
  if (seen.has(activity.id)) return;
  seen.add(activity.id);
  const fingerprint = parallelSubagentFingerprint(activity);
  if (fingerprint) {
    for (const segment of segments) {
      if (segment.type !== "process" && segment.type !== "inline") continue;
      const index = segment.activities.findIndex(
        (item) => parallelSubagentFingerprint(item) === fingerprint,
      );
      if (index !== -1) {
        segment.activities[index] = activity;
        return;
      }
    }
  }
  pushActivity(segments, activity);
}

type TextSegment = Extract<TimelineSegment, { type: "reasoning" | "content" }>;

function isTextSegment(segment: TimelineSegment): segment is TextSegment {
  return segment.type === "reasoning" || segment.type === "content";
}

/**
 * Append any part of `finalText` that isn't already covered by the matching
 * segments in `out`. Keeps the reply visible even when the timeline is
 * missing, partial, or stale without mutating reactive timeline items.
 */
function reconcileTrailingText(
  out: TimelineSegment[],
  kind: "reasoning" | "content",
  finalText: string | undefined,
) {
  const finalValue = finalText ?? "";
  if (!finalValue) return;
  let accumulated = "";
  for (const segment of out) {
    if (isTextSegment(segment) && segment.type === kind) accumulated += segment.content;
  }
  if (finalValue === accumulated) return;

  if (!accumulated || finalValue.startsWith(accumulated)) {
    const missing = finalValue.slice(accumulated.length);
    if (!missing) return;
    const last = out[out.length - 1];
    if (last && isTextSegment(last) && last.type === kind) {
      last.content += missing;
    } else {
      out.push({
        type: kind,
        id: `${kind}-final-${out.length}`,
        content: missing,
      } as TimelineSegment);
    }
    return;
  }

  if (accumulated.includes(finalValue)) return;
  const notice = finalValue.trim();
  if (!notice) return;
  if (accumulated.includes(notice)) return;
  out.push({
    type: kind,
    id: `${kind}-final-${out.length}`,
    content: notice.startsWith("已停止") || notice.startsWith("Stopped") ? `\n\n${notice}` : notice,
  } as TimelineSegment);
}

/** A trailing tool or thought means there is no final prose to replace the updates. */
function endsWithReply(items: TimelineSegment[]) {
  return props.message.status === "done" && items[items.length - 1]?.type === "content";
}

function completedSegments(out: TimelineSegment[]): TimelineSegment[] {
  if (!endsWithReply(out)) return out;
  const chunks: string[] = [];
  const positions = new Map<number, number>();
  out.forEach((segment, i) => {
    if (segment.type !== "content") return;
    if (out[i - 1]?.type === "content") chunks[chunks.length - 1] += segment.content;
    else chunks.push(segment.content);
    positions.set(i, chunks.length - 1);
  });
  const visible = replyIndexes(chunks);
  for (const [i, index] of positions) {
    const segment = out[i];
    if (segment.type === "content" && !visible.has(index))
      out[i] = { ...segment, type: "narration" };
  }
  return out;
}

/** Single chronological stream with process-detail chunks interleaved. */
const segments = computed<TimelineSegment[]>(() => {
  let out: TimelineSegment[] = [];
  const timeline = props.message.workTimeline ?? [];
  const seen = new Set<string>();

  for (const item of timeline) {
    if (item.type === "progress") {
      out.push(item);
      continue;
    }
    if (item.type === "content" && props.suppressContent) continue;
    if (item.type === "inject") {
      if (props.hideTimelineInject) continue;
      if (item.content.trim()) {
        out.push({ type: "inject", id: item.id, content: item.content });
      }
      continue;
    }
    if (item.type === "reasoning" || item.type === "content") {
      if (item.content.trim()) {
        out.push({ ...item });
      }
      continue;
    }
    const activity = activityById.value.get(item.toolActivityId);
    if (!activity) continue;
    if (isAskUserTool(activity.toolName)) {
      considerAskUser(out, seen, activity);
      continue;
    }
    considerActivity(out, seen, activity);
  }

  // The live append path writes the same delta to both fields and timeline.
  // Avoid concatenating the entire growing timeline on every streamed chunk.
  if (!streaming.value || !hasSynchronizedLiveTimeline(props.message)) {
    reconcileTrailingText(out, "reasoning", props.message.reasoning);
    if (!props.suppressContent) {
      reconcileTrailingText(out, "content", props.message.content);
    }
  }

  if (props.showReasoning === false) {
    out = out.filter((segment) => segment.type !== "reasoning");
  }

  for (const activity of recordedActivities.value) {
    if (isAskUserTool(activity.toolName)) {
      considerAskUser(out, seen, activity);
      continue;
    }
    considerActivity(out, seen, activity);
  }
  out = withoutRepeatedImages(out);
  // Only a finished answer can supersede earlier prose. More tool calls may
  // follow any content chunk while streaming, including after a resume.
  const ordered = completedSegments(out);
  return props.showExecutionProcess ? groupWorkRuns(ordered, streaming.value) : ordered;
});

/** The image card already shows generate_image output. Keep the caption, drop the copy. */
function withoutRepeatedImages(out: TimelineSegment[]): TimelineSegment[] {
  const results = recordedActivities.value
    .filter((activity) => isImageGenActivity(activity))
    .map((activity) => activity.result);
  if (results.length === 0) return out;
  const next: TimelineSegment[] = [];
  for (const segment of out) {
    if (segment.type !== "content" && segment.type !== "narration") {
      next.push(segment);
      continue;
    }
    const content = omitToolRenderedImages(segment.content, results);
    if (!content.trim()) continue;
    next.push(content === segment.content ? segment : { ...segment, content });
  }
  return next;
}

/** After the turn completes, images stay next to the reply instead of inside the fold. */
function isReplySegment(segment: TimelineSegment): boolean {
  return (
    (segment.type === "progress" && !hasFinalReply.value) ||
    segment.type === "content" ||
    segment.type === "inject" ||
    segment.type === "ask-answer" ||
    isGeneratedImageSegment(segment)
  );
}

const hasFinalReply = computed(() => endsWithReply(segments.value));
const preambleSegments = computed(() =>
  segments.value.filter((segment) => !isReplySegment(segment)),
);
const latestEvent = computed(() => {
  const timeline = props.message.workTimeline ?? [];
  for (let i = timeline.length - 1; i >= 0; i--) {
    if (timeline[i].type !== "inject") return timeline[i];
  }
  return undefined;
});

const replySegments = computed(() => segments.value.filter(isReplySegment));

/** Tool timelines stay behind the execution-process switch. Image cards stay visible. */
function isQuietSegment(segment: TimelineSegment): boolean {
  if (segment.type === "process" || segment.type === "narration") return false;
  if (segment.type === "inline") {
    return segment.activities.every((activity) => isImageGenActivity(activity));
  }
  return true;
}

const liveSegments = computed(() => {
  const items = props.showExecutionProcess ? segments.value : segments.value.filter(isQuietSegment);
  const lastTool = segments.value.reduce(
    (index, segment, i) => (segment.type === "inline" || segment.type === "process" ? i : index),
    -1,
  );
  const prior = new Set(segments.value.slice(0, lastTool + 1));
  return items.map((segment) => {
    if (segment.type !== "progress" && !(segment.type === "content" && prior.has(segment)))
      return segment;
    const text = segment.content.trim();
    if (text.length <= 110) return segment;
    const first = text.split(/(?<=[。！？.!?])(?:\s+|(?=[\u3000-\u9fff]))|\n/)[0];
    return { ...segment, content: first.length > 110 ? first.slice(0, 107) + "…" : first };
  });
});
const quietPreamble = computed(() =>
  props.showExecutionProcess
    ? []
    : preambleSegments.value.filter((segment) => segment.type === "reasoning"),
);

const foldSegments = computed(() =>
  props.showExecutionProcess ? preambleSegments.value : isCompact.value ? quietPreamble.value : [],
);

const showDuration = computed(() =>
  Boolean(props.duration && props.message.status === "done" && props.message.content.trim()),
);

const foldLabel = computed(() => {
  const language = props.language ?? "zh-CN";
  if (streaming.value) {
    if (waitingForAskUser.value) return tr(language, "waitingAnswer");
    const latest = latestEvent.value;
    const toolLabel = liveToolLabel(
      visibleActivities.value,
      latest,
      language,
      props.showExecutionProcess,
    );
    if (toolLabel) return toolLabel;
    if (latest?.type === "content" || (!latest && props.message.content.trim())) {
      return tr(language, "responding");
    }
    return language === "zh-CN" ? "正在思考" : tr(language, "thinking");
  }
  if (props.message.status === "error") return tr(language, "failed");
  if (props.message.status === "cancelled") return tr(language, "mascotState.cancelled");
  if (props.message.status === "done" && !props.message.content.trim()) {
    return language === "zh-CN" ? "思考过程（未输出正文）" : "Reasoning (No output)";
  }
  return showDuration.value
    ? tr(language, "processedFor", { duration: props.duration! })
    : tr(language, "worked");
});

const foldMeta = computed(() => {
  const language = props.language ?? "zh-CN";
  return summarizeWorkFoldMeta(
    visibleActivities.value,
    countReasoningSegments(props.message.workTimeline, props.message.reasoning),
    language,
  );
});

const lastSegmentId = computed(() => segments.value[segments.value.length - 1]?.id);

function processSegmentCollapsible(segment: Extract<TimelineSegment, { type: "process" }>) {
  if (segment.parts) return true;
  // The subagent card already shows title + child rows; wrapping it in another
  // "Subagents (N)" process chrome duplicates the same block.
  if (
    segment.activities.length === 1 &&
    SUBAGENT_TOOLS.has(segment.activities[0]?.toolName ?? "")
  ) {
    return false;
  }
  return isProcessSegmentCollapsible(segment.activities, visibleActivities.value);
}

function processHeadline(segment: Extract<TimelineSegment, { type: "process" }>) {
  const language = props.language ?? "zh-CN";
  const summary = summarizeProcessActivities(segment.activities, language);
  const failures = segment.activities.filter(
    (activity) =>
      !activity.cancelled &&
      (activity.status === "error" || (activity.status === "done" && !activity.success)),
  ).length;
  const result = failures
    ? summary +
      (language.startsWith("zh")
        ? `，其中 ${failures} 条失败`
        : ` · ${failures} ${tr(language, "failed")}`)
    : summary;
  const thoughts = segment.parts?.filter((part) => part.type === "reasoning").length;
  return thoughts && !streaming.value
    ? [result, tr(language, "thinkingCount", { count: thoughts })].join(" · ")
    : result;
}

function isProcessOpen(id: string) {
  return processOpen.get(id) ?? false;
}

function toggleProcess(id: string) {
  userToggledProcess.add(id);
  processOpen.set(id, !isProcessOpen(id));
}

function handleFoldToggle(event: Event) {
  const target = event.currentTarget as HTMLDetailsElement | null;
  if (!target) return;
  foldOpen.value = target.open;
  foldPinned.value = target.open;
}

/** Collapsed by default; only expand while showcase work is actively running. */
function shouldAutoExpandProcess(segment: Extract<TimelineSegment, { type: "process" }>) {
  if (streaming.value && segment.parts) return false;
  if (waitingForAskUser.value) return true;
  if (streaming.value && segment.activities.some((a) => TASK_LIST_TOOLS.has(a.toolName)))
    return true;
  return segment.activities.some(
    (activity) => activity.status === "running" && SHOWCASE_KINDS.has(activity.kind),
  );
}

watch(
  () => streaming.value,
  (live) => {
    if (live) {
      foldPinned.value = false;
      foldOpen.value = false;
      return;
    }
    // Always collapse the completed fold unless the user expands it afterward.
    if (!foldPinned.value || recordedActivities.value.length > 0) {
      foldOpen.value = false;
    }
  },
  { immediate: true },
);

watch(
  () =>
    [
      props.message.status,
      props.message.askUserAnswer?.length ?? 0,
      streaming.value,
      segments.value
        .map((segment) =>
          segment.type === "process"
            ? `${segment.id}:${segment.activities.map((a) => a.status).join(",")}`
            : segment.id,
        )
        .join("|"),
    ] as const,
  () => {
    for (const segment of segments.value) {
      if (segment.type !== "process") continue;
      if (userToggledProcess.has(segment.id)) continue;
      processOpen.set(segment.id, shouldAutoExpandProcess(segment));
    }
  },
  { immediate: true },
);

const conversationFind = inject(conversationFindKey, null);

function segmentMatchesQuery(segment: TimelineSegment, query: string) {
  if (
    segment.type === "progress" ||
    segment.type === "reasoning" ||
    segment.type === "narration" ||
    segment.type === "content" ||
    segment.type === "inject"
  ) {
    return textIncludesQuery(segment.content, query);
  }
  if (segment.type === "ask-answer") {
    return segment.items.some(
      (item) =>
        textIncludesQuery(item.question ?? "", query) ||
        textIncludesQuery(item.header ?? "", query) ||
        item.selected.some((value) => textIncludesQuery(value, query)),
    );
  }
  if (
    segment.type === "process" &&
    segment.parts?.some(
      (part) => part.type === "reasoning" && textIncludesQuery(part.content, query),
    )
  )
    return true;
  return segment.activities.some((activity) => activityMatchesQuery(activity, query));
}

watch(
  () => [conversationFind?.active.value, conversationFind?.query.value, streaming.value] as const,
  ([active, query]) => {
    if (!active || !query?.trim()) return;
    if (preambleSegments.value.some((segment) => segmentMatchesQuery(segment, query))) {
      foldOpen.value = true;
      foldPinned.value = true;
    }
    for (const segment of segments.value) {
      if (segment.type !== "process") continue;
      if (!segmentMatchesQuery(segment, query)) continue;
      userToggledProcess.add(segment.id);
      processOpen.set(segment.id, true);
    }
  },
  { immediate: true },
);
</script>

<style scoped>
.agent-work.live-timeline > :deep(.agent-work-details + :is(.agent-work-content, .agent-progress)),
.agent-work.live-timeline > :deep(.tool-activity-list + :is(.agent-work-content, .agent-progress)) {
  margin-top: 10px;
}

.agent-work.live-timeline > :deep(:is(.agent-work-content, .agent-progress) + .agent-work-details),
.agent-work.live-timeline > :deep(:is(.agent-work-content, .agent-progress) + .tool-activity-list) {
  margin-top: 10px;
}

.agent-work {
  display: flex;
  flex-direction: column;
  gap: 2px;
  width: 100%;
  margin-bottom: 6px;
  box-sizing: border-box;
}
.agent-work :deep(.shell-terminal-card),
.agent-work :deep(.file-diff-card),
.agent-work :deep(.task-list-card.embedded),
.agent-work :deep(.ask-answer-card) {
  margin-left: 0;
  margin-right: 0;
}

.agent-work :deep(.inject-card) {
  margin: 8px 0;
}

.agent-work-fold + :deep(.tool-activity-list) :deep(.generated-image-card),
.agent-work > :deep(.reasoning-block) + :deep(.tool-activity-list) :deep(.generated-image-card) {
  width: fit-content;
  max-width: 100%;
  margin-top: 8px;
}

.agent-work-fold {
  width: 100%;
  margin: 0;
  border: 0;
  background: transparent;
}

.agent-work-fold-summary {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 28px;
  margin: 2px 0;
  cursor: pointer;
  padding: 4px 0;
  border-radius: 6px;
  font-family: var(--peek-font-sans);
  font-size: var(--peek-font-sm, 12px);
  font-weight: 400;
  color: color-mix(in srgb, var(--peek-muted) 35%, var(--peek-faint));
  list-style: none;
  user-select: none;
}

/* While expanded, keep the collapse control reachable no matter how long the
   folded reasoning/tool timeline is — pin it to the top of the scroll
   viewport instead of letting it scroll away with the rest of the body. */
.agent-work-fold-summary.pinned {
  position: sticky;
  top: var(--fold-sticky-top, 0px);
  z-index: 3;
  container-type: scroll-state;
  --fold-surface: var(--peek-list-bg, var(--peek-surface));
}

/* Keep the timeline behind an opaque surface, including the rounded corners. */
.agent-work-fold-summary.pinned::before,
.agent-work-fold-summary.pinned::after {
  content: "";
  position: absolute;
  pointer-events: none;
}

.agent-work-fold-summary.pinned::before {
  z-index: -2;
  inset: calc(-1 * var(--fold-cover-height, 0px)) 0 -8px;
  background: linear-gradient(to bottom, var(--fold-surface) calc(100% - 8px), transparent);
}

.agent-work-fold-summary.pinned::after {
  z-index: -1;
  inset: 0 -6px;
  border-radius: inherit;
  background: color-mix(in srgb, var(--peek-text) 4%, var(--fold-surface));
  box-shadow: 0 1px 0 color-mix(in srgb, var(--peek-text) 7%, transparent);
}

@container not scroll-state(stuck: top) {
  .agent-work-fold-summary.pinned::before,
  .agent-work-fold-summary.pinned::after {
    content: none;
  }
}

.agent-work-fold-summary::-webkit-details-marker {
  display: none;
}

.agent-work-fold-chevron {
  flex: none;
  color: var(--peek-faint);
  transition: transform 160ms ease;
}
.agent-work-fold-label {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.agent-work-fold-chevron.open {
  transform: rotate(90deg);
}

.agent-work-fold-meta {
  margin-left: auto;
  padding-left: 8px;
  font-weight: 500;
  font-size: 11px;
  color: var(--peek-faint);
  white-space: nowrap;
}

.agent-work-fold-body {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 4px 0 10px;
  min-width: 0;
}

.agent-work-fold-body.compact {
  margin-inline-start: 12px;
  padding-inline-start: 15px;
}

.agent-work.has-running-subagent .agent-work-fold-summary {
  color: var(--peek-text);
}
</style>
