pub(crate) mod instructions;
use std::path::Path;

use serde_json::Value;

use crate::core::tools::error::ToolError;

pub struct TaskRules {
    pub project_rules: Option<String>,
    /// Explicit `#skill:` / `#mcp:` / `#plugin:` selections from the user message.
    pub preferred_resources: Option<String>,
}

pub struct RuleEngine;

impl RuleEngine {
    pub fn prepare_task(
        user_message: &str,
        workspace_root: Option<&Path>,
        touched: &std::collections::BTreeSet<std::path::PathBuf>,
    ) -> TaskRules {
        TaskRules {
            project_rules: instructions::load(workspace_root, touched),
            preferred_resources: format_preferred_resources(user_message),
        }
    }

    pub fn authorize_tool(tool_name: &str, args: &Value) -> Result<(), ToolError> {
        if tool_name == "run_shell" {
            let command = args.get("command").and_then(Value::as_str).unwrap_or("");
            reject_dangerous_shell(command)?;
        }
        if tool_name == "mcp__anya_memory__save_memory" {
            crate::core::tools::memory::validate_memory(
                args["title"].as_str().unwrap_or(""),
                args["content"].as_str().unwrap_or(""),
            )?;
        }
        Ok(())
    }
}

/// Parse `#skill:name` / `#mcp:id` / `#plugin:id` tokens into a system hint block.
fn format_preferred_resources(user_message: &str) -> Option<String> {
    let mut skills = Vec::new();
    let mut mcps = Vec::new();
    let mut plugins = Vec::new();
    let mut rest = user_message;
    while let Some(hash) = rest.find('#') {
        rest = &rest[hash + 1..];
        let (kind, after_kind) = if let Some(rest_skill) = rest.strip_prefix("skill:") {
            ("skill", rest_skill)
        } else if let Some(rest_mcp) = rest.strip_prefix("mcp:") {
            ("mcp", rest_mcp)
        } else if let Some(rest_plugin) = rest.strip_prefix("plugin:") {
            ("plugin", rest_plugin)
        } else {
            continue;
        };
        let id: String = after_kind
            .chars()
            .take_while(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.'))
            .collect();
        if id.is_empty() {
            continue;
        }
        let id_len = id.len();
        match kind {
            "skill" => {
                if !skills.iter().any(|existing: &String| existing == &id) {
                    skills.push(id);
                }
            }
            "mcp" => {
                if !mcps.iter().any(|existing: &String| existing == &id) {
                    mcps.push(id);
                }
            }
            "plugin" => {
                if !plugins.iter().any(|existing: &String| existing == &id) {
                    plugins.push(id);
                }
            }
            _ => {}
        }
        rest = &after_kind[id_len.min(after_kind.len())..];
    }
    if skills.is_empty() && mcps.is_empty() && plugins.is_empty() {
        return None;
    }
    let mut lines = vec![
        "<preferred-resources>".to_string(),
        "The user explicitly selected these resources for this task. Prefer them over alternatives.".to_string(),
    ];
    for name in &skills {
        lines.push(format!(
            "- Skill `{name}`: load with `load_skill` / `run_skill`, or call the dedicated skill tool when available."
        ));
    }
    for id in &plugins {
        lines.push(format!(
            "- Plugin `{id}`: prefer tools whose names start with `plugin_{id}__`. Use them for this task; do not say Anya cannot."
        ));
    }
    for id in &mcps {
        lines.push(format!(
            "- MCP server `{id}`: prefer tools whose names start with `mcp__{id}__`."
        ));
    }
    lines.push("</preferred-resources>".to_string());
    Some(lines.join("\n"))
}

fn reject_dangerous_shell(command: &str) -> Result<(), ToolError> {
    crate::core::tools::sandbox::reject_dangerous_shell(command)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    #[test]
    fn denies_destructive_shell_commands() {
        let error = RuleEngine::authorize_tool(
            "run_shell",
            &json!({ "command": "git reset --hard HEAD~1" }),
        )
        .unwrap_err();
        assert!(error.message.contains("rule denied"));
    }

    #[test]
    fn allows_normal_tool_calls() {
        RuleEngine::authorize_tool("read_file", &json!({ "path": "README.md" })).unwrap();
        RuleEngine::authorize_tool("run_shell", &json!({ "command": "cargo test" })).unwrap();
    }

    #[test]
    fn loads_agents_file_and_safe_references() {
        let root = std::env::temp_dir().join(format!("peek-rules-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("AGENTS.md"),
            "Use project conventions.\n@RTK.md\n@../outside.md",
        )
        .unwrap();
        fs::write(root.join("RTK.md"), "Use rtk for compact output.").unwrap();

        let rules = instructions::render(&[], Some(&root), &Default::default()).unwrap();

        assert!(rules.contains("Use project conventions."));
        assert!(rules.contains("Use rtk for compact output."));
        assert!(!rules.contains("## ../outside.md"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn singular_agent_is_only_a_legacy_fallback() {
        let root = std::env::temp_dir().join(format!("peek-rules-agent-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("agent.md"), "From agent.md").unwrap();
        fs::write(root.join("AGENTS.md"), "From AGENTS.md").unwrap();
        let rules = instructions::render(&[], Some(&root), &Default::default()).unwrap();
        assert!(!rules.contains("From agent.md"));
        assert!(rules.contains("From AGENTS.md"));
        fs::remove_file(root.join("AGENTS.md")).unwrap();
        assert!(instructions::render(&[], Some(&root), &Default::default())
            .unwrap()
            .contains("From agent.md"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn formats_preferred_skill_and_mcp_tokens() {
        let block =
            format_preferred_resources("Use #skill:generate_word and #mcp:filesystem please")
                .unwrap();
        assert!(block.contains("generate_word"));
        assert!(block.contains("mcp__filesystem__"));
        assert!(block.contains("<preferred-resources>"));
    }

    #[test]
    fn formats_preferred_plugin_tokens() {
        let block = format_preferred_resources("#plugin:computer-use 看一下屏幕").unwrap();
        assert!(block.contains("computer-use"));
        assert!(block.contains("plugin_computer-use__"));
        assert!(block.contains("<preferred-resources>"));
    }

    #[test]
    fn ignores_messages_without_hash_resources() {
        assert!(format_preferred_resources("just a normal question").is_none());
    }
}
