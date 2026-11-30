use crate::core::runtime::ChatMessage;

use crate::core::tools::context::TaskItem;
use serde::{Deserialize, Serialize};

/// Where a plan-mode activation came from.
///
/// `Auto` used to silent-enter from Agent complexity detection (and got a 30s
/// auto-execute window). Agent no longer silent-enters; the variant remains so
/// older events deserialize. `Request` is an agent ask the user accepted.
/// `Manual` is the mode picker. Request and Manual always wait for approval.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlanModeSource {
    Auto,
    Manual,
    Request,
}

/// EventBus 事件 — Vue 只订阅这些，不感知 Provider。
#[derive(Debug, Clone)]
pub enum BusEvent {
    InteractionResolved {
        session_id: String,
        request_id: String,
        kind: String,
    },
    AgentEvent {
        event: crate::core::agent::AgentEventRecord,
    },
    AgentDebugEvent {
        event: crate::core::agent::AgentDebugEvent,
    },
    TokenUsage {
        session_id: Option<String>,
        message_id: Option<String>,
        model: String,
        usage: crate::core::token::TokenUsage,
    },
    SubagentStarted {
        subagent_id: String,
        parent_subagent_id: Option<String>,
        description: String,
        read_only: bool,
        depth: u32,
        timestamp_ms: u64,
    },
    SubagentProgress {
        subagent_id: String,
        kind: String,
        content: String,
        timestamp_ms: u64,
    },
    SubagentFinished {
        subagent_id: String,
        success: bool,
        summary: String,
        timestamp_ms: u64,
    },
    ChatStarted {
        session_id: String,
        user_message: ChatMessage,
        assistant_message: ChatMessage,
        resume_plan: bool,
    },
    ChatDelta {
        session_id: String,
        message_id: String,
        delta: String,
    },
    ChatReasoning {
        session_id: String,
        message_id: String,
        content: String,
    },
    ChatStatus {
        session_id: String,
        message_id: String,
        progress_id: Option<String>,
        kind: String,
        snapshot: Option<Box<ChatMessage>>,
    },
    ChatUserContent {
        session_id: String,
        message_id: String,
        content: String,
    },
    ChatFinished {
        session_id: String,
        message_id: String,
        content: String,
        reasoning: Option<String>,
        finish_reason: Option<String>,
    },
    ChatSessionTitleUpdated {
        session_id: String,
        title: String,
    },
    ChatError {
        session_id: String,
        message_id: String,
        message: String,
    },
    ChatContextNotice {
        session_id: String,
        kind: String,
        message: String,
        usage_ratio: f32,
        folded_messages: Option<usize>,
        estimated_tokens: usize,
        context_window_tokens: usize,
    },
    AskUser {
        session_id: String,
        request_id: String,
        questions: Vec<crate::core::tools::context::AskQuestion>,
    },
    /// Offer a workspace file to Companion / desktop for preview (metadata only).
    FileOffer {
        recipient: Option<String>,
        session_id: String,
        offer_id: String,
        path: String,
        absolute_path: String,
        name: String,
        mime: String,
        size: u64,
        workspace_id: Option<String>,
    },
    /// Offer a reverse-proxied local preview URL.
    UrlOffer {
        recipient: Option<String>,
        session_id: String,
        offer_id: String,
        label: String,
        origin_url: String,
        public_url: String,
    },
    PathPermissionRequest {
        session_id: String,
        request_id: String,
        path: String,
        operation: String,
        tool_name: String,
    },
    ToolApprovalRequest {
        session_id: String,
        request_id: String,
        tool_name: String,
        title: String,
        arguments: serde_json::Value,
        preview: Option<crate::core::tools::preview::ToolPreview>,
    },
    PlanModeChanged {
        session_id: String,
        active: bool,
        source: PlanModeSource,
    },
    ToolStarted {
        session_id: String,
        subagent_id: Option<String>,
        parent_activity_id: Option<String>,
        message_id: String,
        activity_id: String,
        tool_name: String,
        title: String,
        kind: String,
        detail: Option<String>,
        arguments: serde_json::Value,
        preview: Option<crate::core::tools::preview::ToolPreview>,
    },
    ToolFinished {
        session_id: String,
        subagent_id: Option<String>,
        parent_activity_id: Option<String>,
        message_id: String,
        activity_id: String,
        tool_name: String,
        title: String,
        kind: String,
        detail: Option<String>,
        arguments: serde_json::Value,
        preview: Option<crate::core::tools::preview::ToolPreview>,
        result: String,
        success: bool,
    },
    TaskListUpdated {
        session_id: String,
        tasks: Vec<TaskItem>,
    },
    PlanUpdated {
        session_id: String,
        path: String,
        content: String,
    },
    /// Frontend should handle navigation / UI slash commands.
    SlashCommand {
        session_id: String,
        command: String,
        args: String,
    },
}

/// 事件总线抽象 — Core 不依赖 Tauri，由 adapter 实现。
pub trait EventBus: Send + Sync {
    fn emit(&self, event: BusEvent);
}
