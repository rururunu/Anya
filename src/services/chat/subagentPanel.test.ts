import { expect, it } from "vitest";
import type { ChatMessage, ToolActivity } from "@/types/chat";
import {
  subagentActivitiesForMessage,
  buildSubagentViewMessage,
  listSubagentEntries,
} from "./subagentPanel";

it("tracks a DSH run through completion and keeps unrelated work out of its reply", () => {
  const parent: ToolActivity = {
    id: "call-1",
    toolName: "subagent",
    title: "Subagent",
    kind: "tool",
    arguments: { prompt: "检查项目", read_only: true },
    status: "running",
    success: false,
  };
  const child: ToolActivity = {
    id: "read-1",
    toolName: "read",
    title: "Read",
    kind: "tool",
    parentActivityId: parent.id,
    subagentId: "child-1",
    status: "done",
    success: true,
  };
  const activities = [parent, child, { ...child, id: "other", parentActivityId: "other-run" }];
  const [running] = listSubagentEntries(activities, "zh-CN");
  expect(running).toMatchObject({ task: "检查项目", status: "running" });
  parent.status = "done";
  parent.success = true;
  parent.result = "**检查完成**";
  const [finished] = listSubagentEntries(activities, "zh-CN");
  expect(finished!.entryId).toBe(running!.entryId);
  const reply = buildSubagentViewMessage(finished!, parent, activities);
  expect(reply.content).toBe(parent.result);
  expect(reply.toolActivities?.map((activity) => activity.id)).toEqual(["read-1"]);
  parent.status = "error";
  parent.success = false;
  parent.result = "Failed";
  const [failed] = listSubagentEntries(activities, "zh-CN");
  expect(buildSubagentViewMessage(failed!, parent, activities)).toMatchObject({
    status: "error",
    content: "Failed",
  });
});

const parent: ToolActivity = {
  id: "batch",
  title: "Research",
  toolName: "subagent",
  arguments: { tasks: [{ prompt: "one" }, { prompt: "two" }] },
  kind: "tool",
  status: "running",
  success: true,
};

function result(slot: number, state: "done" | "error" | "cancelled"): ToolActivity {
  return {
    id: "batch:run:" + slot,
    subagentId: "worker-slot-" + slot,
    parentActivityId: "batch",
    title: "Subagent result",
    toolName: "subagent_result",
    kind: "subagent_result",
    arguments: { slot, state },
    status: state === "done" ? "done" : "error",
    success: state === "done",
    result: "result " + slot,
  };
}

function entries(status: ChatMessage["status"], ...toolActivities: ToolActivity[]) {
  const activities = subagentActivitiesForMessage({
    id: "message",
    role: "assistant",
    sessionId: "main",
    timestamp: 1,
    content: "",
    status,
    toolActivities,
  });
  return listSubagentEntries(activities, "zh-CN");
}

it("settles a failed second run before its sibling completes, even with stale tool activity", () => {
  const stale: ToolActivity = {
    ...result(1, "done"),
    id: "stale",
    toolName: "read",
    kind: "tool",
    status: "running",
  };
  const failed = result(1, "error");
  const pending = entries("streaming", parent, failed, stale);
  expect(pending.map((entry) => entry.status)).toEqual(["running", "error"]);
  const reply = buildSubagentViewMessage(pending[1]!, parent, [parent, failed, stale]);
  expect(reply.status).toBe("error");
  expect(reply.toolActivities?.map((item) => item.status)).toEqual(["error"]);
  const complete = entries("streaming", parent, failed, stale, result(0, "done"));
  expect(complete.map((entry) => [entry.status, entry.content])).toEqual([
    ["done", "result 0"],
    ["error", "result 1"],
  ]);
});

it("retains successful siblings on cancellation and settles historical orphan runs", () => {
  expect(entries("cancelled", parent, result(0, "done")).map((entry) => entry.status)).toEqual([
    "done",
    "cancelled",
  ]);
  expect(entries("error", parent).map((entry) => entry.status)).toEqual(["error", "error"]);
  expect(entries("done", parent, result(1, "cancelled")).map((entry) => entry.status)).toEqual([
    "error",
    "cancelled",
  ]);
});

it("does not treat a recoverable tool error as a failed agent and reads older reports by task number", () => {
  const search: ToolActivity = { ...result(0, "error"), kind: "tool", toolName: "search" };
  expect(entries("streaming", parent, search)[0]!.status).toBe("running");
  const done: ToolActivity = {
    ...parent,
    status: "done",
    result: "### Task 2\n### Conclusion\nFailed: stopped\n### Task 1\nrecovered",
  };
  expect(entries("done", done, search).map((entry) => entry.status)).toEqual(["done", "error"]);
});

it("keeps assigned names with their original parallel slots and supports unnamed history", () => {
  const named = {
    ...parent,
    arguments: {
      tasks: [
        { name: "星河", prompt: "Research astronomy", model: "model-a" },
        { name: "Ocean", prompt: "Research oceans" },
      ],
    },
  };
  const runs = entries("streaming", named, result(1, "done"));
  expect(runs.map((r) => r.model)).toEqual(["model-a", undefined]);
  const finished = entries("done", named, result(1, "done"), result(0, "done"));
  expect(finished.map((r) => [r.entryId, r.title])).toEqual(runs.map((r) => [r.entryId, r.title]));
  expect(runs.map((run) => [run.title, run.content])).toEqual([
    ["星河", ""],
    ["Ocean", "result 1"],
  ]);
  const single = { ...parent, arguments: { name: "小满", prompt: "weather" } };
  expect(entries("streaming", single)[0]!.title).toBe("小满");
  expect(entries("streaming", parent)[0]!.title).toContain("one");
});
