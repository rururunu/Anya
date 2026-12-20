use super::*;
use crate::core::runtime::{ChatRequest, Role, StreamEvent, ToolCallPayload};
use crate::core::tools::agent::{parallel_paths, scope::WriteScope};
use crate::core::tools::tool_approval::shared_tool_approval_store;
use crate::models::settings::ToolApprovalMode;
use std::fs;

fn writer(path: &str) -> Value {
    json!({"prompt":format!("Implement {path}"),"mode":"scoped_write","writable_paths":[path]})
}

fn backing(ctx: &ToolContext) -> Arc<ToolManager> {
    Arc::new(ToolManager::new(crate::core::tools::default_registry(
        ctx.conversation.clone(),
        ctx.event_bus.clone(),
    )))
}

#[test]
fn scoped_batch_rejects_invalid_claims_before_dispatch() {
    let ctx = context();
    for tasks in [
        vec![writer("src"), writer("./src/nested/file.ts")],
        vec![writer("src/model.rs"), writer("src/model.rs")],
        vec![writer("../neighbor")],
        vec![writer(".")],
        vec![writer(".git/config")],
        vec![writer("src/*")],
        vec![writer("src/../other")],
        vec![writer(&ctx.workspace_root.to_string_lossy())],
        vec![json!({"prompt":"edit","mode":"scoped_write"})],
        vec![json!({"prompt":"edit","mode":"scoped_write","writable_paths":[]})],
        vec![json!({"prompt":"edit","writable_paths":["src"]})],
        vec![json!({"prompt":"edit","mode":"unrestricted"})],
        vec![json!({"prompt":"edit","read_only":false})],
    ] {
        assert!(WriteScope::plan(&ctx, &tasks).is_err(), "{tasks:?}");
    }
    #[cfg(windows)]
    assert!(WriteScope::plan(&ctx, &[writer("Src"), writer("src/main.rs")]).is_err());
    let scopes = WriteScope::plan(
        &ctx,
        &[
            writer("src"),
            writer("src-old"),
            json!({"prompt":"inspect"}),
        ],
    )
    .unwrap();
    assert!(scopes[2].is_none());
    shared_tool_approval_store().set_session_mode(&ctx.session_id, Some(ToolApprovalMode::Ask));
    assert!(WriteScope::plan(&ctx, &[writer("src")]).is_err());
    assert!(WriteScope::plan(&ctx, &[json!({"prompt":"inspect"})]).is_ok());
}

#[test]
fn scoped_writers_enforce_both_ends_of_patches_and_native_edits() {
    for dsh in [false, true] {
        let mut ctx = context();
        shared_tool_approval_store()
            .set_session_mode(&ctx.session_id, Some(ToolApprovalMode::AlwaysAllow));
        let root = &ctx.workspace_root;
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/a.txt"), "old\n").unwrap();
        fs::write(root.join("outside.txt"), "original\n").unwrap();
        let scope = WriteScope::plan(&ctx, &[writer("src")])
            .unwrap()
            .pop()
            .unwrap()
            .unwrap();
        let base = Arc::new(ToolManager::new(
            backing(&ctx).registry().scoped_writer(scope.clone()),
        ));
        let tools = if dsh {
            Arc::new(base.dsh_contract())
        } else {
            base
        };
        ctx.registry = Some(tools.registry());
        for name in [
            "run_shell",
            "pwsh",
            "bash",
            "move_path",
            "run_subagent",
            "subagent",
            "run_parallel_subagents",
            "enter_worktree",
            "manage_plugin",
            "run_skill",
            "session_send_message",
        ] {
            assert!(tools.registry().get(name).is_none(), "{name}");
        }
        let mut missing = ctx.clone();
        missing.registry = None;
        assert!(tools
            .dispatch(
                &missing,
                "apply_patch",
                json!({"input":"*** Begin Patch\n*** Add File: outside2.txt\n+bad\n*** End Patch"})
            )
            .is_err());
        assert!(!root.join("outside2.txt").exists());
        let edit = |path: &str| {
            let (name, args) = if dsh {
                ("write", json!({"file_path":path,"content":"new"}))
            } else {
                (
                    "write_file",
                    json!({"path":path,"content":"new","allow_overwrite":true}),
                )
            };
            tools.dispatch(&ctx, name, args)
        };
        for outside in ["outside.txt", "src/../outside.txt", "src-old/new.txt"] {
            assert!(edit(outside).is_err(), "{outside}");
        }
        let move_out = json!({"input":"*** Begin Patch\n*** Update File: src/a.txt\n*** Move to: other.txt\n@@\n-old\n+changed\n*** End Patch"});
        assert!(tools.dispatch(&ctx, "apply_patch", move_out).is_err());
        assert!(!root.join("other.txt").exists());
        assert_eq!(fs::read_to_string(root.join("src/a.txt")).unwrap(), "old\n");
        let patch = json!({"input":"*** Begin Patch\n*** Add File: src/ok.txt\n+ok\n*** Add File: other.txt\n+bad\n*** End Patch"});
        assert!(tools.dispatch(&ctx, "apply_patch", patch).is_err());
        assert!(!root.join("src/ok.txt").exists());
        assert!(scope.touched().is_empty());
        edit("src/new.txt").unwrap();
        let patch = json!({"input":"*** Begin Patch\n*** Update File: src/a.txt\n*** Move to: src/b.txt\n@@\n-old\n+changed\n*** End Patch"});
        tools.dispatch(&ctx, "apply_patch", patch).unwrap();
        assert_eq!(
            scope.touched(),
            vec!["src/a.txt", "src/b.txt", "src/new.txt"]
        );
        assert_eq!(
            fs::read_to_string(root.join("outside.txt")).unwrap(),
            "original\n"
        );
        shared_tool_approval_store().set_session_mode(&ctx.session_id, Some(ToolApprovalMode::Ask));
        assert!(edit("src/revoked.txt").is_err());
    }
}

struct FileProvider(bool);
#[async_trait::async_trait]
impl crate::core::ai::provider::AIProvider for FileProvider {
    fn id(&self) -> &'static str {
        "test-writer"
    }
    fn uses_dsh_tools(&self) -> bool {
        self.0
    }
    async fn stream(
        &self,
        request: ChatRequest,
        tx: tokio::sync::mpsc::Sender<StreamEvent>,
    ) -> Result<(), crate::core::ai::provider::ProviderError> {
        let prompt = request
            .messages
            .iter()
            .find(|m| m.role == Role::User)
            .unwrap();
        let can_write = request
            .tools
            .iter()
            .any(|s| matches!(s["function"]["name"].as_str(), Some("write" | "write_file")));
        let reader = prompt.content.contains("Inspect only");
        assert_ne!(can_write, reader);
        if prompt.content.contains("Fail after write")
            && request.messages.iter().any(|m| m.role == Role::Tool)
        {
            return Err(crate::core::ai::provider::ProviderError::message(
                "simulated failure after write",
            ));
        }
        let mut calls = vec![];
        if !reader && !request.messages.iter().any(|m| m.role == Role::Tool) {
            let path = if prompt.content.contains("left.txt") {
                "left.txt"
            } else {
                "right.txt"
            };
            let (name, args) = if self.0 {
                ("write", json!({"file_path":path,"content":path}))
            } else {
                ("write_file", json!({"path":path,"content":path}))
            };
            calls.push(ToolCallPayload {
                id: format!("call-{path}"),
                name: name.into(),
                arguments: args.to_string(),
                thought_signature: None,
            });
        }
        let reason = if calls.is_empty() {
            "stop"
        } else {
            "tool_calls"
        };
        tx.send(StreamEvent::TurnComplete {
            content: if calls.is_empty() {
                "Assignment done".into()
            } else {
                String::new()
            },
            reasoning: None,
            tool_calls: calls,
            finish_reason: Some(reason.into()),
        })
        .await
        .unwrap();
        Ok(())
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn scoped_batch_runs_mixed_children_in_both_modes() {
    for dsh in [false, true] {
        let mut ctx = context();
        ctx.provider = Some(Arc::new(FileProvider(dsh)));
        let base = backing(&ctx);
        let tools = if dsh {
            Arc::new(base.dsh_contract())
        } else {
            base
        };
        ctx.registry = Some(tools.registry());
        let tasks = json!([writer("left.txt"),writer("right.txt"),{"prompt":"Inspect only"}]);
        let (name, args) = if dsh {
            (
                "subagent",
                json!({"description":"Two writers and one reader","tasks":tasks}),
            )
        } else {
            ("run_parallel_subagents", json!({"tasks":tasks}))
        };
        assert!(!tools.is_read_only(name));
        let report = tools.dispatch_async(&ctx, name, args).await.unwrap();
        assert_eq!(
            parallel_paths(&report).unwrap(),
            vec!["left.txt", "right.txt"],
            "{report}"
        );
        assert_eq!(report.matches("Assignment done").count(), 3, "{report}");
        for path in ["left.txt", "right.txt"] {
            assert_eq!(
                fs::read_to_string(ctx.workspace_root.join(path)).unwrap(),
                path
            );
        }
    }
}

#[tokio::test]
async fn scoped_batch_reports_commits_even_after_failure() {
    let mut ctx = context();
    ctx.provider = Some(Arc::new(FileProvider(false)));
    let tools = backing(&ctx);
    ctx.registry = Some(tools.registry());
    let mut task = writer("right.txt");
    task["prompt"] = json!("Fail after write");
    let error = tools
        .dispatch_async(&ctx, "run_parallel_subagents", json!({"tasks":[task]}))
        .await
        .unwrap_err();
    let message = format!("tool error: {error}\n[Recovery] ...");
    assert_eq!(parallel_paths(&message).unwrap(), vec!["right.txt"]);
    assert_eq!(
        fs::read_to_string(ctx.workspace_root.join("right.txt")).unwrap(),
        "right.txt"
    );
}

#[test]
fn scoped_write_checks_redirects_added_after_assignment() {
    let ctx = context();
    let root = &ctx.workspace_root;
    let scope = WriteScope::plan(&ctx, &[writer("src")])
        .unwrap()
        .pop()
        .unwrap()
        .unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("other")).unwrap();
    let link = root.join("src/alias");
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.join("other"), &link).unwrap();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let status=std::process::Command::new("powershell.exe")
            .creation_flags(0x08000000)
            .current_dir(root)
            .args(["-NoProfile","-NonInteractive","-Command","$ErrorActionPreference='Stop'; New-Item -ItemType Junction -Path 'src/alias' -Target (Resolve-Path 'other').Path | Out-Null"])
            .status().unwrap();
        assert!(status.success());
    }
    assert!(scope.check(&link.join("file.txt")).is_err());
    assert!(WriteScope::plan(&ctx, &[writer("src/alias")]).is_err());
}
