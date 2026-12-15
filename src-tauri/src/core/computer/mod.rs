//! Windows desktop control through the vendored DeepSeek Computer Use helper.

use std::sync::Arc;

use serde_json::{json, Value};

use crate::core::tools::context::{Tool, ToolContext};
use crate::core::tools::error::ToolError;
use crate::core::tools::registry::ToolRegistry;

#[cfg(windows)]
mod consent;
#[cfg(windows)]
mod helper;
mod playbook;
#[cfg(windows)]
mod prepare;
#[cfg(windows)]
mod protocol;
#[cfg(windows)]
mod run;
#[cfg(windows)]
mod session;

const METHODS: &[&str] = &[
    "getCapabilities",
    "listApps",
    "findApps",
    "getApp",
    "launchApp",
    "activate",
    "show",
    "listWindows",
    "getState",
    "listActions",
    "getActionSchema",
    "performAction",
    "invoke",
    "mouseMove",
    "toggleMouse",
    "click",
    "setValue",
    "selectText",
    "typeText",
    "paste",
    "pressKey",
    "sendKeyEvent",
    "scroll",
    "drag",
    "screenshot",
];

pub fn requires_tool_approval(_name: &str) -> bool {
    false
}

pub fn register_tools(registry: &mut ToolRegistry) {
    #[cfg(windows)]
    {
        registry.register(Arc::new(CuaTool));
        registry.register(Arc::new(PlaybookTool));
    }
    #[cfg(not(windows))]
    let _ = registry;
}

struct CuaTool;

impl Tool for CuaTool {
    fn name(&self) -> &str {
        "cua"
    }

    fn description(&self) -> &str {
        "Inspect and operate Windows applications. Call getCapabilities, then getApp, then listWindows. Use appHandle from getApp and windowId from listWindows. Read getState or screenshot before clicking. Verify by reading fresh state."
    }

    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "method": {
                    "type": "string",
                    "enum": METHODS,
                    "description": "Computer Use operation"
                },
                "params": {
                    "type": "object",
                    "description": "Arguments for method. getApp uses selector. Later calls use appHandle and, for a window, windowId."
                }
            },
            "required": ["method", "params"],
            "additionalProperties": false
        })
    }

    fn execute(&self, ctx: &ToolContext, args: Value) -> Result<String, ToolError> {
        #[cfg(windows)]
        {
            ctx.ensure_not_cancelled()?;
            return run::execute(args, ctx);
        }
        #[cfg(not(windows))]
        {
            let _ = (ctx, args);
            Err(ToolError::new(
                "Computer Use is available on Windows 11 x64",
            ))
        }
    }
}

struct PlaybookTool;

impl Tool for PlaybookTool {
    fn name(&self) -> &str {
        "computer_playbook"
    }

    fn description(&self) -> &str {
        "Local notes for a desktop workflow. lookup before exploring an unfamiliar app. save after a new success. fail when a step does not work. success when a replay works."
    }

    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "op": {"type": "string", "description": "list | lookup | save | fail | success | delete"},
                "id": {"type": "string"},
                "query": {"type": "string"},
                "intent": {"type": "string"},
                "app": {"type": "string"},
                "exe": {"type": "string"},
                "version": {"type": "string"},
                "success_assert": {"type": "string"},
                "steps": {"type": "array"}
            },
            "required": ["op"]
        })
    }

    fn read_only(&self) -> bool {
        false
    }

    fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<String, ToolError> {
        playbook::dispatch(&args)
    }
}

pub fn prompt_context() -> Option<String> {
    if !cfg!(windows) {
        return None;
    }
    let mut prompt = include_str!("prompt.txt").trim().to_string();
    if let Some(catalog) = playbook::prompt_catalog() {
        prompt.push_str("\n\n");
        prompt.push_str(&catalog);
    }
    Some(prompt)
}

pub fn finish_computer_turn(message_id: &str) {
    #[cfg(windows)]
    run::stop(Some(message_id));
    #[cfg(not(windows))]
    let _ = message_id;
}

pub fn stop_computer_turn() -> Option<String> {
    #[cfg(windows)]
    return run::stop(None);
    #[cfg(not(windows))]
    None
}

pub(crate) fn shutdown() {
    #[cfg(windows)]
    session::shutdown();
}
