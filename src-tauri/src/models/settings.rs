use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// User-defined background configuration (image, opacity, blur, fit).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ThemeBackgroundConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blur: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<String>,
}

impl PartialEq for ThemeBackgroundConfig {
    fn eq(&self, other: &Self) -> bool {
        self.image == other.image
            && self.blur == other.blur
            && self.fit == other.fit
            && match (self.opacity, other.opacity) {
                (Some(a), Some(b)) => (a - b).abs() < 1e-6,
                (None, None) => true,
                _ => false,
            }
    }
}

impl Eq for ThemeBackgroundConfig {}

/// User-defined or Agent-crafted theme configuration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CustomThemeConfig {
    pub id: String,
    pub name: String,
    pub mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub tokens: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<ThemeBackgroundConfig>,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ColorScheme {
    #[default]
    #[serde(alias = "frost", alias = "cream", alias = "paper")]
    Light,
    #[serde(
        alias = "system",
        alias = "auto",
        alias = "default",
        alias = "blue-black",
        alias = "ghost-pastel",
        alias = "graphite",
        alias = "nocturne",
        alias = "teal",
        alias = "midnight",
        alias = "ocean",
        alias = "forest",
        alias = "rose",
        alias = "ember"
    )]
    Dark,
    #[serde(untagged)]
    Custom(String),
}

impl ColorScheme {
    pub fn is_dark(&self) -> bool {
        match self {
            Self::Dark => true,
            Self::Light => false,
            Self::Custom(s) => s.contains("dark") || s.contains("night"),
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::Custom(s) => s.as_str(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum AppLanguage {
    #[default]
    #[serde(rename = "zh-CN")]
    ZhCn,
    #[serde(rename = "en-US")]
    EnUs,
    #[serde(rename = "ja-JP")]
    JaJp,
    #[serde(rename = "ru-RU")]
    RuRu,
    #[serde(rename = "de-DE")]
    DeDe,
    #[serde(rename = "fr-FR")]
    FrFr,
    #[serde(rename = "ko-KR")]
    KoKr,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningEffort {
    #[default]
    Disabled,
    None,
    Minimal,
    Low,
    Medium,
    High,
    Xhigh,
    Max,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningLanguage {
    #[default]
    Auto,
    Zh,
    En,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum WebSearchProvider {
    #[default]
    Serper,
    Tavily,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum ToolApprovalMode {
    /// Legacy wire value `ask`: read-only effects, with no write elevation.
    #[default]
    Ask,
    /// Legacy wire value `auto`: workspace writes; outside access uses its gate.
    Auto,
    /// Legacy wire value `alwaysAllow`: unrestricted effect scope.
    AlwaysAllow,
}

/// How agent tool cards (shell / diffs) are shown in the chat timeline.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum AgentWorkDisplay {
    #[default]
    Detailed,
    Compact,
}

/// How the workbench conversation page is presented.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ChatPageStyle {
    Work,
    #[default]
    Chat,
    Stream,
}

/// Chat interaction mode: Agent can mutate; Image generates a picture on every
/// turn. Stored `ask` and `plan` values load as Agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChatMode {
    #[default]
    Agent,
    Image,
}

impl Serialize for ChatMode {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::Image => "image",
            Self::Agent => "agent",
        })
    }
}

impl<'de> Deserialize<'de> for ChatMode {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Ok(match raw.as_str() {
            "image" => Self::Image,
            _ => Self::Agent,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct LspServerConfig {
    pub id: String,
    pub languages: Vec<String>,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct McpServerConfig {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: Vec<(String, String)>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Remote icon URL captured at install time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<String>,
    /// Stable registry identity (e.g. Smithery qualifiedName).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qualified_name: Option<String>,
    /// Upstream registry record id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registry_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homepage: Option<String>,
    /// `smithery` | `catalog` | `manual`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

fn default_true() -> bool {
    true
}

fn default_false() -> bool {
    false
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum ProviderApiProtocol {
    /// OpenAI-compatible `/v1/chat/completions`.
    #[default]
    ChatCompletions,
    /// OpenAI/xAI `/v1/responses`. Required for Grok visible reasoning.
    Responses,
    /// Anthropic-compatible `/v1/messages`.
    AnthropicMessages,
}

impl ProviderApiProtocol {
    pub fn is_chat_completions(&self) -> bool {
        matches!(self, Self::ChatCompletions)
    }
}

/// Per-model protocol override. Same variants as `ProviderApiProtocol`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ModelWireProtocol {
    ChatCompletions,
    Responses,
    AnthropicMessages,
}

fn model_protocols_is_empty(value: &HashMap<String, ModelWireProtocol>) -> bool {
    value.is_empty()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CustomProviderConfig {
    pub id: String,
    pub name: String,
    pub base_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub website_url: Option<String>,
    pub api_key: String,
    /// Comma-separated or newline-separated model IDs (stored as raw text).
    pub models: String,
    /// Comma-separated or newline-separated model IDs the user has switched
    /// off. Disabled models are hidden from pickers and refused at send time,
    /// and survive a `/models` refetch (never auto-cleared/re-enabled).
    #[serde(default)]
    pub disabled_models: String,
    /// Optional preset template id used for icons / known defaults.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset_id: Option<String>,
    /// Default wire protocol for this endpoint. Existing providers default to
    /// Chat Completions so previously saved settings keep working.
    #[serde(
        default,
        skip_serializing_if = "ProviderApiProtocol::is_chat_completions"
    )]
    pub api_protocol: ProviderApiProtocol,
    /// Per-model protocol override. Missing keys inherit `api_protocol`.
    #[serde(default, skip_serializing_if = "model_protocols_is_empty")]
    pub model_protocols: HashMap<String, ModelWireProtocol>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub model_efforts: HashMap<String, Vec<ReasoningEffort>>,
}

/// User-defined image style template (Settings → Image).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImageStyleTemplate {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub prompt: String,
    /// Optional data-URL used as an image-to-image reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub example_image: Option<String>,
}

/// A model entry on the built-in DeepSeek provider, combining id, enabled
/// state, and origin in one record (previously three parallel strings).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderModelEntry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub efforts: Option<Vec<ReasoningEffort>>,
    pub id: String,
    /// Switched off by the user; hidden from pickers and refused at send time.
    #[serde(default)]
    pub disabled: bool,
    /// Added manually by the user rather than fetched from `/models`; survives refetches.
    #[serde(default)]
    pub custom: bool,
}

/// Accepts both the current array form and the legacy newline/comma-separated string.
fn deserialize_deepseek_models<'de, D>(deserializer: D) -> Result<Vec<ProviderModelEntry>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Repr {
        Entries(Vec<ProviderModelEntry>),
        Legacy(String),
    }

    Ok(match Repr::deserialize(deserializer)? {
        Repr::Entries(entries) => entries,
        Repr::Legacy(raw) => raw
            .split([',', '\n'])
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(|id| ProviderModelEntry {
                id: id.to_string(),
                disabled: false,
                efforts: None,
                custom: false,
            })
            .collect(),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub color_scheme: ColorScheme,
    pub language: AppLanguage,
    #[serde(default)]
    pub deepseek_api_key: String,
    #[serde(default, deserialize_with = "deserialize_deepseek_models")]
    pub deepseek_models: Vec<ProviderModelEntry>,
    /// Legacy comma/newline-separated disabled ids; only read to migrate into `deepseek_models`.
    #[serde(default, skip_serializing)]
    pub deepseek_disabled_models: String,
    /// Legacy comma/newline-separated user-added ids; only read to migrate into `deepseek_models`.
    #[serde(default, skip_serializing)]
    pub deepseek_custom_models: String,
    #[serde(default = "default_memory_enabled")]
    pub memory_enabled: bool,
    #[serde(default)]
    pub mem0_api_key: String,
    #[serde(default = "default_mem0_user_id")]
    pub mem0_user_id: String,
    #[serde(default = "default_mem0_base_url")]
    pub mem0_base_url: String,
    #[serde(default)]
    pub web_search_enabled: bool,
    #[serde(default)]
    pub web_search_provider: WebSearchProvider,
    #[serde(default)]
    pub serper_api_key: String,
    #[serde(default)]
    pub tavily_api_key: String,
    #[serde(default)]
    pub tool_approval_mode: ToolApprovalMode,
    #[serde(default)]
    pub chat_mode: ChatMode,
    #[serde(default)]
    pub lsp_enabled: bool,
    #[serde(default)]
    pub lsp_servers: Vec<LspServerConfig>,
    #[serde(default)]
    pub mcp_servers: Vec<McpServerConfig>,
    /// Smithery API key — preferred auth for hosted Smithery MCP (avoids broken local OAuth).
    #[serde(default)]
    pub smithery_api_key: String,
    /// Built-in skill names that are enabled for the agent (`load_skill` / shortcut tools).
    /// Empty by default — users opt in from Settings → Skills → Built-in.
    #[serde(default)]
    pub enabled_builtin_skills: Vec<String>,
    #[serde(default = "default_opacity")]
    pub opacity: u32,
    /// Frosted-glass titlebar and sidebars on the workbench.
    #[serde(default)]
    pub chrome_frosted_glass: bool,
    /// Chinese UI font family. Empty = PingFang SC stack.
    #[serde(default)]
    pub font_cjk: String,
    /// Latin UI font family. Empty = system UI stack.
    #[serde(default)]
    pub font_latin: String,
    /// Monospace / code font family. Empty = Fira Code stack.
    #[serde(default)]
    pub font_mono: String,
    #[serde(default = "default_chat_model")]
    pub chat_model: String,
    #[serde(default)]
    pub chat_model_provider: String,
    #[serde(default = "default_multimodal_model")]
    pub multimodal_model: String,
    #[serde(default)]
    pub multimodal_model_provider: String,
    #[serde(default = "default_image_model")]
    pub image_model: String,
    #[serde(default)]
    pub image_model_provider: String,
    /// Dedicated Images API providers. Separate from `custom_providers` so
    /// chat hosts and Images hosts cannot share a picker or Base URL.
    #[serde(default)]
    pub image_providers: Vec<CustomProviderConfig>,
    /// Custom style templates for Image mode (prompt + optional example image).
    #[serde(default)]
    pub image_style_templates: Vec<ImageStyleTemplate>,
    #[serde(default = "default_reasoning_effort")]
    pub reasoning_effort: ReasoningEffort,
    #[serde(default)]
    pub reasoning_language: ReasoningLanguage,
    /// When true, assistant turns that contain `tool_calls` include prior
    /// reasoning text in later API history (required by thinking + tools).
    #[serde(default = "default_true")]
    pub pass_tool_reasoning: bool,
    /// When true (default), keep the session thinking effort on every
    /// agent-loop round after tools. When false, later rounds skip thinking
    /// to save tokens; history may still carry earlier reasoning blocks.
    #[serde(default = "default_true")]
    pub continue_thinking_after_tools: bool,
    /// Controls whether reasoning supplied by the model is rendered in chat.
    #[serde(default)]
    pub show_reasoning: bool,
    /// Show the completed-work summary and live tool activity in chat.
    #[serde(default)]
    pub show_execution_process: bool,
    /// Show the context-window meter in the composer.
    #[serde(default)]
    pub show_context_usage: bool,
    /// Show cache-hit percentage on replies and in the composer.
    #[serde(default)]
    pub show_cache_hit: bool,
    /// Show token counts on replies and in the composer.
    #[serde(default)]
    pub show_token_budget: bool,
    /// detailed = shell/diff inline in chat; compact = fold into process details.
    #[serde(default)]
    pub agent_work_display: AgentWorkDisplay,
    /// work = current page, chat = bubbles, stream = popup layout.
    #[serde(default)]
    pub chat_page_style: ChatPageStyle,
    #[serde(default)]
    pub overlay_page_style: ChatPageStyle,
    /// Use the dsh prompt and tools for DeepSeek models.
    #[serde(default = "default_true")]
    pub deepseek_dsh_enabled: bool,
    /// Allow the main agent to delegate work to user-selected models.
    #[serde(default)]
    pub multi_model_collaboration: bool,
    #[serde(default)]
    pub collaboration_models: Vec<String>,
    /// Inject the optional minimal-coding ladder into each agent turn.
    #[serde(default)]
    pub minimal_coding: bool,
    /// When true, file writes outside the workspace may be approved via path permission.
    /// Default false = hard deny (sandbox).
    #[serde(default)]
    pub allow_outside_workspace_writes: bool,
    /// When true, shell runs under restricted limits (Job Object, scrubbed env, shorter timeout).
    #[serde(default)]
    pub restricted_shell: bool,
    /// Absolute ceiling for one foreground shell command, in seconds (min 5).
    /// Deliberately generous: a command that keeps making progress should be
    /// allowed to finish, so this is a safety net rather than the usual way a
    /// command ends. Silent I/O waits are never proof of a stuck process.
    #[serde(default = "default_shell_timeout_secs")]
    pub shell_timeout_secs: u64,
    /// Migration marker; preserves an explicitly chosen timeout after upgrade.
    #[serde(default)]
    pub shell_timeout_migrated: bool,
    /// Idle interval before an advisory completion check, in seconds (min 5).
    /// The check never overrides the actual process exit or absolute ceiling.
    #[serde(default = "default_shell_stall_timeout_secs")]
    pub shell_stall_timeout_secs: u64,
    /// Automatically run one lightweight build/test verification pass after
    /// successful file mutations in an agent turn.
    #[serde(default = "default_true")]
    pub auto_verify_after_edits: bool,
    /// One-time hint flag for users migrated from settings without
    /// `restrictedShell`. Frontend can display and clear it.
    #[serde(default)]
    pub pending_restricted_shell_upgrade_notice: bool,
    #[serde(default = "default_false")]
    pub multimodal_split_analysis: bool,
    /// When true, use a 1M-token context window for compaction / turn budgets.
    /// Off (the default) uses a 258k ceiling, still capped by the model.
    #[serde(default = "default_false")]
    pub large_context_enabled: bool,
    #[serde(default = "default_zoom")]
    pub zoom: u32,
    /// WebView2 GPU rendering. Off by default for broader driver compatibility; changing requires restart.
    #[serde(default = "default_false")]
    pub hardware_acceleration_enabled: bool,
    #[serde(default)]
    pub external_plugin_gateway_enabled: bool,
    /// Primary overlay shortcut modifier, activated by a double tap.
    #[serde(default = "default_primary_hotkey")]
    pub primary_hotkey: String,
    /// When false, double-tap primary shortcut is not listened for globally.
    #[serde(default = "default_true")]
    pub primary_hotkey_enabled: bool,
    /// Secondary overlay shortcut, e.g. `Ctrl+Alt+Space` (recorded in Settings).
    #[serde(default = "default_secondary_hotkey")]
    pub secondary_hotkey: String,
    /// When false, the secondary chord is not listened for globally.
    #[serde(default = "default_true")]
    pub secondary_hotkey_enabled: bool,
    #[serde(default)]
    pub workbench_shortcuts: HashMap<String, String>,
    #[serde(default)]
    pub custom_providers: Vec<CustomProviderConfig>,
    /// Show an AI button on PixPin pin windows (bottom-right).
    #[serde(default = "default_true")]
    pub pixpin_pin_ai_enabled: bool,
    /// Show an AI button on Snipaste pin windows (bottom-right).
    #[serde(default = "default_true")]
    pub snipaste_pin_ai_enabled: bool,
    /// First-run welcome wizard. Missing from older settings files → treat as done.
    #[serde(default = "default_onboarding_completed_existing")]
    pub onboarding_completed: bool,
    /// User-defined or Agent-created custom themes.
    #[serde(default)]
    pub custom_themes: Vec<CustomThemeConfig>,
    /// User custom background (global / fallback for default themes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_background: Option<ThemeBackgroundConfig>,
}

fn default_onboarding_completed_existing() -> bool {
    // Existing installs that predate this field should skip the welcome flow.
    true
}

pub const DEFAULT_CHAT_MODEL: &str = "deepseek-flash";

pub fn is_retired_deepseek_model(model: &str) -> bool {
    matches!(model, "deepseek-chat" | "deepseek-reasoner")
}

fn default_chat_model() -> String {
    DEFAULT_CHAT_MODEL.to_string()
}

fn default_reasoning_effort() -> ReasoningEffort {
    ReasoningEffort::Low
}

fn default_multimodal_model() -> String {
    "gpt-4o".to_string()
}

fn default_image_model() -> String {
    "gpt-image-2".to_string()
}

fn default_zoom() -> u32 {
    100
}

fn default_opacity() -> u32 {
    100
}

fn default_memory_enabled() -> bool {
    true
}
fn default_mem0_user_id() -> String {
    "peek-user".to_string()
}
fn default_mem0_base_url() -> String {
    "https://api.mem0.ai/v1".to_string()
}

fn default_shell_timeout_secs() -> u64 {
    3600
}

fn default_shell_stall_timeout_secs() -> u64 {
    120
}

fn default_secondary_hotkey() -> String {
    crate::services::hotkey::DEFAULT_SECONDARY_HOTKEY.to_string()
}

fn default_primary_hotkey() -> String {
    crate::services::hotkey::DEFAULT_PRIMARY_HOTKEY.to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppSettingsPatch {
    pub color_scheme: Option<ColorScheme>,
    pub language: Option<AppLanguage>,
    pub deepseek_api_key: Option<String>,
    pub deepseek_models: Option<Vec<ProviderModelEntry>>,
    pub memory_enabled: Option<bool>,
    pub mem0_api_key: Option<String>,
    pub mem0_user_id: Option<String>,
    pub mem0_base_url: Option<String>,
    pub web_search_enabled: Option<bool>,
    pub web_search_provider: Option<WebSearchProvider>,
    pub serper_api_key: Option<String>,
    pub tavily_api_key: Option<String>,
    pub tool_approval_mode: Option<ToolApprovalMode>,
    pub chat_mode: Option<ChatMode>,
    pub lsp_enabled: Option<bool>,
    pub lsp_servers: Option<Vec<LspServerConfig>>,
    pub mcp_servers: Option<Vec<McpServerConfig>>,
    pub smithery_api_key: Option<String>,
    pub enabled_builtin_skills: Option<Vec<String>>,
    pub opacity: Option<u32>,
    pub chrome_frosted_glass: Option<bool>,
    pub font_cjk: Option<String>,
    pub font_latin: Option<String>,
    pub font_mono: Option<String>,
    pub chat_model: Option<String>,
    pub chat_model_provider: Option<String>,
    pub multimodal_model: Option<String>,
    pub multimodal_model_provider: Option<String>,
    pub image_model: Option<String>,
    pub image_model_provider: Option<String>,
    pub image_providers: Option<Vec<CustomProviderConfig>>,
    pub image_style_templates: Option<Vec<ImageStyleTemplate>>,
    pub reasoning_effort: Option<ReasoningEffort>,
    pub reasoning_language: Option<ReasoningLanguage>,
    pub pass_tool_reasoning: Option<bool>,
    pub continue_thinking_after_tools: Option<bool>,
    pub show_reasoning: Option<bool>,
    pub show_execution_process: Option<bool>,
    pub show_context_usage: Option<bool>,
    pub show_cache_hit: Option<bool>,
    pub show_token_budget: Option<bool>,
    pub agent_work_display: Option<AgentWorkDisplay>,
    pub chat_page_style: Option<ChatPageStyle>,
    pub overlay_page_style: Option<ChatPageStyle>,
    pub deepseek_dsh_enabled: Option<bool>,
    pub multi_model_collaboration: Option<bool>,
    pub collaboration_models: Option<Vec<String>>,
    pub minimal_coding: Option<bool>,
    pub allow_outside_workspace_writes: Option<bool>,
    pub restricted_shell: Option<bool>,
    pub shell_timeout_secs: Option<u64>,
    pub shell_stall_timeout_secs: Option<u64>,
    pub auto_verify_after_edits: Option<bool>,
    pub pending_restricted_shell_upgrade_notice: Option<bool>,
    pub multimodal_split_analysis: Option<bool>,
    pub large_context_enabled: Option<bool>,
    pub zoom: Option<u32>,
    pub hardware_acceleration_enabled: Option<bool>,
    pub external_plugin_gateway_enabled: Option<bool>,
    pub primary_hotkey: Option<String>,
    pub primary_hotkey_enabled: Option<bool>,
    pub secondary_hotkey: Option<String>,
    pub secondary_hotkey_enabled: Option<bool>,
    pub workbench_shortcuts: Option<HashMap<String, String>>,
    pub custom_providers: Option<Vec<CustomProviderConfig>>,
    pub pixpin_pin_ai_enabled: Option<bool>,
    pub snipaste_pin_ai_enabled: Option<bool>,
    pub onboarding_completed: Option<bool>,
    pub custom_themes: Option<Vec<CustomThemeConfig>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub custom_background: Option<Option<ThemeBackgroundConfig>>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            color_scheme: ColorScheme::Light,
            language: AppLanguage::ZhCn,
            deepseek_api_key: String::new(),
            deepseek_models: Vec::new(),
            deepseek_disabled_models: String::new(),
            deepseek_custom_models: String::new(),
            memory_enabled: default_memory_enabled(),
            mem0_api_key: String::new(),
            mem0_user_id: default_mem0_user_id(),
            mem0_base_url: default_mem0_base_url(),
            web_search_enabled: false,
            web_search_provider: WebSearchProvider::default(),
            serper_api_key: String::new(),
            tavily_api_key: String::new(),
            tool_approval_mode: ToolApprovalMode::default(),
            chat_mode: ChatMode::default(),
            lsp_enabled: false,
            lsp_servers: default_lsp_servers(),
            mcp_servers: Vec::new(),
            smithery_api_key: String::new(),
            enabled_builtin_skills: Vec::new(),
            opacity: 100,
            chrome_frosted_glass: false,
            font_cjk: String::new(),
            font_latin: String::new(),
            font_mono: String::new(),
            chat_model: default_chat_model(),
            chat_model_provider: String::new(),
            multimodal_model: default_multimodal_model(),
            multimodal_model_provider: String::new(),
            image_model: default_image_model(),
            image_model_provider: String::new(),
            image_providers: Vec::new(),
            image_style_templates: Vec::new(),
            reasoning_effort: default_reasoning_effort(),
            reasoning_language: ReasoningLanguage::default(),
            pass_tool_reasoning: true,
            continue_thinking_after_tools: true,
            show_reasoning: false,
            show_execution_process: false,
            show_context_usage: false,
            show_cache_hit: false,
            show_token_budget: false,
            agent_work_display: AgentWorkDisplay::default(),
            chat_page_style: ChatPageStyle::default(),
            overlay_page_style: ChatPageStyle::Chat,
            deepseek_dsh_enabled: true,
            multi_model_collaboration: false,
            collaboration_models: Vec::new(),
            minimal_coding: false,
            allow_outside_workspace_writes: false,
            restricted_shell: true,
            shell_timeout_secs: default_shell_timeout_secs(),
            shell_timeout_migrated: true,
            shell_stall_timeout_secs: default_shell_stall_timeout_secs(),
            auto_verify_after_edits: true,
            pending_restricted_shell_upgrade_notice: false,
            multimodal_split_analysis: false,
            large_context_enabled: false,
            zoom: 100,
            hardware_acceleration_enabled: false,
            external_plugin_gateway_enabled: false,
            primary_hotkey: default_primary_hotkey(),
            primary_hotkey_enabled: true,
            secondary_hotkey: default_secondary_hotkey(),
            secondary_hotkey_enabled: true,
            workbench_shortcuts: HashMap::new(),
            custom_providers: Vec::new(),
            pixpin_pin_ai_enabled: true,
            snipaste_pin_ai_enabled: true,
            onboarding_completed: false,
            custom_themes: Vec::new(),
            custom_background: None,
        }
    }
}

fn deserialize_double_option<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

fn default_lsp_servers() -> Vec<LspServerConfig> {
    vec![
        LspServerConfig {
            id: "rust".into(),
            languages: vec!["rust".into()],
            command: "rust-analyzer".into(),
            args: Vec::new(),
            enabled: true,
        },
        LspServerConfig {
            id: "typescript".into(),
            languages: vec![
                "typescript".into(),
                "javascript".into(),
                "tsx".into(),
                "jsx".into(),
            ],
            command: "typescript-language-server".into(),
            args: vec!["--stdio".into()],
            enabled: true,
        },
    ]
}

impl AppSettings {
    /// Fold legacy `deepseek_disabled_models` / `deepseek_custom_models` strings into the
    /// structured entries, then drop retired DeepSeek model ids.
    pub fn migrate_legacy_deepseek_models(&mut self) -> bool {
        let mut changed = false;
        if !self.deepseek_disabled_models.trim().is_empty()
            || !self.deepseek_custom_models.trim().is_empty()
        {
            let to_set = |raw: &str| -> std::collections::HashSet<String> {
                raw.split([',', '\n'])
                    .map(str::trim)
                    .filter(|id| !id.is_empty())
                    .map(str::to_string)
                    .collect()
            };
            let disabled = to_set(&self.deepseek_disabled_models);
            let custom = to_set(&self.deepseek_custom_models);
            for entry in &mut self.deepseek_models {
                if disabled.contains(&entry.id) {
                    entry.disabled = true;
                }
                if custom.contains(&entry.id) {
                    entry.custom = true;
                }
            }
            self.deepseek_disabled_models.clear();
            self.deepseek_custom_models.clear();
            changed = true;
        }
        let retired = self.retire_superseded_deepseek_models();
        changed || retired
    }

    /// Remove `deepseek-chat` / `deepseek-reasoner` and move a built-in selection to flash.
    fn retire_superseded_deepseek_models(&mut self) -> bool {
        let before = self.deepseek_models.len();
        self.deepseek_models
            .retain(|entry| !is_retired_deepseek_model(&entry.id));
        let mut changed = self.deepseek_models.len() != before;
        let provider = self.chat_model_provider.trim();
        if is_retired_deepseek_model(self.chat_model.trim())
            && (provider.is_empty() || provider == "deepseek")
        {
            self.chat_model = default_chat_model();
            changed = true;
        }
        let collab_before = self.collaboration_models.len();
        self.collaboration_models
            .retain(|id| !is_retired_deepseek_model(id));
        changed || self.collaboration_models.len() != collab_before
    }

    pub fn merge(&self, patch: AppSettingsPatch) -> Self {
        Self {
            color_scheme: patch
                .color_scheme
                .unwrap_or_else(|| self.color_scheme.clone()),
            language: patch.language.unwrap_or(self.language),
            deepseek_api_key: patch
                .deepseek_api_key
                .unwrap_or_else(|| self.deepseek_api_key.clone()),
            deepseek_models: patch
                .deepseek_models
                .unwrap_or_else(|| self.deepseek_models.clone()),
            deepseek_disabled_models: self.deepseek_disabled_models.clone(),
            deepseek_custom_models: self.deepseek_custom_models.clone(),
            memory_enabled: patch.memory_enabled.unwrap_or(self.memory_enabled),
            mem0_api_key: patch
                .mem0_api_key
                .unwrap_or_else(|| self.mem0_api_key.clone()),
            mem0_user_id: patch
                .mem0_user_id
                .unwrap_or_else(|| self.mem0_user_id.clone()),
            mem0_base_url: patch
                .mem0_base_url
                .unwrap_or_else(|| self.mem0_base_url.clone()),
            web_search_enabled: patch.web_search_enabled.unwrap_or(self.web_search_enabled),
            web_search_provider: patch
                .web_search_provider
                .unwrap_or(self.web_search_provider),
            serper_api_key: patch
                .serper_api_key
                .unwrap_or_else(|| self.serper_api_key.clone()),
            tavily_api_key: patch
                .tavily_api_key
                .unwrap_or_else(|| self.tavily_api_key.clone()),
            tool_approval_mode: patch.tool_approval_mode.unwrap_or(self.tool_approval_mode),
            chat_mode: patch.chat_mode.unwrap_or(self.chat_mode),
            lsp_enabled: patch.lsp_enabled.unwrap_or(self.lsp_enabled),
            lsp_servers: patch
                .lsp_servers
                .unwrap_or_else(|| self.lsp_servers.clone()),
            mcp_servers: patch
                .mcp_servers
                .unwrap_or_else(|| self.mcp_servers.clone()),
            smithery_api_key: patch
                .smithery_api_key
                .unwrap_or_else(|| self.smithery_api_key.clone()),
            enabled_builtin_skills: patch
                .enabled_builtin_skills
                .unwrap_or_else(|| self.enabled_builtin_skills.clone()),
            opacity: patch.opacity.unwrap_or(self.opacity),
            chrome_frosted_glass: patch
                .chrome_frosted_glass
                .unwrap_or(self.chrome_frosted_glass),
            font_cjk: patch.font_cjk.unwrap_or_else(|| self.font_cjk.clone()),
            font_latin: patch.font_latin.unwrap_or_else(|| self.font_latin.clone()),
            font_mono: patch.font_mono.unwrap_or_else(|| self.font_mono.clone()),
            chat_model: patch.chat_model.unwrap_or_else(|| self.chat_model.clone()),
            chat_model_provider: patch
                .chat_model_provider
                .unwrap_or_else(|| self.chat_model_provider.clone()),
            multimodal_model: patch
                .multimodal_model
                .unwrap_or_else(|| self.multimodal_model.clone()),
            multimodal_model_provider: patch
                .multimodal_model_provider
                .unwrap_or_else(|| self.multimodal_model_provider.clone()),
            image_model: patch
                .image_model
                .unwrap_or_else(|| self.image_model.clone()),
            image_model_provider: patch
                .image_model_provider
                .unwrap_or_else(|| self.image_model_provider.clone()),
            image_providers: patch
                .image_providers
                .unwrap_or_else(|| self.image_providers.clone()),
            image_style_templates: patch
                .image_style_templates
                .unwrap_or_else(|| self.image_style_templates.clone()),
            reasoning_effort: patch.reasoning_effort.unwrap_or(self.reasoning_effort),
            reasoning_language: patch.reasoning_language.unwrap_or(self.reasoning_language),
            pass_tool_reasoning: patch
                .pass_tool_reasoning
                .unwrap_or(self.pass_tool_reasoning),
            continue_thinking_after_tools: patch
                .continue_thinking_after_tools
                .unwrap_or(self.continue_thinking_after_tools),
            show_reasoning: patch.show_reasoning.unwrap_or(self.show_reasoning),
            show_execution_process: patch
                .show_execution_process
                .unwrap_or(self.show_execution_process),
            show_context_usage: patch.show_context_usage.unwrap_or(self.show_context_usage),
            show_cache_hit: patch.show_cache_hit.unwrap_or(self.show_cache_hit),
            show_token_budget: patch.show_token_budget.unwrap_or(self.show_token_budget),
            agent_work_display: patch.agent_work_display.unwrap_or(self.agent_work_display),
            chat_page_style: patch.chat_page_style.unwrap_or(self.chat_page_style),
            overlay_page_style: patch.overlay_page_style.unwrap_or(self.overlay_page_style),
            deepseek_dsh_enabled: patch
                .deepseek_dsh_enabled
                .unwrap_or(self.deepseek_dsh_enabled),
            multi_model_collaboration: patch
                .multi_model_collaboration
                .unwrap_or(self.multi_model_collaboration),
            collaboration_models: patch
                .collaboration_models
                .unwrap_or_else(|| self.collaboration_models.clone()),
            minimal_coding: patch.minimal_coding.unwrap_or(self.minimal_coding),
            allow_outside_workspace_writes: patch
                .allow_outside_workspace_writes
                .unwrap_or(self.allow_outside_workspace_writes),
            restricted_shell: patch.restricted_shell.unwrap_or(self.restricted_shell),
            shell_timeout_secs: patch
                .shell_timeout_secs
                .unwrap_or(self.shell_timeout_secs)
                .max(5),
            shell_timeout_migrated: self.shell_timeout_migrated,
            shell_stall_timeout_secs: patch
                .shell_stall_timeout_secs
                .unwrap_or(self.shell_stall_timeout_secs)
                .max(5),
            auto_verify_after_edits: patch
                .auto_verify_after_edits
                .unwrap_or(self.auto_verify_after_edits),
            pending_restricted_shell_upgrade_notice: patch
                .pending_restricted_shell_upgrade_notice
                .unwrap_or(self.pending_restricted_shell_upgrade_notice),
            multimodal_split_analysis: patch
                .multimodal_split_analysis
                .unwrap_or(self.multimodal_split_analysis),
            large_context_enabled: patch
                .large_context_enabled
                .unwrap_or(self.large_context_enabled),
            zoom: patch.zoom.unwrap_or(self.zoom),
            external_plugin_gateway_enabled: patch
                .external_plugin_gateway_enabled
                .unwrap_or(self.external_plugin_gateway_enabled),
            hardware_acceleration_enabled: patch
                .hardware_acceleration_enabled
                .unwrap_or(self.hardware_acceleration_enabled),
            primary_hotkey: patch
                .primary_hotkey
                .map(|value| crate::services::hotkey::normalize_primary_hotkey(&value))
                .unwrap_or_else(|| self.primary_hotkey.clone()),
            primary_hotkey_enabled: patch
                .primary_hotkey_enabled
                .unwrap_or(self.primary_hotkey_enabled),
            secondary_hotkey: patch
                .secondary_hotkey
                .map(|value| crate::services::hotkey::normalize_hotkey(&value))
                .unwrap_or_else(|| self.secondary_hotkey.clone()),
            workbench_shortcuts: patch
                .workbench_shortcuts
                .unwrap_or_else(|| self.workbench_shortcuts.clone()),
            secondary_hotkey_enabled: patch
                .secondary_hotkey_enabled
                .unwrap_or(self.secondary_hotkey_enabled),
            custom_providers: patch
                .custom_providers
                .unwrap_or_else(|| self.custom_providers.clone()),
            pixpin_pin_ai_enabled: patch
                .pixpin_pin_ai_enabled
                .unwrap_or(self.pixpin_pin_ai_enabled),
            snipaste_pin_ai_enabled: patch
                .snipaste_pin_ai_enabled
                .unwrap_or(self.snipaste_pin_ai_enabled),
            onboarding_completed: patch
                .onboarding_completed
                .unwrap_or(self.onboarding_completed),
            custom_themes: patch
                .custom_themes
                .unwrap_or_else(|| self.custom_themes.clone()),
            custom_background: match patch.custom_background {
                Some(bg) => bg,
                None => self.custom_background.clone(),
            },
        }
    }

    pub fn is_dark_mode(&self) -> bool {
        if let ColorScheme::Custom(id) = &self.color_scheme {
            if let Some(custom) = self.custom_themes.iter().find(|t| &t.id == id) {
                return custom.mode == "dark";
            }
        }
        self.color_scheme.is_dark()
    }
}

#[cfg(test)]
mod tests {
    use super::{AppSettings, AppSettingsPatch, ChatPageStyle, ColorScheme};

    #[test]
    fn retired_speed_setting_is_ignored_on_load() {
        let mut saved = serde_json::to_value(AppSettings::default()).unwrap();
        saved["fastMode"] = serde_json::json!(true);
        saved["deepseekDshEnabled"] = serde_json::json!(false);
        let settings: AppSettings = serde_json::from_value(saved).unwrap();
        assert!(!settings.deepseek_dsh_enabled);
        assert!(serde_json::to_value(settings).unwrap().get("fastMode").is_none());
    }

    #[test]
    fn cleared_shortcuts_survive_reload() {
        let patch = serde_json::from_value(serde_json::json!({
            "primaryHotkey": "",
            "secondaryHotkey": "",
            "workbenchShortcuts": { "newChat": "", "find": "Ctrl+Shift+G" }
        }))
        .unwrap();
        let settings = AppSettings::default().merge(patch);
        let saved = serde_json::to_string(&settings).unwrap();
        let loaded: AppSettings = serde_json::from_str(&saved).unwrap();
        assert_eq!(loaded.primary_hotkey, "");
        assert_eq!(loaded.secondary_hotkey, "");
        assert_eq!(loaded.workbench_shortcuts["newChat"], "");
        assert_eq!(loaded.workbench_shortcuts["find"], "Ctrl+Shift+G");
    }

    #[test]
    fn app_default_color_scheme_is_light() {
        assert_eq!(AppSettings::default().color_scheme, ColorScheme::Light);
    }

    #[test]
    fn deepseek_dsh_defaults_on_and_survives_settings_updates() {
        let settings = AppSettings::default();
        assert!(settings.deepseek_dsh_enabled);
        let patch =
            serde_json::from_value(serde_json::json!({"deepseekDshEnabled": false})).unwrap();
        let saved = serde_json::to_value(settings.merge(patch)).unwrap();
        assert_eq!(saved["deepseekDshEnabled"], false);
        let loaded: AppSettings = serde_json::from_value(saved).unwrap();
        assert!(!loaded.merge(Default::default()).deepseek_dsh_enabled);
        let patch =
            serde_json::from_value(serde_json::json!({"deepseekDshEnabled": true})).unwrap();
        assert!(loaded.merge(patch).deepseek_dsh_enabled);
    }

    #[test]
    fn legacy_settings_default_to_hiding_reasoning() {
        let settings: AppSettings = serde_json::from_value(serde_json::json!({
            "colorScheme": "blue-black",
            "language": "zh-CN"
        }))
        .expect("legacy settings should deserialize");

        assert_eq!(settings.color_scheme, ColorScheme::Dark);
        assert!(!settings.show_reasoning);
        assert!(!settings.show_execution_process);
        assert!(!settings.show_context_usage);
        assert!(!settings.show_cache_hit);
        assert!(!settings.show_token_budget);
        assert!(settings.continue_thinking_after_tools);
        assert!(settings.deepseek_dsh_enabled);
        assert!(!settings.multi_model_collaboration);
        assert!(settings.collaboration_models.is_empty());
        assert!(!settings.minimal_coding);
        assert!(settings.chat_model_provider.is_empty());
        assert!(settings.multimodal_model_provider.is_empty());
        assert_eq!(settings.image_model, "gpt-image-2");
        assert!(settings.image_model_provider.is_empty());
        assert!(settings.image_providers.is_empty());
        assert!(!settings.hardware_acceleration_enabled);
        assert!(!settings.external_plugin_gateway_enabled);
        assert_eq!(settings.chat_page_style, ChatPageStyle::Chat);
        assert_eq!(settings.overlay_page_style, ChatPageStyle::Chat);
        assert!(settings.onboarding_completed);
    }

    #[test]
    fn removed_semantic_settings_are_ignored_and_not_persisted() {
        let settings: AppSettings = serde_json::from_value(serde_json::json!({
            "colorScheme": "light",
            "language": "zh-CN",
            "webSearchEnabled": true,
            "semanticSearchEnabled": true,
            "semanticSearchBackend": "local",
            "semanticSearchModel": "bge-m3",
            "semanticSearchApiBaseUrl": "https://example.com",
            "semanticSearchApiKey": "legacy-key",
            "semanticSearchApiModel": "legacy-model"
        }))
        .expect("old settings with removed fields should still load");
        assert!(settings.web_search_enabled);
        let serialized = serde_json::to_value(settings).expect("settings should serialize");
        assert_eq!(serialized["language"], "zh-CN");
        assert!(serialized
            .as_object()
            .unwrap()
            .keys()
            .all(|key| !key.starts_with("semanticSearch")));
    }

    #[test]
    fn legacy_light_palette_migrates_without_custom_accent() {
        let settings: AppSettings = serde_json::from_value(serde_json::json!({
            "colorScheme": "frost",
            "customAccentColor": "#ff00ff",
            "language": "zh-CN"
        }))
        .expect("legacy palette should deserialize");

        assert_eq!(settings.color_scheme, ColorScheme::Light);
        let serialized = serde_json::to_value(settings).expect("settings should serialize");
        assert_eq!(serialized["colorScheme"], "light");
        assert!(serialized.get("customAccentColor").is_none());
    }

    #[test]
    fn custom_theme_round_trip_and_dark_mode_resolution() {
        let raw = serde_json::json!({
            "colorScheme": "custom-eva-01",
            "language": "zh-CN",
            "customThemes": [{
                "id": "custom-eva-01",
                "name": "EVA-01",
                "mode": "dark",
                "tokens": {
                    "--peek-bg": "#120d1c",
                    "--peek-accent": "#39ff14"
                },
                "updatedAt": 1720000000
            }]
        });

        let settings: AppSettings =
            serde_json::from_value(raw).expect("custom theme should deserialize");
        assert_eq!(
            settings.color_scheme,
            ColorScheme::Custom("custom-eva-01".to_string())
        );
        assert!(settings.is_dark_mode());
        assert_eq!(settings.custom_themes.len(), 1);
        assert_eq!(settings.custom_themes[0].name, "EVA-01");
        assert_eq!(
            settings.custom_themes[0]
                .tokens
                .get("--peek-accent")
                .unwrap(),
            "#39ff14"
        );

        let serialized = serde_json::to_value(&settings).expect("settings should serialize");
        assert_eq!(serialized["colorScheme"], "custom-eva-01");
        assert_eq!(serialized["customThemes"][0]["id"], "custom-eva-01");
    }

    #[test]
    fn custom_theme_with_background_round_trip() {
        let raw = serde_json::json!({
            "colorScheme": "custom-neon",
            "language": "zh-CN",
            "customBackground": {
                "image": "path:C:/global-bg.png",
                "opacity": 0.15,
                "blur": 5,
                "fit": "cover"
            },
            "customThemes": [{
                "id": "custom-neon",
                "name": "Neon",
                "mode": "dark",
                "tokens": {
                    "--peek-bg": "#120d1c"
                },
                "background": {
                    "image": "path:C:/theme-bg.png",
                    "opacity": 0.25,
                    "blur": 2,
                    "fit": "cover"
                },
                "updatedAt": 1720000000
            }]
        });

        let settings: AppSettings = serde_json::from_value(raw).expect("should deserialize");
        assert!(settings.custom_background.is_some());
        let global_bg = settings.custom_background.as_ref().unwrap();
        assert_eq!(global_bg.image.as_deref(), Some("path:C:/global-bg.png"));
        assert_eq!(global_bg.opacity, Some(0.15));

        let theme = &settings.custom_themes[0];
        assert!(theme.background.is_some());
        let theme_bg = theme.background.as_ref().unwrap();
        assert_eq!(theme_bg.image.as_deref(), Some("path:C:/theme-bg.png"));
        assert_eq!(theme_bg.opacity, Some(0.25));
        assert_eq!(theme_bg.blur, Some(2));
        assert_eq!(theme_bg.fit.as_deref(), Some("cover"));

        let serialized = serde_json::to_value(&settings).expect("should serialize");
        assert_eq!(
            serialized["customBackground"]["image"],
            "path:C:/global-bg.png"
        );
        assert_eq!(
            serialized["customThemes"][0]["background"]["image"],
            "path:C:/theme-bg.png"
        );
    }

    #[test]
    fn legacy_system_theme_migrates_to_dark() {
        let settings: AppSettings = serde_json::from_value(serde_json::json!({
            "colorScheme": "system",
            "language": "zh-CN"
        }))
        .expect("legacy system theme should deserialize");

        assert_eq!(settings.color_scheme, ColorScheme::Dark);
        let serialized = serde_json::to_value(settings).expect("settings should serialize");
        assert_eq!(serialized["colorScheme"], "dark");
    }

    #[test]
    fn show_reasoning_patch_is_optional_and_mergeable() {
        let settings = AppSettings::default();
        assert!(!settings.merge(AppSettingsPatch::default()).show_reasoning);

        let patch = AppSettingsPatch {
            show_reasoning: Some(true),
            ..AppSettingsPatch::default()
        };
        assert!(settings.merge(patch).show_reasoning);
    }

    #[test]
    fn hardware_acceleration_defaults_off_and_can_be_enabled() {
        let settings = AppSettings::default();
        assert!(!settings.hardware_acceleration_enabled);
        let patch = AppSettingsPatch {
            hardware_acceleration_enabled: Some(true),
            ..AppSettingsPatch::default()
        };
        assert!(settings.merge(patch).hardware_acceleration_enabled);
    }

    #[test]
    fn model_provider_patch_is_optional_and_mergeable() {
        let settings = AppSettings::default();
        let patch = AppSettingsPatch {
            chat_model_provider: Some("provider-a".into()),
            multimodal_model_provider: Some("provider-b".into()),
            image_model: Some("gpt-image-2".into()),
            image_model_provider: Some("provider-c".into()),
            ..AppSettingsPatch::default()
        };
        let merged = settings.merge(patch);
        assert_eq!(merged.chat_model_provider, "provider-a");
        assert_eq!(merged.multimodal_model_provider, "provider-b");
        assert_eq!(merged.image_model, "gpt-image-2");
        assert_eq!(merged.image_model_provider, "provider-c");
    }

    #[test]
    fn custom_provider_model_protocols_round_trip_and_default_empty() {
        let mut provider = super::CustomProviderConfig {
            id: "go".into(),
            name: "Go".into(),
            base_url: "https://example/v1".into(),
            website_url: None,
            api_key: "sk".into(),
            models: "minimax-m3".into(),
            disabled_models: String::new(),
            preset_id: None,
            api_protocol: super::ProviderApiProtocol::Responses,
            model_efforts: Default::default(),
            model_protocols: Default::default(),
        };
        let empty = serde_json::to_value(&provider).expect("serialize");
        assert!(empty.get("modelProtocols").is_none());
        assert!(empty.get("websiteUrl").is_none());
        let legacy: super::CustomProviderConfig =
            serde_json::from_value(empty).expect("deserialize old provider");
        assert_eq!(legacy.website_url, None);
        assert!(legacy.model_efforts.is_empty());
        provider.model_efforts.insert("alias".into(), vec![super::ReasoningEffort::Max]);

        provider.model_protocols.insert(
            "minimax-m3".into(),
            super::ModelWireProtocol::AnthropicMessages,
        );
        let json = serde_json::to_value(&provider).expect("serialize");
        assert_eq!(json["modelProtocols"]["minimax-m3"], "anthropicMessages");
        provider.website_url = Some("https://commandcode.ai/".into());
        let json = serde_json::to_value(&provider).expect("serialize with website");
        assert_eq!(json["websiteUrl"], "https://commandcode.ai/");
        let restored: super::CustomProviderConfig =
            serde_json::from_value(json).expect("deserialize");
        assert_eq!(
            restored.website_url.as_deref(),
            Some("https://commandcode.ai/")
        );
        assert_eq!(restored.model_efforts, provider.model_efforts);
        assert_eq!(
            restored.model_protocols.get("minimax-m3"),
            Some(&super::ModelWireProtocol::AnthropicMessages)
        );

        provider.api_protocol = super::ProviderApiProtocol::AnthropicMessages;
        let with_provider = serde_json::to_value(&provider).expect("serialize");
        assert_eq!(with_provider["apiProtocol"], "anthropicMessages");
        let restored_provider: super::CustomProviderConfig =
            serde_json::from_value(with_provider).expect("deserialize");
        assert_eq!(
            restored_provider.api_protocol,
            super::ProviderApiProtocol::AnthropicMessages
        );
    }

    #[test]
    fn deepseek_models_round_trip_and_defaults() {
        let settings = AppSettings::default();
        assert!(settings.deepseek_models.is_empty());

        let patch = AppSettingsPatch {
            deepseek_models: Some(vec![
                super::ProviderModelEntry {
                    id: "deepseek-chat".into(),
                    disabled: false,
                    efforts: None,
                    custom: false,
                },
                super::ProviderModelEntry {
                    id: "my-finetune".into(),
                    disabled: true,
                    efforts: None,
                    custom: true,
                },
            ]),
            ..AppSettingsPatch::default()
        };
        let merged = settings.merge(patch);
        assert_eq!(merged.deepseek_models.len(), 2);
        assert!(merged.deepseek_models[1].disabled);
        assert!(merged.deepseek_models[1].custom);

        // Deserialization with missing deepseek fields defaults properly
        let json = r#"{"colorScheme":"light","language":"zh-CN"}"#;
        let deserialized: AppSettings = serde_json::from_str(json).expect("deserialize minimal");
        assert!(deserialized.deepseek_models.is_empty());
    }

    #[test]
    fn deepseek_models_migrate_from_legacy_strings() {
        let json = r#"{
            "colorScheme":"light",
            "language":"zh-CN",
            "deepseekModels":"deepseek-chat\nmy-finetune",
            "deepseekDisabledModels":"my-finetune, deepseek-chat",
            "deepseekCustomModels":"my-finetune"
        }"#;
        let mut settings: AppSettings = serde_json::from_str(json).expect("deserialize legacy");
        assert_eq!(settings.deepseek_models.len(), 2);
        assert!(settings
            .deepseek_models
            .iter()
            .all(|entry| !entry.disabled && !entry.custom));

        assert!(settings.migrate_legacy_deepseek_models());
        assert_eq!(settings.deepseek_models.len(), 1);
        let finetune = &settings.deepseek_models[0];
        assert_eq!(finetune.id, "my-finetune");
        assert!(finetune.disabled);
        assert!(finetune.custom);

        // Legacy keys are cleared and no longer serialized.
        let persisted = serde_json::to_value(&settings).expect("serialize");
        assert!(persisted.get("deepseekDisabledModels").is_none());
        assert!(persisted.get("deepseekCustomModels").is_none());
        assert_eq!(persisted["deepseekModels"][0]["id"], "my-finetune");
        assert_eq!(persisted["deepseekModels"][0]["custom"], true);
    }

    #[test]
    fn retired_deepseek_chat_models_are_removed() {
        let mut settings = AppSettings {
            chat_model: "deepseek-reasoner".into(),
            chat_model_provider: String::new(),
            deepseek_models: vec![
                super::ProviderModelEntry {
                    id: "deepseek-chat".into(),
                    disabled: false,
                    efforts: None,
                    custom: false,
                },
                super::ProviderModelEntry {
                    id: "deepseek-flash".into(),
                    disabled: false,
                    efforts: None,
                    custom: false,
                },
                super::ProviderModelEntry {
                    id: "deepseek-reasoner".into(),
                    disabled: true,
                    efforts: None,
                    custom: true,
                },
            ],
            collaboration_models: vec!["deepseek-chat".into(), "deepseek-v4-pro".into()],
            ..AppSettings::default()
        };
        assert!(settings.migrate_legacy_deepseek_models());
        assert_eq!(settings.chat_model, "deepseek-flash");
        assert_eq!(
            settings
                .deepseek_models
                .iter()
                .map(|entry| entry.id.as_str())
                .collect::<Vec<_>>(),
            vec!["deepseek-flash"]
        );
        assert_eq!(
            settings.collaboration_models,
            vec!["deepseek-v4-pro".to_string()]
        );

        settings.chat_model = "deepseek-chat".into();
        settings.chat_model_provider = "relay".into();
        assert!(!settings.migrate_legacy_deepseek_models());
        assert_eq!(settings.chat_model, "deepseek-chat");
    }
}
