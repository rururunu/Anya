//! Fan-out of core bus events to Companion WebSocket clients.

use serde_json::json;

use super::super::protocol::ServerMessage;
use super::tasks::{Change, Phase};
use super::{broadcast_server_message, update_task, RemoteRunState};
use crate::core::chat::session_origin::RequestOrigin;
use crate::core::event::BusEvent;

pub fn on_bus_event(app: &tauri::AppHandle, event: &BusEvent) {
    match event {
        BusEvent::ChatStarted {
            session_id,
            user_message,
            assistant_message,
            ..
        } => {
            update_task(
                session_id,
                Change::Start {
                    id: &assistant_message.id,
                    started_at: assistant_message.timestamp,
                },
            );
            broadcast_server_message(&ServerMessage::Event {
                name: "chat.started".into(),
                data: json!({
                    "sessionId": session_id,
                    "userMessage": (!user_message.is_schedule_trigger()).then(|| json!({
                        "id": user_message.id,
                        "sessionId": user_message.session_id,
                        "role": "User",
                        "content": user_message.content,
                        "status": "Complete",
                        "createdAtEpochMs": user_message.timestamp,
                    })),
                    "assistantMessage": {
                        "id": assistant_message.id,
                        "sessionId": assistant_message.session_id,
                        "role": "Assistant",
                        "content": assistant_message.content,
                        "status": "Streaming",
                        "createdAtEpochMs": assistant_message.timestamp,
                    },
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            });
        }
        BusEvent::ChatDelta {
            session_id,
            message_id,
            delta,
        } => {
            update_task(
                session_id,
                Change::Model {
                    id: message_id,
                    phase: Phase::Running,
                },
            );
            broadcast_server_message(&ServerMessage::Event {
                name: "chat.delta".into(),
                data: json!({
                    "sessionId": session_id,
                    "messageId": message_id,
                    "delta": delta,
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            });
        }
        BusEvent::ChatFinished {
            session_id,
            message_id,
            content,
            reasoning,
            finish_reason,
        } => {
            let waiting_plan = finish_reason.as_deref() != Some("cancelled")
                && (crate::core::tools::plan_mode::shared_plan_mode_store()
                    .is_awaiting_approval(session_id)
                    || crate::core::tools::plan_mode::content_requests_plan_approval(content));
            let state = if waiting_plan {
                RemoteRunState::WaitingApproval
            } else {
                RemoteRunState::Idle
            };
            update_task(
                session_id,
                Change::Finish {
                    id: message_id,
                    state,
                },
            );
            let origin = crate::core::chat::session_origin::shared_session_origin_store()
                .finish_turn(message_id);
            if let Some(payload) = completion_payload(
                &origin,
                session_id,
                message_id,
                content,
                waiting_plan,
                finish_reason.as_deref(),
            ) {
                let device = origin.device_id().map(str::to_owned);
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let event = match super::super::delivery::enqueue_async(
                        &app,
                        "completion",
                        device.as_deref(),
                        payload.clone(),
                    )
                    .await
                    {
                        Ok(()) => "delivery.ready",
                        Err(error) => {
                            tracing::warn!(%error, "Could not persist phone completion");
                            "chat.completion"
                        }
                    };
                    super::send_to_companion(
                        device,
                        &ServerMessage::Event {
                            name: event.into(),
                            data: payload.as_object().cloned().unwrap_or_default(),
                        },
                    );
                });
            }
            let completed_at = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            broadcast_server_message(&ServerMessage::Event {
                name: "chat.finished".into(),
                data: json!({
                    "sessionId": session_id,
                    "messageId": message_id,
                    "content": content,
                    "reasoning": reasoning,
                    "completedAtEpochMs": completed_at,
                    "requestOrigin": origin.wire_name(),
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            });
        }
        // Transient turn status ("compressing context", "stream retry 2/5", "analyzing
        // images"…) — the desktop shows these as an activity line under the bubble.
        BusEvent::ChatStatus {
            session_id,
            message_id,
            progress_id,
            kind,
            snapshot,
        } => {
            broadcast_server_message(&ServerMessage::Event {
                name: "chat.status".into(),
                data: json!({
                    "sessionId": session_id,
                    "messageId": message_id,
                    "kind": kind,
                    "progressId": progress_id,
                    "snapshot": snapshot,
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            });
        }
        // Per-message prompt-cache hit rate (DeepSeek); the desktop shows "缓存命中 N%".
        BusEvent::TokenUsage {
            session_id: Some(session_id),
            message_id: Some(message_id),
            model,
            usage,
        } if usage.cache_read_tokens.is_some() => {
            broadcast_server_message(&ServerMessage::Event {
                name: "chat.tokenUsage".into(),
                data: json!({
                    "sessionId": session_id,
                    "messageId": message_id,
                    "model": model,
                    "inputTokens": usage.input_tokens,
                    "outputTokens": usage.output_tokens,
                    "cacheReadTokens": usage.cache_read_tokens.unwrap_or(0),
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            });
        }
        // The user bubble was rewritten after send (attachments / selection merged in).
        BusEvent::ChatUserContent {
            session_id,
            message_id,
            content,
        } => {
            broadcast_server_message(&ServerMessage::Event {
                name: "chat.userContent".into(),
                data: json!({
                    "sessionId": session_id,
                    "messageId": message_id,
                    "content": content,
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            });
        }
        BusEvent::ChatReasoning {
            session_id,
            message_id,
            content,
        } => {
            update_task(
                session_id,
                Change::Model {
                    id: message_id,
                    phase: Phase::Thinking,
                },
            );
            broadcast_server_message(&ServerMessage::Event {
                name: "chat.reasoning".into(),
                data: json!({
                    "sessionId": session_id,
                    "messageId": message_id,
                    "content": content,
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            });
        }
        BusEvent::TaskListUpdated { session_id, tasks } => {
            broadcast_server_message(&ServerMessage::Event {
                name: "session.tasks".into(),
                data: json!({
                    "sessionId": session_id,
                    "tasks": tasks,
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            });
        }
        BusEvent::PlanModeChanged {
            session_id,
            active,
            source,
        } => {
            if !*active {
                super::resume_run_state_after_interaction(app, session_id);
            }
            broadcast_server_message(&ServerMessage::Event {
                name: "session.planMode".into(),
                data: json!({
                    "sessionId": session_id,
                    "active": active,
                    "source": source,
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            });
        }
        BusEvent::ChatError {
            session_id,
            message_id,
            message,
        } => {
            crate::core::chat::session_origin::shared_session_origin_store()
                .finish_turn(message_id);
            update_task(
                session_id,
                Change::Finish {
                    id: message_id,
                    state: RemoteRunState::Error,
                },
            );
            broadcast_server_message(&ServerMessage::Event {
                name: "chat.error".into(),
                data: json!({
                    "sessionId": session_id,
                    "messageId": message_id,
                    "message": message,
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            });
        }
        BusEvent::ToolApprovalRequest {
            session_id,
            request_id,
            tool_name,
            title,
            ..
        } => {
            update_task(session_id, Change::Wait(RemoteRunState::WaitingApproval));
            broadcast_server_message(&ServerMessage::Event {
                name: "tool-approval".into(),
                data: json!({
                    "sessionId": session_id,
                    "requestId": request_id,
                    "toolName": tool_name,
                    "title": title,
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            });
        }
        BusEvent::AskUser {
            session_id,
            request_id,
            questions,
        } => {
            update_task(session_id, Change::Wait(RemoteRunState::WaitingAskUser));
            let title = questions
                .first()
                .map(|q| {
                    if q.header.trim().is_empty() {
                        q.question.clone()
                    } else {
                        q.header.clone()
                    }
                })
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "需要回答".into());
            broadcast_server_message(&ServerMessage::Event {
                name: "ask-user".into(),
                data: json!({
                    "sessionId": session_id,
                    "requestId": request_id,
                    "title": title,
                    "questions": questions,
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            });
        }
        BusEvent::FileOffer {
            recipient,
            session_id,
            offer_id,
            path,
            absolute_path: _,
            name,
            mime,
            size,
            workspace_id,
        } => {
            super::send_to_companion(
                recipient.clone(),
                &ServerMessage::Event {
                    name: "file.offer".into(),
                    data: json!({
                        "sessionId": session_id,
                        "offerId": offer_id,
                        "path": path,
                        "name": name,
                        "mime": mime,
                        "size": size,
                        "workspaceId": workspace_id,
                    })
                    .as_object()
                    .cloned()
                    .unwrap_or_default(),
                },
            );
        }
        BusEvent::UrlOffer {
            recipient,
            session_id,
            offer_id,
            label,
            origin_url,
            public_url,
        } => {
            super::send_to_companion(
                recipient.clone(),
                &ServerMessage::Event {
                    name: "url.offer".into(),
                    data: json!({
                        "sessionId": session_id,
                        "offerId": offer_id,
                        "label": label,
                        "originUrl": origin_url,
                        "publicUrl": public_url,
                    })
                    .as_object()
                    .cloned()
                    .unwrap_or_default(),
                },
            );
        }
        BusEvent::PathPermissionRequest {
            session_id,
            request_id,
            path,
            operation,
            tool_name,
        } => {
            // Same interaction surface as tool approval on Companion (allow once /
            // always / deny). Dedicated event so phone does not treat it as AskUser
            // with empty questions.
            update_task(session_id, Change::Wait(RemoteRunState::WaitingApproval));
            broadcast_server_message(&ServerMessage::Event {
                name: "path.permission".into(),
                data: json!({
                    "sessionId": session_id,
                    "requestId": request_id,
                    "toolName": tool_name,
                    "title": format!("路径权限 · {tool_name}"),
                    "preview": path,
                    "operation": operation,
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            });
        }
        BusEvent::ChatSessionTitleUpdated { session_id, title } => {
            broadcast_server_message(&ServerMessage::Event {
                name: "session.title".into(),
                data: json!({
                    "sessionId": session_id,
                    "title": title,
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            });
        }
        BusEvent::ToolStarted {
            session_id,
            subagent_id,
            parent_activity_id,
            message_id,
            activity_id,
            tool_name,
            title,
            kind,
            detail,
            arguments,
            preview,
        } => {
            let phase = if kind == "read" {
                Phase::Reading
            } else {
                Phase::UsingTool
            };
            update_task(
                session_id,
                Change::ToolStarted {
                    id: message_id,
                    activity: activity_id,
                    phase,
                },
            );
            broadcast_server_message(&ServerMessage::Event {
                name: "tool.started".into(),
                data: json!({
                    "sessionId": session_id,
                    "subagentId": subagent_id,
                    "parentActivityId": parent_activity_id,
                    "messageId": message_id,
                    "activityId": activity_id,
                    "toolName": tool_name,
                    "title": title,
                    "kind": kind,
                    "detail": detail,
                    "arguments": arguments,
                    "preview": preview,
                    "status": "running",
                    "success": true,
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            });
        }
        BusEvent::ToolFinished {
            session_id,
            subagent_id,
            parent_activity_id,
            message_id,
            activity_id,
            tool_name,
            title,
            kind,
            detail,
            arguments,
            preview,
            result,
            success,
        } => {
            // A plan-gate rejection ends the turn; do not leave Companion on
            // Streaming ("回答中") until ChatFinished arrives.
            let waiting =
                !*success && result.contains(crate::core::tools::plan_mode::PLAN_GATE_BLOCKED);
            update_task(
                session_id,
                Change::ToolFinished {
                    id: message_id,
                    activity: activity_id,
                    waiting,
                },
            );
            broadcast_server_message(&ServerMessage::Event {
                name: "tool.finished".into(),
                data: json!({
                    "sessionId": session_id,
                    "subagentId": subagent_id,
                    "parentActivityId": parent_activity_id,
                    "messageId": message_id,
                    "activityId": activity_id,
                    "toolName": tool_name,
                    "title": title,
                    "kind": kind,
                    "detail": detail,
                    "arguments": arguments,
                    "preview": preview,
                    "result": result,
                    "success": success,
                    "status": if *success { "done" } else { "error" },
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            });
        }
        _ => {}
    }
}

fn should_notify_completion(waiting_plan: bool, finish_reason: Option<&str>) -> bool {
    !waiting_plan
        && matches!(
            finish_reason,
            None | Some("stop" | "end_turn" | "stop_sequence" | "completed")
        )
}

fn completion_payload(
    origin: &RequestOrigin,
    session_id: &str,
    message_id: &str,
    content: &str,
    waiting_plan: bool,
    finish_reason: Option<&str>,
) -> Option<serde_json::Value> {
    if *origin == RequestOrigin::Desktop || !should_notify_completion(waiting_plan, finish_reason) {
        return None;
    }
    let mut payload = json!({
        "sessionId": session_id,
        "messageId": message_id,
        "requestOrigin": origin.wire_name(),
    });
    if *origin == RequestOrigin::Scheduled {
        payload["preview"] = json!(content.trim().chars().take(160).collect::<String>());
    }
    Some(payload)
}

#[cfg(test)]
mod completion_tests {
    use super::{completion_payload, should_notify_completion, RequestOrigin};

    #[test]
    fn scheduled_runs_queue_a_bounded_preview_but_manual_desktop_replies_do_not() {
        let content = format!("  {}  ", "定".repeat(200));
        let payload = |origin, waiting| {
            completion_payload(
                origin,
                "session-task-abc",
                "reply",
                &content,
                waiting,
                Some("stop"),
            )
        };
        let scheduled = payload(&RequestOrigin::Scheduled, false).unwrap();
        assert_eq!(scheduled["requestOrigin"], "scheduled");
        assert_eq!(scheduled["preview"], "定".repeat(160));
        assert_eq!(scheduled["messageId"], "reply");
        assert!(payload(&RequestOrigin::Scheduled, true).is_none());
        assert!(payload(&RequestOrigin::Desktop, false).is_none());
        let phone = payload(&RequestOrigin::Companion("phone-a".into()), false).unwrap();
        assert_eq!(phone["requestOrigin"], "companion");
        assert!(phone.get("preview").is_none());
    }

    #[test]
    fn only_finished_replies_notify() {
        assert!(should_notify_completion(false, Some("end_turn")));
        assert!(should_notify_completion(false, Some("stop")));
        assert!(!should_notify_completion(true, Some("stop")));
        for reason in [
            "user_paused",
            "cancelled",
            "unverified_completion",
            "max_steps",
        ] {
            assert!(!should_notify_completion(false, Some(reason)));
        }
    }
}
