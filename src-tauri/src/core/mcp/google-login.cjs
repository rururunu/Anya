// Google's MCP discovery is public. Obtain an account token before starting the bridge.
const { createHash, randomBytes } = require("node:crypto");
const { createServer } = require("node:http");
const { spawn } = require("node:child_process");
const fs = require("node:fs/promises");
const path = require("node:path");

function openConsent(url) {
  const [program, ...args] = process.platform === "win32"
    ? ["rundll32.exe", "url.dll,FileProtocolHandler"]
    : [process.platform === "darwin" ? "open" : "xdg-open"];
  return new Promise((resolve, reject) => {
    const child = spawn(program, [...args, url.href], { stdio: "ignore", windowsHide: true });
    child.once("error", reject);
    child.once("exit", code => code === 0 ? resolve() : reject(new Error("Browser unavailable")));
  });
}

async function authorize(clientId) {
  const state = randomBytes(32).toString("base64url");
  const verifier = randomBytes(48).toString("base64url");
  const server = createServer();
  let timer;
  try {
    await new Promise((resolve, reject) => {
      server.once("error", reject);
      server.listen(0, "127.0.0.1", resolve);
    });
    const redirect = "http://127.0.0.1:" + server.address().port + "/callback";
    const url = new URL("https://accounts.google.com/o/oauth2/v2/auth");
    url.search = new URLSearchParams({
      client_id: clientId, redirect_uri: redirect, response_type: "code",
      scope: "https://www.googleapis.com/auth/gmail.modify", access_type: "offline",
      prompt: "consent", state, code_challenge_method: "S256",
      code_challenge: createHash("sha256").update(verifier).digest("base64url"),
    });
    const code = await new Promise((resolve, reject) => {
      timer = setTimeout(() => reject(new Error("ANYA_MCP_TIMEOUT")), 180000);
      server.on("request", (request, response) => {
        let callback;
        try {
          callback = new URL(request.url, redirect);
        } catch {
          response.writeHead(400).end();
          return;
        }
        if (request.method !== "GET" || callback.origin !== new URL(redirect).origin ||
            callback.pathname !== "/callback" || callback.searchParams.get("state") !== state) {
          response.writeHead(404).end();
          return;
        }
        const code = callback.searchParams.get("code");
        response.writeHead(200, { "Content-Type": "text/plain; charset=utf-8", "Cache-Control": "no-store" })
          .end("请返回 Anya 查看连接结果。 You can return to Anya.");
        if (code && !callback.searchParams.has("error")) resolve(code);
        else reject(new Error("ANYA_MCP_DENIED"));
      });
      openConsent(url).catch(reject);
    });
    return { grant_type: "authorization_code", code, redirect_uri: redirect, code_verifier: verifier };
  } finally {
    clearTimeout(timer);
    server.close();
    server.closeIdleConnections();
  }
}

async function login() {
  const { ANYA_GOOGLE_DESKTOP_CLIENT_ID: clientId, ANYA_GOOGLE_DESKTOP_CLIENT_SECRET: secret,
    ANYA_GOOGLE_TOKEN_FILE: file } = process.env;
  async function exchange(grant) {
    const body = new URLSearchParams({ ...grant, client_id: clientId });
    if (secret) body.set("client_secret", secret);
    const response = await fetch("https://oauth2.googleapis.com/token", {
      method: "POST", body, signal: AbortSignal.timeout(15000),
    });
    const result = await response.json();
    if (!response.ok && result.error === "invalid_grant" && grant.grant_type === "refresh_token") return;
    if (!response.ok || !result.access_token) throw new Error("Google token exchange failed");
    return { ...result, refresh_token: result.refresh_token || grant.refresh_token };
  }

  let previous;
  try {
    previous = JSON.parse(await fs.readFile(file, "utf8"));
  } catch (err) {
    if (err.code !== "ENOENT" && !(err instanceof SyntaxError)) throw err;
  }
  let tokens;
  if (previous?.refresh_token) {
    tokens = await exchange({ grant_type: "refresh_token", refresh_token: previous.refresh_token });
  }
  if (!tokens) tokens = await exchange(await authorize(clientId));
  await fs.mkdir(path.dirname(file), { recursive: true, mode: 0o700 });
  const temp = file + "." + randomBytes(12).toString("hex");
  try {
    await fs.writeFile(temp, JSON.stringify(tokens), { flag: "wx", mode: 0o600 });
    await fs.rename(temp, file);
  } finally {
    await fs.rm(temp, { force: true });
  }
}

login().catch(error => {
  process.exitCode = error.message === "ANYA_MCP_TIMEOUT" ? 2 : error.message === "ANYA_MCP_DENIED" ? 3 : 1;
});
