import { Float32BufferAttribute, MathUtils, Mesh, Raycaster, Vector3 } from "three";

import { eyeShapes, shapeEye, type WelcomeExpression } from "./welcomeEyeShapes";

export type { WelcomeExpression } from "./welcomeEyeShapes";

export function prepareEye(eye: Mesh, body: Mesh, characterLeft: boolean) {
  const rest = eye.position.clone();
  const facePoint = eye.getWorldPosition(new Vector3());
  const ray = new Raycaster();
  ray.ray.direction.set(0, 0, -1);
  const travelX = 0.083;
  const travelY = 0.058;
  function depth(dx: number, dy: number) {
    ray.ray.origin.set(facePoint.x + dx, facePoint.y + dy, facePoint.z + 1);
    const hit = ray.intersectObject(body, false)[0];
    if (!hit) throw new Error("Welcome portrait eye lies outside its face");
    return hit.point.z;
  }

  const center = depth(0, 0);
  const left = depth(-travelX, 0);
  const right = depth(travelX, 0);
  const lower = depth(0, -travelY);
  const upper = depth(0, travelY);
  const slopeX = (right - left) / 2;
  const slopeY = (upper - lower) / 2;
  const curveX = (right + left) / 2 - center;
  const curveY = (upper + lower) / 2 - center;

  function surfaceOffset(x: number, y: number) {
    const u = x / travelX;
    const v = y / travelY;
    return u * (slopeX + u * curveX) + v * (slopeY + v * curveY);
  }

  const geometry = eye.geometry;
  const positions = geometry.getAttribute("position");
  geometry.computeBoundingBox();
  const size = geometry.boundingBox!.getSize(new Vector3());
  const halfWidth = size.x / 2;
  const halfHeight = size.y / 2;
  const inward = characterLeft ? -1 : 1;
  const names = eyeShapes.filter((name) => name !== "neutral");

  // Deform the original ink and keep its baked relief on the curved face.
  geometry.morphTargetsRelative = true;
  geometry.morphAttributes.position = names.map((name) => {
    const offsets = new Float32Array(positions.count * 3);
    for (let i = 0; i < positions.count; i++) {
      const x = positions.getX(i);
      const y = positions.getY(i);
      const [u, v] = shapeEye(name, x / halfWidth, y / halfHeight, inward);
      const targetX = u * halfWidth;
      const targetY = v * halfHeight;
      offsets[i * 3] = targetX - x;
      offsets[i * 3 + 1] = targetY - y;
      offsets[i * 3 + 2] = surfaceOffset(targetX, targetY) - surfaceOffset(x, y);
    }
    return new Float32BufferAttribute(offsets, 3);
  });
  eye.updateMorphTargets();
  const influences = eye.morphTargetInfluences!;
  const expressionWeights = new Float32Array(names.length);

  return (x: number, y: number, openness: number, expression: WelcomeExpression, ease: number) => {
    const depthOffset = x * (slopeX + x * curveX) + y * (slopeY + y * curveY);
    eye.position.set(rest.x + x * travelX, rest.y + y * travelY, rest.z + depthOffset);
    for (let i = 0; i < names.length; i++) {
      expressionWeights[i] = MathUtils.lerp(
        expressionWeights[i],
        Number(names[i] === expression),
        ease,
      );
      influences[i] = names[i] === "blink" ? 1 - openness : expressionWeights[i] * openness;
    }
  };
}
