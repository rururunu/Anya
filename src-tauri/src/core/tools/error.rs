use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCategory {
    Authentication,
    RateLimited,
    FileChanged,
    MissingPath,
    PatchConflict,
    InvalidArguments,
    Permission,
    Transient,
    Unknown,
}

impl ErrorCategory {
    pub fn classify(message: &str) -> Self {
        let text = message.to_lowercase();
        if text.contains("rate limited (429)") || text.contains("http 429") {
            return Self::RateLimited;
        }
        if text.contains("authentication failed (401)") || text.contains("http 401") {
            return Self::Authentication;
        }
        if text.contains("file changed since")
            || text.contains("file changed after the edit preview")
        {
            return Self::FileChanged;
        }
        if [
            "permission denied",
            "access denied",
            "access is denied",
            "not allowed",
            "权限",
        ]
        .iter()
        .any(|s| text.contains(s))
        {
            Self::Permission
        } else if [
            "not found",
            "does not exist",
            "cannot find",
            "no such file",
            "找不到",
        ]
        .iter()
        .any(|s| text.contains(s))
        {
            Self::MissingPath
        } else if ["match", "patch", "old_string"]
            .iter()
            .any(|s| text.contains(s))
        {
            Self::PatchConflict
        } else if [
            "invalid argument",
            "missing field",
            "must be",
            "expected",
            "invalid type",
        ]
        .iter()
        .any(|s| text.contains(s))
        {
            Self::InvalidArguments
        } else if [
            "timeout",
            "timed out",
            "429",
            "500",
            "502",
            "503",
            "504",
            "529",
            "overloaded_error",
            "upstream throttled",
            "no usable account",
            "retry shortly",
            "retry later",
            "connection reset",
            "temporarily unavailable",
        ]
        .iter()
        .any(|s| text.contains(s))
        {
            Self::Transient
        } else {
            Self::Unknown
        }
    }

    pub fn guidance(self) -> &'static str {
        match self {
            Self::Authentication => "Check the selected provider credentials before retrying.",
            Self::RateLimited => "Wait for the indicated cooldown before using this provider again.",
            Self::FileChanged => "Read the latest version and reapply only the intended changes.",
            Self::MissingPath => "Locate the actual path with list_folder/find_files before retrying.",
            Self::PatchConflict => "Read the current target range and reconstruct the patch from exact text; do not overwrite the file.",
            Self::InvalidArguments => "Inspect the tool schema and correct the indicated fields before retrying.",
            Self::Permission => "Respect the denied scope. Do not retry the same write or shell call until the user grants access.",
            Self::Transient => "A bounded retry may help for read-only operations. Check whether a write already took effect before retrying it.",
            Self::Unknown => "Inspect this error and choose a different approach instead of repeating the same call.",
        }
    }
}

#[derive(Debug, Clone, Error)]
#[error("{message}")]
pub struct ToolError {
    pub message: String,
    terminal: bool,
    cancelled: bool,
    user_rejected: bool,
    kind: Option<ErrorCategory>,
    pub retry_after_secs: Option<u64>,
}

impl ToolError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            terminal: false,
            cancelled: false,
            kind: None,
            retry_after_secs: None,
            user_rejected: false,
        }
    }

    pub fn user_denied(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            terminal: true,
            cancelled: false,
            kind: None,
            retry_after_secs: None,
            user_rejected: true,
        }
    }

    /// Policy and unavailable answerers must not be attributed to a user click.
    pub fn policy_denied(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            terminal: true,
            cancelled: false,
            kind: None,
            retry_after_secs: None,
            user_rejected: false,
        }
    }

    pub fn is_user_denied(&self) -> bool {
        self.user_rejected
    }

    pub fn cancelled() -> Self {
        Self {
            message: "tool execution cancelled".to_string(),
            terminal: false,
            cancelled: true,
            kind: None,
            retry_after_secs: None,
            user_rejected: false,
        }
    }

    pub fn is_terminal(&self) -> bool {
        self.terminal
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled
    }

    pub fn classified(
        message: impl Into<String>,
        kind: ErrorCategory,
        retry_after_secs: Option<u64>,
    ) -> Self {
        Self {
            kind: Some(kind),
            retry_after_secs,
            ..Self::new(message)
        }
    }

    pub fn category(&self) -> ErrorCategory {
        if let Some(kind) = self.kind {
            return kind;
        }
        if self.terminal {
            ErrorCategory::Permission
        } else {
            ErrorCategory::classify(&self.message)
        }
    }
}

impl From<std::io::Error> for ToolError {
    fn from(value: std::io::Error) -> Self {
        Self::new(value.to_string())
    }
}

impl From<serde_json::Error> for ToolError {
    fn from(value: serde_json::Error) -> Self {
        Self::new(value.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn user_denial_is_a_terminal_tool_error() {
        assert!(ToolError::user_denied("denied").is_terminal());
        assert!(ToolError::user_denied("denied").is_user_denied());
        assert!(!ToolError::new("ordinary failure").is_terminal());
    }

    #[test]
    fn readonly_policy_denial_is_not_a_user_rejection() {
        let error = ToolError::policy_denied("read-only mode denies filesystem writes");
        assert!(error.is_terminal());
        assert!(!error.is_user_denied());
        assert_eq!(error.category(), ErrorCategory::Permission);
    }

    #[test]
    fn cancellation_is_distinct_from_user_denial() {
        let error = ToolError::cancelled();
        assert!(error.is_cancelled());
        assert!(!error.is_terminal());
    }

    #[test]
    fn classifies_529_upstream_throttled_as_transient() {
        let error = ToolError::new(
            "Image API returned 529 from https://www.micuapi.ai/v1/images/generations. Response: {\"error\":{\"message\":\"upstream throttled (no usable account), retry shortly\",\"type\":\"overloaded_error\"}}",
        );
        assert_eq!(error.category(), ErrorCategory::Transient);
    }
}
