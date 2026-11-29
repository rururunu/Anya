//! Scheduled turns in ordinary Anya conversations.
mod model;
pub(crate) mod runner;
mod store;
pub use model::{ScheduleSpec, ScheduledTask};
pub use runner::start_scheduler;
pub use store::{
    all_tasks, create_task, edit_schedule, list_tasks, migrate_chats, remove_sessions,
    set_day_skipped,
};

/// Tool calls in a dedicated conversation default to the task that created it.
pub(crate) fn task_id_for_chat<'a>(
    session: &'a str,
    requested: Option<&'a str>,
) -> Result<&'a str, String> {
    let requested = requested.map(str::trim).filter(|id| !id.is_empty());
    if let Some(current) = session.strip_prefix("session-task-") {
        if requested.is_some_and(|id| id != current) {
            return Err("Use this conversation to manage its own task".into());
        }
        return Ok(current);
    }
    requested.ok_or_else(|| {
        "Pass the task id when managing a schedule from its source conversation".into()
    })
}

// A scheduled send registers an assistant turn asynchronously. An archive/delete
// waits for that registration before cancelling it and unlinking the task.
pub(crate) async fn delivery_guard() -> tokio::sync::OwnedMutexGuard<()> {
    static LOCK: std::sync::OnceLock<std::sync::Arc<tokio::sync::Mutex<()>>> =
        std::sync::OnceLock::new();
    LOCK.get_or_init(Default::default)
        .clone()
        .lock_owned()
        .await
}
