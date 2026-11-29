// @vitest-environment happy-dom
import { flushPromises, mount } from "@vue/test-utils";
import { expect, it, vi, afterEach } from "vitest";
import { reactive } from "vue";
import McpSettings from "./McpSettings.vue";
import type { McpServerConfig } from "@/types/setting";
import { builtinInstall, builtinProviders } from "@/services/mcp/builtin";

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", async (load) => ({
  ...(await load<typeof import("@tauri-apps/api/core")>()),
  invoke,
}));
vi.mock("@/stores/setting", () => ({ useSettingStore: () => settings }));
const settings = reactive({
  language: "zh-CN",
  mcpServers: [] as McpServerConfig[],
  async update(patch: { mcpServers: McpServerConfig[] }) {
    this.mcpServers = patch.mcpServers;
  },
});
afterEach(() => vi.unstubAllGlobals());

it("browses locally and connects an old install through its built-in card in a single click", async () => {
  const fetch = vi.fn();
  vi.stubGlobal("fetch", fetch);
  settings.mcpServers = [
    {
      id: "team-notion",
      source: "smithery",
      qualifiedName: "notion",
      command: "npx",
      enabled: false,
      args: ["-y", "mcp-remote", "https://api.smithery.ai/connect?api_key=old"],
      env: [["TOKEN", "old"]],
    },
  ];
  invoke.mockImplementation(async (command: string) => {
    if (command === "get_mcp_runtime_support")
      return { npm: true, pypi: true, googleLoginAvailable: false };
    if (command === "connect_mcp_server")
      return { toolCount: 2, status: { id: "team-notion", connected: true } };
    return [];
  });
  const wrapper = mount(McpSettings);
  try {
    await flushPromises();
    expect(wrapper.findAll('[role="tab"]')).toHaveLength(2);
    expect(wrapper.text()).not.toMatch(/Smithery|在线目录/);
    expect(wrapper.findAll('[data-provider="github"]')).toHaveLength(1);
    expect(wrapper.findAll('[data-provider="notion"]')).toHaveLength(1);
    expect(wrapper.findAll("article")).toHaveLength(2);
    expect(wrapper.text()).not.toMatch(/Microsoft Learn|Gmail|Linear|Filesystem/);
    await wrapper.get('input[type="search"]').setValue("Notion");
    expect(wrapper.text()).not.toContain("Linear");
    const card = wrapper.get("article");
    await card.get("button").trigger("click");
    await flushPromises();
    expect(settings.mcpServers).toHaveLength(1);
    expect(settings.mcpServers[0]).toMatchObject({
      id: "team-notion",
      source: "builtin",
      enabled: true,
      env: [],
      args: ["-y", "mcp-remote@0.1.38", "https://mcp.notion.com/mcp"],
    });
    expect(invoke.mock.calls.filter(([cmd]) => cmd === "connect_mcp_server")).toEqual([
      ["connect_mcp_server", { serverId: "team-notion" }],
    ]);
    expect(wrapper.text()).toContain("已连接");
    await wrapper.findAll('[role="tab"]')[0]!.trigger("click");
    expect(wrapper.find('[data-provider="notion"]').exists()).toBe(true);
    expect(fetch).not.toHaveBeenCalled();
  } finally {
    wrapper.unmount();
  }
});

it("preserves an unrelated manual install with the same id", () => {
  const other = { id: "notion", command: "custom", enabled: true };
  expect(builtinInstall(builtinProviders[0], [other]).id).toBe("builtin-notion");
});

it("shows saved authorization while discovery is pending and releases Connect on timeout", async () => {
  const notion = builtinInstall(builtinProviders[0], []);
  settings.mcpServers = [notion];
  let fail!: (error: Error) => void;
  invoke.mockImplementation((command: string) => {
    if (command === "list_mcp_server_statuses")
      return Promise.resolve([{ id: notion.id, connected: false, hasSavedCredentials: true }]);
    if (command === "connect_mcp_server")
      return new Promise((_, reject) => {
        fail = reject;
      });
    return Promise.resolve({});
  });
  const wrapper = mount(McpSettings);
  try {
    await flushPromises();
    const connect = wrapper.get("article button");
    await connect.trigger("click");
    await flushPromises();
    expect(wrapper.get('[role="status"]').text()).toContain("Notion 已保存授权，正在获取工具列表");
    expect(connect.text()).toContain("连接中");
    fail(new Error("ANYA_MCP_DISCOVERY_TIMEOUT"));
    await flushPromises();
    expect(wrapper.text()).toContain("获取工具列表超时");
    expect(connect.attributes("disabled")).toBeUndefined();
  } finally {
    wrapper.unmount();
  }
});
