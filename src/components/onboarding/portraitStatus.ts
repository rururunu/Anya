import type { MascotActivity, MascotState } from "@/types/mascot";

/** Each state has a matching Symbol_<status> node in the Blender asset. */
export const portraitStatuses = [
  "idle",
  "watching",
  "thinking",
  "waiting",
  "talking",
  "done",
  "editing",
  "executing",
  "reading",
  "generic",
  "error",
  "cancelled",
] as const;

export type PortraitStatus = (typeof portraitStatuses)[number];

export function portraitStatus(
  state: MascotState,
  activity: MascotActivity | null | undefined,
  watching: boolean,
): PortraitStatus {
  if (state === "working") return activity ?? "generic";
  if (state === "idle" && watching) return "watching";
  return state;
}
