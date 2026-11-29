use crate::app_state::AppState;
use crate::core::schedule::{self, ScheduleSpec, ScheduledTask};
use tauri::State;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnreadSchedule {
    session_id: String,
    count: i64,
    message_id: String,
    through: i64,
}

async fn unread_schedules(pool: &sqlx::SqlitePool) -> Result<Vec<UnreadSchedule>, String> {
    // SQLite takes the bare message id from the row providing the single MAX.
    let rows = sqlx::query_as::<_, (String, i64, String, i64)>(
        "SELECT s.session_id, COUNT(*), m.id, MAX(COALESCE(m.completed_at, m.timestamp))
         FROM chat_sessions s JOIN chat_messages m ON m.session_id = s.session_id
         WHERE s.session_id GLOB 'session-task-*' AND s.session_id NOT GLOB '*-sub-*'
           AND s.archived = 0 AND m.role = 'assistant' AND m.status IN ('done', 'error')
           AND trim(m.content) != '' AND COALESCE(m.completed_at, m.timestamp) > s.schedule_read_at
         GROUP BY s.session_id",
    )
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(rows
        .into_iter()
        .map(|(session_id, count, message_id, through)| UnreadSchedule {
            session_id,
            count,
            message_id,
            through,
        })
        .collect())
}

#[tauri::command]
pub async fn list_unread_schedules(
    state: State<'_, AppState>,
) -> Result<Vec<UnreadSchedule>, String> {
    unread_schedules(&state.core.chat().conversation().db_pool()).await
}

#[tauri::command]
pub async fn mark_schedule_read(
    state: State<'_, AppState>,
    session_id: String,
    through: i64,
) -> Result<(), String> {
    mark_read(
        &state.core.chat().conversation().db_pool(),
        &session_id,
        through,
    )
    .await
}

async fn mark_read(pool: &sqlx::SqlitePool, session_id: &str, through: i64) -> Result<(), String> {
    sqlx::query(
        "UPDATE chat_sessions SET schedule_read_at = MAX(schedule_read_at, ?)
        WHERE session_id = ? AND session_id GLOB 'session-task-*'",
    )
    .bind(through)
    .bind(session_id)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn schedule_unread_counts_deliveries_and_preserves_newer_messages() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        crate::core::chat::db::schema::init_all(&pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO chat_sessions(session_id, created_at, updated_at) VALUES
            ('session-task-a',1,1), ('session-task-b',1,1)",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO chat_messages(id,session_id,role,content,status,timestamp) VALUES
            ('greeting','session-task-a','assistant','hello','done',1),
            ('prompt','session-task-a','user','run','done',2),
            ('reply','session-task-a','assistant','report','done',3),
            ('later','session-task-a','assistant','partial','streaming',4),
            ('other','session-task-b','assistant','hello','done',1)",
        )
        .execute(&pool)
        .await
        .unwrap();
        let rows = unread_schedules(&pool).await.unwrap();
        let a = rows
            .iter()
            .find(|row| row.session_id == "session-task-a")
            .unwrap();
        assert_eq!((a.count, a.message_id.as_str()), (2, "reply"));
        sqlx::query("UPDATE chat_messages SET status='done', completed_at=5 WHERE id='later'")
            .execute(&pool)
            .await
            .unwrap();
        mark_read(&pool, &a.session_id, a.through).await.unwrap();
        mark_read(&pool, &a.session_id, 1).await.unwrap();
        let remaining = unread_schedules(&pool).await.unwrap();
        assert_eq!(remaining.len(), 2);
        assert!(remaining.iter().all(|row| row.count == 1));
        assert!(remaining.iter().any(|row| row.message_id == "later"));
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarTask {
    #[serde(flatten)]
    task: ScheduledTask,
    next_enabled_run_ms: Option<i64>,
}

#[tauri::command]
pub async fn set_scheduled_day_skipped(
    session_id: String,
    id: String,
    date: chrono::NaiveDate,
    skipped: bool,
) -> Result<(), String> {
    let _delivery = schedule::delivery_guard().await;
    schedule::set_day_skipped(&session_id, &id, date, skipped)
}

#[tauri::command]
pub fn list_scheduled_tasks(state: State<'_, AppState>) -> Result<Vec<CalendarTask>, String> {
    schedule::migrate_chats(&state.core.chat().conversation())?;
    let mut tasks = schedule::all_tasks()?;
    tasks.sort_by_key(|task| std::cmp::Reverse(task.created_at));
    tasks
        .into_iter()
        .map(|task| {
            Ok(CalendarTask {
                next_enabled_run_ms: task.next_enabled_run()?,
                task,
            })
        })
        .collect()
}

#[tauri::command]
pub fn create_scheduled_task(
    state: State<'_, AppState>,
    source_session_id: String,
    title: String,
    instruction: String,
    spec: ScheduleSpec,
) -> Result<ScheduledTask, String> {
    schedule::create_task(
        &state.core.chat().conversation(),
        &source_session_id,
        title,
        instruction,
        spec,
    )
}

#[tauri::command]
pub fn update_scheduled_task(
    state: State<'_, AppState>,
    session_id: String,
    id: String,
    title: Option<String>,
    instruction: Option<String>,
    enabled: Option<bool>,
    spec: Option<ScheduleSpec>,
) -> Result<ScheduledTask, String> {
    let task = schedule::edit_schedule(
        &session_id,
        &id,
        false,
        title.as_deref(),
        instruction.as_deref(),
        enabled,
        spec,
    )?
    .ok_or("Task no longer exists")?;
    if title.is_some() {
        state
            .core
            .chat()
            .conversation()
            .rename_session_title(&task.session_id, &task.title)?;
    }
    Ok(task)
}
