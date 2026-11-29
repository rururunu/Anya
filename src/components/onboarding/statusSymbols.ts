import { DirectionalLight, Group, HemisphereLight, Mesh, type Material } from "three";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";
import { portraitStatuses, type PortraitStatus } from "./portraitStatus";

/** Soft studio lighting for the bevelled Blender status symbols. */
export function statusSymbolLights() {
  const lights = new Group();
  lights.add(new HemisphereLight(0xfffaf0, 0xa6adbe, 1.55));
  const key = new DirectionalLight(0xfff1dd, 2.3);
  key.position.set(-3, 5, 5);
  const rim = new DirectionalLight(0xe1edff, 1.45);
  rim.position.set(4, 2, -1);
  lights.add(key, rim);
  return lights;
}

export async function loadStatusSymbols(signal: AbortSignal) {
  const response = await fetch("/mascot/state-symbols.glb", { signal });
  if (!response.ok) throw new Error(`Cannot load status models (HTTP ${response.status})`);
  const bytes = await response.arrayBuffer();
  signal.throwIfAborted();
  const { scene: group } = await new GLTFLoader().parseAsync(bytes, "");
  const materials = new Set<Material>();
  const geometries = new Set<Mesh["geometry"]>();
  group.traverse((part) => {
    if (!(part instanceof Mesh)) return;
    geometries.add(part.geometry);
    for (const material of [part.material].flat()) materials.add(material);
  });
  let disposed = false;
  function dispose() {
    if (disposed) return;
    disposed = true;
    group.removeFromParent();
    for (const geometry of geometries) geometry.dispose();
    for (const material of materials) material.dispose();
  }

  try {
    signal.throwIfAborted();
    const models = portraitStatuses.map((status) => {
      const model = group.getObjectByName(`Symbol_${status}`);
      if (!model) throw new Error(`Missing status model: ${status}`);
      model.visible = false;
      const high = status === "idle" || status === "thinking" || status === "talking";
      model.position.set(0, 2.045 + (high ? 0.53 : -0.4), 1.02);
      model.rotation.set(0.04, -0.14, 0);
      // GLTF shares several paints across symbols. Give each symbol its own fade.
      const paints = new Map<Material, Material>();
      function prepare(original: Material) {
        const existing = paints.get(original);
        if (existing) return existing;
        const paint = original.clone();
        // MSAA coverage fades solid parts without pushing them into the transparent
        // render queue. Glass retains its authored translucency and draw order.
        if (!paint.transparent) paint.alphaToCoverage = true;
        paints.set(original, paint);
        materials.add(paint);
        return paint;
      }
      model.traverse((part) => {
        if (part instanceof Mesh) {
          part.material = Array.isArray(part.material)
            ? part.material.map(prepare)
            : prepare(part.material);
        }
      });
      return { status, model, high, paints, progress: 0 };
    });
    let initialized = false;
    return {
      group,
      update(
        status: PortraitStatus,
        deltaSeconds: number,
        reducedMotion: boolean,
        rightEdge: number,
      ) {
        if (disposed) return;
        group.position.x = rightEdge - 0.31;
        const instant = !initialized || reducedMotion;
        initialized = true;
        // Symbols in the same corner exchange in order so their depth buffers
        // never intersect. Different corners can shrink and grow concurrently.
        const target = models.find((entry) => entry.status === status)!;
        const step = Math.max(0, deltaSeconds);
        let delay = 0;
        for (const entry of models) {
          if (entry !== target && entry.high === target.high) {
            delay = Math.max(delay, entry.progress * 0.17);
          }
        }
        for (const entry of models) {
          const incoming = entry === target;
          const next = instant
            ? Number(incoming)
            : incoming
              ? Math.min(1, entry.progress + Math.max(0, step - delay) / 0.23)
              : Math.max(0, entry.progress - step / 0.17);
          if (entry.progress === next) continue;
          entry.progress = next;
          const eased = next * next * (3 - 2 * next);
          entry.model.visible = next > 0;
          entry.model.scale.setScalar(0.57 * (0.64 + 0.36 * eased));
          for (const [original, paint] of entry.paints) paint.opacity = original.opacity * eased;
        }
      },
      dispose,
    };
  } catch (error) {
    dispose();
    throw error;
  }
}
