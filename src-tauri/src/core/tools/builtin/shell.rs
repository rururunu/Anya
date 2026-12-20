//! Shell job builtin tools.

use std::sync::Arc;

use serde_json::{json, Value};

use crate::core::tools::context::{Tool, ToolContext};
use crate::core::tools::error::ToolError;
use crate::core::tools::shell_jobs::{run_foreground, ShellJobStore};

pub(super) struct RunShellTool {
    pub jobs: Arc<ShellJobStore>,
}

impl Tool for RunShellTool {
    fn name(&self) -> &str {
        "run_shell"
    }
    fn description(&self) -> &str {
        "Run a PowerShell command in the project workspace directory. Prefer dedicated file/search/git tools when they cover the task.\n\nUsage:\n- Always pass a short description (3-8 words) for the UI header.\n- Use foreground for short finite commands. For long builds, tests, or downloads, set run_in_background=true, retain the returned job ID, and poll read_shell_output/wait_for_shell until the actual exit code is available. Never relaunch an existing job to check progress.\n- Foreground commands end on actual process exit, user cancellation, or the configured absolute ceiling. Quiet output and model completion suggestions do not prove process completion.\n- Background mode also supports persistent processes: Get-Content -Wait, log following, watchers, dev servers, or foreground container services. Finite background commands must be awaited before claiming completion.\n- Logs: prefer bounded reads (Get-Content -Tail N, docker logs --tail N). Use follow mode only when live monitoring is requested, then background + read_shell_output.\n- Docker: start with read-only inspection (docker ps / compose ps / inspect / bounded logs). Build/start/restart/stop only when required. Never run destructive cleanup (docker system prune, compose down -v, volume/image deletion) without explicit user authorization.\n- When rtk is installed, use it to compact large output and fall back to the native command when needed.\n- Large dumps (HTML flamegraphs, JSON, logs): a finite parse/aggregate script that prints a compact summary is appropriate; never cat/Get-Content the whole file."
    }
    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "command": { "type": "string" },
                "cwd": { "type": "string", "description": "Optional working directory. Defaults to the current workspace." },
                "description": {
                    "type": "string",
                    "description": "Short human-readable label for the UI (e.g. 'Run unit tests'). Prefer 3–8 words."
                },
                "yield_time_ms": {"type":"integer","minimum":0,"maximum":120000,"description":"Optional foreground wait budget. If still running, returns a job ID. Poll that ID instead of restarting."},
                "run_in_background": {
                    "type": "boolean",
                    "description": "Use for long builds, tests, downloads, or persistent processes. Returns a job ID; use wait_for_shell/read_shell_output until a finite command exits."
                }
            },
            "required": ["command"]
        })
    }
    fn execute(&self, ctx: &ToolContext, args: Value) -> Result<String, ToolError> {
        let command = args["command"].as_str().unwrap_or("");
        crate::core::tools::sandbox::reject_source_file_shell_writes(command)?;
        let pass_all = crate::core::tools::tool_approval::shared_tool_approval_store()
            .mode_for_session(ctx.root_session_id())
            == crate::models::settings::ToolApprovalMode::AlwaysAllow;
        crate::core::tools::sandbox::reject_user_plugin_hunt(command)?;
        let cwd = match args["cwd"].as_str().filter(|cwd| !cwd.trim().is_empty()) {
            Some(raw) => crate::core::tools::path::resolve_tool_path(
                ctx,
                raw,
                crate::core::tools::path_permission::PathAccess::Read,
                self.name(),
            )?,
            None => ctx.workspace_root.clone(),
        };
        if !cwd.is_dir() {
            return Err(ToolError::new("cwd must be a directory"));
        }
        if !pass_all {
            crate::core::tools::sandbox::reject_workspace_escape_writes_from(
                command,
                &ctx.workspace_root,
                &cwd,
            )?;
        }
        let background = args["run_in_background"].as_bool().unwrap_or(false);
        let budget = args["yield_time_ms"].as_u64();
        if background || budget.is_some() {
            let id = self.jobs.spawn_background(
                command.to_string(),
                Some(&cwd),
                Arc::clone(&ctx.cancelled),
                Some(ctx.clone()),
            )?;
            if !background {
                return self
                    .jobs
                    .yield_or_finish(ctx, &id, budget.unwrap_or_default());
            }
            return Ok(id);
        }
        run_foreground(command, Some(&cwd), &ctx.cancelled, Some(ctx))
    }
}

pub(super) struct ReadShellOutputTool {
    pub jobs: Arc<ShellJobStore>,
}

impl Tool for ReadShellOutputTool {
    fn name(&self) -> &str {
        "read_shell_output"
    }
    fn description(&self) -> &str {
        "Read the latest stdout/stderr from a background shell job while it runs or after it exits. Prefer bounded tail_lines/max_chars — search or tail large logs instead of loading them whole. Stop the job with stop_shell when live monitoring is no longer needed."
    }
    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "job_id": { "type": "string" },
                "cursor":{"type":"integer","minimum":0,"description":"Start at 0 and pass next_cursor to read only new characters. Do not combine with tail_lines."},
                "tail_lines": { "type": "integer", "minimum": 1, "description": "Return only the last N lines" },
                "max_chars": { "type": "integer", "minimum": 1, "description": "Maximum characters. With cursor, read forward (default 8000, max 32000). Otherwise read the tail." }
            },
            "required": ["job_id"]
        })
    }
    fn read_only(&self) -> bool {
        true
    }
    fn execute(&self, ctx: &ToolContext, args: Value) -> Result<String, ToolError> {
        let job_id = args["job_id"].as_str().unwrap_or("");
        self.jobs.read_page(
            ctx,
            job_id,
            args["cursor"].as_u64().map(|n| n as usize),
            args["tail_lines"].as_u64().map(|value| value as usize),
            args["max_chars"].as_u64().map(|value| value as usize),
        )
    }
}

pub(super) struct WaitForShellTool {
    pub jobs: Arc<ShellJobStore>,
}

impl Tool for WaitForShellTool {
    fn name(&self) -> &str {
        "wait_for_shell"
    }
    fn description(&self) -> &str {
        "Wait for a background shell job to finish. Prefer read_shell_output for incremental log checks while it is still running."
    }
    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": { "job_id": { "type": "string" } },
            "required": ["job_id"]
        })
    }
    fn read_only(&self) -> bool {
        true
    }
    fn execute(&self, ctx: &ToolContext, args: Value) -> Result<String, ToolError> {
        self.jobs
            .wait_job(args["job_id"].as_str().unwrap_or(""), ctx)
    }
}

pub(super) struct StopShellTool {
    pub jobs: Arc<ShellJobStore>,
}

impl Tool for StopShellTool {
    fn name(&self) -> &str {
        "stop_shell"
    }
    fn description(&self) -> &str {
        "Stop a background shell job. Call when a persistent process (watcher, follow logs, dev server) is no longer needed."
    }
    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": { "job_id": { "type": "string" } },
            "required": ["job_id"]
        })
    }
    fn execute(&self, ctx: &ToolContext, args: Value) -> Result<String, ToolError> {
        self.jobs.kill(ctx, args["job_id"].as_str().unwrap_or(""))
    }
}
