export type ScheduleSpec =
  | { type: "once"; atMs: number }
  | { type: "interval"; everyMinutes: number }
  | { type: "weekdays"; time: string }
  | { type: "daily"; time: string }
  | { type: "weekly"; time: string; weekday: number };
export type ScheduledTask = {
  id: string;
  sessionId: string;
  title: string;
  instruction: string;
  spec: ScheduleSpec;
  enabled: boolean;
  nextRunMs: number;
  nextEnabledRunMs?: number | null;
  skippedDates?: string[];
  dayRuns?: Record<string, { atMs: number; ok: boolean }>;
  pauses?: { startMs: number; endMs: number | null; nextRunMs: number; spec: ScheduleSpec }[];
  lastRunMs?: number | null;
  lastStatus: string;
  lastResult: string;
};
