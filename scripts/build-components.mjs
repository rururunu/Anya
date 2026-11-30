import { createHash, randomUUID } from "node:crypto";
import { createReadStream, createWriteStream } from "node:fs";
import { mkdir, readdir, readFile, rename, rm, stat, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { Readable } from "node:stream";
import { pipeline } from "node:stream/promises";
import { fileURLToPath } from "node:url";
import JSZip from "jszip";

const root = fileURLToPath(new URL("../", import.meta.url));
const platform = `${process.platform}-${process.arch}`;
const targets = {
  "win32-x64": "x86_64-pc-windows-msvc",
  "win32-arm64": "aarch64-pc-windows-msvc",
  "darwin-x64": "x86_64-apple-darwin",
  "darwin-arm64": "aarch64-apple-darwin",
  "linux-x64": "x86_64-unknown-linux-gnu",
  "linux-arm64": "aarch64-unknown-linux-gnu",
};
const target = targets[platform];
if (!target) throw new Error(`Unsupported component platform: ${platform}`);
const assetsDir = join(root, "release/components");
const manifestFile = join(root, "src-tauri/resources/components.json");
const exeSuffix = process.platform === "win32" ? ".exe" : "";
const denoFile = join(root, "src-tauri/binaries", `deno-${target}${exeSuffix}`);
const officeDir = join(root, "src-tauri/resources/office");

async function sha256(file) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(file)) hash.update(chunk);
  return hash.digest("hex");
}

async function listFiles(directory, prefix = "") {
  const paths = [];
  for (const entry of await readdir(directory, { withFileTypes: true })) {
    const path = prefix + entry.name;
    if (entry.isDirectory())
      paths.push(...(await listFiles(join(directory, entry.name), path + "/")));
    else if (entry.isFile()) paths.push(path);
    else throw new Error(`Unexpected component file type: ${path}`);
  }
  return paths;
}

async function buildComponent(name, paths, sourcePath, previous) {
  const files = [];
  for (const path of paths.sort()) {
    const source = sourcePath(path);
    const { size, mode } = await stat(source);
    const file = { path, size, sha256: await sha256(source) };
    if (process.platform !== "win32" && mode & 0o111) file.executable = true;
    files.push(file);
  }
  const version = createHash("sha256").update(JSON.stringify(files)).digest("hex");
  const asset = `Anya-${name}-${platform}-${version}.zip`;
  const output = join(assetsDir, asset);
  if (
    previous?.version === version &&
    previous.asset === asset &&
    (await sha256(output).catch(() => "")) === previous.sha256
  )
    return previous;

  const zip = new JSZip();
  for (const file of files) {
    // Open lazily: Office contains more files than many hosts' open-file limit.
    const stream = Readable.from(
      (async function* () {
        yield* createReadStream(sourcePath(file.path));
      })(),
    );
    zip.file(file.path, stream, { date: new Date("2000-01-01T00:00:00Z"), createFolders: false });
  }
  const temporary = output + "." + randomUUID() + ".tmp";
  try {
    await pipeline(
      zip.generateNodeStream({
        streamFiles: true,
        compression: "DEFLATE",
        compressionOptions: { level: 6 },
      }),
      createWriteStream(temporary, { flags: "wx" }),
    );
    await rename(temporary, output);
  } finally {
    await rm(temporary, { force: true });
  }
  return { version, asset, size: (await stat(output)).size, sha256: await sha256(output), files };
}

await mkdir(assetsDir, { recursive: true });
await mkdir(dirname(manifestFile), { recursive: true });
const previous = JSON.parse(await readFile(manifestFile, "utf8").catch(() => "{}"));
const deno = await buildComponent(
  "deno",
  [`deno${exeSuffix}`],
  () => denoFile,
  previous.components?.deno,
);
const office = await buildComponent(
  "office",
  await listFiles(officeDir),
  (path) => join(officeDir, path),
  previous.components?.office,
);
const manifest = JSON.stringify({ target, components: { deno, office } });
if (JSON.stringify(previous) !== manifest) {
  const temporary = manifestFile + "." + randomUUID() + ".tmp";
  await writeFile(temporary, manifest);
  await rename(temporary, manifestFile);
}
for (const component of [office, deno]) {
  console.log(`${component.asset} (${(component.size / 1024 ** 2).toFixed(1)} MiB)`);
}
