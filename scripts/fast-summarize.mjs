import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
const dir = process.argv[2] || "docs/fast-mode-data";
function read(name) {
  const [header, ...rows] = readFileSync(join(dir, name + ".csv"), "utf8")
    .trim()
    .split(/\r?\n/);
  const keys = header.split(",");
  return rows.map((line) => {
    const values = line.split(",");
    assert.equal(keys.length, values.length);
    return Object.fromEntries(keys.map((key, i) => [key, values[i]]));
  });
}
const req = read("requests"),
  reg = read("scripted"),
  bench = read("scheduler");
const env = JSON.parse(readFileSync(join(dir, "environment.json"), "utf8"));
const sum = (rows, key) => rows.reduce((s, r) => s + Number(r[key]), 0);
function stats(xs) {
  xs = xs.map(Number).sort((a, b) => a - b);
  const n = xs.length;
  return {
    n,
    min: xs[0],
    median: (xs[Math.floor((n - 1) / 2)] + xs[Math.floor(n / 2)]) / 2,
    p95: xs[Math.ceil(0.95 * n) - 1],
    max: xs[n - 1],
  };
}
function paired(rows, key) {
  const map = new Map();
  for (const row of rows) {
    const k = key(row);
    const pair = map.get(k) ?? {};
    assert(["fast", "normal"].includes(row.mode) && !pair[row.mode]);
    pair[row.mode] = row;
    map.set(k, pair);
  }
  for (const { fast, normal } of map.values())
    assert(fast && normal && fast.order !== normal.order);
  return [...map.values()];
}
const pairs = paired(req, (r) => [r.round, r.id, r.turn].join("/"));
for (const { fast, normal } of pairs) {
  for (const field of ["finishReason", "schemasSha256", "toolResults", "expandedToolResultsSha256"])
    assert.equal(fast[field], normal[field]);
  assert.equal(+normal.references, 0);
}
const regression = paired(reg, (r) => r.round + "/" + r.id);
for (const { normal, fast } of regression) {
  assert.equal(normal.skipped, fast.skipped);
  assert.equal(normal.passed, fast.passed);
}
const report = {
  pairedRequests: pairs.length,
  scenarios: {},
  completed: {},
  scripted: {},
  scheduler: {
    serial: stats(bench.map((r) => r.serialMs)),
    grouped: stats(bench.map((r) => r.groupedMs)),
    peak: stats(bench.map((r) => r.peak)),
    reductionPct: stats(bench.map((r) => 100 * (1 - r.groupedMs / r.serialMs))),
  },
};
for (const mode of ["normal", "fast"]) {
  const complete = req.filter((r) => r.mode === mode && r.finishReason === "stop");
  report.completed[mode] = {
    runs: complete.filter((r) => r.taskMsOnFinalTurn).length,
    tokens: sum(complete, "jsonTokens"),
    bytes: sum(complete, "bytes"),
    ms: sum(complete, "taskMsOnFinalTurn"),
    prefix: sum(complete, "previousPrefixTokens"),
    references: sum(complete, "references"),
  };
  const scripts = reg.filter((r) => r.mode === mode && r.skipped === "false");
  report.scripted[mode] = {
    executed: scripts.length,
    passed: scripts.filter((r) => r.passed === "true").length,
    ms: sum(scripts, "ms"),
    toolCalls: sum(scripts, "toolCalls"),
    failedToolCalls: sum(scripts, "failedToolCalls"),
    repeats: sum(scripts, "repeatedToolCalls"),
    skipped: [...new Set(reg.filter((r) => r.skipped === "true").map((r) => r.id))],
  };
}
for (const id of Object.keys(env.scenarios)) {
  const output = {};
  for (const mode of ["normal", "fast"]) {
    const rows = req.filter((r) => r.id === id && r.mode === mode);
    const first = rows.filter((r) => r.round === "1");
    assert.equal(rows.length, first.length * env.rounds);
    for (const r of rows) assert.equal(r.requestSha256, first[+r.turn - 1].requestSha256);
    const wallMs = stats(rows.filter((r) => r.taskMsOnFinalTurn).map((r) => r.taskMsOnFinalTurn));
    assert.equal(wallMs.n, env.rounds);
    output[mode] = {
      tokens: sum(first, "jsonTokens"),
      bytes: sum(first, "bytes"),
      prefix: sum(first, "previousPrefixTokens"),
      refs: sum(first, "references"),
      wallMs,
    };
  }
  output.reductionPct = 100 * (1 - output.fast.tokens / output.normal.tokens);
  report.scenarios[id] = output;
}
writeFileSync(join(dir, "summary.json"), JSON.stringify(report, null, 2) + "\n");
const { scenarios, ...totals } = report;
console.log(JSON.stringify(totals));
for (const [id, { normal: n, fast: f, reductionPct: p }] of Object.entries(scenarios))
  console.log(
    id,
    n.tokens,
    f.tokens,
    p.toFixed(3),
    n.prefix,
    f.prefix,
    f.refs,
    n.wallMs.median,
    f.wallMs.median,
  );
