import { createConverter } from '@deepseek-ai/libreoffice-kit';

const [method, options] = process.argv.slice(1);
const converter = await createConverter({ timeoutMs: 110000, maxInputBytes: 128 * 1024 * 1024 });
try {
  const request = JSON.parse(options);
  const result = await converter[method](request);
  console.log(JSON.stringify({ ...result, path: request.outputPath ?? request.outputDir }));
} finally {
  await converter.dispose();
}
