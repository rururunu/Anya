import { describe, expect, it } from "vitest";
import { decodeKeyBundle, encodeKeyBundle, type KeyBundle } from "@/services/account/keyBundle";

const sample: KeyBundle = {
  deepseekApiKey: "sk-deepseek",
  customProviders: [
    {
      id: "chat-1",
      name: "OpenRouter",
      baseUrl: "https://openrouter.ai/api/v1",
      apiKey: "sk-chat",
      models: "gpt-4o",
      modelEfforts: { "gpt-4o": ["low", "max"] },
    },
  ],
  imageProviders: [
    {
      id: "image-1",
      name: "micu",
      baseUrl: "https://www.micuapi.ai/v1",
      apiKey: "sk-image",
      models: "gpt-image-2",
    },
  ],
  mem0ApiKey: "m0-key",
  mem0UserId: "user-1",
  mem0BaseUrl: "https://api.mem0.ai",
  serperApiKey: "serper-key",
  tavilyApiKey: "tvly-key",
  smitheryApiKey: "smry-key",
};

describe("keyBundle", () => {
  it("round-trips the slots without leaving plaintext keys in the ciphertext", async () => {
    const cipher = await encodeKeyBundle(sample);
    expect(cipher.startsWith("anya1.")).toBe(true);
    expect(cipher).not.toContain("sk-deepseek");
    expect(cipher).not.toContain("smry-key");
    await expect(decodeKeyBundle(cipher)).resolves.toMatchObject(sample);
  });

  it("rejects text that is not an encrypted bundle", async () => {
    await expect(decodeKeyBundle("not-a-bundle")).rejects.toThrow("invalid key bundle");
  });
});
