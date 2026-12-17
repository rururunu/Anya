import { ref } from "vue";
import { describe, expect, it } from "vitest";
import { useSessionlessChatMode } from "./useSessionlessChatMode";

describe("pre-chat mode choice", () => {
  it("keeps an explicit mode for the new conversation without changing the default", () => {
    const defaultMode = ref("agent");
    const draft = useSessionlessChatMode(() => defaultMode.value);
    draft.choose("image");
    expect(draft.mode.value).toBe("image");
    expect(defaultMode.value).toBe("agent");
    defaultMode.value = "agent";
    expect(draft.mode.value).toBe("image");
    draft.reset();
    expect(draft.mode.value).toBe("agent");
  });

  it("can change the pre-chat choice before sending", () => {
    const draft = useSessionlessChatMode(() => "agent");
    draft.choose("agent");
    draft.choose("image");
    expect(draft.mode.value).toBe("image");
  });
});
