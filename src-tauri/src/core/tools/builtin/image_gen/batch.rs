use super::*;
use crate::core::tools::image_mode::ImageModeOptions;
use crate::models::settings::AppSettings;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, LazyLock, Mutex,
};

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Job {
    prompt: String,
    size: String,
    quality: String,
    n: u8,
    status: String,
    #[serde(default)]
    image: Option<Value>,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    notes: Vec<String>,
}
impl Job {
    pub(super) fn request(&self, model: &str, reference_images: Vec<Vec<u8>>) -> ImageGenRequest {
        ImageGenRequest {
            prompt: self.prompt.clone(),
            size: self.size.clone(),
            quality: self.quality.clone(),
            model: model.into(),
            reference_images,
            mask: None,
            n: self.n,
        }
    }
}

pub(super) fn jobs(
    args: &Value,
    options: Option<&ImageModeOptions>,
) -> Result<Vec<Job>, ToolError> {
    let batch = args.get("prompts").is_some();
    let items = if batch {
        args["prompts"]
            .as_array()
            .filter(|v| (1..=10).contains(&v.len()))
            .ok_or_else(|| ToolError::new("prompts requires 1-10 entries"))?
            .as_slice()
    } else {
        std::slice::from_ref(args)
    };
    let size = options
        .map(|o| o.size.as_str())
        .or(args["size"].as_str())
        .unwrap_or("1024x1024");
    let quality = options
        .map(|o| o.quality.as_str())
        .or(args["quality"].as_str())
        .unwrap_or("auto");
    let n = if batch {
        1
    } else {
        normalize_count(
            options
                .map(|o| o.n as u64)
                .or(args["n"].as_u64())
                .unwrap_or(1),
        )
    };
    items.iter().enumerate().map(|(i,item)|{
 let mut prompt=item["prompt"].as_str().or(item.as_str()).map(str::trim).filter(|v|!v.is_empty()).ok_or_else(||ToolError::new(format!("prompt {} is required",i+1)))?.to_owned();
 for style in [args["style"].as_str(),options.map(|o|o.style_prompt.as_str())].into_iter().flatten().map(str::trim){
 if !style.is_empty() && !prompt.to_ascii_lowercase().contains(&style.to_ascii_lowercase()){
 prompt=format!("{style}\n\nSubject and scene (keep this content; do not override the style above):\n{prompt}");
 }
 }
 Ok(Job{prompt,size:normalize_size(if batch{item["size"].as_str().unwrap_or(size)}else{size}),quality:normalize_quality(quality),n,status:"queued".into(),image:None,error:None,notes:vec![]})
 }).collect()
}

#[derive(Clone, Serialize, Deserialize)]
struct Batch {
    message_id: String,
    model: String,
    refs: Vec<String>,
    jobs: Vec<Job>,
}
impl Batch {
    fn output(&self) -> String {
        let images: Vec<_> = self.jobs.iter().filter_map(|j| j.image.as_ref()).collect();
        let mut lines=vec![format!("Image batch: {}/{} saved. Report failures or cancellations. Do not regenerate or repeat paths or markdown.",images.len(),self.jobs.len())];
        for (i, j) in self.jobs.iter().enumerate() {
            lines.push(format!(
                "{}: {} {}",
                i + 1,
                j.status,
                j.error.as_deref().unwrap_or_default()
            ));
            lines.extend(j.notes.clone());
        }
        let data = json!({"version":2,"model":self.model,"images":images,"batch":self});
        lines.push(format!(
            "```anya-images\n{}\n```",
            data.to_string().replace("```", "\\u0060\\u0060\\u0060")
        ));
        lines.join("\n")
    }
}

type Shared = Arc<Mutex<Batch>>;
static LIVE: LazyLock<Mutex<HashMap<String, Shared>>> = LazyLock::new(Default::default);
struct Registration(String);
impl Drop for Registration {
    fn drop(&mut self) {
        LIVE.lock().unwrap().remove(&self.0);
    }
}
fn register(id: String, state: &Shared) -> Result<Registration, String> {
    let mut map = LIVE.lock().unwrap();
    if map.contains_key(&id) {
        return Err("Batch already active".into());
    }
    map.insert(id.clone(), state.clone());
    Ok(Registration(id))
}
#[tauri::command]
pub(crate) fn image_batch_state(activity_id: String, cancel: Option<usize>) -> Option<Value> {
    let state = LIVE.lock().unwrap().get(&activity_id)?.clone();
    let mut batch = state.lock().unwrap();
    if let Some(j) = cancel.and_then(|i| batch.jobs.get_mut(i)) {
        if matches!(j.status.as_str(), "queued" | "running") {
            j.status = "cancelled".into();
        }
    }
    Some(json!(batch.jobs))
}

fn process(
    state: &Shared,
    stop: impl Fn() -> bool + Sync,
    generate: impl Fn(&Job, &dyn Fn() -> bool) -> Result<(Vec<String>, Value), String> + Sync,
) {
    let next = AtomicUsize::new(0);
    let count = state.lock().unwrap().jobs.len();
    std::thread::scope(|scope| {
        for _ in 0..count.min(3) {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= count {
                    break;
                }
                let job = {
                    let mut b = state.lock().unwrap();
                    let j = &mut b.jobs[i];
                    if j.status != "queued" {
                        continue;
                    }
                    if stop() {
                        j.status = "cancelled".into();
                        continue;
                    }
                    j.status = "running".into();
                    j.clone()
                };
                let cancelled = || stop() || state.lock().unwrap().jobs[i].status == "cancelled";
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    generate(&job, &cancelled)
                }))
                .unwrap_or_else(|_| Err("Image worker failed".into()));
                let mut b = state.lock().unwrap();
                let j = &mut b.jobs[i];
                if stop() || j.status == "cancelled" {
                    j.status = "cancelled".into();
                    continue;
                }
                match result {
                    Ok((notes, image)) => {
                        j.notes = notes;
                        j.image = Some(image);
                        j.status = "done".into();
                    }
                    Err(e) => {
                        j.error = Some(truncate_chars(&e, 500).to_string());
                        j.status = "error".into();
                    }
                }
            });
        }
    });
}

fn execute(
    state: &Shared,
    app: &tauri::AppHandle,
    ctx: Option<&ToolContext>,
    settings: &AppSettings,
    refs: &[Vec<u8>],
) {
    let model = state.lock().unwrap().model.clone();
    process(
        state,
        || ctx.is_some_and(ToolContext::is_cancelled),
        |job, cancelled| {
            let request = job.request(&model, refs.to_vec());
            let mut images = crate::core::ai::image_gen::generate_one_cancellable(
                settings, &request, cancelled,
            )?;
            if cancelled() {
                return Err("Cancelled".into());
            }
            images.truncate(1);
            let (mut lines, data) =
                save_images(app, ctx, &request, images).map_err(|e| e.to_string())?;
            lines.pop();
            Ok((lines, data["images"][0].clone()))
        },
    );
}

pub(super) fn run(
    ctx: &ToolContext,
    jobs: Vec<Job>,
    model: String,
    refs: Vec<Vec<u8>>,
    settings: AppSettings,
) -> Result<String, ToolError> {
    let app = ctx.app_handle.as_ref().unwrap();
    let mut keys = vec![];
    if !refs.is_empty() {
        let dir = durable_output_dir(app)?.join("references");
        std::fs::create_dir_all(&dir).map_err(|e| ToolError::new(e.to_string()))?;
        for bytes in &refs {
            let key = uuid::Uuid::new_v4().to_string();
            std::fs::write(dir.join(&key), bytes).map_err(|e| ToolError::new(e.to_string()))?;
            keys.push(key);
        }
    }
    let state = Arc::new(Mutex::new(Batch {
        message_id: ctx.assistant_message_id.clone(),
        model,
        refs: keys,
        jobs,
    }));
    let _guard = register(
        ctx.parent_activity_id
            .clone()
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
        &state,
    )
    .map_err(ToolError::new)?;
    execute(&state, app, Some(ctx), &settings, &refs);
    let output = state.lock().unwrap().output();
    Ok(output)
}

#[tauri::command]
pub(crate) async fn retry_batch_image(
    app: tauri::AppHandle,
    message_id: String,
    activity_id: String,
    index: usize,
) -> Result<(String, String), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let conversation = app
            .state::<crate::app_state::AppState>()
            .core
            .chat()
            .conversation()
            .clone();
        let (sid, message) = conversation
            .find_message(&message_id)
            .map_err(|e| e.to_string())?;
        let mut activity = message
            .tool_activities
            .unwrap_or_default()
            .into_iter()
            .find(|a| {
                a.id == activity_id && a.tool_name == "generate_image" && a.status != "running"
            })
            .ok_or("Image activity unavailable")?;
        let raw = activity
            .result
            .as_deref()
            .and_then(|s| s.rsplit_once("```anya-images\n"))
            .and_then(|(_, s)| s.strip_suffix("\n```"))
            .ok_or("Missing image batch")?;
        let data: Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        let mut batch: Batch =
            serde_json::from_value(data["batch"].clone()).map_err(|e| e.to_string())?;
        let job = batch.jobs.get_mut(index).ok_or("Unknown image")?;
        job.status = "queued".into();
        job.error = None;
        let dir = durable_output_dir(&app)
            .map_err(|e| e.to_string())?
            .join("references");
        let refs = batch
            .refs
            .iter()
            .map(|s| {
                let key = uuid::Uuid::parse_str(s).map_err(|e| e.to_string())?;
                std::fs::read(dir.join(key.to_string())).map_err(|e| e.to_string())
            })
            .collect::<Result<Vec<_>, String>>()?;
        let state = Arc::new(Mutex::new(batch));
        let _guard = register(activity_id, &state)?;
        let settings = settings_store::get_settings(&app)?;
        execute(&state, &app, None, &settings, &refs);
        let b = state.lock().unwrap();
        let output = b.output();
        activity.result = Some(output.clone());
        activity.success = b.jobs.iter().any(|j| j.image.is_some());
        activity.status = if activity.success { "done" } else { "error" }.into();
        conversation
            .upsert_tool_activity(&sid, &message_id, activity)
            .ok_or("Conversation unavailable")?;
        Ok((sid, output))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prompt_limits_and_toolbar_defaults() {
        let opt = ImageModeOptions {
            size: "1024x1536".into(),
            n: 4,
            quality: "high".into(),
            style_prompt: "ink".into(),
            reference_images: vec![],
        };
        let list=jobs(&json!({"prompts":[{"prompt":"cat"},{"prompt":"dog","size":"1536x1024"}],"style":"pastel"}),Some(&opt)).unwrap();
        assert_eq!(list[0].size, "1024x1536");
        assert_eq!(list[1].size, "1536x1024");
        assert!(list
            .iter()
            .all(|j| j.n == 1 && j.prompt.contains("ink") && j.prompt.contains("pastel")));
        assert_eq!(jobs(&json!({"prompt":"cat"}), Some(&opt)).unwrap()[0].n, 4);
        for invalid in [json!([]), json!(["a", " "]), json!(vec!["cat"; 11])] {
            assert!(jobs(&json!({"prompts":invalid}), None).is_err());
        }
    }
    #[test]
    fn queue_is_bounded_and_keeps_order_and_partial_success() {
        let jobs = jobs(&json!({"prompts":["0","1","2","3","4","5"]}), None).unwrap();
        let state = Arc::new(Mutex::new(Batch {
            jobs,
            message_id: "m".into(),
            model: "model".into(),
            refs: vec![],
        }));
        let id = uuid::Uuid::new_v4().to_string();
        let _reg = register(id.clone(), &state).unwrap();
        let barrier = std::sync::Barrier::new(3);
        let active = AtomicUsize::new(0);
        let peak = AtomicUsize::new(0);
        image_batch_state(id.clone(), Some(5));
        process(
            &state,
            || false,
            |job, cancelled| {
                let i = job.prompt.parse::<usize>().unwrap();
                peak.fetch_max(active.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                if i < 3 {
                    barrier.wait();
                }
                if i == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(30));
                }
                if i == 2 {
                    image_batch_state(id.clone(), Some(i));
                    assert!(cancelled());
                }
                active.fetch_sub(1, Ordering::SeqCst);
                if i == 1 {
                    return Err("failed".into());
                }
                Ok((vec![], json!({"path":i})))
            },
        );
        assert_eq!(peak.load(Ordering::SeqCst), 3);
        let b = state.lock().unwrap();
        assert_eq!(
            b.jobs.iter().map(|j| j.status.as_str()).collect::<Vec<_>>(),
            ["done", "error", "cancelled", "done", "done", "cancelled"]
        );
        assert!(b.output().starts_with("Image batch: 3/6"));
        assert_eq!(b.jobs[4].image.as_ref().unwrap()["path"], 4);
    }
}
