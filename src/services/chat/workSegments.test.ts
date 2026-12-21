import { expect, it } from "vitest";
import { groupWorkRuns, type WorkSegment } from "./workSegments";

it("keeps task lists and narrated updates between independent work groups", () => {
  function tool(id: string, name = "run_shell"): WorkSegment {
    return {
      id,
      type: name === "update_tasks" ? "inline" : "process",
      operations: false,
      activities: [{ id, toolName: name, kind: "shell", title: id, status: "done", success: true }],
    };
  }
  const think = (id: string): WorkSegment => ({ type: "reasoning", id, content: id });
  const grouped = groupWorkRuns([
    tool("list1", "update_tasks"),
    tool("first"),
    think("a"),
    tool("wait", "wait_for_shell"),
    think("b"),
    tool("list2", "update_tasks"),
    tool("second"),
    think("c"),
    { type: "narration", id: "update", content: "Verified the result" },
    tool("third"),
    think("d"),
    tool("list3", "update_tasks"),
  ]);
  expect(
    grouped.map((item) => (item.type === "process" ? item.parts?.map((p) => p.id) : item.id)),
  ).toEqual([
    "list1",
    ["first", "a", "wait", "b"],
    "list2",
    ["second", "c"],
    "update",
    ["third", "d"],
    "list3",
  ]);
});
