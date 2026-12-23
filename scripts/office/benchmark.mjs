import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { performance } from "node:perf_hooks";
import assert from "node:assert/strict";
const runtime = await import(process.argv[2] || "./runtime.mjs");
const root = await mkdtemp(join(tmpdir(), "anya-bench-"));
try {
  const book = new runtime.ExcelJS.Workbook();
  const sheet = book.addWorksheet("Data");
  const rows = Number(process.env.ANYA_BENCH_ROWS || 10000);
  for (let i = 0; i < rows; i++) sheet.addRow([i, "Item " + (i % 50)]);
  const x = join(root, "sample.xlsx");
  await book.xlsx.writeFile(x);
  const w = join(root, "sample.docx");
  await runtime.saveDocx(
    new runtime.docx.Document({
      sections: [
        {
          children: Array.from(
            { length: 100 },
            (_, i) => new runtime.docx.Paragraph({ text: "Page " + i, pageBreakBefore: i > 0 }),
          ),
        },
      ],
    }),
    w,
  );
  const ppt = new runtime.pptxgen();
  for (let i = 0; i < 30; i++) ppt.addSlide().addText("Title " + i, { x: 1, y: 1, w: 5, h: 1 });
  const p = join(root, "sample.pptx");
  await runtime.savePresentation(ppt, p);
  for (const [path, total] of [
    [x, rows * 2],
    [w, 100],
    [p, 30],
  ]) {
    const start = performance.now();
    const reads = [{ limit: 5 }, { offset: 6, limit: 5 }, { offset: 11, limit: 5 }];
    const results = runtime.readOfficeBatch ? await runtime.readOfficeBatch(path, reads) : [];
    if (!runtime.readOfficeBatch)
      for (const opts of reads) results.push(await runtime.readOffice(path, opts));
    assert.equal(results[2].total, total);
    assert.equal(results[2].offset, 11);
    assert.equal(results[2].records.length, 5);
    const mid = performance.now();
    assert.ok((await runtime.validateOffice(path)).valid);
    console.log(
      JSON.stringify({
        format: results[0].format,
        total,
        read3ms: Math.round(mid - start),
        validateMs: Math.round(performance.now() - mid),
      }),
    );
  }
} finally {
  await rm(root, { recursive: true, force: true });
}
