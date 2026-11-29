<template>
  <section class="settings-page is-wide mcp-settings">
    <AppConfirmDialog ref="confirmDialogRef" />

    <SettingsPageHeader v-if="!embedded" :title="copy.title" />
    <ExtensionToolbar>
      <div class="settings-tabs" role="tablist">
        <button
          type="button"
          role="tab"
          class="settings-tab"
          :class="{ on: tab === 'installed' }"
          :aria-selected="tab === 'installed'"
          @click="tab = 'installed'"
        >
          {{ copy.tabInstalled }}
        </button>
        <button
          type="button"
          role="tab"
          class="settings-tab"
          :class="{ on: tab === 'catalog' }"
          :aria-selected="tab === 'catalog'"
          @click="tab = 'catalog'"
        >
          {{ copy.tabBuiltin }}
        </button>
      </div>
      <template #actions>
        <Button
          v-if="tab === 'installed'"
          size="sm"
          class="h-8 gap-1.5"
          :disabled="Boolean(editor || busy)"
          @click="startCreate"
        >
          <Plus class="size-3.5" />
          {{ copy.add }}
        </Button>
      </template>
    </ExtensionToolbar>

    <SettingsFormError :message="error" />
    <p
      v-if="!error && (authBusyId || connectionNotice)"
      role="status"
      class="text-sm text-muted-foreground"
    >
      {{
        authBusyId
          ? t(
              statusMap[authBusyId]?.hasSavedCredentials
                ? "mcp.loadingTools"
                : "mcp.browserWaiting",
              {
                name: servers.find((s) => s.id === authBusyId)?.title || authBusyId,
              },
            )
          : connectionNotice
      }}
    </p>

    <McpServerEditor
      v-if="editor"
      :editor="editor"
      :saving="saving"
      :copy="copy"
      :meta-labels="metaLabels"
      @update:editor="(value) => (editor = value)"
      @cancel="cancelEdit"
      @save="saveEditor"
    />

    <McpInstalledList
      v-if="tab === 'installed'"
      :servers="filtered"
      :statuses="statusMap"
      :busy-id="authBusyId"
      :disabled-actions="Boolean(editor || busy)"
      :unavailable-reason="installedUnavailable"
      :copy="copy"
      @toggle="toggleEnabled"
      @edit="startEdit"
      @remove="remove"
      @connect="connectServer"
      @reauthenticate="connectServer($event, true)"
    />

    <div v-else class="flex flex-col gap-3">
      <SettingsSearchField
        v-model="catalogQuery"
        :placeholder="copy.catalogSearch"
        :submit-label="copy.search"
      />
      <p v-if="!builtinCards.length" class="settings-empty">{{ copy.catalogEmpty }}</p>
      <div v-if="builtinCards.length" class="flex flex-col gap-2">
        <CatalogItemCard
          v-for="card in builtinCards"
          :key="card.provider.id"
          :title="card.provider.title"
          :meta="card.unavailable"
        >
          <template #icon-fallback><McpIcon :id="card.provider.id" /></template>
          <template #action>
            <Button
              size="sm"
              class="h-8"
              :disabled="Boolean(card.unavailable || card.connected || busy || editor)"
              @click="connectBuiltin(card.provider)"
            >
              {{
                card.connected
                  ? copy.authConnected
                  : authBusyId && authBusyId === card.server?.id
                    ? copy.connecting
                    : copy.connectNow
              }}
            </Button>
          </template>
        </CatalogItemCard>
      </div>
    </div>
  </section>
</template>

<script setup lang="ts">
import McpIcon from "@/components/settings/mcp/McpIcon.vue";
import {
  builtinForServer,
  builtinInstall,
  builtinProviders,
  isRetiredSmitheryUrl,
  type BuiltinProvider,
} from "@/services/mcp/builtin";
import CatalogItemCard from "./CatalogItemCard.vue";
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { Plus } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import { AppConfirmDialog } from "@/components/ui/confirm-dialog";
import SettingsPageHeader from "@/components/settings/SettingsPageHeader.vue";
import ExtensionToolbar from "@/components/settings/ExtensionToolbar.vue";
import SettingsFormError from "@/components/settings/SettingsFormError.vue";
import { invoke } from "@tauri-apps/api/core";
import type { McpRuntimeSupport } from "@/services/mcp/registry";
import {
  isMcpRemoteServer,
  mcpRemoteServerUrl,
  withPinnedMcpRemote,
  type McpConnectResult,
  type McpServerRuntimeStatus,
} from "@/services/mcp/remote";
import { cacheInstallIcon, clearInstallIcon, warmInstallIcons } from "@/services/iconCache";
import { sortByResourceUsage } from "@/services/usage/resourceUsage";
import { tr } from "@/services/i18n";
import type { McpI18nKey } from "@/services/locales/mcp";
import { useSettingStore } from "@/stores/setting";
import type { McpServerConfig } from "@/types/setting";
import SettingsSearchField from "./SettingsSearchField.vue";
import McpInstalledList from "./mcp/McpInstalledList.vue";
import McpServerEditor from "./mcp/McpServerEditor.vue";

const props = defineProps<{ query?: string; embedded?: boolean }>();
const settingStore = useSettingStore();
const saving = ref(false);
const error = ref("");
const tab = ref<"installed" | "catalog">("catalog");
const catalogQuery = ref("");
const confirmDialogRef = ref<InstanceType<typeof AppConfirmDialog> | null>(null);
const runtimeSupport = ref<McpRuntimeSupport>({ npm: true, pypi: true });

const statusMap = ref<Record<string, McpServerRuntimeStatus>>({});
const authBusyId = ref("");

const connectionNotice = ref("");
const busy = computed(() => Boolean(saving.value || authBusyId.value));
function builtinUnavailable(provider: BuiltinProvider) {
  return provider.id === "gmail" && !runtimeSupport.value.googleLoginAvailable
    ? t("mcp.googleUnavailable")
    : "";
}
function installedUnavailable(server: McpServerConfig) {
  const provider = builtinForServer(server);
  return provider ? builtinUnavailable(provider) : "";
}
const builtinCards = computed(() =>
  builtinProviders
    .filter((provider) =>
      provider.title.toLowerCase().includes(catalogQuery.value.trim().toLowerCase()),
    )
    .map((provider) => {
      const server = servers.value.find((item) => builtinForServer(item)?.id === provider.id);
      return {
        provider,
        server,
        connected: Boolean(server?.enabled && statusMap.value[server.id]?.connected),
        unavailable: builtinUnavailable(provider),
      };
    }),
);
async function connectBuiltin(provider: BuiltinProvider) {
  if (busy.value || builtinUnavailable(provider)) return;
  const install = builtinInstall(provider, servers.value);
  await connectServer(install, false, true);
}
let statusTimer: ReturnType<typeof setInterval> | null = null;

type EditorState = {
  mode: "create" | "edit";
  id: string;
  title: string;
  description: string;
  command: string;
  argsText: string;
  envText: string;
  enabled: boolean;
};

const editor = ref<EditorState | null>(null);

const lang = computed(() => settingStore.language);
const t = (key: McpI18nKey, values?: Record<string, string | number>) =>
  tr(lang.value, key, values ?? {});

const metaLabels = computed(() => ({
  displayName: t("mcp.displayName"),
  displayNamePlaceholder: t("mcp.displayNamePlaceholder"),
  blurb: t("mcp.blurb"),
  blurbPlaceholder: t("mcp.blurbPlaceholder"),
}));

const copy = computed(() => ({
  title: t("mcp.title"),
  add: t("mcp.add"),
  empty: t("mcp.empty"),
  id: t("mcp.id"),
  idPlaceholder: t("mcp.idPlaceholder"),
  command: t("mcp.command"),
  commandPlaceholder: t("mcp.commandPlaceholder"),
  args: t("mcp.args"),
  argsPlaceholder: t("mcp.argsPlaceholder"),
  env: t("mcp.env"),
  envPlaceholder: t("mcp.envPlaceholder"),
  envCount: (count: number) => t("mcp.envCount", { count }),
  enabled: t("mcp.enabled"),
  disabled: t("mcp.disabled"),
  edit: t("mcp.edit"),
  remove: t("mcp.remove"),
  cancel: t("mcp.cancel"),
  save: t("mcp.save"),
  deleteTitle: t("mcp.deleteTitle"),
  deleteDesc: (name: string) => t("mcp.deleteDesc", { name }),
  deleteConfirm: t("mcp.deleteConfirm"),
  idRequired: t("mcp.idRequired"),
  idExists: t("mcp.idExists"),
  commandRequired: t("mcp.commandRequired"),
  tabInstalled: t("mcp.tabInstalled"),
  tabBuiltin: t("mcp.tabBuiltin"),
  catalogSearch: t("mcp.catalogSearch"),
  search: t("mcp.search"),
  searching: t("mcp.searching"),
  curatedTitle: t("mcp.curatedTitle"),
  curatedBadge: t("mcp.curatedBadge"),
  catalogEmpty: t("mcp.catalogEmpty"),
  install: t("mcp.install"),
  added: t("mcp.added"),
  needsEnv: (names: string) => t("mcp.needsEnv", { names }),
  expand: t("mcp.expand"),
  collapse: t("mcp.collapse"),
  authConnected: t("mcp.authConnected"),
  authSaved: t("mcp.authSaved"),
  authNeeded: t("mcp.authNeeded"),
  authLocal: t("mcp.authLocal"),
  authDisabled: t("mcp.authDisabled"),
  reauthenticate: t("mcp.reauthenticate"),
  connectNow: t("mcp.connectNow"),
  connecting: t("mcp.connecting"),
}));

const isRetiredGhost = (server: McpServerConfig) =>
  server.id === "ghost" &&
  server.source === "curated" &&
  server.qualifiedName === "io.github.NORTHTEKDevs/ghost";
const servers = computed(() =>
  (settingStore.mcpServers ?? []).filter((server) => !isRetiredGhost(server)),
);
async function refreshRuntimeSupport() {
  try {
    runtimeSupport.value = await invoke<McpRuntimeSupport>("get_mcp_runtime_support");
  } catch {
    // Fail open so catalog still works if IPC unavailable during HMR.
    runtimeSupport.value = { npm: true, pypi: true };
  }
}

async function refreshServerStatuses() {
  try {
    const list = await invoke<McpServerRuntimeStatus[]>("list_mcp_server_statuses");
    const next: Record<string, McpServerRuntimeStatus> = {};
    for (const item of list) next[item.id] = item;
    statusMap.value = next;
  } catch {
    // Status is best-effort; keep last known map on IPC hiccups.
  }
}

function startStatusPolling() {
  stopStatusPolling();
  void refreshServerStatuses();
  statusTimer = setInterval(() => {
    void refreshServerStatuses();
  }, 2000);
}

function stopStatusPolling() {
  if (statusTimer) {
    clearInterval(statusTimer);
    statusTimer = null;
  }
}

async function ensureConnectedAfterInstall(server: McpServerConfig) {
  if (server.enabled === false) return;
  tab.value = "installed";
  await connectServer(server);
}

async function connectServer(
  server: McpServerConfig,
  reauthenticate = false,
  installBuiltin = false,
) {
  if (authBusyId.value) return;
  error.value = "";
  connectionNotice.value = "";
  authBusyId.value = server.id;
  try {
    if (installedUnavailable(server)) {
      error.value = installedUnavailable(server);
      return;
    }
    const provider = builtinForServer(server);
    const direct =
      provider && server.source === "smithery" ? builtinInstall(provider, [server]) : server;
    if (isRetiredSmitheryUrl(mcpRemoteServerUrl(direct) || "")) {
      error.value = t("mcp.retiredEndpoint");
      return;
    }
    if (installBuiltin && !servers.value.some((item) => item.id === server.id)) {
      await persist([...servers.value, direct]);
    } else if (installBuiltin || direct !== server || server.enabled === false) {
      await persist(
        servers.value.map((item) => (item.id === server.id ? { ...direct, enabled: true } : item)),
      );
    }
    const command = reauthenticate ? "reauthenticate_mcp_server" : "connect_mcp_server";
    const result = await invoke<McpConnectResult>(command, { serverId: server.id });
    statusMap.value = { ...statusMap.value, [server.id]: result.status };
    connectionNotice.value = t("mcp.connectedTools", {
      name: serverTitle(server),
      count: result.toolCount,
    });
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    const reasons: Record<string, McpI18nKey> = {
      ANYA_GOOGLE_LOGIN_UNAVAILABLE: "mcp.googleUnavailable",
      ANYA_MCP_BUILTIN_MISSING: "mcp.builtinMissing",
      ANYA_MCP_DENIED: "mcp.authDenied",
      ANYA_MCP_TIMEOUT: "mcp.authTimeout",
      ANYA_MCP_DISCOVERY_TIMEOUT: "mcp.discoveryTimeout",
      ANYA_MCP_RUNTIME_MISSING: "mcp.runtimeMissing",
      ANYA_GITHUB_LOGIN_FAILED: "mcp.connectionFailed",
      ANYA_GOOGLE_LOGIN_FAILED: "mcp.connectionFailed",
      "MCP stdout closed": "mcp.connectionFailed",
    };
    const key = Object.keys(reasons).find((reason) => message.includes(reason));
    error.value = key ? t(reasons[key]!) : message;
    void refreshServerStatuses();
  } finally {
    authBusyId.value = "";
  }
}

const filtered = computed(() => {
  const query = props.query?.trim().toLowerCase() ?? "";
  const list = !query
    ? servers.value
    : servers.value.filter((server) => {
        const haystack = [
          server.id,
          server.title ?? "",
          server.description ?? "",
          server.command,
          ...(server.args ?? []),
          ...(server.env ?? []).flatMap(([k, v]) => [k, v]),
        ]
          .join(" ")
          .toLowerCase();
        return haystack.includes(query);
      });
  return sortByResourceUsage(list, "mcp", (server) => server.id);
});

function parseArgs(text: string) {
  return text
    .trim()
    .split(/\s+/)
    .map((part) => part.trim())
    .filter(Boolean);
}

function parseEnv(text: string): Array<[string, string]> {
  const result: Array<[string, string]> = [];
  for (const line of text.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith("#")) continue;
    const eq = trimmed.indexOf("=");
    if (eq <= 0) continue;
    result.push([trimmed.slice(0, eq).trim(), trimmed.slice(eq + 1)]);
  }
  return result;
}

function formatEnv(env?: Array<[string, string]>) {
  return (env ?? []).map(([k, v]) => `${k}=${v}`).join("\n");
}

async function cacheIconForInstall(server: McpServerConfig) {
  const url = server.iconUrl?.trim();
  if (!url) return;
  await cacheInstallIcon("mcp", server.id, url);
}

function serverTitle(server: McpServerConfig) {
  return server.title?.trim() || server.id;
}

function startCreate() {
  error.value = "";
  editor.value = {
    mode: "create",
    id: "",
    title: "",
    description: "",
    command: "",
    argsText: "",
    envText: "",
    enabled: true,
  };
}

function startEdit(server: McpServerConfig) {
  error.value = "";
  editor.value = {
    mode: "edit",
    id: server.id,
    title: server.title ?? "",
    description: server.description ?? "",
    command: server.command,
    argsText: (server.args ?? []).join(" "),
    envText: formatEnv(server.env),
    enabled: server.enabled !== false,
  };
}

function cancelEdit() {
  editor.value = null;
  error.value = "";
}

async function persist(next: McpServerConfig[]) {
  saving.value = true;
  error.value = "";
  try {
    const retired = (settingStore.mcpServers ?? []).filter(
      (server) => isRetiredGhost(server) && !next.some((item) => item.id === server.id),
    );
    await settingStore.update({ mcpServers: [...next, ...retired] });
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
    throw err;
  } finally {
    saving.value = false;
  }
}

async function saveEditor() {
  const draft = editor.value;
  if (!draft) return;
  const id = draft.id.trim();
  const command = draft.command.trim();
  if (!id) {
    error.value = copy.value.idRequired;
    return;
  }
  if (!command) {
    error.value = copy.value.commandRequired;
    return;
  }
  if (draft.mode === "create" && servers.value.some((server) => server.id === id)) {
    error.value = copy.value.idExists;
    return;
  }

  const title = draft.title.trim();
  const description = draft.description.trim();
  const nextServer: McpServerConfig = {
    ...(draft.mode === "edit" ? servers.value.find((server) => server.id === id) : undefined),
    id,
    title: title || undefined,
    description: description || undefined,
    command,
    args: withPinnedMcpRemote(parseArgs(draft.argsText)),
    env: parseEnv(draft.envText),
    enabled: draft.enabled,
  };
  const next =
    draft.mode === "create"
      ? [...servers.value, nextServer]
      : servers.value.map((server) => (server.id === id ? nextServer : server));
  await persist(next);
  editor.value = null;
  if (draft.mode === "create") {
    void cacheIconForInstall(nextServer);
    if (isMcpRemoteServer(nextServer)) {
      void ensureConnectedAfterInstall(nextServer);
    } else {
      void refreshServerStatuses();
    }
  } else {
    void refreshServerStatuses();
  }
}

async function toggleEnabled(server: McpServerConfig) {
  connectionNotice.value = "";
  if (server.enabled === false && isMcpRemoteServer(server)) {
    await connectServer(server);
    return;
  }
  const next = servers.value.map((item) =>
    item.id === server.id ? { ...item, enabled: item.enabled === false } : item,
  );
  await persist(next);
  void refreshServerStatuses();
}

async function remove(server: McpServerConfig) {
  const confirmed = await confirmDialogRef.value?.ask({
    title: copy.value.deleteTitle,
    description: copy.value.deleteDesc(serverTitle(server)),
    confirmLabel: copy.value.deleteConfirm,
    cancelLabel: copy.value.cancel,
  });
  if (!confirmed) return;
  await persist(servers.value.filter((item) => item.id !== server.id));
  void clearInstallIcon("mcp", server.id);
  if (editor.value?.id === server.id) editor.value = null;
  void refreshServerStatuses();
}

watch(
  () => props.query,
  (value) => {
    catalogQuery.value = value ?? "";
  },
);

onMounted(() => {
  if (props.query?.trim()) {
    catalogQuery.value = props.query;
  }
  void refreshRuntimeSupport();
  startStatusPolling();
  void warmInstallIcons(
    (settingStore.mcpServers ?? []).map((server) => ({
      kind: "mcp" as const,
      cacheKey: server.id,
      url: server.iconUrl,
    })),
  );
});

onUnmounted(() => {
  stopStatusPolling();
});

watch(tab, (value) => {
  if (value === "installed") void refreshServerStatuses();
});
</script>

<style scoped>
.mcp-settings {
  display: flex;
  flex-direction: column;
  gap: 0;
}
</style>
