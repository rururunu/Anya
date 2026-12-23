<script setup lang="ts">
import { computed } from "vue";
import type { ChatMessage, ToolActivity } from "@/types/chat";
import { useSettingStore } from "@/stores/setting";
const props = defineProps<{ message: ChatMessage }>();
const store = useSettingStore();
const zh = computed(() => store.language === "zh-CN");
const command = (a: ToolActivity) =>
  String(a.arguments?.command ?? a.arguments?.script ?? "").trim();
const checks = computed(() => {
  const tools = props.message.toolActivities ?? [];
  let edit = -1;
  const found = new Map<string, { activity: ToolActivity; index: number }>();
  tools.forEach((a, index) => {
    if (
      a.success &&
      a.status === "done" &&
      (a.preview?.kind === "edit" ||
        /^(apply_patch|edit|write|write_file|replace_in_file|replace_many_in_file|move_path|delete_text_range)$/.test(
          a.toolName,
        ))
    )
      edit = index;
    if (!["run_shell", "pwsh", "bash"].includes(a.toolName)) return;
    const cmd = command(a);
    if (
      !a.id.startsWith("auto-verify-") &&
      !/^(?:(?:pnpm|npm|yarn|bun) (?:run )?(?:test|lint|typecheck|check|build)|cargo (?:test|check|clippy|build)|(?:python3? -m )?pytest|go test|(?:\.\/)?(?:mvnw?|gradlew?) (?:test|check)|(?:npx |pnpm exec )?(?:vitest|vue-tsc|tsc|eslint))(?:\s|$)/i.test(
        cmd,
      )
    )
      return;
    if (/[;&|\r\n]/.test(cmd)) return;
    const key = JSON.stringify([a.subagentId, a.arguments?.cwd, cmd]);
    found.delete(key);
    found.set(key, { activity: a, index });
  });
  return [...found.values()].map(({ activity: a, index }) => {
    const output = a.result ?? "";
    const match =
      output.match(/^(?:status: done\r?\n)?exit_code: (?:Some\()?(-?\d+)\)?\s*(?:\r?\n|$)/) ??
      output.trim().match(/\[exit code:\s*(-?\d+)\]$/);
    const state =
      index < edit
        ? "stale"
        : a.cancelled
          ? "unknown"
          : a.status === "running"
            ? ["streaming", "pending"].includes(props.message.status)
              ? "running"
              : "unknown"
            : a.status === "error" || !a.success || (match && Number(match[1]) !== 0)
              ? "failed"
              : match
                ? "passed"
                : "unknown";
    return { a, state, output } as const;
  });
});
const labels = computed(() =>
  zh.value
    ? { stale: "修改前", unknown: "未确认", running: "执行中", failed: "失败", passed: "通过" }
    : {
        stale: "Before edit",
        unknown: "Unconfirmed",
        running: "Running",
        failed: "Failed",
        passed: "Passed",
      },
);
</script>
<template>
  <div v-if="checks.length" class="evidence">
    <details v-for="check in checks" :key="check.a.id">
      <summary>
        <span :class="check.state">{{ labels[check.state] }}</span>
        <code>{{ command(check.a) }}</code>
      </summary>
      <pre class="output peek-scrollbar"
        >{{ check.a.arguments?.cwd }}
{{ check.output || check.a.detail }}</pre>
    </details>
  </div>
</template>
<style scoped>
.evidence {
  font-size: 12px;
  line-height: 1.65;
  color: var(--peek-muted);
  margin: 6px 0;
  overflow-wrap: anywhere;
  min-width: 0;
}
summary {
  cursor: pointer;
  padding: 3px 0;
}
summary:hover,
code,
strong {
  color: var(--peek-text);
}
.output {
  max-height: 280px;
  overflow: auto;
  user-select: text;
  color: var(--peek-text);
  background: color-mix(in srgb, currentColor 4%, transparent);
  border-radius: 8px;
  padding: 8px;
}
pre {
  font-size: 12px;
  line-height: 1.6;
  margin: 4px 0;
}
.output {
  white-space: pre-wrap;
}
.failed {
  color: var(--peek-danger, #cb4949);
}
.passed {
  color: var(--peek-success, #168458);
}
</style>
