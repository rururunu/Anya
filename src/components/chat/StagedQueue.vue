<script setup lang="ts">
/** 输入栏上方的排队消息。 */
import { CornerDownRight, Ellipsis, ListEnd, Pencil, Trash2 } from "@lucide/vue";
import { PopoverContent, PopoverPortal, PopoverRoot, PopoverTrigger } from "reka-ui";
import { ref, watch } from "vue";
import { tr } from "@/services/i18n";
import { useSettingStore } from "@/stores/setting";

const props = defineProps<{
  messages: string[];
}>();

const emit = defineEmits<{
  guide: [index: number];
  edit: [index: number];
  remove: [index: number];
}>();

const settingStore = useSettingStore();
const menuIndex = ref<number | null>(null);
const expandedIndex = ref<number | null>(null);

// Remote snapshots only contain text. A duplicate cannot be tracked safely across updates.
watch(
  () => [...props.messages],
  (next, previous) => {
    if (next.length === previous.length && next.every((text, i) => text === previous[i])) return;
    for (const selected of [menuIndex, expandedIndex]) {
      if (selected.value === null) continue;
      const text = previous[selected.value];
      if (text === undefined || previous.indexOf(text) !== previous.lastIndexOf(text)) {
        selected.value = null;
        continue;
      }
      const index = next.indexOf(text);
      selected.value = index >= 0 && index === next.lastIndexOf(text) ? index : null;
    }
  },
);

function setMenu(index: number, open: boolean) {
  menuIndex.value = open ? index : menuIndex.value === index ? null : menuIndex.value;
}

function editQueued(index: number) {
  menuIndex.value = null;
  emit("edit", index);
}
</script>

<template>
  <div class="staged-queue" data-tauri-drag-region="false">
    <div class="staged-list peek-scrollbar" role="list">
      <div
        v-for="(message, index) in messages"
        :key="messages.indexOf(message) === messages.lastIndexOf(message) ? message : index"
        class="staged-item"
        role="listitem"
      >
        <ListEnd :size="14" :stroke-width="1.75" class="staged-item-icon" aria-hidden="true" />
        <button
          type="button"
          class="staged-item-text"
          :title="message"
          :aria-expanded="expandedIndex === index"
          @click="expandedIndex = expandedIndex === index ? null : index"
        >
          {{ message }}
        </button>
        <span class="staged-item-actions">
          <button
            type="button"
            class="staged-btn staged-btn-steer"
            :aria-label="tr(settingStore.language, 'queuedSteer')"
            :title="tr(settingStore.language, 'queuedGuide')"
            @click="emit('guide', index)"
          >
            <CornerDownRight :size="14" :stroke-width="1.75" aria-hidden="true" />
            <span>{{ tr(settingStore.language, "queuedSteer") }}</span>
          </button>
          <button
            type="button"
            class="staged-btn"
            :title="tr(settingStore.language, 'queuedDelete')"
            :aria-label="tr(settingStore.language, 'queuedDelete')"
            @click="emit('remove', index)"
          >
            <Trash2 :size="14" :stroke-width="1.75" aria-hidden="true" />
          </button>
          <PopoverRoot :open="menuIndex === index" @update:open="setMenu(index, $event)">
            <PopoverTrigger as-child>
              <button
                type="button"
                class="staged-btn"
                :title="tr(settingStore.language, 'queuedMore')"
                :aria-label="tr(settingStore.language, 'queuedMore')"
                aria-haspopup="menu"
              >
                <Ellipsis :size="15" :stroke-width="1.75" aria-hidden="true" />
              </button>
            </PopoverTrigger>
            <PopoverPortal>
              <PopoverContent
                class="staged-more-menu"
                side="top"
                align="end"
                :side-offset="6"
                :collision-padding="8"
              >
                <button
                  type="button"
                  class="staged-more-item"
                  role="menuitem"
                  @click="editQueued(index)"
                >
                  <Pencil :size="14" :stroke-width="1.75" aria-hidden="true" />
                  <span>{{ tr(settingStore.language, "queuedEdit") }}</span>
                </button>
              </PopoverContent>
            </PopoverPortal>
          </PopoverRoot>
        </span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.staged-queue {
  container-type: inline-size;
  box-sizing: border-box;
  pointer-events: auto;
  padding-bottom: 6px;
  overflow: hidden;
  border: 1px solid color-mix(in srgb, var(--peek-text) 8%, transparent);
  border-bottom: 0;
  border-radius: 16px 16px 0 0;
  background: var(--peek-composer-fill, var(--peek-surface));
}
.staged-list {
  max-height: 180px;
  overflow-y: auto;
  overscroll-behavior: contain;
}
.staged-item {
  box-sizing: border-box;
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 36px;
  padding: 3px clamp(6px, 3%, 18px) 3px 12px;
  color: var(--peek-text);
}
.staged-item:hover {
  background: color-mix(in srgb, var(--peek-text) 5%, transparent);
}
.staged-item-icon {
  flex: none;
  color: color-mix(in srgb, var(--peek-text) 38%, transparent);
}
.staged-item-text {
  background: transparent;
  border: 0;
  padding: 0;
  font: inherit;
  color: inherit;
  text-align: start;
  cursor: pointer;
  min-width: 0;
  flex: 1;
  overflow: hidden;
  font-size: 14px;
  line-height: 20px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.staged-item-text[aria-expanded="true"] {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  user-select: text;
  padding-block: 4px;
}
.staged-item:has([aria-expanded="true"].staged-item-text) {
  align-items: flex-start;
}
.staged-item:has(.staged-item-text[aria-expanded="true"]) .staged-item-icon {
  margin-top: 7px;
}
.staged-item-actions {
  flex: none;
  display: inline-flex;
  align-items: center;
  gap: 2px;
}
.staged-btn {
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 28px;
  min-width: 28px;
  padding: 0;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--peek-muted);
  cursor: pointer;
}
.staged-btn-steer {
  gap: 4px;
  padding: 0 6px;
  font: inherit;
  font-size: 13px;
  line-height: 1;
}
.staged-btn:hover,
.staged-btn[data-state="open"] {
  background: color-mix(in srgb, var(--peek-text) 8%, transparent);
  color: var(--peek-text);
}
@container (max-width: 360px) {
  .staged-item {
    padding-inline: 8px 4px;
    gap: 4px;
  }
  .staged-item-actions {
    gap: 0;
  }
  .staged-btn-steer span {
    display: none;
  }
}
</style>

<style>
.staged-more-menu {
  z-index: 80;
  min-width: 168px;
  padding: 4px;
  border: 1px solid color-mix(in srgb, var(--peek-text) 12%, transparent);
  border-radius: 10px;
  background: var(--peek-surface, var(--peek-list-bg));
  box-shadow: 0 10px 28px color-mix(in srgb, #000 16%, transparent);
  outline: none;
}
.staged-more-item {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  min-height: 32px;
  padding: 0 8px;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: var(--peek-text);
  font: inherit;
  font-size: 13px;
  text-align: left;
  cursor: pointer;
}
.staged-more-item:hover,
.staged-more-item:focus-visible {
  background: color-mix(in srgb, var(--peek-text) 7%, transparent);
  outline: none;
}
</style>
