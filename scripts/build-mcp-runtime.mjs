import { bundleGitHub } from "./bundle-github-mcp.mjs";
import { build } from "esbuild";
import { copyFile, mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const output = join(root, "src-tauri/resources/mcp");
const require = createRequire(import.meta.url);
const entry = require.resolve("mcp-remote/dist/proxy.js");
await mkdir(output, { recursive: true });
const result = await build({
  absWorkingDir: root,
  entryPoints: [entry],
  outfile: join(output, "proxy.mjs"),
  platform: "node",
  format: "esm",
  target: "node22",
  bundle: true,
  metafile: true,
  banner: {
    js: 'import { createRequire } from "node:module"; const require = createRequire(import.meta.url);',
  },
});
const open = createRequire(entry).resolve("open");
await copyFile(join(dirname(open), "xdg-open"), join(output, "xdg-open"));
const notices = new Map();
for (const input of Object.keys(result.metafile.inputs)) {
  let dir = dirname(resolve(root, input));
  while (dir.includes("node_modules")) {
    const parent = dirname(dir);
    if (
      parent.endsWith("node_modules") ||
      (dirname(parent).endsWith("node_modules") && parent.split(/[\\/]/).at(-1).startsWith("@"))
    ) {
      if (!notices.has(dir)) {
        const manifest = JSON.parse(await readFile(join(dir, "package.json"), "utf8"));
        const files = (await readdir(dir)).filter((name) => /^licen[cs]e(?:\.|$)/i.test(name));
        const licenses = await Promise.all(files.map((file) => readFile(join(dir, file), "utf8")));
        notices.set(
          dir,
          [manifest.name + " " + manifest.version, manifest.license, ...licenses].join("\n"),
        );
      }
      break;
    }
    dir = parent;
  }
}
await writeFile(join(output, "THIRD_PARTY_LICENSES.txt"), [...notices.values()].join("\n\n"));
await bundleGitHub(output);
