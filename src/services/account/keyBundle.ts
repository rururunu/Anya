import {
  reasoningEffortOptions,
  normalizeModelProtocol,
  normalizeProviderApiProtocol,
  type CustomProviderConfig,
  type ModelWireProtocol,
} from "@/types/setting";

export interface KeyBundle {
  deepseekApiKey: string;
  customProviders: CustomProviderConfig[];
  imageProviders: CustomProviderConfig[];
  mem0ApiKey: string;
  mem0UserId: string;
  mem0BaseUrl: string;
  serperApiKey: string;
  tavilyApiKey: string;
  smitheryApiKey: string;
}

const PREFIX = "anya1.";
type SlotKey =
  | "deepseekApiKey"
  | "mem0ApiKey"
  | "mem0UserId"
  | "mem0BaseUrl"
  | "serperApiKey"
  | "tavilyApiKey"
  | "smitheryApiKey";

/** 把当前密钥插槽加密成可粘贴的密文。 */
export async function encodeKeyBundle(bundle: KeyBundle): Promise<string> {
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const cipher = new Uint8Array(
    await crypto.subtle.encrypt(
      { name: "AES-GCM", iv },
      await bundleKey(),
      new TextEncoder().encode(JSON.stringify(bundlePayload(bundle))),
    ),
  );
  const packed = new Uint8Array(iv.length + cipher.length);
  packed.set(iv, 0);
  packed.set(cipher, iv.length);
  return PREFIX + bytesToBase64(packed);
}

/** 解密密文并还原密钥插槽。 */
export async function decodeKeyBundle(cipherText: string): Promise<KeyBundle> {
  const trimmed = cipherText.trim();
  if (!trimmed.startsWith(PREFIX)) throw new Error("invalid key bundle");
  const packed = base64ToBytes(trimmed.slice(PREFIX.length));
  if (packed.length <= 12) throw new Error("invalid key bundle");
  const plain = await crypto.subtle.decrypt(
    { name: "AES-GCM", iv: packed.slice(0, 12) },
    await bundleKey(),
    packed.slice(12),
  );
  return parseBundle(JSON.parse(new TextDecoder().decode(plain)));
}

function bundlePayload(bundle: KeyBundle) {
  return {
    v: 1,
    slots: {
      deepseekApiKey: bundle.deepseekApiKey,
      customProviders: bundle.customProviders,
      imageProviders: bundle.imageProviders,
      mem0ApiKey: bundle.mem0ApiKey,
      mem0UserId: bundle.mem0UserId,
      mem0BaseUrl: bundle.mem0BaseUrl,
      serperApiKey: bundle.serperApiKey,
      tavilyApiKey: bundle.tavilyApiKey,
      smitheryApiKey: bundle.smitheryApiKey,
    },
  };
}

async function bundleKey() {
  const digest = await crypto.subtle.digest(
    "SHA-256",
    new TextEncoder().encode("anya-key-bundle-v1"),
  );
  return crypto.subtle.importKey("raw", digest, "AES-GCM", false, ["encrypt", "decrypt"]);
}

function parseBundle(value: unknown): KeyBundle {
  if (!value || typeof value !== "object") throw new Error("invalid key bundle");
  const slots = (value as { slots?: unknown }).slots;
  if (!slots || typeof slots !== "object") throw new Error("invalid key bundle");
  const row = slots as Record<string, unknown>;
  const text = (key: SlotKey) => clip(row[key], 8000);
  return {
    deepseekApiKey: text("deepseekApiKey"),
    customProviders: providers(row.customProviders),
    imageProviders: providers(row.imageProviders),
    mem0ApiKey: text("mem0ApiKey"),
    mem0UserId: text("mem0UserId"),
    mem0BaseUrl: text("mem0BaseUrl"),
    serperApiKey: text("serperApiKey"),
    tavilyApiKey: text("tavilyApiKey"),
    smitheryApiKey: text("smitheryApiKey"),
  };
}

function providers(value: unknown): CustomProviderConfig[] {
  if (!Array.isArray(value)) return [];
  const list: CustomProviderConfig[] = [];
  for (const item of value.slice(0, 40)) {
    const next = readProvider(item);
    if (next) list.push(next);
  }
  return list;
}

function readProvider(value: unknown): CustomProviderConfig | null {
  if (!value || typeof value !== "object") return null;
  const row = value as Record<string, unknown>;
  const id = clip(row.id, 80);
  if (!id) return null;
  const protocols = modelProtocols(row.modelProtocols);
  return {
    id,
    name: clip(row.name, 200),
    baseUrl: clip(row.baseUrl, 2000),
    websiteUrl: clip(row.websiteUrl, 2000) || undefined,
    apiKey: clip(row.apiKey, 8000),
    models: clip(row.models, 8000),
    disabledModels: clip(row.disabledModels, 8000),
    presetId: clip(row.presetId, 80) || undefined,
    apiProtocol: normalizeProviderApiProtocol(row.apiProtocol),
    modelProtocols: protocols,
    modelEfforts:
      row.modelEfforts && typeof row.modelEfforts === "object" && !Array.isArray(row.modelEfforts)
        ? Object.fromEntries(
            Object.entries(row.modelEfforts).flatMap(([id, levels]) =>
              Array.isArray(levels)
                ? [
                    [
                      id,
                      reasoningEffortOptions
                        .map((option) => option.value)
                        .filter((value) => levels.includes(value)),
                    ],
                  ]
                : [],
            ),
          )
        : undefined,
  };
}

function modelProtocols(value: unknown): Record<string, ModelWireProtocol> | undefined {
  if (!value || typeof value !== "object" || Array.isArray(value)) return undefined;
  const protocols: Record<string, ModelWireProtocol> = {};
  for (const [model, protocol] of Object.entries(value).slice(0, 80)) {
    const normalized = normalizeModelProtocol(protocol);
    const id = clip(model, 200);
    if (id && normalized) protocols[id] = normalized;
  }
  return Object.keys(protocols).length > 0 ? protocols : undefined;
}

function clip(value: unknown, max: number) {
  return typeof value === "string" ? value.trim().slice(0, max) : "";
}

function bytesToBase64(bytes: Uint8Array) {
  let binary = "";
  for (const byte of bytes) binary += String.fromCharCode(byte);
  return btoa(binary);
}

function base64ToBytes(value: string) {
  const binary = atob(value);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) bytes[index] = binary.charCodeAt(index);
  return bytes;
}
