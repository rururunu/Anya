use crate::core::runtime::{ChatMessage, MessageStatus, Role};
use std::collections::HashMap;

const GUIDE: &str = "Answer directly. Batch independent reads or disjoint single-file edits in one turn. Wait for dependencies. Read relevant ranges, reuse evidence, and keep required details, checks and error recovery.";

// Only the outgoing copy is changed. Keep the first result verbatim so the
// prefix remains stable across provider calls, including retries.
pub(crate) fn prepare(messages: &mut Vec<ChatMessage>) {
    let Some(first) = messages.first_mut() else {
        return;
    };
    if first.role == Role::System {
        first.content.push_str("\n\n");
        first.content.push_str(GUIDE);
        first.estimated_tokens = None;
    } else {
        let session_id = first.session_id.clone();
        messages.insert(
            0,
            ChatMessage {
                id: "fast-mode".into(),
                session_id,
                role: Role::System,
                content: GUIDE.into(),
                reasoning: None,
                work_timeline: None,
                tool_activities: None,
                tool_calls: None,
                tool_call_id: None,
                name: None,
                status: MessageStatus::Done,
                timestamp: 0,
                estimated_tokens: None,
            },
        );
    }
    let mut seen = HashMap::new();
    let mut number = 0;
    for message in messages {
        if message.role != Role::Tool {
            continue;
        }
        number += 1;
        if message.content.len() < 512 {
            continue;
        }
        if let Some(previous) = seen.get(message.content.as_str()) {
            message.content = format!("[Identical to tool result #{previous} in this request.]");
            message.estimated_tokens = None;
        } else {
            seen.insert(message.content.as_str(), number);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_original_and_tool_links() {
        let make = |role: &str, id: &str| {
            serde_json::from_value::<ChatMessage>(serde_json::json!({
                "id":id,"sessionId":"s","role":role,"content":"文本".repeat(500),
                "status":"done","timestamp":0,"toolCallId":id
            }))
            .unwrap()
        };
        let mut messages = vec![make("user", "u"), make("tool", "a"), make("tool", "b")];
        let original = messages.clone();
        prepare(&mut messages);
        assert_eq!(messages[0].role, Role::System);
        assert_eq!(messages[1..3], original[..2]);
        assert_eq!(messages[3].tool_call_id.as_deref(), Some("b"));
        assert!(messages[3].content.contains("#1"));

        // Appending a result must never rewrite an earlier cacheable prefix.
        let mut next = original;
        next.push(make("tool", "c"));
        prepare(&mut next);
        assert_eq!(next[..messages.len()], messages);
        let mut prior = vec![make("system", "s"), make("user", "u")];
        let mut extended = prior.clone();
        extended.push(make("tool", "d"));
        prepare(&mut prior);
        prepare(&mut extended);
        assert_eq!(extended[..prior.len()], prior);
    }
}
