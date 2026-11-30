import { build } from "esbuild";
import { createHash } from "node:crypto";
import { existsSync } from "node:fs";
import { mkdir, mkdtemp, readFile, rename, rm, writeFile } from "node:fs/promises";
import { readdir } from "node:fs/promises";
import { builtinModules } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { bundleKit } from "./office/bundle-kit.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const installed = join(root, "src-tauri/resources/office");
const stamp = join(root, "src-tauri/target/office-runtime-inputs.sha256");
const digest = createHash("sha256");
digest.update(JSON.stringify([process.platform, process.arch, process.version]));
for (const file of [
  "pnpm-lock.yaml",
  "scripts/build-office-runtime.mjs",
  "scripts/office/runtime.mjs",
  "scripts/office/cli.mjs",
  "scripts/office/kit-worker.mjs",
  "scripts/office/bundle-kit.mjs",
  "scripts/office/NODE-LICENSE.txt",
]) {
  digest.update(await readFile(join(root, file)));
}
const fingerprint = digest.digest("hex");
if (
  (await readFile(stamp, "utf8").catch(() => "")) === fingerprint &&
  [
    "runtime.mjs",
    "cli.mjs",
    "kit/worker.mjs",
    "kit/BUILD.json",
    "kit/node_modules",
    "NODE-LICENSE.txt",
    "THIRD_PARTY_LICENSES.txt",
    process.platform === "win32" ? "node.exe" : "node",
  ].every((file) => existsSync(join(installed, file)))
) {
  console.log("Office runtime is up to date; skipping bundle.");
  process.exit(0);
}
await mkdir(dirname(installed), { recursive: true });
// Rebuild in a new tree so removed dependencies cannot leak into the next component.
const staging = await mkdtemp(join(dirname(installed), ".office-build-"));
const output = join(staging, "new");
const backup = join(staging, "previous");
let movedOld = false;
try {
  await mkdir(output);
  const built = await build({
    entryPoints: [join(root, "scripts/office/runtime.mjs")],
    outfile: join(output, "runtime.mjs"),
    bundle: true,
    platform: "node",
    format: "esm",
    target: "es2022",
    minify: true,
    metafile: true,
    plugins: [
      {
        name: "deno-node-builtins",
        setup(plugin) {
          plugin.onResolve({ filter: /.*/ }, ({ path }) =>
            builtinModules.includes(path)
              ? { path: path.startsWith("node:") ? path : `node:${path}`, external: true }
              : undefined,
          );
        },
      },
    ],
    legalComments: "eof",
    banner: {
      js: 'import { createRequire as __anyaCreateRequire } from "node:module"; const require = __anyaCreateRequire(import.meta.url);',
    },
  });
  // Node built-ins must keep node: specifiers: Deno never resolves bare "fs" as npm.
  const bundle = await readFile(join(output, "runtime.mjs"), "utf8");
  await writeFile(
    join(output, "runtime.mjs"),
    bundle.replace(
      /require\("(assert|buffer|child_process|crypto|events|fs|http|https|os|path|stream|timers|url|util|zlib|string_decoder)"\)/g,
      'require("node:$1")',
    ),
  );
  await writeFile(join(output, "cli.mjs"), await readFile(join(root, "scripts/office/cli.mjs")));
  // Include notices for all bundled packages, including transitive dependencies.
  const packageRoots = new Map();
  for (const input of Object.keys(built.metafile.inputs)) {
    let folder = dirname(join(root, input));
    while (folder !== dirname(folder)) {
      try {
        const metadata = JSON.parse(await readFile(join(folder, "package.json"), "utf8"));
        if (metadata.name && folder.includes("node_modules")) {
          packageRoots.set(folder, metadata);
          break;
        }
      } catch {
        /* continue toward package root */
      }
      folder = dirname(folder);
    }
  }
  const notices = [];
  for (const [packageRoot, metadata] of packageRoots) {
    let license = "";
    for (const filename of (await readdir(packageRoot)).filter((name) =>
      /^licen[cs]e/i.test(name),
    )) {
      try {
        license = await readFile(join(packageRoot, filename), "utf8");
        break;
      } catch {
        /* try next */
      }
    }
    notices.push(
      `${metadata.name} ${metadata.version}\nLicense: ${metadata.license ?? "see retained source notices"}\n${license || JSON.stringify({ author: metadata.author, repository: metadata.repository })}`,
    );
  }
  const kitNotices = await bundleKit(root, output);
  await writeFile(
    join(output, "THIRD_PARTY_LICENSES.txt"),
    notices.join("\n\n") + "\n\n" + kitNotices,
  );
  console.log("Office authoring runtime and LibreOffice Kit bundled for offline execution.");
  if (existsSync(installed)) {
    await rename(installed, backup);
    movedOld = true;
  }
  await rename(output, installed);
  movedOld = false;
  await mkdir(dirname(stamp), { recursive: true });
  await writeFile(stamp, fingerprint);
} catch (error) {
  if (movedOld) {
    await rename(backup, installed);
    movedOld = false;
  }
  throw error;
} finally {
  if (!movedOld) await rm(staging, { recursive: true, force: true });
}
