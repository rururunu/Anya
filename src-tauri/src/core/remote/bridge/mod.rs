//! Live session status fan-out for Companion clients.

mod events;
mod tasks;
pub use events::on_bus_event;
use tasks::{Change, RemoteTask, StatusStore};

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use tokio::sync::broadcast;

use super::protocol::ServerMessage;
use crate::app_state::AppState;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "PascalCase")]
pub enum RemoteRunState {
    #[default]
    Idle,
    Streaming,
    WaitingApproval,
    WaitingAskUser,
    Error,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteSessionDto {
    pub id: String,
    pub title: String,
    pub updated_at_epoch_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace_name: Option<String>,
    pub run_state: RemoteRunState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_task: Option<RemoteTask>,
    pub plan_mode_active: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteWorkspaceDto {
    pub id: String,
    pub name: String,
    pub pinned: bool,
}

static STATUS: OnceLock<Mutex<StatusStore>> = OnceLock::new();
type OutboundFrame = (Option<String>, String);
static OUTBOUND: OnceLock<broadcast::Sender<OutboundFrame>> = OnceLock::new();

fn status_store() -> &'static Mutex<StatusStore> {
    STATUS.get_or_init(|| Mutex::new(StatusStore::default()))
}

pub fn outbound_sender() -> broadcast::Sender<OutboundFrame> {
    OUTBOUND
        .get_or_init(|| {
            // 流式输出下 chat.delta 频率很高；容量过小会让慢客户端频繁 Lagged。
            // Lagged 时网关会补发全量快照兜底（见 gateway.rs）。
            let (tx, _) = broadcast::channel(2048);
            tx
        })
        .clone()
}

pub fn subscribe_outbound() -> broadcast::Receiver<OutboundFrame> {
    outbound_sender().subscribe()
}

pub fn broadcast_server_message(message: &ServerMessage) {
    send_to_companion(None, message);
}

fn send_to_companion(recipient: Option<String>, message: &ServerMessage) {
    if let Ok(text) = serde_json::to_string(message) {
        let _ = outbound_sender().send((recipient, text));
    }
}

/// Notify companion clients that an ask / approval / permission was resolved
/// (including when the desktop UI answered it).
pub fn push_interaction_resolved(request_id: &str, kind: &str, session_id: Option<&str>) {
    broadcast_server_message(&ServerMessage::Event {
        name: "interaction.resolved".into(),
        data: json!({
            "requestId": request_id,
            "kind": kind,
            "sessionId": session_id,
        })
        .as_object()
        .cloned()
        .unwrap_or_default(),
    });
}

/// A turn was rewound (desktop or phone); clients reload history from the gateway.
pub fn push_session_rewound(session_id: &str, turn: usize) {
    broadcast_server_message(&ServerMessage::Event {
        name: "session.rewound".into(),
        data: json!({
            "sessionId": session_id,
            "turn": turn,
        })
        .as_object()
        .cloned()
        .unwrap_or_default(),
    });
}

/// After desktop/phone resolves an interaction, drop a stale WaitingApproval
/// badge unless another request is still blocking this session.
pub fn resume_run_state_after_interaction(app: &AppHandle, session_id: &str) {
    if session_has_blocking_approval(app, session_id) {
        update_task(session_id, Change::Wait(RemoteRunState::WaitingApproval));
        return;
    }
    if session_has_ask(app, session_id) {
        update_task(session_id, Change::Wait(RemoteRunState::WaitingAskUser));
        return;
    }
    update_task(session_id, Change::Resume);
}

fn session_has_blocking_approval(app: &AppHandle, session_id: &str) -> bool {
    if crate::core::tools::plan_mode::shared_plan_mode_store().is_awaiting_approval(session_id) {
        return true;
    }
    if crate::core::tools::tool_approval::shared_tool_approval_store()
        .pending_items()
        .iter()
        .any(|item| item.session_id == session_id)
    {
        return true;
    }
    app.try_state::<crate::app_state::AppState>()
        .is_some_and(|state| {
            state
                .core
                .chat()
                .path_permission_store()
                .pending_items()
                .iter()
                .any(|item| item.session_id == session_id)
        })
}

fn session_has_ask(app: &AppHandle, session_id: &str) -> bool {
    app.try_state::<crate::app_state::AppState>()
        .is_some_and(|state| {
            state
                .core
                .chat()
                .ask_store()
                .pending_items()
                .iter()
                .any(|item| item.session_id == session_id)
        })
}

fn update_task(session_id: &str, change: Change<'_>) {
    let mut store = status_store().lock().unwrap_or_else(|e| e.into_inner());
    let (state_changed, task_changed) = store.apply(session_id, change);
    if state_changed {
        broadcast_server_message(&ServerMessage::Event {
            name: "session.status".into(),
            data: json!({"sessionId": session_id, "runState": store.state(session_id)})
                .as_object()
                .unwrap()
                .clone(),
        });
    }
    if task_changed {
        broadcast_server_message(&ServerMessage::Event {
            name: "task.status".into(),
            data: store.status(session_id).as_object().unwrap().clone(),
        });
    }
}

pub(super) fn task_statuses(session_ids: &[String]) -> Value {
    let store = status_store().lock().unwrap_or_else(|e| e.into_inner());
    let tasks: Vec<_> = session_ids.iter().map(|id| store.status(id)).collect();
    json!({ "tasks": tasks })
}

pub(super) fn run_state_for(session_id: &str) -> RemoteRunState {
    status_store()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .state(session_id)
}

pub fn build_session_snapshot(app: &AppHandle) -> Value {
    let Some(state) = app.try_state::<AppState>() else {
        return json!({ "sessions": [], "workspaces": [] });
    };
    let workspaces = state.core.workspaces().list();
    let workspace_names: HashMap<String, String> = workspaces
        .iter()
        .map(|w| (w.id.clone(), w.name.clone()))
        .collect();
    let summaries = state.core.chat().list_sessions();
    let store = status_store().lock().unwrap_or_else(|e| e.into_inner());
    let revision = store.revision;
    let sessions: Vec<RemoteSessionDto> = summaries
        .into_iter()
        .filter(|session| {
            !session.session_id.starts_with("plugin:") && !session.session_id.contains("-sub-")
        })
        .map(|session| {
            let mut dto = map_remote_session(&session, &workspace_names, &store);
            dto.workspace_id = session.workspace_id;
            dto
        })
        .collect();
    drop(store);
    let workspace_dtos: Vec<RemoteWorkspaceDto> = workspaces
        .into_iter()
        .map(|w| RemoteWorkspaceDto {
            id: w.id,
            name: w.name,
            pinned: w.pinned,
        })
        .collect();
    json!({ "sessions": sessions, "workspaces": workspace_dtos, "taskRevision": revision })
}

/// Archived sessions only (for Companion `session.listArchived`).
pub fn build_archived_session_list(app: &AppHandle) -> Value {
    let Some(state) = app.try_state::<AppState>() else {
        return json!({ "sessions": [] });
    };
    // Include archived workspaces so names still resolve after a workspace was archived.
    let workspace_names: HashMap<String, String> = state
        .core
        .workspaces()
        .list()
        .into_iter()
        .chain(state.core.workspaces().list_archived())
        .map(|w| (w.id, w.name))
        .collect();
    let summaries = state.core.chat().list_archived_sessions();
    let store = status_store().lock().unwrap_or_else(|e| e.into_inner());
    let sessions: Vec<RemoteSessionDto> = summaries
        .into_iter()
        .map(|session| map_remote_session(&session, &workspace_names, &store))
        .collect();
    json!({ "sessions": sessions })
}

pub fn build_archived_workspace_list(app: &AppHandle) -> Value {
    let Some(state) = app.try_state::<AppState>() else {
        return json!({ "workspaces": [] });
    };
    let workspaces: Vec<Value> = state
        .core
        .workspaces()
        .list_archived()
        .into_iter()
        .map(|workspace| {
            json!({
                "id": workspace.id,
                "name": workspace.name,
                "rootPath": workspace.root.to_string_lossy(),
                "pinned": workspace.pinned,
                "archived": true,
            })
        })
        .collect();
    json!({ "workspaces": workspaces })
}

fn map_remote_session(
    session: &crate::models::chat::ChatSessionSummary,
    workspace_names: &HashMap<String, String>,
    store: &StatusStore,
) -> RemoteSessionDto {
    RemoteSessionDto {
        id: session.session_id.clone(),
        title: session.preview.clone(),
        updated_at_epoch_ms: session.updated_at,
        // Deleted workspace bindings may remain on retained conversations.
        // Expose those sessions as unbound instead of recreating a ghost group.
        workspace_id: session
            .workspace_id
            .as_ref()
            .filter(|id| workspace_names.contains_key(*id))
            .cloned(),
        workspace_name: session
            .workspace_id
            .as_ref()
            .and_then(|id| workspace_names.get(id).cloned()),
        run_state: store.state(&session.session_id),
        active_task: store.task(&session.session_id).cloned(),
        plan_mode_active: crate::core::tools::plan_mode::shared_plan_mode_store()
            .is_active(&session.session_id),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::map_remote_session;
    use crate::models::chat::ChatSessionSummary;

    #[test]
    fn deleted_workspace_binding_is_not_sent_to_companion() {
        let session = ChatSessionSummary {
            session_id: "s1".into(),
            workspace_id: Some("deleted".into()),
            preview: "Kept conversation".into(),
            message_count: 1,
            turn_count: 1,
            estimated_tokens: 1,
            updated_at: 1,
            archived: false,
        };
        let store = super::StatusStore::default();
        let orphan = map_remote_session(&session, &HashMap::new(), &store);
        assert_eq!(orphan.workspace_id, None);
        assert_eq!(orphan.workspace_name, None);

        let known = HashMap::from([("deleted".into(), "Restored".into())]);
        let bound = map_remote_session(&session, &known, &store);
        assert_eq!(bound.workspace_id.as_deref(), Some("deleted"));
        assert_eq!(bound.workspace_name.as_deref(), Some("Restored"));
    }
}
