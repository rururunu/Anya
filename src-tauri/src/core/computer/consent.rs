//! Ask before an application or the real mouse and keyboard is used.

use std::collections::HashSet;

use serde_json::{json, Value};

use crate::core::event::BusEvent;
use crate::core::tools::context::{AskOption, AskQuestion, PendingAskGuard, ToolContext};
use crate::core::tools::error::ToolError;

pub(super) fn denied(name: &str) -> ToolError {
    ToolError::new(format!(
        "APP_ACCESS_DENIED: Access to {name} was denied. Stop using it until the user permits another request"
    ))
}

pub(super) enum AppPermit {
    Once,
    Always,
}

/// Ask whether this application may be operated.
///
/// The card is rendered by the desktop in the user's interface language.
/// Choices stay as stable tokens: `allow`, `allow_always`, `deny`.
pub(super) fn ask_app(ctx: &ToolContext, name: &str) -> Result<Option<AppPermit>, ToolError> {
    Ok(permit_from_choice(&ask(
        ctx,
        "computer_use_app",
        name,
        &["allow", "allow_always", "deny"],
    )?))
}

fn permit_from_choice(choice: &str) -> Option<AppPermit> {
    match choice {
        "allow" => Some(AppPermit::Once),
        "allow_always" => Some(AppPermit::Always),
        _ => None,
    }
}

/// Ask whether this session may use the real mouse and keyboard.
pub(super) fn ask_system_input(ctx: &ToolContext) -> Result<bool, ToolError> {
    Ok(ask(ctx, "computer_use_input", "", &["allow", "deny"])? == "allow")
}

fn ask(ctx: &ToolContext, kind: &str, name: &str, labels: &[&str]) -> Result<String, ToolError> {
    let request_id = uuid::Uuid::new_v4().to_string();
    let (sender, receiver) = std::sync::mpsc::channel();
    let questions = vec![AskQuestion {
        header: String::new(),
        question: name.into(),
        options: labels
            .iter()
            .map(|label| AskOption {
                label: (*label).into(),
                description: None,
            })
            .collect(),
        multi_select: false,
        kind: Some(kind.into()),
    }];
    ctx.ask_store.insert(
        request_id.clone(),
        ctx.root_session_id().into(),
        questions.clone(),
        sender,
    );
    ctx.event_bus.emit(BusEvent::AskUser {
        session_id: ctx.root_session_id().into(),
        request_id: request_id.clone(),
        questions,
    });
    let _pending = PendingAskGuard::new(ctx, &request_id);
    let answer = loop {
        if ctx.is_cancelled() {
            ctx.ask_store.complete(&request_id, String::new());
            return Err(ToolError::cancelled());
        }
        match receiver.recv_timeout(std::time::Duration::from_millis(100)) {
            Ok(answer) => break answer,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(_) => {
                return Err(ToolError::new(
                    "APP_APPROVAL_UNAVAILABLE: The approval card closed",
                ))
            }
        }
    };
    let parsed: Value =
        serde_json::from_str(&answer).map_err(|err| ToolError::new(err.to_string()))?;
    Ok(parsed["answers"][0]["selected"][0]
        .as_str()
        .unwrap_or("")
        .to_string())
}

pub(super) fn load_always() -> HashSet<String> {
    let Ok(text) = std::fs::read_to_string(grants_path()) else {
        return HashSet::new();
    };
    serde_json::from_str::<Value>(&text)
        .ok()
        .and_then(|value| value["always"].as_array().cloned())
        .map(|rows| {
            rows.into_iter()
                .filter_map(|row| row.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

pub(super) fn save_always(always: &HashSet<String>) {
    let path = grants_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut ids: Vec<_> = always.iter().cloned().collect();
    ids.sort();
    let _ = std::fs::write(path, json!({"always": ids}).to_string());
}

fn grants_path() -> std::path::PathBuf {
    crate::core::tools::memory::user_data_dir()
        .join("computer")
        .join("cua-grants.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_choice_tokens_map_to_permits() {
        assert!(matches!(permit_from_choice("allow"), Some(AppPermit::Once)));
        assert!(matches!(
            permit_from_choice("allow_always"),
            Some(AppPermit::Always)
        ));
        assert!(permit_from_choice("deny").is_none());
        assert!(permit_from_choice("").is_none());
    }
}
