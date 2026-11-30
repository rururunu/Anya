import { createHash } from "node:crypto";
import { execFile } from "node:child_process";
import { createReadStream } from "node:fs";
import { access, mkdtemp, readFile, readdir, rename, rm, stat } from "node:fs/promises";
import { homedir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

const exec = promisify(execFile);
const scripts = dirname(fileURLToPath(import.meta.url));

async function sha256(path) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(path)) hash.update(chunk);
  return hash.digest("hex");
}

function stableVersion(name, product) {
  if (!name.startsWith(product + "_") || !name.endsWith("_x64.msi")) return null;
  const version = name.slice(product.length + 1, -"_x64.msi".length);
  return /^\d+\.\d+\.\d+$/.test(version) ? version : null;
}

function compare(a, b) {
  const aParts = a.split(".").map(Number);
  const bParts = b.split(".").map(Number);
  return aParts[0] - bParts[0] || aParts[1] - bParts[1] || aParts[2] - bParts[2];
}

async function sign(path) {
  const env = { ...process.env };
  if (env.TAURI_SIGNING_PRIVATE_KEY) {
    const key = env.TAURI_SIGNING_PRIVATE_KEY;
    if (
      !key.includes("\n") &&
      (await stat(key).then(
        (s) => s.isFile(),
        () => false,
      ))
    ) {
      env.TAURI_SIGNING_PRIVATE_KEY_PATH = key;
      delete env.TAURI_SIGNING_PRIVATE_KEY;
    }
  }
  if (!env.TAURI_SIGNING_PRIVATE_KEY && !env.TAURI_SIGNING_PRIVATE_KEY_PATH) {
    for (const key of ["anya.key", "aaai.key"]) {
      const candidate = join(homedir(), ".tauri", key);
      if (
        await access(candidate).then(
          () => true,
          () => false,
        )
      ) {
        env.TAURI_SIGNING_PRIVATE_KEY_PATH = candidate;
        break;
      }
    }
  }
  // Passing the key only in the environment keeps it out of process arguments.
  await exec(
    process.execPath,
    [
      join(scripts, "../node_modules/@tauri-apps/cli/tauri.js"),
      "signer",
      "sign",
      ...(!env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ? ["-p", ""] : []),
      path,
    ],
    {
      env,
      windowsHide: true,
    },
  ).catch(() => {
    throw new Error("Signing the delta failed. Check the Tauri signing key and password.");
  });
  return (await readFile(path + ".sig", "utf8")).trim();
}

export async function buildDelta({ target, previous, version, product, outDir }) {
  if (process.platform !== "win32" || !/^\d+\.\d+\.\d+$/.test(version)) return null;
  let source = previous && resolve(previous);
  if (!source) {
    const filenames = new Set(await readdir(dirname(target)));
    const [prior] = [...filenames]
      .filter((name) => filenames.has(name + ".sig"))
      .map((name) => stableVersion(name, product))
      // Versions before 0.3.2 can only consume complete installers.
      .filter((v) => v && compare(v, "0.3.2") >= 0 && compare(v, version) < 0)
      .sort((a, b) => compare(b, a));
    if (!prior) return null;
    source = join(dirname(target), product + "_" + prior + "_x64.msi");
  }
  const from = stableVersion(basename(source), product);
  if (!from || compare(from, version) >= 0) {
    throw new Error("Previous MSI must have its original release filename and an earlier version.");
  }

  const file = product + "_" + from + "_to_" + version + "_x64.delta";
  const staging = await mkdtemp(join(outDir, ".delta-"));
  const tempPatch = join(staging, file);
  try {
    try {
      await exec(
        "powershell.exe",
        [
          "-NoProfile",
          "-NonInteractive",
          "-ExecutionPolicy",
          "Bypass",
          "-File",
          join(scripts, "make-msi-delta.ps1"),
          source,
          target,
          tempPatch,
        ],
        { windowsHide: true, timeout: 5 * 60 * 1000 },
      );
    } catch (err) {
      if (!err.killed || err.signal !== "SIGTERM") throw err;
      console.log(
        "[release] Delta creation exceeded five minutes; publishing the full installer only.",
      );
      return null;
    }
    const size = (await stat(tempPatch)).size;
    const target_size = (await stat(target)).size;
    // Disk I/O for reconstruction is worthwhile only when transmission savings are meaningful.
    if (size > target_size * 0.9) {
      console.log("[release] Delta saved less than 10%; publishing the full installer only.");
      return null;
    }
    const signature = await sign(tempPatch);
    const [source_sha256, target_sha256] = await Promise.all([sha256(source), sha256(target)]);
    await rename(tempPatch, join(outDir, file));
    await rename(tempPatch + ".sig", join(outDir, file + ".sig"));
    return {
      format: "msdelta-raw-v1",
      from,
      file,
      size,
      target_size,
      source_sha256,
      target_sha256,
      signature,
    };
  } finally {
    await rm(staging, { recursive: true, force: true });
  }
}
