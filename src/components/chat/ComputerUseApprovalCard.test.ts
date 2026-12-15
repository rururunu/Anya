// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import ComputerUseApprovalCard from "./ComputerUseApprovalCard.vue";
import type { AskUserSession } from "@/composables/chat/useAskUserFlow";

function session(kind: string, name = "记事本"): AskUserSession {
  return {
    requestId: "req-1",
    questions: [{ header: "", question: name, options: [], kind }],
  };
}

describe("ComputerUseApprovalCard", () => {
  it("asks in the interface language and stays off the generic choice list", async () => {
    const answers: string[] = [];
    const wrapper = mount(ComputerUseApprovalCard, {
      props: {
        session: session("computer_use_app"),
        language: "zh-CN",
        submitAnswer: async (answer: string) => {
          answers.push(answer);
        },
      },
    });

    expect(wrapper.text()).toContain("等待审批");
    expect(wrapper.text()).toContain("记事本");
    expect(wrapper.text()).toContain("允许智能体自动操作此应用吗？");
    expect(wrapper.text()).toContain("风险提示");
    expect(wrapper.text()).toContain("记住对此应用的选择");
    expect(wrapper.text()).not.toContain("Allow once");
    expect(wrapper.text()).not.toContain("不选择，由我补充");

    await wrapper.get("input[type=checkbox]").setValue(true);
    await wrapper.get("button.cua-allow").trigger("click");

    const payload = JSON.parse(answers[0]) as {
      answers: Array<{ kind: string; selected: string[] }>;
    };
    expect(payload.answers[0]).toMatchObject({
      kind: "computer_use_app",
      selected: ["allow_always"],
    });
  });
});
