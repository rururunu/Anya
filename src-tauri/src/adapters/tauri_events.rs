use tauri::{AppHandle, Emitter};

use crate::core::event::{BusEvent, EventBus};
use crate::models::chat::{
    AskUserEvent, ChatContextNoticeEvent, ChatDeltaEvent, ChatErrorEvent, ChatFinishedEvent,
    ChatReasoningEvent, ChatSessionTitleUpdatedEvent, ChatStartedEvent, ChatStatusEvent,
    ChatTokenUsageEvent, ChatUserContentEvent, PathPermissionEvent, TaskListUpdatedEvent,
    ToolActivityEvent,
};

pub struct TauriEventBus {
    app: AppHandle,
}

impl TauriEventBus {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl EventBus for TauriEventBus {
    fn emit(&self, event: BusEvent) {
        crate::core::remote::on_bus_event(&self.app, &event);
        match event {
            BusEvent::InteractionResolved {
                session_id,
                request_id,
                kind,
            } => {
                crate::core::remote::push_interaction_resolved(
                    &request_id,
                    &kind,
                    Some(&session_id),
                );
                crate::core::remote::resume_run_state_after_interaction(&self.app, &session_id);
                crate::commands::window::dismiss_tracked_interaction_notifications(
                    &self.app,
                    Some(&request_id),
                    None,
                );
                let _ = self.app.emit(
                    "interaction-resolved",
                    serde_json::json!({"sessionId":session_id,"requestId":request_id,"kind":kind}),
                );
            }
            BusEvent::AgentEvent { event } => {
                let _ = self.app.emit("agent-event", event);
            }
            BusEvent::AgentDebugEvent { event } => {
                let _ = self.app.emit("agent-debug-event", event);
            }
            BusEvent::TokenUsage {
                session_id: Some(session_id),
                message_id,
                model,
                usage,
            } => {
                let _ = self.app.emit(
                    "chat-token-usage",
                    ChatTokenUsageEvent {
                        session_id,
                        message_id,
                        model,
                        usage,
                    },
                );
            }
            BusEvent::TokenUsage {
                session_id: None, ..
            } => {}
            BusEvent::SubagentStarted { .. }
            | BusEvent::SubagentProgress { .. }
            | BusEvent::SubagentFinished { .. } => {}
            BusEvent::ChatStarted {
                session_id,
                user_message,
                assistant_message,
                resume_plan,
            } => {
                let _ = self.app.emit(
                    "chat-started",
                    ChatStartedEvent {
                        session_id,
                        user_message: (!user_message.is_schedule_trigger()).then_some(user_message),
                        assistant_message,
                        resume_plan,
                    },
                );
            }
            BusEvent::ChatDelta {
                session_id,
                message_id,
                delta,
            } => {
                let _ = self.app.emit(
                    "chat-delta",
                    ChatDeltaEvent {
                        session_id,
                        message_id,
                        delta,
                    },
                );
            }
            BusEvent::ChatReasoning {
                session_id,
                message_id,
                content,
            } => {
                let _ = self.app.emit(
                    "chat-reasoning",
                    ChatReasoningEvent {
                        session_id,
                        message_id,
                        content,
                    },
                );
            }
            BusEvent::ChatStatus {
                session_id,
                message_id,
                kind,
                snapshot,
                ..
            } => {
                let _ = self.app.emit(
                    "chat-status",
                    ChatStatusEvent {
                        session_id,
                        message_id,
                        kind,
                        snapshot,
                    },
                );
            }
            BusEvent::ChatUserContent {
                session_id,
                message_id,
                content,
            } => {
                let _ = self.app.emit(
                    "chat-user-content",
                    ChatUserContentEvent {
                        session_id,
                        message_id,
                        content,
                    },
                );
            }
            BusEvent::ChatFinished {
                session_id,
                message_id,
                content,
                reasoning,
                finish_reason,
            } => {
                crate::core::plugins::finish_computer_turn(&message_id);
                crate::commands::window::notify_chat_completed(
                    &self.app,
                    &session_id,
                    &content,
                    finish_reason.as_deref(),
                );
                let _ = self.app.emit(
                    "chat-finished",
                    ChatFinishedEvent {
                        session_id,
                        message_id,
                        content,
                        reasoning,
                        finish_reason,
                    },
                );
            }
            BusEvent::ChatSessionTitleUpdated { session_id, title } => {
                let _ = self.app.emit(
                    "chat-session-title-updated",
                    ChatSessionTitleUpdatedEvent { session_id, title },
                );
            }
            BusEvent::ChatError {
                session_id,
                message_id,
                message,
            } => {
                crate::core::plugins::finish_computer_turn(&message_id);
                let _ = self.app.emit(
                    "chat-error",
                    ChatErrorEvent {
                        session_id,
                        message_id,
                        message,
                    },
                );
            }
            BusEvent::ChatContextNotice {
                session_id,
                kind,
                message,
                usage_ratio,
                folded_messages,
                estimated_tokens,
                context_window_tokens,
            } => {
                let _ = self.app.emit(
                    "chat-context-notice",
                    ChatContextNoticeEvent {
                        session_id,
                        kind,
                        message,
                        usage_ratio,
                        folded_messages,
                        estimated_tokens,
                        context_window_tokens,
                    },
                );
            }
            BusEvent::AskUser {
                session_id,
                request_id,
                questions,
            } => {
                let _ = self.app.emit(
                    "ask-user",
                    AskUserEvent {
                        session_id,
                        request_id,
                        questions: questions
                            .into_iter()
                            .map(|question| crate::models::chat::AskUserQuestion {
                                header: question.header,
                                question: question.question,
                                options: question
                                    .options
                                    .into_iter()
                                    .map(|option| crate::models::chat::AskUserOption {
                                        label: option.label,
                                        description: option.description,
                                    })
                                    .collect(),
                                multi_select: question.multi_select,
                                kind: question.kind,
                            })
                            .collect(),
                    },
                );
            }
            BusEvent::FileOffer {
                recipient: _,
                session_id,
                offer_id,
                path,
                absolute_path,
                name,
                mime,
                size,
                workspace_id,
            } => {
                let _ = self.app.emit(
                    "file-offer",
                    serde_json::json!({
                        "sessionId": session_id,
                        "offerId": offer_id,
                        "path": path,
                        "absolutePath": absolute_path,
                        "name": name,
                        "mime": mime,
                        "size": size,
                        "workspaceId": workspace_id,
                    }),
                );
            }
            BusEvent::UrlOffer {
                recipient: _,
                session_id,
                offer_id,
                label,
                origin_url,
                public_url,
            } => {
                let _ = self.app.emit(
                    "url-offer",
                    serde_json::json!({
                        "sessionId": session_id,
                        "offerId": offer_id,
                        "label": label,
                        "originUrl": origin_url,
                        "publicUrl": public_url,
                    }),
                );
            }
            BusEvent::PathPermissionRequest {
                session_id,
                request_id,
                path,
                operation,
                tool_name,
            } => {
                let _ = self.app.emit(
                    "path-permission",
                    PathPermissionEvent {
                        session_id,
                        request_id,
                        path,
                        operation,
                        tool_name,
                    },
                );
            }
            BusEvent::ToolApprovalRequest {
                session_id,
                request_id,
                tool_name,
                title,
                arguments,
                preview,
            } => {
                let _ = self.app.emit(
                    "tool-approval",
                    serde_json::json!({
                        "sessionId": session_id,
                        "requestId": request_id,
                        "toolName": tool_name,
                        "title": title,
                        "arguments": arguments,
                        "preview": preview,
                    }),
                );
            }
            BusEvent::PlanModeChanged {
                session_id,
                active,
                source,
            } => {
                let _ = self.app.emit(
                    "plan-mode-changed",
                    serde_json::json!({
                        "sessionId": session_id,
                        "active": active,
                        "source": source,
                    }),
                );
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
                let _ = self.app.emit(
                    "tool-started",
                    ToolActivityEvent {
                        session_id,
                        message_id,
                        activity_id,
                        subagent_id,
                        parent_activity_id,
                        tool_name,
                        title,
                        kind,
                        detail,
                        arguments,
                        result: None,
                        preview,
                        success: true,
                        status: "running".into(),
                    },
                );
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
                let _ = self.app.emit(
                    "tool-finished",
                    ToolActivityEvent {
                        session_id,
                        message_id,
                        activity_id,
                        subagent_id,
                        parent_activity_id,
                        tool_name,
                        title,
                        kind,
                        detail,
                        arguments,
                        result: Some(result),
                        preview,
                        success,
                        status: if success { "done" } else { "error" }.into(),
                    },
                );
            }
            BusEvent::TaskListUpdated { session_id, tasks } => {
                let _ = self.app.emit(
                    "task-list-updated",
                    TaskListUpdatedEvent { session_id, tasks },
                );
            }
            BusEvent::PlanUpdated {
                session_id,
                path,
                content,
            } => {
                let _ = self.app.emit(
                    "plan-updated",
                    serde_json::json!({
                        "sessionId": session_id,
                        "path": path,
                        "content": content,
                    }),
                );
            }
            BusEvent::SlashCommand {
                session_id,
                command,
                args,
            } => {
                let _ = self.app.emit(
                    "slash-command",
                    serde_json::json!({
                        "sessionId": session_id,
                        "command": command,
                        "args": args,
                    }),
                );
            }
        }
    }
}
