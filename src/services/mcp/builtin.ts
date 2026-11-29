import { MCP_REMOTE_PACKAGE, mcpRemoteServerUrl } from "./remote";
import type { McpServerConfig } from "@/types/setting";

export const builtinProviders = [
  { id: "notion", title: "Notion", url: "https://mcp.notion.com/mcp" },
  { id: "github", title: "GitHub", url: null },
] as const;

// Keep recognizing connections saved by older desktop builds.
const savedProviders = [
  ...builtinProviders,
  { id: "microsoft-learn", title: "Microsoft Learn", url: "https://learn.microsoft.com/api/mcp" },
  { id: "linear", title: "Linear", url: "https://mcp.linear.app/mcp" },
  { id: "gmail", title: "Gmail", url: "https://gmailmcp.googleapis.com/mcp/v1self" },
] as const;
export type BuiltinProvider = (typeof savedProviders)[number];

export function isRetiredSmitheryUrl(raw: string): boolean {
  try {
    const host = new URL(raw).hostname.toLowerCase().replace(/\.$/, "");
    return ["server.smithery.ai", "api.smithery.ai", "smithery.run", "run.tools"].some(
      (domain) => host === domain || host.endsWith("." + domain),
    );
  } catch {
    return false;
  }
}

export function builtinForServer(server: McpServerConfig) {
  if (server.source !== "builtin" && server.source !== "smithery") return;
  if (
    server.source === "builtin" &&
    server.qualifiedName === "github" &&
    server.command === "anya-github-mcp"
  )
    return builtinProviders.find((p) => p.id === "github");
  const url = mcpRemoteServerUrl(server);
  return savedProviders.find(
    (provider) =>
      provider.id === server.qualifiedName &&
      url &&
      ((server.source === "smithery" && isRetiredSmitheryUrl(url)) ||
        (url === provider.url &&
          server.command === "npx" &&
          server.args?.length === 3 &&
          server.args[0] === "-y" &&
          !server.env?.length)),
  );
}

export function builtinInstall(
  provider: BuiltinProvider,
  servers: McpServerConfig[],
): McpServerConfig {
  const previous = servers.find((server) => builtinForServer(server)?.id === provider.id);
  let id: string = provider.id;
  if (!previous && servers.some((item) => item.id === id)) {
    id = "builtin-" + provider.id;
    let suffix = 2;
    while (servers.some((item) => item.id === id)) id = "builtin-" + provider.id + "-" + suffix++;
  }
  return {
    ...previous,
    id: previous?.id ?? id,
    title: previous?.title || provider.title,
    source: "builtin",
    qualifiedName: provider.id,
    enabled: true,
    command: provider.url ? "npx" : "anya-github-mcp",
    args: provider.url ? ["-y", MCP_REMOTE_PACKAGE, provider.url] : [],
    env: [],
  };
}
