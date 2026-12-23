use super::*;
use crate::core::chat::conversation_manager::ConversationManager;
use crate::core::event::EventBus;
use crate::core::tools::context::{AskStore, PathPermissionStore};
use std::sync::{atomic::AtomicBool, Mutex};

struct Events;
impl EventBus for Events {
    fn emit(&self, _: BusEvent) {}
}
fn context() -> ToolContext {
    let root = std::env::temp_dir().join(format!("anya-dsh-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).unwrap();
    let ctx = ToolContext {
        workspace_root: root.clone(),
        request_context: Default::default(),
        session_id: uuid::Uuid::new_v4().to_string(),
        assistant_message_id: "test".into(),
        conversation: Arc::new(ConversationManager::new(root.join("test.db"))),
        event_bus: Arc::new(Events),
        tasks: Arc::new(Mutex::new(vec![])),
        ask_store: Arc::new(AskStore::new()),
        path_permission_store: Arc::new(PathPermissionStore::new()),
        registry: None,
        provider: None,
        subagent_depth: 0,
        max_subagent_depth: 1,
        subagent_id: None,
        parent_activity_id: None,
        app_handle: None,
        cancelled: Arc::new(AtomicBool::new(false)),
    };
    crate::core::tools::tool_approval::shared_tool_approval_store().set_session_mode(
        &ctx.session_id,
        Some(crate::models::settings::ToolApprovalMode::Auto),
    );
    ctx
}

#[test]
fn worktree_switch_routes_session_tools_and_restores_the_checkout() {
    let ctx = context();
    let root = &ctx.workspace_root;
    let git = |args: &[&str]| {
        let output = std::process::Command::new("git")
            .current_dir(root)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    git(&["init", "--quiet"]);
    std::fs::write(root.join("example.txt"), "original").unwrap();
    git(&["add", "example.txt"]);
    git(&[
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@example.invalid",
        "-c",
        "commit.gpgSign=false",
        "commit",
        "--quiet",
        "-m",
        "base",
    ]);
    std::fs::write(root.join("example.txt"), "source edit").unwrap();
    let tools = manager().dsh_contract();
    let read = |ctx: &ToolContext| {
        tools
            .dispatch(ctx, "read", json!({"file_path":"example.txt"}))
            .unwrap()
    };
    tools
        .dispatch(&ctx, "enter_worktree", json!({"name":"session-test"}))
        .unwrap();
    assert!(read(&ctx).contains("original"));
    let mut other = ctx.clone();
    other.session_id = uuid::Uuid::new_v4().to_string();
    assert!(read(&other).contains("source edit"));
    tools
        .dispatch(
            &ctx,
            "write",
            json!({"file_path":"example.txt","content":"tree edit"}),
        )
        .unwrap();
    let target = worktree::context(&ctx).unwrap().workspace_root;
    assert!(!target.starts_with(root));
    assert!(!root.join(".anya").exists());
    assert!(!root.join(".gitignore").exists());
    assert_eq!(
        std::fs::read_to_string(target.join("example.txt")).unwrap(),
        "tree edit"
    );
    tools.dispatch(&ctx, "exit_worktree", json!({})).unwrap();
    assert!(read(&ctx).contains("source edit"));
    tools
        .dispatch(&ctx, "enter_worktree", json!({"name":"session-test"}))
        .unwrap();
    assert!(read(&ctx).contains("tree edit"));
    tools
        .dispatch(&ctx, "enter_worktree", json!({"name":"nested-test"}))
        .unwrap();
    assert!(read(&ctx).contains("original"));
    tools.dispatch(&ctx, "exit_worktree", json!({})).unwrap();
    assert!(read(&ctx).contains("tree edit"));
    tools.dispatch(&ctx, "exit_worktree", json!({})).unwrap();
}

#[test]
fn local_memory_tools_cross_sessions_but_respect_project_and_approval() {
    use crate::models::settings::ToolApprovalMode;
    let temp = tempfile::tempdir().unwrap();
    let mut registry = ToolRegistry::new();
    let store = Arc::new(crate::core::tools::memory::MemoryStore::new(temp.path().join("facts.jsonl")));
    crate::core::tools::builtin::memory_tools::register(&mut registry, Arc::new(move |_| store.clone()));
    let tools = Arc::new(ToolManager::new(registry)).dsh_contract();
    let save = "mcp__anya_memory__save_memory";
    let search = "mcp__anya_memory__search_memory";
    let delete = "mcp__anya_memory__delete_memory";
    assert_eq!(tools.schemas().len(), 3);
    let mut first = context();
    let mut second = context();
    let fact = json!({"title":"Drink","content":"lapsang-123","scope":"project"});
    assert!(tools.dispatch(&first, save, fact.clone()).is_err());
    let root = temp.path().join("checkout");
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    first.workspace_root = root.clone();
    first.request_context.set_workspace("Repo".into(), &root);
    let saved = tools.dispatch(&first, save, fact).unwrap();
    let id = saved.strip_prefix("saved id=").unwrap();
    let query = json!({"query":"drink"});
    second.request_context.set_workspace("Other".into(), &second.workspace_root);
    assert!(!tools.dispatch(&second, search, query.clone()).unwrap().contains("lapsang"));
    assert!(tools.dispatch(&second, delete, json!({"id":id})).is_err());
    second.workspace_root = root.join("src");
    second.request_context.set_workspace("Subdir".into(), &second.workspace_root);
    let approval = crate::core::tools::tool_approval::shared_tool_approval_store();
    approval.set_session_mode(&second.session_id, Some(ToolApprovalMode::Ask));
    assert!(tools.dispatch(&second, search, query.clone()).unwrap().contains("lapsang-123"));
    assert!(tools.dispatch(&second, delete, json!({"id":id})).is_err());
    approval.set_session_mode(&second.session_id, Some(ToolApprovalMode::Auto));
    tools.dispatch(&second, delete, json!({"id":id})).unwrap();
    assert_eq!(tools.dispatch(&first, search, query).unwrap(), "No memories matched.");
}

#[test]
fn added_contracts_follow_the_backing_registry_and_mode() {
    let ctx = context();
    let backing = Arc::new(ToolManager::new(crate::core::tools::default_registry(
        ctx.conversation.clone(),
        ctx.event_bus.clone(),
    )));
    let dsh = backing.dsh_contract();
    let schema = dsh.registry().get("subagent").unwrap().parameters_schema();
    assert_eq!(schema["properties"]["tasks"]["maxItems"], 10);
    assert_eq!(schema["properties"]["read_only"]["type"], "boolean");
    assert!(tool_prompt(&dsh.schemas()).contains("concurrency limit of all the subagents is 10"));
    assert!(schema["properties"]["tasks"]["items"]["properties"].get("subagent_type").is_none());
    for name in [
        "mcp__anya_memory__search_memory",
        "get_user_profile",
        "get_token_usage",
        "list_session",
        "list_workspace",
        "user_terminal_list",
        "user_terminal_read",
        "schedule_view",
    ] {
        assert!(dsh.registry().get(name).unwrap().read_only(), "{name}");
    }
    for name in [
        "apply_patch",
        "enter_worktree",
        "exit_worktree",
        "session_send_message",
        "schedule_edit",
        "mcp__anya_memory__save_memory",
        "mcp__anya_memory__delete_memory",
        "document_convert",
        "document_render",
        "document_recalculate",
    ] {
        assert!(dsh.registry().get(name).is_some(), "{name}");
    }
    let patch =
        json!({"input":"*** Begin Patch\n*** Add File: mapped.txt\n+created\n*** End Patch"});
    assert!(dsh.preview(&ctx, "apply_patch", &patch).is_some());
    dsh.dispatch(&ctx, "apply_patch", patch).unwrap();
    assert_eq!(
        std::fs::read_to_string(ctx.workspace_root.join("mapped.txt"))
            .unwrap()
            .trim(),
        "created"
    );
    let listed = dsh
        .dispatch(&ctx, "list_session", json!({"offset":0, "limit":1}))
        .unwrap();
    assert!(
        serde_json::from_str::<Value>(&listed).unwrap()["sessions"]
            .as_array()
            .unwrap()
            .len()
            <= 1
    );
}

#[test]
fn existing_files_require_read_and_reject_external_changes() {
    let ctx = context();
    let path = ctx.workspace_root.join("sample.txt");
    std::fs::write(&path, "old\n").unwrap();
    let edit = json!({"file_path": "sample.txt", "old_string": "old", "new_string": "new"});
    assert!(files::mutate(&ctx, &edit, true)
        .unwrap_err()
        .to_string()
        .contains("Read"));
    assert!(files::read(&ctx, &json!({"file_path": "sample.txt"}))
        .unwrap()
        .contains("1: old"));
    std::fs::write(&path, "external\n").unwrap();
    assert!(files::mutate(&ctx, &edit, true)
        .unwrap_err()
        .to_string()
        .contains("changed"));
    assert_eq!(std::fs::read_to_string(path).unwrap(), "external\n");
}

#[test]
fn literal_edit_rejects_ambiguity_and_observes_own_writes() {
    let ctx = context();
    files::mutate(
        &ctx,
        &json!({"file_path": "new.txt", "content": "猫 猫"}),
        false,
    )
    .unwrap();
    let mut args = json!({"file_path": "new.txt", "old_string": "猫", "new_string": "犬"});
    assert!(files::mutate(&ctx, &args, true)
        .unwrap_err()
        .to_string()
        .contains("2 times"));
    args["replace_all"] = json!(true);
    files::mutate(&ctx, &args, true).unwrap();
    assert_eq!(
        std::fs::read_to_string(ctx.workspace_root.join("new.txt")).unwrap(),
        "犬 犬"
    );
    let mut other = context();
    other.workspace_root = ctx.workspace_root.clone();
    assert!(files::mutate(&other, &json!({"file_path":"new.txt", "content":""}), false).is_err());
    clear_session(&ctx.session_id);
    assert!(files::mutate(&ctx, &json!({"file_path":"new.txt", "content":""}), false).is_err());
}

#[test]
fn read_windows_empty_files_and_long_lines() {
    let ctx = context();
    std::fs::write(ctx.workspace_root.join("lines.txt"), "甲\r\n乙\r\n丙\r\n").unwrap();
    let result = files::read(
        &ctx,
        &json!({"file_path":"lines.txt", "offset":2, "limit":1}),
    )
    .unwrap();
    assert!(result.contains("2: 乙"));
    assert!(result.contains("of 3. Use offset=3"));
    assert!(!result.contains("1: 甲"));
    std::fs::write(ctx.workspace_root.join("long.txt"), "x".repeat(2_000_000)).unwrap();
    let result = files::read(&ctx, &json!({"file_path":"long.txt"})).unwrap();
    assert!(result.len() < 3000);
    assert!(result.contains("total 1 lines"));
    std::fs::write(ctx.workspace_root.join("empty.txt"), "").unwrap();
    assert!(files::read(&ctx, &json!({"file_path":"empty.txt"}))
        .unwrap()
        .contains("total 0 lines"));
    assert!(files::read(&ctx, &json!({"file_path":"empty.txt","offset":2})).is_err());
}

#[test]
fn schemas_reject_legacy_arguments_and_prompt_filters_platform() {
    let read = contracts()
        .iter()
        .find(|s| s["function"]["name"] == "read")
        .unwrap();
    assert!(validate(
        &read["function"]["parameters"],
        &json!({"path":"x"}),
        "args"
    )
    .is_err());
    // Official schemas intentionally allow extra properties when unspecified.
    assert!(validate(
        &read["function"]["parameters"],
        &json!({"file_path":"x", "unknown":true}),
        "args"
    )
    .is_ok());
    let prompt = tool_prompt(&[read.clone()]);
    assert!(!prompt.contains("Start independent delegations"));
    assert!(prompt.contains("read tool"));
    assert!(!prompt.contains("pwsh"));
    assert!(!prompt.contains("write tool"));
}

struct BackTool(&'static str);
impl Tool for BackTool {
    fn name(&self) -> &str {
        self.0
    }
    fn description(&self) -> &str {
        "test capability"
    }
    fn parameters_schema(&self) -> Value {
        json!({"type":"object"})
    }
    fn execute(&self, _: &ToolContext, _: Value) -> Result<String, ToolError> {
        Ok("test".into())
    }
}
fn manager() -> Arc<ToolManager> {
    let mut registry = ToolRegistry::new();
    for name in [
        "read_file",
        "write_file",
        "run_shell",
        "update_tasks",
        "ask_user",
        "load_skill",
        "web_search",
        "browser_read",
        "subagent",
        "present",
    ] {
        registry.register(Arc::new(BackTool(name)));
    }
    Arc::new(ToolManager::new(registry))
}

#[test]
fn dsh_registry_is_separate_preserves_exact_schemas_and_plan_gate() {
    let old = manager();
    let dsh = old.dsh_contract();
    assert!(!old.is_dsh());
    assert!(dsh.is_dsh());
    assert!(old.registry().names().contains(&"run_shell".into()));
    assert!(!dsh.registry().names().contains(&"run_shell".into()));
    for schema in dsh.schemas() {
        let name = schema["function"]["name"].as_str().unwrap();
        if HOST_TOOLS.contains(&name) {
            assert!(
                old.schemas().contains(&schema),
                "host schema changed: {name}"
            );
            continue;
        }
        if name == "subagent" {
            let mut original = schema.clone();
            assert!(original["function"]["description"].as_str().unwrap().contains("immediately returns its name"));
            let properties = original["function"]["parameters"]["properties"].as_object_mut().unwrap();
            assert_eq!(properties.remove("name"), Some(crate::core::tools::agent::agent_name_schema()));
            assert!(properties.remove("read_only").is_some());
            assert!(properties.remove("model").is_some());
            assert!(contracts().contains(&original));
            continue;
        }
        assert!(
            contracts().contains(&schema),
            "schema differs from upstream: {schema}"
        );
    }
}

#[test]
fn dsh_keeps_available_plugin_and_mcp_tools() {
    let backing = manager();
    backing.register_dynamic(Arc::new(BackTool("plugin_computer-use__see")));
    backing.register_dynamic(Arc::new(BackTool("mcp__example__search")));
    backing.register_dynamic(Arc::new(BackTool("manage_plugin")));
    backing.register_dynamic(Arc::new(BackTool("unrelated_dynamic_tool")));
    let dsh = backing.dsh_contract();
    let names = dsh.registry().names();
    assert!(names.contains(&"plugin_computer-use__see".into()));
    assert!(names.contains(&"mcp__example__search".into()));
    assert!(names.contains(&"manage_plugin".into()));
    assert!(!names.contains(&"unrelated_dynamic_tool".into()));
    assert!(dsh
        .schemas()
        .iter()
        .any(|schema| { schema["function"]["name"] == "plugin_computer-use__see" }));
    assert!(dsh.registry().get("mcp__example__search").is_some());
}

#[test]
fn dsh_keeps_available_theme_tool_with_original_schema_and_executor() {
    let backing = manager();
    backing.register_dynamic(Arc::new(BackTool("manage_custom_theme")));
    let original = backing
        .schemas()
        .into_iter()
        .find(|schema| schema["function"]["name"] == "manage_custom_theme")
        .unwrap();
    let dsh = backing.dsh_contract();
    assert!(dsh.schemas().contains(&original));
    assert!(Arc::ptr_eq(
        &backing.registry().get("manage_custom_theme").unwrap(),
        &dsh.registry().get("manage_custom_theme").unwrap(),
    ));
    assert!(tool_prompt(&dsh.schemas()).contains("`manage_custom_theme`"));
}

#[test]
fn dsh_keeps_all_host_tools_with_original_contracts() {
    let backing = manager();
    for &name in HOST_TOOLS {
        backing.register_dynamic(Arc::new(BackTool(name)));
    }
    let dsh = backing.dsh_contract();
    for &name in HOST_TOOLS {
        let original = backing.registry().get(name).unwrap();
        let exposed = dsh.registry().get(name).unwrap();
        assert!(Arc::ptr_eq(&original, &exposed), "executor changed: {name}");
        let schema = backing
            .schemas()
            .into_iter()
            .find(|schema| schema["function"]["name"] == name)
            .unwrap();
        assert!(dsh.schemas().contains(&schema), "schema changed: {name}");
    }
    assert!(tool_prompt(&dsh.schemas()).contains("`update_tasks`"));
}

#[test]
fn dsh_host_tools_preserve_availability_and_mode_filters() {
    let ctx = context();
    let registry = crate::core::tools::default_registry(
        Arc::clone(&ctx.conversation),
        Arc::clone(&ctx.event_bus),
    );
    let backing = Arc::new(ToolManager::new(registry));
    let dsh = backing.dsh_contract();
    for &name in HOST_TOOLS {
        let original = backing.registry().get(name).unwrap();
        assert_eq!(
            dsh.registry().get(name).is_some(),
            original.available(),
            "{name}"
        );
    }
    assert_eq!(dsh.image_mode().registry().names(), vec!["generate_image"]);
    if crate::core::tools::skills::is_skill_enabled("plugin_creator") {
        assert!(skill_catalog().contains("`plugin_creator`"));
    }
}

#[test]
fn dsh_keeps_generate_image_as_the_only_image_mode_tool() {
    let mut registry = ToolRegistry::new();
    registry.register(Arc::new(BackTool("generate_image")));
    registry.register(Arc::new(BackTool("run_shell")));
    let image_tools = Arc::new(ToolManager::new(registry).image_mode());
    let dsh = image_tools.dsh_contract();
    assert!(dsh.is_dsh());
    assert_eq!(dsh.registry().names(), vec!["generate_image"]);
    assert_eq!(dsh.schemas()[0]["function"]["name"], "generate_image");
}

#[test]
fn present_verifies_all_files_and_returns_replayable_original_references() {
    let ctx = context();
    std::fs::write(ctx.workspace_root.join("报告.pptx"), b"original").unwrap();
    let tools = manager().dsh_contract();
    assert!(tools
        .schemas()
        .iter()
        .any(|schema| schema["function"]["name"] == "present"));
    let sections: Vec<Value> =
        serde_json::from_str(include_str!("../../../../prompts/dsh/sections.json")).unwrap();
    let guidance = sections
        .iter()
        .find(|s| s["name"] == "ui:deliverable-file-references")
        .unwrap();
    assert!(tool_prompt(&tools.schemas()).contains(guidance["text"].as_str().unwrap()));
    let result = tools
        .dispatch(
            &ctx,
            "present",
            json!({"files":[{"path":"报告.pptx","description":"演示文稿"}]}),
        )
        .unwrap();
    let value: Value = serde_json::from_str(&result).unwrap();
    assert_eq!(value["files"][0]["name"], "报告.pptx");
    assert_eq!(value["files"][0]["size"], 8);
    assert!(
        std::path::Path::new(value["files"][0]["absolutePath"].as_str().unwrap()).is_absolute()
    );
    assert!(!value["files"][0]["absolutePath"]
        .as_str()
        .unwrap()
        .starts_with(r"\\?\"));
    assert_eq!(
        std::fs::read(ctx.workspace_root.join("报告.pptx")).unwrap(),
        b"original"
    );
    for args in [
        json!({"files":[]}),
        json!({"files":[{"path":"."}]}),
        json!({"files":[{"path":"报告.pptx"},{"path":"missing.pdf"}]}),
        json!({"files":[{"path":"报告.pptx","description":123}]}),
    ] {
        assert!(tools.dispatch(&ctx, "present", args).is_err());
    }
}

#[test]
fn shell_timeout_promotes_and_job_output_is_incremental_and_session_scoped() {
    let ctx = context();
    let (shell_name, command) = if cfg!(windows) {
        (
            "pwsh",
            "Write-Output first; Start-Sleep -Milliseconds 200; Write-Output second",
        )
    } else {
        ("bash", "printf 'first\\n'; sleep 0.2; printf 'second\\n'")
    };
    let result = shell::execute(
        &ctx,
        shell_name,
        &json!({"command":command, "description":"test background continuation", "timeoutMs":1}),
    )
    .unwrap();
    assert!(result.contains("moved to the background"));
    let id = result
        .split("[job_id: ")
        .nth(1)
        .unwrap()
        .split(']')
        .next()
        .unwrap();
    assert!(shell::execute(&context(), "job_output", &json!({"job_id":id})).is_err());
    let completed = shell::execute(
        &ctx,
        "job_output",
        &json!({"job_id":id,"wait":true,"timeout_ms":20000}),
    )
    .unwrap();
    assert!(completed.contains("completed"));
    let combined = format!("{result}{completed}");
    assert_eq!(combined.matches("first").count(), 1);
    assert_eq!(combined.matches("second").count(), 1);
    let again = shell::execute(&ctx, "job_output", &json!({"job_id":id})).unwrap();
    assert!(again.contains("no new output"));
    clear_session(&ctx.session_id);
    assert!(shell::execute(&ctx, "job_output", &json!({"job_id":id})).is_err());
}

#[test]
fn glob_and_grep_keep_unicode_names_and_literal_windows_paths() {
    let ctx = context();
    std::fs::write(ctx.workspace_root.join("空 格.txt"), "alpha\n包含 中文\n").unwrap();
    let glob = search::execute(&ctx, "glob", &json!({"pattern":"*.txt"})).unwrap();
    assert!(glob.contains("空 格.txt"));
    let grep = search::execute(
        &ctx,
        "grep",
        &json!({"pattern":"包含 中文", "include":"*.txt"}),
    )
    .unwrap();
    assert!(grep.contains("Line 2: 包含 中文"));
}

#[test]
fn search_spill_is_readable_only_in_the_originating_session() {
    let ctx = context();
    for i in 0..105 {
        std::fs::write(ctx.workspace_root.join(format!("file-{i}.txt")), "data").unwrap();
    }
    let result = search::execute(&ctx, "glob", &json!({"pattern":"*.txt"})).unwrap();
    let path = result.split_once("Full sorted result stored at: ").unwrap().1
        .split_once(". Use read").unwrap().0;
    let path = std::path::Path::new(path);
    assert!(!path.starts_with(&ctx.workspace_root));
    assert!(!ctx.workspace_root.join(".anya").exists());
    assert!(crate::core::tools::artifacts::readable(&ctx, path));
    assert!(!crate::core::tools::artifacts::readable(&context(), path));
    let read = files::read(&ctx, &json!({"file_path":path})).unwrap();
    assert!(read.contains("file-104.txt"));
    let full = crate::core::tools::artifacts::save(ctx.root_session_id(), "tool-results", "txt", "full output").unwrap();
    let alias = format!("anya:{}", full.file_stem().unwrap().to_string_lossy().replace('-', ""));
    assert!(files::read(&ctx, &json!({"file_path":alias})).unwrap().contains("full output"));
    assert!(files::read(&context(), &json!({"file_path":alias})).is_err());
    clear_session(ctx.root_session_id());
    assert!(!path.exists());
    assert!(!full.exists());
}

#[test]
fn read_image_scales_large_inputs_and_returns_actual_image_reference() {
    let ctx = context();
    let image = image::RgbImage::new(3000, 2);
    image
        .save(ctx.workspace_root.join("图片(原图).png"))
        .unwrap();
    let result = files::read_image(&ctx, &json!({"file_path":"图片(原图).png"})).unwrap();
    assert!(result.contains("downscaled from 3000x2"));
    let reference = result
        .split("![image](")
        .nth(1)
        .unwrap()
        .trim_end_matches(')');
    assert!(reference.contains("/images/"));
    assert!(!ctx.workspace_root.join(".anya").exists());
    assert!(!reference.contains('\\'));
    let stored = image::open(reference).unwrap();
    assert_eq!(stored.width(), 2048);
    std::fs::write(ctx.workspace_root.join("bad.png"), "not an image").unwrap();
    assert!(files::read_image(&ctx, &json!({"file_path":"bad.png"})).is_err());
}

struct RecordingProvider {
    dsh: bool,
    request: Mutex<Option<crate::core::runtime::ChatRequest>>,
}
#[async_trait::async_trait]
impl crate::core::ai::provider::AIProvider for RecordingProvider {
    fn id(&self) -> &'static str {
        "deepseek"
    }
    fn uses_dsh_tools(&self) -> bool {
        self.dsh
    }
    async fn stream(
        &self,
        request: crate::core::runtime::ChatRequest,
        tx: tokio::sync::mpsc::Sender<crate::core::runtime::StreamEvent>,
    ) -> Result<(), crate::core::ai::provider::ProviderError> {
        *self.request.lock().unwrap() = Some(request);
        let _ = tx
            .send(crate::core::runtime::StreamEvent::TurnComplete {
                content: "Hello".into(),
                reasoning: None,
                tool_calls: vec![],
                finish_reason: Some("stop".into()),
            })
            .await;
        Ok(())
    }
}

#[tokio::test]
async fn agent_selects_dsh_prompts_and_tools_only_for_enabled_deepseek_models() {
    use crate::core::ai::provider::AIProvider;
    use crate::core::chat::prompt::{PromptBuildInput, PromptBuilder, PromptPreferences};
    for (model, enabled, expect_dsh) in [
        ("deepseek-v4-pro", true, true),
        ("deepseek-v4-pro", false, false),
        ("gpt-5", true, false),
    ] {
        let settings = crate::models::settings::AppSettings {
            deepseek_dsh_enabled: enabled,
            ..Default::default()
        };
        let provider = Arc::new(RecordingProvider {
            dsh: crate::core::ai::registry::use_dsh_tools(&settings, model),
            request: Mutex::new(None),
        });
        let ctx = context();
        let tools = Arc::new(ToolManager::new(crate::core::tools::default_registry(
            ctx.conversation.clone(),
            ctx.event_bus.clone(),
        )));
        let preferences = PromptPreferences::default();
        let builder = if provider.uses_dsh_tools() {
            PromptBuilder::build_dsh
        } else {
            PromptBuilder::build
        };
        let request = builder(PromptBuildInput {
            request_id: "r",
            session_id: &ctx.session_id,
            history: &[],
            context: &ctx.request_context,
            project_rules: None,
            recalled_memories: None,
            preferred_resources: None,
            provider: Some("deepseek".into()),
            preferences: &preferences,
        });
        let runner = crate::core::chat::agent::AgentRunner::new(provider.clone(), tools.clone());
        let (tx, _rx) = tokio::sync::mpsc::channel(64);
        runner
            .run(
                request,
                ctx.clone(),
                tx,
                ctx.cancelled.clone(),
                Arc::new(Mutex::new(std::collections::VecDeque::new())),
            )
            .await
            .unwrap();
        let captured = provider.request.lock().unwrap().clone().unwrap();
        let names: Vec<_> = captured
            .tools
            .iter()
            .filter_map(|s| s["function"]["name"].as_str())
            .collect();
        assert_eq!(
            captured.messages.iter().any(|m| m.id.starts_with("dsh-identity-")),
            expect_dsh
        );
        let delegation = include_str!("../../../../prompts/delegation.md").trim();
        assert_eq!(
            captured.messages.iter().filter(|m| m.content.contains(delegation)).count(),
            1,
            "expected one delegation policy for {model}, DSH enabled={enabled}"
        );
        assert!(names.contains(&"subagent"));
        assert!(!names.contains(&"run_subagent") && !names.contains(&"run_parallel_subagents"));
        assert_eq!(captured.messages.iter().any(|m| m.content.contains("subagent_type")), !expect_dsh);
        let tool = captured.tools.iter().find(|s| s["function"]["name"] == "subagent").unwrap();
        assert_eq!(tool["function"]["description"], crate::core::tools::agent::delegation_contract()["description"]);
        let props = &tool["function"]["parameters"]["properties"];
        assert_eq!(props["tasks"]["maxItems"], 10);
        for key in ["model", "name"] {
            assert_eq!(props[key]["type"], "string");
            assert_eq!(props[key], props["tasks"]["items"]["properties"][key]);
        }
        assert_eq!(tool["function"]["parameters"]["properties"].get("subagent_type").is_some(), !expect_dsh);
        if expect_dsh {
            assert!(names.contains(&"read"));
            assert!(!names.contains(&"read_file"));
        } else {
            assert!(names.contains(&"read_file"));
            assert!(!names.contains(&"read"));
        }
        assert!(!tools.is_dsh());
    }
}

#[test]
fn ordinary_chats_own_their_schedules() {
    let ctx = context();
    let registry =
        crate::core::tools::default_registry(ctx.conversation.clone(), ctx.event_bus.clone());
    let tools = Arc::new(ToolManager::new(registry)).dsh_contract();
    let created = tools
        .dispatch(
            &ctx,
            "manage_schedule",
            json!({
                "action":"create", "title":"Check report", "instruction":"Summarize the report",
                "spec":{"type":"interval","everyMinutes":60}
            }),
        )
        .unwrap();
    let task: Value = serde_json::from_str(&created).unwrap();
    assert_ne!(task["sessionId"], ctx.session_id);
    assert_eq!(task["sourceSessionId"], ctx.session_id);
    let id = &task["id"];
    let mut dedicated = ctx.clone();
    dedicated.session_id = task["sessionId"].as_str().unwrap().into();
    crate::core::tools::tool_approval::shared_tool_approval_store().set_session_mode(
        &dedicated.session_id,
        Some(crate::models::settings::ToolApprovalMode::Auto),
    );
    for tool in ["manage_schedule", "schedule_edit"] {
        let mut args = json!({"action":"update", "spec":{"type":"daily", "time":"18:58"}});
        args[if tool == "manage_schedule" {
            "instruction"
        } else {
            "prompt"
        }] = json!("Leave work");
        let result = tools.dispatch(&dedicated, tool, args).unwrap();
        let updated: Value = serde_json::from_str(&result).unwrap();
        assert_eq!(updated["instruction"], "Leave work");
        assert_eq!(updated["sessionId"], task["sessionId"]);
        assert_eq!(updated["id"], task["id"]);
        assert_eq!(updated["spec"]["time"], "18:58");
    }
    let other = context();
    assert!(tools
        .dispatch(&other, "schedule_view", json!({"id":id}))
        .is_err());
    assert!(tools
        .dispatch(&other, "schedule_edit", json!({"id":id,"action":"delete"}))
        .is_err());
    assert_eq!(
        tools
            .dispatch(&other, "manage_schedule", json!({"action":"list"}))
            .unwrap(),
        "[]"
    );
    tools
        .dispatch(
            &ctx,
            "schedule_edit",
            json!({"id":id,"action":"update","active":false}),
        )
        .unwrap();
    let viewed: Value = serde_json::from_str(
        &tools
            .dispatch(&ctx, "schedule_view", json!({"id":id}))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(viewed["enabled"], false);
    tools
        .dispatch(&ctx, "manage_schedule", json!({"action":"cancel","id":id}))
        .unwrap();
    assert_eq!(
        tools
            .dispatch(&ctx, "manage_schedule", json!({"action":"list"}))
            .unwrap(),
        "[]"
    );
}

#[test]
fn review_changes_filters_activity_by_turn_and_agent() {
    use crate::core::chat::conversation_manager::create_message;
    use crate::core::runtime::{MessageStatus, Role, ToolActivity};
    let mut ctx = context();
    let backing = Arc::new(ToolManager::new(crate::core::tools::default_registry(
        ctx.conversation.clone(),
        ctx.event_bus.clone(),
    )));
    let dsh = backing.dsh_contract();
    let mut message = create_message(
        &ctx.session_id,
        Role::Assistant,
        String::new(),
        MessageStatus::Streaming,
    );
    ctx.assistant_message_id = message.id.clone();
    let activity = |path: &str, agent: Option<&str>, status: &str| ToolActivity {
        id: path.into(),
        subagent_id: agent.map(str::to_owned),
        parent_activity_id: None,
        tool_name: "edit".into(),
        title: String::new(),
        kind: "file".into(),
        detail: None,
        arguments: Some(json!({"file_path":path})),
        result: None,
        preview: None,
        success: status != "error",
        status: status.into(),
    };
    message.tool_activities = Some(vec![
        activity("mine.rs", None, "done"),
        activity("theirs.rs", Some("sub"), "done"),
        activity("failed.rs", None, "error"),
        activity("pending.rs", None, "running"),
    ]);
    ctx.conversation.append(&ctx.session_id, message);
    std::fs::write(ctx.workspace_root.join("Cargo.toml"), "").unwrap();
    for tools in [backing.as_ref(), &dsh] {
        assert!(tools.is_read_only("review_changes"));
        let text = tools.dispatch(&ctx, "review_changes", json!({})).unwrap();
        let result: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(result["paths"], json!(["mine.rs"]));
        assert_eq!(result["checks"][0]["command"], "cargo check -q");
        assert_eq!(result["checks"][0]["observed_success_since_edit"], false);
    }
}

#[test]
fn shared_versions_cover_patch_preflight_and_followup_edits() {
    let ctx = context();
    let backing = Arc::new(ToolManager::new(crate::core::tools::default_registry(
        ctx.conversation.clone(),
        ctx.event_bus.clone(),
    )));
    let dsh = backing.dsh_contract();
    let path = ctx.workspace_root.join("example.txt");
    std::fs::write(&path, "one\ntwo\n").unwrap();
    let read = || {
        backing
            .dispatch(&ctx, "read_file", json!({"path":"example.txt","limit":1}))
            .unwrap()
    };
    read();
    std::fs::write(&path, "one\nexternal\n").unwrap();
    let patch = json!({"input":"*** Begin Patch\n*** Add File: other.txt\n+new\n*** Update File: example.txt\n@@\n-one\n+revised\n*** End Patch"});
    let error = dsh
        .dispatch(&ctx, "apply_patch", patch.clone())
        .unwrap_err();
    assert_eq!(
        error.category(),
        crate::core::tools::error::ErrorCategory::FileChanged
    );
    assert!(!ctx.workspace_root.join("other.txt").exists());
    read();
    dsh.dispatch(&ctx, "apply_patch", patch).unwrap();
    dsh.dispatch(
        &ctx,
        "edit",
        json!({"file_path":"example.txt","old_string":"revised","new_string":"final"}),
    )
    .unwrap();
    assert_eq!(std::fs::read_to_string(path).unwrap(), "final\nexternal\n");
}

#[path = "parallel_writes_tests.rs"]
mod parallel_writes;
