<script setup lang="ts">
import { computed, ref } from "vue";
import { Copy, ExternalLink, Columns2, WrapText, Check } from "@lucide/vue";
import CodeDiffEditor from "./CodeDiffEditor.vue";
import OfficeChangePreview from "./OfficeChangePreview.vue";
import { codeLanguageForPath } from "@/services/chat/codeLanguage";
import { resolveChangeFilePath, type CodeChangeEntry } from "@/services/chat/codeChanges";
import type { DiffScope } from "@/composables/chat/useDiffScope";
import type { ChatMessage } from "@/types/chat";
import { copyText } from "@/services/clipboard";
import { openInDefaultApp } from "@/services/ipc";
const props = defineProps<{
  file: CodeChangeEntry;
  scope: DiffScope;
  workspaceRoot?: string;
  messages: ChatMessage[];
  zh: boolean;
}>();
const path = computed(
  () => resolveChangeFilePath(props.file, props.messages, props.workspaceRoot) || props.file.path,
);
const parts = computed(() => path.value.split("\\").join("/").split("/"));
const office = computed(() => /\.(docx|dotx|xlsx|xlsm|pptx)$/i.test(props.file.path));
const split = ref(false),
  wrap = ref(false),
  copied = ref(false),
  failed = ref(false);
async function copy() {
  await copyText(path.value);
  copied.value = true;
  setTimeout(() => (copied.value = false), 1500);
}
async function open() {
  failed.value = false;
  try {
    await openInDefaultApp(path.value);
  } catch {
    failed.value = true;
  }
}
</script>
<template>
  <section class="file-view">
    <header>
      <div class="crumb" :title="path">
        <span>{{ parts.slice(0, -1).join(" / ") }}</span>
        <b>{{ parts[parts.length - 1] }}</b>
      </div>
      <small>
        {{
          {
            round: zh ? "上一轮" : "Last turn",
            session: zh ? "会话" : "Session",
            uncommitted: zh ? "未提交" : "Uncommitted",
          }[scope]
        }}
      </small>
      <nav>
        <button :title="zh ? '复制路径' : 'Copy path'" @click="copy">
          <Check v-if="copied" :size="15" />
          <Copy v-else :size="15" />
        </button>
        <button
          :title="zh ? '左右对照' : 'Split view'"
          :aria-pressed="split"
          @click="split = !split"
        >
          <Columns2 :size="15" />
        </button>
        <button :title="zh ? '自动换行' : 'Wrap lines'" :aria-pressed="wrap" @click="wrap = !wrap">
          <WrapText :size="15" />
        </button>
        <button @click="open">
          <ExternalLink :size="15" />
          {{ zh ? "打开" : "Open" }}
        </button>
      </nav>
    </header>
    <small v-if="failed" role="alert">{{ zh ? "无法打开此文件" : "Cannot open file" }}</small>
    <div class="body peek-scrollbar" :class="{ split }">
      <CodeDiffEditor
        v-if="!office"
        :key="file.id"
        :old-text="file.oldText"
        :new-text="file.newText"
        :unified-diff="file.diff"
        :language="codeLanguageForPath(file.path).id"
        :wrap-lines="wrap"
        :view-mode="split ? 'split' : 'unified'"
      />
      <OfficeChangePreview
        v-else
        :file="file"
        :split="split"
        :wrap="wrap"
        :zh="zh"
        :compare="scope === 'uncommitted'"
      />
    </div>
  </section>
</template>
<style scoped>
.file-view,
.body {
  display: flex;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
  flex: 1;
  color: var(--peek-text);
}
.body.split {
  overflow: auto;
}
header,
nav,
button,
.crumb {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: 13px;
}
header {
  padding: 9px;
  gap: 8px;
  flex-wrap: wrap;
}
nav,
.crumb,
small {
  border: 1px solid var(--peek-border);
  border-radius: 22px;
  padding: 3px 7px;
  box-shadow: 0 1px 4px #00000009;
}
.crumb,
small {
  padding: 7px 10px;
}
.crumb {
  margin-right: auto;
  min-width: 0;
  max-width: 100%;
  white-space: nowrap;
}
span,
b {
  overflow: hidden;
  text-overflow: ellipsis;
}
span {
  color: var(--peek-muted);
}
span:not(:empty)::after {
  content: " /";
}
b {
  flex: none;
  max-width: 100%;
  font-weight: 500;
}
button {
  height: 26px;
  padding: 0 6px;
  border-radius: 14px;
  cursor: pointer;
}
button:hover,
button[aria-pressed="true"] {
  background: var(--peek-hover-bg);
}
</style>
