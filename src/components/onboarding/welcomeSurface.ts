import { Mesh, MeshBasicMaterial, type Object3D } from "three";

/** Preserve the baked shading and give the compact portrait a warm porcelain finish. */
export function prepareWelcomeSurface(model: Object3D) {
  const materials = new Set<MeshBasicMaterial>();
  model.traverse((part) => {
    if (part instanceof Mesh && part.material instanceof MeshBasicMaterial) {
      materials.add(part.material);
    }
  });
  for (const material of materials) {
    if (material.name === "Soft porcelain") material.color.setRGB(1, 0.99, 0.965);
    if (material.name === "Satin ink") material.color.setRGB(0.73, 0.71, 0.68);
  }
}
