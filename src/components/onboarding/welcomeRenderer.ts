import { NoToneMapping, SRGBColorSpace, WebGLRenderer, type Camera, type Scene } from "three";

let sidebarRenderer: WebGLRenderer | undefined;
let sidebarPortraits = 0;

function createRenderer(canvas?: HTMLCanvasElement) {
  const gl = new WebGLRenderer({
    canvas,
    alpha: true,
    antialias: true,
    powerPreference: "low-power",
  });
  gl.outputColorSpace = SRGBColorSpace;
  gl.toneMapping = NoToneMapping;
  gl.setClearColor(0, 0);
  return gl;
}

export function createPortraitRenderer(canvas: HTMLCanvasElement, shared: boolean) {
  const output = shared ? canvas.getContext("2d") : null;
  if (shared && !output) throw new Error("Cannot display sidebar portrait");
  const gl = shared ? (sidebarRenderer ??= createRenderer()) : createRenderer(canvas);
  // WebGL context loss on the shared canvas should also activate each row's fallback.
  function onSharedContextLost() {
    canvas.dispatchEvent(new Event("webglcontextlost", { cancelable: true }));
  }
  if (output) {
    sidebarPortraits++;
    gl.domElement.addEventListener("webglcontextlost", onSharedContextLost);
  }
  return {
    resize(width: number, height: number) {
      // Supersample the small portrait so the rounded eyes also read cleanly at 1x DPI.
      if (output) {
        canvas.width = width * 2;
        canvas.height = height * 2;
        output.globalCompositeOperation = "copy";
      } else {
        gl.setDrawingBufferSize(width, height, 2);
      }
    },
    draw(scene: Scene, camera: Camera) {
      if (
        output &&
        (gl.domElement.width !== canvas.width || gl.domElement.height !== canvas.height)
      ) {
        gl.setDrawingBufferSize(canvas.width / 2, canvas.height / 2, 2);
      }
      gl.render(scene, camera);
      // Copy before another row renders into this same drawing buffer.
      output?.drawImage(gl.domElement, 0, 0);
    },
    dispose() {
      if (output) {
        gl.domElement.removeEventListener("webglcontextlost", onSharedContextLost);
        if (--sidebarPortraits > 0) return;
        sidebarRenderer = undefined;
      }
      gl.dispose();
      if (output) gl.forceContextLoss();
    },
  };
}
