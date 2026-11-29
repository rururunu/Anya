<script setup lang="ts">
import { computed, ref, watch, type Ref } from "vue";
import { Globe2, Image as ImageIcon, KeyRound, Plus, Search, Trash2 } from "@lucide/vue";
import DeepSeekIcon from "@/components/icons/DeepSeekIcon.vue";
import { AppConfirmDialog } from "@/components/ui/confirm-dialog";
import { Input } from "@/components/ui/input";
import { SecretInput } from "@/components/ui/secret-input";
import AccountKeyTransferDialog from "@/components/workbench/account/AccountKeyTransferDialog.vue";
import {
  looksLikeHttpUrl,
  parseProviderModels,
  serializeProviderModels,
} from "@/lib/providerPresets";
import { decodeKeyBundle, encodeKeyBundle, type KeyBundle } from "@/services/account/keyBundle";
import { tr } from "@/services/i18n";
import { useChatModelStore } from "@/stores/chatModel";
import { useSettingStore } from "@/stores/setting";
import type { CustomProviderConfig } from "@/types/setting";

interface ProviderDraft {
  id: string;
  name: string;
  baseUrl: string;
  apiKey: string;
}

const settingStore = useSettingStore();
const chatModelStore = useChatModelStore();
const confirmDialogRef = ref<InstanceType<typeof AppConfirmDialog> | null>(null);
const deepseekKey = ref(settingStore.deepseekApiKey);
const mem0Key = ref(settingStore.mem0ApiKey);
const mem0UserId = ref(settingStore.mem0UserId);
const mem0BaseUrl = ref(settingStore.mem0BaseUrl);
const serperKey = ref(settingStore.serperApiKey);
const tavilyKey = ref(settingStore.tavilyApiKey);
const chatDrafts = ref<ProviderDraft[]>([]);
const imageDrafts = ref<ProviderDraft[]>([]);
const transferOpen = ref(false);
const transferMode = ref<"export" | "import">("export");
const transferCipher = ref("");
const transferError = ref("");
const transferBusy = ref(false);

const text = computed(() => {
  const language = settingStore.language;
  return {
    title: tr(language, "shell.profile.menuKeys"),
    chat: tr(language, "settings.provider.title"),
    image: tr(language, "settings.image.providersTitle"),
    memory: tr(language, "settings.groups.mem0"),
    search: tr(language, "settings.groups.webSearch"),
    deepseek: tr(language, "settings.provider.deepseek"),
    addChat: tr(language, "settings.provider.addBlank"),
    addImage: tr(language, "settings.image.addProvider"),
    configured: tr(language, "settings.provider.configured"),
    missing: tr(language, "settings.provider.notConfigured"),
    apiKey: tr(language, "settings.provider.apiKey"),
    name: tr(language, "settings.provider.name"),
    baseUrl: tr(language, "settings.provider.baseUrl"),
    namePlaceholder: tr(language, "settings.provider.namePlaceholder"),
    urlPlaceholder: tr(language, "settings.provider.urlPlaceholder"),
    imageNamePlaceholder: tr(language, "settings.image.namePlaceholder"),
    imageUrlPlaceholder: tr(language, "settings.image.urlPlaceholder"),
    userId: tr(language, "settings.fields.mem0UserId.title"),
    mem0: tr(language, "settings.fields.mem0ApiKey.title"),
    serper: tr(language, "settings.fields.serperApiKey.title"),
    tavily: tr(language, "settings.fields.tavilyApiKey.title"),
    delete: tr(language, "settings.provider.delete"),
    export: tr(language, "keys.export"),
    import: tr(language, "keys.import"),
    invalid: tr(language, "keys.invalid"),
  };
});

function syncDrafts(target: Ref<ProviderDraft[]>, providers: CustomProviderConfig[]) {
  const previous = new Map(target.value.map((item) => [item.id, item]));
  target.value = providers.map(
    (provider) =>
      previous.get(provider.id) ?? {
        id: provider.id,
        name: provider.name,
        baseUrl: provider.baseUrl,
        apiKey: provider.apiKey,
      },
  );
}

watch(
  () => settingStore.customProviders.map((item) => item.id).join("\n"),
  () => syncDrafts(chatDrafts, settingStore.customProviders),
  { immediate: true },
);
watch(
  () => settingStore.imageProviders.map((item) => item.id).join("\n"),
  () => syncDrafts(imageDrafts, settingStore.imageProviders),
  { immediate: true },
);

function status(ready: boolean) {
  return ready ? text.value.configured : text.value.missing;
}

function providerReady(draft: ProviderDraft) {
  return looksLikeHttpUrl(draft.baseUrl) && Boolean(draft.apiKey.trim());
}

function newProviderId() {
  return Math.random().toString(36).slice(2, 11);
}

async function saveDeepSeek() {
  const next = deepseekKey.value.trim();
  if (next === settingStore.deepseekApiKey) return;
  await settingStore.update({ deepseekApiKey: next });
  await chatModelStore.refresh();
}

async function saveMem0() {
  const mem0ApiKey = mem0Key.value.trim();
  const userId = mem0UserId.value.trim();
  const baseUrl = mem0BaseUrl.value.trim();
  if (
    mem0ApiKey === settingStore.mem0ApiKey &&
    userId === settingStore.mem0UserId &&
    baseUrl === settingStore.mem0BaseUrl
  ) {
    return;
  }
  await settingStore.update({ mem0ApiKey, mem0UserId: userId, mem0BaseUrl: baseUrl });
}

async function saveSerper() {
  const next = serperKey.value.trim();
  if (next === settingStore.serperApiKey) return;
  await settingStore.update({ serperApiKey: next });
}

async function saveTavily() {
  const next = tavilyKey.value.trim();
  if (next === settingStore.tavilyApiKey) return;
  await settingStore.update({ tavilyApiKey: next });
}

async function saveProvider(kind: "chat" | "image", draft: ProviderDraft) {
  const source = kind === "chat" ? settingStore.customProviders : settingStore.imageProviders;
  const current = source.find((item) => item.id === draft.id);
  if (!current) return;
  const name = draft.name.trim();
  const baseUrl = draft.baseUrl.trim();
  const apiKey = draft.apiKey.trim();
  if (current.name === name && current.baseUrl === baseUrl && current.apiKey === apiKey) return;
  const list = source.map((item) =>
    item.id === draft.id ? { ...item, name, baseUrl, apiKey } : item,
  );
  if (kind === "chat") {
    await settingStore.update({ customProviders: list });
    await chatModelStore.refresh();
    return;
  }
  await settingStore.update({ imageProviders: list });
}

async function addProvider(kind: "chat" | "image") {
  const provider: CustomProviderConfig = {
    id: newProviderId(),
    name: "",
    baseUrl: "",
    apiKey: "",
    models: kind === "image" ? serializeProviderModels(["gpt-image-2"]) : "",
  };
  if (kind === "chat") {
    await settingStore.update({ customProviders: [...settingStore.customProviders, provider] });
    return;
  }
  await settingStore.update({ imageProviders: [...settingStore.imageProviders, provider] });
}

async function removeProvider(kind: "chat" | "image", id: string) {
  const confirmed = await confirmDialogRef.value?.ask({
    title: text.value.delete,
    description: tr(settingStore.language, "settings.provider.deleteConfirm"),
    confirmLabel: tr(settingStore.language, "settings.history.deleteLabel"),
    cancelLabel: tr(settingStore.language, "settings.history.cancel"),
  });
  if (!confirmed) return;
  if (kind === "chat") {
    const list = settingStore.customProviders.filter((item) => item.id !== id);
    await settingStore.update({ customProviders: list });
    await chatModelStore.refresh();
    return;
  }
  const list = settingStore.imageProviders.filter((item) => item.id !== id);
  await settingStore.update({ imageProviders: list });
  if (settingStore.imageModelProvider !== id) return;
  const next = list.find((item) => parseProviderModels(item.models).length > 0);
  const model = next ? parseProviderModels(next.models)[0] : "gpt-image-2";
  await settingStore.update({
    imageModel: model,
    imageModelProvider: next?.id ?? "",
  });
}

function draftFrom(provider: CustomProviderConfig): ProviderDraft {
  return {
    id: provider.id,
    name: provider.name,
    baseUrl: provider.baseUrl,
    apiKey: provider.apiKey,
  };
}

function currentBundle(): KeyBundle {
  return {
    deepseekApiKey: settingStore.deepseekApiKey,
    customProviders: settingStore.customProviders,
    imageProviders: settingStore.imageProviders,
    mem0ApiKey: settingStore.mem0ApiKey,
    mem0UserId: settingStore.mem0UserId,
    mem0BaseUrl: settingStore.mem0BaseUrl,
    serperApiKey: settingStore.serperApiKey,
    tavilyApiKey: settingStore.tavilyApiKey,
    smitheryApiKey: settingStore.smitheryApiKey,
  };
}

function showBundle() {
  deepseekKey.value = settingStore.deepseekApiKey;
  mem0Key.value = settingStore.mem0ApiKey;
  mem0UserId.value = settingStore.mem0UserId;
  mem0BaseUrl.value = settingStore.mem0BaseUrl;
  serperKey.value = settingStore.serperApiKey;
  tavilyKey.value = settingStore.tavilyApiKey;
  chatDrafts.value = settingStore.customProviders.map(draftFrom);
  imageDrafts.value = settingStore.imageProviders.map(draftFrom);
}

async function openExport() {
  transferMode.value = "export";
  transferError.value = "";
  transferCipher.value = "";
  transferOpen.value = true;
  try {
    transferCipher.value = await encodeKeyBundle(currentBundle());
  } catch {
    transferError.value = text.value.invalid;
  }
}

function openImport() {
  transferMode.value = "import";
  transferError.value = "";
  transferCipher.value = "";
  transferOpen.value = true;
}

async function applyImport(cipherText: string) {
  transferBusy.value = true;
  transferError.value = "";
  try {
    const bundle = await decodeKeyBundle(cipherText);
    const owner = bundle.imageProviders.find((item) => item.id === settingStore.imageModelProvider);
    const ownerModels = owner ? parseProviderModels(owner.models) : [];
    const imageStillValid = Boolean(owner && ownerModels.includes(settingStore.imageModel));
    const fallback = bundle.imageProviders.find(
      (item) => parseProviderModels(item.models).length > 0,
    );
    await settingStore.update({
      ...bundle,
      ...(imageStillValid
        ? {}
        : {
            imageModel: fallback ? parseProviderModels(fallback.models)[0] : "gpt-image-2",
            imageModelProvider: fallback?.id ?? "",
          }),
    });
    await chatModelStore.refresh();
    showBundle();
    transferOpen.value = false;
  } catch {
    transferError.value = text.value.invalid;
  } finally {
    transferBusy.value = false;
  }
}
</script>

<template>
  <section class="keys-page">
    <AppConfirmDialog ref="confirmDialogRef" />
    <AccountKeyTransferDialog
      v-model:open="transferOpen"
      :mode="transferMode"
      :cipher="transferCipher"
      :error="transferError"
      :busy="transferBusy"
      @apply="applyImport"
    />
    <header class="keys-title">
      <h2>{{ text.title }}</h2>
      <button type="button" class="key-transfer-btn" @click="openExport">{{ text.export }}</button>
      <button type="button" class="key-transfer-btn" @click="openImport">{{ text.import }}</button>
    </header>

    <section class="keys-group">
      <h3 class="settings-section-label">{{ text.chat }}</h3>
      <div class="settings-nav-list">
        <article class="key-card">
          <header class="key-card-head">
            <div class="settings-nav-row-icon"><DeepSeekIcon :size="18" /></div>
            <h3>{{ text.deepseek }}</h3>
            <span class="settings-status-badge" :class="{ 'is-configured': deepseekKey.trim() }">
              {{ status(Boolean(deepseekKey.trim())) }}
            </span>
          </header>
          <label class="key-field">
            <span>{{ text.apiKey }}</span>
            <SecretInput v-model="deepseekKey" placeholder="sk-..." @blur="saveDeepSeek" />
          </label>
        </article>

        <article v-for="draft in chatDrafts" :key="draft.id" class="key-card">
          <header class="key-card-head">
            <div class="settings-nav-row-icon"><Globe2 class="size-5" /></div>
            <Input
              v-model="draft.name"
              class="key-name h-8 text-sm"
              :placeholder="text.namePlaceholder"
              @blur="saveProvider('chat', draft)"
            />
            <span class="settings-status-badge" :class="{ 'is-configured': providerReady(draft) }">
              {{ status(providerReady(draft)) }}
            </span>
            <button
              type="button"
              class="key-remove"
              :aria-label="text.delete"
              @click="removeProvider('chat', draft.id)"
            >
              <Trash2 :size="14" />
            </button>
          </header>
          <label class="key-field">
            <span>{{ text.baseUrl }}</span>
            <Input
              v-model="draft.baseUrl"
              class="h-8 font-mono text-xs"
              :placeholder="text.urlPlaceholder"
              @blur="saveProvider('chat', draft)"
            />
          </label>
          <label class="key-field">
            <span>{{ text.apiKey }}</span>
            <SecretInput
              v-model="draft.apiKey"
              placeholder="sk-..."
              @blur="saveProvider('chat', draft)"
            />
          </label>
        </article>

        <button type="button" class="settings-nav-row is-add" @click="addProvider('chat')">
          <div class="settings-nav-row-left">
            <div class="settings-nav-row-icon is-muted"><Plus class="size-4" /></div>
            <div class="settings-nav-row-copy">
              <h3>{{ text.addChat }}</h3>
            </div>
          </div>
        </button>
      </div>
    </section>

    <section class="keys-group">
      <h3 class="settings-section-label">{{ text.image }}</h3>
      <div class="settings-nav-list">
        <article v-for="draft in imageDrafts" :key="draft.id" class="key-card">
          <header class="key-card-head">
            <div class="settings-nav-row-icon"><ImageIcon class="size-5" /></div>
            <Input
              v-model="draft.name"
              class="key-name h-8 text-sm"
              :placeholder="text.imageNamePlaceholder"
              @blur="saveProvider('image', draft)"
            />
            <span class="settings-status-badge" :class="{ 'is-configured': providerReady(draft) }">
              {{ status(providerReady(draft)) }}
            </span>
            <button
              type="button"
              class="key-remove"
              :aria-label="text.delete"
              @click="removeProvider('image', draft.id)"
            >
              <Trash2 :size="14" />
            </button>
          </header>
          <label class="key-field">
            <span>{{ text.baseUrl }}</span>
            <Input
              v-model="draft.baseUrl"
              class="h-8 font-mono text-xs"
              :placeholder="text.imageUrlPlaceholder"
              @blur="saveProvider('image', draft)"
            />
          </label>
          <label class="key-field">
            <span>{{ text.apiKey }}</span>
            <SecretInput
              v-model="draft.apiKey"
              placeholder="sk-..."
              @blur="saveProvider('image', draft)"
            />
          </label>
        </article>
        <button type="button" class="settings-nav-row is-add" @click="addProvider('image')">
          <div class="settings-nav-row-left">
            <div class="settings-nav-row-icon is-muted"><Plus class="size-4" /></div>
            <div class="settings-nav-row-copy">
              <h3>{{ text.addImage }}</h3>
            </div>
          </div>
        </button>
      </div>
    </section>

    <section class="keys-group">
      <h3 class="settings-section-label">{{ text.memory }}</h3>
      <div class="settings-nav-list">
        <article class="key-card">
          <header class="key-card-head">
            <div class="settings-nav-row-icon"><KeyRound class="size-5" /></div>
            <h3>{{ text.mem0 }}</h3>
            <span class="settings-status-badge" :class="{ 'is-configured': mem0Key.trim() }">
              {{ status(Boolean(mem0Key.trim())) }}
            </span>
          </header>
          <label class="key-field">
            <span>{{ text.apiKey }}</span>
            <SecretInput v-model="mem0Key" placeholder="m0-..." @blur="saveMem0" />
          </label>
          <label class="key-field">
            <span>{{ text.userId }}</span>
            <Input v-model="mem0UserId" class="h-8 text-sm" @blur="saveMem0" />
          </label>
          <label class="key-field">
            <span>{{ text.baseUrl }}</span>
            <Input
              v-model="mem0BaseUrl"
              class="h-8 font-mono text-xs"
              placeholder="https://"
              @blur="saveMem0"
            />
          </label>
        </article>
      </div>
    </section>

    <section class="keys-group">
      <h3 class="settings-section-label">{{ text.search }}</h3>
      <div class="settings-nav-list">
        <article class="key-card">
          <header class="key-card-head">
            <div class="settings-nav-row-icon"><Search class="size-5" /></div>
            <h3>{{ text.serper }}</h3>
            <span class="settings-status-badge" :class="{ 'is-configured': serperKey.trim() }">
              {{ status(Boolean(serperKey.trim())) }}
            </span>
          </header>
          <label class="key-field">
            <span>{{ text.apiKey }}</span>
            <SecretInput v-model="serperKey" placeholder="serper-..." @blur="saveSerper" />
          </label>
        </article>
        <article class="key-card">
          <header class="key-card-head">
            <div class="settings-nav-row-icon"><Search class="size-5" /></div>
            <h3>{{ text.tavily }}</h3>
            <span class="settings-status-badge" :class="{ 'is-configured': tavilyKey.trim() }">
              {{ status(Boolean(tavilyKey.trim())) }}
            </span>
          </header>
          <label class="key-field">
            <span>{{ text.apiKey }}</span>
            <SecretInput v-model="tavilyKey" placeholder="tvly-..." @blur="saveTavily" />
          </label>
        </article>
      </div>
    </section>
  </section>
</template>

<style scoped>
.keys-title {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0 0 18px;
}
.keys-title h2 {
  margin: 0 4px 0 0;
  font-size: 24px;
  font-weight: 700;
  letter-spacing: -0.02em;
  line-height: 1.25;
}
.key-transfer-btn {
  height: 28px;
  padding: 0 12px;
  border: 1px solid var(--peek-border);
  border-radius: 999px;
  background: transparent;
  color: var(--peek-text);
  font-size: 13px;
  cursor: pointer;
}
.key-transfer-btn:hover {
  background: var(--peek-row-hover);
}
.keys-group + .keys-group {
  margin-top: 18px;
}
.key-card {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 12px 14px 14px;
  border-top: 1px solid color-mix(in srgb, var(--peek-border) 70%, transparent);
}
.key-card:first-child {
  border-top: 0;
}
.key-card-head {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}
.key-card-head h3 {
  margin: 0;
  min-width: 0;
  flex: 1;
  font-size: 13px;
  font-weight: 650;
}
.key-name {
  min-width: 0;
  flex: 1;
}
.key-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin-left: 38px;
}
.key-field span {
  color: var(--peek-muted);
  font-size: 11px;
  font-weight: 600;
}
.key-remove {
  display: grid;
  flex: none;
  place-items: center;
  width: 28px;
  height: 28px;
  border: 0;
  border-radius: 8px;
  background: transparent;
  color: var(--peek-muted);
  cursor: pointer;
}
.key-remove:hover {
  background: color-mix(in srgb, var(--destructive, #ef4444) 10%, transparent);
  color: var(--destructive, #ef4444);
}
</style>
