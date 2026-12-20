import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const out = resolve(process.argv[2] || "docs/fast-mode-data");
mkdirSync(out, { recursive: true });
const tmp = mkdtempSync(join(tmpdir(), "anya-regression-"));
const exe = resolve(
  "src-tauri/target/debug/anya-eval" + (process.platform === "win32" ? ".exe" : ""),
);
function run(command, args) {
  const result = spawnSync(command, args, { encoding: "utf8" });
  assert.equal(result.status, 0, result.stdout + result.stderr);
  return result.stdout + result.stderr;
}
const rows = ["round,order,mode,id,skipped,passed,ms,toolCalls,failedToolCalls,repeatedToolCalls"];
for (let round = 0; round < 4; round++) {
  for (const [order, mode] of (round % 2 ? ["fast", "normal"] : ["normal", "fast"]).entries()) {
    const dir = join(tmp, round + "-" + mode);
    run(exe, [
      "--tasks",
      resolve("eval/tasks"),
      "--results",
      dir,
      ...(mode === "fast" ? ["--fast"] : []),
    ]);
    const report = JSON.parse(readFileSync(join(dir, readdirSync(dir)[0]), "utf8"));
    assert.equal(report.options.fastMode, mode === "fast");
    for (const { id, skipped, passed, metrics: m } of report.results) {
      assert.match(id, /^[\w.-]+$/);
      rows.push(
        [
          round + 1,
          order + 1,
          mode,
          id,
          skipped,
          passed,
          m.durationMs,
          m.toolCalls,
          m.failedToolCalls,
          m.repeatedToolCalls,
        ].join(","),
      );
    }
  }
}
writeFileSync(join(out, "scripted.csv"), rows.join("\n") + "\n");
const timings = ["round,serialMs,groupedMs,peak"];
for (let i = 1; i <= 12; i++) {
  const text = run("cargo", [
    "test",
    "--manifest-path",
    "src-tauri/Cargo.toml",
    "--features",
    "eval-cli",
    "--lib",
    "mixed_batch_bounds_concurrency",
    "--",
    "--nocapture",
  ]);
  const [, a, b, p] = text.match(/mixed batch: serial=([\d.]+)ms, grouped=([\d.]+)ms, peak=(\d+)/);
  timings.push([i, a, b, p].join(","));
}
writeFileSync(join(out, "scheduler.csv"), timings.join("\n") + "\n");
