import assert from "node:assert/strict";
import { execFile, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, readdirSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir, cpus, release, platform } from "node:os";
import { join, resolve } from "node:path";
import { promisify } from "node:util";

const root = resolve(process.argv[2] || "docs/fast-mode-data");
mkdirSync(root, { recursive: true });
const tmp = mkdtempSync(join(tmpdir(), "anya-replay-"));
const tasks = join(tmp, "tasks");
mkdirSync(tasks);
const suffix = process.platform === "win32" ? ".exe" : "";
const exe = resolve("src-tauri/target/debug/anya-eval" + suffix);
const counter = resolve("src-tauri/target/debug/examples/fast_request_tokens" + suffix);
const hash = (data) => createHash("sha256").update(data).digest("hex");
const scenarios = {
  direct: [0, []],
  single: [180, ["a"]],
  unique4: [180, ["abcd"]],
  short4: [2, ["aaaa"]],
  near4: [180, ["abcd"]],
  half4: [180, ["abab"]],
  repeat2: [180, ["aa"]],
  repeat4: [180, ["aaaa"]],
  repeat8: [180, ["aaaaaaaa"]],
  cross: [180, ["ab", "ab", "ab"]],
};
for (const [id, [lines, batches]] of Object.entries(scenarios)) {
  const setupFiles = [...new Set(batches.join(""))].map((key) => ({
    path: key + ".txt",
    content: Array.from(
      { length: lines },
      (_, i) =>
        "export const value_" +
        i +
        " = " +
        i +
        "; // sample " +
        (id === "near4" && i > 0 ? "a" : key) +
        "\n",
    ).join(""),
  }));
  const task = {
    id,
    prompt:
      "Case " +
      id +
      ": " +
      (lines
        ? "Inspect the project text files using read_file. Report what they contain. Do not edit any files."
        : "Reply with OK."),
    setupFiles,
    assertions: [
      { type: "finishReason", reason: id === "repeat8" ? "no_progress" : "stop" },
      ...(lines ? [{ type: "toolCalled", name: "read_file" }] : []),
    ],
  };
  writeFileSync(join(tasks, id + ".json"), JSON.stringify(task));
}
let captures;
const server = createServer(async (req, res) => {
  try {
    let raw = "";
    for await (const part of req) raw += part;
    const body = JSON.parse(raw);
    const id = body.messages
      .find((m) => m.role === "user" && m.content.startsWith("Case "))
      ?.content.match(/^Case (\w+):/)[1];
    assert(id && scenarios[id], id);
    const history = captures.get(id) ?? [];
    captures.set(id, history);
    const turn = history.length;
    const batches = scenarios[id][1];
    assert(turn <= batches.length, "Unexpected extra turn for " + id);
    history.push(raw);
    const group = batches[turn];
    const message = group
      ? {
          content: "",
          tool_calls: [...group].map((key, n) => ({
            id: "call-" + turn + "-" + n,
            type: "function",
            function: {
              name: "read_file",
              arguments: JSON.stringify({ path: key + ".txt", limit: 200 }),
            },
          })),
        }
      : { content: id === "direct" ? "OK" : "OK. The inspected files contain sample constants." };
    res.end(
      JSON.stringify({ choices: [{ message, finish_reason: group ? "tool_calls" : "stop" }] }),
    );
  } catch (e) {
    console.error(e);
    res.writeHead(400);
    res.end();
  }
});
const records = [];
const rounds = 6;
await new Promise((ok) => server.listen(0, "127.0.0.1", ok));
try {
  for (let round = 1; round <= rounds; round++) {
    for (const [order, mode] of (round % 2 ? ["normal", "fast"] : ["fast", "normal"]).entries()) {
      captures = new Map();
      const dir = join(tmp, round + "-" + mode);
      await promisify(execFile)(
        exe,
        ["--live", "--tasks", tasks, "--results", dir, ...(mode === "fast" ? ["--fast"] : [])],
        {
          env: {
            ...process.env,
            ANYA_EVAL_ENDPOINT: "http://127.0.0.1:" + server.address().port,
            ANYA_EVAL_MODEL: "local-replay",
            ANYA_EVAL_API_KEY: "local-only",
          },
        },
      );
      const report = JSON.parse(readFileSync(join(dir, readdirSync(dir)[0]), "utf8"));
      assert.equal(report.results.length, Object.keys(scenarios).length);
      for (const { id, metrics: m, passed, skipped } of report.results) {
        const trace = captures.get(id);
        assert(passed && !skipped);
        assert.equal(m.failedToolCalls, 0, id);
        assert.equal(m.toolCalls, scenarios[id][1].join("").length);
        assert.equal(trace.length, id === "repeat8" ? 1 : scenarios[id][1].length + 1);
        records.push({ round, order: order + 1, mode, id, ms: m.durationMs, trace });
      }
    }
  }
} finally {
  server.close();
}

// Count each distinct trace only once. No server usage fields are synthesized.
const unique = [...new Set(records.map((r) => JSON.stringify(r.trace)))];
const run = spawnSync(counter, [], {
  input: unique.join("\n") + "\n",
  encoding: "utf8",
  maxBuffer: 32 * 1024 * 1024,
});
assert.equal(run.status, 0, run.stderr);
const counts = new Map(
  run.stdout
    .trim()
    .split("\n")
    .map((line, i) => [unique[i], JSON.parse(line)]),
);
const rows = [
  "round,order,mode,id,finishReason,turn,taskMsOnFinalTurn,bytes,jsonTokens,previousPrefixTokens,toolResults,references,requestSha256,expandedToolResultsSha256,schemasSha256",
];
const pairs = new Map();
for (const { round, order, mode, id, ms, trace } of records) {
  const measured = counts.get(JSON.stringify(trace));
  for (const [i, raw] of trace.entries()) {
    const body = JSON.parse(raw);
    const outputs = [];
    let refs = 0;
    for (const msg of body.messages.filter((m) => m.role === "tool")) {
      const pointer = msg.content.match(/^\[Identical to tool result #(\d+) in this request\.\]$/);
      if (pointer) refs++;
      const content = pointer ? outputs[Number(pointer[1]) - 1]?.content : msg.content;
      assert(content && content.includes("value_0"), id);
      outputs.push({ call: msg.tool_call_id, content });
    }
    assert.equal(outputs.length, scenarios[id][1].slice(0, i).join("").length);
    const digest = hash(JSON.stringify(outputs));
    const schemas = hash(JSON.stringify(body.tools ?? []));
    const k = [round, id, i].join("/");
    if (pairs.has(k)) assert.deepEqual(pairs.get(k), [digest, schemas], k);
    else pairs.set(k, [digest, schemas]);
    const { tokens, prefix } = measured[i];
    rows.push(
      [
        round,
        order,
        mode,
        id,
        id === "repeat8" ? "no_progress" : "stop",
        i + 1,
        i === trace.length - 1 ? ms : "",
        Buffer.byteLength(raw),
        tokens,
        prefix,
        outputs.length,
        refs,
        hash(raw),
        digest,
        schemas,
      ].join(","),
    );
  }
}
writeFileSync(join(root, "requests.csv"), rows.join("\n") + "\n");
const files = [
  "src-tauri/src/core/token/assets/deepseek-v4-tokenizer.json",
  "src-tauri/src/core/chat/agent_loop/fast.rs",
  "src-tauri/src/core/chat/agent_loop/tools.rs",
  "src-tauri/src/core/chat/agent_loop_tests.rs",
  "src-tauri/src/core/chat/eval_live.rs",
  "src-tauri/src/core/chat/eval_harness.rs",
  "src-tauri/examples/fast_request_tokens.rs",
  "scripts/fast-replay.mjs",
  "scripts/fast-regression.mjs",
];
writeFileSync(
  join(root, "environment.json"),
  JSON.stringify(
    {
      date: new Date(),
      platform: platform(),
      release: release(),
      cpu: cpus()[0].model,
      logicalCpus: cpus().length,
      node: process.version,
      rust: spawnSync("rustc", ["-V"], { encoding: "utf8" }).stdout.trim(),
      head: spawnSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" }).stdout.trim(),
      profile: "debug eval-cli, working tree with local changes",
      binarySha256: hash(readFileSync(exe)),
      files: Object.fromEntries(files.map((f) => [f, hash(readFileSync(f))])),
      rounds,
      scenarios,
    },
    null,
    2,
  ) + "\n",
);
console.log(records.length, "runs", rows.length - 1, "requests", unique.length, "distinct traces");
