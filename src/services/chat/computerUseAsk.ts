import type { AskUserSession } from "@/composables/chat/useAskUserFlow";

export type ComputerUseMode = "app" | "input";

/** Computer-control approval, separate from a generic ask or tool approval. */
export function computerUseAsk(
  session: AskUserSession | null | undefined,
): { requestId: string; mode: ComputerUseMode; name: string } | null {
  const question = session?.questions[0];
  const kind = question?.kind ?? "";
  if (!session || (kind !== "computer_use_app" && kind !== "computer_use_input")) return null;
  return {
    requestId: session.requestId,
    mode: kind === "computer_use_input" ? "input" : "app",
    name: question?.question?.trim() ?? "",
  };
}
