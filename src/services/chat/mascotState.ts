import type { MascotActivity, MascotState } from "@/types/mascot";
import { isAskUserTool } from "@/services/chat/askUserAnswer";
import { categorizeActivity } from "@/services/chat/toolActivityDisplay";
import type { I18nKey } from "@/services/i18n";
import type { ChatMessage, ToolActivity } from "@/types/chat";

export const MASCOT_STATE_LABEL_KEYS: Record<MascotState, I18nKey> = {
  idle: "mascotState.idle",
  thinking: "mascotState.thinking",
  working: "mascotState.working",
  talking: "mascotState.talking",
  waiting: "mascotState.waiting",
  done: "mascotState.done",
  error: "mascotState.error",
  cancelled: "mascotState.cancelled",
};

export const MASCOT_ACTIVITY_LABEL_KEYS: Record<MascotActivity, I18nKey> = {
  editing: "mascotActivity.editing",
  reading: "mascotActivity.reading",
  executing: "mascotActivity.executing",
  generic: "mascotState.working",
};

export function isWaitingForAskUser(message: Pick<ChatMessage, "toolActivities">) {
  return (message.toolActivities ?? []).some(
    (activity) => isAskUserTool(activity.toolName) && activity.status === "running",
  );
}

function activityForTool(activity: ToolActivity): MascotActivity {
  switch (activity.kind) {
    case "shell":
      return "executing";
    case "create":
    case "edit":
    case "delete":
    case "move":
      return "editing";
    case "read":
    case "search":
      return "reading";
  }
  // Plugin events and older activities can supply only a name or a generic kind.
  switch (activity.toolName) {
    case "run_shell":
    case "run_command":
    case "pwsh":
    case "bash":
      return "executing";
    case "apply_patch":
    case "write_file":
    case "write":
    case "edit":
    case "replace_in_file":
    case "replace_many_in_file":
    case "edit_notebook_cell":
    case "move_path":
    case "delete_text_range":
    case "delete_go_symbol":
      return "editing";
    case "read":
    case "read_office_file":
    case "read_image":
    case "web_search":
      return "reading";
    default:
      return categorizeActivity(activity) === "other" ? "generic" : "reading";
  }
}

/** The most recently started tool still running determines the work expression. */
export function activeMascotActivity(
  message: Pick<ChatMessage, "toolActivities">,
): MascotActivity | null {
  const activities = message.toolActivities ?? [];
  for (let index = activities.length - 1; index >= 0; index--) {
    if (activities[index].status === "running") return activityForTool(activities[index]);
  }
  return null;
}

export function turnMascotState(message: ChatMessage): MascotState {
  switch (message.status) {
    case "error":
      return "error";
    case "cancelled":
      return "cancelled";
    case "done":
      return "done";
  }
  if (isWaitingForAskUser(message)) return "waiting";
  if ((message.toolActivities ?? []).some((activity) => activity.status === "running")) {
    return "working";
  }
  const timeline = message.workTimeline;
  if (timeline?.[timeline.length - 1]?.type === "reasoning") return "thinking";
  return message.content.trim() ? "talking" : "thinking";
}
