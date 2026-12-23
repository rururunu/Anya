import { it, expect } from "vitest";
import type { ChatMessage } from "@/types/chat";
import { finalReplyText, replyIndexes } from "./finalReply";
it("copies the final report once after automatic verification and keeps interrupted output", () => {
  const draft = "已完成更新 bat/version.json\n- 233 个包\n- 87 条更新".repeat(4);
  const final = "已验证 bat/version.json\n- 233 个包。".repeat(16);
  const m: ChatMessage = {
    id: "a",
    sessionId: "s",
    role: "assistant",
    timestamp: 1,
    status: "done",
    content: draft + final,
    workTimeline: [
      { type: "content", id: "a", content: draft },
      { type: "tool", id: "b", toolActivityId: "auto-verify-1" },
      { type: "content", id: "c", content: final },
    ],
  };
  expect(finalReplyText(m)).toBe(final);
  expect(finalReplyText({ ...m, status: "cancelled" })).toBe(m.content);
  expect(finalReplyText({ ...m, content: "newer reply" })).toBe("newer reply");
});

it("retains the latest report and a short follow-up, without duplicating the first report", () => {
  const report = "bat/version.json 已更新\n- 233 个包\n- 87 条更新\n" + "验证结果".repeat(24);
  const visible = replyIndexes(["正在更新", report, report + "已验证", "本轮只读核对，尚未提交。"]);
  expect([...visible].sort()).toEqual([2, 3]);
});
