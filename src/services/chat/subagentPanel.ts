import { SUBAGENT_TOOLS } from "@/services/chat/subagentTools";
import {
  SUBAGENT_SESSION_MARKER,
  buildSubagentSessionId,
  findSubagentIdForEntry,
  groupChildActivitiesBySubagentId,
} from "@/services/chat/subagentSession";
import { tr } from "@/services/i18n";
import type { AppLanguage } from "@/types/setting";
import type { ChatMessage, ToolActivity } from "@/types/chat";

function assignedName(parent: ToolActivity, index: number) {
  const args = parent.arguments;
  const task = Array.isArray(args?.tasks) ? args.tasks[index] : args;
  const name = typeof task?.name === "string" ? task.name.trim() : "";
  return /^[\p{L}\p{N} _-]{1,24}$/u.test(name) ? name : "";
}

export type SubagentPanelEntry = {
  entryId: string;
  parentActivityId: string;
  taskIndex: number;
  title: string;
  task: string;
  status: "running" | "done" | "error" | "cancelled";
  content: string;
  model?: string;
  children: ToolActivity[];
};

/** Stable UI session id for a sub-agent row (parent activity + optional parallel index). */
export function buildSubagentPanelSessionId(parentSessionId: string, entryId: string): string {
  return `${parentSessionId}${SUBAGENT_SESSION_MARKER}panel-${entryId.replace(/:/g, "--")}`;
}

export function entryIdFromPanelSession(sessionId: string): string | null {
  const marker = `${SUBAGENT_SESSION_MARKER}panel-`;
  const index = sessionId.indexOf(marker);
  if (index < 0) return null;
  return sessionId.slice(index + marker.length).replace(/--/g, ":");
}

export function isSubagentPanelSessionId(sessionId: string): boolean {
  return sessionId.includes(`${SUBAGENT_SESSION_MARKER}panel-`);
}

export function resolvePanelSessionId(
  parentSessionId: string,
  activities: ToolActivity[],
  entryId: string,
): string {
  const subagentId = findSubagentIdForEntry(activities, entryId);
  if (subagentId) {
    return buildSubagentSessionId(parentSessionId, subagentId);
  }
  return buildSubagentPanelSessionId(parentSessionId, entryId);
}

/** Settle interrupted turns and batches whose last child finished before the parent event. */
export function subagentActivitiesForMessage(message: ChatMessage): ToolActivity[] {
  const activities = message.toolActivities ?? [];
  const live = message.status === "pending" || message.status === "streaming";
  return activities.map((activity) => {
    if (!SUBAGENT_TOOLS.has(activity.toolName)) return activity;
    if (message.status === "cancelled" && activity.status !== "done") {
      return { ...activity, status: "error", cancelled: true, success: false };
    }
    if (activity.status !== "running") return activity;
    const tasks = activity.arguments?.tasks;
    const count = Array.isArray(tasks) ? tasks.length : 1;
    const results = activities.filter(
      (child) => child.parentActivityId === activity.id && child.kind === "subagent_result",
    );
    const finished = count > 0 && results.length === count;
    if (!finished && live) return activity;
    const success = finished && results.some((child) => child.status === "done");
    return { ...activity, status: success ? "done" : "error", success };
  });
}

export function listSubagentEntries(
  activities: ToolActivity[],
  language: AppLanguage,
): SubagentPanelEntry[] {
  const entries: SubagentPanelEntry[] = [];
  for (const parent of activities.filter((activity) => SUBAGENT_TOOLS.has(activity.toolName))) {
    entries.push(...entriesForParent(parent, activities, language));
  }
  return entries;
}

export function findSubagentEntry(
  activities: ToolActivity[],
  entryId: string,
  language: AppLanguage,
): SubagentPanelEntry | null {
  const entries = listSubagentEntries(activities, language);
  const direct = entries.find((entry) => entry.entryId === entryId);
  if (direct) return direct;
  const byParent = entries.find((entry) => entry.parentActivityId === entryId);
  if (byParent) return byParent;
  return entries.find((entry) => entry.entryId === `${entryId}:0`) ?? null;
}

function entriesForParent(
  parent: ToolActivity,
  allActivities: ToolActivity[],
  language: AppLanguage,
): SubagentPanelEntry[] {
  const labels = taskLabels(parent);
  const groups = groupChildActivitiesBySubagentId(
    allActivities.filter((activity) => activity.parentActivityId === parent.id),
  );
  const models = taskModels(parent);
  const count = Math.max(1, labels.length, groups.length);
  return Array.from({ length: count }, (_, index) => {
    const entryId = `${parent.id}:${index}`;
    const group = groups[index] ?? [];
    const outcome = group.find((activity) => activity.kind === "subagent_result");
    const content = outcome?.result ?? completionFor(parent, index);
    const status = resolveStatus(parent, outcome, content);
    const children = group.filter((activity) => activity.kind !== "subagent_result");
    const task = labels[index] ?? labels[0] ?? fallbackTask(parent, language);
    return {
      entryId,
      parentActivityId: parent.id,
      taskIndex: index,
      content: status === "running" ? "" : content,
      title:
        assignedName(parent, index) ||
        shortTaskTitle(task, tr(language, "subagent.numbered", { count: index + 1 })),
      task,
      status,
      model: models[index] ?? models[0],
      children,
    };
  });
}

export function buildSubagentViewMessage(
  entry: SubagentPanelEntry,
  _parent: ToolActivity,
  allActivities: ToolActivity[],
): ChatMessage {
  const childIds = new Set(entry.children.map((activity) => activity.id));
  const scopedActivities = allActivities
    .filter(
      (activity) =>
        childIds.has(activity.id) ||
        entry.children.some((child) => activity.parentActivityId === child.id),
    )
    .map((activity) =>
      childIds.has(activity.id) ? { ...activity, parentActivityId: undefined } : activity,
    );
  return {
    id: `subagent-${entry.entryId}`,
    sessionId: "subagent",
    role: "assistant",
    content: entry.content,
    toolActivities: scopedActivities.map((activity) =>
      entry.status !== "running" && activity.status === "running"
        ? { ...activity, status: "error", success: false }
        : activity,
    ),
    status: entry.status === "running" ? "streaming" : entry.status,
    timestamp: Date.now(),
  };
}

// Individual tools may fail and recover. Only a run or the enclosing invocation settles an agent.
function resolveStatus(
  parent: ToolActivity,
  outcome: ToolActivity | undefined,
  content: string,
): SubagentPanelEntry["status"] {
  if (outcome?.arguments?.state === "cancelled") return "cancelled";
  if (outcome) return outcome.status;
  if (parent.cancelled) return "cancelled";
  if (parent.status !== "done") return parent.status;
  if (/^### Conclusion\s+Failed:/i.test(content)) return "error";
  return "done";
}

function taskLabels(activity: ToolActivity) {
  const args = activity.arguments ?? {};
  if (Array.isArray(args.tasks)) {
    return args.tasks.map((value) =>
      typeof value === "object" && value != null
        ? String((value as Record<string, unknown>).prompt ?? "").trim()
        : "",
    );
  }
  for (const value of [args.description, args.task, args.prompt]) {
    if (typeof value === "string" && value.trim()) return [value.trim()];
  }
  return activity.detail?.trim() ? [activity.detail.trim()] : [];
}

function taskModels(activity: ToolActivity) {
  const args = activity.arguments ?? {};
  if (Array.isArray(args.tasks)) {
    return args.tasks.map((value) =>
      typeof value === "object" && value != null
        ? String((value as Record<string, unknown>).model ?? "").trim() || undefined
        : undefined,
    );
  }
  return typeof args.model === "string" && args.model.trim() ? [args.model.trim()] : [];
}

function fallbackTask(activity: ToolActivity, language: AppLanguage) {
  return activity.title || tr(language, "subagent.executeTask");
}

function shortTaskTitle(prompt: string, prefix: string) {
  const lines = prompt
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean);
  const heading = lines.find((line) => /^#{1,6}\s+/.test(line));
  const source = heading ?? lines[0] ?? "";
  const cleaned = source
    .replace(/^#{1,6}\s+/, "")
    .replace(/^(?:任务|task|assignment)\s*[:：-]\s*/i, "")
    .replace(/[`*_~]/g, "")
    .trim();
  const title = cleaned ? `${prefix} · ${cleaned}` : prefix;
  return title.length > 72 ? `${title.slice(0, 71)}...` : title;
}

function completionFor(parent: ToolActivity, taskIndex: number) {
  const result = parent.result?.trim() ?? "";
  if (!Array.isArray(parent.arguments?.tasks) && parent.toolName !== "run_parallel_subagents")
    return result;
  if (!result.includes("### Task ")) return result;
  const sections = result.split(/^### Task (\d+)[ \t]*\r?$/gm);
  for (let i = 1; i < sections.length; i += 2) {
    if (Number(sections[i]) === taskIndex + 1) return sections[i + 1]?.trim() ?? "";
  }
  return "";
}
