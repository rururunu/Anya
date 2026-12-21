// @vitest-environment happy-dom
import { expect, it, vi } from "vitest";
import { computed, effectScope, nextTick, ref } from "vue";
import { describeShellWaits, useShellWaits } from "./useShellWaits";
import { liveToolLabel, summarizeProcessActivities } from "@/services/chat/toolActivityDisplay";
import type { ToolActivity } from "@/types/chat";

const launch: ToolActivity = {
  id: "a",
  title: "scan",
  kind: "shell",
  toolName: "run_shell",
  arguments: { description: "扫描磁盘", command: "Get-Volume" },
  result: "job-1",
  status: "done",
  success: true,
};
const wait: ToolActivity = {
  id: "b",
  title: "Wait job-1",
  kind: "shell",
  toolName: "wait_for_shell",
  arguments: { job_id: "job-1", _waitStartedAt: 1000 },
  status: "running",
  success: true,
};

it("updates the current wait in both headers and freezes the actual duration for history", async () => {
  vi.useFakeTimers();
  const scope = effectScope();
  try {
    vi.setSystemTime(1000);
    const items = ref([
      launch,
      { ...launch, id: "c", result: "job-2", arguments: { description: "编译" } },
      wait,
    ]);
    const view = scope.run(() =>
      useShellWaits(
        computed(() => items.value),
        () => "zh-CN",
        () => true,
      ),
    )!;
    vi.advanceTimersByTime(4000);
    const title = "正在等待终端「扫描磁盘」执行完成 · 已等待 4s";
    expect(liveToolLabel(view.value, undefined, "zh-CN", true)).toBe(title);
    expect(summarizeProcessActivities(view.value, "zh-CN")).toBe(title);
    items.value[2] = {
      ...wait,
      status: "done",
      result: "status: done\nelapsed: 80s",
      arguments: { job_id: "job-1", _waitDurationMs: 5300 },
    };
    await nextTick();
    vi.advanceTimersByTime(10000);
    expect(view.value[2].title).toBe("终端「扫描磁盘」已执行完成 · 已等待 5s");
    expect(view.value[2].shellWait?.command).toBe("Get-Volume");
    expect(summarizeProcessActivities(view.value, "zh-CN")).toBe("执行了 2 条命令，等待 1 次");
    expect(vi.getTimerCount()).toBe(0);
  } finally {
    scope.stop();
    vi.useRealTimers();
  }
});

it("distinguishes polling, timed-out waits and unrelated jobs", () => {
  const poll = { ...wait, toolName: "job_output", arguments: { job_id: "x" } };
  const dsh = {
    ...poll,
    status: "done" as const,
    arguments: { job_id: "x", wait: true },
    result: "(no new output)\n[job_id: x]\n[status: running]",
  };
  const view = describeShellWaits(
    [
      { ...launch, toolName: "pwsh", result: "out\n[job_id: x]\n[status: running]" },
      poll,
      dsh,
      {
        ...wait,
        subagentId: "other",
        status: "done",
        result: "status: still running after waiting 30s",
      },
    ],
    "zh-CN",
    5000,
  );
  expect(view[1]).toBe(poll);
  expect(view[2].title).toBe("终端「扫描磁盘」仍在运行");
  expect(view[3].title).toBe("终端「job-1」仍在运行");
});
