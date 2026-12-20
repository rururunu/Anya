import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

export function compare(pairs) {
  assert(pairs.length);
  const model = pairs[0][0].options.model;
  assert(model);
  const totals = [0, 1].map(() => ({
    tokens: 0,
    ms: 0,
    passed: 0,
    input: 0,
    cached: 0,
    cacheComplete: true,
  }));
  let retained = 0;
  const regressions = [];
  let keys;
  for (const [round, pair] of pairs.entries()) {
    assert.equal(pair.length, 2);
    const maps = pair.map(({ options, results }, i) => {
      assert.equal(options.provider, "live");
      assert.equal(options.model, model);
      assert.equal(options.fastMode, Boolean(i));
      assert(options.challenges && options.compact && options.seeds === 1);
      const map = new Map();
      for (const { id, seed, skipped, passed, metrics: m } of results) {
        assert(id && seed === 0 && skipped === false && !map.has(id));
        assert.equal(typeof passed, "boolean");
        assert(
          m.tokenUsageReported && m.modelCalls > 0 && m.usageCalls === m.modelCalls,
          "Incomplete usage for " + id,
        );
        assert(
          [m.inputTokens, m.outputTokens, m.durationMs].every(
            (n) => Number.isSafeInteger(n) && n >= 0,
          ),
        );
        assert(m.inputTokens && m.durationMs);
        totals[i].input += m.inputTokens;
        if (
          m.cacheUsageCalls === m.modelCalls &&
          Number.isSafeInteger(m.cachedInputTokens) &&
          m.cachedInputTokens >= 0 &&
          m.cachedInputTokens <= m.inputTokens
        ) {
          totals[i].cached += m.cachedInputTokens;
        } else {
          totals[i].cacheComplete = false;
        }
        totals[i].tokens += m.inputTokens + m.outputTokens;
        totals[i].ms += m.durationMs;
        totals[i].passed += Number(passed);
        map.set(id, passed);
      }
      assert(map.size);
      keys ??= [...map.keys()].sort();
      assert.deepEqual([...map.keys()].sort(), keys);
      return map;
    });
    for (const [id, passed] of maps[0]) {
      if (!passed) continue;
      if (maps[1].get(id)) retained++;
      else regressions.push({ round, id });
    }
  }
  for (const total of totals) {
    if (!total.cacheComplete) total.cached = null;
    total.uncached = total.cacheComplete ? total.input - total.cached : null;
    total.hitRate = total.cacheComplete ? total.cached / total.input : null;
  }
  const [normal, fast] = totals;
  const cacheGuard =
    normal.cacheComplete && fast.cacheComplete
      ? fast.hitRate >= normal.hitRate && fast.uncached <= normal.uncached
      : null;
  assert(normal.passed, "No baseline successes");
  const retention = retained / normal.passed;
  const tokenRatio = fast.tokens / normal.tokens;
  const timeRatio = fast.ms / normal.ms;
  return {
    model,
    distinctTasks: keys.length,
    rounds: pairs.length,
    normal,
    fast,
    regressions,
    retention,
    tokenRatio,
    timeRatio,
    cacheGuard,
    hitRateDeltaPp: cacheGuard === null ? null : (fast.hitRate - normal.hitRate) * 100,
    sampleMeetsTargets:
      cacheGuard === true && retention >= 0.95 && tokenRatio <= 0.5 && timeRatio <= 0.5,
  };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [, , binary, tasks = "eval/live_tasks", count = "4"] = process.argv;
  assert(
    binary && Number.isSafeInteger(+count) && +count > 0 && +count % 2 === 0,
    "Usage: node scripts/fast-eval.mjs BINARY [TASKS] [EVEN_ROUNDS]",
  );
  for (const name of ["ANYA_EVAL_ENDPOINT", "ANYA_EVAL_API_KEY", "ANYA_EVAL_MODEL"]) {
    assert(process.env[name]?.trim(), "Missing " + name);
  }
  const root = resolve("eval/results", "fast-" + Date.now());
  const pairs = [];
  for (let round = 0; round < +count; round++) {
    const pair = [];
    for (const mode of round % 2 ? [1, 0] : [0, 1]) {
      const dir = join(root, String(round), mode ? "fast" : "normal");
      mkdirSync(dir, { recursive: true });
      const run = spawnSync(
        resolve(binary),
        ["--live", "--tasks", resolve(tasks), "--results", dir, ...(mode ? ["--fast"] : [])],
        { stdio: "inherit" },
      );
      if (run.error) throw run.error;
      assert([0, 1].includes(run.status));
      const reports = readdirSync(dir).filter((f) => /^eval-.*\.json$/.test(f));
      assert.equal(reports.length, 1);
      pair[mode] = JSON.parse(readFileSync(join(dir, reports[0]), "utf8"));
    }
    pairs.push(pair);
  }
  const summary = compare(pairs);
  writeFileSync(join(root, "summary.json"), JSON.stringify(summary, null, 2));
  console.log(root, summary);
  if (!summary.sampleMeetsTargets) process.exitCode = 1;
}
