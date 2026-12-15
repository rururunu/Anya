use super::{positive, string, ToolContext, ToolError};
use serde_json::{json, Value};
use tauri::{Emitter, Listener, Manager};

fn page<T>(items: impl Iterator<Item = T>, args: &Value) -> Result<Vec<T>, ToolError> {
    let limit = positive(args, "limit", 20, 100)?;
    let offset = match args.get("offset") {
        None => 0,
        Some(n) => n
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(|| ToolError::new("offset must be nonnegative"))?,
    };
    Ok(items.skip(offset).take(limit).collect())
}

fn app(ctx: &ToolContext) -> Result<&tauri::AppHandle, ToolError> {
    ctx.app_handle
        .as_ref()
        .ok_or_else(|| ToolError::new("Anya desktop is unavailable"))
}

pub(super) fn execute(ctx: &ToolContext, name: &str, args: &Value) -> Result<String, ToolError> {
    let value = match name {
        "list_session" => {
            let sessions = if args["archived"] == true {
                ctx.conversation.list_archived_sessions()
            } else {
                ctx.conversation.list_sessions()
            };
            let workspace = args["workspace_id"].as_str();
            let visible = sessions.into_iter().filter(|s| {
                !s.session_id.contains("-sub-")
                    && workspace.is_none_or(|id| s.workspace_id.as_deref() == Some(id))
            });
            let rows = page(visible, args)?.into_iter().map(|s| json!({"id":s.session_id, "title":ctx.conversation.session_title(&s.session_id), "workspace_id":s.workspace_id, "updated_at":s.updated_at})).collect::<Vec<_>>();
            json!({"sessions": rows})
        }
        "list_workspace" => {
            let state = app(ctx)?.state::<crate::app_state::AppState>();
            let rows = page(state.core.workspaces().list().into_iter(), args)?.into_iter().map(|w| json!({"id":w.id,"title":w.name,"path":w.root,"created_at":w.created_at,"updated_at":w.last_used_at})).collect::<Vec<_>>();
            json!({"workspaces":rows})
        }
        "session_send_message" => {
            let id = string(args, "session_id")?;
            if id == ctx.root_session_id()
                || id.contains("-sub-")
                || !ctx
                    .conversation
                    .list_sessions()
                    .iter()
                    .any(|s| s.session_id == id)
            {
                return Err(ToolError::new(
                    "Select another unarchived independent session",
                ));
            }
            let app = app(ctx)?;
            let settings =
                crate::services::settings_store::get_settings(app).map_err(ToolError::new)?;
            let state = app.state::<crate::app_state::AppState>();
            let message = format!(
                "Session {} sent a message:\n{}",
                ctx.session_id,
                string(args, "message")?
            );
            let workspace = ctx.conversation.workspace_for_session(id);
            let origin = crate::core::chat::session_origin::shared_session_origin_store()
                .recipient(&ctx.assistant_message_id)
                .map(crate::core::chat::session_origin::RequestOrigin::Companion)
                .unwrap_or(crate::core::chat::session_origin::RequestOrigin::Desktop);
            let sent = crate::core::tools::agent::block_on_tool_future(state.core.chat().send(
                Some(id.into()),
                message,
                (&settings).into(),
                workspace.clone(),
                workspace.is_none(),
                Default::default(),
                origin,
            ))
            .map_err(|e| ToolError::new(e.to_string()))?;
            json!({"message_id":sent.user_message_id})
        }
        "schedule_edit" | "schedule_view" => {
            let session = ctx.root_session_id();
            let id = crate::core::schedule::task_id_for_chat(session, args["id"].as_str())
                .map_err(ToolError::new)?;
            if name == "schedule_view" {
                let task = crate::core::schedule::list_tasks(session)
                    .map_err(ToolError::new)?
                    .into_iter()
                    .find(|task| task.id == id)
                    .ok_or_else(|| ToolError::new("Schedule not found for this conversation"))?;
                json!(task)
            } else {
                for key in ["rrule", "target", "expectedUpdatedAt"] {
                    if args.get(key).is_some() {
                        return Err(ToolError::new(format!(
                            "Unsupported Anya schedule field: {key}"
                        )));
                    }
                }
                let task = crate::core::schedule::edit_schedule(
                    session,
                    id,
                    args["action"] == "delete",
                    args["title"].as_str(),
                    args["prompt"].as_str(),
                    args["active"].as_bool(),
                    args.get("spec")
                        .cloned()
                        .map(serde_json::from_value)
                        .transpose()
                        .map_err(|error| {
                            ToolError::new(format!("Invalid schedule spec: {error}"))
                        })?,
                )
                .map_err(ToolError::new)?;
                if let Some(updated) = task.as_ref().filter(|_| args["title"].is_string()) {
                    ctx.conversation
                        .rename_session_title(&updated.session_id, &updated.title)
                        .map_err(ToolError::new)?;
                }
                task.map_or_else(|| json!({"deleted":id}), |task| json!(task))
            }
        }
        "user_terminal_list" | "user_terminal_read" => {
            let lines = positive(args, "lines", 500, 10000)?;
            let app = app(ctx)?;
            let reply = format!("terminal-snapshot-{}", uuid::Uuid::new_v4());
            let (tx, rx) = std::sync::mpsc::channel();
            let handler = app.once(reply.clone(), move |event| {
                let _ = tx.send(event.payload().to_owned());
            });
            let result = app.emit_to("workbench", "terminal-snapshot-request", json!({"sessionId":ctx.root_session_id(),"reply":reply,"id":args["id"],"lines":lines})).map_err(|e| ToolError::new(e.to_string())).and_then(|()| rx.recv_timeout(std::time::Duration::from_secs(3)).map_err(|_| ToolError::new("Workbench terminal panel unavailable")));
            app.unlisten(handler);
            let response: Value = serde_json::from_str(&result?)?;
            if name == "user_terminal_list" {
                json!({"terminals":response.as_array().cloned().unwrap_or_default()})
            } else if response.is_null() {
                return Err(ToolError::new("Terminal not found for this conversation"));
            } else {
                response
            }
        }
        _ => return Err(ToolError::new("Unknown host tool")),
    };
    Ok(serde_json::to_string(&value)?)
}
