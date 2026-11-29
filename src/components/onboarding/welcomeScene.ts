import {
  AnimationMixer,
  AnimationUtils,
  Group,
  MathUtils,
  Mesh,
  OrthographicCamera,
  Scene,
  SkinnedMesh,
  Texture,
  type Material,
} from "three";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";

import { prepareEye, type WelcomeExpression } from "./welcomeEyes";
import type { PortraitStatus } from "./portraitStatus";
import { loadStatusSymbols, statusSymbolLights } from "./statusSymbols";
import { prepareWelcomeSurface } from "./welcomeSurface";
import type { WelcomeReaction } from "./welcomeReactions";
import { createWelcomeReactionRig } from "./welcomeReactionRig";
import { createPortraitRenderer } from "./welcomeRenderer";

export interface WelcomeFrame {
  status: PortraitStatus;
  reaction: WelcomeReaction | null;
  reactionTime: number;
  reactionStrength: number;
  expression: WelcomeExpression;
  gazeX: number;
  gazeY: number;
  yaw: number;
  pitch: number;
  roll: number;
  lift: number;
  stretch: number;
  eyeOpen: number;
}

const portraitHeight = 1.6275;
const portraitCenter = 2.045;
const pivotHeight = 1.65;

async function loadAsset(path: string, signal: AbortSignal) {
  const response = await fetch(path, { signal });
  if (!response.ok) throw new Error(`Welcome portrait failed to load (HTTP ${response.status})`);
  const bytes = await response.arrayBuffer();
  signal.throwIfAborted();
  return new GLTFLoader().parseAsync(bytes, "");
}

export async function createWelcomeScene(
  canvas: HTMLCanvasElement,
  signal: AbortSignal,
  compact = false,
  sharedRenderer = false,
) {
  const { scene: model, animations } = await loadAsset("/mascot/anya.glb", signal);
  const mixer = new AnimationMixer(model);
  const scene = new Scene();
  const pivot = new Group();
  pivot.position.y = pivotHeight;
  model.position.y = -pivotHeight;
  pivot.add(model);
  scene.add(pivot);
  let renderer: ReturnType<typeof createPortraitRenderer> | undefined;
  let symbols: Awaited<ReturnType<typeof loadStatusSymbols>> | undefined;
  let disposed = false;

  function dispose() {
    if (disposed) return;
    disposed = true;
    signal.removeEventListener("abort", dispose);
    symbols?.dispose();
    mixer.stopAllAction();
    mixer.uncacheRoot(model);
    const materials = new Set<Material>();
    scene.traverse((node) => {
      if (!(node instanceof Mesh)) return;
      if (node instanceof SkinnedMesh) node.skeleton.dispose();
      node.geometry.dispose();
      for (const material of [node.material].flat()) materials.add(material);
    });
    const textures = new Set<Texture>();
    for (const material of materials) {
      for (const value of Object.values(material)) {
        if (value instanceof Texture) textures.add(value);
      }
      material.dispose();
    }
    const bitmaps = new Set<ImageBitmap>();
    for (const texture of textures) {
      if (typeof ImageBitmap !== "undefined" && texture.image instanceof ImageBitmap) {
        bitmaps.add(texture.image);
      }
      texture.dispose();
    }
    for (const bitmap of bitmaps) bitmap.close();
    renderer?.dispose();
  }

  try {
    signal.throwIfAborted();
    if (compact) prepareWelcomeSurface(model);
    scene.updateMatrixWorld(true);
    const body = model.getObjectByName("Body");
    const left = model.getObjectByName("EyeL");
    const right = model.getObjectByName("EyeR");
    if (!(body instanceof Mesh && left instanceof Mesh && right instanceof Mesh)) {
      throw new Error("Welcome portrait is missing its body or eyes");
    }
    const moveEyes = [prepareEye(left, body, true), prepareEye(right, body, false)];
    const idleClip = animations.find((item) => item.name === "Idle");
    if (!idleClip) throw new Error("Welcome portrait is missing Idle");
    const idle = mixer.clipAction(AnimationUtils.makeClipAdditive(idleClip)).play();
    const rig = compact ? null : createWelcomeReactionRig(model, animations, mixer);
    const halfHeight = portraitHeight / 2;
    const camera = new OrthographicCamera(-1, 1, halfHeight, -halfHeight, 0.1, 20);
    camera.position.set(0, portraitCenter + 0.62, 7);
    camera.lookAt(0, portraitCenter, 0);

    signal.addEventListener("abort", dispose, { once: true });
    if (compact) {
      symbols = await loadStatusSymbols(signal);
      pivot.position.x = -0.2;
      scene.add(symbols.group, statusSymbolLights());
    }
    const target = createPortraitRenderer(canvas, sharedRenderer);
    renderer = target;

    return {
      draw(frame: WelcomeFrame, deltaSeconds: number, reducedMotion: boolean) {
        if (disposed) return;
        idle.enabled = !reducedMotion;
        mixer.update(deltaSeconds);
        rig?.update(
          frame.reaction,
          frame.reactionStrength,
          frame.reactionTime,
          deltaSeconds,
          reducedMotion,
        );
        const ease = reducedMotion ? 1 : 1 - Math.exp(-deltaSeconds / 0.11);
        const x = MathUtils.clamp(frame.gazeX, -1, 1);
        const y = MathUtils.clamp(-frame.gazeY, -1, 1);
        const openness = MathUtils.clamp(frame.eyeOpen, 0, 1);
        for (const moveEye of moveEyes) moveEye(x, y, openness, frame.expression, ease);
        pivot.position.y = pivotHeight + frame.lift;
        pivot.rotation.set(frame.pitch, frame.yaw, frame.roll, "YXZ");
        pivot.scale.y = 1 + frame.stretch;
        symbols?.update(frame.status, deltaSeconds, reducedMotion, camera.right);
        target.draw(scene, camera);
      },
      resize(width: number, height: number) {
        if (disposed || width <= 0 || height <= 0) return;
        camera.right = (halfHeight * width) / height;
        camera.left = -camera.right;
        camera.updateProjectionMatrix();
        target.resize(width, height);
      },
      dispose,
    };
  } catch (error) {
    dispose();
    throw error;
  }
}
