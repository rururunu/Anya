use crate::core::chat::error::ChatError;
use crate::core::event::BusEvent;
use crate::core::runtime::ChatMessage;

use super::ChatService;

impl ChatService {
    /// Cancels an in-flight assistant message by id.
    pub fn cancel(&self, message_id: &str) -> Result<(), ChatError> {
        self.agent_runtime.cancel(&self.conversation, message_id)
    }

    /// Cancels every in-flight assistant stream (e.g. Computer Use stop button).
    pub fn cancel_all_active(&self) {
        for message_id in self.agent_runtime.active_message_ids() {
            let _ = self.cancel(&message_id);
        }
    }

    /// Stops the assistant currently streaming in this session, if any.
    pub fn cancel_active_session(&self, session_id: &str) {
        if let Some(message_id) = self.agent_runtime.active_assistant_for_session(session_id) {
            let _ = self.cancel(&message_id);
        }
    }

    /// Returns the message history for a session.
    pub fn history(&self, session_id: &str) -> Result<Vec<ChatMessage>, ChatError> {
        let mut messages = self.conversation.history(session_id)?;
        messages.retain(|message| !message.is_schedule_trigger());
        Ok(messages)
    }

    /// Lists active chat sessions with summary metadata.
    pub fn list_sessions(&self) -> Vec<crate::models::chat::ChatSessionSummary> {
        self.conversation.list_sessions()
    }

    /// Lists archived chat sessions with summary metadata.
    pub fn list_archived_sessions(&self) -> Vec<crate::models::chat::ChatSessionSummary> {
        self.conversation.list_archived_sessions()
    }

    async fn unlink_task_chat(
        &self,
        session_id: &str,
    ) -> Result<Option<tokio::sync::OwnedMutexGuard<()>>, String> {
        if !session_id.starts_with("session-task-") {
            return Ok(None);
        }
        let guard = crate::core::schedule::delivery_guard().await;
        crate::core::schedule::remove_sessions(Some(session_id))?;
        self.cancel_active_session(session_id);
        Ok(Some(guard))
    }

    pub async fn delete_session(&self, session_id: &str) -> Result<(), String> {
        let _guard = self.unlink_task_chat(session_id).await?;
        self.conversation.delete_session(session_id);
        Ok(())
    }

    pub async fn set_session_archived(
        &self,
        session_id: &str,
        archived: bool,
    ) -> Result<(), String> {
        let _guard = if archived {
            self.unlink_task_chat(session_id).await?
        } else {
            None
        };
        self.conversation.set_session_archived(session_id, archived);
        Ok(())
    }

    /// Archives or unarchives all sessions bound to a workspace.
    pub async fn set_sessions_archived_for_workspace(
        &self,
        workspace_id: &str,
        archived: bool,
    ) -> Result<(), String> {
        let _guard = crate::core::schedule::delivery_guard().await;
        if archived {
            for session in self.list_sessions().into_iter().filter(|s| {
                s.workspace_id.as_deref() == Some(workspace_id)
                    && s.session_id.starts_with("session-task-")
            }) {
                crate::core::schedule::remove_sessions(Some(&session.session_id))?;
                self.cancel_active_session(&session.session_id);
            }
        }
        self.conversation
            .set_sessions_archived_for_workspace(workspace_id, archived);
        Ok(())
    }

    /// Branches a session at an optional message boundary.
    pub fn branch_session(
        &self,
        session_id: &str,
        until_message_id: Option<&str>,
    ) -> Result<crate::models::chat::ChatSessionSummary, String> {
        self.conversation
            .branch_session(session_id, until_message_id)
    }

    /// Renames a session and emits a title-updated event.
    pub fn set_session_title(&self, session_id: &str, title: &str) -> Result<String, String> {
        let title = self.conversation.rename_session_title(session_id, title)?;
        self.event_bus.emit(BusEvent::ChatSessionTitleUpdated {
            session_id: session_id.to_string(),
            title: title.clone(),
        });
        Ok(title)
    }

    /// Regenerates a session title from conversation context via the active provider.
    pub async fn regenerate_session_title(
        &self,
        session_id: &str,
        model_id: Option<&str>,
        model_provider: Option<&str>,
    ) -> Result<String, String> {
        let context_text = self
            .conversation
            .session_context_for_title(session_id)
            .ok_or_else(|| "当前对话没有可用于生成标题的消息".to_string())?;
        let overrides = crate::models::chat::ChatSendOverrides {
            model_id: model_id.map(str::to_string),
            model_provider: model_provider.map(str::to_string),
            ..Default::default()
        };
        let provider = self.resolve_provider(&overrides);
        let primary_user = self
            .conversation
            .primary_user_text_for_title(session_id)
            .unwrap_or_else(|| context_text.clone());
        let title = super::super::session_title::generate_session_title(
            provider,
            &context_text,
            &primary_user,
        )
        .await?;
        self.conversation.set_session_title(
            session_id,
            title.clone(),
            super::super::session_title::SessionTitleSource::Auto,
        );
        self.event_bus.emit(BusEvent::ChatSessionTitleUpdated {
            session_id: session_id.to_string(),
            title: title.clone(),
        });
        Ok(title)
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;
    use crate::core::ai::provider::ProviderError;
    use crate::core::chat::conversation_manager::create_message;
    use crate::core::runtime::{ChatRequest, MessageStatus, Role, StreamEvent};
    use crate::core::schedule::{create_task, list_tasks, runner::deliver_tasks, ScheduleSpec};
    use crate::core::tools::ToolRegistry;
    use tokio::sync::mpsc;

    struct TestHost;
    impl EventBus for TestHost {
        fn emit(&self, _: BusEvent) {}
    }
    #[async_trait::async_trait]
    impl AIProvider for TestHost {
        fn id(&self) -> &'static str {
            "test"
        }
        async fn stream(
            &self,
            _: ChatRequest,
            tx: mpsc::Sender<StreamEvent>,
        ) -> Result<(), ProviderError> {
            let _ = tx
                .send(StreamEvent::TurnComplete {
                    content: "scheduled reply".into(),
                    reasoning: None,
                    tool_calls: vec![],
                    finish_reason: Some("stop".into()),
                })
                .await;
            Ok(())
        }
    }

    fn test_chat() -> ChatService {
        let db = std::env::temp_dir().join(format!("anya-schedule-{}.db", uuid::Uuid::new_v4()));
        let tools = Arc::new(ToolManager::new(ToolRegistry::new()));
        ChatService {
            provider: Arc::new(TestHost),
            event_bus: Arc::new(TestHost),
            conversation: Arc::new(ConversationManager::new(db.clone())),
            workspace_manager: Arc::new(tokio::task::block_in_place(|| WorkspaceManager::new(db))),
            agent_runtime: AgentRuntime::new(Arc::new(TestHost), tools.clone()),
            tools,
            context_resolver: ContextResolver::new(),
            ask_store: Arc::new(AskStore::new()),
            path_permission_store: Arc::new(PathPermissionStore::new()),
            tasks: Default::default(),
            app_handle: None,
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn resume_reuses_the_original_assistant_and_preserves_progress() {
        let chat = test_chat();
        let session = format!("session-{}", uuid::Uuid::new_v4());
        let user = create_message(&session, Role::User, "original".into(), MessageStatus::Done);
        let partial = create_message(
            &session,
            Role::Assistant,
            "progress".into(),
            MessageStatus::Cancelled,
        );
        chat.conversation.append(&session, user.clone());
        chat.conversation.append(&session, partial.clone());
        let result = chat
            .send(
                Some(session.clone()),
                String::new(),
                Default::default(),
                None,
                true,
                crate::models::chat::ChatSendOverrides {
                    resume_message_id: Some(partial.id.clone()),
                    ..Default::default()
                },
                crate::core::chat::session_origin::RequestOrigin::Desktop,
            )
            .await
            .unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            while chat.history(&session).unwrap().last().unwrap().status != MessageStatus::Done {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        let history = chat.history(&session).unwrap();
        assert_eq!(result.user_message_id, user.id);
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].id, user.id);
        assert_eq!(history[1].id, partial.id);
        assert_eq!(history[1].role, Role::Assistant);
        assert_eq!(history[1].id, result.assistant_message_id);
        assert_eq!(history[1].content, "progress\n\nscheduled reply");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn scheduled_chats_survive_their_source_and_end_with_their_own_chat() {
        let chat = test_chat();
        let source = format!("source-{}", uuid::Uuid::new_v4());
        chat.conversation.append(
            &source,
            create_message(
                &source,
                Role::User,
                "source-only context".into(),
                MessageStatus::Done,
            ),
        );
        let create = |title: &str| {
            create_task(
                &chat.conversation,
                &source,
                title.into(),
                "report".into(),
                ScheduleSpec::Interval { every_minutes: 1 },
            )
            .unwrap()
        };
        let first = create("First");
        let second = create("Second");
        assert_ne!(first.session_id, second.session_id);
        for t in [&first, &second] {
            let entry = chat
                .list_sessions()
                .into_iter()
                .find(|s| s.session_id == t.session_id)
                .unwrap();
            assert_eq!(entry.preview, t.title);
            assert_eq!(entry.message_count, 1);
            let history = chat.history(&t.session_id).unwrap();
            assert_eq!(history.len(), 1);
            assert_eq!(history[0].role, Role::Assistant);
            for expected in [
                &t.title[..],
                &t.instruction[..],
                "每隔 1 分钟",
                "直接在这里",
            ] {
                assert!(history[0].content.contains(expected));
            }
        }
        chat.set_session_archived(&source, true).await.unwrap();
        deliver_tasks(
            &chat,
            vec![first.clone()],
            Default::default(),
            first.next_run_ms,
        )
        .await
        .unwrap();
        chat.delete_session(&source).await.unwrap();
        deliver_tasks(
            &chat,
            vec![second.clone()],
            Default::default(),
            second.next_run_ms,
        )
        .await
        .unwrap();
        for t in [&first, &second] {
            let history = chat.history(&t.session_id).unwrap();
            let users: Vec<_> = history.iter().filter(|m| m.role == Role::User).collect();
            assert!(users.is_empty());
            assert!(chat
                .conversation()
                .messages(&t.session_id)
                .iter()
                .any(|m| m.is_schedule_trigger() && m.content.contains(&t.title)));
            assert!(list_tasks(&t.session_id).unwrap()[0]
                .running_message_id
                .is_some());
        }
        chat.set_session_archived(&first.session_id, true)
            .await
            .unwrap();
        assert!(list_tasks(&first.session_id).unwrap().is_empty());
        assert!(chat
            .list_archived_sessions()
            .iter()
            .any(|s| s.session_id == first.session_id));
        chat.set_session_archived(&first.session_id, false)
            .await
            .unwrap();
        assert!(list_tasks(&first.session_id).unwrap().is_empty());
        assert_eq!(list_tasks(&source).unwrap().len(), 1);
        chat.delete_session(&second.session_id).await.unwrap();
        assert!(list_tasks(&source).unwrap().is_empty());
    }
}
