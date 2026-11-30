import { createHash, createPublicKey, verify } from "node:crypto";
import { createReadStream } from "node:fs";
import { copyFile, mkdir, mkdtemp, readFile, readdir, rename, rm, stat } from "node:fs/promises";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));

async function verifySignedFile(file, signature, configuredKey) {
  const packet = (text) =>
    Buffer.from(Buffer.from(text.trim(), "base64").toString("utf8").split(/\r?\n/)[1], "base64");
  const key = packet(configuredKey);
  const sig = packet(signature);
  if (key.length !== 42 || sig.length !== 74 || !sig.subarray(2, 10).equals(key.subarray(2, 10))) {
    throw new Error(`Signing key mismatch for ${basename(file)}`);
  }
  const hash = createHash("blake2b512");
  for await (const chunk of createReadStream(file)) hash.update(chunk);
  const publicKey = createPublicKey({
    key: Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), key.subarray(10)]),
    format: "der",
    type: "spki",
  });
  if (
    sig.toString("ascii", 0, 2) !== "ED" ||
    !verify(null, hash.digest(), publicKey, sig.subarray(10))
  ) {
    throw new Error(`Invalid updater signature for ${basename(file)}`);
  }
}

export async function stageDesktopRelease({
  outDir,
  tag,
  msiDir,
  msiName,
  sigName,
  latest,
  componentManifestPath = join(root, "src-tauri/resources/components.json"),
  componentDir = join(root, "release/components"),
}) {
  if (tag !== `v${latest.version}` || !/^v\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.+-]+)?$/.test(tag)) {
    throw new Error(`Unexpected Windows release version: ${tag}`);
  }
  const manifest = JSON.parse(await readFile(componentManifestPath, "utf8"));
  if (
    manifest.target !== "x86_64-pc-windows-msvc" ||
    !manifest.components.office ||
    !manifest.components.deno
  ) {
    throw new Error("Build the Windows x64 runtime components before staging a release.");
  }
  const files = [
    [msiDir, msiName],
    [msiDir, sigName],
    [outDir, "latest.json"],
  ];
  const config = JSON.parse(await readFile(join(root, "src-tauri/tauri.conf.json"), "utf8"));
  const publicKey =
    process.env.ANYA_UPDATER_PUBKEY ||
    process.env.AAAI_UPDATER_PUBKEY ||
    (await readFile(join(root, "src-tauri/updater.pubkey"), "utf8").catch(() => "")).trim() ||
    config.plugins.updater.pubkey;
  const platform = latest.platforms["windows-x86_64"];
  await verifySignedFile(join(msiDir, msiName), platform.signature, publicKey);
  for (const component of Object.values(manifest.components)) {
    if (basename(component.asset) !== component.asset)
      throw new Error("Invalid component filename");
    const file = join(componentDir, component.asset);
    const digest = createHash("sha256");
    for await (const chunk of createReadStream(file)) digest.update(chunk);
    if (digest.digest("hex") !== component.sha256 || (await stat(file)).size !== component.size) {
      throw new Error(`Component differs from the app's catalog: ${component.asset}`);
    }
    files.push([componentDir, component.asset]);
  }
  const delta = platform.delta;
  if (delta) {
    if (basename(delta.file) !== delta.file) throw new Error("Invalid delta filename");
    await verifySignedFile(join(outDir, delta.file), delta.signature, publicKey);
    files.push([outDir, delta.file], [outDir, `${delta.file}.sig`]);
  }

  const dest = join(outDir, tag);
  const temporary = await mkdtemp(join(outDir, `.${tag}-`));
  const staged = join(temporary, "assets");
  const previous = join(temporary, "previous");
  await mkdir(staged);
  let movedPrevious = false;
  try {
    for (const [source, name] of files) {
      if (basename(name) !== name) throw new Error("Invalid release filename");
      await copyFile(join(source, name), join(staged, name));
    }
    // A version directory is a generated upload set. Protect any files a
    // publisher has placed there manually when restaging an existing version.
    const existing = await readdir(dest).catch((e) => {
      if (e.code !== "ENOENT") throw e;
      return [];
    });
    const owned = new Set(files.map(([, name]) => name));
    if (
      existing.some(
        (name) => !owned.has(name) && !/^Anya[-_].*\.(?:zip|delta(?:\.sig)?)$/.test(name),
      )
    ) {
      throw new Error(`Release directory contains additional files: ${dest}`);
    }
    try {
      await rename(dest, previous);
      movedPrevious = true;
    } catch (e) {
      if (e.code !== "ENOENT") throw e;
    }
    await rename(staged, dest);
    movedPrevious = false;
    console.log(`[release] Ready to upload: ${dest}`);
  } catch (e) {
    if (movedPrevious) {
      await rename(previous, dest);
      movedPrevious = false;
    }
    throw e;
  } finally {
    if (!movedPrevious) await rm(temporary, { recursive: true, force: true });
  }
  return dest;
}
