mod roles;
pub(crate) mod scope;

use std::sync::Arc;

use serde_json::{json, Value};

use crate::core::ai::provider::AIProvider;
use crate::core::chat::agent::AgentRunner;
use crate::core::event::BusEvent;
use crate::core::token::AccountingProvider;
use crate::core::tools::context::{Tool, ToolContext};
use crate::core::tools::error::ToolError;
use crate::core::tools::registry::ToolRegistry;

const SUBAGENT_PROMPT: &str = include_str!("../../../../prompts/subagent.md");
/// Per-call limit shared by the ordinary and DSH tools.
pub(crate) const MAX_PARALLEL_SUBAGENTS: usize = 10;
/// Parent-facing return budget; longer results spill to a workspace sidecar file.
const SUBAGENT_RETURN_MAX_CHARS: usize = 6_000;

pub fn register_all(registry: &mut ToolRegistry) {
    registry.register(Arc::new(RunSubagentTool));
}

pub fn is_subagent_tool(name: &str) -> bool {
    matches!(name, "subagent" | "run_subagent" | "run_parallel_subagents")
}

pub fn is_async_runtime_tool(name: &str) -> bool {
    matches!(
        name,
        "run_subagent"
            | "run_parallel_subagents"
            | "run_skill"
            | "explore_codebase"
            | "research_topic"
            | "review_code"
            | "review_security"
            | "generate_word"
            | "docx"
            | "pandoc"
    )
}

/// Prefer awaiting on the current Tokio runtime (no nested `block_on` from `spawn_blocking`).
/// Sync tools still reach this via [`block_on_tool_future`] for skills / legacy callers.
pub(crate) fn agent_name_schema() -> Value {
    json!({
        "type": "string",
        "description": "Choose a distinct, short name in the user's language for this agent based on its assignment. Use only letters, numbers, spaces, hyphens or underscores.",
        "minLength": 1,
        "maxLength": 24
    })
}

// Only a short display label may enter the child's system message.
pub(crate) fn agent_name(args: &Value) -> Option<&str> {
    let name = args.get("name")?.as_str()?.trim();
    (!name.is_empty()
        && name.chars().count() <= 24
        && name.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')))
        .then_some(name)
}

pub async fn run_subagent(
    ctx: &ToolContext,
    prompt: &str,
    read_only: bool,
    model: Option<&str>,
) -> Result<String, ToolError> {
    run_subagent_with_scope(ctx, prompt, read_only, model, None, None, None).await
}

async fn run_subagent_with_scope(
    ctx: &ToolContext,
    prompt: &str,
    read_only: bool,
    model: Option<&str>,
    in_scope_paths: Option<&[String]>,
    name: Option<&str>,
    instructions: Option<&'static str>,
) -> Result<String, ToolError> {
    if !ctx.can_spawn_subagent() {
        return Err(ToolError::new("subagent depth limit reached"));
    }
    let provider = resolve_subagent_provider(ctx, model)?;
    let registry = ctx
        .registry
        .clone()
        .ok_or_else(|| ToolError::new("registry unavailable"))?;
    let child = ctx.child_subagent(prompt);
    let mut prompt_context = ctx.clone();
    prompt_context.provider = Some(Arc::clone(&provider));
    let full_prompt = build_subagent_prompt(&prompt_context, prompt, in_scope_paths);
    let result = execute_child(
        provider,
        ctx.provider.clone(),
        registry,
        child.clone(),
        full_prompt,
        prompt,
        read_only,
        ctx.subagent_id.clone(),
        name,
        instructions,
    )
    .await;
    finish_run(&child, 0, result)
}

// A child can finish before its siblings, without any tool calls, or after a
// recoverable tool failure. Persist its own outcome alongside the parent turn.
fn finish_run(
    child: &ToolContext,
    slot: usize,
    result: Result<String, ToolError>,
) -> Result<String, ToolError> {
    let Some(parent) = &child.parent_activity_id else {
        return result;
    };
    let result = child.ensure_not_cancelled().and(result);
    let (state, body) = match &result {
        Ok(answer) => ("done", answer.clone()),
        Err(error) if error.is_cancelled() => ("cancelled", error.to_string()),
        Err(error) => ("error", error.to_string()),
    };
    let session_id = child.root_session_id().to_owned();
    let message_id = child.assistant_message_id.clone();
    let activity = crate::core::runtime::ToolActivity {
        id: format!("{parent}:run:{slot}"),
        subagent_id: child.subagent_id.clone(),
        parent_activity_id: Some(parent.clone()),
        tool_name: "subagent_result".into(),
        title: "Subagent result".into(),
        kind: "subagent_result".into(),
        arguments: Some(json!({"slot": slot, "state": state})),
        detail: None,
        result: Some(body.clone()),
        preview: None,
        status: if result.is_ok() { "done" } else { "error" }.into(),
        success: result.is_ok(),
    };
    child.conversation.upsert_tool_activity(&session_id, &message_id, activity.clone());
    child.event_bus.emit(BusEvent::ToolFinished {
        session_id,
        message_id,
        activity_id: activity.id,
        subagent_id: activity.subagent_id,
        parent_activity_id: activity.parent_activity_id,
        tool_name: activity.tool_name,
        title: activity.title,
        kind: activity.kind,
        detail: None,
        arguments: activity.arguments.unwrap_or_default(),
        result: body,
        preview: None,
        success: activity.success,
    });
    result
}

pub fn run_subagent_sync(
    ctx: &ToolContext,
    prompt: &str,
    read_only: bool,
) -> Result<String, ToolError> {
    block_on_tool_future(run_subagent(ctx, prompt, read_only, None))
}

fn model_token(args: &Value) -> Option<String> {
    crate::core::ai::model_ref::model_ref_from_value(&args["model"]).map(|parsed| {
        if parsed.provider.is_empty() {
            parsed.id
        } else {
            serde_json::json!([parsed.provider, parsed.id]).to_string()
        }
    })
}

fn resolve_subagent_provider(
    ctx: &ToolContext,
    requested_model: Option<&str>,
) -> Result<Arc<dyn AIProvider>, ToolError> {
    let parent = || {
        ctx.provider
            .clone()
            .ok_or_else(|| ToolError::new("provider unavailable"))
    };

    let Some(model) = requested_model
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return parent();
    };

    // Without app settings we cannot validate collaboration routing — keep the parent.
    let Some(app) = ctx.app_handle.clone() else {
        return parent();
    };

    let settings = crate::services::settings_store::get_settings(&app).map_err(|error| {
        ToolError::new(format!("failed to load collaboration settings: {error}"))
    })?;

    // Coordinators often still pass `model` when collaboration is off; ignore the override.
    if !settings.multi_model_collaboration {
        return parent();
    }

    let (provider_hint, model_id) = crate::core::ai::model_ref::select_collaboration_model(
        &settings.collaboration_models,
        model,
    )
    .map_err(ToolError::new)?;

    // mimo-v2-omni (etc.) must not be POSTed to DeepSeek/Console Go.
    if !crate::core::ai::registry::can_serve_chat_model(&settings, &model_id, &provider_hint) {
        return parent();
    }

    let provider = if provider_hint.is_empty() {
        crate::core::ai::registry::resolve_provider_for_model(app.clone(), model_id.clone())
    } else {
        crate::core::ai::resolve_provider_for_selection(
            app.clone(),
            model_id.clone(),
            provider_hint,
        )
    };
    Ok(Arc::new(AccountingProvider::new(provider, model_id)))
}

pub async fn run_parallel_subagents(
    ctx: &ToolContext,
    tasks: Vec<Value>,
) -> Result<String, ToolError> {
    use futures_util::future::join_all;

    if tasks.len() > MAX_PARALLEL_SUBAGENTS {
        return Err(ToolError::new(format!(
            "parallel subagent limit is {MAX_PARALLEL_SUBAGENTS}; got {}",
            tasks.len()
        )));
    }

    let roles = tasks.iter().map(roles::resolve).collect::<Result<Vec<_>, _>>()?;
    let scopes = scope::WriteScope::plan(ctx, &tasks)?;
    let has_writers = scopes.iter().any(Option::is_some);
    let registry = ctx
        .registry
        .clone()
        .ok_or_else(|| ToolError::new("registry unavailable"))?;

    let mut jobs = Vec::with_capacity(tasks.len());
    let parent_subagent_id = ctx.subagent_id.clone();
    for (idx, ((task, scope), role)) in tasks.into_iter().zip(scopes).zip(roles).enumerate() {
        if !ctx.can_spawn_subagent() {
            return Err(ToolError::new("subagent depth limit reached"));
        }
        let prompt = task["prompt"].as_str().unwrap_or("").to_string();
        let model = model_token(&task);
        let in_scope = task
            .get("in_scope_paths")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect::<Vec<_>>()
            });
        let mut child = ctx.child_subagent(&prompt);
        if let Some(id) = &mut child.subagent_id {
            id.push_str(&format!("-slot-{idx}"));
        }
        // Keep the real resolve error — do not collapse to "runtime unavailable".
        let provider = resolve_subagent_provider(ctx, model.as_deref());
        let fallback = ctx.provider.clone();
        let registry = match &scope {
            Some(scope) => Arc::new(registry.scoped_writer(Arc::clone(scope))),
            None => Arc::clone(&registry),
        };
        child.registry = Some(Arc::clone(&registry));
        let parent_subagent_id = parent_subagent_id.clone();
        let handoff_ctx = ctx.clone();
        // Concurrent shared-gateway backends (e.g. Console Go) can 500 when hit
        // with a burst of simultaneous streams. Stagger job starts so they do
        // not all open a connection in the same instant.
        let stagger = std::time::Duration::from_millis(350 * idx as u64);
        jobs.push(async move {
            if !stagger.is_zero() {
                tokio::time::sleep(stagger).await;
            }
            let result = match child.ensure_not_cancelled().and(provider) {
                Ok(provider) => {
                    let mut full = build_subagent_prompt(&handoff_ctx, &prompt, in_scope.as_deref());
                    if let Some(scope) = &scope {
                        full.push_str("\n\n");
                        full.push_str(&scope.instruction());
                    }
                    execute_child(
                        provider,
                        fallback,
                        registry,
                        child.clone(),
                        full,
                        &prompt,
                        scope.is_none(),
                        parent_subagent_id,
                        agent_name(&task),
                        role.instructions,
                    )
                    .await
                }
                Err(error) => Err(error),
            };
            let touched = scope.map(|scope| scope.touched()).unwrap_or_default();
            (idx, finish_run(&child, idx, result), touched)
        });
    }

    let mut ordered = join_all(jobs).await;
    ordered.sort_by_key(|(idx, _, _)| *idx);

    ctx.ensure_not_cancelled()?;
    let all_failed = ordered.iter().all(|(_, result, _)| result.is_err());
    let mut formatted = Vec::new();
    if has_writers {
        let touched: std::collections::BTreeSet<_> =
            ordered.iter().flat_map(|(_, _, paths)| paths).collect();
        formatted.push(format!("{}{}\nVerify these files after integration. Failed tasks may have written partial changes.",
            PARALLEL_PATHS, json!(touched)));
    }
    for (idx, result, _) in ordered {
        match result {
            Ok(body) => formatted.push(format!("### Task {}\n{body}", idx + 1)),
            Err(error) => formatted.push(format!(
                "### Task {}\n### Conclusion\nFailed: {}\n\n### Evidence\n- (none)",
                idx + 1,
                error
            )),
        }
    }
    let report = formatted.join("\n\n");
    if all_failed {
        return Err(ToolError::new(report));
    }
    Ok(report)
}

async fn execute_child(
    provider: Arc<dyn AIProvider>,
    fallback: Option<Arc<dyn AIProvider>>,
    registry: Arc<ToolRegistry>,
    child: ToolContext,
    full_prompt: String,
    description: &str,
    read_only: bool,
    parent_subagent_id: Option<String>,
    name: Option<&str>,
    instructions: Option<&'static str>,
) -> Result<String, ToolError> {
    let dsh_parent = child
        .provider
        .as_ref()
        .is_some_and(|provider| provider.uses_dsh_tools());
    // Request-level recovery retains completed tools; restarting a writable dsh
    // child would lose that boundary and could apply the same mutation twice.
    let can_restart_child = read_only
        || (registry.write_scope.is_none() && !(dsh_parent || provider.uses_dsh_tools()));
    let subagent_id = child
        .subagent_id
        .clone()
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let event_bus = Arc::clone(&child.event_bus);
    let workspace = child.workspace_root.clone();
    let session_id = child.session_id.clone();
    event_bus.emit(BusEvent::SubagentStarted {
        subagent_id: subagent_id.clone(),
        parent_subagent_id,
        description: truncate_debug_text(description, 240),
        read_only,
        depth: child.subagent_depth,
        timestamp_ms: now_millis(),
    });

    let mut result = AgentRunner::run_subagent(
        Arc::clone(&provider),
        Arc::clone(&registry),
        child.clone(),
        full_prompt.clone(),
        read_only,
        name,
        instructions,
    )
    .await;
    // The per-request HTTP retry already absorbs isolated 429/500s, but a
    // shared gateway under concurrent parallel-subagent load can still fail
    // every attempt within that short window. Give the whole child one more
    // independent run after backing off, before accepting the failure.
    if can_restart_child
        && !child.is_cancelled()
        && result
            .as_ref()
            .err()
            .is_some_and(is_transient_provider_error)
    {
        tokio::time::sleep(std::time::Duration::from_millis(1_500)).await;
        result = if child.is_cancelled() {
            Err(ToolError::cancelled())
        } else {
            AgentRunner::run_subagent(
                Arc::clone(&provider),
                Arc::clone(&registry),
                child.clone(),
                full_prompt.clone(),
                read_only,
                name,
                instructions,
            )
            .await
        };
    }
    if can_restart_child && !child.is_cancelled() && result.as_ref().err().is_some_and(is_unservable_model_error) {
        if let Some(fallback) = fallback {
            result =
                AgentRunner::run_subagent(fallback, registry, child, full_prompt, read_only, name, instructions).await;
        }
    }

    let (success, summary) = match &result {
        Ok(answer) => (true, truncate_debug_text(answer, 1_200)),
        Err(error) => (false, truncate_debug_text(&error.to_string(), 1_200)),
    };
    event_bus.emit(BusEvent::SubagentFinished {
        subagent_id: subagent_id.clone(),
        success,
        summary,
        timestamp_ms: now_millis(),
    });

    match result {
        Ok(answer) if dsh_parent => Ok(answer),
        Ok(answer) => Ok(format_subagent_return(&workspace, &session_id, &subagent_id, &answer)),
        Err(error) => Err(ToolError::new(format!(
            "subagent failed: {error}\n\n### Conclusion\nFailed.\n\n### Evidence\n- See error above."
        ))),
    }
}

/// True for gateway/backend errors worth one whole-child retry: rate limits
/// and transient server failures, as opposed to a bad model id or a genuine
/// application error the model itself raised.
fn is_transient_provider_error(error: &ToolError) -> bool {
    let text = error.to_string().to_ascii_lowercase();
    text.contains("internal server error")
        || text.contains("500 internal")
        || text.contains("502 bad gateway")
        || text.contains("503 service unavailable")
        || text.contains("504 gateway")
        || text.contains("429 too many requests")
        || text.contains("network error")
}

fn is_unservable_model_error(error: &ToolError) -> bool {
    let text = error.to_string().to_ascii_lowercase();
    text.contains("unsupported model")
        || text.contains("model not found")
        || text.contains("invalid model")
        || text.contains("does not exist")
        || text.contains("not supported for format")
        || text.contains("modelerror")
        || (text.contains("401") && text.contains("model"))
        || (text.contains("400") && text.contains("model"))
}

fn format_subagent_return(
    workspace: &std::path::Path,
    session_id: &str,
    subagent_id: &str,
    answer: &str,
) -> String {
    let body = normalize_subagent_markdown(answer);

    if body.chars().count() <= SUBAGENT_RETURN_MAX_CHARS {
        return body;
    }

    let dir = workspace.join(".anya").join("subagent");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join(format!("{session_id}-{subagent_id}.md"));
    let _ = std::fs::write(&path, &body);
    let preview: String = body.chars().take(SUBAGENT_RETURN_MAX_CHARS).collect();
    format!(
        "{preview}…\n\n[subagent full result spilled to {}]",
        path.display()
    )
}

fn build_subagent_prompt(
    ctx: &ToolContext,
    prompt: &str,
    in_scope_paths: Option<&[String]>,
) -> String {
    if ctx
        .provider
        .as_ref()
        .is_some_and(|provider| provider.uses_dsh_tools())
    {
        return prompt.to_string();
    }
    let mut parts = vec![SUBAGENT_PROMPT.to_string(), String::new()];
    parts.push(build_parent_handoff(ctx, in_scope_paths));
    parts.push(format!("## Assignment\n{prompt}"));
    parts.join("\n")
}

fn task_status_is_open(status: &str) -> bool {
    matches!(
        status.trim().to_ascii_lowercase().as_str(),
        "pending" | "in_progress" | "active" | "running" | ""
    )
}

fn build_parent_handoff(ctx: &ToolContext, in_scope_paths: Option<&[String]>) -> String {
    let mut lines = vec!["## Parent handoff".to_string()];
    if let Ok(guard) = ctx.tasks.lock() {
        let open: Vec<_> = guard
            .iter()
            .filter(|task| task_status_is_open(&task.status))
            .collect();
        if !open.is_empty() {
            lines.push("Open tasks:".to_string());
            for task in open.into_iter().take(12) {
                lines.push(format!("- [{}] {}", task.status, task.content.trim()));
            }
        }
    }
    if let Some(paths) = in_scope_paths {
        if !paths.is_empty() {
            lines.push("In-scope paths:".to_string());
            for path in paths.iter().take(24) {
                lines.push(format!("- {path}"));
            }
        }
    }
    if lines.len() == 1 {
        lines.push("- (no extra parent context)".to_string());
    }
    lines.join("\n")
}

fn normalize_subagent_markdown(answer: &str) -> String {
    let trimmed = answer.trim();
    let mut body = if trimmed.is_empty() {
        "### Conclusion\n(empty — no result produced)\n\n### Evidence\n- (none)".to_string()
    } else if trimmed.contains("### Conclusion") {
        trimmed.to_string()
    } else {
        format!("### Conclusion\n{trimmed}\n\n### Evidence\n- (see conclusion)")
    };
    for (heading, fallback) in [
        ("### Touched paths", "- (none)"),
        ("### Unfinished", "- (none)"),
        ("### Recommended parent next", "Continue from Conclusion."),
    ] {
        if !body.contains(heading) {
            body.push_str(&format!("\n\n{heading}\n{fallback}"));
        }
    }
    body
}

const PARALLEL_PATHS: &str = "[Parallel files written] ";

/// Batch metadata comes from successful file commits, including partially failed batches.
pub(crate) fn parallel_paths(body: &str) -> Option<Vec<String>> {
    let line = body.lines().next()?;
    let line = line.strip_prefix("tool error: ").unwrap_or(line);
    serde_json::from_str(line.strip_prefix(PARALLEL_PATHS)?).ok()
}

/// Paths listed under `### Touched paths` in a sub-agent return body.
pub fn extract_touched_paths_from_subagent_result(body: &str) -> Vec<String> {
    if let Some(paths) = parallel_paths(body) {
        return paths;
    }
    let mut paths = Vec::new();
    let mut in_section = false;
    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("### Touched paths") {
            in_section = true;
            continue;
        }
        if trimmed.starts_with("### ") {
            in_section = false;
            continue;
        }
        if !in_section {
            continue;
        }
        let item = trimmed
            .trim_start_matches('-')
            .trim()
            .trim_matches('`')
            .trim();
        if item.is_empty() || item.eq_ignore_ascii_case("(none)") {
            continue;
        }
        paths.push(item.to_string());
    }
    paths
}

fn truncate_debug_text(value: &str, max_chars: usize) -> String {
    let mut chars = value.chars();
    let truncated: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{truncated}…")
    } else {
        truncated
    }
}

fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// Run after authorization. Used by [`ToolManager::dispatch_async`].
pub async fn execute_async_tool(
    name: &str,
    ctx: &ToolContext,
    args: Value,
) -> Result<String, ToolError> {
    match name {
        "subagent" | "run_subagent" => {
            if name == "subagent" {
                let batch = validate_delegation(&args)?;
                if batch {
                    return run_parallel_subagents(ctx, args["tasks"].as_array().unwrap().clone()).await;
                }
            }
            let role = roles::resolve(&args)?;
            let prompt = args["prompt"].as_str().unwrap_or("");
            let read_only = role.read_only || args["read_only"].as_bool().unwrap_or(name == "subagent");
            let model = model_token(&args);
            let in_scope = args
                .get("in_scope_paths")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect::<Vec<_>>()
                });
            run_subagent_with_scope(
                ctx,
                prompt,
                read_only,
                model.as_deref(),
                in_scope.as_deref(),
                agent_name(&args),
                role.instructions,
            )
            .await
        }
        "run_parallel_subagents" => {
            let tasks = args["tasks"].as_array().cloned().unwrap_or_default();
            run_parallel_subagents(ctx, tasks).await
        }
        "run_skill" => {
            let skill = args["name"].as_str().unwrap_or("");
            crate::core::tools::skills::require_skill_enabled(skill)?;
            let task = args["task"].as_str().unwrap_or("");
            let prompt = format!(
                "{}\n\n## Task\n{task}",
                crate::core::tools::skills::skill_prompt(skill, ctx)?
            );
            let read_only = args["read_only"].as_bool().unwrap_or(false);
            let model = model_token(&args);
            run_subagent(ctx, &prompt, read_only, model.as_deref()).await
        }
        "explore_codebase" => {
            run_builtin_skill(ctx, "explore", args["task"].as_str().unwrap_or(""), true).await
        }
        "research_topic" => {
            run_builtin_skill(ctx, "research", args["task"].as_str().unwrap_or(""), true).await
        }
        "review_code" => {
            run_builtin_skill(ctx, "review", args["task"].as_str().unwrap_or(""), true).await
        }
        "review_security" => {
            run_builtin_skill(
                ctx,
                "security_review",
                args["task"].as_str().unwrap_or(""),
                true,
            )
            .await
        }
        "generate_word" => {
            run_builtin_skill(
                ctx,
                "generate_word",
                args["task"].as_str().unwrap_or(""),
                false,
            )
            .await
        }
        "docx" => {
            crate::core::tools::skills::require_skill_enabled("docx")?;
            let task = args["task"].as_str().unwrap_or("");
            let prompt = format!(
                "{}\n\n## Task\n{task}",
                crate::core::tools::skills::skill_prompt("documents", ctx)?
            );
            run_subagent(ctx, &prompt, false, None).await
        }
        "pandoc" => {
            run_builtin_skill(ctx, "pandoc", args["task"].as_str().unwrap_or(""), false).await
        }
        other => Err(ToolError::new(format!(
            "tool `{other}` is not an async-runtime tool"
        ))),
    }
}

async fn run_builtin_skill(
    ctx: &ToolContext,
    skill: &str,
    task: &str,
    read_only: bool,
) -> Result<String, ToolError> {
    crate::core::tools::skills::require_skill_enabled(skill)?;
    let body = crate::core::tools::skills::skill_prompt(skill, ctx)?;
    let prompt = format!("{body}\n\n## Task\n{task}");
    run_subagent(ctx, &prompt, read_only, None).await
}

pub(crate) fn block_on_tool_future<F>(future: F) -> F::Output
where
    F: std::future::Future,
{
    match tokio::runtime::Handle::try_current() {
        Ok(handle) => tokio::task::block_in_place(|| handle.block_on(future)),
        Err(_) => tauri::async_runtime::block_on(future),
    }
}

pub(crate) fn delegation_contract() -> &'static Value {
    &super::dsh::contracts().iter()
        .find(|s| s["function"]["name"] == "subagent")
        .expect("bundled DSH subagent contract")["function"]
}

pub(crate) fn delegation_schema(native: bool, parallel: bool) -> Value {
    let mut schema = delegation_contract()["parameters"].clone();
    let props = &mut schema["properties"];
    props["name"] = agent_name_schema();
    props["model"] = model_schema();
    props["read_only"] = json!({"type":"boolean","default":true,
        "description":"Read-only children run in the background without shell access. Set false for a single authorized implementation requiring write or shell access. Calls with writers wait for completion."});
    if native {
        props["subagent_type"] = roles::schema();
        props["in_scope_paths"] = json!({"type":"array","items":{"type":"string"},
            "description":"Optional paths the child should stay within."});
    }
    if parallel {
        props["tasks"] = scope::tasks_schema(native);
        schema["required"] = json!(["description"]);
    }
    schema
}

fn model_schema() -> Value {
    json!({"type":"string","description":"Exact model ID selected by the coordinator when multi-model collaboration is enabled."})
}

pub(crate) fn validate_delegation(args: &Value) -> Result<bool, ToolError> {
    super::dsh::string(args, "description")?;
    if args.get("mode").is_some() || args.get("writable_paths").is_some() {
        return Err(ToolError::new("Put mode and writable_paths inside each tasks[] entry"));
    }
    if let Some(tasks) = args.get("tasks") {
        if args.get("prompt").is_some() || !tasks.as_array().is_some_and(|items| {
            (1..=MAX_PARALLEL_SUBAGENTS).contains(&items.len())
                && items.iter().all(|item| super::dsh::string(item, "prompt").is_ok())
        }) {
            return Err(ToolError::new(format!("Provide either prompt or 1-{MAX_PARALLEL_SUBAGENTS} independent task prompts")));
        }
        return Ok(true);
    }
    super::dsh::string(args, "prompt")?;
    Ok(false)
}

struct RunSubagentTool;

impl Tool for RunSubagentTool {
    fn name(&self) -> &str {
        "subagent"
    }
    fn description(&self) -> &str {
        delegation_contract()["description"].as_str().unwrap()
    }
    fn parameters_schema(&self) -> Value {
        delegation_schema(true, true)
    }
    fn execute(&self, ctx: &ToolContext, args: Value) -> Result<String, ToolError> {
        block_on_tool_future(execute_async_tool(self.name(), ctx, args))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::ai::provider::ProviderError;
    use crate::core::chat::conversation_manager::ConversationManager;
    use crate::core::event::EventBus;
    use crate::core::runtime::{ChatRequest, StreamEvent};
    use crate::core::tools::context::{AskStore, PathPermissionStore, TaskItem};
    use crate::core::tools::error::ToolError;
    use async_trait::async_trait;
    use std::sync::atomic::AtomicBool;
    use std::sync::Mutex;
    use tokio::sync::mpsc;

    struct StubProvider;

    #[async_trait]
    impl AIProvider for StubProvider {
        fn id(&self) -> &'static str {
            "stub"
        }

        async fn stream(
            &self,
            _request: ChatRequest,
            tx: mpsc::Sender<StreamEvent>,
        ) -> Result<(), ProviderError> {
            tx.send(StreamEvent::TurnComplete {
                content: "Finished test assignment".into(),
                reasoning: None,
                tool_calls: vec![],
                finish_reason: Some("stop".into()),
            })
            .await
            .unwrap();
            Ok(())
        }
    }

    struct NullBus;
    impl EventBus for NullBus {
        fn emit(&self, _event: crate::core::event::BusEvent) {}
    }

    fn test_ctx(provider: Option<Arc<dyn AIProvider>>) -> (ToolContext, std::path::PathBuf) {
        let db_path =
            std::env::temp_dir().join(format!("peek-subagent-resolve-{}.db", uuid::Uuid::new_v4()));
        let ctx = ToolContext {
            workspace_root: std::env::temp_dir(),
            request_context: Default::default(),
            session_id: "s1".into(),
            assistant_message_id: "a1".into(),
            conversation: Arc::new(ConversationManager::new(db_path.clone())),
            event_bus: Arc::new(NullBus),
            tasks: Arc::new(Mutex::new(Vec::<TaskItem>::new())),
            ask_store: Arc::new(AskStore::new()),
            path_permission_store: Arc::new(PathPermissionStore::new()),
            registry: Some(Arc::new(ToolRegistry::new())),
            provider,
            subagent_depth: 0,
            max_subagent_depth: 1,
            subagent_id: None,
            parent_activity_id: None,
            app_handle: None,
            cancelled: Arc::new(AtomicBool::new(false)),
        };
        (ctx, db_path)
    }

    #[tokio::test]
    async fn specialists_receive_their_own_instructions_and_only_read_tools() {
        struct InspectChild;
        #[async_trait]
        impl AIProvider for InspectChild {
            fn id(&self) -> &'static str {
                "inspect-child"
            }

            async fn stream(
                &self,
                request: ChatRequest,
                tx: mpsc::Sender<StreamEvent>,
            ) -> Result<(), ProviderError> {
                let identity = request.messages.iter()
                    .find(|m| m.id.starts_with("identity-"))
                    .expect("child identity");
                assert_eq!(identity.role, crate::core::runtime::Role::System);
                let system = &identity.content;
                let analyzing = request.messages.iter().any(|m| m.content.contains("measurements-42"));
                assert_eq!(system.contains("Check units, totals"), analyzing);
                assert_eq!(system.contains("Inspect the work independently"), !analyzing);
                assert!(request.tools.iter().any(|t| t["function"]["name"] == "read_file"));
                for tool in request.tools.iter() {
                    let name = tool["function"]["name"].as_str().unwrap();
                    assert!(!matches!(name, "write_file" | "run_shell" | "run_subagent"));
                }
                StubProvider.stream(request, tx).await
            }
        }
        let (mut ctx, db_path) = test_ctx(Some(Arc::new(InspectChild)));
        ctx.registry = Some(Arc::new(crate::core::tools::default_registry(
            ctx.conversation.clone(),
            ctx.event_bus.clone(),
        )));
        let single = json!({"prompt":"measurements-42","subagent_type":"Analyze","read_only":false});
        let batch = json!({"tasks":[{"prompt":"check results","subagent_type":"Review"}]});
        for (tool, args) in [("run_subagent", single), ("run_parallel_subagents", batch)] {
            let result = execute_async_tool(tool, &ctx, args).await.unwrap();
            assert!(result.contains("Finished test assignment"));
        }
        drop(ctx);
        let _ = std::fs::remove_file(db_path);
    }

    #[test]
    fn ordinary_role_catalog_is_shared_and_rejects_invalid_assignments() {
        let single = RunSubagentTool.parameters_schema();
        let batch = RunSubagentTool.parameters_schema();
        let catalog = &single["properties"]["subagent_type"];
        assert_eq!(catalog, &batch["properties"]["tasks"]["items"]["properties"]["subagent_type"]);
        for id in ["Explore", "Plan", "Research", "Analyze", "Review", "general-purpose"] {
            assert!(catalog["enum"].as_array().unwrap().iter().any(|v| v == id));
            let role = roles::resolve(&json!({"subagent_type":id})).unwrap();
            assert_eq!(role.read_only, id != "general-purpose");
            assert!(role.instructions.is_some());
        }
        assert!(roles::resolve(&json!({"subagent_type":"invented"})).is_err());
        assert!(roles::resolve(&json!({"subagent_type":"Plan","mode":"scoped_write"})).is_err());
        assert!(roles::resolve(&json!({})).unwrap().instructions.is_none());
    }

    #[tokio::test]
    async fn ordinary_parallel_batch_accepts_ten_and_rejects_eleven() {
        let (ctx, db_path) = test_ctx(Some(Arc::new(StubProvider)));
        let schema = RunSubagentTool.parameters_schema();
        assert_eq!(schema["properties"]["tasks"]["maxItems"], 10);
        assert!(RunSubagentTool.description().contains("independently managed subagent"));
        let task = json!({"prompt": "Inspect one independent module"});
        let error = run_parallel_subagents(&ctx, vec![task.clone(); 11])
            .await
            .unwrap_err();
        assert!(error.to_string().contains("limit is 10; got 11"));
        let result = run_parallel_subagents(&ctx, vec![task; 10]).await.unwrap();
        assert_eq!(result.matches("Finished test assignment").count(), 10);
        assert!(result.contains("### Task 10"));
        drop(ctx);
        let _ = std::fs::remove_file(db_path);
    }

    #[test]
    fn requested_model_without_app_falls_back_to_parent_provider() {
        let parent: Arc<dyn AIProvider> = Arc::new(StubProvider);
        let (ctx, db_path) = test_ctx(Some(Arc::clone(&parent)));
        let resolved = resolve_subagent_provider(&ctx, Some("some-other-model"))
            .expect("should fall back to parent provider");
        assert_eq!(resolved.id(), "stub");
        drop(ctx);
        let _ = std::fs::remove_file(db_path);
    }

    #[test]
    fn missing_provider_still_errors() {
        let (ctx, db_path) = test_ctx(None);
        let err = match resolve_subagent_provider(&ctx, Some("m")) {
            Ok(_) => panic!("expected provider unavailable"),
            Err(error) => error,
        };
        assert!(err.to_string().contains("provider unavailable"));
        drop(ctx);
        let _ = std::fs::remove_file(db_path);
    }

    #[test]
    fn transient_gateway_errors_are_detected_for_whole_child_retry() {
        assert!(super::is_transient_provider_error(&ToolError::new(
            r#"subagent failed: DeepSeek API 500 Internal Server Error: {"type":"error","error":{"type":"error","message":"Internal server error"}}"#,
        )));
        assert!(super::is_transient_provider_error(&ToolError::new(
            r#"subagent failed: gpt-4o API 500 Internal Server Error: {"type":"error"}"#,
        )));
        assert!(super::is_transient_provider_error(&ToolError::new(
            "DeepSeek API 429 Too Many Requests: rate limited"
        )));
        assert!(super::is_transient_provider_error(&ToolError::new(
            "claude-3-5-sonnet API 429 Too Many Requests: rate limited"
        )));
        assert!(!super::is_transient_provider_error(&ToolError::new(
            r#"DeepSeek API 400 Bad Request: {"error":{"message":"Unsupported model mimo-v2-omni"}}"#
        )));
        assert!(!super::is_transient_provider_error(&ToolError::new(
            r#"mimo-v2-omni API 400 Bad Request: {"error":{"message":"Unsupported model mimo-v2-omni"}}"#
        )));
    }

    #[test]
    fn unsupported_model_errors_are_detected_for_parent_fallback() {
        let error = ToolError::new(
            r#"subagent failed: DeepSeek API 400 Bad Request: {"error":{"message":"Unsupported model mimo-v2-omni"}}"#,
        );
        assert!(super::is_unservable_model_error(&error));
        let error_with_model = ToolError::new(
            r#"subagent failed: mimo-v2-omni API 400 Bad Request: {"error":{"message":"Unsupported model mimo-v2-omni"}}"#,
        );
        assert!(super::is_unservable_model_error(&error_with_model));
        assert!(!super::is_unservable_model_error(&ToolError::new(
            "DeepSeek API 500 Internal Server Error: Internal server error"
        )));
        assert!(!super::is_unservable_model_error(&ToolError::new(
            "gpt-4o API 500 Internal Server Error: Internal server error"
        )));
        assert!(super::is_unservable_model_error(&ToolError::new(
            r#"DeepSeek API 401 Unauthorized: {"type":"error","error":{"type":"ModelError","message":"Model minimax-m3 is not supported for format openai"}}"#
        )));
        assert!(super::is_unservable_model_error(&ToolError::new(
            r#"minimax-m3 API 401 Unauthorized: {"type":"error","error":{"type":"ModelError","message":"Model minimax-m3 is not supported for format openai"}}"#
        )));
    }

    #[test]
    fn normalize_subagent_markdown_adds_structured_sections() {
        let body = normalize_subagent_markdown("looked fine");
        assert!(body.contains("### Conclusion"));
        assert!(body.contains("### Touched paths"));
        assert!(body.contains("### Unfinished"));
        assert!(body.contains("### Recommended parent next"));
    }

    #[test]
    fn extracts_touched_paths_from_subagent_result() {
        let body = "### Conclusion\nok\n\n### Touched paths\n- notes/x.txt\n- `src/a.rs`\n\n### Unfinished\n- (none)";
        let paths = extract_touched_paths_from_subagent_result(body);
        assert_eq!(
            paths,
            vec!["notes/x.txt".to_string(), "src/a.rs".to_string()]
        );
    }
}
