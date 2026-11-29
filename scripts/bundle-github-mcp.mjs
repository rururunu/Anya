import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { copyFile, mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";

const version = "2.3.0";
const checksums = {
  Windows_x86_64: "15b658171f82622975f9d72037c7ad1ce8a5124cd1d516925c19c908a5b646d8",
  Windows_arm64: "0476af53024a9d9256737592b1e4b70cfb7bd815fd9d43cec4213b6b74856abf",
  Darwin_x86_64: "38acb7d9794fde8e0bfe808ac2e6e3c99cd5d8191b7704758da7f9e6a476edf4",
  Darwin_arm64: "dbe8322b27ab50af8e378e0ceebabb98512ac481e498bd5d239d95a8c2a8a93e",
  Linux_x86_64: "c420926e6a59bf29b18eb80c36f0f48fafb733c3c008bb1d487c294f4d3c6fd7",
  Linux_arm64: "6f79d97406ab6ac5a19f418f25ad5eca2a739f8d651d3b59595cbb90c0b8b648",
};

export async function bundleGitHub(output) {
  const platform = { win32: "Windows", darwin: "Darwin", linux: "Linux" }[process.platform];
  const target = platform + "_" + (process.arch === "x64" ? "x86_64" : process.arch);
  if (!checksums[target]) throw new Error("Unsupported GitHub MCP target: " + target);
  const archive = "github-mcp-server_" + target + (platform === "Windows" ? ".zip" : ".tar.gz");
  const binary = platform === "Windows" ? "github-mcp-server.exe" : "github-mcp-server";
  const marker = join(output, "github-build.txt");
  const build = version + "-" + target;
  if (
    (await readFile(marker, "utf8").catch(() => "")) === build &&
    (await stat(join(output, binary)).catch(() => null))?.isFile()
  )
    return;
  const dir = await mkdtemp(join(tmpdir(), "anya-github-mcp-"));
  try {
    const url =
      "https://github.com/github/github-mcp-server/releases/download/v" + version + "/" + archive;
    const archivePath = join(dir, archive);
    if (platform === "Windows") {
      execFileSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command",
        "$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; Invoke-WebRequest -UseBasicParsing -Uri $env:ANYA_MCP_RELEASE_URL -OutFile $env:ANYA_MCP_ARCHIVE -TimeoutSec 120"],
        { windowsHide: true, env: { ...process.env, ANYA_MCP_RELEASE_URL: url, ANYA_MCP_ARCHIVE: archivePath } });
    } else {
      execFileSync("curl", ["--fail", "--silent", "--show-error", "--location", "--max-time", "120", "--retry", "2", "--output", archivePath, url]);
    }
    const bytes = await readFile(join(dir, archive));
    if (createHash("sha256").update(bytes).digest("hex") !== checksums[target])
      throw new Error("GitHub MCP checksum mismatch");
    execFileSync("tar", ["-xf", join(dir, archive), "-C", dir]);
    await copyFile(join(dir, binary), join(output, binary));
    await copyFile(join(dir, "LICENSE"), join(output, "GITHUB-LICENSE"));
    await writeFile(marker, build);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
}
