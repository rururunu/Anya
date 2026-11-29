import { describe, expect, it } from "vitest";
import type { ChatMessage, ToolActivity } from "@/types/chat";
import { activeMascotActivity, turnMascotState } from "./mascotState";

function call(
  toolName: string,
  kind: string,
  status: ToolActivity["status"] = "running",
): ToolActivity {
  return { id: toolName, toolName, kind, status, title: toolName, success: true };
}

function turn(toolActivities: ToolActivity[]): ChatMessage {
  return {
    id: "reply",
    sessionId: "session",
    role: "assistant",
    content: "",
    status: "streaming",
    timestamp: 0,
    toolActivities,
  };
}

describe("workbench mascot", () => {
  it.each([
    ["apply_patch", "edit", "editing"],
    ["write_file", "other", "editing"],
    ["web_search", "read", "reading"],
    ["search_files", "other", "reading"],
    ["read_shell_output", "shell", "executing"],
    ["run_command", "other", "executing"],
    ["plugin_browser__click", "other", "generic"],
  ])("identifies the current activity for %s", (name, kind, expected) => {
    expect(activeMascotActivity(turn([call(name, kind)]))).toBe(expected);
  });

  it("returns to the earlier running tool when a parallel call finishes", () => {
    const commands = turn([call("run_shell", "shell"), call("read_file", "read")]);
    expect(activeMascotActivity(commands)).toBe("reading");
    commands.toolActivities![1].status = "done";
    expect(activeMascotActivity(commands)).toBe("executing");
    commands.toolActivities![0].status = "error";
    expect(activeMascotActivity(commands)).toBeNull();
  });

  it("waits for an answer even when another tool is running", () => {
    expect(turnMascotState(turn([call("ask_user", "other"), call("read_file", "read")]))).toBe(
      "waiting",
    );
  });

  it("shows the cancelled state even if the last tool never finished", () => {
    const message = turn([call("read_file", "read")]);
    message.status = "cancelled";
    expect(turnMascotState(message)).toBe("cancelled");
  });

  it("resumes thinking after a reply has already streamed", () => {
    const message = turn([]);
    message.content = "I'll check.";
    message.workTimeline = [{ type: "reasoning", id: "r", content: "Considering the results" }];
    expect(turnMascotState(message)).toBe("thinking");
    message.workTimeline.push({ type: "content", id: "c", content: "The answer is" });
    expect(turnMascotState(message)).toBe("talking");
  });
});
