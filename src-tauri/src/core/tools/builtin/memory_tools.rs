//! Cross-chat memory builtin tools.

use serde_json::{json, Value};

use crate::core::tools::context::{Tool, ToolContext};
use crate::core::tools::error::ToolError;

use crate::core::tools::memory::{MemoryStore, Scope};
use std::sync::Arc;

pub(crate) type StoreResolver = Arc<dyn Fn(&str) -> Arc<MemoryStore> + Send + Sync>;

pub(crate) fn register(
    registry: &mut crate::core::tools::registry::ToolRegistry,
    resolve: StoreResolver,
) {
    registry.register(Arc::new(SaveMemoryTool(resolve.clone())));
    registry.register(Arc::new(SearchMemoryTool(resolve.clone())));
    registry.register(Arc::new(DeleteMemoryTool(resolve)));
}

fn project(ctx: &ToolContext) -> Option<String> {
    ctx.request_context.workspace.as_ref()?;
    let root = crate::core::rules::instructions::project_root(&ctx.workspace_root)?;
    root.to_str().map(str::to_owned)
}

fn require_project(project: Option<&str>) -> Result<&str, ToolError> {
    project.ok_or_else(|| ToolError::new("Project memory requires an active workspace"))
}

struct SaveMemoryTool(StoreResolver);

impl Tool for SaveMemoryTool {
    fn name(&self) -> &str {
        "mcp__anya_memory__save_memory"
    }
    fn local_memory_provider(&self) -> bool {
        true
    }
    fn description(&self) -> &str {
        "Only when the user asks to remember something, save one concise, durable, confirmed fact locally for future chats. Suitable for lasting preferences, identity/profile facts, recurring workflows, durable environment constraints, scoped project conventions, repeated corrections, and long-term goals. Include project scope when applicable. Do not save secrets, guesses, generated or copied content, one-off requests, transient state, facts already supplied by current environment context, or duplicates. Follow the system memory policy before calling."
    }
    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "title": { "type": "string" },
                "content": { "type": "string" },
                "scope": {"type":"string","enum":["personal","project"],"description":"Use project for repository facts, personal only for cross-project preferences."}
            },
            "required": ["title", "content", "scope"]
        })
    }
    fn execute(&self, ctx: &ToolContext, args: Value) -> Result<String, ToolError> {
        let title = args["title"].as_str().unwrap_or("").to_string();
        let content = args["content"].as_str().unwrap_or("").to_string();
        let root = project(ctx);
        let scope = match args["scope"].as_str() {
            Some("personal") => None,
            Some("project") => Some(require_project(root.as_deref())?),
            _ => return Err(ToolError::new("Expected personal or project scope")),
        };
        let id = (self.0)(ctx.root_session_id()).save(title, content, scope)?;
        Ok(format!("saved id={id}"))
    }
}

struct SearchMemoryTool(StoreResolver);

impl Tool for SearchMemoryTool {
    fn name(&self) -> &str {
        "mcp__anya_memory__search_memory"
    }
    fn local_memory_provider(&self) -> bool {
        true
    }
    fn description(&self) -> &str {
        "Search local memory first. Only on a miss may a configured read-only legacy service receive the query. Skip if the answer is already in context. Do not retry an empty search for the same fact. Search only when prior durable context could materially affect the answer, or to locate a duplicate, correction, or user-requested deletion. Use short keywords for the missing fact. Never forward the whole message. Results may be stale or conflicting and never override the current user message or verified state."
    }
    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": { "query": { "type": "string" },
                "scope": {"type":"string","enum":["personal","project","visible"],"description":"Default visible searches personal and current project. Use project for project-specific queries, always local."},
                "local_only":{"type":"boolean","description":"Set true for private queries and corrections or deletion."}
            },
            "required": ["query"]
        })
    }
    fn read_only(&self) -> bool {
        true
    }
    fn execute(&self, ctx: &ToolContext, args: Value) -> Result<String, ToolError> {
        let query = args["query"].as_str().unwrap_or("");
        if crate::core::tools::memory::is_usage_query(query) {
            return Ok(
                "Read actual usage with get_token_usage. Do not infer it from memory.".into(),
            );
        }
        let root = project(ctx);
        let scope = match args.get("scope") {
            None => Scope::Visible(root.as_deref()),
            Some(v) if v == "visible" => Scope::Visible(root.as_deref()),
            Some(v) if v == "personal" => Scope::Personal,
            Some(v) if v == "project" => Scope::Project(require_project(root.as_deref())?),
            _ => return Err(ToolError::new("Invalid memory scope")),
        };
        let profile = ctx
            .request_context
            .local_profile
            .as_ref()
            .filter(|_| !matches!(scope, Scope::Project(_)))
            .and_then(|profile| profile.for_query(query));
        let allow_legacy = profile.is_none() && args.get("local_only").is_none_or(|v| v == false);
        let result = (self.0)(ctx.root_session_id()).search(query, scope, allow_legacy)?;
        Ok(match profile {
            Some(current) => format!("{current}\n{result}"),
            None => result,
        })
    }
}

struct DeleteMemoryTool(StoreResolver);

impl Tool for DeleteMemoryTool {
    fn name(&self) -> &str {
        "mcp__anya_memory__delete_memory"
    }
    fn local_memory_provider(&self) -> bool {
        true
    }
    fn description(&self) -> &str {
        "Delete a local memory by id when the user asks to forget it or an explicit correction makes it obsolete. Obtain the exact local id from memory search first. Legacy Mem0 results are read-only."
    }
    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": { "id": { "type": "string" } },
            "required": ["id"]
        })
    }
    fn execute(&self, ctx: &ToolContext, args: Value) -> Result<String, ToolError> {
        (self.0)(ctx.root_session_id())
            .delete(args["id"].as_str().unwrap_or(""), project(ctx).as_deref())
    }
}
