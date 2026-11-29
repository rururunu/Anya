import { describe, expect, it } from "vitest";
import type { MascotActivity, MascotState } from "@/types/mascot";
import { welcomePose } from "./welcomePose";

const front = { expression: "neutral", x: 0, y: 0, pitch: 0, roll: 0 } as const;

describe("chat portrait", () => {
  it("keeps distinct eye shapes for each status with animation stopped", () => {
    const states: MascotState[] = [
      "idle",
      "thinking",
      "waiting",
      "talking",
      "done",
      "error",
      "cancelled",
    ];
    const activities: MascotActivity[] = ["editing", "reading", "executing", "generic"];
    const shapes = [
      ...states.map((state) => welcomePose(state, null, 0, front).expression),
      ...activities.map((activity) => welcomePose("working", activity, 0, front).expression),
      welcomePose("idle", null, 0, { ...front, expression: "watching" }).expression,
    ];
    expect(new Set(shapes).size).toBe(shapes.length);
  });

  it("watches the input target while typing and scans a line independently when reading", () => {
    const target = { ...front, expression: "watching", x: -0.48, y: 0.92 } as const;
    expect(welcomePose("idle", null, 1, target)).toMatchObject({
      x: target.x,
      y: target.y,
      expression: "watching",
    });
    const start = welcomePose("working", "reading", 0, target);
    const end = welcomePose("working", "reading", 1.7, target);
    const next = welcomePose("working", "reading", 2.2, target);
    expect(end.x).toBeGreaterThan(start.x);
    expect(next.x).toBeLessThan(end.x);
    expect(next.y).toBeGreaterThan(start.y);
  });
});
