import { modelHasThinkingVariants } from "@/lib/modelThinking";
import {
  clampReasoningEffort,
  genericReasoningProfile,
  profileForModel,
  responsesReasoningProfile,
  type ReasoningProfile,
} from "@/lib/reasoningProfiles";
import type { ChatModelInfo } from "@/types/chat";
import {
  isReasoningEffort as isKnownReasoningEffort,
  normalizeProviderApiProtocol,
  reasoningEffortOptions,
  type ProviderModelEntry,
  type CustomProviderConfig,
  type ReasoningEffort,
} from "@/types/setting";

/**
 * Input-bar thinking control.
 *
 * - `variants`: swap model IDs in the same family (Gemini High / Low / Agent).
 * - `effort`: keep the model, write `settings.reasoningEffort` using that
 *   family's official levels (DeepSeek low/high/max, GPT none/minimal/…, Grok
 *   low/medium/high/xhigh, …).
 */
export type ReasoningControl =
  { kind: "none" } | { kind: "variants" } | { kind: "effort"; profile: ReasoningProfile };

export type ResolveReasoningControlInput = {
  modelId: string;
  providerId: string;
  entry?: ChatModelInfo | null;
  customProviders?: CustomProviderConfig[];
  deepseekModels?: ProviderModelEntry[];
};

export function isReasoningEffort(value: string): value is ReasoningEffort {
  return isKnownReasoningEffort(value);
}

export function resolveReasoningControl(input: ResolveReasoningControlInput): ReasoningControl {
  const entry = input.entry ?? null;
  const custom = findCustomProvider(
    input.customProviders,
    entry?.provider ?? input.providerId,
    entry?.id ?? input.modelId,
  );
  const id = entry?.id ?? input.modelId;
  const pid = entry?.provider || input.providerId;
  const override =
    pid === "deepseek" || (!pid && !custom)
      ? input.deepseekModels?.find((item) => item.id === id)?.efforts
      : !pid || custom?.id === pid
        ? custom?.modelEfforts?.[id]
        : undefined;
  if (Array.isArray(override)) {
    const levels = reasoningEffortOptions.map((o) => o.value).filter((v) => override.includes(v));
    if (!levels.length) return { kind: "none" };
    return { kind: "effort", profile: { family: "generic", levels, defaultLevel: levels[0] } };
  }
  if (entry && modelHasThinkingVariants(entry)) {
    return { kind: "variants" };
  }

  const model = (entry?.id ?? input.modelId).trim().toLowerCase();
  const provider = (entry?.provider ?? input.providerId).trim().toLowerCase();

  const advertised = entry?.reasoning;
  if (advertised && !advertised.supported) {
    return { kind: "none" };
  }

  const responses =
    normalizeProviderApiProtocol(
      custom?.modelProtocols?.[entry?.id ?? input.modelId] ?? custom?.apiProtocol,
    ) === "responses";
  if (/(?:^|[-_./])kimi-k2[.]7-code\b/.test(model)) return { kind: "none" };
  const profile = profileForModel(model, provider, responses);
  if (profile) {
    return { kind: "effort", profile };
  }

  if (advertised?.supported) {
    return { kind: "effort", profile: genericReasoningProfile() };
  }

  if (custom && responses) {
    return { kind: "effort", profile: responsesReasoningProfile() };
  }

  return { kind: "none" };
}

export function effectiveReasoningEffort(
  requested: ReasoningEffort,
  control: ReasoningControl,
): ReasoningEffort {
  if (control.kind !== "effort") {
    return requested;
  }
  return clampReasoningEffort(requested, control.profile);
}

export function effortOptionsForControl(control: ReasoningControl) {
  if (control.kind !== "effort") {
    return [];
  }
  return control.profile.levels
    .map((value) => reasoningEffortOptions.find((option) => option.value === value))
    .filter((option): option is (typeof reasoningEffortOptions)[number] => option != null);
}

function findCustomProvider(
  providers: CustomProviderConfig[] | undefined,
  providerId: string,
  modelId: string,
): CustomProviderConfig | undefined {
  if (!providers?.length) {
    return undefined;
  }
  const pid = providerId.trim();
  if (pid) {
    const byId = providers.find((provider) => provider.id === pid);
    if (byId) {
      return byId;
    }
  }
  const mid = modelId.trim().toLowerCase();
  if (!mid) {
    return undefined;
  }
  return providers.find((provider) =>
    provider.models
      .split(/[\n,，]/)
      .map((part) => part.trim().toLowerCase())
      .includes(mid),
  );
}
