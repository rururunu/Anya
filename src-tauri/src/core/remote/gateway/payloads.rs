use serde_json::json;
use tauri::AppHandle;
use tauri::Manager;

use crate::app_state::AppState;

pub(super) async fn list_remote_models_payload(app: &AppHandle) -> serde_json::Value {
    let settings = crate::services::settings_store::get_settings(app).ok();
    let models = match crate::commands::chat::list_chat_models(app.clone()).await {
        Ok(models) => models,
        Err(_) => Vec::new(),
    };
    let catalog = remote_provider_catalog(settings.as_ref(), &models);
    let enriched: Vec<serde_json::Value> = models
        .into_iter()
        .filter_map(|model| {
            let provider = model.provider.clone();
            let mut value = serde_json::to_value(model).ok()?;
            if let Some(meta) = catalog.get(&provider) {
                if let Some(obj) = value.as_object_mut() {
                    obj.insert("providerName".into(), json!(meta.name));
                    if let Some(preset) = meta.preset_id.as_ref() {
                        obj.insert("providerPresetId".into(), json!(preset));
                    }
                    if let Some(favicon) = meta.favicon_url.as_ref() {
                        obj.insert("providerFaviconUrl".into(), json!(favicon));
                    }
                }
            }
            Some(value)
        })
        .collect();
    json!({
        "models": enriched,
        "providers": catalog.values().collect::<Vec<_>>(),
        "defaults": settings.as_ref().map(crate::core::remote::desktop_defaults_payload),
    })
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoteProviderMeta {
    id: String,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    preset_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    favicon_url: Option<String>,
}

fn remote_provider_catalog(
    settings: Option<&crate::models::settings::AppSettings>,
    models: &[crate::models::chat::ChatModelInfo],
) -> std::collections::BTreeMap<String, RemoteProviderMeta> {
    let mut catalog = std::collections::BTreeMap::new();
    let custom = settings
        .map(|item| item.custom_providers.as_slice())
        .unwrap_or(&[]);
    for model in models {
        let key = model.provider.trim();
        if key.is_empty() || catalog.contains_key(key) {
            continue;
        }
        catalog.insert(key.to_string(), remote_provider_meta(key, custom));
    }
    catalog
}

fn remote_provider_meta(
    provider_id: &str,
    custom_providers: &[crate::models::settings::CustomProviderConfig],
) -> RemoteProviderMeta {
    let custom = custom_providers.iter().find(|item| item.id == provider_id);
    RemoteProviderMeta {
        id: provider_id.to_string(),
        name: remote_provider_display_name(provider_id, custom),
        preset_id: custom
            .and_then(|item| item.preset_id.as_ref())
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .or_else(|| match provider_id {
                "deepseek" => Some(provider_id.to_string()),
                _ => None,
            }),
        favicon_url: custom
            .and_then(|item| {
                favicon_url_for_base(
                    item.website_url
                        .as_deref()
                        .filter(|url| !url.trim().is_empty())
                        .unwrap_or(&item.base_url),
                )
            })
            .filter(|_| provider_id != "deepseek"),
    }
}

fn remote_provider_display_name(
    provider_id: &str,
    custom: Option<&crate::models::settings::CustomProviderConfig>,
) -> String {
    if provider_id == "deepseek" {
        return "DeepSeek".into();
    }
    if let Some(name) = custom
        .map(|item| item.name.trim())
        .filter(|name| !name.is_empty())
    {
        return name.to_string();
    }
    let preset = custom
        .and_then(|item| item.preset_id.as_deref())
        .unwrap_or("")
        .trim();
    match if preset.is_empty() {
        provider_id
    } else {
        preset
    } {
        "mimo" => "小米 MiMo".into(),
        "zhipu" | "glm" => "智谱 GLM".into(),
        "volcengine" => "火山方舟".into(),
        "minimax" => "MiniMax".into(),
        "kimi" | "moonshot" => "Kimi".into(),
        "openai" => "OpenAI".into(),
        "claude" | "anthropic" => "Claude".into(),
        "grok" | "xai" => "Grok".into(),
        "qwen" => "通义千问".into(),
        other => other
            .split(|ch: char| ch == '-' || ch == '_' || ch.is_whitespace())
            .filter(|part| !part.is_empty())
            .map(|part| {
                let mut chars = part.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}

fn favicon_url_for_base(base_url: &str) -> Option<String> {
    let trimmed = base_url.trim();
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))?;
    let host = rest
        .split('/')
        .next()?
        .split(':')
        .next()?
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']');
    if host.is_empty() {
        return None;
    }
    Some(format!(
        "https://www.google.com/s2/favicons?sz=64&domain={host}"
    ))
}

/// Image-mode choices for Companion: current selection, every configured image provider's
/// enabled models, and the user's custom style templates (prompt only; example images stay
/// on the desktop and are resolved from `styleId` at send time).
pub(super) fn image_gen_options_payload(
    settings: &crate::models::settings::AppSettings,
) -> serde_json::Value {
    let choices: Vec<serde_json::Value> = settings
        .image_providers
        .iter()
        .flat_map(|provider| {
            let disabled: std::collections::HashSet<&str> = provider
                .disabled_models
                .split([',', '\n'])
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .collect();
            let name = if provider.name.trim().is_empty() {
                provider.id.clone()
            } else {
                provider.name.trim().to_string()
            };
            provider
                .models
                .split([',', '\n'])
                .map(str::trim)
                .filter(|id| !id.is_empty() && !disabled.contains(id))
                .map(|id| {
                    json!({
                        "provider": provider.id,
                        "providerName": name,
                        "model": id,
                    })
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let styles: Vec<serde_json::Value> = settings
        .image_style_templates
        .iter()
        .map(|template| {
            json!({
                "id": template.id,
                "name": template.name,
                "prompt": template.prompt,
                "hasExampleImage": template.example_image.is_some(),
            })
        })
        .collect();
    json!({
        "model": settings.image_model,
        "provider": settings.image_model_provider,
        "choices": choices,
        "styles": styles,
    })
}

/// Whether a history payload carries each turn's execution process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HistoryDetail {
    /// Text boundaries and image results for the mobile reply-only transcript.
    Reply { include_progress: bool },
    /// Final answer and summary chips only; the execution process is fetched on expand.
    Light,
    /// Everything the desktop renders.
    Full,
}

impl HistoryDetail {
    /// Keep the full response for companions that omit the detail level.
    fn parse(raw: Option<&str>, include_progress: bool) -> Self {
        match raw.map(str::trim) {
            Some(value) if value.eq_ignore_ascii_case("reply") => Self::Reply { include_progress },
            Some(value) if value.eq_ignore_ascii_case("light") => Self::Light,
            _ => Self::Full,
        }
    }
}

pub(super) async fn session_history(
    app: &AppHandle,
    session_id: &str,
    detail: Option<&str>,
    include_progress: bool,
    limit: Option<usize>,
    before_message_id: Option<&str>,
    known_revisions: Option<std::collections::HashMap<String, String>>,
) -> Result<serde_json::Value, String> {
    let detail = HistoryDetail::parse(detail, include_progress);
    let Some(state) = app.try_state::<AppState>() else {
        return Err("app not ready".into());
    };
    // Companion renders the same turn footer as the desktop ("已处理 12 s"), which
    // needs the persisted completion time — the runtime message does not carry it.
    let completed_at = crate::core::chat::db::load_message_completed_at(
        &state.core.chat().conversation().db_pool(),
        session_id,
    )
    .await
    .unwrap_or_default();
    let cache_usages: Vec<serde_json::Value> = crate::core::chat::db::load_message_cache_usages(
        &state.core.chat().conversation().db_pool(),
        session_id,
    )
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|usage| {
        json!({
            "messageId": usage.message_id,
            "inputTokens": usage.input_tokens,
            "cacheReadTokens": usage.cache_read_tokens,
        })
    })
    .collect();
    // Rewind points: one per user turn that ran with a workspace snapshot.
    let checkpoints: Vec<serde_json::Value> = crate::core::checkpoint::shared_checkpoint_store()
        .list(session_id)
        .unwrap_or_default()
        .into_iter()
        .map(|checkpoint| {
            json!({
                "turn": checkpoint.turn,
                "timeEpochMs": checkpoint.time,
                "prompt": checkpoint.prompt,
                "userMessageId": checkpoint.user_message_id,
                "fileCount": checkpoint.files.len(),
            })
        })
        .collect();
    match state.core.chat().conversation().companion_history_page(
        session_id,
        before_message_id,
        limit,
    ) {
        Ok((visible, has_more)) => {
            let mapped: Vec<serde_json::Value> = visible
                .into_iter()
                .map(|message| {
                    let completed = completed_at.get(&message.id).copied();
                    remote_chat_message(message, completed, detail)
                })
                .collect();
            let mut response = json!({
                "sessionId": session_id,
                "hasMore": has_more,
                "planModeActive": crate::core::tools::plan_mode::shared_plan_mode_store()
                    .is_active(session_id),
                "messageCacheUsages": cache_usages,
                "checkpoints": checkpoints,
            });
            if matches!(
                detail,
                HistoryDetail::Reply {
                    include_progress: true
                }
            ) {
                response["includesProgress"] = true.into();
            }
            if let Some(known) = known_revisions {
                if limit.is_some() {
                    response["pageIds"] = mapped
                        .iter()
                        .map(|message| message["id"].clone())
                        .collect::<Vec<_>>()
                        .into();
                }
                let (mut changed, removed) = history_delta(mapped, known);
                // Return the newest changes first. The next request acknowledges this batch.
                const MAX_CHANGED_MESSAGES: usize = 100;
                if limit.is_none() && changed.len() > MAX_CHANGED_MESSAGES {
                    changed.drain(..changed.len() - MAX_CHANGED_MESSAGES);
                    response["hasMore"] = true.into();
                }
                response["messages"] = changed.into();
                response["removedIds"] = removed.into();
            } else {
                response["messages"] = mapped.into();
            }
            Ok(response)
        }
        Err(error) => Err(error.to_string()),
    }
}

// Hash the exact history representation sent to this client, including same-ID edits.
fn history_delta(
    messages: Vec<serde_json::Value>,
    mut known: std::collections::HashMap<String, String>,
) -> (Vec<serde_json::Value>, Vec<String>) {
    use sha2::{Digest, Sha256};
    let mut changed = Vec::new();
    for mut message in messages {
        let id = message["id"]
            .as_str()
            .expect("mapped history row has an id");
        let mut digest = Sha256::new();
        serde_json::to_writer(&mut digest, &message).expect("JSON value is serializable");
        let revision = format!("{:x}", digest.finalize());
        if known.remove(id).as_ref() != Some(&revision) {
            message["historyRevision"] = revision.into();
            changed.push(message);
        }
    }
    (changed, known.into_keys().collect())
}

#[cfg(test)]
mod history_delta_tests {
    use super::*;

    #[test]
    fn reply_history_negotiates_progress_without_sending_private_reasoning() {
        use crate::core::chat::conversation_manager::create_message;
        use crate::core::runtime::{MessageStatus, Role, WorkTimelineItem};

        let mut message = create_message(
            "session",
            Role::Assistant,
            "Answer".into(),
            MessageStatus::Done,
        );
        message.reasoning = Some("private reasoning".into());
        message.work_timeline = Some(vec![
            WorkTimelineItem::Progress {
                id: "p".into(),
                content: "Checking the file".into(),
            },
            WorkTimelineItem::Content {
                id: "c".into(),
                content: "One moment".into(),
            },
            WorkTimelineItem::Reasoning {
                id: "r".into(),
                content: "private reasoning".into(),
            },
            WorkTimelineItem::Tool {
                id: "t".into(),
                tool_activity_id: "read".into(),
            },
            WorkTimelineItem::Content {
                id: "a".into(),
                content: "Answer".into(),
            },
        ]);
        let mut known = std::collections::HashMap::new();
        for (include_progress, expected) in [
            (false, vec!["c", "t", "a"]),
            (true, vec!["p", "c", "t", "a"]),
        ] {
            let row = remote_chat_message(
                message.clone(),
                None,
                HistoryDetail::Reply { include_progress },
            );
            let timeline = row["workTimeline"].as_array().unwrap();
            assert_eq!(
                timeline
                    .iter()
                    .map(|i| i["id"].as_str().unwrap())
                    .collect::<Vec<_>>(),
                expected
            );
            assert!(row["reasoning"].is_null());
            // A phone with an older cached row receives the additional note on its next sync.
            let (changed, _) = history_delta(vec![row], known);
            assert_eq!(changed.len(), 1);
            known = std::collections::HashMap::from([(
                message.id.clone(),
                changed[0]["historyRevision"].as_str().unwrap().to_owned(),
            )]);
        }
    }

    #[test]
    fn sends_only_appended_edited_and_removed_messages() {
        let old = vec![
            json!({"id":"1","content":"same"}),
            json!({"id":"2","content":"old"}),
            json!({"id":"3"}),
        ];
        let (first, _) = history_delta(old.clone(), Default::default());
        let known = first
            .iter()
            .map(|m| {
                (
                    m["id"].as_str().unwrap().into(),
                    m["historyRevision"].as_str().unwrap().into(),
                )
            })
            .collect::<std::collections::HashMap<_, _>>();
        assert_eq!(history_delta(old.clone(), known.clone()), (vec![], vec![]));
        let (changed, removed) = history_delta(
            vec![
                old[0].clone(),
                json!({"id":"2","content":"edited"}),
                json!({"id":"4"}),
            ],
            known,
        );
        assert_eq!(
            changed.iter().map(|m| &m["id"]).collect::<Vec<_>>(),
            vec!["2", "4"]
        );
        assert_eq!(removed, vec!["3"]);
    }
}

fn remote_chat_message(
    message: crate::core::runtime::ChatMessage,
    completed_at: Option<u64>,
    detail: HistoryDetail,
) -> serde_json::Value {
    use crate::core::runtime::{MessageStatus, Role};
    let light = matches!(detail, HistoryDetail::Light);
    let reply = matches!(detail, HistoryDetail::Reply { .. });
    let role = match message.role {
        Role::User => "User",
        Role::Assistant => "Assistant",
        Role::System => "System",
        Role::Tool => "System",
    };
    let status = match message.status {
        MessageStatus::Pending => "Pending",
        MessageStatus::Streaming => "Streaming",
        MessageStatus::Done => "Complete",
        MessageStatus::Error => "Error",
        MessageStatus::Cancelled => "Cancelled",
    };
    let code_changes = extract_code_changes(&message);
    let plan_tasks = extract_plan_tasks(&message);
    let step_count = message
        .tool_activities
        .as_ref()
        .map(|activities| activities.len())
        .unwrap_or(0);
    // A light payload still carries the final answer and the summary chips, but leaves the
    // execution process to an explicit `session.messageDetail` fetch.
    let detail_omitted = light && (step_count > 0 || message.reasoning.is_some());
    let tool_activities = if light {
        Vec::new()
    } else {
        message
            .tool_activities
            .as_ref()
            .map(|activities| {
                activities
                    .iter()
                    .filter(|a| {
                        !reply
                            || a.kind == "image"
                            || a.tool_name == "generate_image"
                            || (message.session_id.starts_with("session-task-")
                                && a.tool_name == "present")
                            || a.preview.is_some()
                    })
                    .map(|activity| {
                        json!({
                            "id": activity.id,
                            "subagentId": activity.subagent_id,
                            "parentActivityId": activity.parent_activity_id,
                            "toolName": activity.tool_name,
                            "title": activity.title,
                            "kind": activity.kind,
                            "detail": activity.detail,
                            "arguments": activity.arguments,
                            "result": activity.result,
                            "preview": activity.preview.as_ref().map(|preview| json!({
                                "path": preview.path,
                                "unifiedDiff": preview.unified_diff,
                                "affectedPaths": preview.affected_paths,
                            })),
                            "success": activity.success,
                            "status": activity.status,
                        })
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };
    // Same wire shape as the desktop store: `{type, id, content | toolActivityId}`.
    let work_timeline = if light {
        serde_json::Value::Array(Vec::new())
    } else if let HistoryDetail::Reply { include_progress } = detail {
        use crate::core::runtime::WorkTimelineItem::{Content, Progress, Tool};
        json!(message
            .work_timeline
            .iter()
            .flatten()
            .filter(|item| matches!(item, Content { .. } | Tool { .. })
                || (include_progress && matches!(item, Progress { .. })))
            .collect::<Vec<_>>())
    } else {
        message
            .work_timeline
            .as_ref()
            .map(|items| {
                serde_json::to_value(items).unwrap_or(serde_json::Value::Array(Vec::new()))
            })
            .unwrap_or(serde_json::Value::Array(Vec::new()))
    };
    json!({
        "id": message.id,
        "sessionId": message.session_id,
        "role": role,
        "content": message.content,
        "reasoning": if light || reply { None } else { message.reasoning },
        "status": status,
        "createdAtEpochMs": message.timestamp,
        "completedAtEpochMs": completed_at,
        "estimatedTokens": message.estimated_tokens,
        "codeChanges": code_changes,
        "planTasks": plan_tasks,
        "toolActivities": tool_activities,
        "workTimeline": work_timeline,
        "detailOmitted": detail_omitted,
        "stepCount": step_count,
    })
}

/// Full detail for the requested messages, in the same shape as `session.history` entries.
///
/// The companion asks for a turn's execution process only when the user expands it, which keeps
/// the initial history payload small.
pub(super) async fn session_message_detail(
    app: &AppHandle,
    session_id: &str,
    message_ids: &[String],
) -> serde_json::Value {
    let Some(state) = app.try_state::<AppState>() else {
        return json!({ "sessionId": session_id, "messages": [] });
    };
    let completed_at = crate::core::chat::db::load_message_completed_at(
        &state.core.chat().conversation().db_pool(),
        session_id,
    )
    .await
    .unwrap_or_default();
    let wanted: std::collections::HashSet<&str> = message_ids.iter().map(String::as_str).collect();
    match state.core.chat().history(session_id) {
        Ok(messages) => {
            let mapped: Vec<serde_json::Value> = messages
                .into_iter()
                .filter(|message| wanted.contains(message.id.as_str()))
                .map(|message| {
                    let completed = completed_at.get(&message.id).copied();
                    remote_chat_message(message, completed, HistoryDetail::Full)
                })
                .collect();
            json!({ "sessionId": session_id, "messages": mapped })
        }
        Err(_) => json!({ "sessionId": session_id, "messages": [] }),
    }
}

fn extract_code_changes(message: &crate::core::runtime::ChatMessage) -> Vec<serde_json::Value> {
    let Some(activities) = message.tool_activities.as_ref() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for activity in activities {
        if activity.status != "done" || !activity.success {
            continue;
        }
        if let Some(preview) = activity.preview.as_ref() {
            let (added, removed) = count_diff_lines(&preview.unified_diff);
            if !preview.path.is_empty()
                && (added > 0 || removed > 0 || !preview.unified_diff.is_empty())
            {
                out.push(json!({
                    "id": format!("{}:{}", message.id, activity.id),
                    "path": preview.path,
                    "added": added,
                    "removed": removed,
                }));
            }
            for path in &preview.affected_paths {
                if path != &preview.path && !path.is_empty() {
                    out.push(json!({
                        "id": format!("{}:{}:{}", message.id, activity.id, path),
                        "path": path,
                        "added": 0,
                        "removed": 0,
                    }));
                }
            }
        } else if let Some(args) = activity.arguments.as_ref() {
            if let Some(path) = args.get("path").and_then(|v| v.as_str()) {
                if matches!(
                    activity.tool_name.as_str(),
                    "write_file" | "replace_in_file" | "replace_many_in_file" | "apply_patch"
                ) {
                    out.push(json!({
                        "id": format!("{}:{}", message.id, activity.id),
                        "path": path,
                        "added": 0,
                        "removed": 0,
                    }));
                }
            }
        }
    }
    out
}

fn extract_plan_tasks(message: &crate::core::runtime::ChatMessage) -> Vec<serde_json::Value> {
    let Some(activities) = message.tool_activities.as_ref() else {
        return Vec::new();
    };
    for activity in activities.iter().rev() {
        if !matches!(activity.tool_name.as_str(), "update_tasks" | "todo_write") {
            continue;
        }
        let Some(args) = activity.arguments.as_ref() else {
            continue;
        };
        let Some(tasks) = args.get("tasks").and_then(|v| v.as_array()) else {
            continue;
        };
        return tasks
            .iter()
            .filter_map(|task| {
                let content = task.get("content")?.as_str()?.to_string();
                let status = task
                    .get("status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("pending")
                    .to_string();
                let level = task.get("level").and_then(|v| v.as_i64()).unwrap_or(0);
                Some(json!({
                    "content": content,
                    "status": status,
                    "level": level,
                }))
            })
            .collect();
    }
    Vec::new()
}

fn count_diff_lines(diff: &str) -> (usize, usize) {
    let mut added = 0usize;
    let mut removed = 0usize;
    for line in diff.lines() {
        if line.starts_with('+') && !line.starts_with("+++") {
            added += 1;
        } else if line.starts_with('-') && !line.starts_with("---") {
            removed += 1;
        }
    }
    (added, removed)
}
pub(super) fn list_skills_payload(app: &AppHandle) -> serde_json::Value {
    let enabled_builtins: std::collections::HashSet<String> =
        crate::services::settings_store::get_settings(app)
            .ok()
            .map(|settings| {
                settings
                    .enabled_builtin_skills
                    .into_iter()
                    .collect::<std::collections::HashSet<_>>()
            })
            .unwrap_or_default();
    let skills = crate::core::tools::skills::list_skill_infos()
        .unwrap_or_default()
        .into_iter()
        .filter(|skill| skill.source != "builtin" || enabled_builtins.contains(&skill.name))
        .map(|skill| {
            let icon_url =
                resolve_remote_icon_url(app, "skill", &skill.name, skill.icon_url.as_deref());
            json!({
                "id": skill.name,
                "name": skill.name,
                "title": skill.title,
                "description": skill.description,
                "source": skill.source,
                "iconUrl": icon_url,
            })
        })
        .collect::<Vec<_>>();
    json!({ "skills": skills })
}

pub(super) fn list_mcp_payload(app: &AppHandle) -> serde_json::Value {
    let servers = crate::services::settings_store::get_settings(app)
        .ok()
        .map(|settings| settings.mcp_servers)
        .unwrap_or_default()
        .into_iter()
        .filter(|server| server.enabled)
        .map(|server| {
            let icon_url =
                resolve_remote_icon_url(app, "mcp", &server.id, server.icon_url.as_deref());
            json!({
                "id": server.id,
                "title": server.title.unwrap_or_else(|| server.id.clone()),
                "description": server.description.unwrap_or_default(),
                "qualifiedName": server.qualified_name,
                "iconUrl": icon_url,
            })
        })
        .collect::<Vec<_>>();
    json!({ "mcpServers": servers })
}

/// Prefer an http(s)/data icon URL for the phone companion; fall back to disk cache.
fn resolve_remote_icon_url(
    app: &AppHandle,
    kind: &str,
    cache_key: &str,
    remote: Option<&str>,
) -> Option<String> {
    if let Some(url) = remote.map(str::trim).filter(|u| !u.is_empty()) {
        if url.starts_with("https://") || url.starts_with("http://") || url.starts_with("data:") {
            return Some(url.to_string());
        }
    }
    crate::commands::icons::install_icon_data_url(app, kind, cache_key)
}
