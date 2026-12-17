use serde::Deserialize;
use std::time::Duration;

pub(crate) const RETRY_BACKOFF: Duration = Duration::from_secs(2);

pub(super) const STREAM_IDLE_TIMEOUT: Duration = Duration::from_secs(120);
pub(super) const MAX_STREAM_ATTEMPTS: u32 = 5;

pub(crate) const USER_STREAM_INTERRUPTED: &str = "Connection interrupted, please retry";
pub(super) const USER_STREAM_STALLED: &str = "Response timed out, please retry";

#[derive(Debug, Deserialize)]
pub(super) struct ApiStreamResponse {
    #[serde(default)]
    pub(super) choices: Vec<ApiStreamChoice>,
    #[serde(default)]
    pub(super) usage: Option<ApiTokenUsage>,
}

#[derive(Debug, Deserialize)]
pub(super) struct ApiTokenUsage {
    pub(super) prompt_tokens: usize,
    pub(super) completion_tokens: usize,
    /// First-party DeepSeek field. Prefer this when present.
    #[serde(default)]
    prompt_cache_hit_tokens: Option<usize>,
    #[serde(default)]
    prompt_tokens_details: ApiPromptTokensDetails,
    #[serde(default)]
    pub(super) completion_tokens_details: ApiCompletionTokensDetails,
}

impl ApiTokenUsage {
    pub(super) fn cache_read_tokens(&self) -> usize {
        self.prompt_cache_hit_tokens
            .unwrap_or(0)
            .max(self.prompt_tokens_details.cached_tokens.unwrap_or(0))
    }
    pub(super) fn cache_reported(&self) -> bool {
        self.prompt_cache_hit_tokens.is_some() || self.prompt_tokens_details.cached_tokens.is_some()
    }
}

#[derive(Debug, Default, Deserialize)]
struct ApiPromptTokensDetails {
    #[serde(default)]
    cached_tokens: Option<usize>,
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct ApiCompletionTokensDetails {
    #[serde(default)]
    pub(super) reasoning_tokens: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub(super) struct ApiStreamChoice {
    pub(super) delta: ApiStreamDelta,
    #[serde(default)]
    pub(super) finish_reason: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub(super) struct ApiStreamDelta {
    #[serde(default)]
    pub(super) content: Option<String>,
    #[serde(default)]
    pub(super) reasoning_content: Option<String>,
    #[serde(default)]
    pub(super) reasoning: Option<String>,
    #[serde(default)]
    pub(super) tool_calls: Option<Vec<ApiToolCallDelta>>,
    #[serde(default)]
    pub(super) title: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub(super) struct ApiToolCallDelta {
    pub(super) index: Option<usize>,
    pub(super) id: Option<String>,
    #[serde(default)]
    pub(super) function: Option<ApiToolCallFunction>,
}

#[derive(Debug, Deserialize, Default)]
pub(super) struct ApiToolCallFunction {
    pub(super) name: Option<String>,
    pub(super) arguments: Option<String>,
}

#[derive(Debug, Default)]
pub(super) struct ToolCallBuilder {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) arguments: String,
}

impl ToolCallBuilder {
    /// Later SSE deltas often repeat `name: ""`. Never let that wipe a name
    /// we already collected. If the provider streams the name in growing
    /// prefixes, keep the longest value.
    pub(super) fn set_name(&mut self, name: impl AsRef<str>) {
        let name = name.as_ref().trim();
        if name.is_empty() {
            return;
        }
        if self.name.is_empty() || name.starts_with(&self.name) || !self.name.starts_with(name) {
            self.name = name.to_string();
        }
    }
}

#[cfg(test)]
mod tool_call_builder_tests {
    use super::ToolCallBuilder;

    #[test]
    fn empty_name_delta_does_not_wipe_existing_name() {
        let mut builder = ToolCallBuilder::default();
        builder.set_name("web_search");
        builder.set_name("");
        builder.set_name("   ");
        assert_eq!(builder.name, "web_search");
    }

    #[test]
    fn growing_name_prefix_is_kept() {
        let mut builder = ToolCallBuilder::default();
        builder.set_name("mcp__");
        builder.set_name("mcp__puppeteer__navigate");
        assert_eq!(builder.name, "mcp__puppeteer__navigate");
        builder.set_name("mcp__");
        assert_eq!(builder.name, "mcp__puppeteer__navigate");
    }

    #[test]
    fn chat_delta_keeps_session_title() {
        let delta: super::ApiStreamDelta =
            serde_json::from_str(r#"{"content":"","title":"北京明天天气"}"#).unwrap();
        assert_eq!(delta.title.as_deref(), Some("北京明天天气"));
        let mut slot = None;
        super::remember_session_title(&mut slot, delta.title.as_deref());
        super::remember_session_title(&mut slot, Some("  "));
        assert_eq!(slot.as_deref(), Some("北京明天天气"));
    }
}

#[derive(Debug, Default)]
pub(crate) struct StreamReadOutcome {
    pub(crate) first_sse_ms: Option<u128>,
    pub(crate) first_text_ms: Option<u128>,
    pub(crate) saw_done: bool,
    pub(crate) emitted: bool,
    pub(crate) finish_reason: Option<String>,
    pub(crate) session_title: Option<String>,
}

pub(super) fn remember_session_title(slot: &mut Option<String>, raw: Option<&str>) {
    let Some(title) = raw.map(str::trim).filter(|title| !title.is_empty()) else {
        return;
    };
    *slot = Some(title.to_string());
}

impl StreamReadOutcome {
    pub(crate) fn is_complete(&self) -> bool {
        self.saw_done || self.finish_reason.is_some()
    }
}

#[cfg(test)]
impl StreamReadOutcome {
    pub(crate) fn test_with(saw_done: bool, finish_reason: Option<String>) -> Self {
        Self {
            emitted: false,
            saw_done,
            finish_reason,
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum SseKind {
    ChatCompletions { is_deepseek: bool },
    Responses { is_deepseek: bool },
    AnthropicMessages,
}
