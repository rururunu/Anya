import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFile, mkdir, mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

const manifests = [
  "package.json",
  "src-tauri/tauri.conf.json",
  "src-tauri/Cargo.toml",
  "src-tauri/Cargo.lock",
];
const read = (dir, file) => readFile(join(dir, file), "utf8");
const windowsOnly = { skip: process.platform !== "win32" };

function names(version) {
  const installer = "Anya_" + version + "_x64.msi";
  return [
    installer,
    installer + ".sig",
    "Anya-office-test.zip",
    "Anya-deno-test.zip",
    "latest.json",
  ].sort();
}

async function fixture(t, configured = "0.3.2") {
  const dir = await mkdtemp(join(tmpdir(), "Anya packaging test "));
  t.after(() => rm(dir, { recursive: true, force: true }));
  for (const path of ["src-tauri", "scripts", "release/v0.3.2"]) {
    await mkdir(join(dir, path), { recursive: true });
  }
  await copyFile(new URL("../pack-release.ps1", import.meta.url), join(dir, "pack-release.ps1"));
  const json = (data) => JSON.stringify(data, null, 2) + "\n";
  const data = [
    json({ name: "Anya", version: configured }),
    json({ productName: "Anya", version: configured }),
    '[package]\nname = "peek"\nversion = "' + configured + '"\n[dependencies]\nsample = "1.0"\n',
    'version = 4\n\n[[package]]\nname = "sample"\nversion = "1.0"\n\n[[package]]\nname = "peek"\nversion = "' +
      configured +
      '"\ndependencies = ["sample"]\n',
  ];
  for (const [i, file] of manifests.entries()) await writeFile(join(dir, file), data[i]);
  const latest = json({ version: "0.3.2", notes: "old notes" });
  for (const file of names("0.3.2")) {
    await writeFile(
      join(dir, "release/v0.3.2", file),
      file === "latest.json" ? latest : "published " + file,
    );
  }
  await writeFile(join(dir, "release/latest.json"), latest);
  await writeFile(
    join(dir, "scripts/tauri-build.mjs"),
    [
      'import { readFileSync, writeFileSync } from "node:fs";',
      "const manifests = " + JSON.stringify(manifests) + ";",
      'writeFileSync("captured-build.json", JSON.stringify(manifests.map((f) => readFileSync(f, "utf8"))));',
      'if (process.env.ANYA_FIXTURE_FAIL === "build") process.exit(1);',
    ].join("\n"),
  );
  await writeFile(
    join(dir, "scripts/generate-latest-json.mjs"),
    [
      'import { mkdir, readFile, writeFile } from "node:fs/promises";',
      'import { join } from "node:path";',
      'import { parseArgs } from "node:util";',
      'const { values } = parseArgs({options: Object.fromEntries(["tag","notes-file","out-dir","previous-msi"].map((key) => [key, {type:"string"}]))});',
      "const version = values.tag.slice(1);",
      'const notes = await readFile(values["notes-file"], "utf8");',
      'await writeFile("captured-generator.json", JSON.stringify({notes, version, previous: values["previous-msi"]}));',
      'const dir = join(values["out-dir"], values.tag);',
      "await mkdir(dir, {recursive: true});",
      "const latest = JSON.stringify({version, notes});",
      'await writeFile(join(values["out-dir"], "latest.json"), latest);',
      'if (process.env.ANYA_FIXTURE_FAIL === "stage") process.exit(1);',
      names.toString(),
      'for (const name of names(version)) await writeFile(join(dir, name), name === "latest.json" ? latest : name);',
    ].join("\n"),
  );
  return dir;
}

function pack(dir, { notes, input, fail = "" } = {}) {
  const script = join(dir, "pack-release.ps1");
  const args = ["-NoLogo", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script];
  if (notes !== undefined) args.push("-Notes", notes);
  const run = spawnSync("powershell.exe", args, {
    cwd: tmpdir(),
    encoding: "utf8",
    windowsHide: true,
    input,
    timeout: 30_000,
    env: { ...process.env, ANYA_FIXTURE_FAIL: fail },
  });
  if (run.error) throw run.error;
  return { status: run.status, log: run.stdout + run.stderr };
}

test(
  "packaging preserves notes, increments the version and uses the staged MSI baseline",
  windowsOnly,
  async (t) => {
    const dir = await fixture(t);
    const notes = '优化「工作台」 & 100% > 90%，保留 $() / : * ?\n第二行 "快捷键"';
    const result = pack(dir, { notes });
    assert.equal(result.status, 0, result.log);
    const { previous, ...captured } = JSON.parse(await read(dir, "captured-generator.json"));
    assert.equal(previous, join(dir, "release", "v0.3.2", "Anya_0.3.2_x64.msi"));
    assert.deepEqual(captured, { version: "0.3.3", notes });
    const build = JSON.parse(await read(dir, "captured-build.json"));
    for (const [index, file] of manifests.entries()) {
      assert.equal(await read(dir, file), build[index]);
      assert.match(build[index], /0\.3\.3/);
      assert.doesNotMatch(build[index], /0\.3\.2/);
    }
    const versionDir = join(dir, "release/v0.3.3");
    assert.deepEqual((await readdir(versionDir)).sort(), names("0.3.3"));
    assert.deepEqual(JSON.parse(await read(versionDir, "latest.json")), captured);
    assert.equal(await read(dir, "release/latest.json"), await read(versionDir, "latest.json"));
    assert.equal(
      await read(dir, "release/v0.3.2/Anya_0.3.2_x64.msi"),
      "published Anya_0.3.2_x64.msi",
    );
  },
);

test(
  "interactive packaging accepts notes and honors a future configured version",
  windowsOnly,
  async (t) => {
    const dir = await fixture(t, "0.4.0");
    const result = pack(dir, { input: "UI updates\r\n" });
    assert.equal(result.status, 0, result.log);
    assert.deepEqual(JSON.parse(await read(dir, "release/v0.4.0/latest.json")), {
      version: "0.4.0",
      notes: "UI updates",
    });
  },
);

for (const fail of ["build", "stage"]) {
  test(
    "failed " + fail + " restores versions and preserves the published release",
    windowsOnly,
    async (t) => {
      const dir = await fixture(t);
      const previous = await Promise.all(manifests.map((file) => read(dir, file)));
      const oldLatest = await read(dir, "release/latest.json");
      const result = pack(dir, { notes: "A test release", fail });
      assert.notEqual(result.status, 0, result.log);
      assert.deepEqual(await Promise.all(manifests.map((file) => read(dir, file))), previous);
      assert.equal(await read(dir, "release/latest.json"), oldLatest);
      assert.deepEqual((await readdir(join(dir, "release"))).sort(), ["latest.json", "v0.3.2"]);
      assert.equal(
        await read(dir, "release/v0.3.2/Anya_0.3.2_x64.msi"),
        "published Anya_0.3.2_x64.msi",
      );
    },
  );
}
