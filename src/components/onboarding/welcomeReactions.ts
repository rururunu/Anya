import type { WelcomePose } from "./welcomePose";

export const welcomeReactions = ["poke", "wave", "puzzled"] as const;
export type WelcomeReaction = (typeof welcomeReactions)[number];
export type ActiveReaction = { kind: WelcomeReaction; startedAt: number };

export const reactionDurations: Record<WelcomeReaction, number> = {
  poke: 1.25,
  wave: 2.05,
  puzzled: 2.15,
};

function smoothStep(t: number) {
  const f = Math.min(1, Math.max(0, t));
  return f * f * (3 - 2 * f);
}

export function reactionStrength(kind: WelcomeReaction, t: number) {
  return smoothStep(t / 0.21) * smoothStep((reactionDurations[kind] - t) / 0.36);
}

export function reactionPose(kind: WelcomeReaction, t: number): WelcomePose {
  switch (kind) {
    case "poke": {
      const recoil = Math.exp(-3.5 * t) * Math.sin(13 * t);
      return {
        expression: "startled",
        x: 0.76,
        y: -0.12,
        pitch: -0.05,
        roll: -0.15 - 0.21 * recoil,
        lift: 0.02,
      };
    }
    case "wave":
      return { expression: "bright", x: 0.08, y: -0.17, pitch: -0.045, roll: -0.04, lift: 0.018 };
    case "puzzled":
      return { expression: "curious", x: 0.83, y: -0.85, pitch: -0.06, roll: 0.21, lift: 0 };
  }
}
