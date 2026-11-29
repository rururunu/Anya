import type { McpServerConfig } from "@/types/setting";

type RegistryPackage = {
  registryType: string;
  identifier: string;
  runtimeHint: string;
  transport: { type: string };
};

export type CatalogEntry = {
  name: string;
  title: string;
  description: string;
  version?: string;
  websiteUrl?: string;
  package: RegistryPackage;
  install: McpServerConfig;
  requiredEnv: Array<{ name: string; description?: string; secret?: boolean }>;
  source: "curated";
};

function curatedNpm(
  id: string,
  title: string,
  description: string,
  npmPackage: string,
  extraArgs: string[] = [],
  requiredEnv: CatalogEntry["requiredEnv"] = [],
): CatalogEntry {
  return {
    name: `curated/${id}`,
    title,
    description,
    package: {
      registryType: "npm",
      identifier: npmPackage,
      runtimeHint: "npx",
      transport: { type: "stdio" },
    },
    install: {
      id,
      title,
      description,
      command: "npx",
      args: ["-y", npmPackage, ...extraArgs],
      env: [],
      enabled: false,
    },
    requiredEnv,
    source: "curated",
  };
}

function curatedPypi(
  id: string,
  title: string,
  description: string,
  pypiPackage: string,
  extraArgs: string[] = [],
  requiredEnv: CatalogEntry["requiredEnv"] = [],
): CatalogEntry {
  return {
    name: `curated/${id}`,
    title,
    description,
    package: {
      registryType: "pypi",
      identifier: pypiPackage,
      runtimeHint: "uvx",
      transport: { type: "stdio" },
    },
    install: {
      id,
      title,
      description,
      command: "uvx",
      args: [pypiPackage, ...extraArgs],
      env: [],
      enabled: false,
    },
    requiredEnv,
    source: "curated",
  };
}

export const CURATED_MCP_CATALOG: CatalogEntry[] = [
  curatedNpm(
    "filesystem",
    "Filesystem",
    "官方文件系统 MCP：读写本地目录（参数为允许访问的路径）。",
    "@modelcontextprotocol/server-filesystem",
    ["."],
  ),
  curatedNpm(
    "memory",
    "Memory",
    "官方知识图谱记忆 MCP，适合跨会话记要点。",
    "@modelcontextprotocol/server-memory",
  ),
  curatedNpm(
    "sequential-thinking",
    "Sequential Thinking",
    "官方分步思考工具，帮助拆解复杂任务。",
    "@modelcontextprotocol/server-sequential-thinking",
  ),
  curatedNpm(
    "everything",
    "Everything",
    "官方示例 MCP，包含 prompts / resources / tools，便于联调。",
    "@modelcontextprotocol/server-everything",
  ),
  curatedPypi(
    "fetch",
    "Fetch",
    "官方网页抓取 MCP，拉取并转换 URL 内容（PyPI / uvx）。",
    "mcp-server-fetch",
  ),
  curatedPypi(
    "time",
    "Time",
    "官方时间工具：时区转换与当前时间（PyPI / uvx）。",
    "mcp-server-time",
  ),
  curatedNpm(
    "brave-search",
    "Brave Search",
    "Brave 网页搜索（需要 BRAVE_API_KEY）。",
    "@modelcontextprotocol/server-brave-search",
    [],
    [{ name: "BRAVE_API_KEY", description: "Brave Search API key", secret: true }],
  ),
  curatedNpm(
    "gitlab",
    "GitLab",
    "官方 GitLab MCP（需要 GITLAB_PERSONAL_ACCESS_TOKEN 等）。",
    "@modelcontextprotocol/server-gitlab",
    [],
    [
      {
        name: "GITLAB_PERSONAL_ACCESS_TOKEN",
        description: "GitLab personal access token",
        secret: true,
      },
    ],
  ),
  curatedNpm(
    "google-maps",
    "Google Maps",
    "官方 Google Maps MCP（需要 GOOGLE_MAPS_API_KEY）。",
    "@modelcontextprotocol/server-google-maps",
    [],
    [{ name: "GOOGLE_MAPS_API_KEY", description: "Google Maps API key", secret: true }],
  ),
  curatedNpm(
    "slack",
    "Slack",
    "官方 Slack MCP（需要 SLACK_BOT_TOKEN / SLACK_TEAM_ID）。",
    "@modelcontextprotocol/server-slack",
    [],
    [
      { name: "SLACK_BOT_TOKEN", description: "Slack bot token", secret: true },
      { name: "SLACK_TEAM_ID", description: "Slack team/workspace id" },
    ],
  ),
  curatedNpm(
    "postgres",
    "PostgreSQL",
    "官方 PostgreSQL 只读查询 MCP（需要 DATABASE_URL）。",
    "@modelcontextprotocol/server-postgres",
    [],
    [{ name: "DATABASE_URL", description: "Postgres connection string", secret: true }],
  ),
  curatedPypi(
    "sqlite",
    "SQLite",
    "官方 SQLite MCP，适合本地数据库探索（PyPI / uvx）。",
    "mcp-server-sqlite",
    ["."],
  ),
  curatedNpm(
    "puppeteer",
    "Puppeteer",
    "官方浏览器自动化 MCP（截图、点击、填表等）。",
    "@modelcontextprotocol/server-puppeteer",
  ),
  curatedNpm(
    "redis",
    "Redis",
    "官方 Redis MCP（需要 REDIS_URL）。",
    "@modelcontextprotocol/server-redis",
    [],
    [{ name: "REDIS_URL", description: "Redis connection URL", secret: true }],
  ),
  curatedPypi("git", "Git", "官方 Git 仓库操作 MCP（PyPI / uvx）。", "mcp-server-git"),
];

export function filterCurated(query: string): CatalogEntry[] {
  const q = query.trim().toLowerCase();
  if (!q) return CURATED_MCP_CATALOG;
  return CURATED_MCP_CATALOG.filter((entry) => {
    const hay =
      `${entry.title} ${entry.name} ${entry.description} ${entry.install.id}`.toLowerCase();
    return hay.includes(q);
  });
}

export type McpRuntimeSupport = {
  npm: boolean;
  pypi: boolean;
  googleLoginAvailable?: boolean;
  nodePath?: string | null;
  npxCliPath?: string | null;
  uvxPath?: string | null;
};

export function entryRuntimeKind(entry: CatalogEntry): "npm" | "pypi" | "other" {
  const registryType = (entry.package.registryType ?? "").toLowerCase();
  const command = (entry.install.command ?? "").toLowerCase();
  if (registryType === "npm" || command === "npx" || command === "npm") return "npm";
  if (registryType === "pypi" || command === "uvx" || command === "uv") return "pypi";
  return "other";
}

export function isEntryInstallable(entry: CatalogEntry, support: McpRuntimeSupport): boolean {
  // Next version: guide users through required API keys / env vars.
  if ((entry.requiredEnv ?? []).length > 0) return false;
  switch (entryRuntimeKind(entry)) {
    case "npm":
      return support.npm;
    case "pypi":
      return support.pypi;
    default:
      return false;
  }
}

export function filterInstallable(
  entries: CatalogEntry[],
  support: McpRuntimeSupport,
): CatalogEntry[] {
  return entries.filter((entry) => isEntryInstallable(entry, support));
}
