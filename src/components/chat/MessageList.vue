<template>
  <div
    class="message-list-shell"
    :class="[
      { 'has-find': findOpen, 'has-history': hasMessageHistory },
      `page-style-${pageStyle || 'work'}`,
    ]"
  >
    <div
      v-if="findOpen"
      class="conversation-find-bar"
      role="search"
      :aria-label="tr(settingStore.language, 'findInConversation')"
    >
      <input
        ref="findInputRef"
        v-model="findQuery"
        class="conversation-find-input"
        type="text"
        :placeholder="tr(settingStore.language, 'findPlaceholder')"
        spellcheck="false"
        autocomplete="off"
        @keydown="onFindInputKeydown"
      />
      <span
        class="conversation-find-count"
        :class="{ empty: Boolean(findQuery.trim()) && findHits.length === 0 }"
      >
        {{ findCountLabel }}
      </span>
      <button
        type="button"
        class="conversation-find-btn"
        :title="tr(settingStore.language, 'findPrevious')"
        :aria-label="tr(settingStore.language, 'findPrevious')"
        :disabled="findHits.length === 0"
        @click="prevFind"
      >
        <ChevronUp :size="14" :stroke-width="2" />
      </button>
      <button
        type="button"
        class="conversation-find-btn"
        :title="tr(settingStore.language, 'findNext')"
        :aria-label="tr(settingStore.language, 'findNext')"
        :disabled="findHits.length === 0"
        @click="nextFind"
      >
        <ChevronDown :size="14" :stroke-width="2" />
      </button>
      <button
        type="button"
        class="conversation-find-btn"
        :title="tr(settingStore.language, 'findClose')"
        :aria-label="tr(settingStore.language, 'findClose')"
        @click="closeFind"
      >
        <X :size="14" :stroke-width="2" />
      </button>
    </div>

    <MessageHistoryRail
      v-if="hasMessageHistory && !findOpen"
      :key="sessionId"
      :messages="userMessages"
      :active-id="activeUserMessageId"
      :language="settingStore.language"
      :message-title="messagePreview"
      :reply-summary="replySummary"
      @jump="jumpToHistory"
      @wheel-list="scrollFromHistory"
    >
      <template #actions="{ message }">
        <button
          v-if="userContent(message).message.trim()"
          type="button"
          class="message-preview-copy"
          :class="copyButtonClass(message.id)"
          :title="copyButtonLabel(message.id)"
          :aria-label="copyButtonLabel(message.id)"
          @click.stop="copyMessage(message, 'user')"
        >
          <Check
            v-if="copyStatus?.id === message.id && copyStatus.state === 'copied'"
            :size="13"
            :stroke-width="2"
          />
          <Copy v-else :size="13" :stroke-width="2" />
        </button>
      </template>
    </MessageHistoryRail>

    <Transition name="scroll-to-bottom">
      <button
        v-if="showScrollToBottom !== false && !stickToBottom && displayItems.length"
        type="button"
        class="scroll-to-bottom"
        :aria-label="tr(settingStore.language, 'scrollToBottom')"
        @click="scrollToLatest"
      >
        <ArrowDown :size="16" :stroke-width="1.75" />
      </button>
    </Transition>

    <div
      ref="listRef"
      class="message-list peek-scrollbar"
      data-tauri-drag-region="false"
      @scroll="handleScroll"
      @pointerdown.passive="endHistoryJump"
      @wheel.passive="handleWheel"
      @keydown="handleKeydown"
    >
      <div ref="contentRef" class="message-list-content">
        <div
          v-if="hasOlderHistory || loadingOlderHistory || hiddenLoadedTurns > 0"
          class="load-earlier-row"
        >
          <button
            type="button"
            class="load-earlier"
            :disabled="loadingOlderHistory"
            @click="loadEarlierMessages"
          >
            <span v-if="loadingOlderHistory" class="load-earlier-spinner" aria-hidden="true" />
            {{
              tr(
                settingStore.language,
                hiddenLoadedTurns > 0 ? "showEarlierMessages" : "loadEarlierMessages",
              )
            }}
          </button>
        </div>
        <div v-if="displayItems.length === 0 && !inlineConversation" class="empty-thread">
          {{ emptyThreadPrompt }}
        </div>
        <div
          v-for="(turn, turnIndex) in renderedTurns.items"
          :key="turn.key"
          class="chat-turn"
          :data-turn-user-id="turn.user?.message.id"
          :class="{ 'is-first-turn': renderedTurns.start + turnIndex === 0 }"
          v-memo="turnMemoDeps(turn, renderedTurns.start + turnIndex)"
          :ref="(el) => bindTurnHead(turn.key, el)"
        >
          <p v-if="chatDayLabel(turn, turnIndex)" class="chat-day-label">
            {{ chatDayLabel(turn, turnIndex) }}
          </p>
          <div
            v-if="turn.user || turnBuildHost(turn)"
            class="chat-turn-sticky-sentinel"
            aria-hidden="true"
          />
          <div
            v-if="turn.user || turnBuildHost(turn)"
            class="chat-turn-head"
            :class="{ 'is-stuck': isTurnHeadStuck(turn.key) }"
          >
            <article
              v-if="turn.user"
              class="message-item user"
              :class="{
                'reply-target':
                  inlineConversation &&
                  turn.user.message.fromQueue &&
                  turn.body.some(
                    (item) =>
                      item.kind === 'assistant' &&
                      (item.message.status === 'pending' || item.message.status === 'streaming'),
                  ),
              }"
              :data-message-id="turn.user.message.id"
            >
              <UserAvatar v-if="inlineConversation" class="user-message-avatar" />
              <UserMessageCard
                class="user-turn"
                :message="turn.user.message"
                :session-id="sessionId ?? ''"
                :workspace-root="workspaceRoot"
                :can-resend="Boolean(checkpointFor(turn.user.message))"
                :busy="rewindBusy"
                :inline-edit="inlineConversation"
                @preview="previewImage"
                @jump-to-reply="jumpToHistory"
                @resend="
                  (text) => {
                    const user = turn.user;
                    if (user) void resendUserMessage(user.message, text);
                  }
                "
                @rewind="
                  () => {
                    const user = turn.user;
                    if (user) void confirmRewind(user.message);
                  }
                "
              />
              <button
                v-if="
                  isScheduledSessionId(turn.user.message.sessionId) &&
                  userContent(turn.user.message).message
                "
                type="button"
                class="message-action-btn user-reply-action"
                :title="tr(settingStore.language, 'quoteReply')"
                :aria-label="tr(settingStore.language, 'quoteReply')"
                @click="
                  emit('reply', {
                    id: turn.user.message.id,
                    text: userContent(turn.user.message).message,
                  })
                "
              >
                <Reply :size="15" />
              </button>
            </article>
            <template v-if="inlineConversation">
              <article
                v-for="guidance in turn.body.filter((item) => item.kind === 'inject')"
                :key="guidance.key"
                class="message-item user guided-user-message"
                :data-message-id="guidance.message.id"
              >
                <UserAvatar class="user-message-avatar" />
                <div class="guided-user-content">
                  <span class="queue-state">{{ tr(settingStore.language, "guidedMessage") }}</span>
                  <UserMessageCard
                    :message="guidance.message"
                    :session-id="sessionId ?? ''"
                    :can-resend="false"
                    :busy="false"
                    inline-edit
                    @preview="previewImage"
                  />
                </div>
              </article>
            </template>
            <PlanApprovalCard
              v-if="turnBuildHost(turn)"
              class="turn-head-build"
              variant="build"
              v-bind="turnBuildCardBind(turn)"
              @preview-plan="$emit('reviewPlan')"
            />
          </div>
          <template v-for="item in turn.body" :key="item.key">
            <article
              v-if="item.kind === 'inject' && !inlineConversation"
              class="message-item inject"
              :data-message-id="item.message.id"
            >
              <SoftInjectCard :message="item.message" />
            </article>
            <article
              v-else-if="item.kind === 'assistant'"
              class="message-item assistant"
              :class="{ 'scheduled-reply': isScheduledSessionId(item.message.sessionId) }"
              :data-message-id="item.message.id"
            >
              <AvatarFrame
                v-if="inlineConversation"
                class="reply-model-icon"
                :title="replyModelId(item.message)"
                aria-hidden="true"
              >
                <component :is="replyModelIcon(item.message)" :size="22" />
              </AvatarFrame>
              <div class="assistant-bubble">
                <button
                  v-if="inlineConversation && turn.user?.message.fromQueue"
                  type="button"
                  class="reply-message-reference"
                  @click="scrollToMessage(turn.user.message.id)"
                >
                  {{
                    tr(settingStore.language, "replyToMessage", {
                      message: messagePreview(turn.user.message),
                    })
                  }}
                </button>
                <AgentWorkDetails
                  :message="item.message"
                  :hide-timeline-inject="inlineConversation"
                  :language="settingStore.language"
                  :show-reasoning="settingStore.showReasoning"
                  :show-execution-process="settingStore.showExecutionProcess"
                  :display-mode="settingStore.agentWorkDisplay"
                  :suppress-content="needsProviderSetup(item.message)"
                  @inspect-subagent="emit('inspectSubagent', $event)"
                  @preview-image="emit('previewImage', $event)"
                  @edit-from-image="emit('editFromImage', $event)"
                />
                <ComputerUseApprovalCard
                  v-if="
                    askUser &&
                    computerUsePending &&
                    submitAskAnswer &&
                    askHostId === item.message.id
                  "
                  :key="askUser.requestId"
                  :session="askUser"
                  :language="settingStore.language"
                  :submit-answer="submitAskAnswer"
                />
                <AskUserCard
                  v-else-if="askUser && submitAskAnswer && askHostId === item.message.id"
                  :key="askUser.requestId"
                  :session="askUser"
                  :language="settingStore.language"
                  :submit-answer="submitAskAnswer"
                />
                <PlanApprovalCard
                  v-if="showCreatedPlanCard(item.message)"
                  variant="proposal"
                  :title="planCardTitle(item.message)"
                  :summary="planCardSummary(item.message)"
                  :busy="planBusy || isSessionSending"
                  :show-actions="canApprovePlan(item.message)"
                  @approve="approvePlanMode"
                  @reject="rejectPlanMode"
                  @preview-plan="$emit('reviewPlan')"
                />
                <ImageAnalysisDetails
                  v-for="(analysis, idx) in imageAnalysesForAssistant(item.message)"
                  :key="`${item.message.id}-analysis-${idx}`"
                  :model="analysis.model"
                  :text="analysis.text"
                />
                <EnvironmentContextCard
                  v-if="item.message.environmentContext"
                  :context="item.message.environmentContext"
                />
                <ProviderSetupCard
                  v-else-if="needsProviderSetup(item.message)"
                  @open-providers="openProviderSettings"
                  @saved="retryAfterProviderSetup(item.message)"
                />
                <AssistantActivityIndicator
                  v-if="activityLabel(item.message)"
                  :label="activityLabel(item.message)!"
                  :icon="activityIcon(item.message)"
                />
                <CodeChangesSummary
                  v-if="item.message.status === 'done'"
                  :message="item.message"
                  :can-undo="Boolean(checkpointForAssistant(item.message))"
                  :busy="rewindBusy"
                  @undo="confirmAssistantRewind(item.message)"
                  @review="$emit('reviewChanges')"
                  @review-file="$emit('reviewFile', $event)"
                />
                <PresentedFiles
                  v-if="item.message.status === 'done'"
                  :message="item.message"
                  :separate-bubbles="isScheduledSessionId(item.message.sessionId)"
                  @reply="emit('reply', { id: item.message.id, text: $event })"
                  @preview-image="emit('previewImage', $event)"
                />
                <div
                  v-if="
                    item.message.content.trim() ||
                    processingDuration(item.message) ||
                    (settingStore.showTokenBudget && turnTokenCount(item)) ||
                    (settingStore.showCacheHit && turnCacheHit(item) != null) ||
                    canBranchMessage(item.message)
                  "
                  class="message-actions assistant-message-actions"
                >
                  <button
                    v-if="
                      isScheduledSessionId(item.message.sessionId) &&
                      item.message.content.trim() &&
                      !isPending(item.message)
                    "
                    type="button"
                    class="message-action-btn"
                    :title="tr(settingStore.language, 'quoteReply')"
                    :aria-label="tr(settingStore.language, 'quoteReply')"
                    @click="emit('reply', { id: item.message.id, text: item.message.content })"
                  >
                    <Reply :size="15" />
                  </button>
                  <template v-if="processingDuration(item.message)">
                    <span
                      class="turn-mascot"
                      :title="turnMascotTitle(item.message)"
                      aria-hidden="true"
                    >
                      <MascotFace
                        eyes-only
                        :state="messageMascotState(item.message)"
                        :follow-pointer="false"
                      />
                    </span>
                    <span v-if="turnMascotLabel(item.message)" class="turn-state">
                      {{ turnMascotLabel(item.message) }}
                    </span>
                  </template>
                  <span v-if="processingDuration(item.message)" class="processing-duration">
                    {{
                      tr(settingStore.language, "processedFor", {
                        duration: processingDuration(item.message)!,
                      })
                    }}
                  </span>
                  <span
                    v-if="settingStore.showTokenBudget && turnTokenCount(item)"
                    class="token-usage"
                    :title="tokenEstimateTitle(turnTokenCount(item))"
                  >
                    ≈ {{ formatTokenCount(turnTokenCount(item), settingStore.language) }} tokens
                  </span>
                  <span
                    v-if="settingStore.showCacheHit && turnCacheHit(item) != null"
                    class="cache-hit"
                    :title="turnCacheHitTitle(item)"
                  >
                    {{
                      tr(settingStore.language, "tokens.cacheHit", {
                        percent: turnCacheHit(item) ?? 0,
                      })
                    }}
                  </span>
                  <button
                    v-if="item.message.content.trim()"
                    type="button"
                    class="message-action-btn"
                    :class="copyButtonClass(item.message.id)"
                    :aria-label="copyButtonLabel(item.message.id)"
                    :title="copyButtonLabel(item.message.id)"
                    @click.stop="copyMessage(item.message, 'assistant')"
                  >
                    <Check
                      v-if="copyStatus?.id === item.message.id && copyStatus.state === 'copied'"
                      :size="14"
                      :stroke-width="2"
                      aria-hidden="true"
                    />
                    <Copy v-else :size="14" :stroke-width="2" aria-hidden="true" />
                  </button>
                  <button
                    v-if="canBranchMessage(item.message)"
                    type="button"
                    class="message-action-btn"
                    :aria-label="tr(settingStore.language, 'branchConversation')"
                    :title="tr(settingStore.language, 'branchConversation')"
                    @click.stop="branchFromMessage(item)"
                  >
                    <GitBranch :size="14" :stroke-width="2" aria-hidden="true" />
                  </button>
                </div>
                <time
                  v-if="inlineConversation && item.message.timestamp > 0"
                  class="message-timestamp"
                  :datetime="new Date(item.message.timestamp).toISOString()"
                >
                  {{ new Date(item.message.timestamp).toLocaleString(settingStore.language) }}
                </time>
              </div>
            </article>
          </template>
        </div>
        <section
          v-if="inlineConversation && queuedMessages.length"
          class="queued-user-messages"
          :aria-label="tr(settingStore.language, 'queueNav')"
        >
          <article
            v-for="(message, index) in queuedMessages"
            :key="message.id"
            class="message-item user queued-user-message"
          >
            <UserAvatar class="user-message-avatar" />
            <UserMessageCard
              class="user-turn"
              :message="message"
              :session-id="sessionId ?? ''"
              :workspace-root="workspaceRoot"
              :can-resend="true"
              :busy="Boolean(sessionId && chatStore.stagedDispatching[sessionId])"
              queued
              inline-edit
              @preview="previewImage"
              @resend="
                (text) =>
                  sessionId && chatStore.editStagedMessage(sessionId, index, message.content, text)
              "
              @remove="sessionId && chatStore.removeStagedMessage(sessionId, index)"
              @guide="sessionId && chatStore.guideStagedMessage(sessionId, index)"
            />
          </article>
        </section>
        <ComputerUseApprovalCard
          v-if="askUser && computerUsePending && submitAskAnswer && !askHostId"
          :key="askUser.requestId"
          :session="askUser"
          :language="settingStore.language"
          :submit-answer="submitAskAnswer"
        />
        <AskUserCard
          v-else-if="askUser && submitAskAnswer && !askHostId"
          :key="askUser.requestId"
          :session="askUser"
          :language="settingStore.language"
          :submit-answer="submitAskAnswer"
        />
        <slot name="composer" />
        <div class="turn-spacer" aria-hidden="true" />
      </div>
    </div>

    <AppConfirmDialog ref="confirmDialogRef" />
  </div>
</template>

<script setup lang="ts">
import {
  computed,
  nextTick,
  onMounted,
  onUnmounted,
  provide,
  ref,
  watch,
  type Component,
} from "vue";
import { markdownWorkspaceRoot } from "@/services/chat/localImageSrc";
import {
  ArrowDown,
  Bot,
  Check,
  ChevronDown,
  ChevronUp,
  Copy,
  GitBranch,
  Paintbrush,
  Reply,
  X,
} from "@lucide/vue";
import AgentWorkDetails from "@/components/chat/AgentWorkDetails.vue";
import CodeChangesSummary from "@/components/chat/CodeChangesSummary.vue";
import PresentedFiles from "@/components/chat/PresentedFiles.vue";
import { isScheduledSessionId } from "@/services/chat/subagentSession";
import PlanApprovalCard from "@/components/chat/PlanApprovalCard.vue";
import AssistantActivityIndicator from "@/components/chat/AssistantActivityIndicator.vue";
import MascotFace from "@/components/icons/MascotFace.vue";
import AskUserCard from "@/components/chat/AskUserCard.vue";
import ComputerUseApprovalCard from "@/components/chat/ComputerUseApprovalCard.vue";
import { computerUseAsk } from "@/services/chat/computerUseAsk";
import type { AskUserSession } from "@/composables/chat/useAskUserFlow";
import ImageAnalysisDetails from "@/components/chat/ImageAnalysisDetails.vue";
import EnvironmentContextCard from "@/components/chat/EnvironmentContextCard.vue";
import ProviderSetupCard from "@/components/chat/ProviderSetupCard.vue";
import UserMessageCard from "@/components/chat/UserMessageCard.vue";
import UserAvatar from "@/components/chat/UserAvatar.vue";
import AvatarFrame from "@/components/chat/AvatarFrame.vue";
import { getModelIcon } from "@/lib/providerIcons";
import { useChatModelStore } from "@/stores/chatModel";
import SoftInjectCard from "@/components/chat/SoftInjectCard.vue";
import { AppConfirmDialog } from "@/components/ui/confirm-dialog";
import {
  chatCancel,
  openSettings as ipcOpenSettings,
  rewindSession,
  setPlanMode,
} from "@/services/ipc";
import { useSettingStore } from "@/stores/setting";
import { useChatStore } from "@/stores/chat";
import { useChatSessionsStore } from "@/stores/chatSessions";
import type { ChatMessage, CheckpointInfo, TaskItem } from "@/types/chat";
import type { ChatPageStyle } from "@/types/setting";
import {
  parseSelectionAttachment,
  replaceUserVisibleText,
} from "@/services/chat/selectionAttachment";
import { extractAttachedFileChips, type AttachedFileChip } from "@/services/chat/attachFiles";
import { isSoftInjectContent, stripSoftInjectMarker } from "@/services/chat/softInject";
import { withTimelineInject } from "@/stores/chatStream";
import {
  isWaitingForAskUser,
  MASCOT_STATE_LABEL_KEYS,
  turnMascotState,
} from "@/services/chat/mascotState";
import { isCompactionSummary } from "@/services/chat/compactMarker";
import {
  extractPlanTitle,
  isCreatedPlanMessage,
  isPlanExecutePrompt,
  planApprovePrompt,
  planCardCopy,
  planPathFromMessages,
  savePlanFromMessage,
  tasksFromMessage,
} from "@/services/chat/planProposal";
import { tr } from "@/services/i18n";
import { createLogger } from "@/services/logger";
import { copyText } from "@/services/clipboard";
import {
  estimateMessageTokens,
  formatTokenCount,
  promptCacheHitPercent,
  promptTokenTotal,
} from "@/services/chat/tokenEstimate";
import { isConfigureProviderError } from "@/services/chat/ensureDefaultModel";
import { useConversationSearch } from "@/composables/chat/useConversationSearch";
import MessageHistoryRail from "./MessageHistoryRail.vue";
import { useMessagePreviewRail } from "@/composables/chat/useMessagePreviewRail";
import { useMessageScroll } from "@/composables/chat/useMessageScroll";
import { useTurnHeadSticky } from "@/composables/chat/useTurnHeadSticky";
import { isImageGenActivity } from "@/services/chat/toolActivityEnrichment";
import { useAppStore } from "@/stores/app";
import { storeToRefs } from "pinia";

type DisplayItem =
  | { kind: "user"; key: string; message: ChatMessage }
  | { kind: "assistant"; key: string; message: ChatMessage }
  | { kind: "inject"; key: string; message: ChatMessage };

type DisplayTurn = {
  key: string;
  user: Extract<DisplayItem, { kind: "user" }> | null;
  body: Array<Extract<DisplayItem, { kind: "assistant" | "inject" }>>;
};

function turnAssistants(turn: DisplayTurn) {
  return turn.body.filter(
    (item): item is Extract<DisplayItem, { kind: "assistant" }> => item.kind === "assistant",
  );
}
function previewImage(url: string) {
  emit("previewImage", url);
}

const props = defineProps<{
  messages: ChatMessage[];
  sessionId?: string;
  workspaceName?: string;
  workspaceRoot?: string;
  checkpoints?: CheckpointInfo[];
  inlineConversation?: boolean;
  measureContentHeight?: boolean;
  showScrollToBottom?: boolean;
  pageStyle?: ChatPageStyle;
  askUser?: AskUserSession | null;
  interactionWaitTimes?: ReadonlyMap<string, { elapsed: number; startedAt?: number }>;
  submitAskAnswer?: (answer: string) => Promise<void>;
}>();
const workspaceName = computed(() => props.workspaceName?.trim() || "");
provide(
  markdownWorkspaceRoot,
  computed(() => props.workspaceRoot?.trim() || ""),
);
const emptyThreadPrompt = computed(() =>
  workspaceName.value
    ? tr(settingStore.language, "emptyWorkspaceThread", { workspace: workspaceName.value })
    : tr(settingStore.language, "emptyThreadGeneral"),
);
const emit = defineEmits<{
  reply: [target: import("@/services/chat/selectionAttachment").MessageReply];
  contentHeight: [height: number];
  rewound: [
    payload: {
      text: string;
      images?: string[];
      attachedFiles?: AttachedFileChip[];
      resend?: boolean;
    },
  ];
  branch: [messageId: string];
  reviewChanges: [];
  reviewFile: [path: string];
  reviewPlan: [];
  inspectSubagent: [activityId: string];
  previewImage: [source: string];
  editFromImage: [payload: import("@/services/chat/imageEditReference").ImageEditReferencePayload];
}>();
const settingStore = useSettingStore();
const appStore = useAppStore();
const chatStore = useChatStore();
const chatSessionsStore = useChatSessionsStore();
const replyModels = new Map<string, string>();
const chatModelStore = useChatModelStore();
function replyModelId(message: ChatMessage) {
  const captured = replyModels.get(message.id);
  if (captured) return captured;
  const model = chatStore.sessionCompose[message.sessionId]?.chatModel || settingStore.chatModel;
  if (model) replyModels.set(message.id, model);
  return model || "";
}
function replyModelIcon(message: ChatMessage) {
  const id = replyModelId(message);
  const model = chatModelStore.models.find((entry) => entry.id === id);
  return getModelIcon(model ?? { id }) || Bot;
}
const log = createLogger("message-list");
const { sending } = storeToRefs(chatStore);
const planBusy = ref(false);

const isSessionSending = computed(() => Boolean(props.sessionId && sending.value[props.sessionId]));
/** Plan message that was approved — keep the checklist visible while it runs. */
const approvedPlanMessageId = ref<string | null>(null);
/** Plan message rejected by user. */
const rejectedPlanMessageId = ref<string | null>(null);

watch(
  () => props.sessionId,
  () => {
    replyModels.clear();
    approvedPlanMessageId.value = null;
    rejectedPlanMessageId.value = null;
    stickToBottom.value = true;
  },
);

const confirmDialogRef = ref<InstanceType<typeof AppConfirmDialog> | null>(null);

function needsProviderSetup(message: ChatMessage): boolean {
  return message.status === "error" && isConfigureProviderError(message.content);
}

function userTextBefore(assistant: ChatMessage): string {
  const index = props.messages.findIndex((item) => item.id === assistant.id);
  for (let cursor = index - 1; cursor >= 0; cursor -= 1) {
    const message = props.messages[cursor];
    if (message && normalizeRole(message.role) === "user") return message.content.trim();
  }
  return "";
}

async function retryAfterProviderSetup(assistant: ChatMessage) {
  const sessionId = props.sessionId;
  const text = userTextBefore(assistant);
  if (!sessionId || !text) return;
  await chatStore.send(text, sessionId, { staged: true, retryStaged: true });
}

function openProviderSettings() {
  appStore.openSettings("provider");
  void ipcOpenSettings().catch(() => {
    // Workbench may already be focused; app-store signal still opens settings.
  });
}

const planModeActive = computed(() =>
  Boolean(props.sessionId && chatStore.sessionPlanMode[props.sessionId]),
);

const lastDoneAssistantId = computed(() => {
  for (let i = props.messages.length - 1; i >= 0; i -= 1) {
    const message = props.messages[i];
    if (!message) continue;
    if (String(message.role).toLowerCase() === "assistant" && message.status === "done") {
      return message.id;
    }
  }
  return null;
});

const lastAssistantId = computed(() => {
  for (let i = props.messages.length - 1; i >= 0; i -= 1) {
    const message = props.messages[i];
    if (message && String(message.role).toLowerCase() === "assistant") return message.id;
  }
  return null;
});

function planTasksForMessage(message: ChatMessage, preferLive = false): TaskItem[] {
  const fromMessage = tasksFromMessage(message);
  if (preferLive && props.sessionId && shouldBindLiveTasks(message, fromMessage)) {
    const live = chatStore.sessionTasks[props.sessionId];
    if (live?.length) return live;
  }
  return fromMessage;
}

function shouldBindLiveTasks(message: ChatMessage, fromMessage: TaskItem[]): boolean {
  if (fromMessage.length) return true;
  const user = precedingUserMessage(message);
  return Boolean(
    user && isPlanExecutePrompt(userContent(user).message || String(user.content ?? "")),
  );
}

function planCardTitle(message: ChatMessage) {
  const fallback = tr(settingStore.language, "planProposalTitle");
  if (savePlanFromMessage(message)) return planCardCopy(message, fallback).title;
  const plan = props.sessionId ? chatStore.sessionPlans[props.sessionId] : undefined;
  if (plan?.content) return extractPlanTitle(plan.content) || fallback;
  return planCardCopy(message, fallback).title;
}

function planCardSummary(message: ChatMessage) {
  const copy = planCardCopy(message, tr(settingStore.language, "planProposalTitle"));
  if (copy.summary) return copy.summary;
  if (isPlanGateStopMessage(message) && !savePlanFromMessage(message)) {
    return tr(settingStore.language, "planModeNoTasksYet");
  }
  return copy.summary;
}

function hasUserMessageAfter(messageId: string): boolean {
  const idx = props.messages.findIndex((message) => message.id === messageId);
  if (idx === -1) return false;
  for (let i = idx + 1; i < props.messages.length; i += 1) {
    const message = props.messages[i];
    if (message && String(message.role).toLowerCase() === "user") return true;
  }
  return false;
}

function isApprovedPlan(message: ChatMessage): boolean {
  return message.id === approvedPlanMessageId.value;
}

function isPlanGateStopMessage(message: ChatMessage): boolean {
  return message.content.includes("计划尚未批准");
}

function hasApprovablePlan(message: ChatMessage): boolean {
  return isCreatedPlanMessage(message) || isPlanGateStopMessage(message);
}

function canApprovePlan(message: ChatMessage): boolean {
  if (isApprovedPlan(message) || message.id === rejectedPlanMessageId.value) return false;
  if (hasUserMessageAfter(message.id)) return false;
  return hasApprovablePlan(message);
}

function isLivePlanHost(message: ChatMessage): boolean {
  const status = message.status;
  if (status === "pending" || status === "streaming") return true;
  return isSessionSending.value && lastAssistantId.value === message.id;
}

function showCreatedPlanCard(message: ChatMessage): boolean {
  return isCreatedPlanMessage(message) || isPlanGateStopMessage(message);
}

function showBuildTodoCard(message: ChatMessage): boolean {
  if (isCreatedPlanMessage(message)) return false;
  return planTasksForMessage(message, isLivePlanHost(message)).length > 0;
}

function turnBuildHost(turn: DisplayTurn) {
  const assistants = turnAssistants(turn);
  const live = assistants.find(
    (item) => showBuildTodoCard(item.message) && isLivePlanHost(item.message),
  );
  if (live) return live;
  for (let i = assistants.length - 1; i >= 0; i -= 1) {
    const item = assistants[i];
    if (item && showBuildTodoCard(item.message)) return item;
  }
  return null;
}

function turnBuildCardBind(turn: DisplayTurn) {
  const host = turnBuildHost(turn);
  if (!host) return { title: "", tasks: [] as TaskItem[] };
  return {
    title: planCardTitle(host.message),
    tasks: planTasksForMessage(host.message, isLivePlanHost(host.message)),
  };
}

/** If Agent left a pending plan checklist but the gate never flipped, recover it. */
function ensurePlanGateForPendingChecklist() {
  if (!props.sessionId || planBusy.value || isSessionSending.value) return;
  const messageId = lastDoneAssistantId.value;
  if (
    !messageId ||
    messageId === approvedPlanMessageId.value ||
    messageId === rejectedPlanMessageId.value
  )
    return;
  if (hasUserMessageAfter(messageId)) return;
  const message = props.messages.find((item) => item.id === messageId);
  if (!message) return;
  if (!hasApprovablePlan(message)) return;
  if (!planModeActive.value) {
    chatStore.setSessionPlanMode(props.sessionId, true);
    void setPlanMode(props.sessionId, true).catch((error) => {
      log.warn("recover plan gate for pending checklist failed", error);
    });
  }
}

watch(
  () =>
    [
      props.sessionId,
      lastDoneAssistantId.value,
      isSessionSending.value,
      planModeActive.value,
      props.messages
        .map((message) => `${message.id}:${message.status}:${message.toolActivities?.length ?? 0}`)
        .join("|"),
      JSON.stringify(props.sessionId ? (chatStore.sessionTasks[props.sessionId] ?? []) : []),
    ] as const,
  () => {
    ensurePlanGateForPendingChecklist();
  },
);

async function approvePlanMode() {
  if (!props.sessionId || planBusy.value || sending.value?.[props.sessionId]) return;
  planBusy.value = true;
  try {
    // Keep the checklist on this plan message; hide only the approve actions.
    if (lastDoneAssistantId.value) {
      approvedPlanMessageId.value = lastDoneAssistantId.value;
    }
    rejectedPlanMessageId.value = null;
    // Ensure writers unlock even if the gate was recovered only on the frontend.
    if (!planModeActive.value) {
      chatStore.setSessionPlanMode(props.sessionId, true);
      await setPlanMode(props.sessionId, true).catch(() => undefined);
    }
    // The approve prompt must name the real plan file: save_plan defaults to
    // .anya/plans/<stamp>-<slug>.md unless the agent passed an explicit path.
    const planPath =
      chatStore.sessionPlans[props.sessionId]?.path || planPathFromMessages(props.messages);
    await chatStore.send(planApprovePrompt(settingStore.language, planPath), props.sessionId, {
      skipAutoPlan: true,
      resumePlan: true,
    });
    chatStore.setCompose(props.sessionId, { chatMode: "agent" });
  } catch (error) {
    log.error("approve plan mode failed", error);
  } finally {
    planBusy.value = false;
  }
}

async function rejectPlanMode() {
  if (!props.sessionId || planBusy.value) return;
  if (lastDoneAssistantId.value) {
    rejectedPlanMessageId.value = lastDoneAssistantId.value;
  }
  await setPlanMode(props.sessionId, false).catch(() => undefined);
  chatStore.setSessionPlanMode(props.sessionId, false);
}

const visibleMessages = computed(() =>
  props.messages.filter((message) => {
    const role = String(message.role).toLowerCase();
    if (role === "system" || role === "tool" || message.id.startsWith("compact-")) return false;
    // Live content changes should invalidate its bubble, not rebuild every turn.
    if (message.status === "pending" || message.status === "streaming") return true;
    return !isCompactionSummary(message);
  }),
);

const displayItems = computed((): DisplayItem[] => {
  const items: DisplayItem[] = [];
  for (const message of visibleMessages.value) {
    if (isUserMessage(message)) {
      items.push({
        kind: isSoftInjectMessage(message) ? "inject" : "user",
        key: message.id,
        message,
      });
      continue;
    }
    items.push({
      kind: "assistant",
      key: message.id,
      message,
    });
  }
  return items;
});

const computerUsePending = computed(() => computerUseAsk(props.askUser));

const askHostId = computed(() => {
  if (!props.askUser) return undefined;
  for (let index = displayItems.value.length - 1; index >= 0; index--) {
    const item = displayItems.value[index];
    if (item.kind === "assistant" && isPending(item.message)) return item.message.id;
  }
  return undefined;
});

const displayTurns = computed((): DisplayTurn[] => {
  void lastDoneAssistantId.value;
  void approvedPlanMessageId.value;
  if (props.sessionId) {
    void chatStore.sessionTasks[props.sessionId];
    void chatStore.sessionPlans[props.sessionId];
    void chatStore.sessionPlanMode[props.sessionId];
  }
  const turns: DisplayTurn[] = [];
  let current: DisplayTurn | null = null;
  for (const item of displayItems.value) {
    if (item.kind === "user") {
      if (current) turns.push(current);
      current = { key: `turn-${item.key}`, user: item, body: [] };
      continue;
    }
    if (item.kind === "inject") {
      if (props.inlineConversation && current) {
        current.body.push(item);
        continue;
      }
      if (current) {
        let assistantIndex = -1;
        for (let index = current.body.length - 1; index >= 0; index -= 1) {
          if (current.body[index]?.kind === "assistant") {
            assistantIndex = index;
            break;
          }
        }
        if (assistantIndex !== -1) {
          const assistant = current.body[assistantIndex]!;
          current.body[assistantIndex] = {
            ...assistant,
            message: withTimelineInject(assistant.message, item.message),
          };
          continue;
        }
        current.body.push(item);
      } else {
        current = { key: `turn-${item.key}`, user: null, body: [item] };
      }
      continue;
    }
    if (current && messageIsFollowupReminder(item.message, current)) {
      turns.push(current);
      current = null;
    }
    if (!current) {
      current = { key: `turn-${item.key}`, user: null, body: [item] };
    } else {
      current.body.push(item);
    }
  }
  if (current) turns.push(current);
  return turns;
});

function messageIsFollowupReminder(message: ChatMessage, turn: DisplayTurn) {
  return (
    message.sessionId.startsWith("session-task-") &&
    turn.body.some((item) => item.kind === "assistant")
  );
}

const queuedMessages = computed<ChatMessage[]>(() => {
  const id = props.sessionId ?? "";
  return (chatStore.stagedMessages[id] ?? []).map((content, index) => ({
    id: `queued-${index}-${content}`,
    sessionId: id,
    role: "user",
    content,
    status: "done",
    timestamp: 0,
  }));
});

/** Stable deps for v-memo — completed bubbles skip re-render when only siblings stream. */
function messageMemoDeps(item: DisplayItem) {
  const message = item.message;
  const live = message.status === "pending" || message.status === "streaming";
  const tools =
    message.toolActivities
      ?.map((activity) => `${activity.id}:${activity.status}:${activity.detail?.length ?? 0}`)
      .join(",") ?? "";
  const asks = message.askUserAnswer?.map((answer) => answer.selected.join(",")).join(";") ?? "";
  return [
    item.key,
    item.kind,
    message.id === askHostId.value ? props.askUser : undefined,
    props.interactionWaitTimes?.get(message.id),
    message.status,
    message.content.length,
    message.reasoning?.length ?? 0,
    message.activityStatus ?? "",
    message.workTimeline?.length ?? 0,
    tools,
    asks,
    copyStatus.value?.id === message.id ? copyStatus.value.state : "",
    rewindBusy.value ? 1 : 0,
    item.kind === "user" && checkpointFor(item.message) ? 1 : 0,
    live ? durationClock.value : 0,
    showCreatedPlanCard(message) ? 1 : 0,
    showBuildTodoCard(message) ? 1 : 0,
    showBuildTodoCard(message)
      ? planTasksForMessage(message, isLivePlanHost(message))
          .map((task) => `${task.status}:${task.content}`)
          .join("|")
      : "",
    planBusy.value ? 1 : 0,
    isSessionSending.value ? 1 : 0,
    settingStore.showReasoning ? 1 : 0,
    settingStore.agentWorkDisplay,
    settingStore.language,
  ];
}

const { bindTurnHead, isTurnHeadStuck } = useTurnHeadSticky();

function turnMemoDeps(turn: DisplayTurn, turnIndex = 0) {
  return [
    turn.key,
    turnIndex === 0 ? 1 : 0,
    props.inlineConversation ? 1 : 0,
    props.pageStyle ?? "work",
    isTurnHeadStuck(turn.key) ? 1 : 0,
    ...(turn.user ? messageMemoDeps(turn.user) : []),
    ...turn.body.flatMap((item) => messageMemoDeps(item)),
  ];
}

function replySummary(id: string) {
  const turn = displayTurns.value.find((turn) => turn.user?.message.id === id);
  if (!turn) return "";
  return plainReplySummary(
    turnAssistants(turn)
      .map((item) => item.message.content)
      .join("\n"),
  );
}

function plainReplySummary(markdown: string) {
  return markdown
    .replace(/```[\s\S]*?(```|$)/g, " ")
    .replace(/!\[[^\]]*\]\([^)]*\)/g, " ")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/^\s{0,3}(#{1,6}|>|[-*+]|\d+[.)])\s+/gm, "")
    .replace(/[`*_~|]/g, "")
    .replace(/\s+/g, " ")
    .trim()
    .slice(0, 240);
}

const userMessages = computed(() =>
  displayItems.value
    .filter((item): item is Extract<DisplayItem, { kind: "user" }> => item.kind === "user")
    .map((item) => item.message),
);
const hasMessageHistory = computed(() => userMessages.value.length > 1);
/**
 * Hard ceiling on rendered turns. Paging bounds how much history is *fetched*;
 * this bounds how much of it reaches the DOM. Without it, a user who keeps
 * paging back rebuilds the very DOM cost paging was meant to avoid.
 */
const RENDER_WINDOW_STEP = 80;
/** Keyed by session so switching conversations resets the window. */
const renderWindowState = ref<{ sessionId?: string; size: number }>({
  sessionId: "",
  size: RENDER_WINDOW_STEP,
});
const renderWindow = computed(() =>
  renderWindowState.value.sessionId === props.sessionId
    ? renderWindowState.value.size
    : RENDER_WINDOW_STEP,
);
const renderedTurns = computed(() => {
  const turns = displayTurns.value;
  const start = Math.max(0, turns.length - renderWindow.value);
  return { start, items: turns.slice(start) };
});

function chatDayLabel(turn: DisplayTurn, indexInWindow: number): string {
  if (props.pageStyle !== "chat") return "";
  const stamp = turn.user?.message.timestamp || turn.body[0]?.message.timestamp || 0;
  if (!stamp) return "";
  const previous = indexInWindow > 0 ? renderedTurns.value.items[indexInWindow - 1] : undefined;
  const previousStamp =
    previous?.user?.message.timestamp || previous?.body[0]?.message.timestamp || 0;
  if (previousStamp && new Date(previousStamp).toDateString() === new Date(stamp).toDateString()) {
    return "";
  }
  return new Date(stamp).toLocaleString(settingStore.language, {
    month: "numeric",
    day: "numeric",
    weekday: "short",
    hour: "2-digit",
    minute: "2-digit",
  });
}
/** Loaded but held back by the window: reveal these before fetching a page. */
const hiddenLoadedTurns = computed(() => renderedTurns.value.start);
const listRef = ref<HTMLElement | null>(null);
const stickToBottom = ref(true);
/** Older pages still live on the server: the window holds only the newest page. */
const hasOlderHistory = computed(() =>
  Boolean(props.sessionId && chatSessionsStore.historyPaging[props.sessionId]?.hasOlder),
);
const loadingOlderHistory = computed(() =>
  Boolean(props.sessionId && chatStore.historyLoadingOlder[props.sessionId]),
);
/**
 * Prepend the next older page. Content inserted above the viewport shifts every
 * row down, so the offset is corrected by the height delta once they are in.
 */
async function loadEarlierMessages() {
  const sessionId = props.sessionId;
  const container = listRef.value;
  if (!sessionId || !container) return;
  const previousHeight = container.scrollHeight;
  const previousTop = container.scrollTop;
  if (hiddenLoadedTurns.value > 0) {
    // Already in memory, just outside the rendered window.
    renderWindowState.value = {
      sessionId,
      size: renderWindow.value + RENDER_WINDOW_STEP,
    };
  } else {
    await chatStore.loadOlderMessages(sessionId);
  }
  await nextTick();
  // Rows inserted above shift everything down; subtract the delta so the rows
  // the user was reading stay put.
  container.scrollTop = container.scrollHeight - previousHeight + previousTop;
}
const rewindBusy = ref(false);
const copyStatus = ref<{ id: string; state: "copied" | "failed" } | null>(null);
const durationClock = ref(Date.now());
let copyStatusTimer: number | undefined;
let durationTimer: number | undefined;
const {
  findOpen,
  findQuery,
  findHits,
  findInputRef,
  findCountLabel,
  nextFind,
  prevFind,
  openFind,
  closeFind,
  onFindInputKeydown,
} = useConversationSearch({
  shortcuts: computed(() => settingStore.workbenchShortcuts),
  listRef,
  stickToBottom,
  sessionId: computed(() => props.sessionId),
  messages: computed(() => props.messages),
  language: computed(() => settingStore.language),
});

function normalizeRole(role: ChatMessage["role"] | string) {
  return String(role).toLowerCase();
}
function isUserMessage(message: ChatMessage) {
  return normalizeRole(message.role) === "user";
}
function isSoftInjectMessage(message: ChatMessage) {
  return message.injected === true || isSoftInjectContent(message.content);
}
function userContent(message: ChatMessage) {
  return parseSelectionAttachment(stripSoftInjectMarker(message.content));
}

const { activeUserMessageId, messagePreview, updateActiveUserMessage } = useMessagePreviewRail({
  listRef,
  userMessages,
  stickToBottom,
  userContent,
});

async function jumpToHistory(id: string) {
  const turns = displayTurns.value;
  const index = turns.findIndex(
    (turn) => turn.user?.message.id === id || turn.body.some((item) => item.message.id === id),
  );
  if (index < 0) return;
  if (index < renderedTurns.value.start) {
    renderWindowState.value = { sessionId: props.sessionId, size: turns.length - index };
    await nextTick();
  }
  scrollToMessage(id, true);
}

function scrollFromHistory(event: WheelEvent) {
  const list = listRef.value;
  if (!list || !event.deltaY) return;
  event.preventDefault();
  handleWheel(event);
  const unit = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? list.clientHeight : 1;
  list.scrollTop += event.deltaY * unit;
}

const {
  handleScroll,
  endHistoryJump,
  handleWheel,
  handleKeydown,
  scrollToMessage,
  scrollToLatest,
  markGrowthPending,
} = useMessageScroll({
  listRef,
  stickToBottom,
  messages: computed(() => props.messages),
  displayItems,
  activeUserMessageId,
  sessionId: computed(() => props.sessionId),
  isSending: isSessionSending,
  deferAutoScrollUntilGrowth: props.measureContentHeight || props.inlineConversation,
  updateActiveUserMessage,
});

watch(queuedMessages, () => {
  if (props.inlineConversation && stickToBottom.value) void nextTick(scrollToLatest);
});

watch(
  () => props.askUser?.requestId,
  (requestId) => {
    if (requestId && stickToBottom.value) void nextTick(scrollToLatest);
  },
);

function copyButtonLabel(messageId: string) {
  if (copyStatus.value?.id !== messageId) return tr(settingStore.language, "copy");
  return tr(settingStore.language, copyStatus.value.state === "copied" ? "copied" : "copyFailed");
}

function copyButtonClass(messageId: string) {
  if (copyStatus.value?.id !== messageId) return undefined;
  return copyStatus.value.state;
}

async function copyMessage(message: ChatMessage, kind: "user" | "assistant") {
  const text = kind === "user" ? userContent(message).message.trim() : message.content;
  if (!text) return;
  if (copyStatusTimer) window.clearTimeout(copyStatusTimer);
  try {
    await copyText(text);
    copyStatus.value = { id: message.id, state: "copied" };
  } catch (error) {
    console.error("failed to copy message:", error);
    copyStatus.value = { id: message.id, state: "failed" };
  }
  copyStatusTimer = window.setTimeout(() => {
    if (copyStatus.value?.id === message.id) copyStatus.value = null;
    copyStatusTimer = undefined;
  }, 1600);
}

function canBranchMessage(message: ChatMessage) {
  if (!props.sessionId) return false;
  return message.status !== "pending" && message.status !== "streaming";
}

function branchFromMessage(item: Extract<DisplayItem, { kind: "assistant" }>) {
  if (!canBranchMessage(item.message)) return;
  const following = injectsFollowing(item.message);
  emit("branch", following[following.length - 1]?.id || item.message.id);
}

/** Image analyses are persisted on the preceding user message; show them on the assistant turn. */
function precedingUserMessage(assistant: ChatMessage): ChatMessage | undefined {
  const list = visibleMessages.value;
  const index = list.findIndex((item) => item.id === assistant.id);
  if (index <= 0) return undefined;
  for (let i = index - 1; i >= 0; i -= 1) {
    if (isUserMessage(list[i]!) && !isSoftInjectMessage(list[i]!)) {
      return list[i];
    }
  }
  return undefined;
}

function imageAnalysesForAssistant(message: ChatMessage) {
  const user = precedingUserMessage(message);
  if (!user) return [];
  return userContent(user).imageAnalyses ?? [];
}

function checkpointFor(message: ChatMessage) {
  return (props.checkpoints ?? []).find((item) => item.userMessageId === message.id);
}

function injectsFollowing(assistant: ChatMessage): ChatMessage[] {
  const list = visibleMessages.value;
  const index = list.findIndex((item) => item.id === assistant.id);
  if (index < 0) return [];
  const found: ChatMessage[] = [];
  for (let i = index + 1; i < list.length; i += 1) {
    const next = list[i];
    if (!next || !isUserMessage(next) || !isSoftInjectMessage(next)) break;
    found.push(next);
  }
  return found;
}

function turnTokenCount(item: Extract<DisplayItem, { kind: "assistant" }>) {
  const user = precedingUserMessage(item.message);
  return [user, item.message, ...injectsFollowing(item.message)]
    .filter((message): message is ChatMessage => Boolean(message))
    .reduce((total, message) => total + estimateMessageTokens(message), 0);
}

function tokenEstimateTitle(tokens: number) {
  return tr(settingStore.language, "tokens.estimated", {
    count: new Intl.NumberFormat(settingStore.language).format(tokens),
  });
}

function turnCacheUsage(item: Extract<DisplayItem, { kind: "assistant" }>) {
  const sessionId = item.message.sessionId || props.sessionId;
  if (!sessionId) return undefined;
  return chatStore.messageCacheUsage[sessionId]?.[item.message.id];
}

function turnCacheHit(item: Extract<DisplayItem, { kind: "assistant" }>) {
  const usage = turnCacheUsage(item);
  if (!usage) return null;
  return promptCacheHitPercent(usage.inputTokens, usage.cacheReadTokens);
}

function turnCacheHitTitle(item: Extract<DisplayItem, { kind: "assistant" }>) {
  const usage = turnCacheUsage(item);
  const percent = turnCacheHit(item);
  if (!usage || percent == null) return "";
  return tr(settingStore.language, "tokens.turnCacheHitTitle", {
    percent,
    cached: formatTokenCount(usage.cacheReadTokens, settingStore.language),
    prompt: formatTokenCount(
      promptTokenTotal(usage.inputTokens, usage.cacheReadTokens),
      settingStore.language,
    ),
  });
}

function processingDuration(message: ChatMessage): string | undefined {
  const startedAt = precedingUserMessage(message)?.timestamp;
  if (!startedAt) return undefined;

  const running = isPending(message);
  const finishedAt = running ? durationClock.value : message.completedAt;
  if (!finishedAt || finishedAt < startedAt) return undefined;

  const wait = props.interactionWaitTimes?.get(message.id);
  const waitingMs =
    (wait?.elapsed ?? 0) +
    (wait?.startedAt === undefined ? 0 : Math.max(0, finishedAt - wait.startedAt));
  const totalSeconds = Math.max(0, Math.floor((finishedAt - startedAt - waitingMs) / 1000));
  const minutes = Math.floor(totalSeconds / 60);
  const seconds = totalSeconds % 60;
  return minutes > 0 ? `${minutes} m ${seconds} s` : `${seconds} s`;
}
function checkpointForAssistant(message: ChatMessage) {
  const userMessage = precedingUserMessage(message);
  return userMessage ? checkpointFor(userMessage) : undefined;
}
function confirmAssistantRewind(message: ChatMessage) {
  const userMessage = precedingUserMessage(message);
  if (userMessage) void confirmRewind(userMessage);
}
async function confirmRewind(message: ChatMessage) {
  const checkpoint = checkpointFor(message);
  if (!checkpoint || !props.sessionId || rewindBusy.value) return;

  const confirmed = await confirmDialogRef.value?.ask({
    title: tr(settingStore.language, "rewindConfirmTitle"),
    description: tr(settingStore.language, "rewindConfirm"),
    confirmLabel: tr(settingStore.language, "rewindConfirmAction"),
    cancelLabel: tr(settingStore.language, "rewindCancel"),
  });
  if (!confirmed) return;

  const parsedContent = userContent(message);
  const text = parsedContent.message.trim();
  const images = parsedContent.images;
  const attachedFiles = extractAttachedFileChips(message.content);
  rewindBusy.value = true;
  try {
    await rewindSession({
      sessionId: props.sessionId,
      turn: checkpoint.turn,
      restore: "both",
    });
    emit("rewound", { text, images, attachedFiles });
  } catch (error) {
    console.error("rewind_session failed:", error);
  } finally {
    rewindBusy.value = false;
  }
}

async function resendUserMessage(message: ChatMessage, visibleText: string) {
  const checkpoint = checkpointFor(message);
  if (!checkpoint || !props.sessionId || rewindBusy.value) return;
  const nextContent = replaceUserVisibleText(message.content, visibleText);
  if (!nextContent.trim()) return;

  const confirmed = await confirmDialogRef.value?.ask({
    title: tr(settingStore.language, "resendConfirmTitle"),
    description: tr(settingStore.language, "resendConfirm"),
    confirmLabel: tr(settingStore.language, "resendConfirmAction"),
    cancelLabel: "esc",
    confirmOnEnter: true,
  });
  if (!confirmed) return;

  rewindBusy.value = true;
  try {
    if (isSessionSending.value) {
      const pending = props.messages.find(
        (item) => normalizeRole(item.role) === "assistant" && isPending(item),
      );
      chatStore.clearSending(props.sessionId);
      if (pending) {
        try {
          await chatCancel({ messageId: pending.id });
        } catch (error) {
          console.error("chat_cancel failed:", error);
        }
      }
    }
    await rewindSession({
      sessionId: props.sessionId,
      turn: checkpoint.turn,
      restore: "both",
    });
    chatStore.clearSending(props.sessionId);
    emit("rewound", { text: nextContent, resend: true });
  } catch (error) {
    console.error("resend_user_message failed:", error);
  } finally {
    rewindBusy.value = false;
  }
}
function isPending(message: ChatMessage) {
  return message.status === "pending" || message.status === "streaming";
}

function messageMascotState(message: ChatMessage) {
  return message.id === askHostId.value ? "waiting" : turnMascotState(message);
}
function turnMascotTitle(message: ChatMessage) {
  return tr(settingStore.language, MASCOT_STATE_LABEL_KEYS[messageMascotState(message)]);
}
/** Visible caption next to the face: only while something is actually happening. */
function turnMascotLabel(message: ChatMessage) {
  const state = messageMascotState(message);
  if (state === "idle" || state === "done") return "";
  return tr(settingStore.language, MASCOT_STATE_LABEL_KEYS[state]);
}

function activityLabel(message: ChatMessage) {
  if (message.activityStatus === "context_compacting") {
    return tr(settingStore.language, "compactingContext");
  }
  if (message.activityStatus?.startsWith("stream_retry")) {
    const [, attemptRaw, maxRaw] = message.activityStatus.split(":");
    const attempt = Number.parseInt(attemptRaw ?? "1", 10) || 1;
    const max = Number.parseInt(maxRaw ?? "5", 10) || 5;
    return tr(settingStore.language, "streamRetrying", { attempt, max });
  }
  if (message.activityStatus === "reject_empty_completion") {
    return "检测到空完成，正在纠正并强制重试修改...";
  }
  if (!isPending(message) || message.id === askHostId.value || isWaitingForAskUser(message))
    return "";

  // Prefer real reply progress over a stale analyzing label.
  if (
    message.activityStatus === "analyzing_images" &&
    !message.content.trim() &&
    !message.reasoning?.trim()
  ) {
    return tr(settingStore.language, "analyzingImages");
  }

  const hasWorkStream =
    Boolean(message.reasoning?.trim()) || (message.toolActivities?.length ?? 0) > 0;
  if (hasWorkStream) {
    return "";
  }
  // The mascot in the stats row already narrates the generic thinking / replying
  // states; showing this indicator too would stack two faces and shift the layout.
  if (processingDuration(message)) {
    return "";
  }

  if (message.content.trim()) return tr(settingStore.language, "responding");
  return tr(settingStore.language, "agentTurnActive");
}

function activityIcon(message: ChatMessage): Component | undefined {
  const running = [...(message.toolActivities ?? [])]
    .reverse()
    .find((activity) => activity.status === "running");
  if (running && isImageGenActivity(running)) {
    return Paintbrush;
  }
  return undefined;
}

const contentRef = ref<HTMLElement | null>(null);
let contentObserver: ResizeObserver | null = null;
onMounted(() => {
  if (
    (props.measureContentHeight || props.inlineConversation) &&
    typeof ResizeObserver !== "undefined"
  ) {
    contentObserver = new ResizeObserver(() => {
      const content = contentRef.value;
      const list = listRef.value;
      if (!content || !list) return;
      markGrowthPending();
      const style = getComputedStyle(list);
      emit(
        "contentHeight",
        Math.ceil(
          content.offsetHeight + parseFloat(style.paddingTop) + parseFloat(style.paddingBottom),
        ),
      );
    });
    if (contentRef.value) contentObserver.observe(contentRef.value);
  }
  durationTimer = window.setInterval(() => {
    if (visibleMessages.value.some(isPending)) durationClock.value = Date.now();
  }, 1000);
});
onUnmounted(() => {
  contentObserver?.disconnect();
  if (copyStatusTimer) window.clearTimeout(copyStatusTimer);
  if (durationTimer) window.clearInterval(durationTimer);
});

defineExpose({ openFind, closeFind, scrollToLatest });
</script>

<style scoped>
.message-timestamp {
  display: block;
  margin-top: 4px;
  color: color-mix(in srgb, var(--peek-muted) 72%, transparent);
  font-size: 11px;
  font-weight: 400;
  line-height: 16px;
  opacity: 0;
  pointer-events: none;
}
.message-item.assistant:hover .message-timestamp,
.message-item.assistant:focus-within .message-timestamp {
  opacity: 1;
}
/* "Load earlier" affordance: the loaded window holds only the newest page. */
.load-earlier-row {
  display: flex;
  justify-content: center;
  padding: 10px 16px 2px;
}

.load-earlier {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 4px 12px;
  border: 1px solid var(--border);
  border-radius: 999px;
  background: transparent;
  color: var(--muted-foreground);
  font-size: 11px;
  cursor: pointer;
}

.load-earlier:hover:not(:disabled) {
  border-color: var(--muted-foreground);
}

.load-earlier:disabled {
  cursor: default;
  opacity: 0.6;
}

.load-earlier-spinner {
  width: 10px;
  height: 10px;
  border: 1.5px solid currentColor;
  border-top-color: transparent;
  border-radius: 50%;
  animation: load-earlier-spin 0.7s linear infinite;
}

@keyframes load-earlier-spin {
  to {
    transform: rotate(360deg);
  }
}

.message-list-shell {
  --history-left: 12px;
  --history-hit-width: 34px;
  --history-gutter: calc(var(--history-left) + var(--history-hit-width) + 2px);
  position: relative;
  display: flex;
  flex-direction: column;
  flex: 1;
  min-width: 0;
  min-height: 0;
  width: 100%;
}
.message-list-content {
  display: flex;
  flex-direction: column;
  flex: none;
  gap: inherit;
  min-width: 0;
}
.message-list-shell.has-find .message-list {
  scroll-padding-top: 52px;
}
.conversation-find-bar {
  position: absolute;
  z-index: 8;
  top: 8px;
  right: 36px;
  display: flex;
  align-items: center;
  gap: 2px;
  max-width: min(360px, calc(100% - 48px));
  padding: 4px 4px 4px 8px;
  border: 1px solid var(--peek-border, rgba(0, 0, 0, 0.12));
  border-radius: 8px;
  background: var(--peek-surface, #fff);
  box-shadow: 0 8px 24px color-mix(in srgb, #000 14%, transparent);
}
.conversation-find-input {
  min-width: 0;
  flex: 1;
  height: 26px;
  padding: 0 6px 0 2px;
  border: 0;
  background: transparent;
  color: var(--peek-text);
  font: inherit;
  font-size: 12px;
  outline: none;
}
.conversation-find-count {
  flex: none;
  min-width: 3.5em;
  padding: 0 6px;
  color: var(--peek-muted);
  font-size: 11px;
  font-variant-numeric: tabular-nums;
  text-align: right;
  white-space: nowrap;
}
.conversation-find-count.empty {
  color: var(--peek-danger, #f14c4c);
}
.conversation-find-btn {
  flex: none;
  width: 24px;
  height: 24px;
  display: inline-grid;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--peek-muted);
  cursor: pointer;
}
.conversation-find-btn:hover:not(:disabled) {
  color: var(--peek-text);
  background: color-mix(in srgb, var(--peek-text) 8%, transparent);
}
.conversation-find-btn:disabled {
  cursor: default;
  opacity: 0.35;
}
:deep(mark.conversation-find-hit) {
  padding: 0;
  border-radius: 2px;
  background: color-mix(in srgb, #eab308 58%, transparent);
  color: inherit;
  box-decoration-break: clone;
}
:deep(mark.conversation-find-hit.is-current) {
  background: color-mix(in srgb, #f59e0b 82%, transparent);
  outline: 1px solid color-mix(in srgb, #d97706 65%, transparent);
}
.message-list {
  --code-block-sticky-top: calc(-1 * var(--peek-space-4, 16px));
  --chat-sticky-top: calc(-1 * var(--peek-space-4, 16px) + 2px);
  --chat-reply-inset: var(--peek-radius-composer, 16px);
  flex: 1;
  min-height: 0;
  overflow-x: hidden;
  overflow-y: auto;
  overscroll-behavior: contain;
  padding: var(--peek-space-4, 16px) 28px var(--peek-space-3, 12px) var(--peek-space-4, 16px);
  display: flex;
  flex-direction: column;
  gap: var(--peek-space-4, 16px);
  scroll-padding-top: max(0px, var(--chat-sticky-top, 0px));
  contain: layout style;
}
.message-item {
  content-visibility: auto;
  contain-intrinsic-size: auto 120px;
}
.empty-thread {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 120px;
  color: var(--peek-muted);
  font-size: var(--peek-font-md, 14px);
  line-height: 1.5;
  text-align: center;
  user-select: none;
}
.turn-spacer {
  display: none;
  height: 0;
  flex: none;
  min-height: 0;
  pointer-events: none;
}
.scroll-to-bottom {
  position: absolute;
  z-index: 6;
  left: 50%;
  bottom: 72px;
  width: 34px;
  height: 34px;
  margin-left: -17px;
  display: grid;
  place-items: center;
  padding: 0;
  border: 1px solid color-mix(in srgb, var(--peek-border) 72%, transparent);
  border-radius: 50%;
  background: var(--peek-list-bg, #fff);
  color: var(--peek-text);
  box-shadow: 0 1px 3px color-mix(in srgb, var(--peek-shadow) 22%, transparent);
  cursor: pointer;
}
.scroll-to-bottom:hover {
  border-color: var(--peek-border);
  background: var(--peek-surface);
}
.scroll-to-bottom-enter-active,
.scroll-to-bottom-leave-active {
  transition: opacity 140ms ease;
}
.scroll-to-bottom-enter-from,
.scroll-to-bottom-leave-to {
  opacity: 0;
}
.message-preview-copy {
  flex: none;
  width: 22px;
  height: 22px;
  display: grid;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--peek-muted);
  cursor: pointer;
}
.message-preview-copy:hover {
  background: color-mix(in srgb, var(--peek-text) 7%, transparent);
  color: var(--peek-text);
}
.message-item.user {
  display: flex;
  justify-content: flex-start;
  width: 100%;
  contain: layout style;
}
.message-item.assistant {
  display: flex;
  justify-content: flex-start;
  width: 100%;
  contain: layout style;
}
.reply-model-icon {
  margin-right: 12px;
}
.user-message-avatar {
  margin: 7px 12px 0 0;
}
.message-item.user:has(.user-message-avatar) .user-turn {
  flex: 1;
  min-width: 0;
  width: auto;
}
.message-item.assistant:has(.reply-model-icon) .assistant-bubble {
  flex: 1;
  min-width: 0;
  margin-left: 0;
  width: auto;
}
.chat-turn:has(.chat-turn-head) .message-item.assistant {
  content-visibility: visible;
  contain: none;
}
.chat-day-label {
  margin: 6px 0 0;
  color: var(--peek-muted);
  font-size: 12px;
  line-height: 1.4;
  text-align: center;
}
.chat-turn {
  display: flex;
  flex-direction: column;
  gap: inherit;
  width: 100%;
  min-width: 0;
}
.chat-turn:has(.chat-turn-head) {
  --turn-head-height: 40px;
  --code-block-sticky-top: calc(var(--chat-sticky-top, 0px) + var(--turn-head-height));
}
.chat-turn-sticky-sentinel {
  height: 1px;
  margin-bottom: -1px;
  pointer-events: none;
  visibility: hidden;
}
.chat-turn-head {
  position: sticky;
  top: var(--chat-sticky-top, 2px);
  z-index: 4;
  display: flex;
  flex-direction: column;
  gap: 8px;
  width: 100%;
  padding-bottom: 0;
  overflow: visible;
  background: transparent;
  box-shadow: none;
  pointer-events: none;
}
.chat-turn-head.is-stuck::before {
  content: "";
  position: absolute;
  right: var(--chat-reply-inset, var(--peek-radius-composer, 16px));
  bottom: 100%;
  left: var(--chat-reply-inset, var(--peek-radius-composer, 16px));
  height: calc(-1 * min(0px, var(--chat-sticky-top, 0px)) + 8px);
  min-height: 8px;
  background: var(--peek-list-bg);
  pointer-events: none;
}
.chat-turn.is-first-turn .chat-turn-head.is-stuck::before {
  content: none;
}
.chat-turn-head > * {
  pointer-events: auto;
}
.chat-turn-head .turn-head-build {
  width: calc(100% - 2 * var(--chat-reply-inset, var(--peek-radius-composer, 16px)));
  margin: 0 0 0 var(--chat-reply-inset, var(--peek-radius-composer, 16px));
}
.chat-turn-head .message-item.user {
  content-visibility: visible;
  contain: none;
}
.user-turn {
  width: 100%;
  max-width: 100%;
}
.queued-user-messages {
  display: flex;
  flex-direction: column;
  gap: 16px;
  width: 100%;
}
.reply-target .user-turn {
  border-left: 2px solid var(--peek-accent);
  padding-left: 8px;
  background: color-mix(in srgb, var(--peek-accent) 5%, transparent);
  border-radius: 4px;
}
.guided-user-content {
  flex: 1;
  min-width: 0;
}
.queue-state {
  margin: 4px 0;
  color: var(--peek-muted);
  font-size: 11px;
}
.reply-message-reference {
  display: block;
  max-width: 100%;
  margin-bottom: 10px;
  padding: 3px 8px;
  border: 0;
  border-left: 2px solid var(--peek-accent);
  border-radius: 3px;
  background: color-mix(in srgb, var(--peek-accent) 5%, transparent);
  color: var(--peek-muted);
  font-size: 12px;
  text-align: left;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  cursor: pointer;
}
.message-actions {
  display: flex;
  align-items: center;
  gap: 2px;
  min-height: var(--peek-control-icon, 28px);
}
.assistant-message-actions {
  justify-content: flex-start;
}
.turn-mascot {
  flex: none;
  display: block;
  width: 20px;
  height: 20px;
  margin-right: 6px;
  opacity: 0.9;
}
.turn-state {
  margin-right: 8px;
  color: var(--peek-muted);
  font-size: 11px;
  line-height: 20px;
  white-space: nowrap;
}
.processing-duration,
.token-usage,
.cache-hit {
  margin-right: 4px;
  color: var(--peek-muted);
  font-size: 11px;
  font-variant-numeric: tabular-nums;
  opacity: 0.72;
}
.message-action-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: var(--peek-control-icon, 28px);
  height: var(--peek-control-icon, 28px);
  padding: 0;
  border: 0;
  border-radius: var(--peek-radius-sm, 6px);
  background: transparent;
  color: var(--peek-icon, var(--peek-muted));
  cursor: pointer;
  opacity: 0.88;
  transition:
    opacity var(--motion-fast, 110ms) ease,
    background-color var(--motion-fast, 110ms) ease,
    color var(--motion-fast, 110ms) ease,
    transform var(--motion-instant, 80ms) ease;
}
.message-action-btn:hover:not(:disabled) {
  opacity: 1;
  color: var(--peek-accent);
  background: color-mix(in srgb, var(--peek-accent) 12%, transparent);
}
.message-action-btn:active:not(:disabled) {
  transform: scale(0.94);
  background: color-mix(in srgb, var(--peek-accent) 18%, transparent);
}
.message-action-btn:focus-visible {
  outline: none;
  box-shadow: var(--peek-focus-ring);
}
.message-action-btn.copied {
  color: var(--peek-success);
  opacity: 1;
}
.message-action-btn.failed {
  color: var(--peek-danger);
  opacity: 1;
}
.message-action-btn:disabled {
  cursor: default;
  opacity: 0.4;
}
.assistant-bubble {
  display: flex;
  flex-direction: column;
  gap: 6px;
  box-sizing: border-box;
  width: calc(100% - 2 * var(--chat-reply-inset, var(--peek-radius-composer, 16px)));
  max-width: 100%;
  min-width: 0;
  margin-left: var(--chat-reply-inset, var(--peek-radius-composer, 16px));
  padding: var(--peek-assistant-padding, 0);
  color: var(--peek-assistant-text, var(--peek-text));
  background: var(--peek-assistant-bg, transparent);
  border: 1px solid var(--peek-assistant-border, transparent);
  border-radius: var(--peek-assistant-radius, 0);
  box-shadow: var(--peek-assistant-shadow, none);
}

.assistant-bubble :deep(.markdown-body) {
  font-size: var(--peek-agent-font-size, 13px);
  line-height: 1.7;
}

.scheduled-reply {
  --schedule-bubble-bg: color-mix(in srgb, var(--peek-text) 6%, var(--peek-bg));
  --schedule-bubble-radius: 17px;
}
.user-reply-action {
  align-self: center;
}

.scheduled-reply :deep(.agent-work > .agent-work-content),
.scheduled-reply :deep(.generated-image-media) {
  box-sizing: border-box;
  align-self: flex-start;
  width: fit-content;
  max-width: min(100%, 42rem);
  padding: 9px 14px;
  border: 0;
  border-radius: var(--schedule-bubble-radius);
  background: var(--schedule-bubble-bg);
  overflow-wrap: anywhere;
}

.scheduled-reply :deep(.generated-image-card) {
  flex-flow: column nowrap;
}
.scheduled-reply :deep(.agent-work) {
  gap: 5px;
}
.assistant-bubble :deep(.agent-work),
.assistant-bubble :deep(.tool-activity-list),
.assistant-bubble :deep(.reasoning-block),
.assistant-bubble :deep(.image-analysis-card) {
  width: 100%;
  max-width: none;
  box-sizing: border-box;
}

.message-item.inject {
  display: flex;
  justify-content: flex-start;
  width: 100%;
}

.inject-card,
.message-item.inject :deep(.inject-card) {
  width: 100%;
  max-width: 100%;
}
.message-list-shell.page-style-chat :deep(.message-item.user) {
  justify-content: flex-end;
  padding-right: 18px;
}
.message-list-shell.page-style-chat :deep(.user-turn) {
  width: auto;
  max-width: min(78%, 560px);
}
.message-list-shell.page-style-chat :deep(.user-turn.is-editing) {
  width: min(100%, 640px);
  min-width: min(100%, 420px);
  max-width: min(100%, 640px);
}
.message-list-shell.page-style-chat :deep(.user-turn.is-editing .user-message-footer),
.message-list-shell.page-style-chat :deep(.user-turn.is-editing .input-footer-primary) {
  flex-wrap: nowrap;
}
.message-list-shell.page-style-chat :deep(.assistant-bubble) {
  width: 100%;
  max-width: none;
  margin-left: 0;
  padding: 0;
  border: 0;
  border-radius: 0;
  background: transparent;
  box-shadow: none;
}
.message-list-shell.page-style-chat :deep(.assistant-bubble:has(.generated-image-card)),
.message-list-shell.page-style-chat :deep(.assistant-bubble:has(.agent-work)),
.message-list-shell.page-style-chat :deep(.assistant-bubble:has(.provider-setup-card)) {
  max-width: none;
}
.message-list-shell.page-style-chat :deep(.chat-turn-head),
.message-list-shell.page-style-stream :deep(.chat-turn-head) {
  position: static;
  background: transparent;
}
.message-list-shell.page-style-chat :deep(.chat-turn-head.is-stuck::before),
.message-list-shell.page-style-stream :deep(.chat-turn-head.is-stuck::before) {
  content: none;
}
</style>
