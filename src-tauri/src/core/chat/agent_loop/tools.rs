use std::collections::BTreeMap;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use futures_util::{stream, StreamExt};

use crate::core::ai::provider::ProviderError;
use crate::core::chat::limits::truncate_tool_output;
use crate::core::runtime::{ToolActivity, ToolCallPayload};
use crate::core::tools::context::ToolContext;
use crate::core::tools::display::build_activity_view;
use crate::core::tools::error::ToolError;
use crate::runtime::ToolManager;
use tracing::Instrument;

use super::post_edit_verify::VerificationQueue;
use super::types::{now_millis, StartedTool, ToolOutcome};
mod delegations;
pub(crate) use delegations::Delegations;

pub(crate) const MAX_PARALLEL_TOOLS: usize = 4;

// Only decorate activity snapshots. Dispatch, replay and loop detection use the original args.
fn activity_args(
    name: &str,
    args: &serde_json::Value,
    elapsed: Option<std::time::Duration>,
) -> serde_json::Value {
    let mut view = args.clone();
    if name == "wait_for_shell" || (name == "job_output" && args["wait"] == true) {
        if let Some(fields) = view.as_object_mut() {
            if let Some(duration) = elapsed {
                fields.insert("_waitDurationMs".into(), (duration.as_millis() as u64).into());
            } else {
                fields.insert("_waitStartedAt".into(), now_millis().into());
            }
        }
    }
    view
}

/// Execute contiguous groups in request order. Never move a read across a write.
pub struct ToolExecutor {
    tools: Arc<ToolManager>,
    tool_output_max_chars: usize,
    allowed_tools: Option<HashSet<String>>,
    pub(in crate::core::chat) instruction_dirs: Vec<PathBuf>,
    pub(in crate::core::chat) verification: BTreeMap<PathBuf, VerificationQueue>,
}

impl ToolExecutor {
    pub fn new(tools: Arc<ToolManager>, tool_output_max_chars: usize) -> Self {
        Self {
            tools,
            tool_output_max_chars,
            allowed_tools: None,
            instruction_dirs: Vec::new(),
            verification: BTreeMap::new(),
        }
    }

    pub fn set_allowed_tools(&mut self, names: impl IntoIterator<Item = String>) {
        self.allowed_tools = Some(names.into_iter().collect());
    }

    fn ensure_available(&self, name: &str) -> Result<(), ToolError> {
        if self
            .allowed_tools
            .as_ref()
            .is_some_and(|names| !names.contains(name))
        {
            let guidance = if self.tools.is_dsh() {
                "Use a tool from the provided tool definitions."
            } else {
                "Use an available tool or search_tools to discover capabilities permitted in this mode."
            };
            return Err(ToolError::new(format!(
                "Tool {name} is not allowed in the current tool set. {guidance}"
            )));
        }
        Ok(())
    }

    pub(crate) fn group_len(&self, calls: &[ToolCallPayload], ctx: &ToolContext) -> usize {
        use crate::core::tools::{agent::scope, tool_approval::shared_tool_approval_store};
        use crate::models::settings::ToolApprovalMode;

        if calls.len() < 2 {
            return calls.len();
        }
        let candidates = calls.iter().take(MAX_PARALLEL_TOOLS);
        let reads = candidates
            .clone()
            .take_while(|call| self.tools.is_read_only(&call.name))
            .count();
        if reads > 0 {
            return reads;
        }

        // Hooks can rewrite destinations or depend on the preceding write.
        let registry = self.tools.registry();
        let mut paths = Vec::new();
        for call in candidates {
            let Some(key) = registry
                .get(&call.name)
                .and_then(|tool| tool.single_write_path_key())
            else {
                break;
            };
            if paths.is_empty()
                && (shared_tool_approval_store().mode_for_session(ctx.root_session_id())
                    == ToolApprovalMode::Ask
                    || (!self.tools.is_dsh()
                        && scope::current(ctx).is_none()
                        && crate::core::plugins::shared_runtime().has_agent_hooks()))
            {
                break;
            }
            let Some(target) = serde_json::from_str::<serde_json::Value>(&call.arguments)
                .ok()
                .and_then(|args| {
                    scope::independent_target(&ctx.workspace_root, args[key].as_str()?, &paths)
                })
            else {
                break;
            };
            paths.push(target);
        }
        paths.len().max(1)
    }

    pub async fn execute_batch(
        &mut self,
        mut calls: &[ToolCallPayload],
        base: &ToolContext,
        cancelled: &Arc<AtomicBool>,
    ) -> Result<Vec<ToolOutcome>, ProviderError> {
        let started = std::time::Instant::now();
        let mut outcomes = Vec::with_capacity(calls.len());
        let mut groups = 0;
        let peak = AtomicUsize::new(0);
        while !calls.is_empty() {
            if cancelled.load(Ordering::Relaxed) || base.is_cancelled() {
                return Err(ProviderError::cancelled());
            }
            // A preceding call may have switched worktrees.
            let ctx = crate::core::tools::dsh::worktree::context(base)
                .map_err(|error| ProviderError::message(error.to_string()))?;
            let (group, remaining) = calls.split_at(self.group_len(calls, &ctx));
            let results = self.execute_group(group, &ctx, cancelled, &peak).await?;
            self.verification
                .entry(ctx.workspace_root.clone())
                .or_default()
                .record(&results, &ctx.workspace_root);
            outcomes.extend(results);
            calls = remaining;
            groups += 1;
        }
        tracing::info!(target: "peek.tool", calls = outcomes.len(), groups, peak_in_flight = peak.load(Ordering::Relaxed),
            dsh = self.tools.is_dsh(), elapsed_ms = started.elapsed().as_millis() as u64,
            "tool batch finished");
        Ok(outcomes)
    }

    async fn execute_group(
        &mut self,
        tool_calls: &[ToolCallPayload],
        tool_ctx: &ToolContext,
        cancelled: &Arc<AtomicBool>,
        peak: &AtomicUsize,
    ) -> Result<Vec<ToolOutcome>, ProviderError> {
        // Emit "running" UI events on the agent task before dispatching workers.
        let prepared: Vec<_> = tool_calls
            .iter()
            .map(|call| self.begin_tool_activity(call, tool_ctx))
            .collect();

        let active = &AtomicUsize::new(0);
        let mut width = tool_calls.len();
        let jobs: Vec<_> = prepared
            .into_iter()
            .map(|mut started| {
                let tools = Arc::clone(&self.tools);
                let mut execution_context = tool_ctx.clone();
                execution_context.parent_activity_id = Some(started.activity_id.clone());
                let tool_name = started.tool_name.clone();
                let hooked = self.ensure_available(&started.tool_name).and_then(|()| {
                    if self.tools.is_dsh()
                        || crate::core::tools::agent::scope::current(tool_ctx).is_some()
                    {
                        Ok(started.args.clone())
                    } else {
                        crate::core::plugins::before_tool(&started.tool_name, started.args.clone())
                    }
                });
                // A plugin could have become active since planning.
                if width > 1
                    && !tools.is_read_only(&tool_name)
                    && hooked.as_ref().is_ok_and(|args| args != &started.args)
                {
                    width = 1;
                }

                async move {
                    let tool_args = match hooked {
                        Ok(args) => args,
                        Err(error) => return (started, Err(error), std::time::Instant::now()),
                    };
                    // Track the effective file path if a host hook rewrote it.
                    if tool_args != started.args && crate::core::rules::instructions::file_target(&tool_name, &tool_args).is_some() {
                        started.args = tool_args.clone();
                    }
                    let span = tracing::info_span!(
                        target: "peek.tool",
                        "tool_dispatch",
                        tool = %tool_name,
                        call_id = %started.call_id,
                        session_id = %execution_context.session_id,
                    );
                    tracing::debug!(parent: &span, "tool start");
                    if cancelled.load(Ordering::Relaxed) || execution_context.is_cancelled() {
                        return (
                            started,
                            Err(ToolError::cancelled()),
                            std::time::Instant::now(),
                        );
                    }
                    let in_flight = active.fetch_add(1, Ordering::Relaxed) + 1;
                    peak.fetch_max(in_flight, Ordering::Relaxed);
                    let execution =
                        dispatch_with_read_retry(&tools, &execution_context, &tool_name, tool_args)
                            .instrument(span.clone())
                            .await;
                    active.fetch_sub(1, Ordering::Relaxed);
                    tracing::debug!(parent: &span, success = execution.is_ok(), "tool done");
                    (started, execution, std::time::Instant::now())
                }
            })
            .collect();

        // Complete out of order, but publish outcomes in the model’s original order.
        let finished: Vec<_> = stream::iter(jobs).buffered(width).collect().await;
        let mut outcomes = Vec::with_capacity(finished.len());
        let mut aborted = cancelled.load(Ordering::Relaxed) || tool_ctx.is_cancelled();
        for (started, execution, finished_at) in finished {
            aborted |= execution
                .as_ref()
                .err()
                .is_some_and(ToolError::is_cancelled);
            outcomes.push(self.finish_tool_activity(
                started,
                execution,
                tool_ctx,
                self.tool_output_max_chars,
                finished_at,
            ));
        }
        if aborted {
            return Err(ProviderError::cancelled());
        }
        Ok(outcomes)
    }

    fn begin_tool_activity(&self, call: &ToolCallPayload, tool_ctx: &ToolContext) -> StartedTool {
        let args: serde_json::Value =
            serde_json::from_str(&call.arguments).unwrap_or_else(|_| serde_json::json!({}));
        let activity_id = format!("tool-{}-{}", call.id, now_millis());
        let activity_view = build_activity_view(&call.name, &args, None);
        let preview_detail = activity_view.detail.clone();
        let tool_preview = self.tools.preview(tool_ctx, &call.name, &args);
        let display_args = activity_args(&call.name, &args, None);
        let display_sid = tool_ctx.root_session_id().to_string();
        tool_ctx.conversation.upsert_tool_activity(
            &display_sid,
            &tool_ctx.assistant_message_id,
            ToolActivity {
                id: activity_id.clone(),
                subagent_id: tool_ctx.subagent_id.clone(),
                parent_activity_id: tool_ctx.parent_activity_id.clone(),
                tool_name: call.name.clone(),
                title: activity_view.title.clone(),
                kind: activity_view.kind.clone(),
                detail: activity_view.detail.clone(),
                arguments: Some(display_args.clone()),
                result: None,
                preview: tool_preview.clone(),
                success: true,
                status: "running".to_string(),
            },
        );
        tool_ctx
            .event_bus
            .emit(crate::core::event::BusEvent::ToolStarted {
                session_id: display_sid,
                subagent_id: tool_ctx.subagent_id.clone(),
                parent_activity_id: tool_ctx.parent_activity_id.clone(),
                message_id: tool_ctx.assistant_message_id.clone(),
                activity_id: activity_id.clone(),
                tool_name: call.name.clone(),
                title: activity_view.title.clone(),
                kind: activity_view.kind.clone(),
                detail: activity_view.detail,
                arguments: display_args,
                preview: tool_preview.clone(),
            });
        StartedTool {
            started_at: std::time::Instant::now(),
            call_id: call.id.clone(),
            tool_name: call.name.clone(),
            activity_id,
            args,
            preview_detail,
            tool_preview,
        }
    }

    fn finish_tool_activity(
        &mut self,
        started: StartedTool,
        execution: Result<String, ToolError>,
        tool_ctx: &ToolContext,
        max_chars: usize,
        finished_at: std::time::Instant,
    ) -> ToolOutcome {
        let user_denied = execution
            .as_ref()
            .err()
            .is_some_and(ToolError::is_user_denied);
        let category = execution.as_ref().err().map(ToolError::category);
        let (raw_result, success) = match execution {
            Ok(value) => {
                let success = !matches!(started.tool_name.as_str(), "pwsh" | "bash" | "job_output")
                    || !value.contains("[exit code:")
                    || value.lines().rev().find_map(|line| {
                        line.strip_prefix("[exit code:")
                            .and_then(|n| n.strip_suffix(']'))
                            .and_then(|n| n.trim().parse::<i32>().ok())
                    }) == Some(0);
                let success = success
                    && (started.tool_name != "run_shell"
                        || !value.starts_with("exit_code:")
                        || super::post_edit_verify::shell_exit_code_ok(&value));
                let success = success
                    && !(matches!(
                        started.tool_name.as_str(),
                        "wait_for_shell" | "read_shell_output"
                    ) && value.starts_with("status: done")
                        && !super::post_edit_verify::shell_exit_code_ok(&value));
                let success = success
                    && !(started.tool_name == "generate_image"
                        && value.starts_with("Image batch: 0/"));
                (value, success)
            }
            Err(error) => (
                format!(
                    "tool error: {error}\n[Recovery] {}",
                    serde_json::json!({
                        "category":error.category(), "retryable": error.category() == crate::core::tools::error::ErrorCategory::Transient,
                        "next_action":error.category().guidance(), "retry_after_secs":error.retry_after_secs
                    })
                ),
                false,
            ),
        };
        let shell = matches!(
            started.tool_name.as_str(),
            "run_shell" | "read_shell_output" | "wait_for_shell" | "pwsh" | "bash" | "job_output"
        );
        let mut result =
            preserve_tool_output(tool_ctx.root_session_id(), &raw_result, max_chars, shell);
        // A long batch report can exceed the preview budget before its first newline.
        // Keep the authoritative file list intact for parent verification and replay.
        if matches!(
            started.tool_name.as_str(),
            "run_parallel_subagents" | "subagent"
        ) && crate::core::tools::agent::parallel_paths(&raw_result).is_some()
            && crate::core::tools::agent::parallel_paths(&result).is_none()
        {
            result.insert_str(
                0,
                &format!("{}\n", raw_result.lines().next().unwrap_or_default()),
            );
        }
        tracing::info!(
            target: "peek.tool", tool = %started.tool_name,
            mode = if self.tools.is_dsh() { "dsh" } else { "anya" },
            duration_ms = finished_at.duration_since(started.started_at).as_millis() as u64,
            success, error_category = ?category,
            output_bytes = raw_result.len(), returned_bytes = result.len(),
            truncated = raw_result.chars().count() > max_chars,
            "tool completed"
        );
        if self.tools.is_dsh() {
            result = result.replace(
                "; read_file for omitted evidence.",
                "; read for omitted evidence.",
            );
        }
        // Keep delivery metadata complete for cards and restart replay, even
        // when the model-facing tool output is clipped or spilled.
        let activity_result = if (started.tool_name == "present" && success)
            || started.tool_name == "generate_image"
        {
            raw_result.clone()
        } else {
            result.clone()
        };
        let finished = build_activity_view(&started.tool_name, &started.args, Some(&result));
        let display_args = activity_args(
            &started.tool_name,
            &started.args,
            Some(finished_at.duration_since(started.started_at)),
        );
        let mut stored_args = display_args.clone();
        if let Some(fields) = stored_args.as_object_mut() {
            fields.remove("_instructionDir");
            if success && tool_ctx.request_context.workspace.is_some() {
                if let Some(dir) = crate::core::rules::instructions::target_dir(
                    &tool_ctx.workspace_root, &started.tool_name, &started.args,
                ) {
                    fields.insert("_instructionDir".into(), dir.to_string_lossy().as_ref().into());
                    self.instruction_dirs.push(dir);
                }
            }
        }
        let detail = finished.detail.or(started.preview_detail);
        let display_sid = tool_ctx.root_session_id().to_string();
        tool_ctx.conversation.upsert_tool_activity(
            &display_sid,
            &tool_ctx.assistant_message_id,
            ToolActivity {
                id: started.activity_id.clone(),
                subagent_id: tool_ctx.subagent_id.clone(),
                parent_activity_id: tool_ctx.parent_activity_id.clone(),
                tool_name: started.tool_name.clone(),
                title: finished.title.clone(),
                kind: finished.kind.clone(),
                detail: detail.clone(),
                arguments: Some(stored_args),
                result: Some(activity_result.clone()),
                preview: started.tool_preview.clone(),
                success,
                status: if success { "done" } else { "error" }.to_string(),
            },
        );
        tool_ctx
            .event_bus
            .emit(crate::core::event::BusEvent::ToolFinished {
                session_id: display_sid,
                subagent_id: tool_ctx.subagent_id.clone(),
                parent_activity_id: tool_ctx.parent_activity_id.clone(),
                message_id: tool_ctx.assistant_message_id.clone(),
                activity_id: started.activity_id,
                tool_name: started.tool_name.clone(),
                title: finished.title,
                kind: finished.kind,
                detail,
                arguments: display_args,
                preview: started.tool_preview,
                result: activity_result,
                success,
            });
        if !self.tools.is_dsh() && crate::core::tools::agent::scope::current(tool_ctx).is_none() {
            crate::core::plugins::after_tool(&started.tool_name, success, &result);
        }
        ToolOutcome {
            call_id: started.call_id,
            tool_name: started.tool_name.clone(),
            arguments: serde_json::to_string(&started.args).unwrap_or_default(),
            result,
            success,
            user_denied,
        }
    }
}

async fn dispatch_with_read_retry(
    tools: &ToolManager,
    ctx: &ToolContext,
    name: &str,
    args: serde_json::Value,
) -> Result<String, ToolError> {
    let first = tools.dispatch_async(ctx, name, args.clone()).await;
    let retry = tools.is_read_only(name)
        && first.as_ref().err().is_some_and(|error| {
            !error.is_terminal()
                && !error.is_cancelled()
                && error.category() == crate::core::tools::error::ErrorCategory::Transient
        });
    if !retry {
        return first;
    }
    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    ctx.ensure_not_cancelled()?;
    tools.dispatch_async(ctx, name, args).await
}

/// Preserve actionable diagnostics that head/tail truncation would discard.
fn diagnostic_lines(raw: &str, budget: usize) -> String {
    let mut out = String::new();
    let mut seen = HashSet::new();
    for line in raw.lines() {
        let line = line.trim();
        let lower = line
            .chars()
            .take(256)
            .collect::<String>()
            .to_ascii_lowercase();
        if ![
            "error:",
            "error[",
            "error ts",
            "failed ",
            "fail ",
            "panic",
            "exception:",
            "traceback ",
        ]
        .iter()
        .any(|needle| lower.contains(needle))
            || !seen.insert(line)
        {
            continue;
        }
        if out.is_empty() {
            out.push_str("\n[Selected diagnostic lines from command output]\n");
        }
        out.extend(line.chars().take(300));
        out.push('\n');
        if seen.len() >= 10 || out.chars().count() >= budget {
            break;
        }
    }
    out.chars().take(budget).collect()
}

#[test]
fn diagnostics_are_bounded_and_deduplicated() {
    let value = diagnostic_lines(
        "building\nerror[E004]: missing\nerror[E004]: missing\nerror TS1234: mismatch",
        200,
    );
    assert_eq!(value.matches("missing").count(), 1);
    assert!(value.contains("TS1234"));
    assert!(!value.contains("building"));
}

/// Keep the complete result addressable after context truncation. Never build
/// artifact paths from model-controlled tool names, session IDs or arguments.
pub(super) fn preserve_tool_output(
    session_id: &str,
    raw: &str,
    max_chars: usize,
    shell: bool,
) -> String {
    if raw.chars().count() <= max_chars {
        return raw.to_owned();
    }
    let highlights = if shell && max_chars >= 2000 {
        diagnostic_lines(raw, max_chars / 4)
    } else {
        String::new()
    };
    let reference = match crate::core::tools::artifacts::save(session_id, "tool-results", "txt", raw) {
        Ok(path) => {
            let reference = format!("\n[Full tool output saved: {}; read_file for omitted evidence.]", path.display());
            if reference.chars().count() <= max_chars {
                reference
            } else {
                let id = path.file_stem().unwrap_or_default().to_string_lossy().replace('-', "");
                format!("\n[Full tool output saved: anya:{id}; read_file for omitted evidence.]")
            }
        }
        Err(_) => "\n[Could not save full tool output. Rerun with a narrower query.]".to_owned(),
    };
    let budget =
        max_chars.saturating_sub(reference.chars().count() + highlights.chars().count() + 48);
    let mut preview = truncate_tool_output(raw, budget);
    if !highlights.is_empty() {
        // Retain both the initial status header and terminal exit line.
        if let Some(index) = preview.find("\n\u{2026}[truncated ") {
            preview.insert_str(index, &highlights);
        }
    }
    preview.push_str(&reference);
    preview
}

#[cfg(test)]
mod output_tests {
    use super::*;
    #[test]
    fn long_shell_log_retains_diagnostics_and_status() {
        let root = std::env::temp_dir().join(format!("anya-log-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let filler = "x".repeat(5000);
        let raw = format!("start\n{filler}\nerror[E123]: critical\n{filler}\n[exit code: 0]");
        let result = preserve_tool_output(root.to_str().unwrap(), &raw, 2000, true);
        assert!(result.starts_with("start"));
        assert!(result.contains("error[E123]: critical"));
        assert!(result.contains("[exit code: 0]\n[Full tool output saved:"));
        assert!(result.chars().count() <= 2000);
        assert!(super::super::post_edit_verify::dsh_exit_ok(&result));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn truncated_output_has_a_retrievable_complete_artifact() {
        let root = std::env::temp_dir().join(format!("anya-output-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let raw = "HEAD".to_string()
            + &"x".repeat(1000)
            + "CRITICAL MIDDLE EVIDENCE"
            + &"y".repeat(1000)
            + "TAIL";
        let result = preserve_tool_output(root.to_str().unwrap(), &raw, 100, false);
        assert!(result.contains("Full tool output saved:"));
        let path = result.split_once("[Full tool output saved: ").unwrap().1.split_once("; read_file").unwrap().0;
        assert!(result.chars().count() <= 100);
        let path = crate::core::tools::artifacts::tool_result(root.to_str().unwrap(), path).unwrap();
        assert!(!root.join(".anya").exists());
        assert_eq!(std::fs::read_to_string(path).unwrap(), raw);
        std::fs::remove_dir_all(root).unwrap();
    }
}
