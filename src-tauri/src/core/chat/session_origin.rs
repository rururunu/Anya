//! Keeps the latest session origin for context estimates and routes live deliveries
//! by assistant message ID to the authenticated phone that submitted that turn.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RequestOrigin {
    Desktop,
    Companion(String),
}

impl RequestOrigin {
    pub fn from_phone(device: Option<String>) -> Self {
        device.map(Self::Companion).unwrap_or(Self::Desktop)
    }
}

pub struct SessionOriginStore {
    origins: Mutex<HashMap<String, RequestOrigin>>,
    phone_turns: Mutex<HashMap<String, String>>,
}

impl SessionOriginStore {
    pub fn new() -> Self {
        Self {
            origins: Mutex::new(HashMap::new()),
            phone_turns: Mutex::new(HashMap::new()),
        }
    }

    pub fn mark(&self, session_id: &str, origin: RequestOrigin) {
        if let Ok(mut guard) = self.origins.lock() {
            guard.insert(session_id.to_string(), origin);
        }
    }

    /// Defaults to `Desktop` for unknown sessions (e.g. tests, eval harness).
    pub fn get(&self, session_id: &str) -> RequestOrigin {
        self.origins
            .lock()
            .ok()
            .and_then(|guard| guard.get(session_id).cloned())
            .unwrap_or(RequestOrigin::Desktop)
    }

    pub fn start_turn(&self, message_id: &str, origin: &RequestOrigin) {
        if let RequestOrigin::Companion(device) = origin {
            self.phone_turns
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(message_id.into(), device.clone());
        }
    }

    pub fn recipient(&self, message_id: &str) -> Option<String> {
        self.phone_turns
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(message_id)
            .cloned()
    }

    pub fn finish_turn(&self, message_id: &str) -> Option<String> {
        self.phone_turns
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(message_id)
    }

    pub fn is_companion(&self, session_id: &str) -> bool {
        matches!(self.get(session_id), RequestOrigin::Companion(_))
    }
}

pub fn shared_session_origin_store() -> &'static SessionOriginStore {
    static STORE: OnceLock<SessionOriginStore> = OnceLock::new();
    STORE.get_or_init(SessionOriginStore::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alternating_devices_do_not_redirect_pending_turns() {
        let origins = SessionOriginStore::new();
        for (turn, origin) in [
            ("a", RequestOrigin::Companion("phone-a".into())),
            ("b", RequestOrigin::Desktop),
            ("c", RequestOrigin::Companion("phone-c".into())),
        ] {
            origins.mark("same-session", origin.clone());
            origins.start_turn(turn, &origin);
        }
        assert_eq!(origins.recipient("b"), None);
        assert_eq!(origins.finish_turn("a").as_deref(), Some("phone-a"));
        assert_eq!(origins.finish_turn("a"), None);
        assert_eq!(origins.finish_turn("c").as_deref(), Some("phone-c"));
    }
}
