<script setup lang="ts">
import { ref, watch } from "vue";
import { previewOfficeChange } from "@/services/ipc/commands";
import type { CodeChangeEntry } from "@/services/chat/codeChanges";
import CodeDiffEditor from "./CodeDiffEditor.vue";
const props = defineProps<{
  file: CodeChangeEntry;
  zh: boolean;
  split: boolean;
  wrap: boolean;
  compare: boolean;
}>();
const offset = ref(1),
  total = ref(0),
  before = ref(""),
  after = ref(""),
  error = ref(""),
  loading = ref(false);
type Page = Awaited<ReturnType<typeof previewOfficeChange>>;
function content(page?: Page) {
  return (
    page?.records
      .map((r) => {
        if (r.sheet)
          return [r.sheet + "!" + r.address, r.formula ? "=" + r.formula : "", r.value].join("\t");
        if (r.slide) return "#" + r.slide + " " + r.paragraphs?.join(" ");
        return r.rows?.map((row) => row.join("\t")).join("\n") ?? r.text ?? "";
      })
      .join("\n") ?? ""
  );
}
watch(
  () => props.file,
  () => (offset.value = 1),
);
watch(
  [() => props.file, offset, () => props.compare],
  async ([file, start, compare], _, cleanup) => {
    let stale = false;
    cleanup(() => (stale = true));
    loading.value = true;
    error.value = "";
    try {
      const current = file.diff.includes("+++ /dev/null")
        ? undefined
        : await previewOfficeChange(file.path, false, start);
      if (stale) return;
      const old =
        compare && !file.diff.includes("--- /dev/null")
          ? await previewOfficeChange(file.path, true, start)
          : undefined;
      if (stale) return;
      before.value = content(old);
      after.value = content(current);
      total.value = Math.max(current?.total ?? 0, old?.total ?? 0);
    } catch (e) {
      if (!stale) error.value = String(e);
    } finally {
      if (!stale) loading.value = false;
    }
  },
  { immediate: true },
);
</script>
<template>
  <div class="pager">
    <span>
      {{
        compare
          ? zh
            ? "内容对照 · HEAD → 工作区"
            : "Content · HEAD → workspace"
          : zh
            ? "当前已保存内容"
            : "Saved content"
      }}
    </span>
    <button :disabled="loading || offset === 1" @click="offset -= 80">
      {{ zh ? "上一页" : "Previous" }}
    </button>
    {{ total ? offset : 0 }}–{{ Math.min(offset + 79, total) }} / {{ total }}
    <button :disabled="loading || offset + 80 > total" @click="offset += 80">
      {{ zh ? "下一页" : "Next" }}
    </button>
  </div>
  <p v-if="loading">{{ zh ? "正在读取文档…" : "Reading document…" }}</p>
  <p v-else-if="error" role="alert">{{ error }}</p>
  <CodeDiffEditor
    v-else-if="compare"
    :old-text="before"
    :new-text="after"
    unified-diff=""
    language="plaintext"
    :wrap-lines="wrap"
    :view-mode="split ? 'split' : 'unified'"
  />
  <pre v-else :style="{ whiteSpace: wrap ? 'pre-wrap' : 'pre' }">{{ after }}</pre>
</template>
<style scoped>
.pager {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 12px;
  font-size: 12px;
  flex-wrap: wrap;
}
.pager span {
  margin-right: auto;
}
button {
  color: inherit;
  background: none;
  border: none;
  cursor: pointer;
}
button:disabled {
  opacity: 0.4;
  cursor: default;
}
pre,
p {
  margin: 12px;
  overflow: auto;
  line-height: 1.65;
}
</style>
