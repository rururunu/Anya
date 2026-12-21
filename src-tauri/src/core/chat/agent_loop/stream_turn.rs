use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tokio::sync::mpsc;

use crate::core::ai::provider::ProviderError;
use crate::core::runtime::{StreamEvent, ToolCallPayload};

use super::types::merge_tool_call;

/// Everything collected from one provider stream turn once it finishes (or
/// the provider short-circuits with a `TurnComplete`/`Finish` event).
pub struct StreamTurnResult {
    pub content: String,
    pub reasoning: String,
    pub tool_calls: Vec<ToolCallPayload>,
    pub finish_reason: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn fragmented_progress_is_a_status_and_retry_starts_a_fresh_line() {
        let (provider, input) = mpsc::channel(10);
        let (events, mut output) = mpsc::channel(10);
        for event in [
            StreamEvent::Delta("[prog".into()),
            StreamEvent::Delta("ress] 检查导航\n".into()),
            StreamEvent::Status {
                kind: "stream_retry:1:3".into(),
            },
            StreamEvent::Delta("[progress] 验证移动端\r\n第一".into()),
            StreamEvent::Delta("行\n第二行".into()),
        ] {
            provider.send(event).await.unwrap();
        }
        drop(provider);
        let turn = collect_stream_turn(input, &events, &Arc::new(AtomicBool::new(false)), false)
            .await
            .unwrap();
        assert_eq!(turn.content, "第一行\n第二行");
        for expected in [
            "agent_progress:检查导航",
            "stream_retry:1:3",
            "agent_progress:验证移动端",
        ] {
            assert!(
                matches!(output.try_recv(), Ok(StreamEvent::Status { kind }) if kind == expected)
            );
        }
        assert!(matches!(output.try_recv(), Ok(StreamEvent::Delta(text)) if text == "第一"));
        assert!(matches!(output.try_recv(), Ok(StreamEvent::Delta(text)) if text == "行\n第二行"));
        assert!(output.try_recv().is_err());
        assert_eq!(
            split_progress("[progress] 核对布局", true),
            Some((Some("核对布局"), ""))
        );
        let plain = "示例\n[progress] text";
        assert_eq!(split_progress(plain, false), Some((None, plain)));
    }
    #[tokio::test]
    async fn cancellation_does_not_wait_for_a_silent_provider() {
        let (_provider, receiver) = mpsc::channel(1);
        let (events, _output) = mpsc::channel(1);
        let cancelled = Arc::new(AtomicBool::new(true));
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(1),
            collect_stream_turn(receiver, &events, &cancelled, false),
        )
        .await
        .unwrap();
        assert!(matches!(result, Err(ProviderError::Cancelled)));
    }
}

/// Only the first line of a model round can be a progress announcement.
fn split_progress(text: &str, finished: bool) -> Option<(Option<&str>, &str)> {
    const PREFIX: &str = "[progress] ";
    let Some(rest) = text.strip_prefix(PREFIX) else {
        if !finished && PREFIX.starts_with(text) {
            return None;
        }
        return Some((None, text));
    };
    let (line, body) = match rest.split_once('\n') {
        Some(parts) => parts,
        None if !finished && rest.len() <= 1024 => return None,
        None => (rest, ""),
    };
    if line.len() > 1024 || line.trim().is_empty() {
        return Some((None, text));
    }
    Some((Some(line.trim()), body))
}

async fn forward_first_line(tx: &mpsc::Sender<StreamEvent>, progress: Option<&str>, body: &str) {
    if let Some(note) = progress {
        let _ = tx
            .send(StreamEvent::Status {
                kind: format!("agent_progress:{note}"),
            })
            .await;
    }
    if !body.is_empty() {
        let _ = tx.send(StreamEvent::Delta(body.to_owned())).await;
    }
}

/// Drain a single provider stream turn on `turn_rx`, forwarding
/// Delta/Reasoning/Status/Usage/UserContentPatch events to the outer `tx` as
/// they arrive, and folding everything else into a [`StreamTurnResult`].
///
/// Errors stay inside the agent until recovery is exhausted. Forwarding them
/// here would make the outer lifecycle terminate before the agent can recover.
pub async fn collect_stream_turn(
    mut turn_rx: mpsc::Receiver<StreamEvent>,
    tx: &mpsc::Sender<StreamEvent>,
    cancelled: &Arc<AtomicBool>,
    pending_children: bool,
) -> Result<StreamTurnResult, ProviderError> {
    tracing::debug!("stream_turn start");
    let mut content = String::new();
    let mut reading_first_line = true;
    let mut reasoning = String::new();
    let mut tool_calls = Vec::new();
    let mut finish_reason = None;

    loop {
        let event = tokio::select! {
            event = turn_rx.recv() => match event { Some(event) => event, None => break },
            _ = tokio::time::sleep(std::time::Duration::from_millis(100)) => {
                if cancelled.load(Ordering::Relaxed) { return Err(ProviderError::cancelled()); }
                continue;
            }
        };
        if cancelled.load(Ordering::Relaxed) {
            return Err(ProviderError::cancelled());
        }
        match event {
            StreamEvent::Start => {
                let _ = tx
                    .send(StreamEvent::Status {
                        kind: "provider_round_started".into(),
                    })
                    .await;
            }
            StreamEvent::Delta(delta) => {
                content.push_str(&delta);
                // A no-tool reply while waiting is not a final answer.
                if pending_children {
                    continue;
                }
                if reading_first_line {
                    if let Some((progress, body)) = split_progress(&content, false) {
                        forward_first_line(tx, progress, body).await;
                        reading_first_line = false;
                    }
                } else {
                    let _ = tx.send(StreamEvent::Delta(delta)).await;
                }
            }
            StreamEvent::Reasoning(chunk) => {
                reasoning.push_str(&chunk);
                let _ = tx.send(StreamEvent::Reasoning(chunk)).await;
            }
            StreamEvent::Status { kind } => {
                // Drop the interrupted attempt so a retry cannot merge a second
                // copy of the same tool_calls into this turn.
                if kind.starts_with("stream_retry") {
                    content.clear();
                    reading_first_line = true;
                    reasoning.clear();
                    tool_calls.clear();
                    finish_reason = None;
                }
                let _ = tx.send(StreamEvent::Status { kind }).await;
            }
            StreamEvent::UserContentPatch {
                message_id,
                content,
            } => {
                let _ = tx
                    .send(StreamEvent::UserContentPatch {
                        message_id,
                        content,
                    })
                    .await;
            }
            StreamEvent::ToolCall(call) => {
                merge_tool_call(&mut tool_calls, call);
            }
            StreamEvent::Usage(usage) => {
                let _ = tx.send(StreamEvent::Usage(usage)).await;
            }
            StreamEvent::SessionTitle(title) => {
                let _ = tx.send(StreamEvent::SessionTitle(title)).await;
            }
            StreamEvent::TurnComplete {
                content: turn_content,
                reasoning: turn_reasoning,
                tool_calls: turn_tool_calls,
                finish_reason: turn_finish,
            } => {
                content = turn_content;
                if let Some(value) = turn_reasoning {
                    reasoning = value;
                }
                tool_calls = turn_tool_calls;
                finish_reason = turn_finish;
            }
            StreamEvent::Finish => break,
            StreamEvent::Error(message) => {
                return Err(ProviderError::message(message));
            }
        }
    }

    tracing::debug!(
        content_len = content.len(),
        reasoning_len = reasoning.len(),
        tool_calls = tool_calls.len(),
        "stream_turn done"
    );

    let (progress, body) = split_progress(&content, true).unwrap_or((None, &content));
    if reading_first_line && (!pending_children || !tool_calls.is_empty()) {
        forward_first_line(tx, progress, body).await;
    }
    // Tool-round prose is context for the next model call. Only answer text
    // goes into a final TurnComplete. Keep a usable answer for a mislabelled
    // progress-only completion without tools.
    if tool_calls.is_empty() && progress.is_some() {
        content = if body.trim().is_empty() {
            progress.unwrap_or_default()
        } else {
            body
        }
        .to_owned();
    }

    Ok(StreamTurnResult {
        content,
        reasoning,
        tool_calls,
        finish_reason,
    })
}
