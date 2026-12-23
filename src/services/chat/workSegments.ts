import { SUBAGENT_TOOLS } from "@/services/chat/subagentTools";
import type { AskUserAnswerItem, ToolActivity } from "@/types/chat";
import { isImageGenActivity } from "@/services/chat/toolActivityEnrichment";

export const TASK_LIST_TOOLS = new Set(["update_tasks", "todo_write"]);

type WorkPart =
  | { type: "reasoning"; id: string; content: string }
  | { type: "inline"; id: string; activities: ToolActivity[]; operations: boolean }
  | { type: "process"; id: string; activities: ToolActivity[]; operations: boolean };

export type WorkSegment =
  | { type: "progress"; id: string; content: string }
  | Exclude<WorkPart, { type: "process" }>
  | { type: "narration"; id: string; content: string }
  | { type: "content"; id: string; content: string }
  | { type: "inject"; id: string; content: string }
  | { type: "ask-answer"; id: string; items: AskUserAnswerItem[] }
  | (Extract<WorkPart, { type: "process" }> & { parts?: WorkPart[] });

export function isGeneratedImageSegment(segment: WorkSegment): boolean {
  return (
    (segment.type === "inline" || segment.type === "process") &&
    segment.activities.length > 0 &&
    segment.activities.every((activity) => isImageGenActivity(activity))
  );
}

// Group before filtering out replies, so two runs separated by prose never merge.
export function groupWorkRuns(segments: WorkSegment[], live = false): WorkSegment[] {
  const result: WorkSegment[] = [];
  let parts: WorkPart[] = [];
  function flush() {
    if (!parts.length) return;
    const activities = parts.flatMap((part) => (part.type === "reasoning" ? [] : part.activities));
    if ((live || parts.length > 1) && activities.length) {
      result.push({
        type: "process",
        id: `run-${activities[0].id}`,
        activities,
        operations: parts.every((part) => part.type === "reasoning" || part.operations),
        parts,
      });
    } else {
      result.push(...parts);
    }
    parts = [];
  }

  for (const segment of segments) {
    if (
      segment.type === "reasoning" ||
      ((segment.type === "process" || segment.type === "inline") &&
        !segment.activities.some(
          (a) =>
            TASK_LIST_TOOLS.has(a.toolName) ||
            SUBAGENT_TOOLS.has(a.toolName) ||
            isImageGenActivity(a),
        ))
    ) {
      parts.push(segment);
    } else {
      flush();
      result.push(segment);
    }
  }
  flush();
  return result;
}
