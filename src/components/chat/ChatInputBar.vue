<template>
  <div
    ref="chatInputShellRef"
    class="chat-input-shell"
    data-tour="composer"
    @keydown.esc="onOptionsEscape"
    :style="chipPickerStyle"
    :class="{
      'overlay-pickers': props.overlayPickers,
      'workbench-composer': props.appearance === 'workbench',
      'overlay-composer': props.appearance === 'overlay',
      'inline-composer': props.inlineComposer,
      'quick-entry': props.quickEntry,
      'picker-open': interactivePickerOpen && !chipPickerOpen,
      'file-suggestion-open': showFileSuggestions,
      'hash-suggestion-open': showHashSuggestions,
      'command-suggestion-open': showCommandSuggestions,
      'attach-panel-open': attachPanelOpen,
      'chip-picker-open': chipPickerOpen,
      'interaction-request-open': interactionRequestOpen,
      'has-image-gen': effectiveChatMode === 'image',
    }"
  >
    <Teleport
      :key="inlineCompletionOpen ? 'completion-host' : 'floating-host'"
      :to="pickerTeleportTarget || 'body'"
      :disabled="!pickerTeleportTarget"
    >
      <div
        class="picker-content"
        :class="{
          'floating-picker-content': props.floatingPickerTarget && !inlineCompletionOpen,
          'completion-picker-content': inlineCompletionOpen,
        }"
        :style="chipPickerStyle"
        @mousedown="props.floatingPickerTarget && $event.stopPropagation()"
      >
        <WorkspacePickerPanel
          v-if="workspacePickerOpen"
          key="workspace-picker"
          :title="tr(language, 'chatInput.workspacePanelTitle')"
          :quick-select-only="workspaceQuickSelectOnly"
          :workspaces="workspaces"
          :current-workspace="currentWorkspace"
          :selected-index="selectedIndex"
          :saving="workspaceSaving"
          :error="workspaceError"
          :new-workspace-label="tr(language, 'chatInput.newWorkspace')"
          :no-previous-workspaces-label="tr(language, 'chatInput.noPreviousWorkspaces')"
          @add-new="addWorkspaceFromFolder"
          @select="chooseWorkspace"
        />

        <AttachResourcePanel
          v-else-if="attachPanelOpen"
          key="attach-resource-panel"
          :tab="attachPanelTab"
          :loading="hashCatalogLoading"
          :picking-files="attachPickingFiles"
          :skills="attachSkillItems"
          :mcp-servers="attachMcpItems"
          :selected-index="selectedIndex"
          :workspace-files="workspaceFiles"
          :files-loading="workspaceFilesLoading"
          :has-workspace="Boolean(currentWorkspace)"
          :ariaLabel="tr(language, 'chatInput.attachPanelTitle')"
          :skills-label="tr(language, 'chatInput.attachSkills')"
          :mcp-label="tr(language, 'chatInput.attachMcp')"
          :files-label="tr(language, 'chatInput.attachFiles')"
          :pick-files-label="tr(language, 'chatInput.attachPickFiles')"
          :files-loading-text="tr(language, 'chatInput.attachFilesLoading')"
          :no-workspace-text="tr(language, 'chatInput.attachNoWorkspace')"
          :empty-files-text="tr(language, 'chatInput.attachEmptyFiles')"
          :insert-file-title="tr(language, 'chatInput.attachInsertFile')"
          :insert-folder-title="tr(language, 'chatInput.attachInsertFolder')"
          :loading-text="tr(language, 'chatInput.attachLoading')"
          :empty-skills-text="tr(language, 'chatInput.attachEmptySkills')"
          :empty-mcp-text="tr(language, 'chatInput.attachEmptyMcp')"
          :expand-more-label="tr(language, 'chatInput.attachExpandMore')"
          :collapse-label="tr(language, 'chatInput.attachCollapse')"
          @tab-change="onAttachPanelTabChange"
          @pick-files="pickAttachFiles"
          @select-file="selectAttachWorkspaceFile"
          @hover="onAttachPanelHover"
          @select="selectAttachResource"
          @visible-count="onAttachVisibleCount"
        />

        <AskUserPicker
          v-else-if="showAskUserPicker"
          key="ask-user-list"
          :header="activeAskQuestion?.header"
          :question="activeAskQuestion?.question"
          :question-index="askQuestionIndex"
          :question-count="askQuestionCount"
          :options="activeAskOptions"
          :multi-select="activeAskQuestion?.multiSelect"
          :confirm-row-index="askConfirmRowIndex"
          :confirm-label="tr(language, 'confirmSelection')"
          :selected-count="askSelectedCount"
          :selected-count-label="tr(language, 'askSelectedCount', { count: askSelectedCount })"
          :selected-index="selectedIndex"
          :ariaLabel="tr(language, 'select')"
          :plan-switch="askIsPlanSwitch"
          :is-option-selected="isAskOptionSelected"
          :custom-input-open="askCustomInputOpen"
          v-model:custom-text="askCustomText"
          :custom-placeholder="tr(language, 'typeYourAnswer')"
          :send-label="tr(language, 'send')"
          @hover="selectedIndex = $event"
          @select="selectAskOption"
          @confirm="confirmAskSelection"
          @submit-custom="submitCustomAskAnswer"
          @cancel-custom="onCancelAskCustomInput"
          @navigate-from-custom="onNavigateFromAskCustomInput"
        />

        <PathPermissionPicker
          v-else-if="showPathPermissionPicker"
          key="path-permission-list"
          :header="pathPermissionHeader"
          :question="pathPermissionQuestion"
          :path="props.pathPermission?.path"
          :options="pathPermissionOptions"
          :selected-index="selectedIndex"
          :ariaLabel="tr(language, 'permissionRequest')"
          @hover="selectedIndex = $event"
          @select="selectPathPermission"
        />

        <ToolApprovalPicker
          v-else-if="showToolApprovalPicker"
          key="tool-approval-list"
          :header="toolApprovalHeader"
          :summary="props.toolApproval?.title"
          :arguments="props.toolApproval?.arguments"
          :options="toolApprovalOptions"
          :selected-index="selectedIndex"
          :ariaLabel="tr(language, 'toolApprovalTitle')"
          @hover="selectedIndex = $event"
          @select="selectToolApproval"
        />

        <HistoryPicker
          v-else-if="showHistoryPicker"
          key="history-list"
          :items="historyItems"
          :selected-index="selectedIndex"
          :ariaLabel="tr(language, 'chatHistory')"
          :format-time="formatTime"
          @hover="selectedIndex = $event"
          @select="selectHistorySession"
        />

        <ModelPicker
          v-else-if="showModelPicker"
          key="model-list"
          :models="modelPickerModels"
          flat-grouped
          searchable
          v-model:query="modelSearchQuery"
          :search-placeholder="language === 'zh-CN' ? '搜索模型…' : 'Search models…'"
          @close="closeModelPicker"
          :selected-model-id="chatModel"
          :selected-provider="chatModelProvider"
          :selected-index="selectedIndex"
          :active-provider="modelPickerProvider"
          :loading="chatModelStore.loading"
          :refreshing="chatModelStore.refreshing"
          :error="chatModelStore.error"
          :loading-text="modelStatusText.loading"
          :empty-text="modelPickerEmptyText"
          :refresh-text="tr(language, 'refreshModels')"
          :back-text="tr(language, 'backToProviders')"
          :model-count-text="tr(language, 'providerModelCount')"
          :ariaLabel="
            modelPickerShowingGroups ? tr(language, 'chooseProvider') : tr(language, 'chooseModel')
          "
          :thinking-options="[]"
          :thinking-selected-id="thinkingTierSelectedId"
          :thinking-title="tr(language, 'thinkingTierLabel')"
          @hover="selectedIndex = $event"
          @select="selectModel"
          @select-group="enterModelGroup"
          @back="leaveModelGroup"
          @refresh="refreshModelList"
          @select-thinking="applyThinkingTier"
        />

        <OptionPicker
          v-else-if="showChatModePicker"
          key="chat-mode-list"
          compact
          :options="chatModePickerOptions"
          :selected-id="effectiveChatMode"
          :selected-index="selectedIndex"
          :ariaLabel="tr(language, 'chooseChatMode')"
          @hover="selectedIndex = $event"
          @select="selectChatMode"
        />

        <ThinkingEffortSlider
          v-else-if="showThinkingTierSlider"
          key="thinking-tier-slider"
          :options="thinkingTierPickerOptions"
          :selected-id="thinkingTierSelectedId"
          :title="tr(language, 'thinkingTierLabel')"
          @select="selectThinkingTier"
        />

        <OptionPicker
          v-else-if="showThinkingTierList"
          key="thinking-tier-list"
          compact
          :options="thinkingTierPickerOptions"
          :selected-id="thinkingTierSelectedId"
          :selected-index="selectedIndex"
          :ariaLabel="tr(language, 'chooseThinkingTier')"
          @hover="selectedIndex = $event"
          @select="selectThinkingTier"
        />

        <OptionPicker
          v-else-if="showApprovalPicker"
          key="approval-mode-list"
          compact
          :options="approvalPickerOptions"
          :selected-id="sessionToolApprovalMode"
          :selected-index="selectedIndex"
          :ariaLabel="tr(language, 'toolApprovalMode')"
          @hover="selectedIndex = $event"
          @select="selectApprovalMode"
        />

        <ImageGenSettingsPanel
          v-else-if="showImageGenSettingsPanel"
          key="image-gen-settings"
          :model-value="imageGenOptions"
          :language="language"
          :ariaLabel="imageGenPickerAriaLabel"
          @update:model-value="setImageGenOptions"
        />

        <OptionPicker
          v-else-if="showImageGenListPicker"
          key="image-gen-list"
          compact
          :options="imageGenPickerOptions"
          :selected-id="imageGenPickerSelectedId"
          :selected-index="selectedIndex"
          :ariaLabel="imageGenPickerAriaLabel"
          :error="imageGenPickerOpen === 'model' ? imageGenModelError : undefined"
          @hover="selectedIndex = $event"
          @select="selectImageGenOption"
        />

        <FileMentionPicker
          v-else-if="showFileSuggestions"
          key="file-suggestions"
          :loading="workspaceFilesLoading"
          :suggestions="fileSuggestions"
          :selected-index="selectedIndex"
          :loading-text="tr(language, 'loadingFiles')"
          :empty-text="tr(language, 'noMatchingFiles')"
          :ariaLabel="tr(language, 'workspace')"
          @hover="selectedIndex = $event"
          @select="selectWorkspaceFile"
        />

        <HashMentionPicker
          v-else-if="showHashSuggestions"
          key="hash-suggestions"
          :loading="hashCatalogLoading"
          :items="hashSuggestions"
          :selected-index="selectedIndex"
          :loading-text="tr(language, 'loadingHashMentions')"
          :empty-text="tr(language, 'noMatchingHashMentions')"
          :ariaLabel="tr(language, 'hashMentions')"
          :skill-label="tr(language, 'hashSkill')"
          :mcp-label="tr(language, 'hashMcp')"
          :plugin-label="tr(language, 'hashPlugin')"
          @hover="selectedIndex = $event"
          @select="selectHashMention"
        />

        <CommandSuggestions
          v-else-if="showCommandSuggestions"
          key="command-list"
          :commands="filteredCommands"
          :selected-index="selectedIndex"
          :appearance="props.appearance"
          :ariaLabel="tr(language, 'commandSuggestions')"
          @hover="selectedIndex = $event"
          @select="executeCommand"
        />
        <div
          v-if="fullApprovalConfirmOpen"
          class="command-list full-approval-bubble"
          role="alertdialog"
          :aria-label="fullApprovalBubbleCopy.title"
          aria-describedby="full-approval-description"
          @mousedown.stop
        >
          <strong class="full-approval-title">{{ fullApprovalBubbleCopy.title }}</strong>
          <p id="full-approval-description" class="full-approval-description">
            {{ fullApprovalBubbleCopy.description }}
          </p>
          <div class="full-approval-actions">
            <button type="button" class="full-approval-cancel" @click="settleFullApproval(false)">
              {{ fullApprovalBubbleCopy.cancelLabel }}
            </button>
            <button type="button" class="full-approval-confirm" @click="settleFullApproval(true)">
              {{ fullApprovalBubbleCopy.confirmLabel }}
            </button>
          </div>
        </div>
      </div>
    </Teleport>

    <div
      class="input-bar"
      :class="{
        'has-images': attachedImages.length > 0 || attachedFiles.length > 0,
        'drag-over': fileDragOver,
        'has-image-gen': effectiveChatMode === 'image',
      }"
      data-tauri-drag-region="false"
      @mousedown="onInputBarMouseDown"
      @dragover.prevent="onFileDragOver"
      @dragleave="onFileDragLeave"
      @drop.prevent="onFileDrop"
    >
      <Teleport :to="props.inputTarget || 'body'" :disabled="!props.inputTarget">
        <div
          class="composer-body"
          :class="{ 'inline-composer-body': props.inlineComposer }"
          @mousedown="onInputBarMouseDown"
          @input="revealInlineComposer"
          @dragover.stop.prevent="onFileDragOver"
          @dragleave.stop="onFileDragLeave"
          @drop.stop.prevent="onFileDrop"
        >
          <UserAvatar v-if="props.inlineComposer" class="input-user-avatar" />
          <div v-if="replyTarget" class="composer-reply" role="status">
            <span :title="replyTarget.text">{{ replyTarget.text }}</span>
            <button
              type="button"
              :aria-label="tr(language, 'cancelQuoteReply')"
              :title="tr(language, 'cancelQuoteReply')"
              @click.stop="clearReply"
            >
              <X :size="14" :stroke-width="1.75" />
            </button>
          </div>
          <ImageGenToolbar
            v-if="effectiveChatMode === 'image' && !props.inlineComposer"
            :model-value="imageGenOptions"
            :language="language"
            :open-field="imageGenPickerOpen"
            @open="toggleImageGenPicker"
          />
          <div
            v-if="attachedImages.length"
            class="input-images peek-scrollbar"
            data-tauri-drag-region="false"
          >
            <div
              v-for="(img, idx) in attachedImages"
              :key="idx"
              class="image-thumb-container"
              data-tauri-drag-region="false"
            >
              <img
                :src="img"
                class="image-thumb"
                draggable="false"
                data-no-drag
                @mousedown.stop
                @click.stop="previewImage(img)"
              />
              <button
                type="button"
                class="image-remove-btn"
                title="Remove image"
                @click="removeAttachedImage(idx)"
              >
                <X :size="10" />
              </button>
            </div>
          </div>

          <div
            v-if="attachedFiles.length"
            class="input-files peek-scrollbar"
            data-tauri-drag-region="false"
          >
            <div
              v-for="(file, idx) in attachedFiles"
              :key="`${file.path}-${idx}`"
              class="file-chip"
              :class="{ skipped: Boolean(file.skippedReason) }"
              data-tauri-drag-region="false"
              :title="file.skippedReason ? `${file.path} (${file.skippedReason})` : file.path"
            >
              <img
                v-if="fileIconForPath(file.path)"
                class="file-chip-icon-img"
                :src="fileIconForPath(file.path) || ''"
                alt=""
              />
              <File
                v-else
                :size="12"
                :stroke-width="1.75"
                class="file-chip-icon"
                aria-hidden="true"
              />
              <span class="file-chip-name">{{ file.name }}</span>
              <button
                type="button"
                class="file-chip-remove"
                :aria-label="tr(language, 'close')"
                @click.stop="removeAttachedFile(idx)"
              >
                <X :size="11" :stroke-width="2" />
              </button>
            </div>
          </div>

          <div
            class="input-content peek-scrollbar"
            :class="{
              'has-chips': hasComposerChips,
              'has-leading': composerSegments.length > 0,
              'is-multiline': composerInputMultiline,
            }"
            data-tauri-drag-region="false"
          >
            <template v-for="(seg, segIdx) in composerSegments" :key="`L-${segIdx}-${seg.kind}`">
              <span
                v-if="seg.kind === 'selection'"
                class="selection-tag"
                data-tauri-drag-region="false"
                :title="`Selected ${seg.lines} lines`"
              >
                <span>select-{{ seg.lines }}</span>
              </span>
            </template>

            <ComposerEditable
              ref="composerRef"
              v-model="message"
              :placeholder="inputPlaceholder"
              :multiline="composerInputMultiline"
              :empty="!message"
              :readonly="inputLockedForTyping"
              :aria-expanded="showSuggestions || interactivePickerOpen"
              :mcp-servers="settingStore.mcpServers ?? []"
              :skills="composerSkillMeta"
              :plugins="pluginsStore.plugins"
              :file-catalog="workspaceFiles"
              class="peek-scrollbar"
              @caret-change="onComposerCaretChange"
              @input="onComposerInput"
              @keydown="handleKeydown"
              @paste="handlePaste"
              @oversized-paste="handleOversizedPaste"
            />
          </div>
          <div
            v-show="inlineCompletionOpen"
            ref="completionHostRef"
            class="completion-host"
            data-tauri-drag-region="false"
          />
        </div>
      </Teleport>
      <div v-if="props.quickEntry" ref="quickActionsRef" class="quick-entry-actions">
        <button
          type="button"
          class="quick-options-btn"
          :aria-expanded="optionsOpen"
          :aria-controls="optionsId"
          @click.stop="toggleQuickOptions"
        >
          {{ tr(language, "chatInput.options") }}
          <ChevronDown :size="13" aria-hidden="true" />
        </button>
      </div>
      <div
        v-show="
          showAllControls || currentWorkspace || effectiveChatMode !== 'agent' || showUsageRing
        "
        :id="props.quickEntry ? optionsId : undefined"
        class="input-footer"
      >
        <div class="input-footer-primary">
          <button
            v-if="props.appearance !== 'overlay'"
            ref="attachButtonRef"
            type="button"
            class="attach-trigger-btn"
            data-picker-trigger
            data-tauri-drag-region="false"
            :class="{ open: attachPanelOpen }"
            :title="tr(language, 'chatInput.attachResources')"
            :aria-label="tr(language, 'chatInput.attachResources')"
            :aria-expanded="attachPanelOpen"
            aria-haspopup="dialog"
            @mousedown.stop
            @click.stop="toggleAttachPanel"
          >
            <Plus :size="18" :stroke-width="2" aria-hidden="true" />
          </button>

          <div
            v-if="
              props.showWorkspaceButton &&
              (showAllControls || currentWorkspace) &&
              (!props.workspaceLocked || Boolean(props.boundWorkspaceId))
            "
            class="workspace-control"
            :class="{ active: Boolean(currentWorkspace), open: workspacePickerOpen }"
          >
            <button
              v-if="!props.workspaceLocked"
              type="button"
              class="workspace-btn"
              ref="workspaceButtonRef"
              :disabled="props.workspaceLocked"
              data-picker-trigger
              data-tauri-drag-region="false"
              :title="workspaceTooltip"
              @click.stop="toggleWorkspacePicker"
            >
              <Folder :size="14" />
              <span v-if="currentWorkspace" class="workspace-name">
                {{ currentWorkspace.name }}
              </span>
              <span v-else class="workspace-name">{{ tr(language, "workspace") }}</span>
            </button>
            <span v-else class="workspace-btn locked-workspace" :title="workspaceTooltip">
              <Folder :size="14" />
              <span class="workspace-name">
                {{ currentWorkspace?.name || props.boundWorkspaceId }}
              </span>
            </span>
            <button
              v-if="currentWorkspace && !props.workspaceLocked"
              type="button"
              class="workspace-exit-btn"
              data-tauri-drag-region="false"
              :title="tr(language, 'chatInput.exitWorkspace')"
              :aria-label="tr(language, 'chatInput.exitWorkspace')"
              @click.stop="exitCurrentWorkspace"
            >
              <X :size="13" />
            </button>
          </div>

          <ImageGenToolbar
            v-if="effectiveChatMode === 'image' && props.inlineComposer && showAllControls"
            class="image-gen-footer-options"
            compact
            :model-value="imageGenOptions"
            :language="language"
            :open-field="imageGenPickerOpen"
            @open="toggleImageGenPicker"
          />

          <div
            v-if="showAllControls || effectiveChatMode !== 'agent'"
            class="model-picker chat-mode-slot"
          >
            <button
              ref="chatModeButtonRef"
              type="button"
              class="model-badge footer-chip"
              data-picker-trigger
              data-tauri-drag-region="false"
              :class="{ open: chatModePickerOpen }"
              :title="chatModeBadgeTitle"
              :aria-label="chatModeBadgeTitle"
              aria-haspopup="listbox"
              :aria-expanded="chatModePickerOpen"
              @mousedown.stop
              @click.stop="toggleChatModeMenu"
            >
              <component :is="chatModeIcon" :size="13" class="footer-chip-icon" />
              <span v-if="!props.inlineComposer || props.quickEntry" class="model-name">
                {{ chatModeLabel }}
              </span>
              <ChevronDown v-if="!props.inlineComposer" :size="11" class="model-chevron" />
            </button>
          </div>

          <div
            v-if="currentWorkspace"
            class="model-picker approval-slot"
            :class="{ dormant: effectiveChatMode === 'ask' }"
            :aria-hidden="effectiveChatMode === 'ask'"
          >
            <button
              ref="approvalButtonRef"
              type="button"
              class="model-badge footer-chip"
              data-picker-trigger
              data-tauri-drag-region="false"
              :class="{
                open: approvalPickerOpen,
                'is-full-approve': sessionToolApprovalMode === 'alwaysAllow',
              }"
              :title="approvalBadgeTitle"
              :aria-label="approvalBadgeTitle"
              aria-haspopup="listbox"
              :aria-expanded="approvalPickerOpen"
              :tabindex="effectiveChatMode === 'ask' ? -1 : 0"
              :disabled="effectiveChatMode === 'ask'"
              @mousedown.stop
              @click.stop="toggleApprovalMenu"
            >
              <component
                :is="getApprovalIcon(sessionToolApprovalMode)"
                :size="13"
                class="footer-chip-icon"
              />
              <span v-if="!props.inlineComposer || props.quickEntry" class="model-name">
                {{ approvalModeLabel }}
              </span>
              <ChevronDown v-if="!props.inlineComposer" :size="11" class="model-chevron" />
            </button>
          </div>
        </div>

        <div class="input-footer-actions">
          <slot name="actions" />

          <div v-if="showAllControls" class="composer-model-controls">
            <div class="model-picker model-slot">
              <TooltipProvider :delay-duration="220">
                <Tooltip :disabled="modelPickerOpen || !currentProviderHover">
                  <TooltipTrigger as-child>
                    <button
                      ref="modelButtonRef"
                      type="button"
                      class="model-badge footer-chip"
                      data-picker-trigger
                      data-tauri-drag-region="false"
                      :class="{ open: modelPickerOpen, confirm: modelChipConfirm }"
                      :aria-label="modelBadgeTitle"
                      :title="modelBadgeTitle"
                      aria-haspopup="listbox"
                      :aria-expanded="modelPickerOpen"
                      @mousedown.stop.prevent
                      @click.stop="toggleModelMenu"
                    >
                      <span class="footer-chip-icon-slot" aria-hidden="true">
                        <component
                          :is="currentModelProviderIcon || Bot"
                          :size="13"
                          class="footer-chip-icon"
                        />
                      </span>
                      <span class="model-name" :key="currentModelDisplayName">
                        {{ currentModelDisplayName }}
                      </span>
                      <ChevronDown :size="11" class="model-chevron" />
                    </button>
                  </TooltipTrigger>
                  <TooltipContent
                    v-if="currentProviderHover"
                    side="top"
                    :side-offset="8"
                    class="model-provider-tooltip"
                  >
                    <ModelProviderTip
                      :name="currentProviderHover.name"
                      :detail="currentProviderHover.detail"
                      :brand-icon="currentProviderHover.brandIcon"
                      :favicon="currentProviderHover.favicon"
                    />
                  </TooltipContent>
                </Tooltip>
              </TooltipProvider>
            </div>

            <div
              v-if="showThinkingTierPicker && currentWorkspace"
              class="model-picker thinking-slot"
            >
              <button
                ref="thinkingTierButtonRef"
                type="button"
                class="model-badge footer-chip"
                data-picker-trigger
                data-tauri-drag-region="false"
                :title="thinkingTierBadgeTitle"
                :aria-label="thinkingTierBadgeTitle"
                :aria-expanded="thinkingPopupOpen"
                aria-haspopup="dialog"
                :class="{ open: thinkingPopupOpen }"
                @mousedown.stop
                @click.stop="
                  thinkingPopupOpen ? closeThinkingTierPicker() : openThinkingTierPicker()
                "
              >
                <span class="model-name">{{ currentThinkingTierLabel }}</span>
              </button>
            </div>
          </div>

          <span
            v-if="
              showAllControls &&
              ((settingStore.showTokenBudget && conversationTokenCount) ||
                (settingStore.showCacheHit && cacheHitPercent != null))
            "
            class="conversation-token-meta"
          >
            <span
              v-if="settingStore.showTokenBudget && conversationTokenCount"
              class="conversation-token-count"
              :title="conversationTokenTitle"
            >
              {{ formatTokenCount(conversationTokenCount, language) }}
            </span>
            <span
              v-if="
                settingStore.showTokenBudget &&
                conversationTokenCount &&
                settingStore.showCacheHit &&
                cacheHitPercent != null
              "
              class="conversation-token-sep"
              aria-hidden="true"
            >
              |
            </span>
            <span
              v-if="settingStore.showCacheHit && cacheHitPercent != null"
              class="conversation-cache-hit"
              :title="cacheHitTitle"
            >
              {{ cacheHitPercent }}%
            </span>
          </span>

          <ContextUsageRing
            v-if="showUsageRing"
            :usage="contextUsage"
            :panel-target="props.floatingPickerTarget"
            :panel-style="chipPickerStyle"
            :open="props.floatingPickerTarget ? contextUsageOpen : undefined"
            @open-change="onContextUsageOpenChange"
          />

          <Teleport
            :to="quickActionsRef || 'body'"
            :disabled="!props.quickEntry || !quickActionsRef"
          >
            <button
              v-if="sending && canSend"
              type="button"
              class="send-btn pause"
              data-tauri-drag-region="false"
              :aria-label="tr(language, 'pause')"
              :disabled="interactivePickerOpen"
              @click="emit('pause')"
            >
              <svg viewBox="0 0 16 16" fill="none" aria-hidden="true">
                <rect x="3.75" y="3.75" width="8.5" height="8.5" rx="2.25" fill="currentColor" />
              </svg>
            </button>

            <button
              type="button"
              class="send-btn"
              data-tauri-drag-region="false"
              :class="showPauseIcon ? 'pause' : canSend ? 'active' : ''"
              :aria-label="tr(language, showPauseIcon ? 'pause' : 'send')"
              :title="sending && canSend ? tr(language, 'attachInjectHint') : undefined"
              :disabled="sendButtonDisabled"
              @click="submit"
            >
              <svg v-if="!showPauseIcon" viewBox="0 0 16 16" fill="none" aria-hidden="true">
                <path
                  d="M8 13V3M3.5 7.5L8 3L12.5 7.5"
                  stroke="currentColor"
                  stroke-width="1.35"
                  stroke-linejoin="round"
                />
              </svg>
              <svg v-else viewBox="0 0 16 16" fill="none" aria-hidden="true">
                <rect x="3.75" y="3.75" width="8.5" height="8.5" rx="2.25" fill="currentColor" />
              </svg>
            </button>
          </Teleport>
        </div>
      </div>
    </div>
    <AppConfirmDialog ref="approvalConfirmDialogRef" />
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, useId, watch } from "vue";
import { AppConfirmDialog } from "@/components/ui/confirm-dialog";
import { fullApprovalConfirmOptions } from "@/services/chat/fullApprovalConfirm";
import { useEventListener } from "@vueuse/core";
import { storeToRefs } from "pinia";
import {
  Bot,
  ChevronDown,
  Plus,
  File,
  Folder,
  X,
  MessageCircle,
  Sparkle,
  Paintbrush,
  ShieldCheck,
  Shield,
  ShieldOff,
  ListChecks,
  Check,
  Ban,
} from "@lucide/vue";
import HistoryPicker from "./input/HistoryPicker.vue";
import ModelPicker from "./input/ModelPicker.vue";
import ModelProviderTip from "./input/ModelProviderTip.vue";
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@/components/ui/tooltip";
import OptionPicker from "./input/OptionPicker.vue";
import ThinkingEffortSlider from "./input/ThinkingEffortSlider.vue";
import AskUserPicker from "./input/AskUserPicker.vue";
import PathPermissionPicker from "./input/PathPermissionPicker.vue";
import ToolApprovalPicker from "./input/ToolApprovalPicker.vue";
import FileMentionPicker from "./input/FileMentionPicker.vue";
import HashMentionPicker from "./input/HashMentionPicker.vue";
import CommandSuggestions from "./input/CommandSuggestions.vue";
import WorkspacePickerPanel from "./input/WorkspacePickerPanel.vue";
import AttachResourcePanel from "./input/AttachResourcePanel.vue";
import ImageGenToolbar from "./input/ImageGenToolbar.vue";
import { useSessionlessChatMode } from "@/composables/chat/useSessionlessChatMode";
import ImageGenSettingsPanel from "./input/ImageGenSettingsPanel.vue";
import ContextUsageRing from "./ContextUsageRing.vue";
import ComposerEditable from "./ComposerEditable.vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
import { executeSlashCommand, slashCommands } from "@/commands/slash";
import { listSkills } from "@/commands/skills";
import { peekInstallIcon, warmInstallIcons } from "@/services/iconCache";
import {
  getPlanMode,
  setPlanMode,
  openSessionInOverlay,
  openSessionInWorkbench,
} from "@/services/ipc";
import { createLogger } from "@/services/logger";
import { tr } from "@/services/i18n";
import { codeLanguageForPath } from "@/services/chat/codeLanguage";
import {
  formatMentionPath,
  formatResourceMention,
  normalizeMentionPath,
} from "@/services/chat/composerSegments";
import { createPastedTextFile } from "@/services/chat/longText";
import {
  activeFilePathMention,
  activeHashMention,
  filterHashMentionItems,
  isHashableAgentPlugin,
  type HashMentionItem,
} from "@/services/chat/hashMentions";
import { recordResourceUsage, sortByResourceUsage } from "@/services/usage/resourceUsage";
import {
  CONTEXT_USAGE_WARNING_RATIO,
  formatTokenCount,
  promptCacheHitPercent,
  promptTokenTotal,
} from "@/services/chat/tokenEstimate";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { useChatModelStore } from "@/stores/chatModel";
import { useSettingStore } from "@/stores/setting";
import { usePluginsStore } from "@/stores/plugins";
import { pluginIconUrl } from "@/services/plugins/ipc";
import { warmProviderFavicons } from "@/services/providerFavicon";
import {
  getModelIcon,
  getModelDisplayLabel,
  getModelDisplaySubtitle,
  getProviderHoverInfo,
  groupModelsByProvider,
} from "@/lib/providerIcons";
import {
  findModelEntry,
  getActiveThinkingVariant,
  getThinkingTierOptions,
  isKnownModelSelection,
  isModelEntrySelected,
  localizeThinkingTierLabel,
} from "@/lib/modelThinking";
import {
  effectiveReasoningEffort,
  effortOptionsForControl,
  isReasoningEffort,
  resolveReasoningControl,
} from "@/lib/reasoningControl";
import { useChatStore, type SessionCompose } from "@/stores/chat";
import {
  localizedOptionLabel,
  normalizeChatMode,
  reasoningEffortOptions,
  toolApprovalModeOptions,
  type ChatMode,
  type ToolApprovalMode,
} from "@/types/setting";
import {
  applyImageGenField,
  decodeImageModelSelection,
  defaultImageGenCompose,
  imageGenFieldDefs,
  imageGenPickerWidth,
  isImageGenListField,
  isImageGenSettingsField,
  listImageModelChoices,
  normalizeImageGenCompose,
  selectedImageModelChoiceId,
  type ImageGenCompose,
  type ImageGenFieldId,
} from "@/services/chat/imageGenMode";
import type { ChatI18nKey } from "@/services/locales/chat";
import { hasConfiguredProvider } from "@/services/onboarding/providerReady";
import type {
  CapturedContext,
  ChatModelInfo,
  ChatSessionSummary,
  PathPermissionDecision,
  ToolApprovalDecision,
  ToolApprovalSession,
} from "@/types/chat";
import {
  clearCurrentWorkspace,
  createWorkspace,
  getCurrentWorkspace,
  listWorkspaces,
  listWorkspaceFiles,
  selectWorkspaceFolder,
  switchWorkspace,
  type Workspace,
} from "@/commands/workspace";
import { useAskUserFlow, type AskUserSession } from "@/composables/chat/useAskUserFlow";
import { useComposerAttachments } from "@/composables/chat/useComposerAttachments";
import UserAvatar from "@/components/chat/UserAvatar.vue";
import { useComposerDraft } from "@/composables/chat/useComposerDraft";
import { useComposerKeyboard } from "@/composables/chat/useComposerKeyboard";
import { useComposerPickerFocus } from "@/composables/chat/useComposerPickerFocus";
import { useComposerLayout } from "@/composables/chat/useComposerLayout";
import { useComposerMentions } from "@/composables/chat/useComposerMentions";
import { useComposerPickers } from "@/composables/chat/useComposerPickers";
import { useComposerResize } from "@/composables/chat/useComposerResize";
import { useComposerSubmit } from "@/composables/chat/useComposerSubmit";
import { attachMessageReply, type MessageReply } from "@/services/chat/selectionAttachment";
import { useContextUsage } from "@/composables/chat/useContextUsage";

export type { AskUserSession };

export interface PathPermissionSession {
  requestId: string;
  path: string;
  operation: string;
  toolName: string;
}

const log = createLogger("chat-input");

function revealInlineComposer() {
  if (props.inputTarget) {
    void nextTick(() => {
      requestAnimationFrame(() => props.inputTarget?.scrollIntoView({ block: "nearest" }));
    });
  }
}

const props = withDefaults(
  defineProps<{
    sending?: boolean;
    placeholder?: string;
    enableCommands?: boolean;
    closeOnEscape?: boolean;
    askUser?: AskUserSession | null;
    pathPermission?: PathPermissionSession | null;
    toolApproval?: ToolApprovalSession | null;
    historySessions?: ChatSessionSummary[] | null;
    showWorkspaceButton?: boolean;
    selectionLines?: number;
    sessionId?: string;
    capturedContext?: CapturedContext | null;
    contextReady?: boolean;
    overlayPickers?: boolean;
    appearance?: "overlay" | "workbench";
    inlineComposer?: boolean;
    quickEntry?: boolean;
    inputTarget?: HTMLElement | null;
    workspaceLocked?: boolean;
    boundWorkspaceId?: string | null;
    floatingPickerTarget?: HTMLElement | null;
    pickerDirection?: "up" | "down";
  }>(),
  {
    sending: false,
    placeholder: "",
    enableCommands: true,
    closeOnEscape: true,
    showWorkspaceButton: false,
    selectionLines: 0,
    sessionId: "",
    capturedContext: null,
    contextReady: false,
    overlayPickers: false,
    appearance: "overlay",
    // An omitted history list means no picker is open. Without this default,
    // `undefined !== null` keeps the input locked in history navigation mode.
    historySessions: null,
  },
);

const emit = defineEmits<{
  submit: [message: string];
  pause: [];
  close: [];
  newConversation: [];
  askUserComplete: [answer: string];
  pathPermissionComplete: [decision: PathPermissionDecision];
  toolApprovalComplete: [decision: ToolApprovalDecision];
  openHistory: [];
  historySelect: [sessionId: string];
  historyClose: [];
  removeSelection: [];
  previewImage: [source: string];
  configureProvider: [];
  layoutChange: [
    payload: {
      showSuggestions: boolean;
      suggestionCount: number;
      showModelMenu: boolean;
      modelMenuHeight: number;
      askUserRowCount: number;
      pickerRowCount: number;
      pickerHeight?: number;
      hasImages?: boolean;
      hasFiles?: boolean;
      isPreviewOpen?: boolean;
      /** Measured .input-bar height so Alt+Alt can grow with multi-line input. */
      inputBarHeight?: number;
      layoutReason?: "picker" | "chrome" | "other";
    },
  ];
  modelChange: [modelId: string];
}>();

let onAfterUndoImpl: () => void = () => {};
let emitLayoutChangeImpl: (force?: boolean) => void = () => {};

const sessionIdRef = computed(() => props.sessionId ?? "");
const replyTarget = ref<MessageReply | null>(null);

const {
  message,
  composerSegments,
  composerUndo,
  hasComposerChips,
  serializeComposerSegments,
  captureComposerSnapshot,
  undoComposerSnapshot,
  clearComposerSegments,
  persistDraft,
  loadDraft,
} = useComposerDraft({
  sessionId: sessionIdRef,
  onAfterUndo: () => onAfterUndoImpl(),
});

const composerRef = ref<InstanceType<typeof ComposerEditable> | null>(null);

const {
  composerInputMultiline,
  composerCaret,
  syncComposerCaret,
  onComposerInput,
  onComposerCaretChange,
  scheduleResizeComposerInput,
  resizeComposerInput,
  resizeWorkbenchInput,
  disposeComposerResize,
} = useComposerResize({
  composerRef,
  message,
  appearance: computed(() => props.appearance),
  emitLayoutChange: () => emitLayoutChangeImpl(),
});

let composerShellResizeObserver: ResizeObserver | null = null;

const selectedIndex = ref(0);
const workspacePickerOpen = ref(false);
const attachPanelOpen = ref(false);
const workspaceQuickSelectOnly = ref(false);
let isInteractionRequestOpenImpl: () => boolean = () => false;

const {
  mentionSuggestSuppressed,
  isMentionSuggestSuppressed,
  suppressMentionSuggestions,
  clearMentionSuppression,
} = useComposerMentions({
  resetSelectedIndex: () => {
    selectedIndex.value = 0;
  },
  emitLayoutChange: () => emitLayoutChangeImpl(),
});

const chatInputShellRef = ref<HTMLElement | null>(null);
const completionHostRef = ref<HTMLElement | null>(null);
const inlineCompletionOpen = computed(
  () => props.inlineComposer && showSuggestions.value && !interactivePickerOpen.value,
);
const pickerTeleportTarget = computed(() =>
  inlineCompletionOpen.value ? completionHostRef.value : props.floatingPickerTarget,
);
const approvalConfirmDialogRef = ref<InstanceType<typeof AppConfirmDialog> | null>(null);
const fullApprovalConfirmOpen = ref(false);
const fullApprovalBubbleCopy = computed(() => fullApprovalConfirmOptions(language.value));
const attachButtonRef = ref<HTMLButtonElement | null>(null);
const workspaceButtonRef = ref<HTMLButtonElement | null>(null);
const chatModeButtonRef = ref<HTMLButtonElement | null>(null);
const modelButtonRef = ref<HTMLButtonElement | null>(null);
const thinkingTierButtonRef = ref<HTMLButtonElement | null>(null);
const approvalButtonRef = ref<HTMLButtonElement | null>(null);

watch(selectedIndex, async () => {
  await nextTick();
  const activeEl = document.querySelector<HTMLElement>(".command-item.active");
  const list = activeEl?.closest<HTMLElement>(".command-list");
  if (!activeEl || !list) return;
  // Keep scrolling inside the picker only —never scrollIntoView on the
  // document / message list (that hides the picker header / question).
  const sticky = list.querySelector<HTMLElement>(".picker-sticky-head");
  const stickyHeight = sticky?.offsetHeight ?? 0;
  const itemTop = activeEl.offsetTop;
  const itemBottom = itemTop + activeEl.offsetHeight;
  const viewTop = list.scrollTop + stickyHeight;
  const viewBottom = list.scrollTop + list.clientHeight;
  if (itemTop < viewTop) {
    list.scrollTop = Math.max(0, itemTop - stickyHeight);
  } else if (itemBottom > viewBottom) {
    list.scrollTop = itemBottom - list.clientHeight;
  }
});

const modelChipConfirm = ref(false);
let modelChipConfirmTimer: ReturnType<typeof setTimeout> | null = null;

const settingStore = useSettingStore();
const pluginsStore = usePluginsStore();
watch(
  () => settingStore.customProviders,
  (providers) => {
    warmProviderFavicons(providers);
  },
  { immediate: true, deep: true },
);
const chatStore = useChatStore();
const chatModelStore = useChatModelStore();
const { language } = storeToRefs(settingStore);

const {
  askQuestionIndex,
  askCustomInputOpen,
  askCustomText,
  showAskUserPicker,
  askQuestionCount,
  activeAskQuestion,
  activeAskOptions,
  askConfirmRowIndex,
  askSelectedCount,
  askPickerRowCount,
  isAskOptionSelected,
  selectAskOption,
  closeAskCustomInput,
  submitCustomAskAnswer,
  confirmAskSelection,
  askIsPlanSwitch,
} = useAskUserFlow({
  language,
  askUser: () => props.askUser,
  selectedIndex,
  emitAskUserComplete: (answer) => emit("askUserComplete", answer),
  emitLayoutChange: () => emitLayoutChangeImpl(),
  syncPopupState: (open) => syncPopupState(open),
});

function onCancelAskCustomInput() {
  closeAskCustomInput();
  void focusInput();
}

function onNavigateFromAskCustomInput(delta: number) {
  closeAskCustomInput();
  const totalRows = activeAskOptions.value.length + (activeAskQuestion.value?.multiSelect ? 1 : 0);
  if (totalRows > 0) {
    selectedIndex.value = (selectedIndex.value + delta + totalRows) % totalRows;
  }
  void focusInput();
}

const {
  attachedImages,
  attachedEditSources,
  attachedFiles,
  fileDragOver,
  previewImage,
  removeAttachedImage,
  removeAttachedFile,
  ingestDroppedOrPastedFiles,
  onFileDragOver,
  onFileDragLeave,
  onFileDrop,
  applyCapturedImages,
  attachImageEditReference,
  formatAttachedImagesForMessage,
  clearAttachedImages,
  clearAttachedFiles,
  attachedFilesMessagePrefix,
  persistAttachments,
  loadAttachments,
  restoreAttachments,
} = useComposerAttachments({
  sessionId: sessionIdRef,
  language,
  emitLayoutChange: () => emitLayoutChangeImpl(),
  emitPreviewImage: (url) => emit("previewImage", url),
  effectiveChatMode: () => effectiveChatMode.value,
  selectChatMode: (mode) => selectChatMode(mode),
  pushComposerUndo: (snapshot) => {
    composerUndo.push(snapshot);
  },
  captureComposerSnapshot,
  clearComposerSegments,
  setMentionSuggestSuppressed: () => clearMentionSuppression(),
  setComposerDraftText: (draft) => {
    if (composerRef.value) {
      composerRef.value.setText(draft, draft.length);
    } else {
      message.value = draft;
    }
  },
  resizeComposerInput: () => {
    resizeComposerInput();
  },
  focusInput: () => focusInput(),
});

watch(composerSegments, () => {
  void nextTick(() => scheduleResizeComposerInput());
});

watch(
  () => props.capturedContext?.selectedImages,
  (images) => {
    void applyCapturedImages(images);
  },
  { immediate: true, deep: true },
);

function formatTime(timestamp: number) {
  const date = new Date(timestamp);
  const now = new Date();

  const isToday = date.toDateString() === now.toDateString();
  if (isToday) {
    return date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hour12: false });
  }

  const yesterday = new Date(now);
  yesterday.setDate(now.getDate() - 1);
  const isYesterday = date.toDateString() === yesterday.toDateString();
  if (isYesterday) {
    return tr(language.value, "yesterday");
  }

  return `${date.getMonth() + 1}/${date.getDate()}`;
}

// Model selection is per-conversation (chatStore.sessionCompose). A session
// without its own choice inherits the last used conversation on first open.
const chatModel = ref("");
const chatModelProvider = ref("");

const {
  contextUsage,
  conversationTokenCount,
  conversationTokenTitle,
  sessionCacheUsage,
  refreshContextUsage,
} = useContextUsage({
  sessionId: () => props.sessionId,
  capturedContext: () => props.capturedContext,
  chatModel,
});

function syncComposeToModel() {
  if (!props.sessionId) {
    chatModel.value = settingStore.chatModel;
    chatModelProvider.value = settingStore.chatModelProvider;
    return;
  }
  const compose = chatStore.ensureCompose(props.sessionId);
  if (compose.chatModel !== chatModel.value) {
    chatModel.value = compose.chatModel;
  }
  if (compose.chatModelProvider !== chatModelProvider.value) {
    chatModelProvider.value = compose.chatModelProvider;
  }
}
syncComposeToModel();

watch(
  () => [settingStore.chatModel, settingStore.chatModelProvider],
  () => {
    if (!props.sessionId) syncComposeToModel();
  },
);

watch(
  () => props.sessionId,
  (next, prev) => {
    if (prev && prev !== next) {
      persistDraft(prev, serializeComposerSegments(), true);
      persistAttachments(prev, true);
    }
    syncComposeToModel();
    loadDraft();
    loadAttachments();
  },
  { immediate: true },
);

const modelStatusText = computed(() => ({
  loading: tr(language.value, "loadingModels"),
  empty: tr(language.value, "noModels"),
}));

const availableModels = computed(() => {
  const models = [...chatModelStore.models];
  const current = chatModel.value.trim();

  if (
    current &&
    models.length > 0 &&
    !models.some((model) => isModelEntrySelected(model, current, chatModelProvider.value))
  ) {
    models.unshift({ id: current, ownedBy: "", provider: chatModelProvider.value });
  }

  return models;
});

const modelSearchQuery = ref("");

function beginModelFilterSession() {
  modelSearchQuery.value = "";
}

function endModelFilterSession() {
  modelSearchQuery.value = "";
}

const {
  modelPickerOpen,
  modelPickerProvider,
  approvalPickerOpen,
  thinkingTierPickerOpen,
  thinkingPickerMode,
  chatModePickerOpen,
  imageGenPickerOpen,
  contextUsageOpen,
  syncPopupState,
  closeModelPicker,
  closeApprovalPicker,
  closeChatModePicker,
  closeThinkingTierPicker,
  closeImageGenPicker,
  closeApprovalMenu,
  closeChatModeMenu,
  closeThinkingTierMenu,
  closeChipPickers,
  dismissFloatingPickers,
  handleDocumentPointerDown,
  prepareChipPicker,
} = useComposerPickers({
  emitLayoutChange: () => emitLayoutChangeImpl(),
  endModelFilterSession,
  onHistoryClose: () => {
    if (Array.isArray(props.historySessions)) {
      emit("historyClose");
    }
  },
  workspacePickerOpen,
  workspaceQuickSelectOnly,
  attachPanelOpen,
  isInteractionRequestOpen: () => isInteractionRequestOpenImpl(),
});

function modelMatchesFilter(model: (typeof availableModels.value)[number], query: string) {
  const q = query.trim().toLowerCase();
  if (!q) {
    return true;
  }
  const haystack = [
    model.id,
    model.provider,
    model.ownedBy,
    getModelDisplayLabel(model),
    getModelDisplaySubtitle(model) ?? "",
  ]
    .join(" ")
    .toLowerCase();
  return haystack.includes(q);
}

const modelPickerModels = computed(() => {
  const models = availableModels.value;
  if (!modelPickerOpen.value) {
    return models;
  }
  return models.filter((model) => modelMatchesFilter(model, modelSearchQuery.value));
});

const modelPickerGroups = computed(() =>
  groupModelsByProvider(modelPickerModels.value, settingStore.customProviders),
);

const modelPickerHierarchical = computed(() => false);

const modelPickerShowingGroups = computed(
  () => modelPickerHierarchical.value && modelPickerProvider.value === null,
);

const modelPickerActiveModels = computed(() =>
  modelPickerGroups.value.flatMap((group) => group.models),
);

const modelPickerEmptyText = computed(() => {
  if (modelPickerOpen.value && modelSearchQuery.value.trim()) {
    return modelPickerShowingGroups.value
      ? tr(language.value, "noMatchingProviders")
      : tr(language.value, "noMatchingModels");
  }
  return modelStatusText.value.empty;
});

const currentModelEntry = computed(() =>
  findModelEntry(availableModels.value, chatModel.value, chatModelProvider.value),
);

const cacheHitPercent = computed(() => {
  const usage = sessionCacheUsage.value;
  if (!usage) return null;
  return promptCacheHitPercent(usage.inputTokens, usage.cacheReadTokens);
});

const cacheHitTitle = computed(() => {
  const usage = sessionCacheUsage.value;
  const percent = cacheHitPercent.value;
  if (!usage || percent == null) return "";
  const prompt = promptTokenTotal(usage.inputTokens, usage.cacheReadTokens);
  return tr(language.value, "tokens.cacheHitTitle", {
    percent,
    cached: formatTokenCount(usage.cacheReadTokens, language.value),
    prompt: formatTokenCount(prompt, language.value),
  });
});

const reasoningControl = computed(() =>
  resolveReasoningControl({
    modelId: chatModel.value,
    providerId: chatModelProvider.value,
    entry: currentModelEntry.value,
    customProviders: settingStore.customProviders,
  }),
);

const showThinkingTierPicker = computed(() => reasoningControl.value.kind !== "none");

const thinkingTierSelectedId = computed(() => {
  if (reasoningControl.value.kind === "effort") {
    return effectiveReasoningEffort(settingStore.reasoningEffort, reasoningControl.value);
  }
  return chatModel.value;
});

const thinkingTierPickerOptions = computed(() => {
  const control = reasoningControl.value;
  const options =
    control.kind === "effort"
      ? effortOptionsForControl(control).map((option) => ({
          id: option.value,
          label: localizedOptionLabel(option, language.value),
        }))
      : (() => {
          const entry = currentModelEntry.value;
          if (!entry || control.kind !== "variants") {
            return [];
          }
          return getThinkingTierOptions(entry).map((variant) => ({
            id: variant.id,
            label: localizeThinkingTierLabel(variant.label, language.value),
          }));
        })();
  return options;
});

const currentThinkingTierLabel = computed(() => {
  const control = reasoningControl.value;
  if (control.kind === "effort") {
    const effort = effectiveReasoningEffort(settingStore.reasoningEffort, control);
    const option = reasoningEffortOptions.find((item) => item.value === effort);
    return option ? localizedOptionLabel(option, language.value) : "";
  }
  const entry = currentModelEntry.value;
  if (!entry) {
    return "";
  }
  const active = getActiveThinkingVariant(entry, chatModel.value);
  return active ? localizeThinkingTierLabel(active.label, language.value) : "";
});

const thinkingTierBadgeTitle = computed(() =>
  tr(language.value, "currentThinkingTier", { tier: currentThinkingTierLabel.value }),
);

const currentModelProviderIcon = computed(() => {
  const entry = currentModelEntry.value;
  if (!entry) return null;
  return getModelIcon(entry);
});

const needsProviderSetup = computed(
  () => chatModelStore.models.length === 0 && !hasConfiguredProvider(settingStore),
);

const currentModelDisplayName = computed(() => {
  if (needsProviderSetup.value) return tr(language.value, "modelNotConfigured");
  const current = chatModel.value.trim();
  if (!current || (chatModelStore.models.length === 0 && !chatModelStore.loading)) {
    return tr(language.value, "chooseModel");
  }
  const match = currentModelEntry.value;
  if (!match && chatModelStore.models.length === 0) {
    return tr(language.value, "chooseModel");
  }
  return getModelDisplayLabel(match ?? { id: current, provider: "", displayName: undefined });
});

const currentProviderHover = computed(() => {
  const provider = currentModelEntry.value?.provider?.trim() || chatModelProvider.value.trim();
  return getProviderHoverInfo(provider, settingStore.customProviders);
});

const modelBadgeTitle = computed(() => {
  if (needsProviderSetup.value) return tr(language.value, "modelNotConfigured");
  const current = chatModel.value.trim();
  if (!current || chatModelStore.models.length === 0) {
    return tr(language.value, "chooseModel");
  }
  const match = currentModelEntry.value;
  const model = getModelDisplayLabel(
    match ?? { id: current, provider: "", displayName: undefined },
  );
  const provider = currentProviderHover.value?.name;
  return provider
    ? `${tr(language.value, "currentModel", { model })} · ${provider}`
    : tr(language.value, "currentModel", { model });
});

/** Per-conversation mode/approval choices; sessionless overlay falls back to
 * global settings so its pickers keep working without a conversation. */
const sessionlessChatMode = useSessionlessChatMode(() => settingStore.chatMode);
const sessionChatMode = computed(() => {
  if (!props.sessionId) {
    return sessionlessChatMode.mode.value;
  }
  // Read-only: never call ensureCompose inside a computed (it mutates the store
  // and can trip "Maximum recursive updates exceeded").
  const compose = chatStore.sessionCompose[props.sessionId];
  return normalizeChatMode(compose?.chatMode ?? settingStore.chatMode);
});
/** Session mode chip follows the user's picker choice only. */
const effectiveChatMode = computed<ChatMode>(() => sessionChatMode.value);
const quickActionsRef = ref<HTMLElement | null>(null);
const optionsId = useId();
const optionsOpen = ref(false);
const showAllControls = computed(() => !props.quickEntry || optionsOpen.value);
const showUsageRing = computed(
  () =>
    settingStore.showContextUsage &&
    contextUsage.value.contextWindowTokens > 0 &&
    (showAllControls.value || contextUsage.value.usageRatio >= CONTEXT_USAGE_WARNING_RATIO),
);

function toggleQuickOptions() {
  dismissFloatingPickers();
  optionsOpen.value = !optionsOpen.value;
  if (!optionsOpen.value) void focusInput();
}

function onOptionsEscape(event: KeyboardEvent) {
  if (
    !optionsOpen.value ||
    event.defaultPrevented ||
    interactivePickerOpen.value ||
    showSuggestions.value
  )
    return;
  event.preventDefault();
  event.stopPropagation();
  toggleQuickOptions();
}

watch(
  () => props.quickEntry,
  () => {
    optionsOpen.value = false;
  },
);
const overlayImageGen = ref(defaultImageGenCompose());
const imageGenOptions = computed(() => {
  if (!props.sessionId) return overlayImageGen.value;
  return normalizeImageGenCompose(chatStore.sessionCompose[props.sessionId]?.imageGen);
});

function setImageGenOptions(next: ImageGenCompose) {
  const value = normalizeImageGenCompose(next);
  if (!props.sessionId) {
    overlayImageGen.value = value;
    return;
  }
  chatStore.ensureCompose(props.sessionId);
  chatStore.setCompose(props.sessionId, { imageGen: value });
}

watch(effectiveChatMode, (mode) => {
  if (mode !== "image") {
    closeImageGenPicker();
  }
  emitLayoutChange();
});
const sessionToolApprovalMode = computed(() => {
  if (!props.sessionId) {
    return settingStore.toolApprovalMode;
  }
  return (
    chatStore.sessionCompose[props.sessionId]?.toolApprovalMode ?? settingStore.toolApprovalMode
  );
});

const chatModeLabel = computed(() => {
  switch (effectiveChatMode.value) {
    case "ask":
      return tr(language.value, "chatModeAsk");
    case "plan":
      return tr(language.value, "chatModePlan");
    case "image":
      return tr(language.value, "chatModeImage");
    default:
      return tr(language.value, "chatModeAgent");
  }
});
const chatModeBadgeTitle = computed(() => {
  switch (effectiveChatMode.value) {
    case "ask":
      return tr(language.value, "currentChatModeAsk");
    case "plan":
      return tr(language.value, "currentChatModePlan");
    case "image":
      return tr(language.value, "currentChatModeImage");
    default:
      return tr(language.value, "currentChatModeAgent");
  }
});
const chatModeIcon = computed(() => {
  switch (effectiveChatMode.value) {
    case "ask":
      return MessageCircle;
    case "plan":
      return ListChecks;
    case "image":
      return Paintbrush;
    default:
      return Sparkle;
  }
});

async function syncPlanModeFromBackend(sessionId: string) {
  if (!sessionId) return;
  chatStore.ensureCompose(sessionId);
  try {
    const active = await getPlanMode(sessionId);
    chatStore.setSessionPlanMode(sessionId, Boolean(active));
  } catch (error) {
    log.warn("get_plan_mode failed", error);
  }
}

function updateCompose(
  patch: Partial<
    Pick<
      SessionCompose,
      "chatModel" | "chatModelProvider" | "chatMode" | "toolApprovalMode" | "imageGen"
    >
  >,
) {
  if (props.sessionId) {
    chatStore.ensureCompose(props.sessionId);
    chatStore.setCompose(props.sessionId, patch);
    return;
  }
  if (patch.chatMode) sessionlessChatMode.choose(patch.chatMode);
  // Keep Plan local until a session exists; leave the default mode unchanged.
  const { chatMode, ...rest } = patch;
  const safe = chatMode === "plan" ? rest : patch;
  if (Object.keys(safe).length) void settingStore.update(safe as never);
}

async function initializeSessionCompose(sessionId: string) {
  const mode = effectiveChatMode.value;
  chatStore.setCompose(sessionId, {
    chatModel: chatModel.value,
    chatModelProvider: chatModelProvider.value,
    chatMode: mode,
    toolApprovalMode: sessionToolApprovalMode.value,
    imageGen: imageGenOptions.value,
  });
  if (mode === "plan") {
    await setPlanMode(sessionId, true, "manual");
    chatStore.setSessionPlanMode(sessionId, true);
    chatStore.setSessionPlanTrigger(sessionId, "manual");
  }
}

function getApprovalIcon(mode: ToolApprovalMode) {
  switch (mode) {
    case "ask":
      return ShieldCheck;
    case "auto":
      // Auto-run under policy —guarded shield.
      return Shield;
    case "alwaysAllow":
      return ShieldOff;
  }
}

const chatModePickerOptions = computed(() => [
  {
    id: "ask",
    label: tr(language.value, "chatModeAsk"),
    icon: MessageCircle,
  },
  {
    id: "agent",
    label: tr(language.value, "chatModeAgent"),
    icon: Sparkle,
  },
  {
    id: "plan",
    label: tr(language.value, "chatModePlan"),
    icon: ListChecks,
  },
  {
    id: "image",
    label: tr(language.value, "chatModeImage"),
    icon: Paintbrush,
  },
]);
const approvalPickerOptions = computed(() =>
  toolApprovalModeOptions.map((option) => ({
    id: option.value,
    label: localizedOptionLabel(option, language.value),
    icon: getApprovalIcon(option.value),
    tone: option.value === "alwaysAllow" ? ("danger" as const) : undefined,
  })),
);
const approvalModeLabel = computed(() => {
  const current = approvalPickerOptions.value.find(
    (option) => option.id === sessionToolApprovalMode.value,
  );
  return current?.label ?? tr(language.value, "toolApprovalMode");
});
const approvalBadgeTitle = computed(() =>
  tr(language.value, "currentApprovalMode", { mode: approvalModeLabel.value }),
);

const showHistoryPicker = computed(() => Array.isArray(props.historySessions));

const historyItems = computed(() => props.historySessions ?? []);

const historyPickerRowCount = computed(() =>
  showHistoryPicker.value ? Math.max(historyItems.value.length, 1) : 0,
);

const showModelPicker = computed(() => modelPickerOpen.value);
const showChatModePicker = computed(() => chatModePickerOpen.value);
const showApprovalPicker = computed(() => approvalPickerOpen.value);
const showThinkingTierSlider = computed(
  () => thinkingTierPickerOpen.value && thinkingPickerMode.value === "slider",
);
const showThinkingTierList = computed(
  () => thinkingTierPickerOpen.value && thinkingPickerMode.value === "list",
);
const thinkingPopupOpen = computed(
  () => showThinkingTierSlider.value || showThinkingTierList.value,
);
const showImageGenPicker = computed(() => imageGenPickerOpen.value !== null);
const showImageGenSettingsPanel = computed(() => isImageGenSettingsField(imageGenPickerOpen.value));
const showImageGenListPicker = computed(() => isImageGenListField(imageGenPickerOpen.value));
const imageGenFieldGroups = computed(() => imageGenFieldDefs(imageGenOptions.value));
const imageGenPickerGroup = computed(
  () => imageGenFieldGroups.value.find((group) => group.id === imageGenPickerOpen.value) ?? null,
);
const imageGenModelChoices = computed(() => listImageModelChoices(settingStore.imageProviders));
const imageGenModelError = ref("");
const imageGenModelSaving = ref(false);
const imageGenPickerOptions = computed(() => {
  if (imageGenPickerOpen.value === "model") {
    const choices = imageGenModelChoices.value;
    if (choices.length === 0) {
      return [{ id: "", label: tr(language.value, "imageGen.noModels") }];
    }
    return choices.map((option) => {
      const modelId = decodeImageModelSelection(option.id)?.model ?? option.label ?? option.id;
      return {
        id: option.id,
        label: option.label ?? option.id,
        icon: getModelIcon({ id: modelId, displayName: modelId }) ?? undefined,
      };
    });
  }
  return (imageGenPickerGroup.value?.options ?? []).map((option) => ({
    id: option.id,
    label:
      option.label ??
      (option.labelKey
        ? tr(language.value, option.labelKey as ChatI18nKey, option.labelParams)
        : option.id),
    hint: option.hint,
  }));
});
const imageGenPickerSelectedId = computed(() => {
  if (imageGenPickerOpen.value === "model") {
    return selectedImageModelChoiceId(
      settingStore.imageModelProvider,
      settingStore.imageModel,
      imageGenModelChoices.value,
    );
  }
  return imageGenPickerGroup.value?.selectedId ?? "";
});
const imageGenPickerAriaLabel = computed(() => {
  if (imageGenPickerOpen.value === "model") {
    return tr(language.value, "imageGen.model");
  }
  return imageGenPickerGroup.value
    ? tr(language.value, imageGenPickerGroup.value.titleKey as ChatI18nKey)
    : tr(language.value, "selectOptionHint");
});
const imageGenPickerRowCount = computed(() => {
  if (showImageGenSettingsPanel.value) return 8;
  return showImageGenListPicker.value ? imageGenPickerOptions.value.length : 0;
});

const chipPickerOpen = computed(
  () =>
    showModelPicker.value ||
    showChatModePicker.value ||
    showApprovalPicker.value ||
    fullApprovalConfirmOpen.value ||
    thinkingPopupOpen.value ||
    showImageGenPicker.value,
);

useComposerPickerFocus({
  open: chipPickerOpen,
  editor: () => composerRef.value?.el,
  focusEditor: focusInput,
});

const modelPickerRowCount = computed(() => {
  if (!showModelPicker.value) {
    return 0;
  }
  if (modelPickerShowingGroups.value) {
    return Math.max(modelPickerGroups.value.length, 1) + 1;
  }
  // optional back header is not keyboard-navigable
  return Math.max(modelPickerActiveModels.value.length, 1) + 1;
});

const chatModePickerRowCount = computed(() =>
  showChatModePicker.value ? chatModePickerOptions.value.length : 0,
);

const approvalPickerRowCount = computed(() =>
  showApprovalPicker.value ? approvalPickerOptions.value.length : 0,
);

const thinkingTierPickerRowCount = computed(() => {
  if (showThinkingTierSlider.value) {
    return 2;
  }
  return showThinkingTierList.value ? thinkingTierPickerOptions.value.length : 0;
});

const showPathPermissionPicker = computed(() => Boolean(props.pathPermission));

const pathPermissionHeader = computed(() => tr(language.value, "permissionRequest"));

const pathPermissionQuestion = computed(() => {
  const operation = props.pathPermission?.operation ?? "write";
  const tool = props.pathPermission?.toolName ?? "tool";
  return tr(language.value, "permissionQuestion", {
    operation: tr(language.value, operation === "write" ? "write" : "read"),
    tool,
  });
});

const pathPermissionOptions = computed(() => [
  {
    slug: "yes",
    label: tr(language.value, "allowOnce"),
    description: tr(language.value, "allowOnceDesc"),
    decision: "allow_once" as const,
    icon: Check,
  },
  {
    slug: "no",
    label: tr(language.value, "deny"),
    description: tr(language.value, "denyDesc"),
    decision: "deny" as const,
    icon: Ban,
  },
]);

const showToolApprovalPicker = computed(() => Boolean(props.toolApproval));

const toolApprovalHeader = computed(() => tr(language.value, "toolApprovalTitle"));

const toolApprovalOptions = computed(() => [
  {
    slug: "once",
    label: tr(language.value, "allowOnce"),
    description: tr(language.value, "allowOnceDesc"),
    decision: "allow_once" as const,
    icon: Check,
  },
  {
    slug: "deny",
    label: tr(language.value, "deny"),
    description: tr(language.value, "denyDesc"),
    decision: "deny" as const,
    icon: Ban,
  },
]);

const pathPermissionPickerRowCount = computed(() =>
  showPathPermissionPicker.value ? 3 + pathPermissionOptions.value.length : 0,
);

const toolApprovalPickerRowCount = computed(() =>
  showToolApprovalPicker.value ? 1 + toolApprovalOptions.value.length : 0,
);

const interactivePickerOpen = computed(
  () =>
    showAskUserPicker.value ||
    showPathPermissionPicker.value ||
    showToolApprovalPicker.value ||
    showHistoryPicker.value ||
    showModelPicker.value ||
    showChatModePicker.value ||
    showApprovalPicker.value ||
    fullApprovalConfirmOpen.value ||
    thinkingPopupOpen.value ||
    showImageGenPicker.value ||
    workspacePickerOpen.value ||
    attachPanelOpen.value,
);

/** Ask / path / tool-approval requests —these need reserved vertical room. */
const interactionRequestOpen = computed(
  () => showAskUserPicker.value || showPathPermissionPicker.value || showToolApprovalPicker.value,
);
isInteractionRequestOpenImpl = () => interactionRequestOpen.value;

/** Only modal requests block drafting; footer menus never disable the editor. */
const inputLockedForTyping = computed(
  () =>
    showAskUserPicker.value ||
    showPathPermissionPicker.value ||
    showToolApprovalPicker.value ||
    showHistoryPicker.value ||
    fullApprovalConfirmOpen.value ||
    showImageGenListPicker.value ||
    workspacePickerOpen.value ||
    attachPanelOpen.value,
);

const hasInlineAttachmentTags = computed(
  () =>
    composerSegments.value.some((seg) => seg.kind === "selection") ||
    attachedFiles.value.length > 0,
);

const inputPlaceholder = computed(() => {
  // Images sit above the text field —keep the hint when only images are attached.
  if (composerSegments.value.length > 0 || hasInlineAttachmentTags.value) {
    return "";
  }
  if (props.sending && !interactivePickerOpen.value) {
    return canSend.value
      ? tr(language.value, "attachInjectHint")
      : tr(language.value, "aiResponding");
  }
  if (showHistoryPicker.value) {
    return tr(language.value, "openChatHint");
  }
  if (showModelPicker.value) {
    return tr(language.value, "selectModelHint");
  }
  if (
    showChatModePicker.value ||
    showApprovalPicker.value ||
    thinkingPopupOpen.value ||
    showImageGenListPicker.value
  ) {
    return tr(language.value, "selectOptionHint");
  }
  if (showPathPermissionPicker.value || showToolApprovalPicker.value) {
    return tr(language.value, "permissionHint");
  }
  if (showAskUserPicker.value) {
    if (askIsPlanSwitch.value) {
      return tr(language.value, "askPlanSwitchHint");
    }
    return tr(
      language.value,
      activeAskQuestion.value?.multiSelect ? "askMultiHint" : "askCustomHint",
    );
  }
  if (effectiveChatMode.value === "image") {
    return tr(language.value, "imageGenPlaceholder");
  }
  return replyTarget.value
    ? tr(language.value, "quoteReply")
    : props.placeholder || tr(language.value, "askAnything");
});

const canSend = computed(
  () =>
    serializeComposerSegments().trim().length > 0 ||
    attachedFiles.value.length > 0 ||
    attachedImages.value.length > 0,
);

const showPauseIcon = computed(() => props.sending && !canSend.value);

const sendButtonDisabled = computed(
  () => interactivePickerOpen.value || (!canSend.value && !showPauseIcon.value),
);

function removeTrailingAttachment(): boolean {
  if (attachedImages.value.length > 0) {
    attachedImages.value.pop();
    attachedEditSources.value.pop();
    return true;
  }
  if (attachedFiles.value.length > 0) {
    attachedFiles.value.pop();
    return true;
  }
  const last = composerSegments.value[composerSegments.value.length - 1];
  if (last) {
    composerSegments.value.pop();
    if (last.kind === "selection") {
      emit("removeSelection");
    }
    return true;
  }
  if (props.selectionLines) {
    emit("removeSelection");
    return true;
  }
  return false;
}

function layoutChromeSignature() {
  return [
    workspacePickerOpen.value,
    contextUsageOpen.value,
    showModelPicker.value,
    modelPickerShowingGroups.value,
    showChatModePicker.value,
    showApprovalPicker.value,
    fullApprovalConfirmOpen.value,
    thinkingPopupOpen.value,
    imageGenPickerOpen.value,
    interactionRequestOpen.value,
    askCustomInputOpen.value ? 1 : 0,
    activePickerRowCount(),
    showSuggestions.value ? 1 : 0,
    attachPanelOpen.value ? 1 : 0,
    attachedImages.value.length,
    attachedFiles.value.length,
  ].join(":");
}

function estimateActivePickerHeight(pickerRows: number): number {
  if (pickerRows <= 0) {
    return 0;
  }
  // Match component row metrics (padding + row). Prefer overestimate to avoid clipping.
  if (contextUsageOpen.value) return 80;
  if (attachPanelOpen.value) {
    // Tabs + preview chips (+ optional expand). Prefer overestimate so overlay grows.
    return 170;
  }
  if (showChatModePicker.value) {
    return 10 + chatModePickerOptions.value.length * 36;
  }
  if (showApprovalPicker.value) {
    return 10 + approvalPickerOptions.value.length * 36;
  }
  if (fullApprovalConfirmOpen.value) return 220;
  if (showThinkingTierSlider.value) {
    return 120;
  }
  if (showThinkingTierList.value) {
    return 10 + thinkingTierPickerOptions.value.length * 36;
  }
  if (showImageGenSettingsPanel.value) {
    return 292;
  }
  if (showImageGenListPicker.value) {
    return 10 + imageGenPickerOptions.value.length * 36;
  }
  if (showModelPicker.value) {
    if (modelPickerShowingGroups.value) {
      return 6 + Math.max(modelPickerGroups.value.length, 1) * 32 + 34;
    }
    const back = modelPickerHierarchical.value ? 32 : 0;
    const groupHeaders = 42 + modelPickerGroups.value.length * 28;
    return 6 + back + groupHeaders + Math.max(modelPickerActiveModels.value.length, 1) * 32 + 34;
  }
  if (showHistoryPicker.value) {
    return 10 + Math.max(historyItems.value.length, 1) * 32;
  }
  if (showAskUserPicker.value) {
    const options = activeAskOptions.value.length + (activeAskQuestion.value?.multiSelect ? 1 : 0);
    return 14 + 28 + 48 + options * 44;
  }
  if (showPathPermissionPicker.value) {
    // Header + path chip + option cards (with descriptions) + card padding.
    return 24 + 40 + 52 + pathPermissionOptions.value.length * 52;
  }
  if (showToolApprovalPicker.value) {
    return 24 + 40 + toolApprovalOptions.value.length * 52;
  }
  if (workspacePickerOpen.value) {
    return 10 + pickerRows * 32;
  }
  if (showSuggestions.value) {
    return 9 + suggestionCount.value * 30;
  }
  return 9 + pickerRows * 32;
}

function activePickerRowCount(): number {
  if (contextUsageOpen.value) return 1;
  if (workspacePickerOpen.value) return workspacePickerRowCount.value;
  // Attach is not a fixed row list, but it must reserve height so Overlay /
  // layout measure runs (otherwise the panel opens clipped / looks "stuck").
  if (attachPanelOpen.value) return 5;
  if (showAskUserPicker.value) return askPickerRowCount.value;
  if (showPathPermissionPicker.value) return pathPermissionPickerRowCount.value;
  if (showToolApprovalPicker.value) return toolApprovalPickerRowCount.value;
  if (showHistoryPicker.value) return historyPickerRowCount.value;
  if (showModelPicker.value) return modelPickerRowCount.value;
  if (showChatModePicker.value) return chatModePickerRowCount.value;
  if (showApprovalPicker.value) return approvalPickerRowCount.value;
  if (fullApprovalConfirmOpen.value) return 1;
  if (thinkingPopupOpen.value) return thinkingTierPickerRowCount.value;
  if (showImageGenPicker.value) return imageGenPickerRowCount.value;
  if (showSuggestions.value) return suggestionCount.value;
  return 0;
}

const {
  chipPickerStyle,
  positionChipPicker,
  emitLayoutChange,
  updateInteractionPickerMaxHeight,
  resetLayoutTracking,
} = useComposerLayout({
  appearance: computed(() => props.appearance),
  shellRef: chatInputShellRef,
  floatingPickerTarget: computed(() => pickerTeleportTarget.value ?? null),
  pickerInFlow: inlineCompletionOpen,
  pickerDirection: computed(() => props.pickerDirection ?? "up"),
  interactionRequestOpen,
  layoutChromeSignature,
  activePickerRowCount,
  estimatePickerHeight: estimateActivePickerHeight,
  buildLayoutPayload: ({ pickerRows, pickerHeight, chromeHeight, layoutReason }) => ({
    showSuggestions: showSuggestions.value,
    suggestionCount: suggestionCount.value,
    showModelMenu: false,
    modelMenuHeight: 0,
    askUserRowCount: showAskUserPicker.value ? askPickerRowCount.value : 0,
    pickerRowCount: pickerRows,
    pickerHeight,
    hasImages: attachedImages.value.length > 0,
    hasFiles: attachedFiles.value.length > 0,
    inputBarHeight: chromeHeight > 0 ? chromeHeight : undefined,
    layoutReason,
  }),
  onLayoutChange: (payload) => emit("layoutChange", payload),
});
emitLayoutChangeImpl = emitLayoutChange;

function currentModelGroupIndex() {
  const groups = modelPickerGroups.value;
  const idx = groups.findIndex((group) =>
    group.models.some((model) =>
      isModelEntrySelected(model, chatModel.value, chatModelProvider.value),
    ),
  );
  return idx >= 0 ? idx : 0;
}

function currentModelIndexInList(models: ChatModelInfo[]) {
  const idx = models.findIndex((model) =>
    isModelEntrySelected(model, chatModel.value, chatModelProvider.value),
  );
  return idx >= 0 ? idx : 0;
}

function enterModelGroup(provider: string) {
  modelPickerProvider.value = provider;
  const models = modelPickerGroups.value.find((group) => group.provider === provider)?.models ?? [];
  selectedIndex.value = currentModelIndexInList(models);
  emitLayoutChange();
}

function leaveModelGroup() {
  if (!modelPickerHierarchical.value) {
    closeModelPicker();
    return;
  }
  modelPickerProvider.value = null;
  selectedIndex.value = currentModelGroupIndex();
  emitLayoutChange();
}

async function openModelPicker() {
  beginModelFilterSession();
  prepareChipPicker();
  modelPickerProvider.value = null;
  selectedIndex.value = modelPickerHierarchical.value
    ? currentModelGroupIndex()
    : currentModelIndexInList(modelPickerActiveModels.value);
  modelPickerOpen.value = true;
  await positionChipPicker(modelButtonRef.value, 340);
  await syncPopupState(true);
  emitLayoutChange();
  if (chatModelStore.models.length === 0) {
    void chatModelStore.fetch().then(() => {
      if (modelPickerOpen.value) {
        emitLayoutChange();
      }
    });
  } else {
    chatModelStore.queueBackgroundRefresh();
  }
}

async function openApprovalPicker() {
  prepareChipPicker();
  const idx = approvalPickerOptions.value.findIndex(
    (option) => option.id === sessionToolApprovalMode.value,
  );
  selectedIndex.value = idx >= 0 ? idx : 0;
  approvalPickerOpen.value = true;
  await positionChipPicker(
    effectiveChatMode.value === "ask" ? chatModeButtonRef.value : approvalButtonRef.value,
    160,
  );
  await syncPopupState(true);
  emitLayoutChange();
}

async function openChatModePicker() {
  prepareChipPicker();
  const idx = chatModePickerOptions.value.findIndex(
    (option) => option.id === effectiveChatMode.value,
  );
  selectedIndex.value = idx >= 0 ? idx : 0;
  chatModePickerOpen.value = true;
  await positionChipPicker(chatModeButtonRef.value, 132);
  await syncPopupState(true);
  emitLayoutChange();
}

async function onContextUsageOpenChange(open: boolean, trigger: HTMLElement | null) {
  if (!props.floatingPickerTarget) return;
  if (open) {
    prepareChipPicker();
    contextUsageOpen.value = true;
    await positionChipPicker(trigger, 300);
  } else {
    contextUsageOpen.value = false;
  }
  await syncPopupState(open);
  emitLayoutChange();
}

async function openThinkingTierPicker(mode: "slider" | "list" = "slider") {
  if (!showThinkingTierPicker.value) {
    return;
  }
  prepareChipPicker();
  const idx = thinkingTierPickerOptions.value.findIndex(
    (option) => option.id === thinkingTierSelectedId.value,
  );
  selectedIndex.value = idx >= 0 ? idx : 0;
  thinkingPickerMode.value = mode;
  thinkingTierPickerOpen.value = true;
  await positionChipPicker(
    thinkingTierButtonRef.value ?? modelButtonRef.value,
    mode === "slider" ? 280 : 200,
  );
  await syncPopupState(true);
  emitLayoutChange();
}

function toggleModelMenu() {
  if (modelPickerOpen.value) {
    closeModelPicker();
    return;
  }
  if (needsProviderSetup.value) {
    emit("configureProvider");
    return;
  }
  void openModelPicker();
}

function toggleApprovalMenu() {
  if (effectiveChatMode.value === "ask") {
    return;
  }
  if (approvalPickerOpen.value) {
    closeApprovalPicker();
    return;
  }
  void openApprovalPicker();
}

function toggleChatModeMenu() {
  if (chatModePickerOpen.value) {
    closeChatModePicker();
    return;
  }
  void openChatModePicker();
}

async function toggleImageGenPicker(id: ImageGenFieldId, button: HTMLElement) {
  imageGenModelError.value = "";
  if (imageGenPickerOpen.value === id) {
    closeImageGenPicker();
    return;
  }
  const stayingOnSettings =
    isImageGenSettingsField(id) && isImageGenSettingsField(imageGenPickerOpen.value);
  if (!stayingOnSettings) {
    prepareChipPicker();
  }
  imageGenPickerOpen.value = id;
  if (isImageGenListField(id)) {
    const selectedId = imageGenPickerSelectedId.value;
    const idx = imageGenPickerOptions.value.findIndex((option) => option.id === selectedId);
    selectedIndex.value = idx >= 0 ? idx : 0;
  }
  await positionChipPicker(button, imageGenPickerWidth(id));
  await syncPopupState(true);
  emitLayoutChange();
  if (isImageGenListField(id)) {
    void focusInput();
  }
}

async function selectImageGenOption(id: string) {
  const field = imageGenPickerOpen.value;
  if (!field) return;
  if (field === "model") {
    const selected = decodeImageModelSelection(id);
    if (selected) {
      if (imageGenModelSaving.value) return;
      imageGenModelSaving.value = true;
      imageGenModelError.value = "";
      try {
        await settingStore.update({
          imageModel: selected.model,
          imageModelProvider: selected.provider,
        });
        closeImageGenPicker();
      } catch (error) {
        imageGenModelError.value = error instanceof Error ? error.message : String(error);
      } finally {
        imageGenModelSaving.value = false;
      }
    }
    return;
  }
  setImageGenOptions(applyImageGenField(imageGenOptions.value, field, id));
}

function flashModelChipConfirm() {
  modelChipConfirm.value = true;
  if (modelChipConfirmTimer) {
    clearTimeout(modelChipConfirmTimer);
  }
  modelChipConfirmTimer = setTimeout(() => {
    modelChipConfirm.value = false;
    modelChipConfirmTimer = null;
  }, 120);
}

function selectModel(entry: ChatModelInfo) {
  closeModelPicker();
  const nextId = entry.id;
  const nextProvider = entry.provider;
  if (nextId === chatModel.value && nextProvider === chatModelProvider.value) {
    return;
  }
  chatModel.value = nextId;
  chatModelProvider.value = nextProvider;
  flashModelChipConfirm();
  updateCompose({ chatModel: nextId, chatModelProvider: nextProvider });
  emit("modelChange", nextId);
  if (
    resolveReasoningControl({
      modelId: nextId,
      providerId: nextProvider,
      entry,
      customProviders: settingStore.customProviders,
    }).kind === "none"
  ) {
    closeThinkingTierPicker();
  }
}

function applyFallbackModelIfNeeded() {
  if (chatModelStore.models.length === 0) return;
  // Cached/discovered lists can be incomplete during startup. A configured
  // sessionless model is a user preference, not a value to repair from that list.
  if (!props.sessionId && chatModel.value.trim()) return;
  if (
    chatModel.value.trim() &&
    isKnownModelSelection(chatModelStore.models, chatModel.value, chatModelProvider.value)
  ) {
    return;
  }
  const fallback = chatModelStore.models[0]!;
  selectModel(fallback);
  if (!settingStore.chatModel.trim()) {
    void settingStore.update({
      chatModel: fallback.id,
      chatModelProvider: fallback.provider,
    });
  }
}

async function refreshModelList() {
  await chatModelStore.reload();
  if (modelPickerOpen.value) {
    emitLayoutChange();
  }
}

async function selectApprovalMode(mode: string) {
  const next = mode as ToolApprovalMode;
  if (next === sessionToolApprovalMode.value) {
    closeApprovalPicker();
    return;
  }
  if (next === "alwaysAllow") {
    if (props.appearance === "overlay") {
      closeApprovalPicker(true);
      fullApprovalConfirmOpen.value = true;
      await positionChipPicker(approvalButtonRef.value ?? chatModeButtonRef.value, 360);
      await syncPopupState(true);
      emitLayoutChange();
      return;
    }
    closeApprovalPicker();
    const confirmed = await approvalConfirmDialogRef.value?.ask(
      fullApprovalConfirmOptions(language.value),
    );
    if (!confirmed) {
      return;
    }
  } else {
    closeApprovalPicker();
  }
  updateCompose({ toolApprovalMode: next });
}

function settleFullApproval(confirmed: boolean) {
  fullApprovalConfirmOpen.value = false;
  if (confirmed) updateCompose({ toolApprovalMode: "alwaysAllow" });
  void syncPopupState(false);
  emitLayoutChange();
  void focusInput();
}

useEventListener(document, "pointerdown", (event) => {
  if (!fullApprovalConfirmOpen.value || event.button !== 0) return;
  const target = event.target;
  if (target instanceof Element && target.closest(".full-approval-bubble")) return;
  settleFullApproval(false);
});

useEventListener(
  window,
  "keydown",
  (event) => {
    if (!fullApprovalConfirmOpen.value) return;
    if (event.isComposing || event.keyCode === 229) return;
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      settleFullApproval(false);
    } else if (event.key === "Enter") {
      event.preventDefault();
      event.stopPropagation();
      settleFullApproval(true);
    }
  },
  { capture: true },
);

function selectChatMode(mode: string) {
  closeChatModePicker();
  const next = mode as ChatMode;
  if (next === effectiveChatMode.value) {
    return;
  }
  if (next === "ask" || next === "image") {
    closeApprovalPicker();
  }
  updateCompose({ chatMode: next });
  if (!props.sessionId) {
    return;
  }
  // Entering Plan turns the writer gate on. Leaving Plan (Agent / Ask / Image)
  // must clear the gate immediately — otherwise the UI shows Agent while
  // writers still hit plan-mode "not allowed" / permission denials.
  if (next === "plan") {
    chatStore.setSessionRejectedPlanFingerprint(props.sessionId, null);
    void setPlanMode(props.sessionId, true, "manual")
      .then(() => {
        chatStore.setSessionPlanMode(props.sessionId!, true);
        chatStore.setSessionPlanTrigger(props.sessionId!, "manual");
      })
      .catch((error) => log.warn("sync plan mode on mode switch failed", error));
  } else {
    void setPlanMode(props.sessionId, false)
      .then(() => {
        chatStore.setSessionPlanMode(props.sessionId!, false);
      })
      .catch((error) => log.warn("clear plan mode on mode switch failed", error));
  }
}

function stepThinkingTier(delta: number) {
  const options = thinkingTierPickerOptions.value;
  if (options.length === 0) {
    return;
  }
  const idx = options.findIndex((option) => option.id === thinkingTierSelectedId.value);
  const next = Math.max(0, Math.min(options.length - 1, (idx >= 0 ? idx : 0) + delta));
  const option = options[next];
  if (option) {
    applyThinkingTier(option.id);
  }
}

function applyThinkingTier(variantId: string) {
  if (reasoningControl.value.kind === "effort") {
    if (!isReasoningEffort(variantId) || variantId === settingStore.reasoningEffort) {
      return;
    }
    void settingStore.update({ reasoningEffort: variantId }).catch((error) => {
      log.warn("update reasoning effort failed", error);
    });
    return;
  }
  if (variantId === chatModel.value) {
    return;
  }
  chatModel.value = variantId;
  updateCompose({
    chatModel: variantId,
    chatModelProvider: chatModelProvider.value,
  });
  emit("modelChange", variantId);
}

function selectThinkingTier(variantId: string) {
  closeThinkingTierPicker();
  applyThinkingTier(variantId);
  // Selection is a terminal menu action. Restore the editor in the same tick
  // instead of relying only on the generic picker watcher, which can race the
  // teleported panel unmount and leave the overlay temporarily unfocused.
  void focusInput();
}

onMounted(async () => {
  log.debug("slash command registration", {
    commands: slashCommands.map((item) => item.command),
    available: props.enableCommands,
  });
  if (props.sessionId) {
    void syncPlanModeFromBackend(props.sessionId);
  }
  void ensureHashCatalog();
  await chatModelStore.fetch();
  applyFallbackModelIfNeeded();
  void refreshContextUsage();
  await loadWorkspaceState();
  unlistenWorkspaces = await listen("workspaces-changed", () => {
    void loadWorkspaceState();
  });
  unlistenChatFinished = await listen("chat-finished", () => {
    void refreshContextUsage();
  });
  unlistenChatStarted = await listen("chat-started", () => {
    void refreshContextUsage();
  });
  try {
    unlistenFocus = await getCurrentWebviewWindow().onFocusChanged(({ payload: focused }) => {
      if (focused) {
        // Workspace files may change while the window is blurred (IDE save/new).
        workspaceFilesFetchedAt = 0;
        if (attachPanelOpen.value && attachPanelTab.value === "files") {
          void ensureWorkspaceFiles(true);
        }
        if (props.appearance === "overlay") {
          void focusInput();
        } else {
          restorePickerFocus();
        }
      }
    });
  } catch (error) {
    console.error("onFocusChanged failed:", error);
  }
});

watch(
  () => props.sessionId,
  (sessionId) => {
    if (sessionId) {
      chatStore.ensureCompose(sessionId);
      void syncPlanModeFromBackend(sessionId);
    }
  },
  { immediate: true },
);

watch(
  () => chatModelStore.models.map((model) => `${model.provider}:${model.id}`).join("|"),
  () => {
    applyFallbackModelIfNeeded();
  },
);

onUnmounted(() => {
  persistDraft();
  disposeComposerResize();
  composerShellResizeObserver?.disconnect();
  composerShellResizeObserver = null;
  unlistenWorkspaces?.();
  unlistenChatFinished?.();
  unlistenChatStarted?.();
  unlistenFocus?.();
  void syncPopupState(false);
});

useEventListener(window, "resize", () => {
  updateInteractionPickerMaxHeight();
});
useEventListener(document, "pointerdown", handleDocumentPointerDown);

watch(
  interactionRequestOpen,
  (open) => {
    if (open) {
      void nextTick(() => {
        updateInteractionPickerMaxHeight();
        const list = chatInputShellRef.value?.querySelector<HTMLElement>(".command-list");
        if (list) list.scrollTop = 0;
      });
    } else {
      chatInputShellRef.value?.style.removeProperty("--interaction-picker-max-height");
    }
  },
  { immediate: true },
);

const activeCommand = computed(() => {
  if (interactivePickerOpen.value || !props.enableCommands) return null;
  const beforeCaret = message.value.slice(0, composerCaret.value);
  const match = /(^|\s)(\/[\w-]*)$/.exec(beforeCaret);
  if (!match) return null;
  const start = beforeCaret.length - match[2].length;
  if (message.value[composerCaret.value] && !/\s/.test(message.value[composerCaret.value]))
    return null;
  return { start, end: composerCaret.value, query: match[2] };
});
const isCommandMode = computed(() => activeCommand.value !== null);
const dismissedCommand = ref<string | null>(null);

watch(
  () => [props.enableCommands, props.contextReady] as const,
  ([enabled, ready]) => {
    log.debug("slash command availability", {
      enabled,
      contextReady: ready,
      available: enabled,
    });
  },
  { immediate: true },
);

const filteredCommands = computed(() => {
  if (!isCommandMode.value) {
    return [];
  }

  const query = activeCommand.value!.query.toLowerCase();
  return slashCommands
    .filter(
      (item) =>
        item.command.toLowerCase().startsWith(query) &&
        (item.command !== "/work" || props.showWorkspaceButton) &&
        (item.command !== "/popup" ||
          (props.appearance === "workbench" && Boolean(props.sessionId))) &&
        (item.command !== "/workbench" ||
          (props.appearance === "overlay" && Boolean(props.sessionId))) &&
        (item.command !== "/thinking" || showThinkingTierPicker.value),
    )
    .map((item) => ({
      ...item,
      description: tr(language.value, item.descriptionKey),
    }));
});

const showCommandSuggestions = computed(
  () =>
    isCommandMode.value &&
    filteredCommands.value.length > 0 &&
    dismissedCommand.value !== `${activeCommand.value?.start}:${activeCommand.value?.query}`,
);

const workspaceFiles = ref<string[]>([]);
const workspaceFilesLoading = ref(false);
const workspaceFilesRoot = ref("");
/** Soft TTL so typing `@ab` does not rescan every keystroke, but opens refresh. */
const WORKSPACE_FILES_TTL_MS = 4_000;
let workspaceFilesFetchedAt = 0;
let workspaceFilesRequestId = 0;

const activeFileMention = computed(() => {
  if (!currentWorkspace.value || interactivePickerOpen.value) {
    return null;
  }
  return activeFilePathMention(message.value, composerCaret.value);
});
const fileSuggestions = computed(() => {
  const mention = activeFileMention.value;
  if (!mention) return [];
  const query = mention.query.toLowerCase();
  const pool = workspaceFiles.value;
  const filtered = query ? pool.filter((path) => path.toLowerCase().includes(query)) : pool;
  return filtered
    .filter((path): path is string => typeof path === "string" && path.length > 0)
    .sort((left, right) => {
      const leftName = left.split("/").pop()?.toLowerCase() ?? left.toLowerCase();
      const rightName = right.split("/").pop()?.toLowerCase() ?? right.toLowerCase();
      const leftRank = query && leftName.startsWith(query) ? 0 : 1;
      const rightRank = query && rightName.startsWith(query) ? 0 : 1;
      return leftRank - rightRank || left.length - right.length || left.localeCompare(right);
    })
    .slice(0, 12);
});
const showFileSuggestions = computed(() => {
  const mention = activeFileMention.value;
  if (!mention) return false;
  return !isMentionSuggestSuppressed("@", mention.start);
});

const hashCatalog = ref<HashMentionItem[]>([]);
const hashCatalogLoading = ref(false);
const hashCatalogReady = ref(false);
const composerSkillMeta = computed(() =>
  hashCatalog.value
    .filter((item) => item.kind === "skill")
    .map((item) => ({
      name: item.id,
      title: item.title,
      qualifiedName: item.vendor,
      iconUrl: item.iconUrl,
    })),
);

const activeHashQuery = computed(() => {
  if (
    interactivePickerOpen.value ||
    showFileSuggestions.value ||
    isCommandMode.value ||
    attachPanelOpen.value
  ) {
    return null;
  }
  return activeHashMention(message.value, composerCaret.value);
});

const hashSuggestions = computed(() => {
  const mention = activeHashQuery.value;
  if (!mention) return [];
  return filterHashMentionItems(hashCatalog.value, mention.query);
});

const showHashSuggestions = computed(() => {
  const mention = activeHashQuery.value;
  if (!mention) return false;
  return !isMentionSuggestSuppressed("#", mention.start);
});

const attachSkillItems = computed(() =>
  sortByResourceUsage(
    hashCatalog.value.filter((item) => item.kind === "skill"),
    "skill",
    (item) => item.id,
  ),
);

const attachMcpItems = computed(() =>
  sortByResourceUsage(
    hashCatalog.value.filter((item) => item.kind === "mcp"),
    "mcp",
    (item) => item.id,
  ),
);

function pluginHashItems(): HashMentionItem[] {
  return pluginsStore.plugins.filter(isHashableAgentPlugin).map((plugin) => ({
    kind: "plugin" as const,
    id: plugin.id,
    title: plugin.name || plugin.id,
    description: plugin.description || undefined,
    iconUrl: plugin.icon ? pluginIconUrl(plugin.id, plugin.icon) : null,
  }));
}

const showSuggestions = computed(
  () => showFileSuggestions.value || showHashSuggestions.value || showCommandSuggestions.value,
);
const suggestionCount = computed(() => {
  if (showFileSuggestions.value) return Math.max(fileSuggestions.value.length, 1);
  if (showHashSuggestions.value) return Math.max(hashSuggestions.value.length, 1);
  return filteredCommands.value.length;
});

async function ensureHashCatalog(force = false) {
  if (!force && (hashCatalogReady.value || hashCatalogLoading.value)) return;
  hashCatalogLoading.value = true;
  try {
    // The overlay is a separate WebView and does not run the workbench plugin
    // bootstrap. Populate its store before building # suggestions.
    if (!pluginsStore.pluginsLoaded) {
      await pluginsStore.refresh();
    }
    const skills = await listSkills().catch((error) => {
      console.error("list_skills failed while loading hash mentions:", error);
      return [];
    });
    const enabledBuiltins = new Set(settingStore.enabledBuiltinSkills ?? []);
    const skillItems: HashMentionItem[] = skills
      .filter((skill) => skill.source !== "builtin" || enabledBuiltins.has(skill.name))
      .map((skill) => ({
        kind: "skill" as const,
        id: skill.name,
        title: skill.title || skill.name,
        description: skill.description || undefined,
        iconUrl: skill.iconUrl ?? null,
        vendor:
          skill.qualifiedName?.trim() ||
          (skill.namespace && skill.slug ? `${skill.namespace}/${skill.slug}` : undefined) ||
          undefined,
      }));
    const mcpItems: HashMentionItem[] = (settingStore.mcpServers ?? [])
      .filter((server) => server.enabled !== false)
      .map((server) => ({
        kind: "mcp" as const,
        id: server.id,
        title: server.title || server.id,
        description: server.description || server.command || undefined,
        iconUrl: server.iconUrl ?? null,
        vendor: server.qualifiedName?.trim() || undefined,
      }));
    const pluginItems: HashMentionItem[] = pluginHashItems();
    hashCatalog.value = [...skillItems, ...pluginItems, ...mcpItems];
    hashCatalogReady.value = true;
    void warmInstallIcons(
      hashCatalog.value.flatMap((item) =>
        item.kind === "skill" || item.kind === "mcp"
          ? [{ kind: item.kind, cacheKey: item.id, url: item.iconUrl }]
          : [],
      ),
    ).then(() => {
      hashCatalog.value = hashCatalog.value.map((item) => {
        if (item.kind === "plugin") return item;
        const local = peekInstallIcon(item.kind, item.id);
        return local ? { ...item, iconUrl: local } : item;
      });
    });
  } catch (error) {
    console.error("load hash mention catalog failed:", error);
    // Skills or plugin discovery can fail independently of configured MCPs.
    // Keep the locally configured resources visible in that case.
    hashCatalog.value = [
      ...pluginHashItems(),
      ...(settingStore.mcpServers ?? [])
        .filter((server) => server.enabled !== false)
        .map((server) => ({
          kind: "mcp" as const,
          id: server.id,
          title: server.title || server.id,
          description: server.description || server.command || undefined,
          iconUrl: server.iconUrl ?? null,
          vendor: server.qualifiedName?.trim() || undefined,
        })),
    ];
    hashCatalogReady.value = true;
  } finally {
    hashCatalogLoading.value = false;
  }
}

watch(
  () =>
    pluginsStore.plugins
      .map(
        (plugin) =>
          `${plugin.id}:${plugin.enabled}:${plugin.role}:${plugin.contributes.agent?.tools ? 1 : 0}:${plugin.icon ?? ""}`,
      )
      .join("|"),
  () => {
    if (!hashCatalogReady.value) return;
    hashCatalog.value = [
      ...hashCatalog.value.filter((item) => item.kind !== "plugin"),
      ...pluginHashItems(),
    ];
  },
);

function insertPlainToken(token: string) {
  const sel = composerRef.value?.getSelection() ?? {
    start: message.value.length,
    end: message.value.length,
  };
  const before = message.value.slice(0, sel.start);
  const after = message.value.slice(sel.end);
  const needsSpaceBefore = before.length > 0 && !/\s$/.test(before);
  // Always leave a trailing space so the caret exits the @/# token and suggestions close.
  const needsSpaceAfter = after.length === 0 || !/^\s/.test(after);
  const inserted = `${needsSpaceBefore ? " " : ""}${token}${needsSpaceAfter ? " " : ""}`;
  const next = `${before}${inserted}${after}`;
  const caret = before.length + inserted.length;
  clearMentionSuppression();
  composerRef.value?.setText(next, caret);
  void nextTick(() => {
    composerRef.value?.focus({ preventScroll: true });
    resizeComposerInput();
    syncComposerCaret();
    emitLayoutChange();
  });
}

function selectHashMention(item: HashMentionItem) {
  const mention = activeHashQuery.value;
  if (!mention) return;
  selectedIndex.value = 0;
  const token = formatResourceMention(item.kind, item.id);
  const before = message.value.slice(0, mention.start);
  const after = message.value.slice(mention.end);
  const needsSpaceBefore = before.length > 0 && !/\s$/.test(before);
  const needsSpaceAfter = after.length === 0 || !/^\s/.test(after);
  const inserted = `${needsSpaceBefore ? " " : ""}${token}${needsSpaceAfter ? " " : ""}`;
  const next = `${before}${inserted}${after}`;
  const caret = before.length + inserted.length;
  clearMentionSuppression();
  composerRef.value?.setText(next, caret);
  void nextTick(() => {
    resizeComposerInput();
    syncComposerCaret();
    emitLayoutChange();
  });
}

async function ensureWorkspaceFiles(force = false) {
  const root = currentWorkspace.value?.root ?? "";
  if (!root) {
    workspaceFiles.value = [];
    workspaceFilesRoot.value = "";
    workspaceFilesFetchedAt = 0;
    return;
  }

  const now = Date.now();
  const sameRoot = workspaceFilesRoot.value === root;
  const fresh =
    sameRoot &&
    workspaceFilesFetchedAt > 0 &&
    now - workspaceFilesFetchedAt < WORKSPACE_FILES_TTL_MS;
  // Same workspace was previously treated as a permanent cache — new/renamed
  // files never appeared in @ suggestions or the attach file tree.
  if (!force && fresh) return;
  if (!force && workspaceFilesLoading.value && sameRoot) return;

  const requestId = ++workspaceFilesRequestId;
  workspaceFilesLoading.value = true;
  try {
    const files = await listWorkspaceFiles();
    if (requestId !== workspaceFilesRequestId) return;
    workspaceFiles.value = files;
    workspaceFilesRoot.value = root;
    workspaceFilesFetchedAt = Date.now();
  } catch (error) {
    if (requestId !== workspaceFilesRequestId) return;
    console.error("list_workspace_files failed:", error);
    workspaceFiles.value = [];
    workspaceFilesRoot.value = root;
    workspaceFilesFetchedAt = 0;
  } finally {
    if (requestId === workspaceFilesRequestId) {
      workspaceFilesLoading.value = false;
    }
  }
}

function selectWorkspaceFile(path: string) {
  const mention = activeFileMention.value;
  if (!mention) return;
  selectedIndex.value = 0;
  const token = formatMentionPath(toWorkspaceRelativePath(path));
  const before = message.value.slice(0, mention.start);
  const after = message.value.slice(mention.end);
  const needsSpaceBefore = before.length > 0 && !/\s$/.test(before);
  const needsSpaceAfter = after.length === 0 || !/^\s/.test(after);
  const inserted = `${needsSpaceBefore ? " " : ""}${token}${needsSpaceAfter ? " " : ""}`;
  const next = `${before}${inserted}${after}`;
  const caret = before.length + inserted.length;
  clearMentionSuppression();
  composerRef.value?.setText(next, caret);
  void nextTick(() => {
    resizeComposerInput();
    syncComposerCaret();
    emitLayoutChange();
  });
}

function toWorkspaceRelativePath(path: string): string {
  const normalized = normalizeMentionPath(path);
  const root = currentWorkspace.value?.root;
  if (!root) return normalized;
  const normRoot = normalizeMentionPath(root).toLowerCase();
  const lower = normalized.toLowerCase();
  if (lower === normRoot) return "";
  if (lower.startsWith(`${normRoot}/`)) {
    return normalized.slice(normRoot.length + 1);
  }
  return normalized;
}

function fileIconForPath(path: string) {
  return codeLanguageForPath(normalizeMentionPath(path)).icon;
}

async function focusInput() {
  await nextTick();
  composerRef.value?.focus({ preventScroll: true });
}

onAfterUndoImpl = () => {
  resizeComposerInput();
  void focusInput();
  syncComposerCaret();
  emitLayoutChange();
};

/** Click empty padding around the textarea — focus and place caret at end. */
function onInputBarMouseDown(event: MouseEvent) {
  const target = event.target;
  if (!(target instanceof Element)) return;
  if (
    target.closest(
      "button, a, textarea, input, label, [contenteditable='true'], .composer-editable, .input-footer, .input-images, .input-files, .command-list, .attach-resource-panel, .model-picker-list, .option-picker-list, .selection-tag",
    )
  ) {
    return;
  }
  event.preventDefault();
  void nextTick(() => {
    composerRef.value?.focus({ preventScroll: true });
    composerRef.value?.setSelection(message.value.length);
    syncComposerCaret();
  });
}

async function executeCommand(command: string) {
  if (!props.enableCommands) {
    log.debug("slash command blocked", { command, contextReady: props.contextReady });
    return;
  }
  const token = activeCommand.value;
  if (token) {
    message.value = message.value.slice(0, token.start) + message.value.slice(token.end);
    composerCaret.value = token.start;
  } else if (message.value.trim() === command) {
    message.value = "";
    composerCaret.value = 0;
  }
  persistDraft();
  selectedIndex.value = 0;
  emitLayoutChange();
  const action = await executeSlashCommand(command);
  if (
    props.quickEntry &&
    action &&
    ["openModel", "openThinking", "openMode", "openSecurity", "openWorkspace"].includes(action)
  ) {
    optionsOpen.value = true;
    await nextTick();
  }
  if (action === "newConversation") {
    emit("newConversation");
    return;
  }
  if (action === "openHistory") {
    emit("openHistory");
    return;
  }
  if (action === "openModel") {
    void openModelPicker();
    return;
  }
  if (action === "openThinking") {
    void openThinkingTierPicker("list");
    return;
  }
  if (action === "openMode") {
    void openChatModePicker();
    return;
  }
  if (action === "openSecurity") {
    void openApprovalPicker();
    return;
  }
  if (action === "openPopup" && props.appearance === "workbench" && props.sessionId) {
    await openSessionInOverlay(props.sessionId);
    return;
  }
  if (action === "openWorkbench" && props.appearance === "overlay" && props.sessionId) {
    await openSessionInWorkbench(props.sessionId, getCurrentWebviewWindow().label);
    return;
  }
  if (action === "openWorkspace") {
    if (props.appearance === "workbench") {
      return;
    }
    await openWorkspaceQuickPicker();
    return;
  }
  if (action === "clearInput") {
    reset();
    return;
  }
  if (action === "close") {
    emit("close");
  }
}

// Global workspace selection is available only before a conversation starts.
const workspaces = ref<Workspace[]>([]);
const currentWorkspace = ref<Workspace | null>(null);
const attachPickingFiles = ref(false);
const attachPanelTab = ref<"skills" | "mcp" | "files">("skills");
const attachVisibleCount = ref(0);
const workspaceSaving = ref(false);
const workspaceError = ref("");
/** Overlay-only: user explicitly picked a workspace for this summon session. */
const overlayWorkspaceOverride = ref<Workspace | null>(null);
let unlistenWorkspaces: UnlistenFn | null = null;
let unlistenChatFinished: UnlistenFn | null = null;
let unlistenChatStarted: UnlistenFn | null = null;
let unlistenFocus: UnlistenFn | null = null;

const workspaceTooltip = computed(() =>
  currentWorkspace.value
    ? `${currentWorkspace.value.name}\n${currentWorkspace.value.root}`
    : "Create a workspace before starting a conversation",
);

const workspacePickerRowCount = computed(() => {
  if (!workspacePickerOpen.value) return 0;
  return 2 + Math.max(workspaces.value.length, 1);
});

function normalizeWorkspaceRoot(root: string) {
  return root.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
}

function overlayContextWorkspaceRoot() {
  const ideRoot = props.capturedContext?.ideContext?.workspace;
  if (typeof ideRoot === "string" && ideRoot.trim()) return ideRoot.trim();
  const resolvedRoot = props.capturedContext?.workspace?.root;
  if (typeof resolvedRoot === "string" && resolvedRoot.trim()) return resolvedRoot.trim();
  return "";
}

function matchKnownWorkspace(root: string) {
  const normalized = normalizeWorkspaceRoot(root);
  return (
    workspaces.value.find((workspace) => normalizeWorkspaceRoot(workspace.root) === normalized) ??
    workspaces.value.find((workspace) => normalizeWorkspaceRoot(workspace.id) === normalized) ??
    null
  );
}

function resetWorkspaceFilesCache() {
  workspaceFiles.value = [];
  workspaceFilesRoot.value = "";
  workspaceFilesFetchedAt = 0;
}

const {
  resolveSendWorkspaceOptions,
  reset: resetComposer,
  setMessage,
  deliverMessage,
} = useComposerSubmit({
  message,
  composerRef,
  composerUndo,
  captureComposerSnapshot,
  clearComposerSegments,
  serializeComposerSegments,
  persistDraft,
  clearAttachedFiles,
  clearAttachedImages,
  clearMentionSuppression,
  attachedFilesMessagePrefix,
  formatAttachedImagesForMessage,
  selectedIndex,
  overlayWorkspaceOverride,
  currentWorkspace,
  appearance: () => props.appearance,
  capturedContext: () => props.capturedContext,
  overlayContextWorkspaceRoot,
  matchKnownWorkspace,
  emitSubmit: (text) => {
    emit("submit", replyTarget.value ? attachMessageReply(text, replyTarget.value) : text);
    replyTarget.value = null;
  },
  emitLayoutChange: () => emitLayoutChange(),
  resetLayoutTracking,
  resizeWorkbenchInput,
  resizeComposerInput,
  focusInput,
  closeModelPicker,
  closeApprovalMenu,
  closeChatModeMenu,
  closeThinkingTierMenu,
  closeImageGenPicker,
  workspacePickerOpen,
  workspaceQuickSelectOnly,
  attachPanelOpen,
  resetWorkspaceFilesCache,
});

function syncOverlayWorkspaceFromContext() {
  if (props.workspaceLocked) {
    currentWorkspace.value = workspaces.value.find((w) => w.id === props.boundWorkspaceId) ?? null;
    return;
  }
  if (props.appearance !== "overlay" || overlayWorkspaceOverride.value) {
    return;
  }
  // Overlay should not inherit the workbench's current workspace. Bind from
  // IDE / resolved capture context when it matches a known folder.
  const root = overlayContextWorkspaceRoot();
  if (!root) {
    currentWorkspace.value = null;
    return;
  }
  const matched = matchKnownWorkspace(root);
  currentWorkspace.value = matched ?? null;
}

async function loadWorkspaceState() {
  try {
    const items = await listWorkspaces();
    workspaces.value = items;
    if (props.appearance === "overlay") {
      syncOverlayWorkspaceFromContext();
      return;
    }
    const current = await getCurrentWorkspace();
    if (current?.root !== currentWorkspace.value?.root) {
      workspaceFiles.value = [];
      workspaceFilesRoot.value = "";
      workspaceFilesFetchedAt = 0;
    }
    currentWorkspace.value = current;
  } catch (error) {
    workspaceError.value = String(error);
  }
}

async function toggleWorkspacePicker() {
  if (props.workspaceLocked) return;
  if (workspacePickerOpen.value) {
    workspacePickerOpen.value = false;
    await syncPopupState(false);
    emitLayoutChange();
    return;
  }
  workspaceError.value = "";
  workspaceQuickSelectOnly.value = false;
  selectedIndex.value = 0;
  attachPanelOpen.value = false;
  closeModelPicker();
  closeApprovalMenu();
  closeChatModeMenu();
  closeThinkingTierMenu();
  closeImageGenPicker();
  await loadWorkspaceState();
  if (workspaces.value.length === 0) {
    await addWorkspaceFromFolder();
    return;
  }
  workspacePickerOpen.value = true;
  await positionChipPicker(workspaceButtonRef.value, 300);
  await syncPopupState(true);
  emitLayoutChange();
}

async function toggleAttachPanel() {
  if (props.appearance === "overlay" && !props.inlineComposer) return;
  if (attachPanelOpen.value) {
    attachPanelOpen.value = false;
    await syncPopupState(false);
    emitLayoutChange();
    return;
  }
  if (showHistoryPicker.value) {
    emit("historyClose");
  }
  workspacePickerOpen.value = false;
  workspaceQuickSelectOnly.value = false;
  closeChipPickers();
  selectedIndex.value = 0;
  attachPanelTab.value = "skills";
  attachPanelOpen.value = true;
  await positionChipPicker(attachButtonRef.value, 360);
  await syncPopupState(true);
  emitLayoutChange();
  // Warm catalog in background; do not force-reload every open (sync list_skills
  // can stall the UI). Workspace files load only when the Files tab is opened.
  void ensureHashCatalog(false);
  void focusInput();
}

function onAttachPanelTabChange(tab: "skills" | "mcp" | "files") {
  attachPanelTab.value = tab;
  selectedIndex.value = 0;
  if (tab === "files") {
    void ensureWorkspaceFiles(true);
  }
}

function onAttachPanelHover(payload: { kind: "skill" | "mcp"; index: number }) {
  attachPanelTab.value = payload.kind === "mcp" ? "mcp" : "skills";
  selectedIndex.value = payload.index;
}

function onAttachVisibleCount(count: number) {
  attachVisibleCount.value = count;
  if (selectedIndex.value >= count) {
    selectedIndex.value = Math.max(0, count - 1);
  }
}

function selectAttachWorkspaceFile(path: string, isDir = false) {
  insertFileMention(path, { isDir });
  emitLayoutChange();
}

function selectAttachResource(item: HashMentionItem) {
  insertPlainToken(formatResourceMention(item.kind, item.id));
  recordResourceUsage(item.kind, item.id);
}

async function pickAttachFiles() {
  if (attachPickingFiles.value) return;
  attachPickingFiles.value = true;
  try {
    const selected = await openFileDialog({
      multiple: true,
      directory: false,
      title: tr(language.value, "chatInput.attachPickFiles"),
    });
    const paths = (Array.isArray(selected) ? selected : selected ? [selected] : [])
      .map((entry) => String(entry ?? "").trim())
      .filter(Boolean);
    if (paths.length === 0) return;
    const tokens = paths.map((path) => formatMentionPath(toWorkspaceRelativePath(path)));
    insertPlainToken(tokens.join(" "));
    attachPanelOpen.value = false;
    await syncPopupState(false);
    void nextTick(() => {
      resizeWorkbenchInput();
      focusInput();
      syncComposerCaret();
      emitLayoutChange();
    });
  } catch (error) {
    console.error("pick attach files failed:", error);
  } finally {
    attachPickingFiles.value = false;
  }
}

async function openWorkspaceQuickPicker() {
  if (props.workspaceLocked) return;
  workspaceError.value = "";
  workspaceQuickSelectOnly.value = true;
  selectedIndex.value = 0;
  attachPanelOpen.value = false;
  closeModelPicker();
  closeApprovalMenu();
  closeChatModeMenu();
  closeThinkingTierMenu();
  closeImageGenPicker();
  await loadWorkspaceState();
  workspacePickerOpen.value = true;
  await positionChipPicker(workspaceButtonRef.value, 300);
  await syncPopupState(true);
  emitLayoutChange();
}

async function addWorkspaceFromFolder() {
  if (workspaceSaving.value) return;
  workspaceSaving.value = true;
  workspaceError.value = "";
  await syncPopupState(true);
  try {
    const root = await selectWorkspaceFolder();
    if (!root) return;
    const workspace = await createWorkspace(root);
    if (props.appearance === "overlay") {
      overlayWorkspaceOverride.value = workspace;
      currentWorkspace.value = workspace;
    } else {
      currentWorkspace.value = await switchWorkspace(workspace.id);
    }
    await loadWorkspaceState();
    workspacePickerOpen.value = false;
    await syncPopupState(false);
  } catch (error) {
    workspaceError.value = String(error);
    workspacePickerOpen.value = true;
  } finally {
    workspaceSaving.value = false;
    if (!workspacePickerOpen.value) await syncPopupState(false);
    emitLayoutChange();
  }
}

async function chooseWorkspace(workspace: Workspace) {
  if (props.appearance === "overlay") {
    overlayWorkspaceOverride.value = workspace;
    currentWorkspace.value = workspace;
  } else if (workspace.id !== currentWorkspace.value?.id) {
    try {
      currentWorkspace.value = await switchWorkspace(workspace.id);
    } catch (error) {
      workspaceError.value = String(error);
      return;
    }
  }
  workspacePickerOpen.value = false;
  workspaceQuickSelectOnly.value = false;
  await syncPopupState(false);
  emitLayoutChange();
  void focusInput();
}

async function exitCurrentWorkspace() {
  workspaceError.value = "";
  try {
    if (props.appearance !== "overlay") {
      await clearCurrentWorkspace();
    }
    overlayWorkspaceOverride.value = null;
    currentWorkspace.value = null;
    workspacePickerOpen.value = false;
    workspaceQuickSelectOnly.value = false;
    await syncPopupState(false);
    emitLayoutChange();
    void focusInput();
  } catch (error) {
    workspaceError.value = String(error);
  }
}

function selectHistorySession(sessionId: string) {
  emit("historySelect", sessionId);
}

function closeHistoryPicker() {
  emit("historyClose");
}

async function submit() {
  if (workspacePickerOpen.value || attachPanelOpen.value) {
    return;
  }
  if (props.sending && !canSend.value && !interactivePickerOpen.value) {
    emit("pause");
    return;
  }

  if (showHistoryPicker.value) {
    const item = historyItems.value[selectedIndex.value];
    if (item) {
      selectHistorySession(item.sessionId);
    }
    return;
  }

  if (showModelPicker.value) {
    if (modelPickerShowingGroups.value) {
      const group = modelPickerGroups.value[selectedIndex.value];
      if (group) enterModelGroup(group.provider);
      else void refreshModelList();
    } else {
      const model = modelPickerActiveModels.value[selectedIndex.value];
      if (model) selectModel(model);
      else void refreshModelList();
    }
    return;
  }

  if (showChatModePicker.value) {
    const option = chatModePickerOptions.value[selectedIndex.value];
    if (option) selectChatMode(option.id);
    return;
  }

  if (showImageGenListPicker.value) {
    const option = imageGenPickerOptions.value[selectedIndex.value];
    if (option) selectImageGenOption(option.id);
    return;
  }

  if (showApprovalPicker.value) {
    const option = approvalPickerOptions.value[selectedIndex.value];
    if (option) selectApprovalMode(option.id);
    return;
  }

  if (showThinkingTierSlider.value) {
    closeThinkingTierPicker();
    return;
  }

  if (showThinkingTierList.value) {
    const option = thinkingTierPickerOptions.value[selectedIndex.value];
    if (option) selectThinkingTier(option.id);
    return;
  }

  if (showToolApprovalPicker.value) {
    const option = toolApprovalOptions.value[selectedIndex.value];
    if (option) {
      selectToolApproval(option.decision);
    }
    return;
  }

  if (showPathPermissionPicker.value) {
    const option = pathPermissionOptions.value[selectedIndex.value];
    if (option) {
      selectPathPermission(option.decision);
    }
    return;
  }

  if (showAskUserPicker.value) {
    if (activeAskQuestion.value?.multiSelect && selectedIndex.value === askConfirmRowIndex.value) {
      confirmAskSelection();
      return;
    }

    const option = activeAskOptions.value[selectedIndex.value];
    if (option) {
      if (option.isSkip && askCustomInputOpen.value) {
        submitCustomAskAnswer();
        return;
      }
      selectAskOption(option);
    }
    return;
  }

  const text = serializeComposerSegments().trim();
  if (!text && attachedFiles.value.length === 0 && attachedImages.value.length === 0) {
    return;
  }

  if (showFileSuggestions.value) {
    const path = fileSuggestions.value[selectedIndex.value];
    if (path) selectWorkspaceFile(path);
    return;
  }

  if (showHashSuggestions.value) {
    const item = hashSuggestions.value[selectedIndex.value];
    if (item) selectHashMention(item);
    return;
  }

  if (showCommandSuggestions.value) {
    const command = filteredCommands.value[selectedIndex.value]?.command;
    if (command) {
      await executeCommand(command);
    }
    return;
  }

  if (props.enableCommands && slashCommands.some((item) => item.command === text)) {
    await executeCommand(text);
    return;
  }

  deliverMessage();
}

function handlePaste(event: ClipboardEvent) {
  const items = event.clipboardData?.items;
  if (items) {
    const files: File[] = [];
    for (const item of items) {
      if (item.kind !== "file") continue;
      const file = item.getAsFile();
      if (file) files.push(file);
    }
    if (files.length > 0) {
      event.preventDefault();
      void ingestDroppedOrPastedFiles(files);
      return;
    }
  }

  // Plain-text paste (including multiline) is handled by ComposerEditable.
  emitLayoutChange();
  scheduleResizeComposerInput(true);
}

async function handleOversizedPaste(text: string) {
  if (!text.trim()) return;
  const file = await createPastedTextFile(text);
  await ingestDroppedOrPastedFiles([file]);
  emitLayoutChange();
  scheduleResizeComposerInput(true);
}

function selectPathPermission(decision: PathPermissionDecision) {
  emit("pathPermissionComplete", decision);
}

function selectToolApproval(decision: ToolApprovalDecision) {
  emit("toolApprovalComplete", decision);
}

function handleComposerKeydown(event: KeyboardEvent) {
  if (
    chipPickerOpen.value &&
    !fullApprovalConfirmOpen.value &&
    event.target === composerRef.value?.el &&
    (event.isComposing ||
      event.keyCode === 229 ||
      (!event.ctrlKey &&
        !event.metaKey &&
        !event.altKey &&
        (event.key.length === 1 || event.key === "Backspace" || event.key === "Delete")))
  ) {
    closeChipPickers();
    void syncPopupState(false);
    emitLayoutChange();
    return;
  }
  if (event.isComposing || event.keyCode === 229) {
    return;
  }

  if (fullApprovalConfirmOpen.value) return;

  // Ctrl/Cmd+Z: programmatic composer edits (chip removal, mention truncation,
  // setMessage) bypass the textarea's native undo stack, so replay them from the
  // snapshot stack; when empty, fall through and let the browser undo text edits.
  if ((event.ctrlKey || event.metaKey) && !event.shiftKey && event.key.toLowerCase() === "z") {
    if (undoComposerSnapshot()) {
      event.preventDefault();
    }
    return;
  }

  if ((event.key === "Backspace" || event.key === "Delete") && !showModelPicker.value) {
    const sel = composerRef.value?.getSelection();
    const caretAtStart = Boolean(sel) && sel!.start === 0 && sel!.end === 0;
    const empty = message.value.length === 0;
    const shouldRemoveTag =
      (event.key === "Backspace" && caretAtStart) || (event.key === "Delete" && empty);
    if (shouldRemoveTag) {
      const before = captureComposerSnapshot();
      if (removeTrailingAttachment()) {
        composerUndo.push(before);
        event.preventDefault();
        return;
      }
    }
  }

  if (event.key === "Enter" && event.shiftKey && !interactivePickerOpen.value) {
    // Shift+Enter inserts a newline (workbench + Alt+Alt).
    event.preventDefault();
    const sel = composerRef.value?.getSelection() ?? {
      start: message.value.length,
      end: message.value.length,
    };
    const next = `${message.value.slice(0, sel.start)}\n${message.value.slice(sel.end)}`;
    composerRef.value?.setText(next, sel.start + 1);
    void nextTick(() => {
      scheduleResizeComposerInput(true);
      syncComposerCaret();
      emitLayoutChange();
    });
    return;
  }

  if (props.sending && !interactivePickerOpen.value && event.key === "Enter") {
    if (canSend.value) {
      event.preventDefault();
      void submit();
      return;
    }
    // 回复中且无可发送内容：回车不暂停（点暂停按钮）
    event.preventDefault();
    return;
  }

  if (workspacePickerOpen.value) {
    if (event.key === "Escape") {
      event.preventDefault();
      workspacePickerOpen.value = false;
      workspaceQuickSelectOnly.value = false;
      void syncPopupState(false);
      emitLayoutChange();
      return;
    }
    const rows = workspaces.value.length + (workspaceQuickSelectOnly.value ? 0 : 1);
    if (rows === 0) return;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const delta = event.key === "ArrowDown" ? 1 : -1;
      selectedIndex.value = (selectedIndex.value + delta + rows) % rows;
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      if (!workspaceQuickSelectOnly.value && selectedIndex.value === 0) {
        void addWorkspaceFromFolder();
      } else {
        const workspaceIndex = workspaceQuickSelectOnly.value
          ? selectedIndex.value
          : selectedIndex.value - 1;
        const workspace = workspaces.value[workspaceIndex];
        if (workspace) void chooseWorkspace(workspace);
      }
      return;
    }
  }

  if (attachPanelOpen.value) {
    if (event.key === "Escape") {
      event.preventDefault();
      attachPanelOpen.value = false;
      void syncPopupState(false);
      emitLayoutChange();
      return;
    }
    if (attachPanelTab.value === "files") {
      if (event.key === "Enter") {
        event.preventDefault();
        void pickAttachFiles();
      }
      return;
    }
    const list = attachPanelTab.value === "mcp" ? attachMcpItems.value : attachSkillItems.value;
    const total = Math.min(list.length, Math.max(attachVisibleCount.value, 0));
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      if (total === 0) return;
      event.preventDefault();
      const delta = event.key === "ArrowDown" ? 1 : -1;
      selectedIndex.value = (selectedIndex.value + delta + total) % total;
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      const item = list[selectedIndex.value];
      if (item) selectAttachResource(item);
      return;
    }
  }

  if (showHistoryPicker.value) {
    if (historyItems.value.length === 0) {
      if (event.key === "Escape") {
        event.preventDefault();
        closeHistoryPicker();
      }
      return;
    }
    const totalRows = historyItems.value.length;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      selectedIndex.value = (selectedIndex.value + 1) % Math.max(totalRows, 1);
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      selectedIndex.value =
        (selectedIndex.value - 1 + Math.max(totalRows, 1)) % Math.max(totalRows, 1);
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      const item = historyItems.value[selectedIndex.value];
      if (item) {
        selectHistorySession(item.sessionId);
      }
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      closeHistoryPicker();
      return;
    }
  }

  if (showModelPicker.value) {
    const itemCount = modelPickerShowingGroups.value
      ? modelPickerGroups.value.length
      : modelPickerActiveModels.value.length;
    const totalRows = itemCount + 1; // items + refresh
    if (event.key === "ArrowDown") {
      event.preventDefault();
      selectedIndex.value = (selectedIndex.value + 1) % Math.max(totalRows, 1);
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      selectedIndex.value =
        (selectedIndex.value - 1 + Math.max(totalRows, 1)) % Math.max(totalRows, 1);
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      if (modelPickerShowingGroups.value) {
        const group = modelPickerGroups.value[selectedIndex.value];
        if (group) enterModelGroup(group.provider);
        else void refreshModelList();
      } else if (selectedIndex.value < itemCount) {
        const model = modelPickerActiveModels.value[selectedIndex.value];
        if (model) selectModel(model);
      } else {
        void refreshModelList();
      }
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      if (modelPickerHierarchical.value && modelPickerProvider.value) {
        leaveModelGroup();
      } else {
        closeModelPicker();
      }
      return;
    }
  }

  if (showToolApprovalPicker.value) {
    const totalRows = toolApprovalOptions.value.length;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      selectedIndex.value = (selectedIndex.value + 1) % Math.max(totalRows, 1);
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      selectedIndex.value =
        (selectedIndex.value - 1 + Math.max(totalRows, 1)) % Math.max(totalRows, 1);
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      const option = toolApprovalOptions.value[selectedIndex.value];
      if (option) {
        selectToolApproval(option.decision);
      }
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      return;
    }
  }

  if (showPathPermissionPicker.value) {
    const totalRows = pathPermissionOptions.value.length;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      selectedIndex.value = (selectedIndex.value + 1) % Math.max(totalRows, 1);
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      selectedIndex.value =
        (selectedIndex.value - 1 + Math.max(totalRows, 1)) % Math.max(totalRows, 1);
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      const option = pathPermissionOptions.value[selectedIndex.value];
      if (option) {
        selectPathPermission(option.decision);
      }
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      return;
    }
  }

  if (showAskUserPicker.value) {
    const totalRows =
      activeAskOptions.value.length + (activeAskQuestion.value?.multiSelect ? 1 : 0);

    if (event.key === "ArrowDown") {
      event.preventDefault();
      closeAskCustomInput();
      selectedIndex.value = (selectedIndex.value + 1) % Math.max(totalRows, 1);
      return;
    }

    if (event.key === "ArrowUp") {
      event.preventDefault();
      closeAskCustomInput();
      selectedIndex.value =
        (selectedIndex.value - 1 + Math.max(totalRows, 1)) % Math.max(totalRows, 1);
      return;
    }

    if (event.key === "Enter") {
      event.preventDefault();
      if (
        activeAskQuestion.value?.multiSelect &&
        selectedIndex.value === askConfirmRowIndex.value
      ) {
        confirmAskSelection();
        return;
      }
      const option = activeAskOptions.value[selectedIndex.value];
      if (option) {
        if (option.isSkip && askCustomInputOpen.value) {
          submitCustomAskAnswer();
          return;
        }
        selectAskOption(option);
      }
      return;
    }

    if (event.key === "Escape") {
      event.preventDefault();
      if (askCustomInputOpen.value) {
        onCancelAskCustomInput();
      }
      return;
    }
  }

  if (showChatModePicker.value) {
    const totalRows = chatModePickerOptions.value.length;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      selectedIndex.value = (selectedIndex.value + 1) % Math.max(totalRows, 1);
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      selectedIndex.value =
        (selectedIndex.value - 1 + Math.max(totalRows, 1)) % Math.max(totalRows, 1);
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      const option = chatModePickerOptions.value[selectedIndex.value];
      if (option) selectChatMode(option.id);
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      closeChatModePicker();
      return;
    }
  }

  if (showImageGenListPicker.value) {
    const totalRows = imageGenPickerOptions.value.length;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      selectedIndex.value = (selectedIndex.value + 1) % Math.max(totalRows, 1);
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      selectedIndex.value =
        (selectedIndex.value - 1 + Math.max(totalRows, 1)) % Math.max(totalRows, 1);
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      const option = imageGenPickerOptions.value[selectedIndex.value];
      if (option) selectImageGenOption(option.id);
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      closeImageGenPicker();
      return;
    }
  }

  if (showImageGenSettingsPanel.value) {
    if (event.key === "Escape") {
      event.preventDefault();
      closeImageGenPicker();
      return;
    }
  }

  if (showApprovalPicker.value) {
    const totalRows = approvalPickerOptions.value.length;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      selectedIndex.value = (selectedIndex.value + 1) % Math.max(totalRows, 1);
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      selectedIndex.value =
        (selectedIndex.value - 1 + Math.max(totalRows, 1)) % Math.max(totalRows, 1);
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      const option = approvalPickerOptions.value[selectedIndex.value];
      if (option) selectApprovalMode(option.id);
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      closeApprovalPicker();
      return;
    }
  }

  if (showThinkingTierSlider.value) {
    if (event.key === "ArrowRight" || event.key === "ArrowUp") {
      event.preventDefault();
      stepThinkingTier(1);
      return;
    }
    if (event.key === "ArrowLeft" || event.key === "ArrowDown") {
      event.preventDefault();
      stepThinkingTier(-1);
      return;
    }
    if (event.key === "Enter" || event.key === "Escape") {
      event.preventDefault();
      closeThinkingTierPicker();
      return;
    }
  }

  if (showThinkingTierList.value) {
    const totalRows = thinkingTierPickerOptions.value.length;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      selectedIndex.value = (selectedIndex.value + 1) % Math.max(totalRows, 1);
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      selectedIndex.value =
        (selectedIndex.value - 1 + Math.max(totalRows, 1)) % Math.max(totalRows, 1);
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      const option = thinkingTierPickerOptions.value[selectedIndex.value];
      if (option) selectThinkingTier(option.id);
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      closeThinkingTierPicker();
      return;
    }
  }

  if (showFileSuggestions.value) {
    const count = fileSuggestions.value.length;
    if (event.key === "ArrowDown" && count > 0) {
      event.preventDefault();
      selectedIndex.value = (selectedIndex.value + 1) % count;
      return;
    }
    if (event.key === "ArrowUp" && count > 0) {
      event.preventDefault();
      selectedIndex.value = (selectedIndex.value - 1 + count) % count;
      return;
    }
    if (event.key === "Tab" || event.key === "Enter") {
      event.preventDefault();
      const path = fileSuggestions.value[selectedIndex.value];
      if (path) selectWorkspaceFile(path);
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      const mention = activeFileMention.value;
      if (mention) suppressMentionSuggestions("@", mention.start);
      return;
    }
  }

  if (showHashSuggestions.value) {
    const count = hashSuggestions.value.length;
    if (event.key === "ArrowDown" && count > 0) {
      event.preventDefault();
      selectedIndex.value = (selectedIndex.value + 1) % count;
      return;
    }
    if (event.key === "ArrowUp" && count > 0) {
      event.preventDefault();
      selectedIndex.value = (selectedIndex.value - 1 + count) % count;
      return;
    }
    if (event.key === "Tab" || event.key === "Enter") {
      event.preventDefault();
      const item = hashSuggestions.value[selectedIndex.value];
      if (item) selectHashMention(item);
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      const mention = activeHashQuery.value;
      if (mention) suppressMentionSuggestions("#", mention.start);
      return;
    }
  }

  if (showCommandSuggestions.value) {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      selectedIndex.value = (selectedIndex.value + 1) % filteredCommands.value.length;
      return;
    }

    if (event.key === "ArrowUp") {
      event.preventDefault();
      selectedIndex.value =
        (selectedIndex.value - 1 + filteredCommands.value.length) % filteredCommands.value.length;
      return;
    }

    if (event.key === "Tab" || event.key === "Enter") {
      event.preventDefault();
      void submit();
      return;
    }

    if (event.key === "Escape") {
      event.preventDefault();
      dismissedCommand.value = `${activeCommand.value?.start}:${activeCommand.value?.query}`;
      selectedIndex.value = 0;
      return;
    }
  }

  if (event.key === "Enter") {
    event.preventDefault();
    void submit();
    return;
  }

  if (event.key === "Escape" && props.closeOnEscape) {
    event.preventDefault();
    if (optionsOpen.value) toggleQuickOptions();
    else emit("close");
  }
}

const { handleKeydown, handleGlobalKeydown, restorePickerFocus } = useComposerKeyboard({
  interactivePickerOpen,
  showSuggestions,
  composerRef,
  handleKeydown: handleComposerKeydown,
  focusInput: async () => {
    if (modelPickerOpen.value) {
      await nextTick();
      (pickerTeleportTarget.value ?? chatInputShellRef.value)
        ?.querySelector<HTMLInputElement>(".model-search-input")
        ?.focus({ preventScroll: true });
      return;
    }
    if (showAskUserPicker.value && askCustomInputOpen.value) {
      await nextTick();
      (pickerTeleportTarget.value ?? chatInputShellRef.value)
        ?.querySelector<HTMLInputElement>(".ask-custom-input")
        ?.focus({ preventScroll: true });
      return;
    }
    await focusInput();
    if (!inputLockedForTyping.value) {
      composerRef.value?.setSelection(Math.min(composerCaret.value, message.value.length));
    }
  },
});

useEventListener(window, "keydown", handleGlobalKeydown);
useEventListener(window, "focus", restorePickerFocus);
useEventListener(document, "visibilitychange", () => {
  if (document.visibilityState === "visible") {
    restorePickerFocus();
  }
});

watch(
  () => props.selectionLines,
  (lines, previous) => {
    if (lines && !previous) {
      if (!composerSegments.value.some((seg) => seg.kind === "selection")) {
        composerSegments.value.push({ kind: "selection", lines });
      }
      emitLayoutChange();
    }
    if (!lines) {
      composerSegments.value = composerSegments.value.filter((seg) => seg.kind !== "selection");
      emitLayoutChange();
    } else if (previous) {
      for (const seg of composerSegments.value) {
        if (seg.kind === "selection") {
          seg.lines = lines;
        }
      }
    }
  },
  { immediate: true },
);

watch(filteredCommands, () => {
  selectedIndex.value = 0;
});

watch(
  () => activeFileMention.value,
  (mention, previous) => {
    selectedIndex.value = 0;
    if (
      mentionSuggestSuppressed.value?.trigger === "@" &&
      (!mention || mention.start !== mentionSuggestSuppressed.value.start)
    ) {
      clearMentionSuppression();
    }
    if (!mention) return;
    // Force a fresh scan when `@` is newly opened; reuse a short TTL while typing.
    void ensureWorkspaceFiles(!previous);
  },
);

watch(fileSuggestions, () => {
  if (selectedIndex.value >= fileSuggestions.value.length) {
    selectedIndex.value = 0;
  }
});

watch(
  () => activeHashQuery.value,
  (mention) => {
    selectedIndex.value = 0;
    if (
      mentionSuggestSuppressed.value?.trigger === "#" &&
      (!mention || mention.start !== mentionSuggestSuppressed.value.start)
    ) {
      clearMentionSuppression();
    }
    if (mention) void ensureHashCatalog();
  },
);

watch(hashSuggestions, () => {
  if (selectedIndex.value >= hashSuggestions.value.length) {
    selectedIndex.value = 0;
  }
});

watch(
  () => [settingStore.mcpServers, settingStore.enabledBuiltinSkills],
  () => {
    hashCatalogReady.value = false;
  },
  { deep: true },
);

watch([() => chatModelStore.loading, () => chatModelStore.error, modelPickerModels], () => {
  if (!modelPickerOpen.value) {
    return;
  }
  if (
    modelPickerProvider.value &&
    !modelPickerGroups.value.some((group) => group.provider === modelPickerProvider.value)
  ) {
    modelPickerProvider.value = null;
  }
  const maxIndex = modelPickerShowingGroups.value
    ? modelPickerGroups.value.length
    : modelPickerActiveModels.value.length;
  if (selectedIndex.value > maxIndex) {
    selectedIndex.value = 0;
  }
  emitLayoutChange();
});

watch(
  () => modelSearchQuery.value,
  () => {
    if (!modelPickerOpen.value) {
      return;
    }
    if (modelPickerShowingGroups.value) {
      selectedIndex.value = currentModelGroupIndex();
    } else {
      selectedIndex.value = currentModelIndexInList(modelPickerActiveModels.value);
    }
    emitLayoutChange();
  },
);

watch(
  showSuggestions,
  () => {
    if (showSuggestions.value && modelPickerOpen.value) {
      closeModelPicker();
    }
    if (showSuggestions.value && approvalPickerOpen.value) {
      closeApprovalMenu();
    }
    if (showSuggestions.value && chatModePickerOpen.value) {
      closeChatModeMenu();
    }
    if (showSuggestions.value && thinkingTierPickerOpen.value) {
      closeThinkingTierMenu();
    }
    if (showSuggestions.value && imageGenPickerOpen.value) {
      closeImageGenPicker();
    }
    emitLayoutChange(true);
  },
  { immediate: true },
);

watch(showAskUserPicker, async (open) => {
  if (open && modelPickerOpen.value) {
    closeModelPicker();
  }
  if (open && approvalPickerOpen.value) {
    closeApprovalMenu();
  }
  if (open && chatModePickerOpen.value) {
    closeChatModeMenu();
  }
  if (open && thinkingTierPickerOpen.value) {
    closeThinkingTierMenu();
  }
  if (open && imageGenPickerOpen.value) {
    closeImageGenPicker();
  }
  if (open) {
    await nextTick();
    document.querySelectorAll<HTMLElement>(".ask-user-list").forEach((list) => {
      list.scrollTop = 0;
    });
  }
  emitLayoutChange();
});

watch(
  () => props.pathPermission,
  async (session) => {
    if (session) {
      selectedIndex.value = 0;
      if (modelPickerOpen.value) {
        closeModelPicker();
      }
      if (approvalPickerOpen.value) {
        closeApprovalMenu();
      }
      if (chatModePickerOpen.value) {
        closeChatModeMenu();
      }
      if (thinkingTierPickerOpen.value) {
        closeThinkingTierMenu();
      }
      if (imageGenPickerOpen.value) {
        closeImageGenPicker();
      }
      await syncPopupState(true);
      await nextTick();
      document.querySelectorAll<HTMLElement>(".path-permission-list").forEach((list) => {
        list.scrollTop = 0;
      });
      void focusInput();
    }
    emitLayoutChange();
  },
);

watch(
  () => props.toolApproval,
  async (session) => {
    if (session) {
      selectedIndex.value = 0;
      if (modelPickerOpen.value) {
        closeModelPicker();
      }
      if (approvalPickerOpen.value) {
        closeApprovalMenu();
      }
      if (chatModePickerOpen.value) {
        closeChatModeMenu();
      }
      if (thinkingTierPickerOpen.value) {
        closeThinkingTierMenu();
      }
      if (imageGenPickerOpen.value) {
        closeImageGenPicker();
      }
      await syncPopupState(true);
      await nextTick();
      document.querySelectorAll<HTMLElement>(".tool-approval-list").forEach((list) => {
        list.scrollTop = 0;
      });
      void focusInput();
    }
    emitLayoutChange();
  },
);

watch(
  () => props.historySessions,
  async (sessions) => {
    if (Array.isArray(sessions)) {
      selectedIndex.value = 0;
      if (modelPickerOpen.value) {
        closeModelPicker();
      }
      if (approvalPickerOpen.value) {
        closeApprovalMenu();
      }
      if (chatModePickerOpen.value) {
        closeChatModeMenu();
      }
      if (thinkingTierPickerOpen.value) {
        closeThinkingTierMenu();
      }
      if (imageGenPickerOpen.value) {
        closeImageGenPicker();
      }
      await syncPopupState(true);
      void focusInput();
    }
    emitLayoutChange();
  },
);
function insertFileMention(path: string, options?: { isDir?: boolean }) {
  const relative = toWorkspaceRelativePath(path);
  if (!relative && !options?.isDir) return;
  const storage = relative || normalizeMentionPath(path);
  insertPlainToken(formatMentionPath(storage, options?.isDir));
}

watch(
  () => [props.capturedContext?.ideContext?.workspace, props.capturedContext?.workspace?.root],
  () => {
    if (props.appearance === "overlay") {
      void loadWorkspaceState();
    }
  },
);

function selectReply(target: MessageReply) {
  replyTarget.value = target;
  void focusInput();
}
function clearReply() {
  replyTarget.value = null;
  void focusInput();
}
watch(
  () => props.sessionId,
  () => {
    replyTarget.value = null;
  },
  { flush: "sync" },
);

defineExpose({
  selectReply,
  focusInput,
  reset,
  setMessage,
  insertFileMention,
  resolveSendWorkspaceOptions,
  initializeSessionCompose,
  attachImageEditReference,
  restoreAttachments,
});

function reset() {
  optionsOpen.value = false;
  replyTarget.value = null;
  if (contextUsageOpen.value) void onContextUsageOpenChange(false, null);
  sessionlessChatMode.reset();
  resetComposer();
}

// The transcript mounts asynchronously; restore focus after Teleport moves
// the existing editor into its final row without clearing the draft.
watch(
  () => props.inputTarget,
  async (target) => {
    if (!target) return;
    await focusInput();
    target.scrollIntoView({ block: "nearest" });
  },
  { flush: "post" },
);
watch(
  () => [props.workspaceLocked, props.boundWorkspaceId],
  () => {
    if (props.inlineComposer) void loadWorkspaceState();
  },
);
watch(
  () => [showSuggestions.value, showHistoryPicker.value, interactionRequestOpen.value],
  () => {
    if (
      !props.floatingPickerTarget ||
      chipPickerOpen.value ||
      workspacePickerOpen.value ||
      attachPanelOpen.value
    )
      return;
    void positionChipPicker(
      chatInputShellRef.value?.querySelector<HTMLElement>(
        props.quickEntry ? ".input-bar" : ".input-footer",
      ) ?? null,
      360,
    );
  },
);
</script>

<style scoped>
.completion-host {
  width: min(420px, 100%);
  margin-top: 6px;
}
.inline-composer-body .completion-host .picker-content.completion-picker-content {
  display: block;
  position: relative;
  width: 100%;
  top: auto;
  bottom: auto;
  left: auto;
  right: auto;
}
.inline-composer-body
  .completion-host
  .picker-content.completion-picker-content
  :deep(.command-list),
.inline-composer-body
  .completion-host
  .picker-content.completion-picker-content
  :deep(.file-suggestion-list),
.inline-composer-body
  .completion-host
  .picker-content.completion-picker-content
  :deep(.hash-suggestion-list) {
  position: relative;
  top: auto;
  bottom: auto;
  left: auto;
  right: auto;
  width: 100%;
  max-height: 180px;
  margin: 0;
  padding: 4px;
  border: 1px solid var(--peek-border);
  border-radius: 10px;
  background: var(--peek-list-bg);
  box-shadow: 0 2px 6px color-mix(in srgb, #000 10%, transparent);
}
.picker-content {
  display: contents;
}
.full-approval-bubble {
  box-sizing: border-box;
  width: 100%;
  max-height: 280px;
  padding: 14px;
  border: 1px solid var(--peek-border);
  border-radius: 10px;
  background: var(--peek-surface);
  color: var(--peek-text);
  box-shadow: var(--peek-elev-md);
  overflow-y: auto;
}
.full-approval-title {
  display: block;
  font-size: 13px;
  line-height: 1.4;
}
.full-approval-description {
  margin: 8px 0 0;
  color: var(--peek-muted);
  font-size: 12px;
  line-height: 1.5;
}
.full-approval-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 14px;
}
.full-approval-actions button {
  min-height: 30px;
  padding: 0 10px;
  border: 1px solid var(--peek-border);
  border-radius: 6px;
  background: transparent;
  color: var(--peek-text);
  font: inherit;
  font-size: 12px;
  cursor: pointer;
}
.full-approval-actions .full-approval-confirm {
  border-color: var(--peek-danger);
  background: var(--peek-danger);
  color: #fff;
}
.floating-picker-content {
  display: block;
  position: absolute;
  z-index: 50;
  top: var(--chip-picker-top, auto);
  bottom: var(--chip-picker-bottom, 42px);
  left: var(--chip-picker-left, 8px);
  right: auto;
  width: min(var(--chip-picker-width, 300px), calc(100% - 16px));
  pointer-events: auto;
}
.floating-picker-content :deep(.command-list) {
  position: relative;
  top: auto;
  bottom: auto;
  left: auto;
  right: auto;
  width: 100%;
  max-height: var(--chip-picker-max-height, 280px);
  box-sizing: border-box;
  overflow-y: auto;
  margin: 0;
  padding: 5px;
  border: 1px solid var(--peek-border);
  border-radius: 8px;
  background: var(--peek-surface);
  box-shadow: 0 2px 8px rgb(0 0 0 / 8%);
  pointer-events: auto;
}
.floating-picker-content :deep(.command-list.full-approval-bubble) {
  padding: 14px;
  border-radius: 10px;
}
.floating-picker-content :deep(.command-list.thinking-effort-panel) {
  padding: 16px 18px 18px;
  border-radius: 12px;
}
.composer-body {
  display: contents;
}
.inline-composer-body {
  --composer-line-height: 24px;
  --composer-max-height: 192px;
  position: relative;
  display: flex;
  flex-direction: column;
  flex: none;
  min-width: 0;
  min-height: 52px;
  padding: 14px 14px 14px 52px;
  cursor: text;
}
.input-user-avatar {
  position: absolute;
  left: 12px;
  top: 12px;
}
.composer-body.inline-composer-body .input-content {
  flex: none;
  flex-wrap: nowrap;
  min-height: 24px;
  width: 100%;
  align-items: flex-start;
  align-content: flex-start;
}
.composer-body.inline-composer-body .input-content :deep(.composer-editable) {
  flex: 1 1 0;
  width: 0;
  min-width: 0;
  min-height: 24px;
  max-height: 192px;
  overflow-y: auto;
  font-size: 15px;
  line-height: 24px;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  align-self: flex-start;
}
.chat-input-shell.overlay-composer.inline-composer .input-bar {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  min-height: 0;
  padding: 0;
  gap: 0;
}
.chat-input-shell.overlay-composer.inline-composer .input-bar .input-footer {
  width: 100%;
  min-height: 34px;
  box-sizing: border-box;
  padding: 4px 12px;
  align-items: center;
  gap: 10px;
  border-top: none;
}
.overlay-composer.inline-composer .input-footer-primary {
  flex: 1;
  gap: 4px;
  overflow: hidden;
}
.overlay-composer.inline-composer.has-image-gen .input-footer-primary {
  flex-wrap: wrap;
  overflow: visible;
  row-gap: 3px;
}
.overlay-composer.inline-composer :deep(.image-gen-footer-options) {
  order: 1;
  width: auto;
  max-width: 100%;
}
.chat-input-shell.overlay-composer.inline-composer {
  --peek-control-icon: 24px;
}
.overlay-composer.inline-composer .workspace-control {
  order: -2;
  flex-shrink: 1;
  min-width: 0;
  max-width: 150px;
}
.overlay-composer.inline-composer .attach-trigger-btn {
  order: -1;
  width: 24px;
  height: 24px;
}
.overlay-composer.inline-composer .model-slot {
  order: 4;
  min-width: 0;
}
.overlay-composer.inline-composer .chat-mode-slot {
  order: 2;
  margin-left: auto;
}
.overlay-composer.inline-composer .approval-slot {
  order: 3;
}
.overlay-composer.inline-composer .thinking-slot {
  order: 5;
}
.overlay-composer.inline-composer .chat-mode-slot .footer-chip,
.overlay-composer.inline-composer .approval-slot .footer-chip {
  width: 24px;
  height: 24px;
  padding: 0;
  justify-content: center;
}
.overlay-composer.inline-composer .approval-slot.dormant {
  display: none;
}
.overlay-composer.inline-composer .input-footer-actions {
  flex: none;
  align-items: center;
  gap: 6px;
}
.overlay-composer.inline-composer .send-btn {
  width: 26px;
  height: 26px;
}
.overlay-composer.inline-composer .workspace-btn {
  font-size: 12px;
  padding: 0 2px;
  gap: 6px;
}
.overlay-composer.inline-composer .footer-chip .model-name,
.overlay-composer.inline-composer .footer-chip .model-tier,
.overlay-composer.inline-composer .workspace-name {
  display: inline;
}
.overlay-composer.inline-composer .footer-chip,
.overlay-composer.inline-composer .model-badge,
.overlay-composer.inline-composer .workspace-control {
  width: auto;
  max-width: 180px;
  gap: 6px;
}
.overlay-composer.inline-composer .footer-chip {
  max-width: 150px;
  padding: 0 4px;
  font-size: 12px;
}
.overlay-composer.inline-composer .input-footer :deep(svg:not(.usage-ring)) {
  width: 16px;
  height: 16px;
  flex-shrink: 0;
}
.overlay-composer.inline-composer .input-footer :deep(.context-usage-ring svg) {
  width: 22px;
  height: 22px;
}
.workspace-control .locked-workspace {
  cursor: default;
}
.chat-input-shell.overlay-composer.inline-composer.quick-entry .input-bar {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: start;
}
.quick-entry-actions {
  grid-column: 2;
  grid-row: 1;
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 52px;
  padding-right: 12px;
}
.quick-options-btn {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 4px 7px;
  border-radius: 6px;
  background: transparent;
  color: var(--peek-muted);
  font: inherit;
  font-size: 12px;
  cursor: pointer;
}
.quick-options-btn:hover,
.quick-options-btn[aria-expanded="true"] {
  background: color-mix(in srgb, var(--peek-text) 7%, transparent);
  color: var(--peek-text);
}
.quick-options-btn[aria-expanded="true"] svg {
  transform: rotate(180deg);
}
.chat-input-shell.quick-entry.overlay-composer.inline-composer .input-bar > .input-footer {
  grid-column: 1 / -1;
  flex-wrap: wrap;
  padding: 4px 12px 6px;
  border-top: 1px solid var(--peek-border);
}
.quick-entry.overlay-composer.inline-composer .input-footer-primary {
  flex: 1 1 auto;
  flex-wrap: wrap;
  overflow: visible;
}
.quick-entry.overlay-composer.inline-composer .chat-mode-slot {
  margin-left: 0;
}
.quick-entry.overlay-composer.inline-composer :is(.chat-mode-slot, .approval-slot) .footer-chip {
  width: auto;
  padding-inline: 5px;
}
.workspace-control:has(.locked-workspace):hover {
  background: transparent;
}
.chat-input-shell {
  position: relative;
  display: flex;
  flex-direction: column;
  min-width: 0;
}

/* Pickers: workbench floats them; Alt+Alt overlay keeps them in document flow
   so input-mode window growth / chat-mode composer height actually wraps the list.
   Absolute `bottom: 100%` was clipped by overflow:hidden ancestors (and chat
   mode intentionally skipped native resize), so "/" and option menus vanished. */
.chat-input-shell.overlay-pickers :deep(.command-list) {
  position: absolute;
  z-index: 30;
  right: 0;
  bottom: 100%;
  left: 0;
  border: 1px solid var(--peek-border);
  border-bottom: 0;
  border-radius: 8px 8px 0 0;
  box-shadow: 0 -10px 28px color-mix(in srgb, #000 24%, transparent);
}

.chat-input-shell.overlay-composer.overlay-pickers :deep(.command-list) {
  position: relative;
  z-index: 1;
  right: auto;
  bottom: auto;
  left: auto;
  width: 100%;
  box-shadow: none;
}

/* Slash / @ / # pickers: fuse with the composer dock (same surface, no gray cap). */
.chat-input-shell.overlay-composer.command-suggestion-open :deep(.command-list),
.chat-input-shell.overlay-composer.file-suggestion-open :deep(.file-suggestion-list),
.chat-input-shell.overlay-composer.hash-suggestion-open :deep(.hash-suggestion-list) {
  --command-list-visible-rows: 5;
  margin: 0;
  padding: 4px 0 2px;
  border: none;
  border-bottom: 1px solid color-mix(in srgb, var(--peek-text) 10%, transparent);
  border-radius: 0;
  background: transparent;
  box-shadow: none;
}

.chat-input-shell.overlay-composer.command-suggestion-open :deep(.command-item),
.chat-input-shell.overlay-composer.file-suggestion-open :deep(.command-item),
.chat-input-shell.overlay-composer.hash-suggestion-open :deep(.command-item) {
  border-radius: 6px;
}

.chat-input-shell.overlay-composer.command-suggestion-open :deep(.command-item.active),
.chat-input-shell.overlay-composer.file-suggestion-open :deep(.command-item.active),
.chat-input-shell.overlay-composer.hash-suggestion-open :deep(.command-item.active) {
  background: color-mix(in srgb, var(--peek-text) 8%, var(--peek-surface));
}

.chat-input-shell.overlay-composer.command-suggestion-open :deep(.command-name) {
  color: var(--peek-text);
  font-weight: 600;
}

.chat-input-shell.overlay-composer.picker-open.command-suggestion-open .input-bar,
.chat-input-shell.overlay-composer.picker-open.file-suggestion-open .input-bar,
.chat-input-shell.overlay-composer.picker-open.hash-suggestion-open .input-bar {
  border-top: 0;
}

/* File / hash mention lists float above the input with a visible gap, and keep
   full border so they don't visually merge with (or cover) the input frame. */
.chat-input-shell.overlay-pickers :deep(.file-suggestion-list),
.chat-input-shell.overlay-pickers :deep(.hash-suggestion-list) {
  bottom: calc(100% + 6px);
  max-height: min(320px, 42vh);
  border-bottom: 1px solid var(--peek-border);
  border-radius: 8px;
}

.chat-input-shell.overlay-composer.overlay-pickers :deep(.file-suggestion-list),
.chat-input-shell.overlay-composer.overlay-pickers :deep(.hash-suggestion-list) {
  bottom: auto;
  max-height: min(320px, 42vh);
  border-bottom: 0;
  border-radius: 8px 8px 0 0;
}

.chat-input-shell.overlay-pickers :deep(.attach-resource-panel) {
  bottom: 100%;
  max-height: min(420px, 52vh);
}

/* Keep the attach panel in document flow so it cannot clip above the window /
   conversation viewport (same idea as ask/permission pickers). Absolute float
   made "+" look stuck when height was not reserved. */
.chat-input-shell.overlay-pickers.attach-panel-open :deep(.attach-resource-panel) {
  position: relative;
  z-index: 1;
  right: 0;
  bottom: auto;
  left: 0;
  width: 100%;
  max-height: min(360px, 46vh);
  border-bottom: 0;
  border-radius: 10px 10px 0 0;
  box-shadow: none;
}

/* Ask / permission / approval: fused with the input bar (top cap only). */
.chat-input-shell.overlay-pickers.interaction-request-open :deep(.ask-user-list),
.chat-input-shell.overlay-pickers.interaction-request-open :deep(.path-permission-list),
.chat-input-shell.overlay-pickers.interaction-request-open :deep(.tool-approval-list) {
  position: relative;
  z-index: 1;
  right: 0;
  bottom: auto;
  left: 0;
  width: 100%;
  max-height: var(--interaction-picker-max-height, min(420px, 48vh));
  overflow-x: hidden;
  overflow-y: auto;
  overscroll-behavior: contain;
  margin: 0;
  /* Match .input-bar frame so fused sides read as one stroke. */
  border: 1px solid var(--peek-border);
  border-bottom: 0;
  border-radius: 14px 14px 0 0;
  background: var(--peek-interaction-fill, var(--peek-composer-fill, var(--peek-surface)));
  box-shadow: none;
}

.chat-input-shell.overlay-pickers.interaction-request-open :deep(.ask-user-list) {
  padding: 8px 10px 6px;
}

.chat-input-shell.overlay-pickers.interaction-request-open :deep(.ask-user-list .command-item) {
  border-radius: 8px;
}

.chat-input-shell.overlay-pickers.interaction-request-open
  :deep(.ask-user-list .picker-sticky-head),
.chat-input-shell.overlay-pickers.interaction-request-open :deep(.ask-user-list .picker-meta) {
  background: transparent;
}

.chat-input-shell.interaction-request-open.picker-open .input-bar {
  border-top-left-radius: 0;
  border-top-right-radius: 0;
  border-color: var(--peek-border);
  border-top-color: var(--peek-border);
}

.plan-mode-banner {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
  align-items: center;
  justify-content: space-between;
  margin: 0 0 8px;
  padding: 10px 12px;
  border: 1px solid color-mix(in srgb, var(--peek-accent, #5b8def) 35%, var(--peek-border));
  border-radius: 10px;
  background: color-mix(in srgb, var(--peek-accent, #5b8def) 12%, var(--peek-panel, transparent));
}

.plan-mode-copy {
  display: flex;
  gap: 8px;
  align-items: flex-start;
  min-width: 0;
  flex: 1 1 220px;
}

.plan-mode-icon {
  flex-shrink: 0;
  margin-top: 1px;
  color: var(--peek-accent, #5b8def);
}

.plan-mode-text {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.plan-mode-text strong {
  font-size: 12px;
  font-weight: 600;
  line-height: 1.3;
  color: var(--peek-fg, inherit);
}

.plan-mode-text span {
  font-size: 11px;
  line-height: 1.35;
  color: var(--peek-muted, color-mix(in srgb, currentColor 65%, transparent));
}

.plan-mode-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  justify-content: flex-end;
}

.plan-mode-btn {
  height: 28px;
  padding: 0 10px;
  border-radius: 7px;
  border: 1px solid var(--peek-border, color-mix(in srgb, currentColor 18%, transparent));
  background: transparent;
  color: inherit;
  font-size: 12px;
  font-weight: 500;
  cursor: pointer;
}

.plan-mode-btn:disabled {
  opacity: 0.55;
  cursor: default;
}

.plan-mode-btn.ghost:hover:not(:disabled) {
  background: color-mix(in srgb, currentColor 6%, transparent);
}

.plan-mode-btn.primary {
  border-color: color-mix(
    in srgb,
    var(--peek-accent, #5b8def) 50%,
    var(--peek-border, transparent)
  );
  background: color-mix(in srgb, var(--peek-accent, #5b8def) 22%, transparent);
}

.plan-mode-btn.primary:hover:not(:disabled) {
  background: color-mix(in srgb, var(--peek-accent, #5b8def) 32%, transparent);
}

.input-bar {
  box-sizing: border-box;
  flex: none;
  min-height: 82px;
  padding: 10px 10px 8px 12px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  overflow: visible;
  container-type: inline-size;
  container-name: composer;
}

.input-footer,
.input-footer-primary,
.input-footer-actions {
  display: flex;
  align-items: center;
}

.input-content {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  align-content: flex-start;
  gap: 2px 4px;
  width: 100%;
  min-width: 0;
  min-height: 28px;
  line-height: 26px;
  overflow-x: clip;
  overflow-y: visible;
  cursor: text;
}

.input-footer {
  width: 100%;
  min-height: 28px;
  justify-content: space-between;
  gap: 8px;
  padding-top: 1px;
}

.input-footer-primary {
  min-width: 0;
  gap: 4px;
  flex-wrap: nowrap;
}

.input-footer-actions {
  min-width: 0;
  gap: 6px;
  flex-wrap: nowrap;
  align-items: center;
}

.composer-model-controls {
  display: flex;
  flex: none;
  align-items: center;
  gap: 4px;
  min-width: 0;
}

.conversation-token-meta {
  display: inline-flex;
  align-items: baseline;
  gap: 5px;
  flex: none;
  min-width: 0;
  color: var(--peek-composer-meta-text, var(--peek-faint));
  font-family: var(--peek-font-sans);
  font-size: 10px;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
  user-select: none;
}

.conversation-token-sep {
  flex: none;
  opacity: 0.45;
}
.conversation-token-count,
.conversation-cache-hit {
  flex: none;
  color: inherit;
  font-size: inherit;
  font-variant-numeric: inherit;
  white-space: nowrap;
  user-select: none;
}

.chat-input {
  /* Fill leftover space on the current flex line so the empty region after
     typed text (and after chips) is still part of the focusable field. */
  flex: 1 1 6rem;
  display: block;
  box-sizing: border-box;
  width: 0;
  min-width: 4rem;
  max-width: 100%;
  height: 24px;
  margin: 0;
  padding: 0;
  border: 0;
  outline: none;
  background: transparent;
  color: var(--peek-composer-text, var(--peek-text));
  font-family: var(--peek-font-sans);
  font-size: 14px;
  line-height: 24px;
  caret-color: var(--peek-accent);
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  word-break: break-word;
  overflow-x: clip;
}

/* Empty field with no selection chip: take the full row for a usable placeholder. */
.input-content:not(.has-chips):not(.has-leading) .chat-input.is-empty {
  flex: 1 1 100%;
  min-width: 100%;
  width: auto;
}

.chat-input::placeholder {
  color: var(--peek-composer-placeholder, var(--peek-placeholder));
  transition:
    color 160ms ease,
    opacity 160ms ease;
}

.workbench-composer .input-bar {
  min-height: var(--workbench-composer-min-height, 100px);
  max-height: min(280px, 100%);
  padding: 13px 10px 9px;
  gap: 10px;
  overflow: hidden;
  border: 1px solid
    var(--peek-composer-border, color-mix(in srgb, var(--peek-text) 16%, transparent));
  border-radius: var(--peek-radius-composer, 20px);
  background: var(--peek-composer-fill);
  box-shadow: var(--peek-composer-shadow, none);
  transition: border-color var(--motion-fast, 110ms) var(--motion-ease-out, ease);
}

.workbench-composer :deep(.image-gen-toolbar),
.overlay-composer :deep(.image-gen-toolbar) {
  flex: none;
}

.workbench-composer .input-bar:focus-within {
  border-color: var(
    --peek-composer-border-focus,
    var(--peek-composer-border, color-mix(in srgb, var(--peek-text) 16%, transparent))
  );
  box-shadow: var(--peek-composer-shadow-focus, none);
}

.workbench-composer {
  --composer-line-height: 24px;
  --composer-control-size: 28px;
}

.workbench-composer .input-content {
  flex: 1 1 auto;
  padding-inline: 3px;
  min-height: 28px;
  max-height: min(calc(var(--composer-line-height) * 8), 34vh);
  align-items: flex-start;
  overflow-x: clip;
  overflow-y: auto;
  overscroll-behavior: contain;
  scrollbar-gutter: stable;
}

.chat-input-shell.overlay-composer {
  --composer-line-height: 24px;
  --composer-max-lines: 4;
  --composer-max-height: calc(var(--composer-line-height) * var(--composer-max-lines));
  --peek-control-icon: 28px;
}

.chat-input-shell.overlay-composer .input-bar {
  flex-direction: row;
  align-items: center;
  min-height: 56px;
  padding: 8px 10px 8px 16px;
  gap: 8px;
  box-sizing: border-box;
}

/* Attachments need a stacked layout; keep text + actions on one row below. */
.overlay-composer .input-bar.has-images,
.overlay-composer .input-bar:has(.composer-reply),
.overlay-composer .input-bar:has(.input-files) {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: center;
  column-gap: 8px;
  row-gap: 8px;
  min-height: 0;
  padding: 10px 10px 8px 14px;
}

.overlay-composer .input-bar.has-images > .composer-body > .input-images,
.overlay-composer .input-bar:has(.input-files) > .composer-body > .input-files,
.overlay-composer .input-bar.has-images > .composer-body > :deep(.image-gen-toolbar),
.overlay-composer .input-bar:has(.input-files) > .composer-body > :deep(.image-gen-toolbar) {
  grid-column: 1 / -1;
  width: auto;
  max-width: 100%;
}

.overlay-composer .input-bar.has-images > .composer-body > .input-content,
.overlay-composer .input-bar:has(.input-files) > .composer-body > .input-content {
  grid-column: 1;
  width: auto;
  min-height: 28px;
  max-height: var(--composer-max-height);
}

.overlay-composer .input-bar.has-images > .input-footer,
.overlay-composer .input-bar:has(.input-files) > .input-footer {
  grid-column: 2;
  width: auto;
  min-height: 28px;
  align-self: center;
}

.overlay-composer .input-bar:has(.is-multiline) {
  align-items: flex-end;
}

.overlay-composer .input-content {
  align-items: center;
  align-content: center;
  flex: 1 1 auto;
  width: auto;
  min-width: 0;
  min-height: 28px;
  max-height: var(--composer-max-height);
  overflow: visible;
  line-height: var(--composer-line-height);
}

.overlay-composer .input-content:has(.is-multiline) {
  align-items: flex-start;
  align-content: flex-start;
}

.overlay-composer .input-footer {
  width: auto;
  flex: none;
  min-height: 28px;
  padding-top: 0;
  gap: 6px;
}

.overlay-composer .input-footer-primary {
  gap: 2px;
}

.overlay-composer .input-footer-actions {
  gap: 4px;
}

.overlay-composer .composer-editable,
.overlay-composer .composer-textarea {
  min-height: var(--composer-line-height);
  height: auto;
  max-height: var(--composer-max-height);
  overflow-x: clip;
  overflow-y: hidden;
  align-self: center;
  font-size: 15px;
  line-height: var(--composer-line-height);
}

.overlay-composer .composer-textarea.is-multiline,
.overlay-composer .composer-editable.is-multiline {
  align-self: flex-start;
}

.workbench-composer .composer-textarea,
.workbench-composer .composer-editable.composer-textarea {
  flex: 1 1 6rem;
  display: block;
  box-sizing: border-box;
  /* width:0 + flex-grow fills the remainder of the line (clickable empty zone). */
  width: 0;
  min-width: 4rem;
  max-width: 100%;
  min-height: var(--composer-line-height);
  height: auto;
  max-height: calc(var(--composer-line-height) * 8);
  margin: 0;
  padding: 0;
  overflow-x: clip;
  overflow-y: auto;
  resize: none;
  font-size: 14px;
  line-height: 24px;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  word-break: break-word;
  field-sizing: fixed;
  align-self: center;
}

/* Multi-line input takes the full row; selection chip stays inline beside the field. */
.input-content .composer-textarea.is-multiline,
.input-content .composer-editable.is-multiline {
  flex: 1 1 100%;
  min-width: 100%;
  width: auto;
  field-sizing: fixed;
}

.input-content:not(.has-leading) .composer-textarea.is-empty,
.input-content:not(.has-leading) .composer-editable.is-empty {
  flex: 1 1 100%;
  min-width: 100%;
  width: auto;
  field-sizing: fixed;
}

.workbench-composer .input-footer {
  flex: none;
  min-height: 32px;
  align-items: center;
  padding-top: 0;
  margin-top: auto;
}

.workbench-composer .input-footer-primary {
  flex: 1 1 auto;
  gap: 4px;
  flex-wrap: wrap;
  overflow: visible;
}

.workbench-composer .input-footer-actions {
  flex: none;
  gap: 7px;
  margin-inline-start: auto;
}

@container composer (min-width: 601px) {
  .workbench-composer .composer-model-controls {
    gap: 0;
  }

  .workbench-composer .model-slot .footer-chip {
    padding-right: 4px;
  }

  .workbench-composer .thinking-slot .footer-chip {
    padding-inline: 4px;
  }
}

.workbench-composer .footer-chip {
  height: var(--composer-control-size);
  padding-inline: 7px;
  font-size: 13px;
}

.workbench-composer .model-badge {
  max-width: 164px;
}

.workbench-composer.overlay-pickers :deep(.command-list) {
  right: 12px;
  bottom: calc(100% + 8px);
  left: 12px;
  width: auto;
  max-height: none;
  padding: 6px;
  overflow: hidden;
  border: 1px solid color-mix(in srgb, var(--peek-text) 12%, transparent);
  border-radius: 12px;
  background: var(--peek-surface);
  box-shadow: 0 10px 28px color-mix(in srgb, #000 16%, transparent);
}

.workbench-composer.overlay-pickers :deep(.file-suggestion-list),
.workbench-composer.overlay-pickers :deep(.hash-suggestion-list) {
  bottom: calc(100% + 6px);
  max-height: min(320px, 42vh);
  border-bottom: 1px solid color-mix(in srgb, var(--peek-text) 7%, transparent);
  border-radius: 10px;
  box-shadow: 0 10px 28px color-mix(in srgb, #000 14%, transparent);
}

.workbench-composer.overlay-pickers.attach-panel-open :deep(.attach-resource-panel) {
  position: absolute;
  right: 0;
  bottom: calc(100% + 8px);
  left: 0;
  width: auto;
  max-height: min(340px, 44vh);
  overflow-x: hidden;
  overflow-y: auto;
  border: 1px solid color-mix(in srgb, var(--peek-text) 12%, transparent);
  border-radius: 14px;
  background: var(--peek-surface);
  box-shadow: 0 10px 28px color-mix(in srgb, #000 16%, transparent);
}

/* Interaction requests: fused top cap above the composer (in-flow). */
.workbench-composer.overlay-pickers.interaction-request-open :deep(.ask-user-list),
.workbench-composer.overlay-pickers.interaction-request-open :deep(.path-permission-list),
.workbench-composer.overlay-pickers.interaction-request-open :deep(.tool-approval-list) {
  right: 0;
  left: 0;
  width: 100%;
  max-height: var(--interaction-picker-max-height, min(420px, 48vh));
  margin: 0;
  /* Same stroke as .workbench-composer .input-bar */
  border: 1px solid
    var(--peek-composer-border, color-mix(in srgb, var(--peek-text) 16%, transparent));
  border-bottom: 0;
  border-radius: var(--peek-radius-composer, 20px) var(--peek-radius-composer, 20px) 0 0;
  background: var(--peek-interaction-fill, var(--peek-composer-fill, var(--peek-surface)));
  box-shadow: none;
}

.workbench-composer.overlay-pickers.interaction-request-open :deep(.ask-user-list) {
  padding: 8px 10px 6px;
}

.workbench-composer.overlay-pickers :deep(.ask-user-list .picker-sticky-head),
.workbench-composer.overlay-pickers :deep(.ask-user-list .picker-meta) {
  background: transparent;
}

.workbench-composer.picker-open:not(.file-suggestion-open):not(.hash-suggestion-open):not(
    .command-suggestion-open
  ):not(.attach-panel-open)
  .input-bar {
  border-color: var(--peek-composer-border);
  border-top-color: transparent;
  border-radius: 0 0 var(--peek-radius-composer, 20px) var(--peek-radius-composer, 20px);
  box-shadow: none;
}

.workbench-composer.attach-panel-open.picker-open .input-bar {
  border-color: var(--peek-composer-border);
  border-radius: var(--peek-radius-composer, 20px);
}

.workbench-composer.interaction-request-open.picker-open .input-bar {
  border-top-left-radius: 0;
  border-top-right-radius: 0;
  /* Keep outer frame continuous; middle seam uses the same stroke. */
  border-color: var(--peek-composer-border);
}

.workbench-composer.overlay-pickers :deep(.command-item) {
  border-radius: 6px;
}

.workbench-composer.interaction-request-open.overlay-pickers :deep(.ask-user-list .command-item) {
  border-radius: 8px;
}

.workbench-composer.overlay-pickers :deep(.command-item.active) {
  background: color-mix(in srgb, var(--peek-accent) 10%, var(--peek-surface));
}

.workbench-composer.overlay-pickers :deep(.command-item.current:not(.active)) {
  background: transparent;
}

.workbench-composer.chip-picker-open :deep(.command-list) {
  position: absolute;
  z-index: 40;
  right: auto;
  bottom: var(--chip-picker-bottom);
  left: var(--chip-picker-left);
  width: min(var(--chip-picker-width), calc(100% - 16px));
  max-height: min(280px, calc(100vh - 32px));
  padding: 5px;
  overflow-y: auto;
  border: 1px solid color-mix(in srgb, var(--peek-text) 12%, transparent);
  border-radius: 8px;
  background: var(--peek-surface);
  box-shadow: 0 12px 30px color-mix(in srgb, #000 20%, transparent);
}

.workbench-composer.chip-picker-open :deep(.image-gen-settings-panel) {
  max-height: none;
  overflow: hidden;
  padding: 14px 14px 12px;
  border-radius: 14px;
}

/* Keep compact width even after chip-picker-open is removed on close,
   otherwise the leaving panel inherits the fused full-span list styles. */
.workbench-composer.overlay-pickers :deep(.thinking-effort-panel.command-list),
.workbench-composer :deep(.thinking-effort-panel.command-list) {
  position: absolute;
  z-index: 40;
  right: auto;
  bottom: var(--chip-picker-bottom, 42px);
  left: var(--chip-picker-left, 8px);
  width: min(var(--chip-picker-width, 280px), calc(100% - 16px));
  max-width: none;
  max-height: none;
  padding: 16px 18px 18px;
  overflow: hidden;
  border: 1px solid color-mix(in srgb, var(--peek-text) 12%, transparent);
  border-radius: 12px;
  background: var(--peek-surface);
  box-shadow: 0 12px 30px color-mix(in srgb, #000 20%, transparent);
}

/* The overlay keeps its compact, composer-attached picker independent from
   the anchored workbench menus. Input mode stays in normal document flow so
   the native Alt+Alt window can grow upward around the list. */
.overlay-composer :deep(.model-picker-list) {
  --command-list-visible-rows: 8;
  max-height: min(
    calc(
      var(--command-row-height) * var(--command-list-visible-rows) + var(--command-list-padding) +
        34px
    ),
    72vh
  );
}

.overlay-composer.overlay-pickers.chip-picker-open :deep(.command-list) {
  position: relative;
  right: auto;
  bottom: auto;
  left: auto;
  width: 100%;
  padding: 4px 0;
  border: 1px solid var(--peek-border);
  border-bottom: 0;
  border-radius: 8px 8px 0 0;
  background: var(--peek-list-bg);
  box-shadow: none;
}

.overlay-composer.overlay-pickers.chip-picker-open :deep(.image-gen-settings-panel) {
  margin: 0 0 8px;
  padding: 14px 14px 12px;
  border: 1px solid var(--peek-border);
  border-radius: 14px;
  background: var(--peek-surface);
}

.chat-input-shell.overlay-composer.overlay-pickers :deep(.thinking-effort-panel.command-list) {
  position: relative;
  z-index: 1;
  right: auto;
  bottom: auto;
  left: auto;
  width: min(var(--chip-picker-width, 220px), calc(100% - 16px));
  max-width: 240px;
  flex: none;
  align-self: flex-start;
  margin: 0 8px 6px;
  padding: 10px 12px 12px;
  overflow: hidden;
  border: 1px solid var(--peek-border);
  border-radius: 8px;
  background: var(--peek-surface);
  box-shadow: none;
}

.overlay-composer.overlay-pickers.interaction-request-open :deep(.ask-user-list),
.overlay-composer.overlay-pickers.interaction-request-open :deep(.path-permission-list),
.overlay-composer.overlay-pickers.interaction-request-open :deep(.tool-approval-list) {
  margin: 0;
  border: 1px solid var(--peek-border);
  border-bottom: 0;
  border-radius: 14px 14px 0 0;
  background: var(--peek-interaction-fill, var(--peek-composer-fill, var(--peek-surface)));
}

.overlay-composer.overlay-pickers.interaction-request-open :deep(.ask-user-list) {
  padding: 8px 10px 6px;
}

.overlay-composer.overlay-pickers :deep(.ask-user-list .picker-sticky-head),
.overlay-composer.overlay-pickers :deep(.ask-user-list .picker-meta) {
  background: transparent;
}

.overlay-composer.interaction-request-open.picker-open .input-bar {
  border-top-left-radius: 0;
  border-top-right-radius: 0;
  border-color: var(--peek-border);
  border-top-color: var(--peek-border);
}

.overlay-composer.interaction-request-open.overlay-pickers :deep(.ask-user-list .command-item) {
  border-radius: 8px;
}

@media (max-width: 760px) {
  .workbench-composer .model-name {
    max-width: 88px;
  }
}

@media (max-height: 700px) {
  .workbench-composer .input-bar {
    min-height: 88px;
    padding: 9px 10px 7px;
  }
  .workbench-composer .input-content {
    min-height: 30px;
  }
  .workbench-composer .composer-textarea {
    min-height: 28px;
    max-height: 64px;
  }
}

@media (max-height: 420px) {
  .workbench-composer .input-bar {
    min-height: 76px;
    padding: 7px 10px 6px;
    gap: 5px;
  }
  .workbench-composer .input-content {
    min-height: 24px;
  }
  .workbench-composer .composer-textarea {
    min-height: 24px;
    max-height: 44px;
    line-height: 20px;
  }
  .workbench-composer .input-footer {
    min-height: 28px;
    padding-top: 0;
  }
}

.model-picker {
  flex: none;
  min-width: 0;
}

/* "model · tier" suffix inside the model chip */
.model-tier {
  flex: none;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  color: var(--peek-composer-chip-text, var(--peek-muted));
  font-size: 12px;
  line-height: 16px;
  white-space: nowrap;
}

.model-tier-sep {
  opacity: 0.6;
}

.approval-slot {
  flex: none;
  min-width: 0;
}

.approval-slot.dormant {
  display: none;
}

.footer-chip-icon-slot {
  flex: none;
  width: 13px;
  height: 13px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

/* Shared ghost-chip language for footer controls */
.footer-chip {
  height: var(--peek-control-icon, 28px);
  border: 0;
  border-radius: var(--peek-composer-chip-radius, var(--peek-radius-md, 8px));
  background: var(--peek-composer-chip-bg, transparent);
  color: var(--peek-composer-chip-text, var(--peek-muted));
  box-shadow: var(--peek-composer-chip-shadow, none);
  font-family: var(--peek-font-sans);
  font-size: var(--peek-font-xs, 12px);
  font-weight: 500;
  letter-spacing: 0.01em;
  line-height: 1.2;
  transition:
    color var(--motion-fast, 110ms) ease,
    background-color var(--motion-fast, 110ms) ease,
    box-shadow var(--motion-fast, 110ms) ease,
    opacity var(--motion-fast, 110ms) ease;
}

.footer-chip:hover:not(:disabled),
.footer-chip:focus-visible {
  color: var(--peek-composer-chip-hover-text, var(--peek-text));
  background: var(--peek-composer-chip-bg, transparent);
  border: 0;
  box-shadow: var(--peek-composer-chip-shadow, none);
  outline: none;
}

.footer-chip:active:not(:disabled) {
  color: var(--peek-composer-chip-hover-text, var(--peek-text));
  background: var(--peek-composer-chip-bg, transparent);
}

.footer-chip-icon {
  flex: none;
  opacity: 0.78;
  transition:
    opacity 140ms ease,
    color 140ms ease;
}

.footer-chip:hover .footer-chip-icon,
.footer-chip.open .footer-chip-icon,
.footer-chip.active .footer-chip-icon {
  opacity: 1;
}

.footer-chip.active,
.footer-chip.open {
  color: var(--peek-composer-chip-hover-text, var(--peek-text));
  background: var(--peek-composer-chip-bg, transparent);
  border: 0;
  box-shadow: var(--peek-composer-chip-shadow, none);
}

.footer-chip.is-full-approve,
.footer-chip.is-full-approve:hover:not(:disabled),
.footer-chip.is-full-approve.open,
.footer-chip.is-full-approve:focus-visible {
  color: var(--peek-composer-full-access-text, var(--peek-danger, #ef4444));
}

.footer-chip.is-full-approve .footer-chip-icon,
.footer-chip.is-full-approve:hover .footer-chip-icon,
.footer-chip.is-full-approve.open .footer-chip-icon {
  color: var(--peek-composer-full-access-text, var(--peek-danger, #ef4444));
  opacity: 1;
}

.footer-chip-icon-only {
  width: 26px;
  padding: 0;
  justify-content: center;
  max-width: none;
}

@container composer (max-width: 600px) {
  .workbench-composer .model-picker:not(.thinking-slot) .model-name,
  .workbench-composer .model-picker:not(.thinking-slot) .model-tier,
  .workbench-composer .model-picker:not(.thinking-slot) .model-chevron {
    display: none;
  }
  .workbench-composer .model-picker:not(.thinking-slot) .footer-chip {
    width: var(--composer-control-size);
    max-width: none;
    padding: 0;
    justify-content: center;
    gap: 0;
  }
  .workbench-composer .thinking-slot .footer-chip {
    width: auto;
    max-width: none;
    padding-inline: 4px;
  }
}

@container composer (max-width: 420px) {
  .workbench-composer .input-footer {
    flex-wrap: wrap;
    row-gap: 4px;
  }

  .workbench-composer .input-footer-actions {
    max-width: 100%;
    flex-wrap: wrap;
  }

  .workbench-composer .conversation-token-meta {
    display: none;
  }
}

.overlay-composer .footer-chip .model-name,
.overlay-composer .footer-chip .model-tier,
.overlay-composer .footer-chip .model-chevron,
.overlay-composer .workspace-name {
  display: none;
}

.overlay-composer .footer-chip,
.overlay-composer .model-badge {
  display: inline-flex;
  align-items: center;
  width: var(--peek-control-icon, 26px);
  height: var(--peek-control-icon, 26px);
  max-width: none;
  padding: 0;
  justify-content: center;
  gap: 0;
}

.overlay-composer .workspace-control {
  width: var(--peek-control-icon, 26px);
  height: var(--peek-control-icon, 26px);
  max-width: none;
}

.overlay-composer .send-btn {
  width: 28px;
  height: 28px;
}

.overlay-composer .send-btn svg {
  display: block;
  width: 16px;
  height: 16px;
}

.overlay-composer .workspace-btn {
  width: 100%;
  height: 100%;
  padding: 0;
  justify-content: center;
  gap: 0;
}

.workspace-control {
  position: relative;
  flex: none;
  height: 26px;
  max-width: 108px;
  min-width: 0;
  display: inline-flex;
  align-items: center;
  border-radius: 6px;
  background: transparent;
  color: var(--peek-muted);
  transition:
    background 120ms ease,
    color 120ms ease;
}

.input-bar.drag-over {
  outline: 1px dashed color-mix(in srgb, var(--peek-accent) 55%, transparent);
  outline-offset: -2px;
}

.input-files {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  width: 100%;
  max-height: 64px;
  overflow-x: hidden;
  overflow-y: auto;
  padding: 0;
}

.file-chip {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  max-width: min(220px, 100%);
  height: var(--peek-control-icon, 28px);
  padding: 0 4px 0 8px;
  border: 1px solid var(--peek-border);
  border-radius: var(--peek-radius-sm, 6px);
  background: color-mix(in srgb, var(--peek-input-bg) 72%, var(--peek-surface));
  color: var(--peek-text);
  font-size: 12px;
  line-height: 18px;
  transition:
    border-color 120ms ease,
    background 120ms ease,
    opacity 120ms ease;
}

.file-chip:hover {
  border-color: color-mix(in srgb, var(--peek-accent) 28%, var(--peek-border));
  background: color-mix(in srgb, var(--peek-accent) 8%, var(--peek-input-bg));
}

.file-chip.skipped {
  opacity: 0.55;
}

.file-chip-icon {
  flex: none;
  color: var(--peek-muted);
}

.file-chip-icon-img {
  flex: none;
  width: 14px;
  height: 14px;
  object-fit: contain;
  display: block;
}

.file-chip-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: 500;
  letter-spacing: 0.01em;
  line-height: 18px;
  padding: 1px 0;
}

.file-chip-remove {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 18px;
  height: 18px;
  margin: 0;
  padding: 0;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--peek-muted);
  cursor: pointer;
  opacity: 0.55;
  transition:
    opacity 120ms ease,
    background 120ms ease,
    color 120ms ease;
}

.file-chip:hover .file-chip-remove {
  opacity: 0.9;
}

.file-chip-remove:hover {
  opacity: 1;
  color: var(--peek-text);
  background: color-mix(in srgb, var(--peek-muted) 16%, transparent);
}

.composer-reply {
  display: flex;
  align-items: center;
  gap: 8px;
  grid-column: 1 / -1;
  flex: none;
  width: 100%;
  min-width: 0;
  min-height: 28px;
  box-sizing: border-box;
  border: 1px solid var(--peek-border);
  border-radius: 10px;
  padding: 1px 3px 1px 10px;
  color: var(--peek-muted);
  font-size: 13px;
  line-height: 1.4;
}
.composer-reply span {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.composer-reply button {
  display: grid;
  place-items: center;
  flex: none;
  width: 24px;
  height: 24px;
  border-radius: 7px;
  color: inherit;
  cursor: pointer;
}
.composer-reply button:hover,
.composer-reply button:focus-visible {
  background: color-mix(in srgb, var(--peek-text) 7%, transparent);
  color: var(--peek-text);
}
.selection-tag {
  display: inline-flex;
  flex: 0 0 auto;
  align-items: center;
  align-self: center;
  height: 22px;
  margin: 0;
  padding: 0 8px;
  border: 1px solid color-mix(in srgb, var(--peek-accent) 28%, var(--peek-border));
  border-radius: 6px;
  background: color-mix(in srgb, var(--peek-accent) 10%, transparent);
  color: var(--peek-accent);
  font-size: 12px;
  font-weight: 550;
  line-height: 22px;
  white-space: nowrap;
  vertical-align: middle;
}

.workspace-control:hover {
  background: color-mix(in srgb, var(--peek-accent) 12%, transparent);
  color: var(--peek-text);
}

.workspace-control.active {
  color: var(--peek-muted);
}

.workspace-btn {
  min-width: 0;
  max-width: 100%;
  height: 26px;
  border: 0;
  border-radius: inherit;
  background: transparent;
  color: inherit;
  padding: 0 6px;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  overflow: hidden;
}

.workspace-name {
  min-width: 0;
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 11px;
  font-weight: 500;
  line-height: 16px;
}

.workspace-exit-btn {
  position: absolute;
  top: -6px;
  right: -6px;
  z-index: 2;
  width: 17px;
  height: 17px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: 1px solid var(--peek-border);
  border-radius: 50%;
  background: var(--peek-surface);
  color: var(--peek-muted);
  cursor: pointer;
  opacity: 0;
  pointer-events: none;
  transform: scale(0.72);
  transition:
    background 120ms ease,
    border-color 120ms ease,
    color 120ms ease,
    opacity 120ms ease,
    transform 120ms ease;
}

.workspace-control:hover .workspace-exit-btn,
.workspace-control:focus-within .workspace-exit-btn {
  opacity: 1;
  pointer-events: auto;
  transform: scale(1);
}

.workspace-exit-btn:hover {
  border-color: var(--destructive);
  background: var(--destructive);
  color: white;
}

.model-badge {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  max-width: 148px;
  min-width: 0;
  margin: 0;
  padding: 0 7px;
  user-select: none;
  cursor: pointer;
  appearance: none;
}

/* Eliminate the inline-button baseline gap inside each footer slot. */
.input-footer .model-picker {
  display: flex;
  align-items: center;
}
.input-footer .model-badge {
  justify-content: center;
  vertical-align: middle;
}
.input-footer .footer-chip-icon-slot {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex: none;
  line-height: 1;
}
.overlay-composer.inline-composer .footer-chip-icon-slot {
  width: 16px;
  height: 16px;
}
.input-footer .model-name {
  display: block;
  line-height: 1.5;
  padding-block: 1px;
}

.model-badge > svg,
.model-badge .footer-chip-icon {
  flex: none;
}

.model-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  line-height: 16px;
  animation: model-name-fade 160ms ease;
}

@keyframes model-name-fade {
  from {
    opacity: 0.45;
  }
  to {
    opacity: 1;
  }
}

.model-badge.confirm {
  color: var(--peek-text);
  background: transparent;
  border: 0;
  box-shadow: none;
}

.model-chevron {
  flex: none;
  opacity: 0.45;
  transition:
    transform 160ms ease,
    opacity 140ms ease;
}

.model-badge:hover .model-chevron,
.model-badge.open .model-chevron {
  opacity: 0.8;
}

.model-badge.open .model-chevron {
  transform: rotate(180deg);
}

.model-badge:hover,
.model-badge.open,
.model-badge:focus-visible {
  color: var(--peek-composer-chip-hover-text, var(--peek-text));
  background: color-mix(in srgb, var(--peek-text) 6%, var(--peek-composer-chip-bg, transparent));
  border: 0;
  box-shadow: var(--peek-composer-chip-shadow, none);
  outline: none;
}

.input-footer .footer-chip.open {
  border-radius: var(--peek-composer-chip-radius, var(--peek-radius-md, 8px));
  background: color-mix(in srgb, var(--peek-accent) 10%, var(--peek-surface));
}

.input-footer .footer-chip:focus-visible {
  outline: 2px solid color-mix(in srgb, var(--peek-accent) 45%, transparent);
  outline-offset: 2px;
}

.context-label {
  flex: none;
  height: 26px;
  display: inline-flex;
  align-items: center;
  padding: 0 7px;
  border-radius: var(--peek-composer-chip-radius, 7px);
  background: color-mix(in srgb, var(--peek-text) 4%, var(--peek-composer-chip-bg, transparent));
  color: var(--peek-composer-chip-text, var(--peek-muted));
  font-family: var(--peek-font-sans);
  font-size: 10px;
  font-weight: 500;
  letter-spacing: 0.02em;
  line-height: 16px;
  user-select: none;
}

.send-btn {
  flex: none;
  width: 26px;
  height: 26px;
  border: 0;
  border-radius: var(--peek-send-radius, 50%);
  background: var(--peek-send-bg);
  color: var(--peek-send-fg);
  box-shadow: var(--peek-send-shadow, none);
  padding: 0;
  cursor: default;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  transform: translateZ(0);
  transition:
    background 120ms ease,
    color 120ms ease,
    box-shadow 120ms ease,
    transform 140ms cubic-bezier(0.22, 1, 0.36, 1);
}

.attach-trigger-btn {
  flex: none;
  width: 26px;
  height: 26px;
  border: 0;
  border-radius: var(--peek-composer-chip-radius, 0);
  background: var(--peek-composer-chip-bg, transparent);
  color: var(--peek-composer-chip-text, var(--peek-muted));
  box-shadow: var(--peek-composer-chip-shadow, none);
  padding: 0;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  transition: color var(--motion-fast, 110ms) ease;
}

.attach-trigger-btn:hover {
  color: var(--peek-composer-chip-hover-text, var(--peek-text));
}

.attach-trigger-btn:active {
  color: var(--peek-composer-chip-text, var(--peek-muted));
}

.attach-trigger-btn.open {
  color: var(--peek-composer-chip-hover-text, var(--peek-text));
}

.attach-trigger-btn:focus-visible {
  outline: 2px solid var(--peek-focus);
  outline-offset: 2px;
}

.send-btn svg {
  width: 18px;
  height: 18px;
}
.send-btn:focus-visible {
  outline: 2px solid var(--peek-accent);
  outline-offset: 3px;
}

.send-btn.active {
  background: var(--peek-send-active-bg);
  color: var(--peek-send-active-fg);
  cursor: pointer;
}

/* Stop: same high-contrast disc as the active send button, holding a solid rounded square. */
.send-btn.pause {
  background: var(--peek-send-active-bg);
  color: var(--peek-send-active-fg);
  cursor: pointer;
}

.workbench-composer .send-btn {
  width: 32px;
  height: 32px;
}

.workbench-composer .send-btn svg {
  width: 16px;
  height: 16px;
}

.workbench-composer .attach-trigger-btn {
  width: var(--composer-control-size);
  height: var(--composer-control-size);
  transition:
    background-color var(--motion-fast, 110ms) ease,
    color var(--motion-fast, 110ms) ease;
}

.workbench-composer .attach-trigger-btn:hover,
.workbench-composer .attach-trigger-btn.open {
  background: color-mix(in srgb, var(--peek-text) 6%, var(--peek-composer-chip-bg, transparent));
}

.workbench-composer .send-btn:disabled {
  opacity: 1;
}

.send-btn:disabled:not(.pause) {
  opacity: 0.45;
  cursor: default;
  transform: none;
}

.send-btn.active:hover:not(:disabled),
.send-btn.pause:hover:not(:disabled) {
  transform: scale(1.03);
}

.send-btn.active:active:not(:disabled),
.send-btn.pause:active:not(:disabled) {
  transform: scale(0.97);
}

@media (prefers-reduced-motion: reduce) {
  .send-btn,
  .send-btn.active:hover:not(:disabled),
  .send-btn.pause:hover:not(:disabled),
  .send-btn.active:active:not(:disabled),
  .send-btn.pause:active:not(:disabled) {
    transition: none;
    transform: none;
  }
}
</style>
<style>
/* Image thumbnail area in input bar */
.input-images {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin: 0;
  width: 100%;
  padding: 1px 0 2px;
  max-height: 84px;
  overflow-y: auto;
}

.overlay-composer .input-images {
  width: auto;
  max-width: 100%;
  padding: 0;
  max-height: 64px;
}

.overlay-composer .image-thumb-container {
  width: 44px;
  height: 44px;
  border-radius: 9px;
}

.image-thumb-container {
  position: relative;
  flex: none;
  width: 52px;
  height: 52px;
  border-radius: 10px;
  overflow: hidden;
  border: 1px solid var(--peek-border);
  background: color-mix(in srgb, var(--peek-surface) 70%, transparent);
  /* WebView2: force content to clip to radius */
  transform: translateZ(0);
  transition: border-color 140ms ease;
}

.image-thumb-container:hover {
  border-color: color-mix(in srgb, var(--peek-accent) 55%, var(--peek-border));
}

.image-thumb {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: cover;
  border-radius: inherit;
  cursor: zoom-in;
}

.image-remove-btn {
  position: absolute;
  top: 2px;
  right: 2px;
  width: 15px;
  height: 15px;
  border-radius: 50%;
  background: rgba(0, 0, 0, 0.55);
  color: #fff;
  display: flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  border: none;
  padding: 0;
  opacity: 0.8;
  transition:
    opacity 120ms ease,
    background 120ms ease;
}

.image-thumb-container:hover .image-remove-btn {
  opacity: 1;
  background: rgba(0, 0, 0, 0.75);
}

.image-remove-btn:hover {
  background: rgba(239, 68, 68, 0.9) !important; /* soft red on hover */
}
</style>
