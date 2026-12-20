//! Summarize only successful operations recorded on this assistant message.
//! No workspace-wide git diff: the checkout may contain unrelated user edits.
use super::post_edit_verify::{is_job_update, is_mutation_tool, VerificationQueue};
use super::types::ToolOutcome;
use crate::core::tools::context::{Tool, ToolContext};
use crate::core::tools::error::ToolError;
use serde_json::{json, Value};

pub(crate) struct ReviewChanges;
impl Tool for ReviewChanges {
    fn name(&self) -> &str {
        "review_changes"
    }
    fn read_only(&self) -> bool {
        true
    }
    fn description(&self) -> &str {
        "Review this agent's successful file operations in this turn and suggested project checks. Does not run commands or attribute arbitrary shell changes. Poll running_job_id before starting missing checks with the shell tool."
    }
    fn parameters_schema(&self) -> Value {
        json!({"type":"object","properties":{},"additionalProperties":false})
    }
    fn execute(&self, ctx: &ToolContext, _: Value) -> Result<String, ToolError> {
        let (session, message) = ctx
            .conversation
            .find_message(&ctx.assistant_message_id)
            .map_err(|_| ToolError::new("Current turn is unavailable"))?;
        if session != ctx.root_session_id() {
            return Err(ToolError::policy_denied("Turn belongs to another session"));
        }
        let mut queue = VerificationQueue::default();
        let mut shell_calls = 0;
        let mut edits = 0;
        let mut root_changed = false;
        for activity in message.tool_activities.unwrap_or_default() {
            ctx.ensure_not_cancelled()?;
            if activity.subagent_id != ctx.subagent_id || activity.status == "running" {
                continue;
            }
            let name = activity.tool_name.as_str();
            let batch = matches!(name, "run_parallel_subagents" | "subagent")
                && activity
                    .result
                    .as_deref()
                    .and_then(crate::core::tools::agent::parallel_paths)
                    .is_some();
            let shell = matches!(name, "run_shell" | "pwsh" | "bash");
            if shell {
                shell_calls += 1;
            }
            if !activity.success && !shell && !batch && !is_job_update(name) {
                continue;
            }
            if matches!(name, "enter_worktree" | "exit_worktree") {
                root_changed = true;
                queue = VerificationQueue::default();
                edits = 0;
                shell_calls = 0;
                continue;
            }
            if is_mutation_tool(name) {
                edits += 1;
            } else if !shell && !batch && !is_job_update(name) {
                continue;
            }
            queue.record(
                &[ToolOutcome {
                    call_id: activity.id,
                    tool_name: activity.tool_name,
                    arguments: activity.arguments.unwrap_or_default().to_string(),
                    result: activity.result.unwrap_or_default(),
                    success: activity.success,
                    user_denied: false,
                }],
                &ctx.workspace_root,
            );
        }
        let mut result = queue.review(&ctx.workspace_root);
        result["scope"] = json!("Current turn since the last worktree switch. Includes direct file tools and recorded parallel writes. Check shell, plugins and other delegations separately.");
        result["worktree_changed"] = json!(root_changed);
        result["file_operations"] = json!(edits);
        result["shell_calls"] = json!(shell_calls);
        Ok(result.to_string())
    }
}
