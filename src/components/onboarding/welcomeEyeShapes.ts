// Coordinates are in half-widths and half-heights of the Blender ink mesh.
// Positive y points up. "inward" points toward the bridge of the nose.
type Contour = (x: number, y: number, inward: number) => [number, number];

const contours = {
  neutral: (x, y) => [x, y],
  blink: (x, y) => [1.18 * x, 0.24 * y],
  curious: (x, y) => [1.06 * x, 1.03 * y + 0.04],
  bright: (x, y) => [1.16 * x, 1.05 * y + 0.06],
  startled: (x, y) => [1.24 * x, 1.13 * y + 0.025],
  thoughtful: (x, y) => [1.03 * x - 0.1 * y, 0.98 * y],
  attentive: (x, y) => [x, 0.92 * y],
  focused: (x, y, inward) => [1.6 * x + 0.37 * inward * y, 0.29 * y - 0.5 * inward * x],
  steady: (x, y) => [1.57 * x, 0.31 * y],
  cancelled: (x, y, inward) => [1.38 * x, 0.24 * y + 0.08 * inward * x],
  // A level upper lid and a rounded, weighted lower edge.
  reading: (x, y) => [1.49 * x, (y >= 0 ? 0.21 : 0.55) * y + 0.13 * x * x - 0.1],
  watching: (x, y) => [x, 0.87 * y],
  expectant: (x, y) => [1.7 * x, 0.9 * y],
  // The arms of the chevron meet at a rounded point facing the nose.
  concerned: (x, y, inward) => [
    0.72 * x + inward * (1.11 - 2.35 * Math.sqrt(y * y + 0.012)),
    0.94 * y,
  ],
  smile: (x, y) => [1.84 * x, 0.46 * y + 0.51 - 1.1 * x * x],
  speaking: (x, y) => [1.1 * x, 0.86 * y],
} satisfies Record<string, Contour>;

export type WelcomeExpression = Exclude<keyof typeof contours, "blink">;
export const eyeShapes = Object.keys(contours) as (keyof typeof contours)[];

export function shapeEye(shape: keyof typeof contours, x: number, y: number, inward: number) {
  return contours[shape](x, y, inward);
}

// Sample the rounded oblong of the original ink for the 2D renderer.
function fallbackPath(shape: keyof typeof contours, inward: number) {
  const points: string[] = [];
  for (let i = 0; i < 80; i++) {
    const angle = (i * Math.PI) / 40;
    const c = Math.cos(angle);
    const s = Math.sin(angle);
    const x = Math.sign(c) * Math.abs(c) ** 0.78;
    const y = Math.sign(s) * Math.abs(s) ** 0.78;
    const [u, v] = shapeEye(shape, x, y, inward);
    points.push(`${(u * 14.3).toFixed(2)},${(-v * 30.1).toFixed(2)}`);
  }
  return `M${points.join("L")}Z`;
}

export const fallbackEyePaths = Object.fromEntries(
  eyeShapes.map((shape) => [shape, [fallbackPath(shape, 1), fallbackPath(shape, -1)]]),
) as Record<keyof typeof contours, [string, string]>;
