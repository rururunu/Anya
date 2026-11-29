//! Persist session-owned tasks. Read the old catalog only when initializing the new one.
use super::model::{
    millis_to_local, next_run_after, now_ms, truncate_chars, validate_spec, DayRun, PausedSchedule,
    ScheduleSpec, ScheduledTask,
};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path, sync::Mutex};
use uuid::Uuid;

#[derive(Default, Serialize, Deserialize)]
struct Catalog {
    tasks: Vec<ScheduledTask>,
}

fn load(dir: &Path) -> Result<Catalog, String> {
    let path = dir.join("schedules.json");
    match fs::read(&path) {
        Ok(data) => return serde_json::from_slice(&data).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.to_string()),
    }
    let data = match fs::read(dir.join("bots.json")) {
        Ok(data) => data,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Catalog::default()),
        Err(e) => return Err(e.to_string()),
    };
    #[derive(Deserialize)]
    struct Legacy {
        bots: Vec<Owner>,
        tasks: Vec<serde_json::Value>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Owner {
        id: String,
        session_id: String,
    }
    let legacy: Legacy = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    let mut catalog = Catalog::default();
    for mut value in legacy.tasks {
        if let Some(owner) = legacy.bots.iter().find(|b| value["botId"] == b.id) {
            value["sessionId"] = serde_json::json!(owner.session_id);
            catalog
                .tasks
                .push(serde_json::from_value(value).map_err(|e| e.to_string())?);
        }
    }
    save(&path, &catalog)?;
    Ok(catalog)
}

fn save(path: &Path, catalog: &Catalog) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(catalog).map_err(|e| e.to_string())?;
    crate::core::tools::file_io::atomic_write(path, bytes).map_err(|e| e.to_string())
}
fn with_catalog<T>(persist: bool, f: impl FnOnce(&mut Catalog) -> T) -> Result<T, String> {
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(not(test))]
    let dir = crate::core::tools::memory::user_data_dir();
    #[cfg(test)]
    let dir = {
        static TEST_DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
        TEST_DIR
            .get_or_init(|| {
                std::env::temp_dir().join(format!("anya-schedule-test-{}", Uuid::new_v4()))
            })
            .clone()
    };
    let mut catalog = load(&dir)?;
    // Preserve the last known result from catalogs written before daily history.
    for task in &mut catalog.tasks {
        if let Some(at_ms) = task.last_run_ms {
            if matches!(task.last_status.as_str(), "done" | "error") {
                task.day_runs
                    .entry(millis_to_local(at_ms).date_naive())
                    .or_insert(DayRun {
                        at_ms,
                        ok: task.last_status == "done",
                    });
            }
        }
    }
    let result = f(&mut catalog);
    if persist {
        save(&dir.join("schedules.json"), &catalog)?;
    }
    Ok(result)
}
use crate::core::chat::conversation_manager::ConversationManager;

pub fn all_tasks() -> Result<Vec<ScheduledTask>, String> {
    with_catalog(false, |c| c.tasks.clone())
}

pub fn migrate_chats(chats: &ConversationManager) -> Result<(), String> {
    if !all_tasks()?.iter().any(|t| t.source_session_id.is_empty()) {
        return Ok(());
    }
    with_catalog(true, |c| -> Result<(), String> {
        for t in c
            .tasks
            .iter_mut()
            .filter(|t| t.source_session_id.is_empty())
        {
            let target = format!("session-task-{}", t.id);
            chats.create_schedule_chat(&target, &t.title, &t.session_id, None)?;
            t.source_session_id = std::mem::replace(&mut t.session_id, target);
        }
        Ok(())
    })?
}

pub fn list_tasks(session_id: &str) -> Result<Vec<ScheduledTask>, String> {
    with_catalog(false, |c| {
        c.tasks
            .iter()
            .filter(|t| t.session_id == session_id || t.source_session_id == session_id)
            .cloned()
            .collect()
    })
}
pub fn runnable_tasks(now: i64) -> Result<Vec<ScheduledTask>, String> {
    with_catalog(false, |c| {
        c.tasks
            .iter()
            .filter(|t| t.enabled && t.next_run_ms <= now || t.running_message_id.is_some())
            .cloned()
            .collect()
    })
}
pub fn create_task(
    chats: &ConversationManager,
    session_id: &str,
    title: String,
    instruction: String,
    spec: ScheduleSpec,
) -> Result<ScheduledTask, String> {
    validate_spec(&spec)?;
    let title = clean_name(&title)?;
    let instruction = instruction.trim().to_string();
    if instruction.is_empty() {
        return Err("instruction is required".into());
    }
    let now = now_ms();
    let id = Uuid::new_v4().to_string();
    let target = format!("session-task-{id}");
    let next_run_ms = next_run_after(&spec, now)?;
    if next_run_ms <= now {
        return Err("Choose a future run time".into());
    }
    let task = ScheduledTask {
        source_session_id: if session_id.is_empty() {
            target.clone()
        } else {
            session_id.into()
        },
        session_id: target,
        id,
        title,
        instruction: truncate_chars(&instruction, 8_000),
        next_run_ms,
        skipped_dates: Default::default(),
        day_runs: Default::default(),
        pauses: Vec::new(),
        spec,
        enabled: true,
        last_run_ms: None,
        running_message_id: None,
        last_status: "idle".into(),
        last_result: String::new(),
        created_at: now,
    };
    let created = task.clone();
    let mut inserted_chat = false;
    let result = with_catalog(true, |catalog| -> Result<(), String> {
        chats.create_schedule_chat(
            &task.session_id,
            &task.title,
            session_id,
            Some(task.introduction()),
        )?;
        inserted_chat = true;
        catalog.tasks.push(task);
        Ok(())
    });
    if result.is_err() && inserted_chat {
        chats.delete_session(&created.session_id);
    }
    result??;
    Ok(created)
}

pub fn edit_schedule(
    session_id: &str,
    id: &str,
    delete: bool,
    title: Option<&str>,
    prompt: Option<&str>,
    active: Option<bool>,
    spec: Option<ScheduleSpec>,
) -> Result<Option<ScheduledTask>, String> {
    let updated = with_catalog(true, |catalog| -> Result<_, String> {
        let index = catalog
            .tasks
            .iter()
            .position(|task| {
                (task.session_id == session_id || task.source_session_id == session_id)
                    && task.id == id
            })
            .ok_or_else(|| "Schedule not found for this conversation".to_string())?;
        if delete {
            catalog.tasks.remove(index);
            return Ok(None);
        }
        if title.is_none() && prompt.is_none() && active.is_none() && spec.is_none() {
            return Err("Pass title, prompt or active to update a schedule".into());
        }
        let mut task = catalog.tasks[index].clone();
        if let Some(title) = title {
            if title.chars().count() > 80 {
                return Err("Title exceeds 80 characters".into());
            }
            task.title = clean_name(title)?;
        }
        if let Some(prompt) = prompt {
            if prompt.trim().is_empty() || prompt.chars().count() > 8000 {
                return Err("Prompt must contain 1–8000 characters".into());
            }
            task.instruction = prompt.trim().into();
        }
        let now = now_ms();
        let schedule_changed =
            spec.is_some() || active.is_some_and(|enabled| enabled != task.enabled);
        if let Some(spec) = spec {
            validate_spec(&spec)?;
            let next = next_run_after(&spec, now)?;
            if next <= now {
                return Err("Choose a future run time".into());
            }
            task.spec = spec;
            task.next_run_ms = next;
        }
        if let Some(active) = active {
            if active && task.next_run_ms <= now {
                task.next_run_ms = next_run_after(&task.spec, now)?;
                if task.next_run_ms <= now {
                    return Err("Schedule has no future occurrence".into());
                }
            }
            task.enabled = active;
            if task.last_status == "dispatching" {
                task.last_status = "updated".into();
            }
        }
        if schedule_changed {
            if let Some(pause) = task.pauses.last_mut().filter(|p| p.end_ms.is_none()) {
                pause.end_ms = Some(now);
            }
            if !task.enabled {
                task.pauses.push(PausedSchedule {
                    start_ms: now,
                    end_ms: None,
                    next_run_ms: task.next_run_ms,
                    spec: task.spec.clone(),
                });
            }
        }
        catalog.tasks[index] = task.clone();
        Ok(Some(task))
    })??;

    Ok(updated)
}

pub fn set_day_skipped(
    session: &str,
    id: &str,
    date: chrono::NaiveDate,
    skipped: bool,
) -> Result<(), String> {
    if date < chrono::Local::now().date_naive() {
        return Err("Choose today or a future date".into());
    }
    with_catalog(true, |c| {
        let task = c
            .tasks
            .iter_mut()
            .find(|t| t.session_id == session && t.id == id)
            .ok_or_else(|| "Task no longer exists".to_string())?;
        if skipped {
            task.skipped_dates.insert(date);
        } else {
            task.skipped_dates.remove(&date);
        }
        Ok(())
    })?
}

// Reserve this occurrence before starting any asynchronous work. A deleted or
// paused task from an earlier scan cannot be dispatched. A later edit applies
// to the next occurrence.
pub fn claim(snapshot: &ScheduledTask, now: i64) -> Result<bool, String> {
    with_catalog(true, |c| {
        let Some(task) = c.tasks.iter_mut().find(|t| *t == snapshot) else {
            return Ok(false);
        };
        if !task.enabled || task.next_run_ms > now || task.running_message_id.is_some() {
            return Ok(false);
        }
        if task.skips(task.next_run_ms) || task.skips(now) {
            let after = if task.skips(now) {
                now
            } else {
                task.next_run_ms
            };
            match task.spec {
                ScheduleSpec::Once { .. } => task.enabled = false,
                ScheduleSpec::Interval { every_minutes } => {
                    let step = i64::from(every_minutes) * 60_000;
                    task.next_run_ms += ((after - task.next_run_ms) / step + 1) * step;
                }
                _ => task.next_run_ms = next_run_after(&task.spec, after)?,
            }
            return Ok(false);
        }
        task.last_run_ms = Some(now);
        task.last_status = "dispatching".into();
        match &task.spec {
            ScheduleSpec::Once { .. } => task.enabled = false,
            spec => task.next_run_ms = next_run_after(spec, now)?,
        }
        Ok(true)
    })?
}

pub fn record_delivery(id: &str, message_id: &str) -> Result<(), String> {
    with_catalog(true, |c| {
        if let Some(t) = c.tasks.iter_mut().find(|t| t.id == id) {
            t.running_message_id = Some(message_id.into());
            t.last_status = "running".into();
        }
    })
}

pub fn retry_delivery(id: &str, error: &str) -> Result<(), String> {
    with_catalog(true, |c| {
        if let Some(t) = c
            .tasks
            .iter_mut()
            .find(|t| t.id == id && t.last_status == "dispatching")
        {
            t.enabled = true;
            t.next_run_ms = now_ms() + 120_000;
            t.last_status = "waiting".into();
            t.last_result = truncate_chars(error, 2000);
        }
    })
}

pub fn finish(id: &str, message_id: &str, result: &str, ok: bool) -> Result<(), String> {
    with_catalog(true, |c| {
        if let Some(t) = c
            .tasks
            .iter_mut()
            .find(|t| t.id == id && t.running_message_id.as_deref() == Some(message_id))
        {
            t.running_message_id = None;
            t.last_status = if ok { "done" } else { "error" }.into();
            t.last_result = truncate_chars(result, 2000);
            if let Some(at_ms) = t.last_run_ms {
                t.day_runs
                    .insert(millis_to_local(at_ms).date_naive(), DayRun { at_ms, ok });
            }
        }
    })
}

pub fn remove_sessions(session: Option<&str>) -> Result<(), String> {
    with_catalog(true, |c| {
        c.tasks
            .retain(|t| session.is_some_and(|s| s != t.session_id))
    })
}

fn clean_name(value: &str) -> Result<String, String> {
    let name = value.trim();
    if name.is_empty() {
        return Err("name is required".into());
    }
    Ok(truncate_chars(name, 80))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_tasks_follow_their_original_session_only_once() {
        let dir = std::env::temp_dir().join(format!("anya-schedule-migration-{}", Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        let legacy = serde_json::json!({"bots":[{"id":"old-id","sessionId":"original-chat"}],"tasks":[{
            "id":"task","botId":"old-id","title":"Report","instruction":"Review changes",
            "spec":{"type":"daily","time":"09:00"},"enabled":true,"nextRunMs":42,
            "lastRunMs":null,"lastStatus":"idle","lastResult":"","createdAt":21
        }]});
        fs::write(dir.join("bots.json"), legacy.to_string()).unwrap();
        let mut catalog = load(&dir).unwrap();
        assert_eq!(catalog.tasks[0].session_id, "original-chat");
        assert_eq!(catalog.tasks[0].next_run_ms, 42);
        catalog.tasks.clear();
        save(&dir.join("schedules.json"), &catalog).unwrap();
        assert!(load(&dir).unwrap().tasks.is_empty());
    }

    #[test]
    fn skipped_day_is_persistent_reversible_and_blocks_delivery() {
        let owner = Uuid::new_v4().to_string();
        let chats = ConversationManager::new(std::env::temp_dir().join(format!("{owner}.db")));
        let task = create_task(
            &chats,
            &owner,
            "Test".into(),
            "Report".into(),
            ScheduleSpec::Daily {
                time: "09:00".into(),
            },
        )
        .unwrap();
        let day = super::super::model::millis_to_local(task.next_run_ms).date_naive();
        let set = |skip| {
            set_day_skipped(&task.session_id, &task.id, day, skip).unwrap();
            list_tasks(&owner).unwrap().remove(0)
        };
        let skipped = set(true);
        let next = skipped.next_enabled_run().unwrap().unwrap();
        assert!(next > task.next_run_ms);
        assert_eq!(
            set(false).next_enabled_run().unwrap(),
            Some(task.next_run_ms)
        );
        let skipped = set(true);
        assert!(!claim(&task, task.next_run_ms).unwrap());
        assert!(!claim(&skipped, task.next_run_ms).unwrap());
        let following = list_tasks(&owner).unwrap().remove(0);
        assert_eq!(following.next_run_ms, next);
        assert!(claim(&following, next).unwrap());
    }

    #[test]
    fn due_occurrence_and_result_are_matched_to_one_task() {
        let owner = Uuid::new_v4().to_string();
        let db = std::env::temp_dir().join(format!("{}.db", Uuid::new_v4()));
        let chats = ConversationManager::new(db);
        let at_ms = now_ms() + 60_000;
        let task = create_task(
            &chats,
            &owner,
            "Report".into(),
            "Review changes".into(),
            ScheduleSpec::Once { at_ms },
        )
        .unwrap();
        let due = runnable_tasks(at_ms)
            .unwrap()
            .into_iter()
            .find(|t| t.id == task.id)
            .unwrap();
        assert_ne!(due.session_id, owner);
        assert_eq!(due.source_session_id, owner);
        assert!(claim(&due, at_ms).unwrap());
        assert!(!claim(&due, at_ms).unwrap());
        record_delivery(&due.id, "scheduled-reply").unwrap();
        finish(&due.id, "ordinary-reply", "wrong", true).unwrap();
        assert_eq!(list_tasks(&owner).unwrap()[0].last_status, "running");
        finish(&due.id, "scheduled-reply", "report ready", true).unwrap();
        let task = list_tasks(&owner).unwrap().remove(0);
        assert_eq!(task.last_result, "report ready");
        assert_eq!(
            task.day_runs[&millis_to_local(at_ms).date_naive()],
            DayRun { at_ms, ok: true }
        );
        assert!(!task.enabled);
        assert!(task.running_message_id.is_none());
    }
}
