//! Create and manage the current conversation's scheduled tasks.

use serde_json::{json, Value};

use crate::core::schedule::{create_task, edit_schedule, list_tasks, ScheduleSpec};
use crate::core::tools::context::{Tool, ToolContext};
use crate::core::tools::error::ToolError;

pub(super) struct ManageScheduleTool;

impl Tool for ManageScheduleTool {
    fn name(&self) -> &str {
        "manage_schedule"
    }
    fn description(&self) -> &str {
        "Create, list, or cancel scheduled tasks. Each task runs in its own dedicated conversation and must have a self-contained instruction. Create or modify schedules only at the user’s explicit request. To change the time, use action update with the changed fields (spec for timing). In a dedicated task chat omit id to update the current task, keeping its conversation. Actions are create, update, list, cancel and set_enabled. For create, pass title, instruction, and spec. spec.type is once (atMs, unix milliseconds), interval (everyMinutes), daily (time as HH:MM local), weekdays (Monday to Friday at time), or weekly (weekday 0=Monday through 6=Sunday, plus time). For a weekday/workday (工作日) reminder, create exactly one task with spec.type=weekdays and the requested time."
    }
    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "action": { "type": "string", "enum": ["create", "update", "list", "cancel", "set_enabled"] },
                "title": { "type": "string" },
                "instruction": { "type": "string" },
                "id": { "type": "string" },
                "enabled": { "type": "boolean" },
                "spec": {
                    "type": "object",
                    "properties": {
                        "type": { "type": "string", "enum": ["once", "interval", "daily", "weekdays", "weekly"] },
                        "atMs": { "type": "number" },
                        "everyMinutes": { "type": "number" },
                        "time": { "type": "string" },
                        "weekday": { "type": "number" }
                    },
                    "required": ["type"]
                }
            },
            "required": ["action"]
        })
    }
    fn execute(&self, ctx: &ToolContext, args: Value) -> Result<String, ToolError> {
        let session = ctx.root_session_id();
        match args["action"].as_str().unwrap_or("") {
            "list" => {
                let tasks = list_tasks(session).map_err(ToolError::new)?;
                serde_json::to_string(&tasks).map_err(|error| ToolError::new(error.to_string()))
            }
            "cancel" => {
                let id = crate::core::schedule::task_id_for_chat(session, args["id"].as_str())
                    .map_err(ToolError::new)?;
                edit_schedule(session, id, true, None, None, None, None).map_err(ToolError::new)?;
                Ok("cancelled".into())
            }
            "set_enabled" => {
                let id = crate::core::schedule::task_id_for_chat(session, args["id"].as_str())
                    .map_err(ToolError::new)?;
                let enabled = args["enabled"]
                    .as_bool()
                    .ok_or_else(|| ToolError::new("enabled is required"))?;
                let task = edit_schedule(session, id, false, None, None, Some(enabled), None)
                    .map_err(ToolError::new)?;
                serde_json::to_string(&task).map_err(|error| ToolError::new(error.to_string()))
            }
            "update" => {
                let id = crate::core::schedule::task_id_for_chat(session, args["id"].as_str())
                    .map_err(ToolError::new)?;
                let spec = args.get("spec").map(parse_spec).transpose()?;
                let task = edit_schedule(
                    session,
                    id,
                    false,
                    args["title"].as_str(),
                    args["instruction"].as_str(),
                    args["enabled"].as_bool(),
                    spec,
                )
                .map_err(ToolError::new)?;
                if let Some(updated) = task.as_ref().filter(|_| args["title"].is_string()) {
                    ctx.conversation
                        .rename_session_title(&updated.session_id, &updated.title)
                        .map_err(ToolError::new)?;
                }
                serde_json::to_string(&task).map_err(|error| ToolError::new(error.to_string()))
            }
            "create" => {
                let spec = parse_spec(&args["spec"])?;
                let task = create_task(
                    &ctx.conversation,
                    session,
                    args["title"].as_str().unwrap_or("").to_string(),
                    args["instruction"].as_str().unwrap_or("").to_string(),
                    spec,
                )
                .map_err(ToolError::new)?;
                serde_json::to_string(&task).map_err(|error| ToolError::new(error.to_string()))
            }
            _ => Err(ToolError::new(
                "action must be create, update, list, cancel, or set_enabled",
            )),
        }
    }
}

fn parse_spec(value: &Value) -> Result<ScheduleSpec, ToolError> {
    serde_json::from_value(value.clone())
        .map_err(|error| ToolError::new(format!("Invalid schedule spec: {error}")))
}
