import {
  AnimationClip,
  AnimationMixer,
  Euler,
  MathUtils,
  Object3D,
  Quaternion,
  QuaternionKeyframeTrack,
} from "three";
import type { WelcomeReaction } from "./welcomeReactions";

const rotation = (x: number, y: number, z: number) =>
  new Quaternion().setFromEuler(new Euler(x, y, z));

/** Retarget the studio take by setting local joint offsets on every source key. */
function waveClip(source: AnimationClip): AnimationClip {
  const clip = source.clone();
  clip.name = "WelcomeWave";
  const changes: Record<string, Quaternion> = {
    "ClavicleR.quaternion": rotation(0, 0.34, -0.06),
    "UpperArmR.quaternion": rotation(-0.06, 0.17, -0.43),
  };
  for (const track of clip.tracks) {
    const offset = changes[track.name];
    if (!offset) continue;
    const value = new Quaternion();
    for (let i = 0; i < track.values.length; i += 4) {
      value.fromArray(track.values, i).premultiply(offset).normalize().toArray(track.values, i);
    }
  }
  return clip;
}

function pokeClip() {
  return new AnimationClip("WelcomePoke", 1, [
    new QuaternionKeyframeTrack("Chest.quaternion", [0], rotation(-0.05, 0.04, -0.03).toArray()),
    new QuaternionKeyframeTrack("Neck.quaternion", [0], rotation(-0.06, -0.02, 0.04).toArray()),
  ]);
}

export function createWelcomeReactionRig(
  model: Object3D,
  clips: AnimationClip[],
  mixer: AnimationMixer,
) {
  const wave = AnimationClip.findByName(clips, "Wave");
  const inspect = AnimationClip.findByName(clips, "InspectInput");
  if (!wave || !inspect) throw new Error("Welcome reactions require Wave and InspectInput");
  const actions = {
    poke: mixer.clipAction(pokeClip(), model),
    wave: mixer.clipAction(waveClip(wave), model),
    puzzled: mixer.clipAction(inspect, model),
  };
  const names = Object.keys(actions) as WelcomeReaction[];
  let previous: WelcomeReaction | null = null;
  const weights = { poke: 0, wave: 0, puzzled: 0 };
  return {
    update(
      reaction: WelcomeReaction | null,
      strength: number,
      time: number,
      deltaSeconds = 1 / 60,
      reducedMotion = false,
    ) {
      if (!reaction && !previous && names.every((name) => !weights[name])) return;
      const fade = reducedMotion ? 1 : 1 - Math.exp(-deltaSeconds / 0.095);
      for (const name of names) {
        const action = actions[name];
        const target = name === reaction ? strength : 0;
        weights[name] = MathUtils.lerp(weights[name], target, fade);
        if (weights[name] < 0.002 && !target) {
          if (action.isScheduled()) action.stop();
          weights[name] = 0;
          continue;
        }
        if (name === reaction) {
          // The arm entry and exit come from the envelope. Sample the held gesture
          // in the authored clip, retaining the studio fingers and skin correctives.
          action.time = name === "wave" ? 0.94 + Math.min(time, 1.3) : 0.94;
        }
        action.play();
        action.paused = true;
        action.setEffectiveWeight(weights[name]);
      }
      previous = reaction;
      // Update just the manually timed layers. The caller already advanced the idle take.
      mixer.update(0);
    },
  };
}
