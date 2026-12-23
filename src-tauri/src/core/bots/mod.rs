//! Compatibility for private memory previously associated with a bot conversation.
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Owner {
    id: String,
    session_id: String,
}
fn bot_for_session(session_id: &str) -> Option<Owner> {
    #[derive(Deserialize)]
    struct Catalog {
        bots: Vec<Owner>,
    }
    static OWNERS: OnceLock<Vec<Owner>> = OnceLock::new();
    let owners = OWNERS.get_or_init(|| {
        std::fs::read(crate::core::tools::memory::user_data_dir().join("bots.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Catalog>(&bytes).ok())
            .map(|c| c.bots)
            .unwrap_or_default()
    });
    owners.iter().find(|b| b.session_id == session_id).cloned()
}
/// The shared user memory, or this bot's own file when the session is bound to one.
pub fn memory_for_session(session_id: &str) -> Arc<crate::core::tools::memory::MemoryStore> {
    let Some(bot) = bot_for_session(session_id) else {
        return crate::core::tools::memory::shared_memory_store();
    };
    bot_memory_store(&bot.id)
}

fn bot_memory_store(bot_id: &str) -> Arc<crate::core::tools::memory::MemoryStore> {
    let stores = memory_stores().get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = stores.lock().unwrap_or_else(|error| error.into_inner());
    if let Some(store) = guard.get(bot_id) {
        return Arc::clone(store);
    }
    let path = crate::core::tools::memory::user_data_dir()
        .join("bot-memory")
        .join(format!("{}.jsonl", safe_id(bot_id)));
    let store = Arc::new(crate::core::tools::memory::MemoryStore::new(path));
    guard.insert(bot_id.to_string(), Arc::clone(&store));
    store
}

fn memory_stores(
) -> &'static OnceLock<Mutex<HashMap<String, Arc<crate::core::tools::memory::MemoryStore>>>> {
    static STORES: OnceLock<Mutex<HashMap<String, Arc<crate::core::tools::memory::MemoryStore>>>> =
        OnceLock::new();
    &STORES
}

fn safe_id(id: &str) -> String {
    id.chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' {
                ch
            } else {
                '_'
            }
        })
        .collect()
}
