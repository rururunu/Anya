//! Official DeepSeek user context and the free session title.
//!
//! `latest_reminder` sits immediately before each user message. Its date comes
//! from that message's timestamp so replaying history keeps the same prefix.
//! The interface language is current; changing it rewrites every reminder.

use chrono::{DateTime, Datelike, NaiveDate, Weekday};
use serde_json::{json, Value};

use crate::core::runtime::{ChatRequest, Role};
use crate::models::settings::AppLanguage;

use super::is_tool_continuation;
use super::prepared_messages;

/// `None` is the built-in DeepSeek host. Any other host is left untouched.
pub(crate) fn is_official_deepseek_base(base_url: Option<&str>) -> bool {
    let Some(base_url) = base_url.map(str::trim).filter(|value| !value.is_empty()) else {
        return true;
    };
    host_is_deepseek(base_url)
}

pub(crate) fn stamp_official_request(
    body: &mut Value,
    request: &ChatRequest,
    model: &str,
    url: &str,
    language: AppLanguage,
    reminders: bool,
) {
    if !model.trim().to_ascii_lowercase().starts_with("deepseek")
        || !is_official_deepseek_base(Some(url))
    {
        return;
    }
    apply_official_extras(body, request, language, reminders, request.session_title);
}

fn apply_official_extras(
    body: &mut Value,
    request: &ChatRequest,
    language: AppLanguage,
    reminders: bool,
    session_title: bool,
) {
    if reminders {
        insert_reminders(body, request, language);
    }
    if session_title && opening_turn(request) {
        if let Some(object) = body.as_object_mut() {
            object.insert("title".into(), json!({ "enabled": true }));
        }
    }
}

fn opening_turn(request: &ChatRequest) -> bool {
    if is_tool_continuation(&request.messages) {
        return false;
    }
    let id = request.request_id.as_str();
    !id.starts_with("title-") && !id.starts_with("compact-") && !id.starts_with("sub-")
}

fn insert_reminders(body: &mut Value, request: &ChatRequest, language: AppLanguage) {
    let Some(messages) = body.get_mut("messages").and_then(Value::as_array_mut) else {
        return;
    };
    let mut users = prepared_messages(request)
        .into_iter()
        .filter(|message| message.role == Role::User);
    let existing: Vec<Value> = messages.drain(..).collect();
    let mut out = Vec::with_capacity(existing.len() + 4);
    for message in existing {
        if is_conversation_user(&message) {
            if let Some(origin) = users.next() {
                if let Some(text) = reminder_for_timestamp(origin.timestamp, language) {
                    out.push(json!({
                        "role": "latest_reminder",
                        "content": text,
                    }));
                }
            }
        }
        out.push(message);
    }
    *messages = out;
}

fn is_conversation_user(message: &Value) -> bool {
    if message.get("role").and_then(Value::as_str) != Some("user") {
        return false;
    }
    match message.get("content") {
        Some(Value::Array(parts)) => parts
            .iter()
            .any(|part| part.get("type").and_then(Value::as_str) != Some("tool_result")),
        _ => true,
    }
}

fn reminder_for_timestamp(timestamp_ms: u64, language: AppLanguage) -> Option<String> {
    let millis = i64::try_from(timestamp_ms)
        .ok()
        .filter(|millis| *millis > 0)?;
    let utc = DateTime::from_timestamp_millis(millis)?;
    let local = utc.with_timezone(&chrono::Local);
    Some(format_latest_reminder(local.date_naive(), language))
}

fn format_latest_reminder(date: NaiveDate, language: AppLanguage) -> String {
    format!(
        "{},{},,App,{}",
        date.format("%Y-%m-%d"),
        weekday_name(date.weekday(), language),
        language_name(language)
    )
}

fn language_name(language: AppLanguage) -> &'static str {
    match language {
        AppLanguage::ZhCn => "中文",
        AppLanguage::EnUs => "English",
        AppLanguage::JaJp => "日本語",
        AppLanguage::RuRu => "русский",
        AppLanguage::DeDe => "Deutsch",
        AppLanguage::FrFr => "français",
        AppLanguage::KoKr => "한국어",
    }
}

fn weekday_name(day: Weekday, language: AppLanguage) -> &'static str {
    const ZH: [&str; 7] = [
        "星期一",
        "星期二",
        "星期三",
        "星期四",
        "星期五",
        "星期六",
        "星期日",
    ];
    const EN: [&str; 7] = [
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
    ];
    const JA: [&str; 7] = [
        "月曜日",
        "火曜日",
        "水曜日",
        "木曜日",
        "金曜日",
        "土曜日",
        "日曜日",
    ];
    const RU: [&str; 7] = [
        "понедельник",
        "вторник",
        "среда",
        "четверг",
        "пятница",
        "суббота",
        "воскресенье",
    ];
    const DE: [&str; 7] = [
        "Montag",
        "Dienstag",
        "Mittwoch",
        "Donnerstag",
        "Freitag",
        "Samstag",
        "Sonntag",
    ];
    const FR: [&str; 7] = [
        "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche",
    ];
    const KO: [&str; 7] = [
        "월요일",
        "화요일",
        "수요일",
        "목요일",
        "금요일",
        "토요일",
        "일요일",
    ];
    let names = match language {
        AppLanguage::ZhCn => &ZH,
        AppLanguage::EnUs => &EN,
        AppLanguage::JaJp => &JA,
        AppLanguage::RuRu => &RU,
        AppLanguage::DeDe => &DE,
        AppLanguage::FrFr => &FR,
        AppLanguage::KoKr => &KO,
    };
    names[day.num_days_from_monday() as usize]
}

fn host_is_deepseek(url: &str) -> bool {
    let rest = url
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host);
    host.eq_ignore_ascii_case("api.deepseek.com")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::runtime::{ChatMessage, MessageStatus, RequestContext, Role};
    use chrono::NaiveDate;

    fn message(role: Role, content: &str, timestamp: u64) -> ChatMessage {
        ChatMessage {
            id: format!("{role:?}-{timestamp}"),
            session_id: "s".into(),
            role,
            content: content.into(),
            reasoning: None,
            work_timeline: None,
            tool_activities: None,
            tool_calls: None,
            tool_call_id: None,
            name: None,
            status: MessageStatus::Done,
            timestamp,
            estimated_tokens: None,
        }
    }

    fn request(messages: Vec<ChatMessage>, session_title: bool) -> ChatRequest {
        ChatRequest {
            request_id: "r".into(),
            session_id: "s".into(),
            messages,
            context: RequestContext::default(),
            provider: None,
            stream: true,
            tools: std::sync::Arc::from([]),
            temperature: None,
            max_tokens: None,
            suppress_thinking: false,
            session_title,
        }
    }

    #[test]
    fn reminder_uses_the_local_date_and_interface_language() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        assert_eq!(
            format_latest_reminder(date, AppLanguage::ZhCn),
            "2026-12-17,星期四,,App,中文"
        );
        assert_eq!(
            format_latest_reminder(date, AppLanguage::EnUs),
            "2026-12-17,Thursday,,App,English"
        );
        assert_eq!(language_name(AppLanguage::JaJp), "日本語");
        assert_eq!(language_name(AppLanguage::FrFr), "français");
    }

    #[test]
    fn reminders_precede_user_turns_and_skip_tool_results() {
        let stamp = 1_765_929_600_000u64;
        let request = request(
            vec![
                message(Role::User, "hello", stamp),
                message(Role::User, "thanks", stamp + 86_400_000 * 3),
            ],
            true,
        );
        let mut body = json!({
            "messages": [
                {"role": "system", "content": "be brief"},
                {"role": "user", "content": "hello"},
                {"role": "user", "content": [{"type": "tool_result", "content": "ok"}]},
                {"role": "user", "content": "thanks"}
            ]
        });
        apply_official_extras(&mut body, &request, AppLanguage::ZhCn, true, true);
        let messages = body["messages"].as_array().unwrap();
        assert_eq!(messages[1]["role"], "latest_reminder");
        assert!(messages[1]["content"]
            .as_str()
            .unwrap()
            .ends_with(",,App,中文"));
        assert_eq!(messages[2]["role"], "user");
        assert_eq!(messages[3]["role"], "user");
        assert_eq!(messages[3]["content"][0]["type"], "tool_result");
        assert_eq!(messages[4]["role"], "latest_reminder");
        assert_ne!(messages[1]["content"], messages[4]["content"]);
        assert_eq!(body["title"]["enabled"], true);
    }

    #[test]
    fn zero_timestamp_and_continuations_do_not_add_a_title_or_reminder() {
        let mut quiet = json!({ "messages": [{ "role": "user", "content": "draft" }] });
        apply_official_extras(
            &mut quiet,
            &request(vec![message(Role::User, "draft", 0)], false),
            AppLanguage::EnUs,
            true,
            false,
        );
        assert_eq!(quiet["messages"].as_array().unwrap().len(), 1);
        assert!(quiet.get("title").is_none());

        let mut continued = json!({ "messages": [{ "role": "user", "content": "go" }] });
        let mut continuing = request(vec![message(Role::User, "go", 1_765_929_600_000)], true);
        continuing.messages.push(message(Role::Tool, "done", 2));
        continuing.messages.last_mut().unwrap().tool_call_id = Some("call-1".into());
        apply_official_extras(&mut continued, &continuing, AppLanguage::ZhCn, false, true);
        assert!(continued.get("title").is_none());
    }

    #[test]
    fn side_requests_and_other_hosts_are_not_the_official_api() {
        let mut body = json!({ "messages": [] });
        let mut side = request(vec![], true);
        side.request_id = "title-1".into();
        apply_official_extras(&mut body, &side, AppLanguage::ZhCn, false, true);
        assert!(body.get("title").is_none());
        assert!(is_official_deepseek_base(None));
        assert!(is_official_deepseek_base(Some(
            "https://api.deepseek.com/chat/completions"
        )));
        assert!(!is_official_deepseek_base(Some(
            "https://api.groq.com/openai/v1"
        )));
    }
}
