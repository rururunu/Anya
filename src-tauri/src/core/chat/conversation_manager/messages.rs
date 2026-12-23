use std::collections::{HashMap, HashSet};

use crate::core::chat::error::ChatError;
use crate::core::chat::limits::estimate_message_tokens;
use crate::core::runtime::{ChatMessage, MessageStatus};

use super::helpers::{
    block_on_compat, ensure_conversation_checkpoints_for_sessions, lock_error,
    refresh_message_token_cache, settle_message_in_place,
};
use super::ConversationManager;

impl ConversationManager {
    /// Load one session's messages from SQLite the first time it is opened.
    pub fn ensure_session_loaded(&self, session_id: &str) {
        if session_id.is_empty() {
            return;
        }
        if let Ok(loaded) = self.loaded_sessions.lock() {
            if loaded.contains(session_id) {
                return;
            }
        }

        let pool = self.db_pool.clone();
        let sid = session_id.to_string();
        let mut messages = block_on_compat(async move {
            super::super::db::load_messages_for_session(&pool, &sid)
                .await
                .unwrap_or_default()
        });

        // Settle any mid-turn leftovers discovered when the session is opened.
        let dirty = {
            let mut dirty = Vec::new();
            for message in messages.iter_mut() {
                if settle_message_in_place(message) {
                    dirty.push(message.clone());
                }
            }
            dirty
        };
        for message in dirty {
            self.queue_write(message, true);
        }

        let mut checkpoint_map = HashMap::new();
        checkpoint_map.insert(session_id.to_string(), messages.clone());
        ensure_conversation_checkpoints_for_sessions(&checkpoint_map);

        if let (Ok(mut sessions), Ok(mut loaded)) =
            (self.sessions.lock(), self.loaded_sessions.lock())
        {
            if loaded.contains(session_id) {
                return;
            }
            // Keep any messages appended while the DB load was in flight.
            match sessions.get_mut(session_id) {
                Some(existing) if !existing.is_empty() => {
                    let existing_ids: HashSet<String> =
                        existing.iter().map(|m| m.id.clone()).collect();
                    for message in messages {
                        if !existing_ids.contains(&message.id) {
                            existing.push(message);
                        }
                    }
                    existing.sort_by_key(|message| message.timestamp);
                }
                _ => {
                    sessions.insert(session_id.to_string(), messages);
                }
            }
            loaded.insert(session_id.to_string());
        }
    }

    pub fn append(&self, session_id: &str, mut message: ChatMessage) {
        self.ensure_session_loaded(session_id);
        refresh_message_token_cache(&mut message);
        if let Ok(mut sessions) = self.sessions.lock() {
            sessions
                .entry(session_id.to_string())
                .or_default()
                .push(message.clone());
        }
        if let Ok(mut loaded) = self.loaded_sessions.lock() {
            loaded.insert(session_id.to_string());
        }

        self.queue_write(message, false);
    }

    /// Claim the cancelled tail atomically and clear its persisted completion time
    /// before any new deltas arrive. The transcript retains its original identity.
    pub async fn resume_assistant(
        &self,
        session_id: &str,
        id: &str,
    ) -> Result<ChatMessage, ChatError> {
        let (finished, saved) = tokio::sync::oneshot::channel();
        let resumed = {
            let mut sessions = self.sessions.lock().map_err(lock_error)?;
            let message = sessions
                .get_mut(session_id)
                .and_then(|messages| messages.last_mut())
                .filter(|m| {
                    m.id == id
                        && m.role == crate::core::runtime::Role::Assistant
                        && m.status == MessageStatus::Cancelled
                })
                .ok_or(ChatError::MessageNotFound)?;
            let mut resumed = message.clone();
            resumed.status = MessageStatus::Pending;
            resumed.estimated_tokens = None;
            self.writes
                .send(super::MessageWrite {
                    message: resumed.clone(),
                    discard_journal: true,
                    finished: Some(finished),
                })
                .map_err(|_| ChatError::Internal("message writer unavailable".into()))?;
            *message = resumed.clone();
            resumed
        };
        if let Err(error) = saved
            .await
            .unwrap_or_else(|_| Err("message writer stopped".into()))
        {
            self.update_message(session_id, id, MessageStatus::Cancelled, None, None);
            return Err(ChatError::Internal(error));
        }
        Ok(resumed)
    }

    /// Insert a compaction summary before `before_id` (or at the end).
    /// No-op when a row with the same id already exists.
    pub fn insert_compaction_summary(
        &self,
        session_id: &str,
        mut summary: ChatMessage,
        before_id: Option<&str>,
    ) {
        self.ensure_session_loaded(session_id);
        if let Ok(sessions) = self.sessions.lock() {
            if sessions
                .get(session_id)
                .is_some_and(|messages| messages.iter().any(|message| message.id == summary.id))
            {
                return;
            }
        }

        refresh_message_token_cache(&mut summary);

        let insert_at = {
            let sessions = self.sessions.lock().ok();
            let messages = sessions.as_ref().and_then(|map| map.get(session_id));
            let len = messages.map(|list| list.len()).unwrap_or(0);
            let idx = before_id
                .and_then(|id| {
                    messages.and_then(|list| list.iter().position(|message| message.id == id))
                })
                .unwrap_or(len);
            if idx > 0 {
                if let Some(list) = messages {
                    let prev = list[idx - 1].timestamp;
                    let next = list
                        .get(idx)
                        .map(|message| message.timestamp)
                        .unwrap_or(prev.saturating_add(2));
                    summary.timestamp = prev.saturating_add(1).min(next);
                }
            } else if let Some(next) = messages.and_then(|list| list.first()) {
                summary.timestamp = next.timestamp.saturating_sub(1);
            }
            idx
        };

        if let Ok(mut sessions) = self.sessions.lock() {
            let entry = sessions.entry(session_id.to_string()).or_default();
            let idx = insert_at.min(entry.len());
            entry.insert(idx, summary.clone());
        }
        if let Ok(mut loaded) = self.loaded_sessions.lock() {
            loaded.insert(session_id.to_string());
        }

        let pool = self.db_pool.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(e) = super::super::db::save_message(&pool, &summary).await {
                eprintln!("Failed to save compaction summary to SQLite: {}", e);
            }
        });
    }

    pub(crate) fn instruction_dirs(&self, session_id: &str) -> std::collections::BTreeSet<std::path::PathBuf> {
        self.ensure_session_loaded(session_id);
        self.sessions.lock().ok()
            .and_then(|sessions| sessions.get(session_id).map(|rows| crate::core::rules::instructions::history_dirs(rows)))
            .unwrap_or_default()
    }

    pub fn messages(&self, session_id: &str) -> Vec<ChatMessage> {
        self.ensure_session_loaded(session_id);
        self.sessions
            .lock()
            .ok()
            .and_then(|sessions| sessions.get(session_id).cloned())
            .unwrap_or_default()
    }

    /// Collect just the visible window requested by a Companion, in display order.
    pub(crate) fn companion_history_page(
        &self,
        session_id: &str,
        before: Option<&str>,
        limit: Option<usize>,
    ) -> Result<(Vec<ChatMessage>, bool), String> {
        self.ensure_session_loaded(session_id);
        let sessions = self.sessions.lock().map_err(|error| error.to_string())?;
        let rows = sessions
            .get(session_id)
            .map(Vec::as_slice)
            .unwrap_or_default();
        visible_history_page(rows, before, limit)
    }

    pub fn history(&self, session_id: &str) -> Result<Vec<ChatMessage>, ChatError> {
        Ok(self.messages(session_id))
    }

    pub fn find_message(&self, message_id: &str) -> Result<(String, ChatMessage), ChatError> {
        {
            let sessions = self.sessions.lock().map_err(lock_error)?;
            for (session_id, messages) in sessions.iter() {
                if let Some(message) = messages.iter().find(|item| item.id == message_id) {
                    return Ok((session_id.clone(), message.clone()));
                }
            }
        }

        // Message may live in an unloaded session (e.g. cancel after restart).
        let pool = self.db_pool.clone();
        let mid = message_id.to_string();
        let session_id = block_on_compat(async move {
            sqlx::query_scalar::<_, String>("SELECT session_id FROM chat_messages WHERE id = ?")
                .bind(mid)
                .fetch_optional(&pool)
                .await
                .ok()
                .flatten()
        });
        let Some(session_id) = session_id else {
            return Err(ChatError::MessageNotFound);
        };
        self.ensure_session_loaded(&session_id);
        let sessions = self.sessions.lock().map_err(lock_error)?;
        sessions
            .get(&session_id)
            .and_then(|messages| {
                messages
                    .iter()
                    .find(|item| item.id == message_id)
                    .map(|message| (session_id.clone(), message.clone()))
            })
            .ok_or(ChatError::MessageNotFound)
    }

    pub fn update_message(
        &self,
        session_id: &str,
        message_id: &str,
        status: MessageStatus,
        content: Option<String>,
        reasoning: Option<Option<String>>,
    ) -> Option<ChatMessage> {
        self.ensure_session_loaded(session_id);
        let mut sessions = self.sessions.lock().ok()?;
        let messages = sessions.get_mut(session_id)?;
        let message = messages.iter_mut().find(|item| item.id == message_id)?;

        let mut updated = message.clone().with_status(status);
        if let Some(content) = content {
            updated = updated.with_content(content);
        }
        if let Some(reasoning) = reasoning {
            updated.reasoning = reasoning;
        }
        refresh_message_token_cache(&mut updated);
        *message = updated.clone();

        // Streaming/pending rows stay in memory + journal; only terminal (or
        // already-settled) updates rewrite the full SQLite row.
        let should_persist = !matches!(
            &updated.status,
            MessageStatus::Pending | MessageStatus::Streaming
        );
        if should_persist {
            self.queue_write(updated.clone(), true);
        }

        Some(updated)
    }

    /// Remove `user_message_id` and every message after it in the session.
    pub async fn truncate_from_message(
        &self,
        session_id: &str,
        user_message_id: &str,
    ) -> Result<(), ChatError> {
        self.ensure_session_loaded(session_id);
        let (removed_ids, removed_tokens) = {
            let mut sessions = self.sessions.lock().map_err(lock_error)?;
            let messages = sessions
                .get_mut(session_id)
                .ok_or(ChatError::MessageNotFound)?;
            let Some(index) = messages.iter().position(|m| m.id == user_message_id) else {
                return Err(ChatError::MessageNotFound);
            };
            let removed_tokens = messages[index..]
                .iter()
                .map(|message| {
                    message
                        .estimated_tokens
                        .unwrap_or_else(|| estimate_message_tokens(message))
                })
                .sum::<usize>();
            let removed: Vec<String> = messages[index..].iter().map(|m| m.id.clone()).collect();
            messages.truncate(index);
            (removed, removed_tokens)
        };

        let mut transaction = self
            .db_pool
            .begin()
            .await
            .map_err(|error| ChatError::Internal(error.to_string()))?;
        for id in &removed_ids {
            sqlx::query("DELETE FROM chat_journal_events WHERE message_id = ?;")
                .bind(id)
                .execute(&mut *transaction)
                .await
                .map_err(|error| ChatError::Internal(error.to_string()))?;
            sqlx::query("DELETE FROM chat_permission_events WHERE message_id = ?")
                .bind(id)
                .execute(&mut *transaction)
                .await
                .map_err(|error| ChatError::Internal(error.to_string()))?;
            sqlx::query("DELETE FROM chat_messages WHERE id = ?;")
                .bind(id)
                .execute(&mut *transaction)
                .await
                .map_err(|error| ChatError::Internal(error.to_string()))?;
        }
        super::super::db::add_session_consumed_tokens(
            &mut transaction,
            session_id,
            removed_tokens as i64,
        )
        .await
        .map_err(ChatError::Internal)?;
        transaction
            .commit()
            .await
            .map_err(|error| ChatError::Internal(error.to_string()))?;
        if removed_tokens > 0 {
            if let Ok(mut consumed) = self.session_consumed_tokens.lock() {
                *consumed.entry(session_id.to_string()).or_insert(0) += removed_tokens;
            }
        }
        for id in removed_ids {
            self.journal.discard_message(&id);
        }
        Ok(())
    }

    /// Finalize a message that is no longer backed by an active stream task
    /// (e.g. app was killed mid-run, then user hits pause on the restored chat).
    pub fn settle_interrupted_message(&self, message_id: &str) -> Option<(String, ChatMessage)> {
        let mut sessions = self.sessions.lock().ok()?;
        for (session_id, messages) in sessions.iter_mut() {
            let Some(message) = messages.iter_mut().find(|item| item.id == message_id) else {
                continue;
            };
            if !settle_message_in_place(message) {
                return None;
            }
            let updated = message.clone();
            self.queue_write(updated.clone(), true);
            return Some((session_id.clone(), updated));
        }
        None
    }
}

fn visible_history_page(
    rows: &[ChatMessage],
    before: Option<&str>,
    limit: Option<usize>,
) -> Result<(Vec<ChatMessage>, bool), String> {
    let end = match before {
        Some(id) => rows
            .iter()
            .rposition(|row| row.id == id)
            .ok_or_else(|| "history cursor no longer exists".to_string())?,
        None => rows.len(),
    };
    let mut visible = rows[..end].iter().rev().filter(|row| {
        !row.is_schedule_trigger()
            && !matches!(
                row.role,
                crate::core::runtime::Role::System | crate::core::runtime::Role::Tool
            )
    });
    let mut page: Vec<_> = visible
        .by_ref()
        .take(limit.unwrap_or(usize::MAX))
        .cloned()
        .collect();
    page.reverse();
    Ok((page, visible.next().is_some()))
}

#[cfg(test)]
mod companion_paging_tests {
    use super::*;
    use crate::core::chat::conversation_manager::create_message;
    use crate::core::runtime::Role;

    #[test]
    fn traverses_visible_history_without_gaps_or_repeating_the_cursor() {
        let rows: Vec<_> = (0..85)
            .map(|n| {
                let role = if n % 5 == 0 { Role::Tool } else { Role::User };
                create_message("session", role, n.to_string(), MessageStatus::Done)
            })
            .collect();
        let (recent, more) = visible_history_page(&rows, None, Some(40)).unwrap();
        assert!(more);
        assert_eq!(recent.len(), 40);
        assert_eq!(recent.last().unwrap().id, rows.last().unwrap().id);
        let (older, more) = visible_history_page(&rows, Some(&recent[0].id), Some(40)).unwrap();
        assert!(!more);
        let ids: Vec<_> = older.iter().chain(&recent).map(|row| &row.id).collect();
        assert_eq!(
            ids,
            rows.iter()
                .filter(|row| matches!(row.role, Role::User))
                .map(|row| &row.id)
                .collect::<Vec<_>>()
        );
        assert!(visible_history_page(&rows, Some("missing"), Some(40)).is_err());
    }
}
