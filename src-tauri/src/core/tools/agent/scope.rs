//! A parallel writer receives only native file tools and a fixed workspace scope.
//! This is carried by its registry, including when a provider adapts it to DSH.
use super::{agent_name_schema, ToolContext, ToolError, MAX_PARALLEL_SUBAGENTS};
use crate::core::tools::{path::normalize_path, tool_approval::shared_tool_approval_store};
use crate::models::settings::ToolApprovalMode;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};

pub(crate) fn tasks_schema(with_model: bool) -> Value {
    let mut props = json!({
        "name":agent_name_schema(),
        "prompt":{"type":"string","minLength":1},
        "mode":{"type":"string","enum":["read_only","scoped_write"],"default":"read_only",
            "description":"Use scoped_write for independent implementation. Only native file edits are allowed. Parent runs checks."},
        "writable_paths":{"type":"array","minItems":1,"items":{"type":"string","minLength":1},
            "description":"Required only for scoped_write. Disjoint workspace-relative files or directories, no globs, links or workspace root. Both ends of a patch move must be in scope."}
    });
    if with_model {
        props["model"] = json!({"type":"string","description":"Exact model ID selected by the coordinator when multi-model collaboration is enabled."});
    }
    json!({"type":"array","minItems":1,"maxItems":MAX_PARALLEL_SUBAGENTS,
        "description":"Independent tasks executed concurrently. Use separate paths for each writer. Read-only tasks may run alongside writers.",
        "items":{"type":"object","required":["prompt"],"additionalProperties":false,"properties":props}})
}

pub(crate) struct WriteScope {
    root: PathBuf,
    paths: Vec<PathBuf>,
    touched: Mutex<BTreeSet<String>>,
}

fn invalid(message: impl Into<String>) -> ToolError {
    ToolError::new(format!("Invalid argument: {}", message.into()))
}

fn denied() -> ToolError {
    ToolError::policy_denied("Parallel write denied. Use only assigned writable_paths inside the workspace, without links or traversal.")
}

fn key(path: &Path) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(path.to_string_lossy().to_lowercase())
    } else {
        path.to_owned()
    }
}

fn overlaps(a: &Path, b: &Path) -> bool {
    let (a, b) = (key(a), key(b));
    a.starts_with(&b) || b.starts_with(&a)
}

fn safe_relative(path: &Path) -> bool {
    if path.as_os_str().is_empty() || path.is_absolute() {
        return false;
    }
    path.components().all(|c| match c {
        Component::Normal(part) => {
            let s = part.to_string_lossy();
            !s.eq_ignore_ascii_case(".git")
                && !s.eq_ignore_ascii_case(".anya")
                && !s.ends_with([' ', '.'])
                && !s.contains([':', '*', '?', '\n', '\r', '\0'])
                && (!cfg!(windows) || !s.contains('~'))
        }
        Component::CurDir => true,
        _ => false,
    })
}

// Check every existing component, including dangling links and Windows junctions.
// Checking the canonical target alone would allow two aliases to claim one file.
fn check_components(root: &Path, rel: &Path) -> Result<(), ToolError> {
    let mut path = root.to_owned();
    for component in rel.components() {
        path.push(component);
        match std::fs::symlink_metadata(&path) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    return Err(denied());
                }
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    if meta.file_attributes() & 0x400 != 0 {
                        return Err(denied());
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

/// Scheduling hint only. Resolve and authorize again during execution.
pub(crate) fn independent_target(
    root: &Path,
    raw: &str,
    prior: &[PathBuf],
) -> Option<PathBuf> {
    let rel = Path::new(raw.trim());
    if !safe_relative(rel) {
        return None;
    }
    let rel = normalize_path(rel);
    if rel.as_os_str().is_empty() || prior.iter().any(|other| overlaps(other, &rel)) {
        return None;
    }
    check_components(root, &rel).ok()?;
    Some(rel)
}

impl WriteScope {
    pub(crate) fn plan(
        ctx: &ToolContext,
        tasks: &[Value],
    ) -> Result<Vec<Option<Arc<Self>>>, ToolError> {
        if tasks.is_empty() {
            return Err(invalid("tasks must not be empty"));
        }
        let mut claimed = Vec::<(usize, PathBuf)>::new();
        let mut plan = Vec::with_capacity(tasks.len());
        for (idx, task) in tasks.iter().enumerate() {
            if task["prompt"].as_str().is_none_or(|s| s.trim().is_empty()) {
                return Err(invalid(format!("Task {} needs a prompt", idx + 1)));
            }
            match task.get("mode").map(Value::as_str) {
                None | Some(Some("read_only"))
                    if task.get("writable_paths").is_none()
                        && task.get("read_only").is_none_or(|v| v == true) =>
                {
                    plan.push(None);
                    continue;
                }
                Some(Some("scoped_write")) if task.get("read_only").is_none() => {}
                _ => return Err(invalid(
                    "Use mode=scoped_write with writable_paths, or omit both for read-only work.",
                )),
            }
            if shared_tool_approval_store().mode_for_session(ctx.root_session_id())
                == ToolApprovalMode::Ask
            {
                return Err(ToolError::policy_denied(
                    "Read-only sessions cannot delegate writes",
                ));
            }
            let paths = task["writable_paths"]
                .as_array()
                .filter(|v| !v.is_empty())
                .ok_or_else(|| invalid("scoped_write requires nonempty writable_paths"))?;
            let mut allowed = Vec::new();
            for value in paths {
                let raw = value
                    .as_str()
                    .ok_or_else(|| invalid("Each writable path must be a string"))?
                    .trim();
                let rel = Path::new(raw);
                if !safe_relative(rel) {
                    return Err(invalid(format!(
                        "Invalid writable path in task {}: {raw}",
                        idx + 1
                    )));
                }
                let rel = normalize_path(rel);
                if rel.as_os_str().is_empty() {
                    return Err(invalid("Cannot assign the entire workspace"));
                }
                check_components(&ctx.workspace_root, &rel)?;
                if let Some((other, path)) = claimed
                    .iter()
                    .find(|(other, path)| *other != idx && overlaps(path, &rel))
                {
                    return Err(invalid(format!(
                        "Overlapping writable_paths for tasks {} ({}) and {} ({}). Split the paths or run sequentially.",
                        other + 1, path.display(), idx + 1, rel.display()
                    )));
                }
                claimed.push((idx, rel.clone()));
                allowed.push(rel);
            }
            plan.push(Some(Arc::new(Self {
                root: normalize_path(&ctx.workspace_root),
                paths: allowed,
                touched: Mutex::default(),
            })));
        }
        Ok(plan)
    }

    pub(crate) fn check(&self, path: &Path) -> Result<(), ToolError> {
        let rel = path.strip_prefix(&self.root).map_err(|_| denied())?;
        if !safe_relative(rel) || !self.paths.iter().any(|base| rel.starts_with(base)) {
            return Err(denied());
        }
        check_components(&self.root, rel)
    }

    pub(crate) fn record(&self, path: &Path) {
        if let Ok(rel) = path.strip_prefix(&self.root) {
            self.touched
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(rel.to_string_lossy().replace('\\', "/"));
        }
    }

    pub(crate) fn touched(&self) -> Vec<String> {
        self.touched
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .cloned()
            .collect()
    }

    pub(super) fn instruction(&self) -> String {
        format!("You may edit only these workspace-relative files or directories: {}. Use native file tools. No shell, plugins or worktree changes. Hand off checks to the parent. Report changed paths and unfinished work.",json!(self.paths))
    }
}

pub(crate) fn current(ctx: &ToolContext) -> Option<&WriteScope> {
    ctx.registry.as_ref()?.write_scope.as_deref()
}
