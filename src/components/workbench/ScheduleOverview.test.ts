// @vitest-environment happy-dom
import { flushPromises, mount } from "@vue/test-utils";
import { expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { listScheduledTasks } from "@/services/ipc/commands";
import type { ScheduledTask } from "@/types/schedule";
import ScheduleOverview from "./ScheduleOverview.vue";
import { dayCard } from "./scheduleDays";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@/services/ipc/commands", () => ({ listScheduledTasks: vi.fn() }));
const task: ScheduledTask = {
  id: "morning",
  sessionId: "session-task-morning",
  title: "出门提醒",
  instruction: "提醒我出门",
  spec: { type: "weekdays", time: "09:00" },
  enabled: true,
  nextRunMs: new Date(2026, 10, 27, 9).getTime(),
  lastStatus: "done",
  lastResult: "",
  dayRuns: { "2026-11-26": { atMs: new Date(2026, 10, 26, 9).getTime(), ok: true } },
  skippedDates: ["2026-11-24"],
};

it("uses recorded results and the rule that was paused for past dates", () => {
  const today = "2026-11-27";
  const state = (day: number, data = task) => dayCard(data, new Date(2026, 10, day), today);
  expect(state(23)).toBeNull();
  expect(state(24)).toMatchObject({ status: "closed", editable: false });
  expect(state(26)).toMatchObject({ status: "done", editable: false });
  expect(state(28)).toBeNull();
  const paused = {
    ...task,
    pauses: [
      {
        spec: { type: "daily" as const, time: "15:00" },
        startMs: new Date(2026, 10, 20).getTime(),
        nextRunMs: new Date(2026, 10, 20, 15).getTime(),
        endMs: new Date(2026, 10, 23, 10).getTime(),
      },
    ],
  };
  expect(state(22, paused)).toMatchObject({
    status: "closed",
    at: new Date(2026, 10, 22, 15).getTime(),
  });
  expect(state(23, paused)).toBeNull();
});

it("opens task details and toggles only the selected occurrence in a shared day", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date(2026, 10, 27, 8));
  const items = structuredClone([
    task,
    { ...task, id: "second", title: "晨报", sessionId: "session-task-second" },
  ]);
  vi.mocked(listScheduledTasks).mockImplementation(async () => structuredClone(items));
  vi.mocked(invoke).mockImplementation(async (_cmd, args) => {
    const { date, skipped } = args as { date: string; skipped: boolean };
    items[0]!.skippedDates = skipped ? [date] : [];
  });
  const panel = mount(ScheduleOverview, { props: { language: "zh-CN" }, attachTo: document.body });
  try {
    await flushPromises();
    const day = panel.get('time[datetime="2026-11-27"]').element.closest(".day")!;
    expect(day.querySelectorAll(".task-card")).toHaveLength(2);
    const card = day.querySelector<HTMLButtonElement>('[title="出门提醒"]')!;
    card.click();
    await flushPromises();
    const toggle = document.querySelector<HTMLButtonElement>('[role="switch"]')!;
    expect(toggle.getAttribute("aria-checked")).toBe("true");
    toggle.click();
    await flushPromises();
    expect(invoke).toHaveBeenCalledWith("set_scheduled_day_skipped", {
      sessionId: task.sessionId,
      id: task.id,
      date: "2026-11-27",
      skipped: true,
    });
    expect(card.dataset.state).toBe("closed");
    expect(toggle.getAttribute("aria-checked")).toBe("false");
    expect(day.querySelector('[title="晨报"]')?.getAttribute("data-state")).toBe("scheduled");
    toggle.click();
    await flushPromises();
    expect(card.dataset.state).toBe("scheduled");
  } finally {
    panel.unmount();
    vi.useRealTimers();
  }
});

it("opens the selected date's ordered agenda and returns from a task to the same day", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date(2026, 10, 26));
  vi.mocked(listScheduledTasks).mockResolvedValue([
    {
      ...task,
      id: "later",
      title: "下班提醒",
      nextRunMs: new Date(2026, 10, 27, 17, 30).getTime(),
      skippedDates: ["2026-11-27"],
    },
    task,
  ]);
  const panel = mount(ScheduleOverview, { props: { language: "zh-CN" }, attachTo: document.body });
  try {
    await flushPromises();
    await panel.get('[aria-label="2026-11-27 · 查看当天任务"]').trigger("click");
    await flushPromises();
    const dialog = document.querySelector<HTMLElement>('[role="dialog"]')!;
    const rows = [...dialog.querySelectorAll<HTMLButtonElement>(".agenda-row")];
    expect(rows.map((row) => row.querySelector("strong")?.textContent)).toEqual([
      "出门提醒",
      "下班提醒",
    ]);
    expect(rows[1]!.textContent).toMatch(/17:30.*已关闭/);
    rows[1]!.click();
    await flushPromises();
    expect(dialog.querySelector(".detail-title")?.textContent).toBe("下班提醒");
    dialog.querySelector<HTMLButtonElement>('[aria-label="返回当天任务"]')!.click();
    await flushPromises();
    expect(document.activeElement?.getAttribute("data-id")).toBe("later");
    dialog.querySelector<HTMLButtonElement>('[aria-label="关闭"]')!.click();
    await flushPromises();
    await panel.get('[aria-label="2026-11-28 · 查看当天任务"]').trigger("click");
    await flushPromises();
    expect(document.querySelector('[role="dialog"]')?.textContent).toContain("当天没有定时任务");
  } finally {
    panel.unmount();
    vi.useRealTimers();
  }
});
