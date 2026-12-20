import test from "node:test";
import assert from "node:assert/strict";
import { compare } from "./fast-eval.mjs";

function fixture() {
  return [
    [false, true].map((fastMode) => ({
      options: {
        model: "mock",
        provider: "live",
        fastMode,
        challenges: true,
        compact: true,
        seeds: 1,
      },
      results: Array.from({ length: 20 }, (_, n) => ({
        id: String(n),
        seed: 0,
        skipped: false,
        passed: !fastMode || n > 0,
        metrics: {
          inputTokens: fastMode ? 40 : 80,
          outputTokens: fastMode ? 10 : 20,
          durationMs: fastMode ? 50 : 100,
          tokenUsageReported: true,
          modelCalls: 2,
          usageCalls: 2,
          cacheUsageCalls: 2,
          cachedInputTokens: fastMode ? 30 : 60,
        },
      })),
    })),
  ];
}

test("inclusive thresholds and failed task costs", () => {
  assert.equal(compare(fixture()).sampleMeetsTargets, true);
  for (const key of ["inputTokens", "durationMs"]) {
    const pairs = fixture();
    pairs[0][1].results[0].metrics[key]++;
    assert.equal(compare(pairs).sampleMeetsTargets, false);
  }
  const pairs = fixture();
  pairs[0][1].results[1].passed = false;
  assert.equal(compare(pairs).sampleMeetsTargets, false);
});

test("rejects partial usage, unpaired tasks, scripted runs and differing models", () => {
  for (const change of [
    (r) => r.results[0].metrics.usageCalls--,
    (r) => r.results.pop(),
    (r) => (r.options.provider = "scripted"),
    (r) => (r.options.model = "other"),
  ]) {
    const pairs = fixture();
    change(pairs[0][1]);
    assert.throws(() => compare(pairs));
  }
});

test("cache hit rate is input weighted and missing counts cannot pass", () => {
  const pairs = fixture();
  const m = pairs[0][1].results[0].metrics;
  m.inputTokens = 20;
  m.cachedInputTokens = 15;
  const summary = compare(pairs);
  assert.equal(summary.fast.uncached, 195);
  assert.equal(summary.fast.hitRate, 0.75);
  m.cachedInputTokens = 14;
  assert.equal(compare(pairs).sampleMeetsTargets, false);
  m.cacheUsageCalls--;
  assert.equal(compare(pairs).fast.hitRate, null);
  assert.equal(compare(pairs).cacheGuard, null);
  assert.equal(compare(pairs).sampleMeetsTargets, false);
});

test("more uncached work fails even when hit rate rises", () => {
  const pairs = fixture();
  for (const { metrics } of pairs[0][0].results) {
    metrics.inputTokens = 10;
    metrics.outputTokens = 90;
    metrics.cachedInputTokens = 5;
  }
  assert.equal(compare(pairs).cacheGuard, false);
});
