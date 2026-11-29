import type { ScheduledTask, ScheduleSpec } from "@/types/schedule";

export function dateKey(date: Date) {
  return [
    date.getFullYear(),
    String(date.getMonth() + 1).padStart(2, "0"),
    String(date.getDate()).padStart(2, "0"),
  ].join("-");
}

// Return the first occurrence in the local day, optionally restricted to a pause window.
export function occurrence(
  day: Date,
  spec: ScheduleSpec,
  anchor: number,
  since = 0,
  until = Infinity,
) {
  const start = Math.max(day.getTime(), since, anchor);
  const end = Math.min(
    new Date(day.getFullYear(), day.getMonth(), day.getDate() + 1).getTime(),
    until,
  );
  if (start >= end) return null;
  if (anchor >= start) return anchor;
  if (spec.type === "once") return null;
  if (spec.type === "interval") {
    const step = spec.everyMinutes * 60000;
    const at = anchor + Math.ceil((start - anchor) / step) * step;
    return at < end ? at : null;
  }
  const weekday = (day.getDay() + 6) % 7;
  if (
    (spec.type === "weekly" && weekday !== spec.weekday) ||
    (spec.type === "weekdays" && weekday >= 5)
  )
    return null;
  const [hour, minute] = spec.time.split(":").map(Number);
  const at = new Date(day);
  at.setHours(hour!, minute!, 0, 0);
  return at.getHours() === hour && at.getTime() >= start && at.getTime() < end
    ? at.getTime()
    : null;
}

export type DayStatus = "scheduled" | "closed" | "done" | "error" | "running" | "waiting";
export interface DayCard {
  task: ScheduledTask;
  status: DayStatus;
  at: number | null;
  editable: boolean;
}

export function dayCard(task: ScheduledTask, day: Date, today: string): DayCard | null {
  const key = dateKey(day);
  const skipped = task.skippedDates?.includes(key) ?? false;
  const next = key >= today ? occurrence(day, task.spec, task.nextRunMs) : null;
  const editable = task.enabled && next !== null;
  const card = (status: DayStatus, at: number | null): DayCard => ({ task, status, at, editable });
  if (task.lastRunMs != null && dateKey(new Date(task.lastRunMs)) === key) {
    if (["dispatching", "running"].includes(task.lastStatus))
      return card("running", task.lastRunMs);
    if (task.lastStatus === "waiting" && !skipped && task.enabled)
      return card("waiting", next ?? task.lastRunMs);
  }
  if (editable) return card(skipped ? "closed" : "scheduled", next);
  const run = task.dayRuns?.[key];
  if (run) return card(run.ok ? "done" : "error", run.atMs);
  if (skipped && key <= today) return card("closed", null);
  for (const pause of task.pauses ?? []) {
    const at = occurrence(day, pause.spec, pause.nextRunMs, pause.startMs, pause.endMs ?? Infinity);
    if (at !== null) return card("closed", at);
  }
  if (!task.enabled && next !== null) return card("closed", next);
  return null;
}
