<script setup lang="ts">
import { Ellipsis, SquarePlus } from "@lucide/vue";
import { ref, computed } from "vue";
const props = defineProps<{ zh: boolean; collapsed: boolean }>();
const emit = defineEmits<{ tab: []; copy: []; editor: []; toggle: [] }>();
const label = computed(() => (props.zh ? "在标签页中打开文件" : "Open file in tab"));
const menu = ref<HTMLDetailsElement>();
function dismiss() {
  if (menu.value) menu.value.open = false;
}
function blur(event: FocusEvent) {
  if (!menu.value?.contains(event.relatedTarget as Node | null)) dismiss();
}
</script>
<template>
  <button type="button" :title="label" :aria-label="label" @click.stop="emit('tab')">
    <SquarePlus :size="15" />
  </button>
  <details ref="menu" @focusout="blur" @keydown.esc="dismiss">
    <summary :aria-label="zh ? '更多操作' : 'More actions'" @click.stop>
      <Ellipsis :size="15" />
    </summary>
    <div class="file-menu" @click.stop="dismiss">
      <button type="button" @click="emit('copy')">{{ zh ? "复制路径" : "Copy path" }}</button>
      <button type="button" @click="emit('editor')">
        {{ zh ? "在编辑器中打开" : "Open in editor" }}
      </button>
      <button type="button" @click="emit('toggle')">
        {{ collapsed ? (zh ? "展开文件" : "Expand file") : zh ? "收起文件" : "Collapse file" }}
      </button>
    </div>
  </details>
</template>
<style scoped>
.file-menu {
  position: absolute;
  right: 0;
  top: 100%;
  display: grid;
  min-width: 210px;
  white-space: nowrap;
  background: var(--peek-surface);
  border: 1px solid var(--peek-border);
  border-radius: 14px;
  box-shadow: 0 5px 18px #0002;
  padding: 5px;
  color: var(--peek-text);
  font-size: 13px;
}
.file-menu button {
  padding: 7px 10px;
  text-align: left;
  border-radius: 8px;
  cursor: pointer;
}
.file-menu button:hover {
  background: var(--peek-hover-bg);
}
</style>
