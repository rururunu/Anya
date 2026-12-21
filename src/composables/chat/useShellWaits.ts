import { computed, ref, watch, type ComputedRef } from "vue";
import type { ToolActivity } from "@/types/chat";
import type { AppLanguage } from "@/types/setting";
import { tr } from "@/services/i18n";

function isWait(a: ToolActivity) {
  return (
    a.toolName === "wait_for_shell" || (a.toolName === "job_output" && a.arguments?.wait === true)
  );
}

export function describeShellWaits(activities: ToolActivity[], language: AppLanguage, now: number) {
  if (!activities.some(isWait)) return activities;
  const launches = new Map<string, ToolActivity>();
  return activities.map((a) => {
    const args = a.arguments ?? {};
    const scope = a.subagentId ?? a.parentActivityId ?? "";
    if (!isWait(a)) {
      if (a.toolName === "run_shell" || a.toolName === "pwsh" || a.toolName === "bash") {
        const output = a.result?.trim() ?? "";
        const id =
          a.toolName === "run_shell"
            ? output.match(/^job-\d+$/)?.[0]
            : output.match(/\[job_id: ([^\]\r\n]+)\]\s*\[status: running\]$/)?.[1];
        if (id) launches.set(JSON.stringify([scope, id]), a);
      }
      return a;
    }
    const id = String(args.job_id ?? "");
    const source = launches.get(JSON.stringify([scope, id]));
    const command = String(source?.arguments?.command ?? "").trim();
    const description = String(source?.arguments?.description ?? "").trim();
    const target = (description || command || source?.title || id)
      .replace(/\s+/g, " ")
      .slice(0, 80);
    const running = a.status === "running";
    const result = a.result?.trim() ?? "";
    const pending =
      /^status: (still running|running)/.test(result) || /\[status: running\]$/.test(result);
    const failed =
      a.status === "error" ||
      /\[status: (failed|cancelled)\]\s*(\[exit code: -?\d+\])?$/.test(result);
    const label = tr(
      language,
      running
        ? "shellWaiting"
        : pending
          ? "shellStillRunning"
          : failed
            ? "shellWaitFailed"
            : "shellWaitDone",
      { target },
    );
    const ms = running ? now - Number(args._waitStartedAt) : Number(args._waitDurationMs);
    const duration = Number.isFinite(ms)
      ? tr(language, "shellWaitDuration", { seconds: Math.max(0, Math.floor(ms / 1000)) })
      : "";
    return {
      ...a,
      title: [label, duration].filter(Boolean).join(" · "),
      shellWait: { id, command, label, duration },
    };
  });
}

export function useShellWaits(
  source: ComputedRef<ToolActivity[]>,
  language: () => AppLanguage,
  live: () => boolean,
) {
  const clock = ref(Date.now());
  watch(
    () => live() && source.value.some((a) => isWait(a) && a.status === "running"),
    (active, _, cleanup) => {
      if (!active) return;
      clock.value = Date.now();
      const timer = window.setInterval(() => {
        clock.value = Date.now();
      }, 1000);
      cleanup(() => window.clearInterval(timer));
    },
    { immediate: true },
  );
  return computed(() => describeShellWaits(source.value, language(), clock.value));
}
