// @vitest-environment happy-dom
import { mount } from "@vue/test-utils";
import { expect, it, vi } from "vitest";
import type { ChatMessage, ToolActivity } from "@/types/chat";
import ReplyEvidence from "./ReplyEvidence.vue";

vi.mock("@/stores/setting", () => ({ useSettingStore: () => ({ language: "zh-CN" }) }));

it("omits duplicate patches and distinguishes old checks from a failed rerun", async () => {
  const check: ToolActivity = {
    id: "test",
    title: "test",
    kind: "shell",
    toolName: "run_shell",
    status: "done",
    success: true,
    arguments: { command: "cargo test" },
    result: "exit_code: 0",
  };
  const edit = { ...check, id: "edit", toolName: "apply_patch" };
  const message: ChatMessage = {
    id: "m",
    sessionId: "s",
    role: "assistant",
    status: "cancelled",
    content: "",
    timestamp: 0,
    toolActivities: [check, edit],
  };
  const w = mount(ReplyEvidence, { props: { message } });
  expect(w.text()).toContain("修改前");
  expect(w.text()).not.toContain("通过");
  await w.setProps({
    message: {
      ...message,
      toolActivities: [check, edit, { ...check, id: "retry", result: "exit_code: 1" }],
    },
  });
  expect(w.text()).toContain("失败");
  expect(w.text()).not.toContain("通过");
  await w.setProps({ message: { ...message, toolActivities: [edit] } });
  expect(w.text()).toBe("");
  w.unmount();
});
