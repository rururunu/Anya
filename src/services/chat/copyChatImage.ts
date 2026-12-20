export async function copyChatImage(src: string) {
  // Start writing during the click so WebKit retains user activation.
  await navigator.clipboard.write([new ClipboardItem({ "image/png": asPng(src) })]);
}

async function asPng(src: string): Promise<Blob> {
  const response = await fetch(src);
  if (!response.ok) throw new Error("Cannot read image");
  const blob = await response.blob();
  if (blob.type === "image/png") return blob;

  const bitmap = await createImageBitmap(blob);
  const canvas = document.createElement("canvas");
  try {
    canvas.width = bitmap.width;
    canvas.height = bitmap.height;
    const context = canvas.getContext("2d");
    if (!context) throw new Error("Canvas unavailable");
    context.drawImage(bitmap, 0, 0);
  } finally {
    bitmap.close();
  }
  return new Promise((resolve, reject) => {
    canvas.toBlob(
      (png) => (png ? resolve(png) : reject(new Error("PNG encoding failed"))),
      "image/png",
    );
  });
}
