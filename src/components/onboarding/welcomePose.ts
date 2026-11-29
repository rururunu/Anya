import type { MascotActivity, MascotState } from "@/types/mascot";
import type { WelcomeExpression } from "./welcomeEyes";

export interface WelcomePose {
  expression: WelcomeExpression;
  x: number;
  y: number;
  pitch: number;
  roll: number;
  lift?: number;
  eyeOpen?: number;
}

// A single smooth accent that settles completely before the next one.
function beat(time: number, start: number, duration: number) {
  const phase = (time - start) / duration;
  return phase > 0 && phase < 1 ? Math.sin(Math.PI * phase) ** 2 : 0;
}

export function welcomePose(
  state: MascotState,
  activity: MascotActivity | null | undefined,
  time: number,
  idle: WelcomePose,
): WelcomePose {
  switch (state) {
    case "idle":
      if (idle.expression === "watching") {
        return { ...idle, pitch: 0.19, roll: -0.035 };
      }
      return idle;
    case "thinking":
      return {
        expression: "thoughtful",
        x: 0.77 - 0.22 * beat(time % 4.5, 2.4, 1.4),
        y: -1,
        pitch: -0.13,
        roll: 0.19,
      };
    case "waiting":
      return { expression: "expectant", x: 0, y: -0.1, pitch: -0.05, roll: -0.14 };
    case "talking": {
      // Two syllables and a rest, so speaking has a cadence even in a tiny portrait.
      const phrase = time % 1.65;
      const stress = beat(phrase, 0.08, 0.58) + 0.75 * beat(phrase, 0.72, 0.42);
      return {
        expression: "speaking",
        x: 0,
        y: -0.16,
        pitch: -0.05 + 0.13 * stress,
        roll: -0.045,
        lift: 0.018 * stress,
        eyeOpen: 1 - 0.2 * stress,
      };
    }
    case "done":
      return {
        expression: "smile",
        x: 0,
        y: -0.1,
        pitch: -0.09 + 0.21 * beat(time, 0.05, 0.8),
        roll: -0.055,
        lift: 0.018,
      };
    case "error":
      return {
        expression: "concerned",
        x: 0,
        y: 0.25,
        pitch: 0.14,
        roll: 0.07 + 0.08 * beat(time, 0.04, 0.35) - 0.1 * beat(time, 0.4, 0.38),
        lift: -0.032,
      };
    case "cancelled":
      return { expression: "cancelled", x: 0, y: 0.14, pitch: 0.065, roll: 0, lift: -0.012 };
    case "working":
      switch (activity) {
        case "reading": {
          // Sweep one line, return quickly, and settle onto the next.
          const line = (time % 2.2) / 2.2;
          const across = line < 0.8 ? line / 0.8 : (1 - line) / 0.2;
          return {
            expression: "reading",
            x: -0.97 + 1.94 * across,
            y: 0.6 + 0.35 * (Math.floor(time / 2.2) % 2),
            pitch: 0.13,
            roll: 0.045,
          };
        }
        case "editing": {
          const pass = time % 2.4;
          const mark = beat(pass, 0.2, 0.45) + 0.8 * beat(pass, 0.85, 0.45);
          return {
            expression: "focused",
            x: 0.65 - 0.24 * mark,
            y: 0.9,
            pitch: 0.13 + 0.055 * mark,
            roll: -0.085,
          };
        }
        case "executing":
          return { expression: "steady", x: 0, y: -0.15, pitch: -0.09, roll: 0 };
        default: {
          // Check one side, dwell, then turn to check the other.
          const side = Math.tanh(3 * Math.cos((time * 2 * Math.PI) / 3.2));
          return {
            expression: "attentive",
            x: 0.9 * side,
            y: 0.03,
            pitch: 0.035,
            roll: -0.085 * side,
          };
        }
      }
  }
}
