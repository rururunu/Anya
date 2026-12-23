use super::{files, string, ToolContext, ToolError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

#[derive(Serialize, Deserialize)]
struct Binding {
    source: PathBuf,
    target: PathBuf,
    #[serde(default)]
    parents: Vec<PathBuf>,
}

fn state_path(ctx: &ToolContext) -> Result<PathBuf, ToolError> {
    let data =
        dirs::data_local_dir().ok_or_else(|| ToolError::new("User data directory unavailable"))?;
    Ok(data
        .join(if cfg!(debug_assertions) {
            "Anya Debug"
        } else {
            "Anya"
        })
        .join("worktree-sessions")
        .join(format!(
            "{:x}.json",
            Sha256::digest(ctx.session_id.as_bytes())
        )))
}

fn binding(ctx: &ToolContext) -> Result<Option<Binding>, ToolError> {
    let bytes = match fs::read(state_path(ctx)?) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    Ok(Some(serde_json::from_slice(&bytes)?))
}

pub(crate) fn context(ctx: &ToolContext) -> Result<ToolContext, ToolError> {
    let mut effective = ctx.clone();
    if let Some(binding) = binding(ctx)? {
        if ctx.workspace_root == binding.source {
            effective.workspace_root = binding.target;
            let root = &effective.workspace_root;
            effective.request_context.set_workspace(
                root.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                root,
            );
            effective.request_context.git_status = None;
        }
    }
    Ok(effective)
}

fn git(root: &Path, args: &[&str]) -> Result<String, ToolError> {
    let mut cmd = Command::new("git");
    crate::runtime::terminal::prepare_command(&mut cmd);
    let result = cmd
        .current_dir(root)
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(args)
        .output()?;
    if !result.status.success() {
        return Err(ToolError::new(
            String::from_utf8_lossy(&result.stderr).trim().to_string(),
        ));
    }
    String::from_utf8(result.stdout).map_err(|_| ToolError::new("Non-UTF-8 Git worktree path"))
}

pub(super) fn execute(ctx: &ToolContext, name: &str, args: &Value) -> Result<String, ToolError> {
    static SWITCH: Mutex<()> = Mutex::new(());
    let _guard = SWITCH
        .lock()
        .map_err(|_| ToolError::new("Worktree lock unavailable"))?;
    let current = binding(ctx)?;
    if name == "exit_worktree" {
        let mut state = current
            .filter(|b| b.target == ctx.workspace_root || b.source == ctx.workspace_root)
            .ok_or_else(|| ToolError::new("This session has no active worktree here"))?;
        let left = state.target.clone();
        let destination = if let Some(parent) = state.parents.pop() {
            state.target = parent.clone();
            crate::core::tools::file_io::atomic_write(
                &state_path(ctx)?,
                serde_json::to_vec(&state)?,
            )?;
            parent
        } else {
            fs::remove_file(state_path(ctx)?)?;
            state.source
        };
        return Ok(format!(
            "Left {}. Working directory: {}",
            left.display(),
            destination.display()
        ));
    }
    let source = &ctx.workspace_root;
    let name = match args.get("name") {
        Some(_) => string(args, "name")?.to_owned(),
        None => format!("task-{}", uuid::Uuid::new_v4().simple()),
    };
    if name.len() > 80
        || name.split('-').any(|part| {
            part.is_empty()
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
    {
        return Err(ToolError::new(
            "Use lowercase words or digits joined by hyphens for the worktree name",
        ));
    }
    let top = git(source, &["rev-parse", "--show-toplevel"])?;
    files::path(ctx, top.trim(), true, "enter_worktree")?;
    let common = git(
        source,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )?;
    let managed = crate::core::tools::artifacts::worktree(Path::new(common.trim()), &name)?;
    let list = git(source, &["worktree", "list", "--porcelain", "-z"])?;
    let branch = format!("branch refs/heads/{name}");
    let mut matches = list.split("\0\0").filter_map(|record| {
        let mut fields = record.split('\0');
        let path = PathBuf::from(fields.next()?.strip_prefix("worktree ")?);
        (path.file_name().is_some_and(|n| n == name.as_str()) || fields.any(|f| f == branch))
            .then_some(path)
    });
    let existing = matches.next();
    if matches.next().is_some() {
        return Err(ToolError::new("Ambiguous Git worktree name"));
    }
    let target = if let Some(path) = existing {
        if args.get("from").is_some() {
            return Err(ToolError::new("from only applies when creating a worktree"));
        }
        if fs::canonicalize(&path)? == fs::canonicalize(source)? {
            return Err(ToolError::new(
                "This branch is already the session checkout",
            ));
        }
        if managed.is_dir() && fs::canonicalize(&path)? == fs::canonicalize(&managed)? {
            managed
        } else {
            files::path(
                ctx,
                path.to_str()
                    .ok_or_else(|| ToolError::new("Invalid Git path"))?,
                true,
                "enter_worktree",
            )?
        }
    } else {
        let revision = args["from"].as_str().unwrap_or("HEAD");
        let commit = git(
            source,
            &[
                "rev-parse",
                "--verify",
                "--end-of-options",
                &format!("{revision}^{{commit}}"),
            ],
        )?;
        let target = managed;
        if target.try_exists()? {
            return Err(ToolError::new("Worktree destination already exists"));
        }
        fs::create_dir_all(
            target
                .parent()
                .ok_or_else(|| ToolError::new("Invalid worktree directory"))?,
        )?;
        git(
            source,
            &[
                "worktree",
                "add",
                "-b",
                &name,
                "--",
                target
                    .to_str()
                    .ok_or_else(|| ToolError::new("Invalid Git path"))?,
                commit.trim(),
            ],
        )?;
        target
    };
    let path = state_path(ctx)?;
    fs::create_dir_all(path.parent().unwrap())?;
    let state = if let Some(mut active) = current.filter(|b| b.target == *source) {
        if target == active.source || active.parents.contains(&target) {
            return Err(ToolError::new(
                "Use exit_worktree to return to the parent checkout",
            ));
        }
        active.parents.push(active.target);
        active.target = target;
        active
    } else {
        Binding {
            source: source.clone(),
            target,
            parents: Vec::new(),
        }
    };
    crate::core::tools::file_io::atomic_write(&path, serde_json::to_vec(&state)?)?;
    Ok(format!("Working directory: {}", state.target.display()))
}
