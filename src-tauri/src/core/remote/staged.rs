//! Per-session staged message queue shared by desktop UI and Companion.
//!
//! While a turn is running, new user messages land here instead of soft-injecting.
//! They flush one-by-one after `ChatFinished` (or via explicit "guide" → soft inject).

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use serde_json::{json, Value};

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StagedMessage {
    pub content: String,
    pub phone_id: Option<String>,
}

fn texts(queue: &[StagedMessage]) -> Vec<String> {
    queue.iter().map(|entry| entry.content.clone()).collect()
}

struct StagedStore {
    by_session: HashMap<String, Vec<StagedMessage>>,
}

fn store() -> &'static Mutex<StagedStore> {
    static STORE: OnceLock<Mutex<StagedStore>> = OnceLock::new();
    STORE.get_or_init(|| {
        Mutex::new(StagedStore {
            by_session: HashMap::new(),
        })
    })
}

pub fn list(session_id: &str) -> Vec<String> {
    store()
        .lock()
        .ok()
        .and_then(|g| g.by_session.get(session_id).map(|queue| texts(queue)))
        .unwrap_or_default()
}

pub fn insert(
    session_id: &str,
    index: usize,
    content: &str,
    phone_id: Option<&str>,
) -> Vec<String> {
    let trimmed = content.trim();
    if session_id.trim().is_empty() || trimmed.is_empty() {
        return list(session_id);
    }
    if let Ok(mut guard) = store().lock() {
        let queue = guard.by_session.entry(session_id.to_string()).or_default();
        let at = index.min(queue.len());
        queue.insert(
            at,
            StagedMessage {
                content: trimmed.into(),
                phone_id: phone_id.map(str::to_owned),
            },
        );
        return texts(queue);
    }
    Vec::new()
}

pub fn remove(session_id: &str, index: usize) -> Vec<String> {
    if let Ok(mut guard) = store().lock() {
        let Some(queue) = guard.by_session.get_mut(session_id) else {
            return Vec::new();
        };
        if index < queue.len() {
            queue.remove(index);
        }
        if queue.is_empty() {
            guard.by_session.remove(session_id);
            return Vec::new();
        }
        return texts(queue);
    }
    Vec::new()
}

/// Edit in place only if this is still the item the user started editing.
pub fn replace(
    session_id: &str,
    index: usize,
    expected: &str,
    content: &str,
) -> Result<Vec<String>, String> {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return Err("Queued message cannot be empty".into());
    }
    let mut guard = store().lock().map_err(|e| e.to_string())?;
    let queue = guard
        .by_session
        .get_mut(session_id)
        .ok_or("Queued message was already dispatched")?;
    if queue.get(index).map(|entry| entry.content.as_str()) != Some(expected) {
        return Err("Queued message changed while editing".into());
    }
    queue[index].content = trimmed.to_string();
    Ok(texts(queue))
}

pub fn clear(session_id: &str) {
    if let Ok(mut guard) = store().lock() {
        guard.by_session.remove(session_id);
    }
}

/// Take and remove the message at `index` (for guide → soft inject).
pub fn take_at(
    session_id: &str,
    index: usize,
    required_phone: Option<&str>,
) -> Option<StagedMessage> {
    if let Ok(mut guard) = store().lock() {
        let queue = guard.by_session.get_mut(session_id)?;
        let owner = queue.get(index)?.phone_id.as_deref();
        if required_phone.is_some() && required_phone != owner {
            return None;
        }
        let content = queue.remove(index);
        if queue.is_empty() {
            guard.by_session.remove(session_id);
        }
        return Some(content);
    }
    None
}

pub fn event_payload(session_id: &str, messages: &[String]) -> serde_json::Map<String, Value> {
    json!({
        "sessionId": session_id,
        "messages": messages,
    })
    .as_object()
    .cloned()
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editing_preserves_dispatch_order() {
        let session = "test-edit-order";
        clear(session);
        insert(session, usize::MAX, "first", Some("device"));
        insert(session, usize::MAX, "second", None);
        assert_eq!(
            replace(session, 1, "second", " edited ").unwrap(),
            vec!["first", "edited"]
        );
        assert!(take_at(session, 0, Some("other")).is_none());
        let first = take_at(session, 0, None).unwrap();
        assert_eq!(first.content, "first");
        assert_eq!(first.phone_id.as_deref(), Some("device"));
        assert!(take_at(session, 0, Some("device")).is_none());
        assert_eq!(take_at(session, 0, None).unwrap().content, "edited");
    }

    #[test]
    fn late_edit_cannot_replace_next_message_or_resurrect_dispatched_message() {
        let session = "test-edit-after-dispatch";
        clear(session);
        insert(session, usize::MAX, "first", Some("device"));
        insert(session, usize::MAX, "next", None);
        take_at(session, 0, None);
        assert!(replace(session, 0, "first", "updated").is_err());
        assert_eq!(list(session), vec!["next"]);
        take_at(session, 0, None);
        assert!(replace(session, 0, "next", "updated").is_err());
        assert!(list(session).is_empty());
    }
}
