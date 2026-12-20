<template>
  <div
    v-if="segments.length"
    class="agent-work"
    :class="{ 'has-running-subagent': hasRunningSubagent }"
  >
    <!-- Live turn: keep chronological interleaving for follow-along. -->
    <template v-if="streaming && !isCompact">
      <AgentWorkSegment
        v-for="(segment, segmentIndex) in liveSegments"
        :key="segment.id"
        :segment="segment"
        :streaming="streaming"
        :follow="streaming && segment.id === lastSegmentId"
        :language="language"
        :show-reasoning-summary="isFirstReasoningSegment(segmentIndex)"
        :show-narration-summary="true"
        :all-activities="activityPool"
        :collapsible="
          !isCompact && segment.type === 'process' && processSegmentCollapsible(segment)
        "
        :process-open="segment.type === 'process' && isProcessOpen(segment.id)"
        :headline="segment.type === 'process' ? processHeadline(segment) : ''"
        :cards-collapsed="displayMode === 'compact'"
        @inspect-subagent="emit('inspectSubagent', $event)"
        @preview-image="emit('previewImage', $event)"
        @edit-from-image="emit('editFromImage', $event)"
        @toggle-process="toggleProcess"
      />
    </template>

    <!-- Completed: fold thinking + tools; keep generated images and the final reply open. -->
    <template v-else>
      <p v-if="currentProgress" class="live-progress-line agent-progress" role="status">
        {{ currentProgress.content }}
      </p>
      <details
        v-if="foldSegments.length"
        class="agent-work-fold"
        :open="foldOpen"
        @toggle="handleFoldToggle"
      >
        <summary class="agent-work-fold-summary" :class="{ pinned: foldOpen }">
          <span class="agent-work-fold-label">{{ foldLabel }}</span>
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
            :show-reasoning-summary="isCompact"
            :show-narration-summary="isCompact"
            :hide-text-preview="isCompact"
            :all-activities="activityPool"
            :collapsible="
              !isCompact && segment.type === 'process' && processSegmentCollapsible(segment)
            "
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
        :show-reasoning-summary="true"
        :show-narration-summary="false"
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
        :class="{ 'live-progress-line': showProgressLine && segment.type === 'content' }"
        :streaming="streaming"
        :follow="false"
        :language="language"
        :show-reasoning-summary="true"
        :show-narration-summary="true"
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
import { ChevronRight } from "@lucide/vue";
import { computed, inject, reactive, ref, watch } from "vue";
import AgentWorkSegment, { type WorkSegment } from "@/components/chat/AgentWorkSegment.vue";
import type { ChatMessage, ToolActivity } from "@/types/chat";
import type { AgentWorkDisplay, AppLanguage } from "@/types/setting";
import { askUserAnswersForActivity, isAskUserTool } from "@/services/chat/askUserAnswer";
import { subagentActivitiesForMessage } from "@/services/chat/subagentPanel";
import { SUBAGENT_TOOLS } from "@/services/chat/subagentTools";
import {
  liveToolLabel,
  countReasoningSegments,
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
const TASK_LIST_TOOLS = new Set(["update_tasks", "todo_write"]);

const processOpen = reactive(new Map<string, boolean>());
const userToggledProcess = reactive(new Set<string>());

const foldOpen = ref(false);
const foldPinned = ref(false);

const streaming = computed(
  () => props.message.status === "pending" || props.message.status === "streaming",
);
const isCompact = computed(() => props.displayMode === "compact");
const waitingForAskUser = computed(
  () =>
    props.message.toolActivities?.some(
      (activity) =>
        isAskUserTool(activity.toolName) &&
        activity.status === "running" &&
        askUserAnswersForActivity(activity, props.message.askUserAnswer).length === 0,
    ) ?? false,
);
const activityPool = computed(() => subagentActivitiesForMessage(props.message));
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
  if (props.displayMode === "compact") return false;
  return SHOWCASE_KINDS.has(activity.kind);
}

function isOperationsActivity(activity: ToolActivity): boolean {
  return (
    SHOWCASE_KINDS.has(activity.kind) && activity.kind !== "shell" && activity.kind !== "image"
  );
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
  return isOperationsActivity(last) === isOperationsActivity(next);
}

function pushActivity(segments: TimelineSegment[], activity: ToolActivity) {
  const kind = segmentKind(activity);
  const operations = isOperationsActivity(activity);
  const last = segments[segments.length - 1];
  if (
    last &&
    last.type === kind &&
    last.operations === operations &&
    last.activities[0] &&
    canMergeActivities(last.activities[0], activity)
  ) {
    if (!last.activities.some((item) => item.id === activity.id)) {
      last.activities.push(activity);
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
  if (activity.toolName !== "run_parallel_subagents") return undefined;
  const tasks = activity.arguments?.tasks;
  if (!Array.isArray(tasks)) return activity.id;
  const prompts = tasks.map((value) => {
    if (typeof value !== "object" || value == null) return "";
    return String((value as Record<string, unknown>).prompt ?? "").trim();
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

/**
 * Once the turn is finished, fold every interleaved reasoning chunk into a
 * single entry so the completed fold stays short.
 */
function coalesceCompletedReasoning(out: TimelineSegment[]): TimelineSegment[] {
  if (streaming.value || isCompact.value) return out;
  const fromMessage = props.message.reasoning?.trim() ?? "";
  const fromSegments = out
    .filter((segment): segment is Extract<TimelineSegment, { type: "reasoning" }> => {
      return segment.type === "reasoning";
    })
    .map((segment) => segment.content)
    .join("");
  const combined = pickFullText(fromMessage, fromSegments);
  const withoutReasoning = out.filter((segment) => segment.type !== "reasoning");
  if (!combined || props.showReasoning === false) return withoutReasoning;

  const firstIdx = out.findIndex((segment) => segment.type === "reasoning");
  const block: TimelineSegment = {
    type: "reasoning",
    id: `${props.message.id}-reasoning-completed`,
    content: combined,
  };
  if (firstIdx <= 0) return [block, ...withoutReasoning];

  const before = out.slice(0, firstIdx).filter((segment) => segment.type !== "reasoning");
  const after = out.slice(firstIdx).filter((segment) => segment.type !== "reasoning");
  return [...before, block, ...after];
}

function pickFullText(fromMessage: string, fromSegments: string): string {
  if (!fromMessage) return fromSegments;
  if (!fromSegments) return fromMessage;
  if (fromMessage === fromSegments) return fromMessage;
  if (fromMessage.startsWith(fromSegments)) return fromMessage;
  if (fromSegments.startsWith(fromMessage)) return fromSegments;
  return fromSegments.length >= fromMessage.length ? fromSegments : fromMessage;
}

/**
 * After tools finish, fold mid-turn narration (content before the last tool)
 * into a collapsed narration block. Only the final reply after the last tool
 * stays outside the completed fold.
 */
function coalesceCompletedNarration(out: TimelineSegment[]): TimelineSegment[] {
  if (streaming.value) return out;
  let lastToolIdx = -1;
  for (let i = 0; i < out.length; i++) {
    if (out[i].type === "process" || out[i].type === "inline" || out[i].type === "ask-answer") {
      lastToolIdx = i;
    }
  }
  if (lastToolIdx < 0) return out;

  const intermediate: string[] = [];
  const kept: TimelineSegment[] = [];
  let insertAt = 0;

  for (let i = 0; i < out.length; i++) {
    const segment = out[i];
    if (segment.type === "content" && i < lastToolIdx) {
      if (segment.content.trim()) intermediate.push(segment.content.trim());
      if (intermediate.length === 1) insertAt = kept.length;
      continue;
    }
    kept.push(segment);
  }

  const joined = intermediate.join("\n\n").trim();
  const hasVisibleReply = kept.some((segment) => segment.type === "content");

  let visibleTail = "";
  let folded = joined;
  if (!hasVisibleReply && intermediate.length > 0) {
    visibleTail = intermediate[intermediate.length - 1] ?? "";
    folded = intermediate.slice(0, -1).join("\n\n").trim();
  }

  if (folded) {
    if (kept[0]?.type === "reasoning") {
      insertAt = Math.max(insertAt, 1);
    }
    kept.splice(insertAt, 0, {
      type: "narration",
      id: `${props.message.id}-narration-completed`,
      content: folded,
    });
  }

  if (visibleTail) {
    kept.push({
      type: "content",
      id: `${props.message.id}-narration-tail`,
      content: visibleTail,
    });
  }

  return kept;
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
  out = withoutRepeatedImages(coalesceCompletedNarration(coalesceCompletedReasoning(out)));
  if (streaming.value && isCompact.value && !hasExplicitProgress.value) {
    // Older updates remain available in the disclosure, in timeline order.
    let foundLatest = false;
    for (let index = out.length - 1; index >= 0; index--) {
      const segment = out[index];
      if (segment.type !== "content") continue;
      if (foundLatest) out[index] = { ...segment, type: "narration" };
      foundLatest = true;
    }
  }
  return out;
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

function isGeneratedImageSegment(segment: TimelineSegment): boolean {
  return (
    (segment.type === "inline" || segment.type === "process") &&
    segment.activities.length > 0 &&
    segment.activities.every((activity) => isImageGenActivity(activity))
  );
}

/** After the turn completes, images stay next to the reply instead of inside the fold. */
function isReplySegment(segment: TimelineSegment): boolean {
  return (
    segment.type === "content" ||
    segment.type === "inject" ||
    segment.type === "ask-answer" ||
    isGeneratedImageSegment(segment)
  );
}

const hasExplicitProgress = computed(() =>
  props.message.workTimeline?.some((item) => item.type === "progress"),
);
const currentProgress = computed(() => {
  if (!streaming.value || !isCompact.value || !hasExplicitProgress.value) return null;
  for (let i = segments.value.length - 1; i >= 0; i--) {
    const segment = segments.value[i];
    if (segment.type === "content") return null;
    if (segment.type === "progress") return segment;
  }
  return null;
});
const preambleSegments = computed(() =>
  segments.value.filter((segment) => !isReplySegment(segment) && segment !== currentProgress.value),
);
const latestEvent = computed(() => {
  const timeline = props.message.workTimeline ?? [];
  for (let i = timeline.length - 1; i >= 0; i--) {
    if (timeline[i].type !== "inject") return timeline[i];
  }
  return undefined;
});

const showProgressLine = computed(() => {
  if (!streaming.value || !isCompact.value || hasExplicitProgress.value) return false;
  if (visibleActivities.value.some((activity) => activity.status === "running")) return true;
  const phase = latestEvent.value?.type;
  return phase === "tool" || phase === "reasoning";
});

const replySegments = computed(() =>
  segments.value.filter(isReplySegment).map((segment) => {
    if (!showProgressLine.value || segment.type !== "content") return segment;
    const text = segment.content.trimEnd();
    return { ...segment, content: text.slice(text.lastIndexOf("\n") + 1) };
  }),
);

/** Tool timelines stay behind the execution-process switch. Image cards stay visible. */
function isQuietSegment(segment: TimelineSegment): boolean {
  if (segment.type === "process" || segment.type === "narration") return false;
  if (segment.type === "inline") {
    return segment.activities.every((activity) => isImageGenActivity(activity));
  }
  return true;
}

const liveSegments = computed(() =>
  props.showExecutionProcess ? segments.value : segments.value.filter(isQuietSegment),
);
const quietPreamble = computed(() =>
  props.showExecutionProcess
    ? []
    : preambleSegments.value.filter((segment) => segment.type === "reasoning"),
);

const foldSegments = computed(() =>
  props.showExecutionProcess ? preambleSegments.value : isCompact.value ? quietPreamble.value : [],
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
  return tr(language, "worked");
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

function isFirstReasoningSegment(index: number) {
  const list = liveSegments.value;
  for (let i = 0; i < index; i++) {
    if (list[i]?.type === "reasoning") return false;
  }
  return true;
}

function processSegmentCollapsible(segment: Extract<TimelineSegment, { type: "process" }>) {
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
  return summarizeProcessActivities(segment.activities, language);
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
  if (waitingForAskUser.value) return true;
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
    if (!foldPinned.value) {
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
      if (!segment.activities.some((activity) => activityMatchesQuery(activity, query))) continue;
      userToggledProcess.add(segment.id);
      processOpen.set(segment.id, true);
    }
  },
  { immediate: true },
);
</script>

<style scoped>
.agent-work {
  display: flex;
  flex-direction: column;
  gap: 2px;
  width: 100%;
  margin-bottom: 6px;
  box-sizing: border-box;
}
.live-progress-line {
  order: -1;
  min-width: 0;
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 1;
  overflow: hidden;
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
  font-weight: 500;
  color: var(--peek-muted);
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
  gap: 4px;
  padding: 4px 10px 6px;
}

.agent-work-fold-body.compact {
  margin-inline-start: 12px;
  padding-inline-start: 15px;
}

.agent-work.has-running-subagent .agent-work-fold-summary {
  color: var(--peek-text);
}
</style>
