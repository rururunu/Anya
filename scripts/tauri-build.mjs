import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

// 1. Auto-detect and load signing private key if not set
if (!process.env.TAURI_SIGNING_PRIVATE_KEY && !process.env.TAURI_SIGNING_PRIVATE_KEY_PATH) {
  const candidateKeys = [
    join(homedir(), ".tauri", "anya.key"),
    join(homedir(), ".tauri", "aaai.key"),
  ];

  for (const keyPath of candidateKeys) {
    if (existsSync(keyPath)) {
      try {
        process.env.TAURI_SIGNING_PRIVATE_KEY = readFileSync(keyPath, "utf8");
        console.log(`[tauri-build] Loaded signing private key from ${keyPath}`);
        break;
      } catch (err) {
        console.warn(`[tauri-build] Failed to read ${keyPath}:`, err);
      }
    }
  }
}

// 2. Ensure the ripgrep sidecar exists for this host (Tauri externalBin).
if (!process.stdin.isTTY) process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ??= "";
function run(script, args = []) {
  const result = spawnSync(process.execPath, [join(root, script), ...args], {
    cwd: root,
    stdio: "inherit",
    windowsHide: true,
  });
  if (result.error) throw result.error;
  if (result.status !== 0) process.exit(result.status ?? 1);
}

run("scripts/fetch-rg.mjs");
run("node_modules/@tauri-apps/cli/tauri.js", ["build", ...process.argv.slice(2)]);
run("scripts/rename-msi.mjs");
