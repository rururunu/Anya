//! Deliver scheduled instructions through the ordinary chat service.
use super::ScheduledTask;
use super::{model::now_ms, store};
use crate::app_state::AppState;
use crate::core::chat::session_origin::RequestOrigin;
use crate::core::chat::{ChatService, SendPreferences};
use crate::core::runtime::MessageStatus;
use crate::core::tools::tool_approval::shared_tool_approval_store;
use crate::models::chat::ChatSendOverrides;
use crate::services::settings_store::get_settings;
use std::time::Duration;
use tauri::{AppHandle, Manager};

pub fn start_scheduler(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(20)).await;
            if let Err(error) = tick(&app).await {
                tracing::warn!(%error,"session scheduler tick failed");
            }
        }
    });
}

async fn tick(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let chat = state.core.chat();
    store::migrate_chats(&chat.conversation())?;
    let tasks = store::runnable_tasks(now_ms())?;
    if tasks.is_empty() {
        return Ok(());
    }
    let settings = get_settings(app)?;
    deliver_tasks(chat, tasks, (&settings).into(), now_ms()).await
}

pub(crate) async fn deliver_tasks(
    chat: &ChatService,
    tasks: Vec<ScheduledTask>,
    preferences: SendPreferences,
    now: i64,
) -> Result<(), String> {
    let sessions = chat.list_sessions();
    for task in tasks {
        let id = &task.session_id;
        if let Some(message_id) = &task.running_message_id {
            let found = chat.conversation().find_message(message_id);
            match found {
                Ok((owner, message)) if &owner == id || owner == task.source_session_id => {
                    match message.status {
                        MessageStatus::Done => {
                            store::finish(&task.id, message_id, &message.content, true)?
                        }
                        MessageStatus::Error | MessageStatus::Cancelled => {
                            store::finish(&task.id, message_id, &message.content, false)?
                        }
                        _ => (),
                    }
                }
                _ => store::finish(
                    &task.id,
                    message_id,
                    "Scheduled turn is no longer available",
                    false,
                )?,
            }
            continue;
        }
        // Archived/deleted chats must never be implicitly created by chat.send.
        let Some(session) = sessions.iter().find(|s| s.session_id == *id) else {
            continue;
        };
        let workspace = session.workspace_id.clone();
        let overrides = ChatSendOverrides {
            scheduled: true,
            captured_context: Some(Default::default()),
            tool_approval_mode: Some(shared_tool_approval_store().mode_for_session(id)),
            ..Default::default()
        };
        let _delivery = super::delivery_guard().await;
        if !store::claim(&task, now)? {
            continue;
        }
        let message = format!("定时任务到点了：「{}」\n\n{}", task.title, task.instruction);
        match chat
            .send(
                Some(id.clone()),
                message,
                preferences.clone(),
                workspace.clone(),
                workspace.is_none(),
                overrides,
                RequestOrigin::Scheduled,
            )
            .await
        {
            Ok(sent) => store::record_delivery(&task.id, &sent.assistant_message_id)?,
            Err(error) => store::retry_delivery(&task.id, &error.to_string())?,
        }
    }
    Ok(())
}
