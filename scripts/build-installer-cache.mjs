import { spawnSync } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

// WiX runs this small standalone binary before the old MSI removes its files.
if (process.platform !== "win32") process.exit(0);
const root = fileURLToPath(new URL("../src-tauri/", import.meta.url));
const catalog = JSON.parse(await readFile(join(root, "resources/components.json"), "utf8"));
const generated = join(root, "installer/generated", catalog.target);
await mkdir(generated, { recursive: true });
const inventory = join(generated, "files.txt");
const entries = [];
for (const [name, component] of Object.entries(catalog.components)) {
  for (const { path, size } of component.files) {
    entries.push([name, component.version, path, size].join("\t"));
  }
}
await writeFile(inventory, entries.join("\n"));
const { version } = JSON.parse(await readFile(join(root, "tauri.conf.json"), "utf8"));
const build = spawnSync(
  process.env.RUSTC || "rustc",
  [
    "--edition=2021",
    "--target",
    catalog.target,
    "-C",
    "opt-level=s",
    "-C",
    "strip=symbols",
    join(root, "installer/cache.rs"),
    "-o",
    join(generated, "cache.exe"),
  ],
  {
    stdio: "inherit",
    env: { ...process.env, ANYA_CACHE_INVENTORY: inventory, ANYA_CACHE_VERSION: version },
  },
);
if (build.error) throw build.error;
process.exitCode = build.status ?? 1;
